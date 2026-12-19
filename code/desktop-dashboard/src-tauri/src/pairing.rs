use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::net::UdpSocket;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

pub const PAIRING_PORT: u16 = 48219;
const MAX_FAILED_ATTEMPTS: u32 = 5;
const LOCKOUT_SECS: u64 = 60;

#[derive(Serialize, Deserialize, Clone)]
pub struct PairedDevice {
    pub token: String,
    pub device_name: String,
    pub paired_at: u64,
    /// Given to the phone at pairing and never sent back by it: only this dashboard can
    /// show it again, which is how the phone knows an unpairing is real (Device Owner tier).
    /// Empty for devices paired before release codes existed.
    #[serde(default)]
    pub release_code: String,
}

/// Brute-force lockout counters per source address, persisted so restarting the
/// dashboard can't reset them (rel4). Per source, so one noisy peer cannot lock
/// out the real phone.
#[derive(Serialize, Deserialize, Default)]
struct Lockout {
    #[serde(default)]
    sources: HashMap<String, Attempts>,
}

#[derive(Serialize, Deserialize, Default, Clone)]
struct Attempts {
    failed_attempts: u32,
    locked_until: u64,
    last_seen: u64,
}

/// Bound the persisted map so many source addresses cannot grow it without limit.
const MAX_TRACKED_SOURCES: usize = 64;

impl Lockout {
    fn is_locked(&self, source: &str, now: u64) -> bool {
        self.sources
            .get(source)
            .is_some_and(|a| now < a.locked_until)
    }

    fn record_failure(&mut self, source: &str, now: u64) {
        let attempt = self.sources.entry(source.to_string()).or_default();
        attempt.failed_attempts += 1;
        attempt.last_seen = now;
        if attempt.failed_attempts >= MAX_FAILED_ATTEMPTS {
            attempt.locked_until = now + LOCKOUT_SECS;
            attempt.failed_attempts = 0;
        }
        self.prune(now);
    }

    fn clear(&mut self, source: &str) {
        self.sources.remove(source);
    }

    /// Drop expired entries, then the least recently seen, so the map stays bounded.
    fn prune(&mut self, now: u64) {
        self.sources
            .retain(|_, a| a.locked_until > now || a.failed_attempts > 0);
        while self.sources.len() > MAX_TRACKED_SOURCES {
            let oldest = self
                .sources
                .iter()
                .min_by_key(|(_, a)| a.last_seen)
                .map(|(k, _)| k.clone());
            match oldest {
                Some(k) => {
                    self.sources.remove(&k);
                }
                None => break,
            }
        }
    }
}

/// Parent-configured remote path, read from `remote.json` beside the pairing
/// state. The dashboard's tailnet address plus a single-use auth key.
#[derive(Serialize, Deserialize, Default)]
pub struct RemoteConfig {
    #[serde(default)]
    pub host: String,
    #[serde(default)]
    pub auth_key: String,
}

pub struct PairingState {
    pub code: String,
    /// Detik epoch saat `code` dibuat. Kode berlaku 10 menit (opg-core::PAIRING_TTL_MS).
    pub code_created_at: u64,
    pub devices: Vec<PairedDevice>,
    pub devices_file: PathBuf,
    remote_file: PathBuf,
    /// Unpaired devices' token -> release code, kept so a phone that was away when the
    /// parent unpaired it is still released whenever it next asks.
    released: HashMap<String, String>,
    released_file: PathBuf,
    lockout: Lockout,
    lockout_file: PathBuf,
}

impl PairingState {
    /// Kode pairing kedaluwarsa setelah 10 menit.
    pub fn code_expired(&self, now: u64) -> bool {
        now.saturating_sub(self.code_created_at)
            .saturating_mul(1000)
            >= opg_core::PAIRING_TTL_MS
    }

    fn rotate_code(&mut self, now: u64) {
        self.code = gen_code();
        self.code_created_at = now;
    }

    fn save(&self) {
        let _ = crate::persist::save_json(&self.devices_file, &self.devices);
    }

    /// rel4: persist the lockout so quitting the dashboard doesn't clear a brute-force block.
    fn save_lockout(&self) {
        let _ = crate::persist::save_json_compact(&self.lockout_file, &self.lockout);
    }

    /// Revokes a device's token. A paired device's token otherwise never
    /// expires — this is the only way to invalidate it (lost/stolen phone,
    /// re-pairing from scratch).
    ///
    /// The release code is saved first: a phone dropped from the list without it
    /// would get 401 forever instead of the 410 that lets it go. On a failed save
    /// the device stays paired, so the parent can try again.
    pub fn unpair(&mut self, token: &str) -> Result<bool, String> {
        const FAILED: &str = "Could not save the unpairing. Check the disk and try again.";
        let Some(i) = self.devices.iter().position(|d| d.token == token) else {
            return Ok(false);
        };
        let code = self.devices[i].release_code.clone();
        if !code.is_empty() {
            self.released.insert(token.to_string(), code);
            if crate::persist::save_json(&self.released_file, &self.released).is_err() {
                self.released.remove(token);
                return Err(FAILED.into());
            }
        }
        let device = self.devices.remove(i);
        if crate::persist::save_json(&self.devices_file, &self.devices).is_err() {
            self.devices.insert(i, device);
            return Err(FAILED.into()); // its release code stays saved, ready for the retry
        }
        Ok(true)
    }

    /// The 410 body that tells an unpaired phone to let go, or None for a token never paired with a code.
    pub fn release_reply(&self, token: &str) -> Option<String> {
        let code = self.released.get(token)?;
        serde_json::to_string(&serde_json::json!({ "release_code": code })).ok()
    }
}

pub type SharedPairingState = Mutex<PairingState>;

pub(crate) fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn random_bytes<const N: usize>() -> [u8; N] {
    let mut buf = [0u8; N];
    getrandom::fill(&mut buf).expect("OS RNG unavailable");
    buf
}

fn gen_code() -> String {
    let n = u32::from_le_bytes(random_bytes()) % 1_000_000;
    format!("{:06}", n)
}

fn gen_token() -> String {
    random_bytes::<16>()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The IP of the network interface used to reach the LAN/internet, without
/// actually sending any packets (UDP "connect" just picks a route).
pub fn local_lan_ip() -> String {
    UdpSocket::bind("0.0.0.0:0")
        .and_then(|s| {
            s.connect("8.8.8.8:80")?;
            s.local_addr()
        })
        .map(|addr| addr.ip().to_string())
        .unwrap_or_else(|_| "127.0.0.1".to_string())
}

pub fn load_or_init_state(devices_file: PathBuf) -> PairingState {
    let devices = fs::read_to_string(&devices_file)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    let released_file = devices_file.with_file_name("released-devices.json");
    let released = fs::read_to_string(&released_file)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    let lockout_file = devices_file.with_file_name("pairing-lockout.json");
    let lockout: Lockout = fs::read_to_string(&lockout_file)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    PairingState {
        code: gen_code(),
        code_created_at: now_secs(),
        devices,
        remote_file: devices_file.with_file_name("remote.json"),
        devices_file,
        released,
        released_file,
        lockout,
        lockout_file,
    }
}

#[derive(Deserialize)]
struct PairRequest {
    code: String,
    #[serde(default = "default_device_name")]
    device_name: String,
}

fn default_device_name() -> String {
    "Android device".to_string()
}

#[derive(Serialize)]
struct PairResponse {
    status: &'static str,
    token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    release_code: Option<String>,
    /// Remote path, only when the parent configured one in remote.json.
    #[serde(skip_serializing_if = "Option::is_none")]
    remote_host: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    remote_authkey: Option<String>,
}

impl PairingState {
    pub fn remote_config(&self) -> RemoteConfig {
        read_remote_config(&self.remote_file)
    }

    pub fn save_remote_config(&self, config: &RemoteConfig) -> Result<(), String> {
        crate::persist::save_json(&self.remote_file, config)
    }

    pub fn clear_remote_config(&self) -> Result<(), String> {
        match fs::remove_file(&self.remote_file) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.to_string()),
        }
    }
}

fn read_remote_config(path: &std::path::Path) -> RemoteConfig {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// True if `token` belongs to a currently paired device.
pub fn token_is_valid(state: &SharedPairingState, token: &str) -> bool {
    state
        .lock()
        .unwrap()
        .devices
        .iter()
        .any(|d| d.token == token)
}

/// Largest request body accepted. A /status carrying the whole comms log
/// (200 calls, 200 SMS, 500 contacts) stays well under 100 KiB.
const MAX_BODY: u64 = 1 << 20;

/// Reads a body of at most `max` bytes; Err is the HTTP status to answer with.
fn read_body(reader: impl Read, max: u64) -> Result<String, u16> {
    let mut bytes = Vec::new();
    reader
        .take(max + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| 400u16)?;
    if bytes.len() as u64 > max {
        return Err(413);
    }
    String::from_utf8(bytes).map_err(|_| 400)
}

/// Runs forever, handling pairing, rules and status requests from the
/// Android agent over the LAN, each on its own thread: tiny_http has no read
/// timeout, so a client that sends headers and then stalls must hold only its
/// own thread, not every phone's sync.
pub fn run_server(
    pairing: std::sync::Arc<SharedPairingState>,
    sync: std::sync::Arc<crate::sync::SharedSyncState>,
    cert: crate::cert::ServerCert,
    alert: impl Fn(&str) + Send + Sync + 'static,
) {
    let ssl = tiny_http::SslConfig {
        certificate: cert.certificate,
        private_key: cert.private_key,
    };
    let server = match tiny_http::Server::https(("0.0.0.0", PAIRING_PORT), ssl) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("server failed to bind: {e}");
            return;
        }
    };
    let alert = std::sync::Arc::new(alert);
    for request in server.incoming_requests() {
        // Bound the threads a LAN peer can pin: tiny_http has no read timeout, so a
        // stalled body holds its slot until the peer closes.
        // shortcut: 32 slots, no socket timeout; add one if a stalled peer is real.
        if ACTIVE_REQUESTS.fetch_add(1, Ordering::SeqCst) >= MAX_REQUEST_THREADS {
            ACTIVE_REQUESTS.fetch_sub(1, Ordering::SeqCst);
            let _ = request.respond(tiny_http::Response::from_string("busy").with_status_code(503));
            continue;
        }
        let (pairing, sync, alert) = (pairing.clone(), sync.clone(), alert.clone());
        let spawned = std::thread::Builder::new().spawn(move || {
            let _active = ActiveRequest;
            handle_request(request, &pairing, &sync, &*alert);
        });
        if let Err(e) = spawned {
            ACTIVE_REQUESTS.fetch_sub(1, Ordering::SeqCst);
            eprintln!("could not start a request thread: {e}"); // the dropped request gets a 500
        }
    }
}

const MAX_REQUEST_THREADS: usize = 32;
static ACTIVE_REQUESTS: AtomicUsize = AtomicUsize::new(0);

/// Frees the request slot even if a handler panics.
struct ActiveRequest;

impl Drop for ActiveRequest {
    fn drop(&mut self) {
        ACTIVE_REQUESTS.fetch_sub(1, Ordering::SeqCst);
    }
}

fn handle_request(
    mut request: tiny_http::Request,
    pairing: &std::sync::Arc<SharedPairingState>,
    sync: &crate::sync::SharedSyncState,
    alert: &dyn Fn(&str),
) {
    let source = request
        .remote_addr()
        .map(|a| a.ip().to_string())
        .unwrap_or_else(|| "unknown".to_string());
    // A body must state its length (the agent's always does): a chunked one could stream its
    // framing forever before the 1 MiB read limit sees a byte of it.
    if request
        .headers()
        .iter()
        .any(|h| h.field.equiv("Transfer-Encoding"))
    {
        let _ = request
            .respond(tiny_http::Response::from_string("length_required").with_status_code(411));
        return;
    }
    if request.body_length().is_some_and(|n| n as u64 > MAX_BODY) {
        // Refused unread: the vendored tiny_http discards at most 64 KiB of it, and the rest
        // fails to parse as a next request, which closes the connection.
        let _ =
            request.respond(tiny_http::Response::from_string("too_large").with_status_code(413));
        return;
    }
    let (url, method) = (request.url().to_string(), request.method().clone());
    let (response, alerts) = route(&method, &url, request.as_reader(), pairing, sync, &source);
    let _ = request.respond(response);
    // After responding, so showing an alert never delays the device's sync.
    alerts.iter().for_each(|a| alert(a));
}

type Reply = tiny_http::Response<std::io::Cursor<Vec<u8>>>;

/// The response to one request, and the alerts it raised.
fn route(
    method: &tiny_http::Method,
    url: &str,
    body: &mut dyn Read,
    pairing: &std::sync::Arc<SharedPairingState>,
    sync: &crate::sync::SharedSyncState,
    source: &str,
) -> (Reply, Vec<String>) {
    let mut alerts = Vec::new();
    let response = if url == "/ping" {
        tiny_http::Response::from_string("ok")
    } else if url == "/pair" && *method == tiny_http::Method::Post {
        match read_body(body, MAX_BODY) {
            Ok(body) => handle_pair(pairing, &body, source),
            Err(code) => tiny_http::Response::from_string("bad_request").with_status_code(code),
        }
    } else if url.starts_with("/rules") && *method == tiny_http::Method::Get {
        match crate::sync::parse_token_from_query(url) {
            Some(t) if token_is_valid(pairing, &t) => crate::sync::handle_rules(sync, &t),
            Some(t) => match pairing.lock().unwrap().release_reply(&t) {
                Some(body) => tiny_http::Response::from_string(body).with_status_code(410),
                None => tiny_http::Response::from_string("unauthorized").with_status_code(401),
            },
            None => tiny_http::Response::from_string("unauthorized").with_status_code(401),
        }
    } else if url == "/status" && *method == tiny_http::Method::Post {
        match read_body(body, MAX_BODY) {
            Ok(body) => {
                let (response, status_alerts) = crate::sync::handle_status(pairing, sync, &body);
                alerts = status_alerts;
                response
            }
            Err(code) => tiny_http::Response::from_string("bad_request").with_status_code(code),
        }
    } else {
        tiny_http::Response::from_string("not found").with_status_code(404)
    };
    (response, alerts)
}

fn handle_pair(
    state: &std::sync::Arc<SharedPairingState>,
    body: &str,
    source: &str,
) -> tiny_http::Response<std::io::Cursor<Vec<u8>>> {
    let parsed: Result<PairRequest, _> = serde_json::from_str(body);
    let now = now_secs();
    let mut guard = state.lock().unwrap();

    // Kode kedaluwarsa tidak berlaku lagi, dan kode baru langsung ditampilkan.
    if guard.code_expired(now) {
        guard.rotate_code(now);
    }
    let reply = if guard.lockout.is_locked(source, now) {
        PairResponse {
            status: "locked_try_later",
            token: None,
            release_code: None,
            remote_host: None,
            remote_authkey: None,
        }
    } else {
        match parsed {
            Ok(req) if req.code == guard.code => {
                let token = gen_token();
                let release_code = gen_token();
                guard.devices.push(PairedDevice {
                    token: token.clone(),
                    device_name: req.device_name,
                    paired_at: now_secs(),
                    release_code: release_code.clone(),
                });
                guard.lockout.clear(source);
                guard.save_lockout();
                guard.rotate_code(now); // rotate: the used code no longer works
                guard.save();
                let remote = read_remote_config(&guard.remote_file);
                PairResponse {
                    status: "paired",
                    token: Some(token),
                    release_code: Some(release_code),
                    remote_host: Some(remote.host).filter(|h| !h.trim().is_empty()),
                    remote_authkey: Some(remote.auth_key).filter(|k| !k.trim().is_empty()),
                }
            }
            _ => {
                guard.lockout.record_failure(source, now);
                guard.save_lockout();
                PairResponse {
                    status: "invalid_code",
                    token: None,
                    release_code: None,
                    remote_host: None,
                    remote_authkey: None,
                }
            }
        }
    };

    let json = serde_json::to_string(&reply).unwrap_or_else(|_| "{}".to_string());
    tiny_http::Response::from_string(json)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_body_over_the_cap_is_refused_before_it_is_read_whole() {
        assert_eq!(read_body(&b"{}"[..], 2), Ok("{}".to_string()));
        assert_eq!(read_body(&b"{} "[..], 2), Err(413));
        // An endless body: only max + 1 bytes are ever read.
        assert_eq!(read_body(std::io::repeat(b'a'), 1 << 20), Err(413));
    }

    #[test]
    fn pair_and_status_refuse_a_body_over_the_cap() {
        let dir = pairing_dir("route-cap");
        let pairing = std::sync::Arc::new(Mutex::new(load_or_init_state(
            dir.join("paired-devices.json"),
        )));
        let sync = crate::sync::SharedSyncState::new(crate::sync::load_or_init(&dir));
        for url in ["/pair", "/status"] {
            let mut too_big = std::io::repeat(b' ').take(MAX_BODY + 1);
            let (reply, _) = route(
                &tiny_http::Method::Post,
                url,
                &mut too_big,
                &pairing,
                &sync,
                "127.0.0.1",
            );
            assert_eq!(reply.status_code().0, 413, "{url}");
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_expired_code_is_rotated_and_refused() {
        let dir = pairing_dir("pairing-expiry");
        let pairing = std::sync::Arc::new(Mutex::new(load_or_init_state(
            dir.join("paired-devices.json"),
        )));
        let old_code = {
            let mut guard = pairing.lock().unwrap();
            guard.code_created_at = now_secs() - 600;
            guard.code.clone()
        };
        let request = format!(r#"{{"code":"{old_code}"}}"#);
        let _ = handle_pair(&pairing, &request, "10.0.0.1");
        let guard = pairing.lock().unwrap();
        assert!(guard.devices.is_empty());
        assert!(!guard.code_expired(now_secs()));
        assert!(guard.code_created_at + 1 >= now_secs());
        drop(guard);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_lockout_belongs_to_one_source_address() {
        let dir = pairing_dir("pairing-per-source");
        let pairing = std::sync::Arc::new(Mutex::new(load_or_init_state(
            dir.join("paired-devices.json"),
        )));
        let code = pairing.lock().unwrap().code.clone();
        let wrong = format!(
            r#"{{"code":"{}"}}"#,
            if code == "000000" { "111111" } else { "000000" }
        );
        for _ in 0..MAX_FAILED_ATTEMPTS {
            let _ = handle_pair(&pairing, &wrong, "10.0.0.1");
        }
        {
            let guard = pairing.lock().unwrap();
            let now = now_secs();
            assert!(guard.lockout.is_locked("10.0.0.1", now));
            assert!(!guard.lockout.is_locked("10.0.0.2", now));
        }
        // The other source can still pair while the noisy one stays locked.
        let good = format!(r#"{{"code":"{code}"}}"#);
        let _ = handle_pair(&pairing, &good, "10.0.0.2");
        let guard = pairing.lock().unwrap();
        assert_eq!(guard.devices.len(), 1);
        assert!(guard.lockout.is_locked("10.0.0.1", now_secs()));
        drop(guard);
        let _ = fs::remove_dir_all(&dir);
    }

    /// A real server on a free local port (plain HTTP: the request handling is the same).
    fn local_server() -> (tiny_http::Server, std::net::SocketAddr) {
        let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let addr = server.server_addr().to_ip().unwrap();
        (server, addr)
    }

    #[test]
    fn the_https_server_completes_a_tls_handshake() {
        use std::io::{Read, Write};

        let rcgen::CertifiedKey { cert, signing_key } =
            rcgen::generate_simple_self_signed(vec!["localhost".to_string()]).unwrap();
        let certificate = cert.pem().into_bytes();
        let private_key = signing_key.serialize_pem().into_bytes();

        let server = tiny_http::Server::https(
            "127.0.0.1:0",
            tiny_http::SslConfig {
                certificate,
                private_key,
            },
        )
        .unwrap();
        let addr = server.server_addr().to_ip().unwrap();
        let handle = std::thread::spawn(move || {
            let request = server.recv().unwrap();
            request
                .respond(tiny_http::Response::from_string("ok"))
                .unwrap();
        });

        let mut roots = rustls::RootCertStore::empty();
        roots.add(cert.der().clone()).unwrap();
        // ring avoids aws-lc-sys's C/cmake build; revisit when post-quantum matters.
        #[allow(deprecated)]
        let provider = rustls::crypto::ring::default_provider();
        let config = rustls::ClientConfig::builder_with_provider(std::sync::Arc::new(provider))
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_root_certificates(roots)
            .with_no_client_auth();
        let name = rustls::pki_types::ServerName::try_from("localhost").unwrap();
        let connection = rustls::ClientConnection::new(std::sync::Arc::new(config), name).unwrap();
        let socket = std::net::TcpStream::connect(addr).unwrap();
        socket
            .set_read_timeout(Some(std::time::Duration::from_secs(5)))
            .unwrap();
        let mut tls = rustls::StreamOwned::new(connection, socket);
        tls.write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
            .unwrap();

        let mut reply = String::new();
        let mut buf = [0u8; 512];
        loop {
            match tls.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    reply.push_str(&String::from_utf8_lossy(&buf[..n]));
                    if reply.contains("ok") {
                        break;
                    }
                }
                // tiny_http closes without a TLS close_notify after the reply.
                Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
                Err(e) => panic!("TLS read failed: {e}"),
            }
        }
        assert!(reply.contains("ok"), "unexpected reply: {reply}");
        handle.join().unwrap();
    }

    /// The whole reply the server gives to [request] (sent, then the client stops writing).
    fn reply_to(name: &str, request: &[u8]) -> String {
        use std::io::Write;
        let dir = pairing_dir(name);
        let pairing = std::sync::Arc::new(Mutex::new(load_or_init_state(
            dir.join("paired-devices.json"),
        )));
        let sync = crate::sync::SharedSyncState::new(crate::sync::load_or_init(&dir));
        let (server, addr) = local_server();
        let mut client = std::net::TcpStream::connect(addr).unwrap();
        client
            .set_read_timeout(Some(std::time::Duration::from_secs(5)))
            .unwrap();
        client.write_all(request).unwrap();
        client.shutdown(std::net::Shutdown::Write).unwrap();
        handle_request(server.recv().unwrap(), &pairing, &sync, &|_| {});
        let mut reply = String::new();
        client
            .read_to_string(&mut reply)
            .expect("the reply ends and the connection closes");
        let _ = fs::remove_dir_all(&dir);
        reply
    }

    #[test]
    fn a_forged_huge_body_length_gets_a_whole_413_and_no_crash() {
        // Upstream tiny_http 0.12 allocated the declared size while discarding it here.
        let reply = reply_to(
            "forged-length",
            b"POST /status HTTP/1.1\r\nHost: x\r\nContent-Length: 18446744073709551615\r\n\r\n",
        );
        assert!(
            reply.starts_with("HTTP/1.1 413") && reply.ends_with("too_large"),
            "{reply}"
        );
    }

    #[test]
    fn a_body_without_a_stated_length_is_refused_unread() {
        // A chunk-size line that never ends would otherwise be buffered whole.
        let reply = reply_to(
            "chunked",
            b"POST /pair HTTP/1.1\r\nHost: x\r\nTransfer-Encoding: chunked\r\n\r\n000000000000",
        );
        assert!(reply.starts_with("HTTP/1.1 411"), "{reply}");
    }

    /// True if the server closes the connection before 4 MiB of [filler] after [start] got through.
    fn cut_off(start: &[u8], filler: &[u8]) -> bool {
        use std::io::Write;
        let (_server, addr) = local_server();
        let mut client = std::net::TcpStream::connect(addr).unwrap();
        client
            .set_write_timeout(Some(std::time::Duration::from_secs(5)))
            .unwrap();
        let chunk = filler.repeat(16 * 1024 / filler.len());
        client.write_all(start).is_err() || (0..256).any(|_| client.write_all(&chunk).is_err())
    }

    #[test]
    fn a_request_line_or_header_block_that_never_ends_is_cut_off() {
        // Bytes that keep coming never trip the socket's read timeout.
        assert!(cut_off(b"", b"A"), "request line");
        assert!(
            cut_off(b"GET /ping HTTP/1.1\r\n", b"X-Fill: y\r\n"),
            "headers"
        );
    }

    #[test]
    fn connections_past_the_cap_are_closed_on_arrival() {
        let (_server, addr) = local_server();
        let open: Vec<_> = (0..tiny_http::MAX_CONNECTIONS)
            .map(|_| std::net::TcpStream::connect(addr).unwrap())
            .collect();
        let read_once = |mut s: std::net::TcpStream| {
            s.set_read_timeout(Some(std::time::Duration::from_millis(500)))
                .unwrap();
            s.read(&mut [0u8; 16])
        };
        let one_too_many = std::net::TcpStream::connect(addr).unwrap();
        assert_eq!(read_once(one_too_many).unwrap(), 0, "closed at once");
        drop(open);
        // Their slots come back as their tasks see the close: give that up to 5 s.
        let served = (0..50).any(|_| {
            let kept = read_once(std::net::TcpStream::connect(addr).unwrap()).is_err();
            if !kept {
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            kept
        });
        assert!(served, "kept open, waiting for a request");
    }

    #[test]
    fn a_body_that_is_not_text_is_refused() {
        assert_eq!(read_body(&[0xff, 0xfe][..], 16), Err(400));
    }

    fn device(token: &str) -> PairedDevice {
        PairedDevice {
            token: token.into(),
            device_name: "d".into(),
            paired_at: 0,
            release_code: format!("code-{token}"),
        }
    }

    /// Files of its own per test: tests run at once, and shared files race.
    fn state(name: &str, devices: Vec<PairedDevice>) -> SharedPairingState {
        let dir = pairing_dir(name);
        Mutex::new(PairingState {
            code: "000000".into(),
            code_created_at: now_secs(),
            devices,
            remote_file: dir.join("remote.json"),
            devices_file: dir.join("paired-devices.json"),
            released: HashMap::new(),
            released_file: dir.join("released-devices.json"),
            lockout: Lockout::default(),
            lockout_file: dir.join("pairing-lockout.json"),
        })
    }

    /// Live end-to-end harness: runs the real pairing server with code
    /// 000000 and whatever remote path the environment provides, so an
    /// emulator can pair against it. The auth key comes from
    /// OPG_TEST_AUTH_KEY and is never printed.
    #[test]
    #[ignore = "live: runs the pairing server until killed"]
    fn live_remote_pairing_server() {
        let name = "live-remote";
        let dir = pairing_dir(name);
        let mut pairing = load_or_init_state(dir.join("paired-devices.json"));
        pairing.code = "000000".into();
        let s = std::sync::Arc::new(std::sync::Mutex::new(pairing));
        s.lock()
            .unwrap()
            .save_remote_config(&RemoteConfig {
                host: std::env::var("OPG_TEST_REMOTE_HOST").unwrap_or_default(),
                auth_key: std::env::var("OPG_TEST_AUTH_KEY").unwrap_or_default(),
            })
            .unwrap();
        let cert = crate::cert::load_or_generate(&dir.join("c.pem"), &dir.join("k.pem"));
        let sync = std::sync::Arc::new(std::sync::Mutex::new(crate::sync::load_or_init(&dir)));
        // Optional live remote-session probe: queue one request and print the
        // frame the child sends back.
        if let Ok(kind) = std::env::var("OPG_TEST_REMOTE_KIND") {
            let device = std::env::var("OPG_TEST_DEVICE_TOKEN").unwrap_or_default();
            let request = {
                let mut s = sync.lock().unwrap();
                s.set_remote_session_consent(true).unwrap();
                s.start_remote_session(&device, &kind).unwrap()
            };
            let watcher = sync.clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(std::time::Duration::from_secs(1));
                if let Some(frame) = watcher.lock().unwrap().take_remote_frame(&request.id) {
                    println!(
                        "REMOTE FRAME ok={} mime={} bytes={}",
                        frame.ok, frame.mime, frame.bytes
                    );
                    break;
                }
            });
        }
        println!("LIVE PAIRING READY code=000000 port={PAIRING_PORT}");
        run_server(s, sync, cert, |_| {});
    }

    #[test]
    fn gen_code_is_six_digits() {
        let c = gen_code();
        assert_eq!(c.len(), 6);
        assert!(c.chars().all(|ch| ch.is_ascii_digit()));
    }

    #[test]
    fn gen_token_is_32_hex_chars() {
        let t = gen_token();
        assert_eq!(t.len(), 32);
        assert!(t.chars().all(|ch| ch.is_ascii_hexdigit()));
    }

    #[test]
    fn pair_request_defaults_device_name() {
        let r: PairRequest = serde_json::from_str(r#"{"code":"123456"}"#).unwrap();
        assert_eq!(r.code, "123456");
        assert_eq!(r.device_name, "Android device");
    }

    #[test]
    fn pair_response_wire_format_matches_agent_parser() {
        let json = serde_json::to_string(&PairResponse {
            status: "paired",
            token: Some("abc".into()),
            release_code: Some("f00d".into()),
            remote_host: None,
            remote_authkey: None,
        })
        .unwrap();
        assert_eq!(
            json,
            r#"{"status":"paired","token":"abc","release_code":"f00d"}"#
        );
        let with_remote = PairResponse {
            status: "paired",
            token: Some("t".into()),
            release_code: None,
            remote_host: Some("100.64.0.5".into()),
            remote_authkey: Some("tskey-auth-x".into()),
        };
        assert_eq!(
            serde_json::to_string(&with_remote).unwrap(),
            r#"{"status":"paired","token":"t","remote_host":"100.64.0.5","remote_authkey":"tskey-auth-x"}"#
        );
        let failed = PairResponse {
            status: "invalid_code",
            token: None,
            release_code: None,
            remote_host: None,
            remote_authkey: None,
        };
        assert_eq!(
            serde_json::to_string(&failed).unwrap(),
            r#"{"status":"invalid_code","token":null}"#
        );
    }

    #[test]
    fn remote_config_reads_its_file_and_tolerates_garbage() {
        let dir = pairing_dir("remote-config");
        let path = dir.join("remote.json");
        assert!(read_remote_config(&path).host.is_empty());
        fs::write(&path, r#"{"host":"100.64.0.5","auth_key":"tskey-auth-x"}"#).unwrap();
        let config = read_remote_config(&path);
        assert_eq!(config.host, "100.64.0.5");
        assert_eq!(config.auth_key, "tskey-auth-x");
        fs::write(&path, "not json").unwrap();
        assert!(read_remote_config(&path).host.is_empty());
    }

    #[test]
    fn remote_config_round_trips_and_clears() {
        let state = state("remote-roundtrip", Vec::new());
        let guard = state.lock().unwrap();
        assert!(guard.remote_config().host.is_empty());
        guard
            .save_remote_config(&RemoteConfig {
                host: "100.64.0.5".into(),
                auth_key: "tskey-auth-x".into(),
            })
            .unwrap();
        assert_eq!(guard.remote_config().host, "100.64.0.5");
        assert_eq!(guard.remote_config().auth_key, "tskey-auth-x");
        guard.clear_remote_config().unwrap();
        assert!(guard.remote_config().host.is_empty());
        guard.clear_remote_config().unwrap(); // already gone is fine
    }

    #[test]
    fn token_is_valid_checks_membership() {
        let s = state("membership", vec![device("tok1")]);
        assert!(token_is_valid(&s, "tok1"));
        assert!(!token_is_valid(&s, "nope"));
    }

    #[test]
    fn unpair_removes_only_matching_token() {
        let s = state("unpair-one", vec![device("tok1"), device("tok2")]);
        let mut guard = s.lock().unwrap();
        assert_eq!(guard.unpair("tok1"), Ok(true));
        assert_eq!(guard.devices.len(), 1);
        assert_eq!(guard.devices[0].token, "tok2");
        assert_eq!(guard.unpair("tok1"), Ok(false)); // already gone
    }

    #[test]
    fn only_an_unpaired_device_gets_its_release_code_back() {
        let s = state("release-reply", vec![device("tok1"), device("tok2")]);
        let mut guard = s.lock().unwrap();
        assert_eq!(guard.release_reply("tok1"), None); // still paired
        guard.unpair("tok1").unwrap();
        assert_eq!(
            guard.release_reply("tok1").as_deref(),
            Some(r#"{"release_code":"code-tok1"}"#)
        );
        assert_eq!(guard.release_reply("tok2"), None);
        assert_eq!(guard.release_reply("never-paired"), None);
    }

    #[test]
    fn a_device_paired_without_a_code_is_never_released() {
        let mut old = device("old");
        old.release_code = String::new();
        let s = state("no-code", vec![old]);
        let mut guard = s.lock().unwrap();
        guard.unpair("old").unwrap();
        assert_eq!(guard.release_reply("old"), None);
    }

    #[test]
    fn an_unpair_whose_release_code_cannot_be_saved_keeps_the_device_paired() {
        let s = state("unsaved-release", vec![device("tok")]);
        let mut guard = s.lock().unwrap();
        guard.released_file = guard
            .released_file
            .with_file_name("missing")
            .join("released-devices.json");
        assert!(guard.unpair("tok").is_err());
        assert_eq!(guard.devices.len(), 1);
        assert!(!guard.devices_file.exists()); // the list was never saved without the device
        assert_eq!(guard.release_reply("tok"), None);
    }

    #[test]
    fn release_codes_survive_a_dashboard_restart() {
        let dir = std::env::temp_dir().join(format!("opg-released-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let devices = dir.join("paired-devices.json");
        fs::write(
            &devices,
            r#"[{"token":"tok","device_name":"Pixel","paired_at":0,"release_code":"f00d"}]"#,
        )
        .unwrap();
        load_or_init_state(devices.clone()).unpair("tok").unwrap();
        assert_eq!(
            load_or_init_state(devices).release_reply("tok").as_deref(),
            Some(r#"{"release_code":"f00d"}"#)
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn pairing_hands_out_a_fresh_release_code_and_keeps_it() {
        let dir = std::env::temp_dir().join(format!("opg-pair-code-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let s = std::sync::Arc::new(Mutex::new(load_or_init_state(
            dir.join("paired-devices.json"),
        )));
        let code = s.lock().unwrap().code.clone();
        let body = format!(r#"{{"code":"{code}","device_name":"Pixel"}}"#);
        let mut reply = String::new();
        std::io::Read::read_to_string(
            &mut handle_pair(&s, &body, "127.0.0.1").into_reader(),
            &mut reply,
        )
        .unwrap();
        let reply: serde_json::Value = serde_json::from_str(&reply).unwrap();
        let sent = reply["release_code"].as_str().unwrap();
        assert_eq!(sent.len(), 32);
        assert_ne!(sent, reply["token"].as_str().unwrap());
        assert_eq!(s.lock().unwrap().devices[0].release_code, sent);
        let _ = fs::remove_dir_all(&dir);
    }

    fn pairing_dir(name: &str) -> PathBuf {
        if let Ok(dir) = std::env::var("OPG_TEST_STATE_DIR") {
            let dir = PathBuf::from(dir);
            fs::create_dir_all(&dir).unwrap();
            return dir;
        }
        let dir = std::env::temp_dir().join(format!("opg-lockout-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_pairing_lockout_survives_a_dashboard_restart() {
        let dir = pairing_dir("survive");
        let f = dir.join("paired-devices.json");
        let s = std::sync::Arc::new(Mutex::new(load_or_init_state(f.clone())));
        s.lock().unwrap().code = "123456".into(); // real code; the attempts below never match it
        for _ in 0..MAX_FAILED_ATTEMPTS {
            handle_pair(&s, r#"{"code":"000000"}"#, "127.0.0.1");
        }
        assert!(s.lock().unwrap().lockout.is_locked("127.0.0.1", now_secs()));
        // Restart: a fresh state built from the same files must still be locked.
        let reloaded = load_or_init_state(f);
        assert!(
            reloaded.lockout.is_locked("127.0.0.1", now_secs()),
            "lockout reset on restart"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_successful_pair_clears_the_persisted_attempts() {
        let dir = pairing_dir("reset");
        let f = dir.join("paired-devices.json");
        let s = std::sync::Arc::new(Mutex::new(load_or_init_state(f.clone())));
        let code = s.lock().unwrap().code.clone();
        handle_pair(&s, r#"{"code":"nope"}"#, "127.0.0.1"); // one wrong guess, persisted
        handle_pair(&s, &format!(r#"{{"code":"{code}"}}"#), "127.0.0.1"); // success clears it
        let reloaded = load_or_init_state(f);
        assert!(reloaded.lockout.sources.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }
}
