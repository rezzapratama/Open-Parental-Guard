use crate::pairing::SharedPairingState;
use opg_core::policy::model::{DowntimeSchedule, EnforcementFailure};
use opg_core::webfilter::catalog::{AppCatalog, AppCatalogEntry, AppSelection};
use opg_core::webfilter::filterlist::{self, FilterSubscription, ImportReport};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::sync::Mutex;

const EARTH_RADIUS_M: f64 = 6_371_000.0;
const MAX_GEOFENCE_EVENTS: usize = 200;
const MINUTES_PER_DAY: u64 = 1440;
/// A fix dated further ahead than this is treated as a clock error and stored at `now`.
const MAX_CLOCK_AHEAD_MS: u64 = 24 * 60 * 60 * 1000;
/// Expired location records are pruned at most this often.
const LOCATION_PRUNE_INTERVAL_MS: u64 = 60 * 60 * 1000;
/// Stored SOS alerts kept; the banner reads the newest.
const MAX_SOS_ALERTS: usize = 50;
/// Per device, per log (calls, SMS); and for keyword alerts, across devices.
const MAX_LOG_ENTRIES: usize = 500;
const MAX_EXCEPTION_REQUESTS: usize = 100;
const MAX_DATA_USAGE_ENTRIES: usize = 200;
/// Keyword alerts from one push shown one by one; the rest as one summary line.
const MAX_NOTIFIED_ALERTS: usize = 3;

/// One device's trailing-7-day activity: package -> total foreground ms over the week.
pub type WeeklyUsage = HashMap<String, u64>;

/// A device location fix, as the agent reports it in /status.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Location {
    pub lat: f64,
    pub lon: f64,
    #[serde(default)]
    pub accuracy_m: f64,
    /// Fix time, unix seconds (device clock).
    #[serde(default)]
    pub time: u64,
    /// false when the device reported a mock provider; older agents omit it.
    #[serde(default = "trusted_default")]
    pub trusted: bool,
}

fn trusted_default() -> bool {
    true
}

/// Incoming-call rules the phones enforce (the agent's CallGuardService). Numbers are
/// kept as the parent typed them; the phone compares their digits.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct CallRules {
    pub blocked: Vec<String>,
    pub allowed: Vec<String>,
    /// Only `allowed` numbers may ring; hidden numbers are rejected too.
    pub allowed_only: bool,
}

/// Sensitive monitoring the parent has switched on (sec2). Each is off until the parent
/// confirms its disclosure in the dashboard. The phone collects nothing for an off one and
/// lists the on ones in a notice the child always sees.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Capabilities {
    pub location: bool,
    /// Call log, SMS log (never message text) and contacts.
    pub comms: bool,
    pub keywords: bool,
    /// Web filter; domain history also needs web_history.
    #[serde(default)]
    pub web: bool,
    /// Store the domains the filter sees.
    #[serde(default)]
    pub web_history: bool,
    /// Per-app notification counts and mute state; never the notification content.
    #[serde(default)]
    pub notifications: bool,
    /// Per-app mobile and Wi-Fi bytes; never the traffic content.
    #[serde(default)]
    pub data_usage: bool,
}

/// A circular geofence the parent defines on the dashboard; identified by name.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Zone {
    pub name: String,
    pub lat: f64,
    pub lon: f64,
    pub radius_m: f64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct GeofenceEvent {
    pub token: String,
    pub zone: String,
    /// true = entered the zone, false = left it.
    pub entered: bool,
    pub timestamp: u64,
}

/// A zone transition the phone evaluated itself, as it arrives in /status.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct PhoneGeofenceEvent {
    pub zone: String,
    pub entered: bool,
    #[serde(default)]
    pub time: u64,
}

/// An SOS as the phone sends it, with the last fix when one exists.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct PhoneSos {
    pub id: String,
    #[serde(default)]
    pub time: u64,
    #[serde(default)]
    pub lat: Option<f64>,
    #[serde(default)]
    pub lon: Option<f64>,
}

/// One aggregated domain visit from the phone.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct PhoneDomainVisit {
    pub domain: String,
    #[serde(default)]
    pub count: u32,
    #[serde(default)]
    pub time: u64,
}

/// One stored domain visit, as the dashboard list shows it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct DomainEntry {
    pub id: String,
    pub token: String,
    pub domain: String,
    pub count: u32,
    pub time: u64,
}

/// A stored SOS, newest first.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct SosAlert {
    pub id: String,
    pub token: String,
    pub time: u64,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
}

/// One call-log row as the agent reports it: who, when, how long. Never audio.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct CallEntry {
    pub number: String,
    /// The contact name the phone cached for the number; empty if unknown.
    #[serde(default)]
    pub name: String,
    /// incoming, outgoing, missed, rejected, blocked, voicemail or other.
    pub kind: String,
    pub time_ms: u64,
    #[serde(default)]
    pub duration_s: u64,
}

/// One SMS row. There is no field for message text: serde drops one if sent.
pub use opg_core::events::SmsMeta as SmsEntry;

/// One per-app notification summary from the phone: package, count, mute state.
/// There is no field for the title or text.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct PhoneNotification {
    pub package: String,
    #[serde(default)]
    pub count: u32,
    #[serde(default)]
    pub muted: bool,
    #[serde(default)]
    pub time_ms: u64,
}

/// A stored notification summary, as the dashboard shows it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct NotificationEntry {
    #[serde(default)]
    pub token: String,
    pub package: String,
    pub count: u32,
    pub muted: bool,
    pub time: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Contact {
    pub name: String,
    pub number: String,
}

/// A device's call log, SMS log and contact list.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Comms {
    #[serde(default)]
    pub calls: Vec<CallEntry>,
    #[serde(default)]
    pub sms: Vec<SmsEntry>,
    #[serde(default)]
    pub contacts: Vec<Contact>,
    #[serde(default)]
    pub blocked_attempts: Vec<opg_core::events::blocked::BlockedAttempt>,
}

/// A watched word the phone found. There is no field for the text around it:
/// serde drops one if sent.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct KeywordAlert {
    /// The device it came from. Overwritten with the pushing device's token on
    /// receipt, so a phone can't file alerts under another device.
    #[serde(default)]
    pub token: String,
    pub keyword: String,
    /// typed, seen, sms-received or sms-sent.
    pub kind: String,
    /// Package the word was typed or seen in; empty for an SMS.
    #[serde(default)]
    pub app: String,
    /// The SMS sender or recipient; empty otherwise.
    #[serde(default)]
    pub address: String,
    pub time_ms: u64,
}

/// Permintaan pengecualian dari anak. Orang tua memutuskan dengan kredensial
/// dashboard; isi hanya kategori dan paket, tidak ada URL atau isi layar.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ExceptionRequest {
    /// The device it came from. Overwritten with the pushing device's token on receipt.
    #[serde(default)]
    pub token: String,
    pub id: String,
    #[serde(rename = "package", default)]
    pub package: String,
    pub reason: String,
    pub time_ms: u64,
}

/// One stored location sample, safe to show in the dashboard map.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct LocationEntry {
    pub token: String,
    pub lat: f64,
    pub lon: f64,
    pub accuracy_m: f64,
    pub time_ms: u64,
    pub trusted: bool,
}

/// One app's byte counters for today, as the phone reports them.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct DataUsageEntry {
    #[serde(rename = "package")]
    pub package: String,
    pub mobile_bytes: u64,
    pub wifi_bytes: u64,
    pub time_ms: u64,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct DeviceStatus {
    pub token: String,
    pub foreground_package: String,
    pub timestamp: u64,
    pub usage_today_ms: u64,
    #[serde(default)]
    pub location: Option<Location>,
    /// Zones the device is inside, computed by the dashboard from `location`.
    #[serde(default)]
    pub zones: Vec<String>,
    /// "accessibility", "device_owner" or "device_owner_inactive"; empty from older agents.
    #[serde(default)]
    pub enforcement_tier: String,
    /// Whether the agent's Accessibility service is on; None from older agents.
    #[serde(default)]
    pub accessibility_on: Option<bool>,
    /// Apps the Device Owner tier keeps suspended (blocked, past their limit, or limited
    /// while Accessibility is off).
    #[serde(default)]
    pub paused_packages: Vec<String>,
    /// What the agent could not enforce; the latest push replaces it.
    #[serde(default)]
    pub enforcement_failures: Vec<EnforcementFailure>,
    /// Web filter state from the agent; None from older agents.
    #[serde(default)]
    pub web_status: Option<String>,
}

/// Dashboard state, kept as one encrypted record per old JSON file.
struct StateStore {
    storage: Option<std::sync::Arc<opg_core::Storage>>,
    /// Record id -> payload, as read at open and kept current on each save.
    records: HashMap<String, String>,
    /// Old JSON that could not be moved in, so rules may be incomplete.
    migration_failed: bool,
    /// Rules sources whose record could not be read.
    bad: HashSet<String>,
}

const STATE_DB: &str = "state.db";
const STORAGE_SECRET: &str = "storage.key";
const DEVICE_ID: &str = "local";
const STATE_PREFIX: &str = "state:";
const LEGACY_PREFIX: &str = "legacy-v1:";

fn state_id(name: &str) -> String {
    format!("{STATE_PREFIX}{name}")
}

fn legacy_id(name: &str) -> String {
    format!("{LEGACY_PREFIX}{name}")
}

fn kind_for(name: &str) -> opg_core::RecordKind {
    use opg_core::RecordKind;
    match name {
        "weekly-usage.json" => RecordKind::Report,
        "keyword-alerts.json" => RecordKind::Keyword,
        _ => RecordKind::Event,
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|since| since.as_millis() as u64)
        .unwrap_or(0)
}

/// The dashboard's local key material: generated once, readable only by its user.
fn load_or_create_secret(path: &Path) -> Result<Vec<u8>, String> {
    match fs::read(path) {
        Ok(bytes) if bytes.len() >= 16 => return Ok(bytes),
        Ok(_) => return Err(format!("{} is too short", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("could not read {}: {e}", path.display())),
    }
    let mut secret = vec![0u8; 32];
    getrandom::fill(&mut secret).map_err(|e| format!("no OS randomness: {e}"))?;
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    match options.open(path) {
        Ok(mut file) => {
            use std::io::Write;
            file.write_all(&secret)
                .map_err(|e| format!("could not write {}: {e}", path.display()))?;
            file.sync_all()
                .map_err(|e| format!("could not write {}: {e}", path.display()))?;
            Ok(secret)
        }
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            let bytes =
                fs::read(path).map_err(|e| format!("could not read {}: {e}", path.display()))?;
            if bytes.len() >= 16 {
                Ok(bytes)
            } else {
                Err(format!("{} is too short", path.display()))
            }
        }
        Err(e) => Err(format!("could not create {}: {e}", path.display())),
    }
}

impl StateStore {
    fn open(data_dir: &Path) -> Result<Self, String> {
        let secret = load_or_create_secret(&data_dir.join(STORAGE_SECRET))?;
        let db = data_dir.join(STATE_DB);
        let storage = opg_core::Storage::open(db.to_string_lossy().into_owned(), secret)
            .map_err(|e| format!("could not open {}: {e}", db.display()))?;
        let migration_failed =
            match storage.migrate_legacy_json(data_dir.to_string_lossy().into_owned()) {
                Ok(report) => {
                    if report.skipped > 0 {
                        eprintln!("legacy state migration skipped {} files", report.skipped);
                    }
                    report.skipped > 0
                }
                Err(e) => {
                    eprintln!("legacy state migration failed: {e}");
                    true
                }
            };
        let mut store = Self {
            storage: Some(storage),
            records: HashMap::new(),
            migration_failed,
            bad: HashSet::new(),
        };
        store.reload()?;
        Ok(store)
    }

    /// Re-reads every record, e.g. after an import changed the database.
    fn reload(&mut self) -> Result<(), String> {
        self.records.clear();
        let Some(storage) = &self.storage else {
            return Ok(());
        };
        for kind in opg_core::RecordKind::ALL {
            // Location history is appended directly and can hold thousands of
            // rows; the state map only holds singleton state.
            if kind == opg_core::RecordKind::Location {
                continue;
            }
            let mut offset = 0;
            loop {
                let page = storage
                    .query(kind, 0, u64::MAX, 1000, offset)
                    .map_err(|e| format!("could not read state: {e}"))?;
                let len = page.len();
                for record in page {
                    self.records.insert(record.id, record.payload_json);
                }
                if len < 1000 {
                    break;
                }
                offset += 1000;
            }
        }
        Ok(())
    }

    fn disabled() -> Self {
        Self {
            storage: None,
            records: HashMap::new(),
            migration_failed: false,
            bad: HashSet::new(),
        }
    }

    /// The id already holding this file's data: a migrated one if that is all
    /// there is, otherwise the stable `state:` id.
    fn id_for(&self, name: &str) -> String {
        let id = state_id(name);
        if self.records.contains_key(&id) {
            return id;
        }
        let legacy = legacy_id(name);
        if self.records.contains_key(&legacy) {
            legacy
        } else {
            id
        }
    }

    fn load<T: serde::de::DeserializeOwned + Default>(&self, name: &str) -> (T, bool) {
        let Some(payload) = self.records.get(&self.id_for(name)) else {
            return (T::default(), false);
        };
        let Some(value) = serde_json::from_str::<serde_json::Value>(payload).ok() else {
            return (T::default(), true);
        };
        // New records wrap the state; migrated files wrap it as {"source","value"}.
        if let Some(inner) = value.get("opg_state_v1") {
            return match serde_json::from_value(inner.clone()) {
                Ok(value) => (value, false),
                Err(_) => (T::default(), true),
            };
        }
        if value.get("source").is_some() {
            return match value.get("value").cloned().map(serde_json::from_value) {
                Some(Ok(value)) => (value, false),
                _ => (T::default(), true),
            };
        }
        match serde_json::from_value(value) {
            Ok(value) => (value, false),
            Err(_) => (T::default(), true),
        }
    }

    /// Loads one of the eight /rules sources and tracks whether it is readable.
    fn load_rules<T: serde::de::DeserializeOwned + Default>(&mut self, name: &str) -> T {
        let (value, bad) = self.load(name);
        if bad {
            self.bad.insert(name.to_string());
        } else {
            self.bad.remove(name);
        }
        value
    }

    fn save<T: Serialize>(&mut self, name: &str, value: &T) -> Result<(), String> {
        let storage = self
            .storage
            .as_ref()
            .ok_or("Could not save: the state store is not open.")?;
        // The store only accepts a JSON object, so the state rides under one key.
        let payload = serde_json::to_string(&serde_json::json!({ "opg_state_v1": value }))
            .map_err(|e| format!("Could not save: {e}"))?;
        let id = self.id_for(name);
        let record = opg_core::RecordInput {
            id: id.clone(),
            kind: kind_for(name),
            device_id: DEVICE_ID.into(),
            occurred_at_ms: now_ms(),
            payload_json: payload.clone(),
        };
        if self.records.contains_key(&id) {
            storage
                .update(record)
                .map_err(|e| format!("Could not save: {e}"))?;
        } else {
            storage
                .append(record)
                .map_err(|e| format!("Could not save: {e}"))?;
        }
        self.records.insert(id, payload);
        // A successful rewrite clears the unreadable mark for this source.
        self.bad.remove(name);
        Ok(())
    }

    /// Reads one stored source without marking it bad; `None` means missing or
    /// unreadable.
    fn load_opt<T: serde::de::DeserializeOwned>(&self, name: &str) -> Option<T> {
        let payload = self.records.get(&self.id_for(name))?;
        let value = serde_json::from_str::<serde_json::Value>(payload).ok()?;
        serde_json::from_value(value.get("opg_state_v1")?.clone()).ok()
    }

    /// Names of chunk records for one filter subscription.
    fn filter_chunk_names(&self, id: &str) -> Vec<String> {
        let prefix = format!("filter-{id}.d");
        let mut names: Vec<String> = self
            .records
            .keys()
            .filter_map(|record| record.strip_prefix(STATE_PREFIX))
            .filter(|name| name.starts_with(&prefix))
            .map(str::to_string)
            .collect();
        names.sort();
        names
    }

    /// Names of stored filter subscriptions, sorted.
    fn filter_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .records
            .keys()
            .filter_map(|id| id.strip_prefix(STATE_PREFIX))
            .filter(|name| {
                name.starts_with("filter-") && name.ends_with(".json") && !name.contains(".d")
            })
            .map(str::to_string)
            .collect();
        names.sort();
        names
    }

    /// Deletes one stored source and its in-memory copy.
    fn delete(&mut self, name: &str) -> Result<(), String> {
        let id = self.id_for(name);
        if let Some(storage) = &self.storage {
            storage.delete(id.clone()).map_err(|e| e.to_string())?;
        }
        self.records.remove(&id);
        self.bad.remove(name);
        Ok(())
    }
}

impl Default for StateStore {
    fn default() -> Self {
        Self::disabled()
    }
}

/// Ringkasan pratinjau impor filter.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FilterPreview {
    pub hash: String,
    pub size: usize,
    pub blocked: usize,
    pub duplicate_of: Option<String>,
    pub report: ImportReport,
}

/// Metadata langganan; domain disimpan terpisah per potongan agar tiap
/// record tetap di bawah batas 64 KiB penyimpanan.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct FilterMeta {
    id: String,
    version: u32,
    name: String,
    source_label: String,
    imported_at_ms: u64,
    hash: String,
    enabled: bool,
    #[serde(default)]
    category: String,
    report: ImportReport,
    generation: u64,
    chunks: u32,
}

impl FilterMeta {
    fn into_subscription(self, blocked: Vec<String>) -> FilterSubscription {
        FilterSubscription {
            id: self.id,
            version: self.version,
            name: self.name,
            source_label: self.source_label,
            imported_at_ms: self.imported_at_ms,
            hash: self.hash,
            enabled: self.enabled,
            category: if self.category.is_empty() {
                "filter".to_string()
            } else {
                self.category
            },
            blocked,
            report: self.report,
        }
    }
}

/// Domain per potongan. Domain maksimal 253 karakter, jadi 200 domain
/// tetap di bawah 64 KiB payload.
const FILTER_CHUNK_DOMAINS: usize = 200;

fn filter_meta_name(id: &str) -> String {
    format!("filter-{id}.json")
}

fn filter_chunk_name(id: &str, generation: u64, index: u32) -> String {
    format!("filter-{id}.d{generation}.{index}.json")
}

/// ID berikutnya untuk langganan filter, mis. `flt_03`.
fn next_filter_id(subscriptions: &[FilterSubscription]) -> String {
    let last = subscriptions
        .iter()
        .filter_map(|s| s.id.strip_prefix("flt_")?.parse::<u32>().ok())
        .max()
        .unwrap_or(0);
    format!("flt_{:02}", last + 1)
}

#[derive(Default)]
pub struct SyncState {
    pub blocked_packages: Vec<String>,
    /// Domains (and their subdomains) to block in-browser.
    pub blocked_domains: Vec<String>,
    /// Aplikasi kustom yang ditambahkan orang tua.
    pub custom_apps: Vec<AppCatalogEntry>,
    /// Aplikasi dan kategori yang dipilih untuk diblokir.
    pub app_selection: AppSelection,
    /// Berkas filter yang diimpor, satu record per langganan.
    pub filter_subscriptions: Vec<FilterSubscription>,
    /// Package -> allowed minutes of foreground use per day.
    pub time_limits: HashMap<String, u64>,
    /// Pengecualian sementara per aplikasi, ikut dikirim ke perangkat anak.
    pub app_exceptions: Vec<opg_core::policy::exception::TemporaryException>,
    /// Last-known status per device, keyed by pairing token. Not persisted:
    /// it's a live snapshot, stale on restart is fine.
    pub statuses: HashMap<String, DeviceStatus>,
    /// Weekly per-app usage per device (token -> WeeklyUsage). Persisted so the
    /// report survives a dashboard restart even while the phone is offline; the
    /// agent re-pushes the full 7-day snapshot on every status sync.
    pub weekly_usage: HashMap<String, WeeklyUsage>,
    pub zones: Vec<Zone>,
    /// Zone names each device was last seen inside; drives enter/exit events.
    /// shortcut: not persisted, so the first sighting after a dashboard restart
    /// re-seeds it silently (no events); persist it if restarts must not miss a transition.
    presence: HashMap<String, HashSet<String>>,
    pub geofence_events: Vec<GeofenceEvent>,
    /// SMS fallback number the parent configured for SOS; empty = none.
    pub emergency_contact: String,
    /// SOS alerts received from phones, newest first. Capped.
    pub sos_alerts: Vec<SosAlert>,
    /// Last time expired location records were pruned from storage.
    last_prune_ms: u64,
    /// Call/SMS log and contacts per device (token -> Comms), persisted. The logs
    /// are merged rather than replaced, so a call deleted on the phone stays visible.
    pub comms: HashMap<String, Comms>,
    /// Words and phrases the phones alert on (matched on the phone, whole words).
    pub keywords: Vec<String>,
    /// Keyword alerts from all devices, newest first, persisted.
    pub keyword_alerts: Vec<KeywordAlert>,
    /// Exception requests from children waiting for a parent decision, persisted.
    pub exception_requests: Vec<ExceptionRequest>,
    /// Parent-visible policy change log, persisted.
    pub audit_log: opg_core::events::audit::AuditLog,
    /// Latest per-app data usage per device, persisted.
    pub data_usage: HashMap<String, Vec<DataUsageEntry>>,
    /// Running block counts per category per device, persisted.
    pub blocked_categories: HashMap<String, HashMap<String, u32>>,
    /// Recorded guardian consent for silent mode, persisted.
    pub silent_mode_consent: Option<opg_core::ConsentRecord>,
    /// Recorded guardian consent for AI-chat screenshot evidence, persisted.
    pub chat_evidence_consent: Option<opg_core::ConsentRecord>,
    /// Recorded guardian consent to reveal one message body on request.
    pub message_content_consent: Option<opg_core::ConsentRecord>,
    /// Recorded guardian consent for camera, microphone, or screen sessions.
    pub remote_session_consent: Option<opg_core::ConsentRecord>,
    /// One pending remote session request, persisted until answered or expired.
    pub remote_request: Option<opg_core::events::remote::RemoteRequest>,
    /// The last media frame, memory only; dropped on view, lock, or restart.
    pub remote_frame: Option<opg_core::events::remote::RemoteFrame>,
    /// Parent asked to delete AI-chat evidence older than this time.
    pub chat_evidence_wipe_before_ms: u64,
    /// One pending request to reveal one message, persisted until answered or expired.
    pub content_request: Option<opg_core::events::content::ContentRequest>,
    /// Revealed bodies, memory only; dropped on view, lock, or restart.
    pub content_results: HashMap<String, opg_core::events::content::ContentResult>,
    pub call_rules: CallRules,
    pub capabilities: Capabilities,
    /// Latest per-package notification summary per device (token -> entries), persisted.
    pub notifications: HashMap<String, Vec<NotificationEntry>>,
    /// Daily windows when most apps are blocked; the shared engine validates each one.
    pub downtime: Vec<DowntimeSchedule>,
    /// Packages exempt from downtime only (never from blocks or time limits).
    pub always_allowed: Vec<String>,
    /// Encrypted records that replace the old JSON files.
    store: StateStore,
}

/// Saves a parent's change, and only then keeps it: what the phones are sent must
/// survive a restart, and a failed save leaves the old rules both on disk and in force.
fn save_then_keep<T: Serialize>(
    store: &mut StateStore,
    name: &str,
    value: T,
    field: &mut T,
) -> Result<(), String> {
    store.save(name, &value)?;
    *field = value;
    Ok(())
}

impl SyncState {
    pub fn set_blocked_packages(&mut self, packages: Vec<String>) -> Result<(), String> {
        save_then_keep(
            &mut self.store,
            "rules.json",
            packages,
            &mut self.blocked_packages,
        )
    }

    pub fn set_blocked_domains(&mut self, domains: Vec<String>) -> Result<(), String> {
        save_then_keep(
            &mut self.store,
            "blocked-domains.json",
            domains,
            &mut self.blocked_domains,
        )
    }

    /// Katalog gabungan: bawaan plus aplikasi kustom. Gagal bila ada ID duplikat
    /// atau domain tidak valid, sehingga /rules berhenti daripada diam-diam
    /// menghapus blokir.
    pub fn catalog(&self) -> Result<AppCatalog, String> {
        let mut entries = AppCatalog::bundled().entries().to_vec();
        entries.extend(self.custom_apps.iter().cloned());
        entries.sort_by(|a, b| a.id.cmp(&b.id));
        AppCatalog::from_entries(1, entries).map_err(|e| e.to_string())
    }

    pub fn set_app_selection(&mut self, mut selection: AppSelection) -> Result<(), String> {
        selection.blocked_apps.sort();
        selection.blocked_apps.dedup();
        selection.blocked_categories.sort();
        selection.blocked_categories.dedup();
        save_then_keep(
            &mut self.store,
            "app-selection.json",
            selection,
            &mut self.app_selection,
        )
    }

    pub fn set_custom_apps(&mut self, mut entries: Vec<AppCatalogEntry>) -> Result<(), String> {
        entries.sort_by(|a, b| a.id.cmp(&b.id));
        let mut all = AppCatalog::bundled().entries().to_vec();
        all.extend(entries.iter().cloned());
        AppCatalog::from_entries(1, all).map_err(|e| e.to_string())?;
        save_then_keep(
            &mut self.store,
            "custom-apps.json",
            entries,
            &mut self.custom_apps,
        )
    }

    pub fn save_custom_app(&mut self, entry: AppCatalogEntry) -> Result<(), String> {
        let mut entries = self.custom_apps.clone();
        entries.retain(|e| e.id != entry.id);
        entries.push(entry);
        self.set_custom_apps(entries)
    }

    pub fn delete_custom_app(&mut self, id: String) -> Result<(), String> {
        let mut entries = self.custom_apps.clone();
        entries.retain(|e| e.id != id);
        self.set_custom_apps(entries)
    }

    /// Domain efektif: blokir manual, katalog terpilih, dan langganan aktif.
    /// Hasil terurut dan unik; tidak ada langganan yang dapat menghapus domain.
    pub fn effective_domains(&self) -> Result<Vec<String>, String> {
        let mut domains = self.blocked_domains.clone();
        domains.extend(self.catalog()?.expand(&self.app_selection));
        for subscription in &self.filter_subscriptions {
            if subscription.enabled {
                domains.extend(subscription.blocked.iter().cloned());
            }
        }
        domains.sort();
        domains.dedup();
        if domains.len() > filterlist::MAX_EFFECTIVE_DOMAINS {
            return Err("too many effective domains".into());
        }
        Ok(domains)
    }

    /// Label kategori per domain efektif. Urutan menang: manual, katalog, langganan.
    pub fn effective_domain_categories(&self) -> Result<HashMap<String, String>, String> {
        let mut categories = HashMap::new();
        for subscription in &self.filter_subscriptions {
            if !subscription.enabled {
                continue;
            }
            let label = if subscription.category.is_empty() {
                "filter"
            } else {
                subscription.category.as_str()
            };
            for domain in &subscription.blocked {
                categories.insert(domain.clone(), label.to_string());
            }
        }
        for (domain, label) in self.catalog()?.expand_categories(&self.app_selection) {
            categories.insert(domain, label);
        }
        for domain in &self.blocked_domains {
            categories.insert(domain.clone(), "manual".to_string());
        }
        Ok(categories)
    }

    /// Muat metadata dan potongan domain. Record rusak ditandai dan dilewati.
    fn load_filters(&mut self) {
        for name in self.store.filter_names() {
            let Some(meta) = self.store.load_opt::<FilterMeta>(&name) else {
                self.store.bad.insert(name);
                continue;
            };
            let mut blocked = Vec::new();
            let mut complete = true;
            for index in 0..meta.chunks {
                let chunk = filter_chunk_name(&meta.id, meta.generation, index);
                match self.store.load_opt::<Vec<String>>(&chunk) {
                    Some(domains) => blocked.extend(domains),
                    None => {
                        complete = false;
                        break;
                    }
                }
            }
            if !complete {
                self.store.bad.insert(name);
                continue;
            }
            self.filter_subscriptions
                .push(meta.into_subscription(blocked));
        }
    }

    /// Tulis potongan generasi baru, lalu metadata, lalu hapus generasi lama.
    fn save_filter(&mut self, subscription: &FilterSubscription) -> Result<(), String> {
        let meta_name = filter_meta_name(&subscription.id);
        let generation = self
            .store
            .load_opt::<FilterMeta>(&meta_name)
            .map(|meta| meta.generation + 1)
            .unwrap_or(1);
        let chunks: Vec<&[String]> = subscription.blocked.chunks(FILTER_CHUNK_DOMAINS).collect();
        for (index, chunk) in chunks.iter().enumerate() {
            let index = u32::try_from(index).map_err(|_| "too many filter chunks")?;
            self.store.save(
                &filter_chunk_name(&subscription.id, generation, index),
                chunk,
            )?;
        }
        self.store.save(
            &meta_name,
            &FilterMeta {
                id: subscription.id.clone(),
                version: subscription.version,
                name: subscription.name.clone(),
                source_label: subscription.source_label.clone(),
                imported_at_ms: subscription.imported_at_ms,
                hash: subscription.hash.clone(),
                enabled: subscription.enabled,
                category: subscription.category.clone(),
                report: subscription.report.clone(),
                generation,
                chunks: u32::try_from(chunks.len()).map_err(|_| "too many filter chunks")?,
            },
        )?;
        let current = format!("filter-{}.d{generation}.", subscription.id);
        for name in self.store.filter_chunk_names(&subscription.id) {
            if !name.starts_with(&current) {
                self.store.delete(&name)?;
            }
        }
        Ok(())
    }

    /// Hapus metadata dan semua potongannya.
    fn delete_filter(&mut self, id: &str) -> Result<(), String> {
        for name in self.store.filter_chunk_names(id) {
            self.store.delete(&name)?;
        }
        self.store.delete(&filter_meta_name(id))
    }

    /// Ukuran payload `/rules` yang akan dikirim.
    pub fn rules_payload_size(&self) -> Result<usize, String> {
        let device = self
            .content_request
            .as_ref()
            .map(|r| r.device.as_str())
            .unwrap_or("");
        Ok(try_rules_json(self, device)?.len())
    }

    /// Ringkasan berkas filter tanpa menyimpan apa pun.
    pub fn preview_filter_import(&self, path: &str) -> Result<FilterPreview, String> {
        let input = fs::read(path).map_err(|e| format!("could not read filter file: {e}"))?;
        let parsed = filterlist::parse_filter(&input).map_err(|e| e.to_string())?;
        let hash = filterlist::content_hash(&input);
        Ok(FilterPreview {
            duplicate_of: filterlist::find_by_hash(&self.filter_subscriptions, &hash)
                .map(|s| s.id.clone()),
            hash,
            size: input.len(),
            blocked: parsed.blocked.len(),
            report: parsed.report,
        })
    }

    /// Simpan hasil impor. Hash yang sama ditolak kecuali `replace`.
    pub fn apply_filter_import(
        &mut self,
        path: &str,
        name: &str,
        category: &str,
        replace: bool,
    ) -> Result<FilterSubscription, String> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 64 {
            return Err("filter name must be 1-64 characters".into());
        }
        let category = category.trim();
        if category.chars().count() > 32 {
            return Err("filter category must be at most 32 characters".into());
        }
        let input = fs::read(path).map_err(|e| format!("could not read filter file: {e}"))?;
        let parsed = filterlist::parse_filter(&input).map_err(|e| e.to_string())?;
        let hash = filterlist::content_hash(&input);
        let existing = filterlist::find_by_hash(&self.filter_subscriptions, &hash);

        let (id, enabled) = match existing {
            Some(subscription) if !replace => {
                return Err(format!(
                    "this filter is already imported as {}",
                    subscription.id
                ));
            }
            Some(subscription) => (subscription.id.clone(), subscription.enabled),
            None => {
                if self.filter_subscriptions.len() >= filterlist::MAX_SUBSCRIPTIONS {
                    return Err("at most 8 filter subscriptions".into());
                }
                (next_filter_id(&self.filter_subscriptions), true)
            }
        };

        let source_label = Path::new(path)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_string());
        let subscription = FilterSubscription {
            id: id.clone(),
            version: filterlist::SCHEMA_VERSION,
            name: name.to_string(),
            source_label,
            imported_at_ms: now_ms(),
            hash,
            enabled,
            category: if category.is_empty() {
                "filter".to_string()
            } else {
                category.to_string()
            },
            blocked: parsed.blocked,
            report: parsed.report,
        };
        self.save_filter(&subscription)?;
        self.filter_subscriptions.retain(|s| s.id != id);
        self.filter_subscriptions.push(subscription.clone());
        self.filter_subscriptions.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(subscription)
    }

    /// Aktifkan atau nonaktifkan satu langganan.
    pub fn set_filter_subscription_enabled(
        &mut self,
        id: &str,
        enabled: bool,
    ) -> Result<(), String> {
        let mut subscription = self
            .filter_subscriptions
            .iter()
            .find(|s| s.id == id)
            .cloned()
            .ok_or("filter subscription not found")?;
        subscription.enabled = enabled;
        self.save_filter(&subscription)?;
        if let Some(slot) = self.filter_subscriptions.iter_mut().find(|s| s.id == id) {
            *slot = subscription;
        }
        Ok(())
    }

    /// Hapus satu langganan. Tidak ada langganan dengan ID itu berarti sukses.
    pub fn delete_filter_subscription(&mut self, id: &str) -> Result<(), String> {
        if !self.filter_subscriptions.iter().any(|s| s.id == id) {
            return Ok(());
        }
        self.delete_filter(id)?;
        self.filter_subscriptions.retain(|s| s.id != id);
        Ok(())
    }

    pub fn export_app_catalog(&self) -> Result<String, String> {
        let value = serde_json::json!({"version": 1, "entries": self.custom_apps});
        serde_json::to_string_pretty(&value).map_err(|e| e.to_string())
    }

    pub fn import_app_catalog(&mut self, json: &str) -> Result<usize, String> {
        let catalog = AppCatalog::parse(json).map_err(|e| e.to_string())?;
        let count = catalog.entries().len();
        self.set_custom_apps(catalog.entries().to_vec())?;
        Ok(count)
    }

    /// A limit over a day's 1440 minutes would also overflow the phone's Int.
    pub fn set_time_limits(&mut self, limits: HashMap<String, u64>) -> Result<(), String> {
        if limits.values().any(|&m| m > MINUTES_PER_DAY) {
            return Err(format!(
                "A daily limit can be at most {MINUTES_PER_DAY} minutes."
            ));
        }
        save_then_keep(
            &mut self.store,
            "time-limits.json",
            limits,
            &mut self.time_limits,
        )
    }

    /// Beri pengecualian sementara (maksimal 60 menit) untuk satu aplikasi.
    pub fn grant_app_exception(&mut self, package: String, minutes: u64) -> Result<(), String> {
        let now = now_ms();
        let exception = opg_core::policy::exception::TemporaryException::grant(
            &package,
            now,
            minutes.saturating_mul(60_000),
        )
        .map_err(|e| e.to_string())?;
        let mut next: Vec<_> = self
            .app_exceptions
            .iter()
            .filter(|e| e.expires_at_ms > now && e.package != package)
            .cloned()
            .collect();
        next.push(exception);
        save_then_keep(
            &mut self.store,
            "app-exceptions.json",
            next,
            &mut self.app_exceptions,
        )
    }

    /// Hapus semua pengecualian sementara.
    pub fn clear_app_exceptions(&mut self) -> Result<(), String> {
        save_then_keep(
            &mut self.store,
            "app-exceptions.json",
            Vec::new(),
            &mut self.app_exceptions,
        )
    }

    /// True while silent mode has active, recorded guardian consent.
    pub fn silent_mode(&self) -> bool {
        opg_core::silent_mode_active(self.silent_mode_consent.as_ref(), now_ms())
    }

    /// Turns silent mode on (recording consent) or off (revoking it).
    /// The dashboard lock is the required parent credential.
    pub fn set_silent_mode(&mut self, enabled: bool) -> Result<(), String> {
        let now = now_ms();
        let next = if enabled {
            Some(opg_core::grant_silent_mode(true, now).map_err(|e| e.to_string())?)
        } else {
            self.silent_mode_consent.as_mut().map(|consent| {
                opg_core::revoke_silent_mode(consent, now);
                consent.clone()
            })
        };
        save_then_keep(
            &mut self.store,
            "silent-mode.json",
            next,
            &mut self.silent_mode_consent,
        )
    }

    /// True while AI-chat evidence has active, recorded consent.
    pub fn chat_evidence(&self) -> bool {
        opg_core::media::evidence::capture_allowed(
            self.chat_evidence_consent.as_ref(),
            true,
            now_ms(),
        )
    }

    /// Turns AI-chat evidence on (recording consent) or off (revoking it).
    pub fn set_chat_evidence(&mut self, enabled: bool) -> Result<(), String> {
        let now = now_ms();
        let next = if enabled {
            Some(
                opg_core::grant_consent(opg_core::ConsentKind::ChatEvidence, true, now)
                    .map_err(|e| e.to_string())?,
            )
        } else {
            self.chat_evidence_consent.as_mut().map(|consent| {
                consent.revoke(now);
                consent.clone()
            })
        };
        save_then_keep(
            &mut self.store,
            "chat-evidence.json",
            next,
            &mut self.chat_evidence_consent,
        )
    }

    /// Asks the phone to delete all AI-chat evidence captured so far.
    /// Returns the cutoff time; applying the same rules again is harmless.
    pub fn wipe_chat_evidence(&mut self) -> Result<u64, String> {
        let now = now_ms();
        save_then_keep(
            &mut self.store,
            "chat-evidence-wipe.json",
            now,
            &mut self.chat_evidence_wipe_before_ms,
        )?;
        Ok(now)
    }

    /// True while message-content access has active, recorded consent.
    pub fn message_content_consent(&self) -> bool {
        matches!(
            self.message_content_consent.as_ref(),
            Some(c) if c.kind == opg_core::ConsentKind::MessageContent && c.is_active(now_ms())
        )
    }

    /// Turns message-content access on (recording consent) or off (revoking it).
    pub fn set_message_content_consent(&mut self, enabled: bool) -> Result<(), String> {
        let now = now_ms();
        let next = if enabled {
            Some(
                opg_core::grant_consent(opg_core::ConsentKind::MessageContent, true, now)
                    .map_err(|e| e.to_string())?,
            )
        } else {
            self.message_content_consent.as_mut().map(|consent| {
                consent.revoke(now);
                consent.clone()
            })
        };
        save_then_keep(
            &mut self.store,
            "message-content.json",
            next,
            &mut self.message_content_consent,
        )
    }

    /// True while remote sessions have active, recorded consent.
    pub fn remote_session_consent(&self) -> bool {
        matches!(
            self.remote_session_consent.as_ref(),
            Some(c) if c.kind == opg_core::ConsentKind::RemoteSession && c.is_active(now_ms())
        )
    }

    /// Turns remote sessions on (recording consent) or off (revoking them).
    pub fn set_remote_session_consent(&mut self, enabled: bool) -> Result<(), String> {
        let now = now_ms();
        let next = if enabled {
            Some(
                opg_core::grant_consent(opg_core::ConsentKind::RemoteSession, true, now)
                    .map_err(|e| e.to_string())?,
            )
        } else {
            self.remote_session_consent.as_mut().map(|consent| {
                consent.revoke(now);
                consent.clone()
            })
        };
        save_then_keep(
            &mut self.store,
            "remote-session.json",
            next,
            &mut self.remote_session_consent,
        )
    }

    /// Queues one remote session for one device. A newer request replaces an older one.
    pub fn start_remote_session(
        &mut self,
        device: &str,
        kind: &str,
    ) -> Result<opg_core::events::remote::RemoteRequest, String> {
        if !self.remote_session_consent() {
            return Err("Remote sessions are off.".into());
        }
        let now = now_ms();
        let request =
            opg_core::events::remote::RemoteRequest::new(&format!("rem_{now}"), device, kind, now)
                .map_err(|e| e.to_string())?;
        save_then_keep(
            &mut self.store,
            "remote-request.json",
            Some(request.clone()),
            &mut self.remote_request,
        )?;
        Ok(request)
    }

    /// Stops asking the phone for media.
    pub fn stop_remote_session(&mut self) -> Result<(), String> {
        save_then_keep(
            &mut self.store,
            "remote-request.json",
            None,
            &mut self.remote_request,
        )
    }

    /// Accepts one frame only for the pending request. The media stays in memory.
    pub fn record_remote_frame(
        &mut self,
        frame: opg_core::events::remote::RemoteFrame,
    ) -> Result<(), String> {
        let Some(request) = self.remote_request.as_ref() else {
            return Err("No pending remote request.".into());
        };
        if request.id != frame.id {
            return Err("Remote frame does not match the pending request.".into());
        }
        frame.validate().map_err(|e| e.to_string())?;
        self.remote_frame = Some(frame);
        Ok(())
    }

    /// Hands the frame to the page once, then forgets it.
    pub fn take_remote_frame(&mut self, id: &str) -> Option<opg_core::events::remote::RemoteFrame> {
        let matches = self
            .remote_frame
            .as_ref()
            .map(|f| f.id == id)
            .unwrap_or(false);
        if matches {
            self.remote_frame.take()
        } else {
            None
        }
    }

    /// Queues one request to reveal one message. A newer request replaces an
    /// older one, so at most one is pending per device.
    pub fn request_content(
        &mut self,
        device: &str,
        kind: opg_core::events::content::ContentKind,
        record_id: &str,
    ) -> Result<opg_core::events::content::ContentRequest, String> {
        if !self.message_content_consent() {
            return Err("Content access is off.".into());
        }
        let now = now_ms();
        let request = opg_core::events::content::ContentRequest::new(
            &format!("req_{now}"),
            device,
            kind,
            record_id,
            now,
        )
        .map_err(|e| e.to_string())?;
        save_then_keep(
            &mut self.store,
            "content-request.json",
            Some(request.clone()),
            &mut self.content_request,
        )?;
        Ok(request)
    }

    /// Accepts a revealed body only for the pending request. The body stays in
    /// memory and is never written to disk.
    pub fn record_content_result(
        &mut self,
        result: opg_core::events::content::ContentResult,
    ) -> Result<(), String> {
        let Some(request) = self.content_request.clone() else {
            return Err("No pending content request.".into());
        };
        if request.id != result.id {
            return Err("Content result does not match the pending request.".into());
        }
        self.content_results.insert(result.id.clone(), result);
        save_then_keep(
            &mut self.store,
            "content-request.json",
            None,
            &mut self.content_request,
        )
    }

    /// Stores validated block attempts per device, keeping the newest 100.
    pub fn record_blocked_attempts(
        &mut self,
        token: &str,
        attempts: Vec<opg_core::events::blocked::BlockedAttempt>,
    ) {
        if attempts.is_empty() {
            return;
        }
        let stored = self.comms.entry(token.to_string()).or_default();
        for attempt in attempts {
            if attempt.validate().is_ok() {
                stored.blocked_attempts.push(attempt);
            }
        }
        let excess = stored.blocked_attempts.len().saturating_sub(100);
        if excess > 0 {
            stored.blocked_attempts.drain(0..excess);
        }
        let _ = self.store.save("comms.json", &self.comms);
    }

    /// Hands the revealed body to the page once, then forgets it.
    pub fn take_content_result(
        &mut self,
        id: &str,
    ) -> Option<opg_core::events::content::ContentResult> {
        self.content_results.remove(id)
    }

    pub fn set_keywords(&mut self, keywords: Vec<String>) -> Result<(), String> {
        save_then_keep(
            &mut self.store,
            "keywords.json",
            keywords,
            &mut self.keywords,
        )
    }

    /// Turns one capability on or off by name; an unknown name changes nothing.
    pub fn set_capability(&mut self, name: &str, enabled: bool) -> Result<(), String> {
        let mut caps = self.capabilities.clone();
        let flag = match name {
            "location" => &mut caps.location,
            "comms" => &mut caps.comms,
            "keywords" => &mut caps.keywords,
            "web" => &mut caps.web,
            "web_history" => &mut caps.web_history,
            "notifications" => &mut caps.notifications,
            "data_usage" => &mut caps.data_usage,
            _ => return Err(format!("unknown capability: {name}")),
        };
        *flag = enabled;
        let result = save_then_keep(
            &mut self.store,
            "capabilities.json",
            caps,
            &mut self.capabilities,
        );
        // Off means the phone stops sending; drop what is shown so nothing stale stays.
        if result.is_ok() && name == "notifications" && !enabled && !self.notifications.is_empty() {
            self.notifications.clear();
            let _ = self.store.save("notifications.json", &self.notifications);
        }
        result
    }

    pub fn set_call_rules(&mut self, rules: CallRules) -> Result<(), String> {
        save_then_keep(
            &mut self.store,
            "call-rules.json",
            rules,
            &mut self.call_rules,
        )
    }

    /// Validates with the same engine the phone uses before saving.
    pub fn set_downtime(&mut self, downtime: Vec<DowntimeSchedule>) -> Result<(), String> {
        opg_core::policy::parse::validate_downtime(&downtime).map_err(|_| {
            "Invalid downtime schedule. Check the minutes and try again.".to_string()
        })?;
        save_then_keep(
            &mut self.store,
            "downtime.json",
            downtime,
            &mut self.downtime,
        )
    }

    pub fn set_always_allowed(&mut self, packages: Vec<String>) -> Result<(), String> {
        save_then_keep(
            &mut self.store,
            "always-allowed.json",
            packages,
            &mut self.always_allowed,
        )
    }

    pub fn set_weekly_usage(&mut self, token: String, usage: WeeklyUsage) {
        self.weekly_usage.insert(token, usage);
        let _ = self.store.save("weekly-usage.json", &self.weekly_usage);
    }

    pub fn set_zones(&mut self, zones: Vec<Zone>) -> Result<(), String> {
        let names: HashSet<String> = zones.iter().map(|z| z.name.clone()).collect();
        save_then_keep(&mut self.store, "zones.json", zones, &mut self.zones)?;
        // A deleted zone must not later produce a spurious "left" event.
        for inside in self.presence.values_mut() {
            inside.retain(|n| names.contains(n));
        }
        Ok(())
    }

    /// Sets the number the phone texts when data is unavailable. Empty clears it.
    pub fn set_emergency_contact(&mut self, number: String) -> Result<(), String> {
        let number = number.trim().to_string();
        if !number.is_empty() && !valid_emergency_number(&number) {
            return Err("Nomor darurat harus minimal 6 digit angka".into());
        }
        save_then_keep(
            &mut self.store,
            "emergency-contact.json",
            number,
            &mut self.emergency_contact,
        )
    }

    /// Stores phone SOS alerts once each by id. Returns the new ones, newest first.
    pub fn record_sos(&mut self, token: &str, pushed: Vec<PhoneSos>, now: u64) -> Vec<SosAlert> {
        let mut accepted = Vec::new();
        for sos in pushed {
            let id = sos.id.trim().to_string();
            if id.is_empty() || id.chars().count() > 80 {
                continue;
            }
            if self.sos_alerts.iter().any(|old| old.id == id) {
                continue;
            }
            let time = if sos.time == 0 || sos.time > now.saturating_add(MAX_CLOCK_AHEAD_MS) {
                now
            } else {
                sos.time
            };
            let lat = sos.lat.filter(|v| (-90.0..=90.0).contains(v));
            let lon = sos.lon.filter(|v| (-180.0..=180.0).contains(v));
            let alert = SosAlert {
                id,
                token: token.to_string(),
                time,
                lat,
                lon,
            };
            self.sos_alerts.insert(0, alert.clone());
            accepted.push(alert);
        }
        self.sos_alerts.truncate(MAX_SOS_ALERTS);
        if !accepted.is_empty() {
            let _ = self.store.save("sos-alerts.json", &self.sos_alerts);
        }
        accepted
    }

    /// Removes one alert the parent has seen.
    pub fn dismiss_sos(&mut self, id: &str) {
        self.sos_alerts.retain(|alert| alert.id != id);
        let _ = self.store.save("sos-alerts.json", &self.sos_alerts);
    }

    /// Keeps the latest summary per package for each device. Bounded and persisted.
    pub fn record_notifications(&mut self, token: &str, pushed: Vec<PhoneNotification>, now: u64) {
        if pushed.is_empty() {
            return;
        }
        let entries = self.notifications.entry(token.to_string()).or_default();
        for item in pushed {
            if !opg_core::events::valid_package(&item.package) || item.count == 0 {
                continue;
            }
            let time = if item.time_ms == 0 || item.time_ms > now.saturating_add(MAX_CLOCK_AHEAD_MS)
            {
                now
            } else {
                item.time_ms
            };
            let entry = NotificationEntry {
                token: token.to_string(),
                package: item.package,
                count: item.count,
                muted: item.muted,
                time,
            };
            match entries.iter_mut().find(|e| e.package == entry.package) {
                Some(slot) => *slot = entry,
                None => entries.push(entry),
            }
        }
        entries.sort_by_key(|entry| std::cmp::Reverse(entry.time));
        entries.truncate(200);
        let _ = self.store.save("notifications.json", &self.notifications);
    }

    /// Stored notification summaries, newest first, optionally for one device.
    pub fn notification_summary(&self, token: Option<&str>) -> Vec<NotificationEntry> {
        let mut out: Vec<NotificationEntry> = match token {
            Some(token) => self.notifications.get(token).cloned().unwrap_or_default(),
            None => self.notifications.values().flatten().cloned().collect(),
        };
        out.sort_by_key(|entry| std::cmp::Reverse(entry.time));
        out
    }

    /// Stores aggregated domain visits as `domain` records, one per domain and
    /// aggregate time, then prunes expired ones like location.
    pub fn record_domain_visits(&mut self, token: &str, visits: Vec<PhoneDomainVisit>, now: u64) {
        let Some(storage) = self.store.storage.clone() else {
            return;
        };
        for visit in visits {
            let Some(domain) = opg_core::webfilter::domain::normalize_domain(&visit.domain) else {
                continue;
            };
            if visit.count == 0 {
                continue;
            }
            let time = if visit.time == 0 || visit.time > now.saturating_add(MAX_CLOCK_AHEAD_MS) {
                now
            } else {
                visit.time
            };
            let payload = serde_json::json!({
                "token": token,
                "domain": domain,
                "count": visit.count,
                "time": time,
            })
            .to_string();
            let record = opg_core::RecordInput {
                id: format!("domain:{token}:{domain}:{time}"),
                kind: opg_core::RecordKind::Domain,
                device_id: token.to_string(),
                occurred_at_ms: time,
                payload_json: payload,
            };
            // A resent aggregate has the same id and is ignored.
            let _ = storage.append(record);
        }
        if now.saturating_sub(self.last_prune_ms) >= LOCATION_PRUNE_INTERVAL_MS {
            let _ = storage.prune(now);
            self.last_prune_ms = now;
        }
    }

    /// Stored domain visits, newest first, optionally for one device.
    pub fn domain_history(&self, token: Option<&str>) -> Vec<DomainEntry> {
        let Some(storage) = self.store.storage.clone() else {
            return Vec::new();
        };
        let Ok(records) = storage.query(opg_core::RecordKind::Domain, 0, u64::MAX, 1000, 0) else {
            return Vec::new();
        };
        let mut out: Vec<DomainEntry> = records
            .iter()
            .filter_map(|record| {
                let value: serde_json::Value = serde_json::from_str(&record.payload_json).ok()?;
                let entry = DomainEntry {
                    id: record.id.clone(),
                    token: value.get("token")?.as_str()?.to_string(),
                    domain: value.get("domain")?.as_str()?.to_string(),
                    count: value.get("count")?.as_u64()?.min(u32::MAX as u64) as u32,
                    time: value.get("time")?.as_u64()?,
                };
                match token {
                    Some(wanted) if entry.token != wanted => None,
                    _ => Some(entry),
                }
            })
            .collect();
        out.sort_by_key(|entry| std::cmp::Reverse(entry.time));
        out.truncate(500);
        out
    }

    /// Deletes one stored visit by record id.
    pub fn delete_domain_entry(&mut self, id: &str) -> Result<bool, String> {
        let Some(storage) = self.store.storage.clone() else {
            return Err("storage not open".into());
        };
        storage.delete(id.to_string()).map_err(|e| e.to_string())
    }

    /// Deletes every stored visit of one device. Used by unpair and by the
    /// dashboard's clear button.
    /// shortcut: scans the first 1000 domain records per round; older records
    /// beyond that many unrelated devices would need paging.
    pub fn clear_domain_history(&mut self, token: &str) -> Result<u64, String> {
        let Some(storage) = self.store.storage.clone() else {
            return Err("storage not open".into());
        };
        let mut deleted = 0;
        loop {
            let page = storage
                .query(opg_core::RecordKind::Domain, 0, u64::MAX, 1000, 0)
                .map_err(|e| e.to_string())?;
            let mine: Vec<String> = page
                .iter()
                .filter(|record| record.device_id == token)
                .map(|record| record.id.clone())
                .collect();
            if mine.is_empty() {
                break;
            }
            for id in mine {
                if storage.delete(id).map_err(|e| e.to_string())? {
                    deleted += 1;
                }
            }
        }
        Ok(deleted)
    }

    /// Stores the fix and updates zone presence without logging events.
    /// Used when the phone evaluates zones itself.
    pub fn see_location(&mut self, token: &str, loc: &Location, now: u64) -> Vec<String> {
        self.store_location_sample(token, loc, now);
        let inside = zones_containing(&self.zones, loc);
        let mut names: Vec<String> = inside.iter().cloned().collect();
        names.sort();
        self.presence.insert(token.to_string(), inside);
        names
    }

    /// Updates a device's zone presence from a new fix and logs enter/exit
    /// events. Returns the zones it is now inside (sorted) and the events this
    /// fix produced.
    /// shortcut: only a fallback for agents that do not evaluate zones
    /// themselves (see handle_status); it runs once per status push (~30 s), so a
    /// visit shorter than that logs nothing. M5 agents evaluate on the phone.
    pub fn record_location(
        &mut self,
        token: &str,
        loc: &Location,
        now: u64,
    ) -> (Vec<String>, Vec<GeofenceEvent>) {
        self.store_location_sample(token, loc, now);
        let inside = zones_containing(&self.zones, loc);
        // The first sighting since start-up only seeds presence: nothing to diff against.
        let events: Vec<GeofenceEvent> = self
            .presence
            .get(token)
            .map(|prev| transitions(prev, &inside))
            .unwrap_or_default()
            .into_iter()
            .map(|(zone, entered)| GeofenceEvent {
                token: token.to_string(),
                zone,
                entered,
                timestamp: now,
            })
            .collect();
        if !events.is_empty() {
            self.geofence_events.extend(events.iter().cloned());
            let excess = self
                .geofence_events
                .len()
                .saturating_sub(MAX_GEOFENCE_EVENTS);
            self.geofence_events.drain(..excess);
            let _ = self
                .store
                .save("geofence-events.json", &self.geofence_events);
        }
        let mut names: Vec<String> = inside.iter().cloned().collect();
        names.sort();
        self.presence.insert(token.to_string(), inside);
        (names, events)
    }

    /// Appends one location sample to the encrypted history, then prunes expired
    /// ones at most hourly. The record id is derived from the fix, so a resent
    /// status push is skipped instead of stored twice.
    fn store_location_sample(&mut self, token: &str, loc: &Location, now: u64) {
        let Some(storage) = self.store.storage.clone() else {
            return;
        };
        if !(-90.0..=90.0).contains(&loc.lat) || !(-180.0..=180.0).contains(&loc.lon) {
            return;
        }
        let time_ms = if loc.time == 0 {
            now
        } else {
            loc.time.saturating_mul(1000)
        };
        let occurred = if time_ms > now.saturating_add(MAX_CLOCK_AHEAD_MS) {
            now
        } else {
            time_ms
        };
        let exists = storage
            .query(
                opg_core::RecordKind::Location,
                occurred,
                occurred.saturating_add(1),
                1,
                0,
            )
            .map(|page| page.iter().any(|r| r.device_id == token))
            .unwrap_or(false);
        if !exists {
            let payload = serde_json::json!({
                "token": token,
                "lat": loc.lat,
                "lon": loc.lon,
                "accuracy_m": loc.accuracy_m,
                "time": occurred,
                "trusted": loc.trusted,
            })
            .to_string();
            let record = opg_core::RecordInput {
                id: format!("location:{token}:{occurred}:{:.6}:{:.6}", loc.lat, loc.lon),
                kind: opg_core::RecordKind::Location,
                device_id: token.to_string(),
                occurred_at_ms: occurred,
                payload_json: payload,
            };
            if let Err(e) = storage.append(record) {
                eprintln!("could not store location sample: {e}");
            }
        }
        if now.saturating_sub(self.last_prune_ms) >= LOCATION_PRUNE_INTERVAL_MS {
            let _ = storage.prune(now);
            self.last_prune_ms = now;
        }
    }

    /// Merges a device's pushed call and SMS logs into its stored ones, and
    /// replaces its contacts unless the push has none (contacts not granted).
    /// Stores phone-evaluated zone transitions once each. Returns the ones
    /// accepted, which drive the dashboard notifications.
    fn record_pushed_geofence_events(
        &mut self,
        token: &str,
        pushed: Vec<PhoneGeofenceEvent>,
        now: u64,
    ) -> Vec<GeofenceEvent> {
        let mut accepted = Vec::new();
        for event in pushed {
            let zone = event.zone.trim().to_string();
            if zone.is_empty() || zone.chars().count() > 64 {
                continue;
            }
            // A wrong phone clock must not hide an event forever or put it far
            // in the future; receipt time keeps it ordered.
            let timestamp =
                if event.time == 0 || event.time > now.saturating_add(MAX_CLOCK_AHEAD_MS) {
                    now
                } else {
                    event.time
                };
            let event = GeofenceEvent {
                token: token.to_string(),
                zone,
                entered: event.entered,
                timestamp,
            };
            let duplicate = self.geofence_events.iter().any(|old| {
                old.token == event.token
                    && old.zone == event.zone
                    && old.entered == event.entered
                    && old.timestamp == event.timestamp
            });
            if duplicate {
                continue;
            }
            self.geofence_events.push(event.clone());
            accepted.push(event);
        }
        let excess = self
            .geofence_events
            .len()
            .saturating_sub(MAX_GEOFENCE_EVENTS);
        if excess > 0 {
            self.geofence_events.drain(..excess);
        }
        if !accepted.is_empty() {
            let _ = self
                .store
                .save("geofence-events.json", &self.geofence_events);
        }
        accepted
    }

    pub fn record_comms(&mut self, token: &str, pushed: Comms) {
        let stored = self.comms.entry(token.to_string()).or_default();
        // The key is identity, not just time+sender: two rows at the same millisecond
        // stay apart when the kind (or a call's duration) differs.
        merge_log(&mut stored.calls, pushed.calls, |c| {
            (
                c.time_ms,
                format!("{}|{}|{}", c.number, c.kind, c.duration_s),
            )
        });
        merge_log(&mut stored.sms, pushed.sms, |s| {
            (s.time_ms, format!("{}|{}", s.address, s.kind))
        });
        if !pushed.contacts.is_empty() {
            stored.contacts = pushed.contacts;
        }
        self.save_comms();
    }

    /// Stores a device's pushed keyword alerts and returns the ones not seen
    /// before (a push retried after a lost response repeats them), newest first.
    pub fn record_keyword_alerts(
        &mut self,
        token: &str,
        pushed: Vec<KeywordAlert>,
    ) -> Vec<KeywordAlert> {
        if pushed.is_empty() {
            return vec![];
        }
        let known: HashSet<(u64, String)> = self.keyword_alerts.iter().map(alert_key).collect();
        let pushed = pushed
            .into_iter()
            .map(|a| KeywordAlert {
                token: token.to_string(),
                ..a
            })
            .collect();
        merge_log(&mut self.keyword_alerts, pushed, alert_key);
        self.save_keyword_alerts();
        self.keyword_alerts
            .iter()
            .filter(|a| !known.contains(&alert_key(a)))
            .cloned()
            .collect()
    }

    /// Stores exception requests from a device, newest first, capped. A phone
    /// can't file under another device: the token is overwritten here.
    pub fn record_exception_requests(&mut self, token: &str, pushed: Vec<ExceptionRequest>) {
        if pushed.is_empty() {
            return;
        }
        let pushed: Vec<ExceptionRequest> = pushed
            .into_iter()
            .map(|r| ExceptionRequest {
                token: token.to_string(),
                ..r
            })
            .collect();
        let existing: HashSet<(String, String)> = self
            .exception_requests
            .iter()
            .map(|r| (r.token.clone(), r.id.clone()))
            .collect();
        let fresh: Vec<ExceptionRequest> = pushed
            .into_iter()
            .filter(|r| !existing.contains(&(r.token.clone(), r.id.clone())))
            .collect();
        if fresh.is_empty() {
            return;
        }
        self.exception_requests.extend(fresh);
        self.exception_requests
            .sort_by_key(|b| std::cmp::Reverse(b.time_ms));
        self.exception_requests.truncate(MAX_EXCEPTION_REQUESTS);
        self.save_exception_requests();
    }

    /// Stores the latest per-app byte counters for a device. Only package
    /// names and totals; no traffic content. Also keeps one daily record.
    pub fn record_data_usage(&mut self, token: &str, pushed: Vec<DataUsageEntry>) {
        if pushed.is_empty() {
            return;
        }
        let mut entries = pushed;
        entries.sort_by_key(|b| std::cmp::Reverse(b.mobile_bytes + b.wifi_bytes));
        entries.truncate(MAX_DATA_USAGE_ENTRIES);
        self.data_usage.insert(token.to_string(), entries.clone());
        let _ = self.store.save("data-usage.json", &self.data_usage);
        let Some(storage) = self.store.storage.as_ref() else {
            return;
        };
        let now = now_ms();
        let record = opg_core::RecordInput {
            id: format!("data_usage:{token}:{}", now / 86_400_000),
            kind: opg_core::RecordKind::DataUsageRecord,
            device_id: token.to_string(),
            occurred_at_ms: now,
            payload_json: serde_json::to_string(&entries).unwrap_or_default(),
        };
        if storage.append(record.clone()).is_err() {
            let _ = storage.update(record);
        }
    }

    /// Adds a phone's block counts per category. The phone clears what it sent.
    pub fn record_blocked_categories(&mut self, token: &str, pushed: HashMap<String, u32>) {
        if pushed.is_empty() {
            return;
        }
        let entry = self
            .blocked_categories
            .entry(token.to_string())
            .or_default();
        for (category, count) in pushed {
            let total = entry.entry(category).or_default();
            *total = total.saturating_add(count);
        }
        let _ = self
            .store
            .save("blocked-categories.json", &self.blocked_categories);
    }

    /// Removes one request after the parent decided, and returns it.
    pub fn resolve_exception_request(&mut self, id: &str) -> Option<ExceptionRequest> {
        let index = self.exception_requests.iter().position(|r| r.id == id)?;
        let request = self.exception_requests.remove(index);
        self.save_exception_requests();
        Some(request)
    }

    /// Drops everything kept about an unpaired device: call/SMS log, contacts,
    /// keyword alerts, zone visits and app usage.
    pub fn forget_device_logs(&mut self, token: &str) {
        if self.comms.remove(token).is_some() {
            self.save_comms();
        }
        let before = self.keyword_alerts.len();
        self.keyword_alerts.retain(|a| a.token != token);
        if self.keyword_alerts.len() != before {
            self.save_keyword_alerts();
        }
        let before = self.exception_requests.len();
        self.exception_requests.retain(|r| r.token != token);
        if self.exception_requests.len() != before {
            self.save_exception_requests();
        }
        if self.data_usage.remove(token).is_some() {
            let _ = self.store.save("data-usage.json", &self.data_usage);
        }
        if self.blocked_categories.remove(token).is_some() {
            let _ = self
                .store
                .save("blocked-categories.json", &self.blocked_categories);
        }
        let before = self.geofence_events.len();
        self.geofence_events.retain(|e| e.token != token);
        if self.geofence_events.len() != before {
            let _ = self
                .store
                .save("geofence-events.json", &self.geofence_events);
        }
        if self.weekly_usage.remove(token).is_some() {
            let _ = self.store.save("weekly-usage.json", &self.weekly_usage);
        }
        let before = self.sos_alerts.len();
        self.sos_alerts.retain(|a| a.token != token);
        if self.sos_alerts.len() != before {
            let _ = self.store.save("sos-alerts.json", &self.sos_alerts);
        }
        let _ = self.clear_domain_history(token);
        if self.notifications.remove(token).is_some() {
            let _ = self.store.save("notifications.json", &self.notifications);
        }
        self.presence.remove(token);
    }

    /// Appends one parent-visible audit entry. Invalid actions are dropped.
    pub fn record_audit(&mut self, action: &str, summary: &str) {
        if self.audit_log.record(action, "parent", summary, now_ms()) {
            let _ = self.store.save("audit-log.json", &self.audit_log);
        }
    }

    /// Retention window for one record kind, in days.
    pub fn retention_days(&self, kind: opg_core::RecordKind) -> Result<u32, String> {
        let storage = self
            .store
            .storage
            .as_ref()
            .ok_or("The state store is not open.")?;
        storage.retention_days(kind).map_err(|e| e.to_string())
    }

    /// Changes one retention window. The new value applies at the next prune.
    pub fn set_retention_days(
        &mut self,
        kind: opg_core::RecordKind,
        days: u32,
    ) -> Result<(), String> {
        let storage = self
            .store
            .storage
            .as_ref()
            .ok_or("The state store is not open.")?;
        storage.set_retention_days(kind, days).map_err(|e| match e {
            opg_core::StorageError::InvalidRecord => {
                "Retensi harus antara 1 dan 90 hari.".to_string()
            }
            other => other.to_string(),
        })
    }

    /// Deletes every stored record. Export first: this cannot be undone.
    pub fn delete_all_records(&mut self) -> Result<u64, String> {
        let storage = self
            .store
            .storage
            .as_ref()
            .ok_or("The state store is not open.")?;
        storage.delete_all().map_err(|e| e.to_string())
    }

    /// Prunes records older than their retention window now.
    pub fn prune_records(&mut self) -> Result<u64, String> {
        let storage = self
            .store
            .storage
            .as_ref()
            .ok_or("The state store is not open.")?;
        storage.prune(now_ms()).map_err(|e| e.to_string())
    }

    /// Location samples newest first, optionally for one device.
    pub fn location_history(&self, token: Option<&str>) -> Vec<LocationEntry> {
        let Some(storage) = self.store.storage.as_ref() else {
            return Vec::new();
        };
        let Ok(records) = storage.query(opg_core::RecordKind::Location, 0, u64::MAX, 1000, 0)
        else {
            return Vec::new();
        };
        records
            .iter()
            .filter(|record| token.is_none_or(|wanted| record.device_id == wanted))
            .filter_map(|record| {
                let value: serde_json::Value = serde_json::from_str(&record.payload_json).ok()?;
                Some(LocationEntry {
                    token: record.device_id.clone(),
                    lat: value.get("lat")?.as_f64()?,
                    lon: value.get("lon")?.as_f64()?,
                    accuracy_m: value.get("accuracy_m")?.as_f64()?,
                    time_ms: value.get("time")?.as_u64().unwrap_or(record.occurred_at_ms),
                    trusted: value.get("trusted")?.as_bool().unwrap_or(true),
                })
            })
            .collect()
    }

    /// Deletes one device's stored location history; returns how many records went.
    pub fn clear_location_history(&mut self, token: &str) -> Result<u64, String> {
        let storage = self
            .store
            .storage
            .as_ref()
            .ok_or("The state store is not open.")?;
        let records = storage
            .query(opg_core::RecordKind::Location, 0, u64::MAX, 1000, 0)
            .map_err(|e| e.to_string())?;
        let mut removed = 0;
        for record in records.into_iter().filter(|r| r.device_id == token) {
            if storage.delete(record.id).map_err(|e| e.to_string())? {
                removed += 1;
            }
        }
        Ok(removed)
    }

    /// Records of one kind in `[from_ms, to_ms)`, for the dashboard's record view.
    pub fn records(
        &self,
        kind: opg_core::RecordKind,
        from_ms: u64,
        to_ms: u64,
        limit: u32,
        offset: u32,
    ) -> Result<Vec<opg_core::Record>, String> {
        let storage = self
            .store
            .storage
            .as_ref()
            .ok_or("The state store is not open.")?;
        storage
            .query(kind, from_ms, to_ms, limit, offset)
            .map_err(|e| e.to_string())
    }

    /// Appends records the caller built. Existing ids are refused.
    pub fn write_records(&mut self, records: Vec<opg_core::RecordInput>) -> Result<(), String> {
        {
            let storage = self
                .store
                .storage
                .as_ref()
                .ok_or("The state store is not open.")?;
            for record in records {
                storage.append(record).map_err(|e| e.to_string())?;
            }
        }
        // The record map and the typed state must see what just landed.
        self.store.reload()?;
        self.load_into();
        Ok(())
    }

    /// Reloads every persisted field from the store, keeping live-only fields
    /// (device statuses and zone presence).
    fn load_into(&mut self) {
        self.blocked_packages = self.store.load_rules("rules.json");
        self.blocked_domains = self.store.load_rules("blocked-domains.json");
        self.custom_apps = self.store.load_rules("custom-apps.json");
        self.app_selection = self.store.load_rules("app-selection.json");
        self.load_filters();
        self.time_limits = self.store.load_rules("time-limits.json");
        self.app_exceptions = self.store.load_rules("app-exceptions.json");
        self.weekly_usage = self.store.load("weekly-usage.json").0;
        self.zones = self.store.load("zones.json").0;
        self.geofence_events = self.store.load("geofence-events.json").0;
        self.emergency_contact = self.store.load("emergency-contact.json").0;
        self.sos_alerts = self.store.load("sos-alerts.json").0;
        self.comms = self.store.load("comms.json").0;
        self.notifications = self.store.load("notifications.json").0;
        self.keywords = self.store.load_rules("keywords.json");
        self.keyword_alerts = self.store.load("keyword-alerts.json").0;
        self.exception_requests = self.store.load("exception-requests.json").0;
        self.audit_log = self.store.load("audit-log.json").0;
        self.data_usage = self.store.load("data-usage.json").0;
        self.blocked_categories = self.store.load("blocked-categories.json").0;
        self.silent_mode_consent = self.store.load("silent-mode.json").0;
        self.chat_evidence_consent = self.store.load("chat-evidence.json").0;
        self.message_content_consent = self.store.load("message-content.json").0;
        self.remote_session_consent = self.store.load("remote-session.json").0;
        self.remote_request = self.store.load("remote-request.json").0;
        self.remote_frame = None;
        self.chat_evidence_wipe_before_ms = self.store.load("chat-evidence-wipe.json").0;
        self.content_request = self.store.load("content-request.json").0;
        self.call_rules = self.store.load_rules("call-rules.json");
        self.capabilities = self.store.load_rules("capabilities.json");
        self.downtime = self.store.load_rules("downtime.json");
        self.always_allowed = self.store.load_rules("always-allowed.json");
    }

    /// True when a record that feeds /rules cannot be read: /rules answers 503,
    /// so the phone keeps its last rules instead of lifting every limit.
    fn rules_corrupt(&self) -> bool {
        self.store.storage.is_none() || self.store.migration_failed || !self.store.bad.is_empty()
    }

    pub fn export_state(&self, path: String, passphrase: String) -> Result<(), String> {
        let storage = self
            .store
            .storage
            .as_ref()
            .ok_or("The state store is not open.")?;
        storage.export(path, passphrase).map_err(|e| e.to_string())
    }

    /// Merges a backup, then reloads the in-memory state from the store.
    pub fn import_state(
        &mut self,
        path: String,
        passphrase: String,
    ) -> Result<opg_core::ImportReport, String> {
        let report = {
            let storage = self
                .store
                .storage
                .as_ref()
                .ok_or("The state store is not open.")?;
            storage
                .import(path, passphrase)
                .map_err(|e| e.to_string())?
        };
        self.store.reload()?;
        self.load_into();
        Ok(report)
    }

    fn save_keyword_alerts(&mut self) {
        let _ = self.store.save("keyword-alerts.json", &self.keyword_alerts);
    }

    fn save_exception_requests(&mut self) {
        let _ = self
            .store
            .save("exception-requests.json", &self.exception_requests);
    }

    fn save_comms(&mut self) {
        let _ = self.store.save("comms.json", &self.comms);
    }
}

/// Adds `pushed` to `stored`, newest first, keeping at most MAX_LOG_ENTRIES.
/// Rows match on `key`; the pushed copy wins, so a contact name the phone cached
/// later replaces the stored row instead of duplicating it.
fn merge_log<T>(stored: &mut Vec<T>, pushed: Vec<T>, key: impl Fn(&T) -> (u64, String)) {
    let pushed_keys: HashSet<(u64, String)> = pushed.iter().map(&key).collect();
    stored.retain(|e| !pushed_keys.contains(&key(e)));
    stored.extend(pushed);
    stored.sort_by_cached_key(|e| std::cmp::Reverse(key(e)));
    stored.dedup_by_key(|e| key(e)); // a push may repeat a row; sorted, so repeats are adjacent
    stored.truncate(MAX_LOG_ENTRIES);
}

fn alert_key(a: &KeywordAlert) -> (u64, String) {
    (
        a.time_ms,
        format!(
            "{}|{}|{}|{}|{}",
            a.token, a.keyword, a.kind, a.app, a.address
        ),
    )
}

/// The parent-facing line for one keyword alert, e.g. `Pixel 7 typed "judi" in com.whatsapp`.
pub fn keyword_alert_line(device_name: &str, a: &KeywordAlert) -> String {
    let word = &a.keyword;
    match a.kind.as_str() {
        "typed" => format!("{device_name} typed \"{word}\" in {}", a.app),
        "seen" => format!("{device_name} saw \"{word}\" in {}", a.app),
        "sms-received" => format!(
            "{device_name} got an SMS with \"{word}\" from {}",
            a.address
        ),
        "sms-sent" => format!("{device_name} sent an SMS with \"{word}\" to {}", a.address),
        other => format!("{device_name}: \"{word}\" ({other})"),
    }
}

/// One notification per new alert, but a backlog (the phone was away for a while)
/// collapses into a summary line so it can't flood the desktop.
fn keyword_notifications(device_name: &str, new: &[KeywordAlert]) -> Vec<String> {
    let mut lines: Vec<String> = new
        .iter()
        .take(MAX_NOTIFIED_ALERTS)
        .map(|a| keyword_alert_line(device_name, a))
        .collect();
    if new.len() > MAX_NOTIFIED_ALERTS {
        lines.push(format!(
            "{device_name}: {} more keyword alerts",
            new.len() - MAX_NOTIFIED_ALERTS
        ));
    }
    lines
}

/// The parent-facing alert line for one event, e.g. "Pixel 7 entered School".
pub fn geofence_alert(device_name: &str, event: &GeofenceEvent) -> String {
    let verb = if event.entered { "entered" } else { "left" };
    format!("{device_name} {verb} {}", event.zone)
}

/// Notification line for an SOS; coordinates only when the phone sent them.
pub fn sos_alert(device_name: &str, alert: &SosAlert) -> String {
    match (alert.lat, alert.lon) {
        (Some(lat), Some(lon)) => format!("SOS from {device_name} at {lat:.5}, {lon:.5}"),
        _ => format!("SOS from {device_name}"),
    }
}

/// Digits only for the count, but the whole string must look like a number.
fn valid_emergency_number(number: &str) -> bool {
    let digits = number.chars().filter(|c| c.is_ascii_digit()).count();
    digits >= 6
        && number
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '+' | ' ' | '-' | '(' | ')'))
}

/// Great-circle distance in metres (haversine).
pub fn haversine_m(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let (p1, p2) = (lat1.to_radians(), lat2.to_radians());
    let dp = (lat2 - lat1).to_radians();
    let dl = (lon2 - lon1).to_radians();
    let a = (dp / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
    2.0 * EARTH_RADIUS_M * a.min(1.0).sqrt().asin()
}

fn zones_containing(zones: &[Zone], loc: &Location) -> HashSet<String> {
    zones
        .iter()
        .filter(|z| haversine_m(z.lat, z.lon, loc.lat, loc.lon) <= z.radius_m)
        .map(|z| z.name.clone())
        .collect()
}

/// (zone, entered) transitions from `prev` to `now`, sorted for a stable order.
fn transitions(prev: &HashSet<String>, now: &HashSet<String>) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = now
        .difference(prev)
        .map(|z| (z.clone(), true))
        .chain(prev.difference(now).map(|z| (z.clone(), false)))
        .collect();
    out.sort();
    out
}

pub type SharedSyncState = Mutex<SyncState>;

/// Loads all persisted dashboard state from `data_dir`. Records live in one
/// encrypted database; old JSON files are migrated once. A missing record starts
/// empty, and an unreadable one starts empty and is reported, because an empty
/// block list would lift every limit.
pub fn load_or_init(data_dir: &Path) -> SyncState {
    let store = match StateStore::open(data_dir) {
        Ok(store) => store,
        Err(e) => {
            eprintln!("state store is unavailable: {e}");
            StateStore::disabled()
        }
    };
    let mut state = SyncState {
        store,
        ..SyncState::default()
    };
    state.load_into();
    state
}

/// Query-string token lookup: `/rules?token=...`. Avoids any header-parsing
/// dependency on tiny_http's Header API — everything else in this server is
/// already JSON-body or query-string based.
pub fn parse_token_from_query(url: &str) -> Option<String> {
    let query = url.split_once('?')?.1;
    query.split('&').find_map(|pair| {
        let (k, v) = pair.split_once('=')?;
        if k == "token" {
            Some(v.to_string())
        } else {
            None
        }
    })
}

#[derive(Serialize)]
struct RulesResponse {
    blocked_packages: Vec<String>,
    time_limits: HashMap<String, u64>,
    blocked_domains: Vec<String>,
    domain_categories: HashMap<String, String>,
    keywords: Vec<String>,
    call_rules: CallRules,
    capabilities: Capabilities,
    downtime: Vec<DowntimeSchedule>,
    always_allowed: Vec<String>,
    zones: Vec<Zone>,
    emergency_contact: String,
    app_exceptions: Vec<opg_core::policy::exception::TemporaryException>,
    silent_mode: bool,
    chat_evidence_consent: bool,
    chat_evidence_wipe_before_ms: u64,
    message_content_consent: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    content_request: Option<opg_core::events::content::ContentRequest>,
    remote_session_consent: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    remote_request: Option<opg_core::events::remote::RemoteRequest>,
}

pub fn handle_rules(
    sync: &SharedSyncState,
    device: &str,
) -> tiny_http::Response<std::io::Cursor<Vec<u8>>> {
    let guard = sync.lock().unwrap();
    if guard.rules_corrupt() {
        // Never answer with an empty rule set: the phone keeps what it already has.
        return tiny_http::Response::from_string("state_corrupt").with_status_code(503);
    }
    match try_rules_json(&guard, device) {
        Ok(body) => tiny_http::Response::from_string(body),
        // A half-written rule set is worse than none.
        Err(_) => tiny_http::Response::from_string("state_unserializable").with_status_code(503),
    }
}

fn try_rules_json(s: &SyncState, device: &str) -> Result<String, String> {
    let blocked_domains = s.effective_domains()?;
    let domain_categories = s.effective_domain_categories()?;
    serde_json::to_string(&RulesResponse {
        blocked_packages: s.blocked_packages.clone(),
        time_limits: s.time_limits.clone(),
        blocked_domains,
        domain_categories,
        keywords: s.keywords.clone(),
        call_rules: s.call_rules.clone(),
        capabilities: s.capabilities.clone(),
        downtime: s.downtime.clone(),
        always_allowed: s.always_allowed.clone(),
        zones: s.zones.clone(),
        emergency_contact: s.emergency_contact.clone(),
        app_exceptions: s.app_exceptions.clone(),
        silent_mode: s.silent_mode(),
        chat_evidence_consent: s.chat_evidence(),
        chat_evidence_wipe_before_ms: s.chat_evidence_wipe_before_ms,
        message_content_consent: s.message_content_consent(),
        content_request: s
            .content_request
            .clone()
            .filter(|request| request.device == device && s.message_content_consent()),
        remote_session_consent: s.remote_session_consent(),
        remote_request: s
            .remote_request
            .clone()
            .filter(|request| request.device == device && s.remote_session_consent()),
    })
    .map_err(|e| e.to_string())
}

#[cfg(test)]
fn rules_json(s: &SyncState) -> String {
    try_rules_json(s, "").unwrap_or_else(|_| "{}".to_string())
}

#[derive(Deserialize)]
struct StatusRequest {
    token: String,
    foreground_package: String,
    timestamp: u64,
    #[serde(default)]
    usage_today_ms: u64,
    #[serde(default)]
    weekly_usage: WeeklyUsage,
    #[serde(default)]
    location: Option<Location>,
    /// Only on the agent's periodic comms pushes.
    #[serde(default)]
    comms: Option<Comms>,
    /// Alerts the phone raised since its last accepted push.
    #[serde(default)]
    keyword_alerts: Vec<KeywordAlert>,
    /// Exception requests queued on the phone; empty from older agents.
    #[serde(default)]
    exception_requests: Vec<ExceptionRequest>,
    /// Per-app byte counters; empty unless the parent turned data usage on.
    #[serde(default)]
    data_usage: Vec<DataUsageEntry>,
    /// Block counts per safe category since the previous push.
    #[serde(default)]
    blocked_categories: HashMap<String, u32>,
    /// One revealed message body, only after a matching parent request.
    #[serde(default)]
    content_result: Option<opg_core::events::content::ContentResult>,
    /// Call/SMS block attempts since the previous push.
    #[serde(default)]
    blocked_attempts: Vec<opg_core::events::blocked::BlockedAttempt>,
    /// One media frame answering a remote session request.
    #[serde(default)]
    remote_frame: Option<opg_core::events::remote::RemoteFrame>,
    #[serde(default)]
    enforcement_tier: String,
    #[serde(default)]
    accessibility_on: Option<bool>,
    #[serde(default)]
    paused_packages: Vec<String>,
    /// Additive: older agents send nothing, which defaults to [].
    #[serde(default)]
    enforcement_failures: Vec<EnforcementFailure>,
    /// Zone transitions the phone evaluated itself. None from an older agent;
    /// the dashboard then keeps evaluating zones from the fix.
    #[serde(default)]
    geofence_events: Option<Vec<PhoneGeofenceEvent>>,
    /// SOS alerts the phone could not hand over yet; empty from older agents.
    #[serde(default)]
    sos: Vec<PhoneSos>,
    /// Aggregated domain visits; empty unless web and history are on.
    #[serde(default)]
    domain_visits: Vec<PhoneDomainVisit>,
    /// Per-app notification counts; empty unless the notifications capability is on.
    #[serde(default)]
    notification_meta: Vec<PhoneNotification>,
    /// Web filter state; validated against opg-core before it is stored.
    #[serde(default)]
    web_status: Option<String>,
}

/// Keeps the first entry per (code, package), in order, and caps the list.
fn clean_failures(failures: Vec<EnforcementFailure>) -> Vec<EnforcementFailure> {
    let mut seen = std::collections::HashSet::new();
    failures
        .into_iter()
        .filter(|f| seen.insert((f.code.clone(), f.package.clone())))
        .take(50)
        .collect()
}

/// The alert for the agent's Accessibility service going off, once per time it is seen off
/// (a restarted dashboard tells again): without it, blocking and limits stop, or as device
/// owner every app with a limit is paused.
pub fn accessibility_alert(
    device_name: &str,
    before: Option<bool>,
    now: Option<bool>,
    tier: &str,
) -> Option<String> {
    if now != Some(false) || before == Some(false) {
        return None;
    }
    let effect = if tier == "device_owner" {
        "Apps with a time limit are paused and website blocking is off"
    } else {
        "App blocking, time limits and website blocking are off"
    };
    Some(format!(
        "{device_name}: the agent's Accessibility service is off. {effect} until it is turned on."
    ))
}

/// sec2: drops what the parent has not turned on, so a phone still sending it
/// (an agent built before sec2) is not stored or alerted on.
fn drop_unconsented(mut req: StatusRequest, caps: &Capabilities) -> StatusRequest {
    if !caps.location {
        req.location = None;
        req.geofence_events = None;
    }
    if !caps.comms {
        req.comms = None;
    }
    if !caps.keywords {
        req.keyword_alerts.clear();
    }
    if !caps.web || !caps.web_history {
        req.domain_visits.clear();
    }
    if !caps.notifications {
        req.notification_meta.clear();
    }
    if !caps.data_usage {
        req.data_usage.clear();
    }
    req
}

/// The agent sends Unix seconds; stored timestamps are milliseconds. Values
/// already in milliseconds (old or test payloads) pass through unchanged.
fn timestamp_ms(raw: u64) -> u64 {
    const MS_THRESHOLD: u64 = 1_000_000_000_000;
    if raw < MS_THRESHOLD {
        raw.saturating_mul(1000)
    } else {
        raw
    }
}

/// Stores a device's status. Also returns the geofence and keyword alert lines
/// it caused, for the caller to show once the device has its response.
pub fn handle_status(
    pairing: &SharedPairingState,
    sync: &SharedSyncState,
    body: &str,
) -> (tiny_http::Response<std::io::Cursor<Vec<u8>>>, Vec<String>) {
    match serde_json::from_str::<StatusRequest>(body) {
        Ok(mut req) => {
            req.timestamp = timestamp_ms(req.timestamp);
            // One sync guard from the token check to the writes, so an unpair either comes
            // first (this push is refused) or after (forget_device_logs erases it). Lock
            // order: sync, then pairing; nothing takes them the other way round.
            let mut guard = sync.lock().unwrap();
            let device_name = pairing
                .lock()
                .unwrap()
                .devices
                .iter()
                .find(|d| d.token == req.token)
                .map(|d| d.device_name.clone());
            let Some(device_name) = device_name else {
                return (
                    tiny_http::Response::from_string("unauthorized").with_status_code(401),
                    vec![],
                );
            };
            let req = drop_unconsented(req, &guard.capabilities);
            // Skip an empty snapshot (e.g. Usage Access ungranted) so we don't
            // wipe a device's stored history.
            if !req.weekly_usage.is_empty() {
                guard.set_weekly_usage(req.token.clone(), req.weekly_usage);
            }
            if let Some(comms) = req.comms {
                guard.record_comms(&req.token, comms);
            }
            let (zones, fallback_events) = req
                .location
                .as_ref()
                .map(|loc| {
                    // A phone that evaluates zones itself owns the event log; the
                    // dashboard only keeps presence for display.
                    if req.geofence_events.is_some() {
                        (
                            guard.see_location(&req.token, loc, req.timestamp),
                            Vec::new(),
                        )
                    } else {
                        guard.record_location(&req.token, loc, req.timestamp)
                    }
                })
                .unwrap_or_default();
            // M5 agents evaluate zones on the phone; the dashboard only
            // evaluates for older agents that send no geofence_events key.
            let events = match req.geofence_events.clone() {
                Some(pushed) => {
                    guard.record_pushed_geofence_events(&req.token, pushed, req.timestamp)
                }
                None => fallback_events,
            };
            let new_keyword_alerts = guard.record_keyword_alerts(&req.token, req.keyword_alerts);
            guard.record_exception_requests(&req.token, req.exception_requests);
            guard.record_data_usage(&req.token, req.data_usage);
            guard.record_blocked_categories(&req.token, req.blocked_categories);
            for attempt in &req.blocked_attempts {
                guard.record_audit(
                    "call.blocked",
                    &format!("{} {} {}", attempt.kind, attempt.number, attempt.action),
                );
            }
            guard.record_blocked_attempts(&req.token, req.blocked_attempts.clone());
            if let Some(frame) = req.remote_frame.clone() {
                let summary = frame.audit_summary();
                match guard.record_remote_frame(frame) {
                    Ok(()) => guard.record_audit("remote.frame", &summary),
                    Err(e) => guard.record_audit("remote.refused", &e),
                }
            }
            if let Some(result) = req.content_result.clone() {
                let summary = result.audit_summary();
                match guard.record_content_result(result) {
                    Ok(()) => guard.record_audit("content.reveal", &summary),
                    Err(e) => guard.record_audit("content.refused", &e),
                }
            }
            let new_sos = guard.record_sos(&req.token, req.sos, req.timestamp);
            guard.record_domain_visits(&req.token, req.domain_visits, req.timestamp);
            guard.record_notifications(&req.token, req.notification_meta, req.timestamp);
            let was_on = guard
                .statuses
                .get(&req.token)
                .and_then(|s| s.accessibility_on);
            let alerts = new_sos
                .iter()
                .map(|s| sos_alert(&device_name, s))
                .chain(events.iter().map(|e| geofence_alert(&device_name, e)))
                .chain(keyword_notifications(&device_name, &new_keyword_alerts))
                .chain(accessibility_alert(
                    &device_name,
                    was_on,
                    req.accessibility_on,
                    &req.enforcement_tier,
                ))
                .collect();
            guard.statuses.insert(
                req.token.clone(),
                DeviceStatus {
                    token: req.token,
                    foreground_package: req.foreground_package,
                    timestamp: req.timestamp,
                    usage_today_ms: req.usage_today_ms,
                    location: req.location,
                    zones,
                    enforcement_tier: req.enforcement_tier,
                    accessibility_on: req.accessibility_on,
                    paused_packages: req.paused_packages,
                    enforcement_failures: clean_failures(req.enforcement_failures),
                    // Unknown strings from a newer agent are dropped, not shown.
                    web_status: req
                        .web_status
                        .as_deref()
                        .and_then(opg_core::webfilter::WebStatus::parse)
                        .map(|s| s.as_str().to_string()),
                },
            );
            (
                tiny_http::Response::from_string("{\"status\":\"ok\"}"),
                alerts,
            )
        }
        Err(_) => (
            tiny_http::Response::from_string("bad_request").with_status_code(400),
            vec![],
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn token_parsed_from_query() {
        assert_eq!(
            parse_token_from_query("/rules?token=abc"),
            Some("abc".to_string())
        );
        assert_eq!(
            parse_token_from_query("/rules?x=1&token=abc&y=2"),
            Some("abc".to_string())
        );
    }

    #[test]
    fn missing_token_is_none() {
        assert_eq!(parse_token_from_query("/rules"), None);
        assert_eq!(parse_token_from_query("/rules?x=1"), None);
    }

    #[test]
    fn rules_wire_format_matches_agent_parser() {
        let json = serde_json::to_string(&RulesResponse {
            blocked_packages: vec!["com.android.chrome".into()],
            time_limits: HashMap::new(),
            blocked_domains: vec![],
            domain_categories: HashMap::new(),
            keywords: vec!["judi online".into()],
            call_rules: CallRules {
                blocked: vec!["+6281".into()],
                allowed: vec!["+6282".into()],
                allowed_only: true,
            },
            capabilities: Capabilities::default(),
            downtime: vec![],
            always_allowed: vec![],
            zones: vec![],
            emergency_contact: String::new(),
            app_exceptions: vec![],
            silent_mode: false,
            chat_evidence_consent: false,
            chat_evidence_wipe_before_ms: 0,
            message_content_consent: false,
            remote_session_consent: false,
            remote_request: None,
            content_request: None,
        })
        .unwrap();
        assert_eq!(
            json,
            r#"{"blocked_packages":["com.android.chrome"],"time_limits":{},"blocked_domains":[],"domain_categories":{},"keywords":["judi online"],"call_rules":{"blocked":["+6281"],"allowed":["+6282"],"allowed_only":true},"capabilities":{"location":false,"comms":false,"keywords":false,"web":false,"web_history":false,"notifications":false,"data_usage":false},"downtime":[],"always_allowed":[],"zones":[],"emergency_contact":"","app_exceptions":[],"silent_mode":false,"chat_evidence_consent":false,"chat_evidence_wipe_before_ms":0,"message_content_consent":false,"remote_session_consent":false}"#
        );
    }

    #[test]
    fn rules_wire_format_includes_time_limits() {
        let mut limits = HashMap::new();
        limits.insert("com.instagram.android".to_string(), 30u64);
        let json = serde_json::to_string(&RulesResponse {
            blocked_packages: vec![],
            time_limits: limits,
            blocked_domains: vec![],
            domain_categories: HashMap::new(),
            keywords: vec![],
            call_rules: CallRules::default(),
            capabilities: Capabilities::default(),
            downtime: vec![],
            always_allowed: vec![],
            zones: vec![],
            emergency_contact: String::new(),
            app_exceptions: vec![],
            silent_mode: false,
            chat_evidence_consent: false,
            chat_evidence_wipe_before_ms: 0,
            message_content_consent: false,
            remote_session_consent: false,
            remote_request: None,
            content_request: None,
        })
        .unwrap();
        assert_eq!(
            json,
            r#"{"blocked_packages":[],"time_limits":{"com.instagram.android":30},"blocked_domains":[],"domain_categories":{},"keywords":[],"call_rules":{"blocked":[],"allowed":[],"allowed_only":false},"capabilities":{"location":false,"comms":false,"keywords":false,"web":false,"web_history":false,"notifications":false,"data_usage":false},"downtime":[],"always_allowed":[],"zones":[],"emergency_contact":"","app_exceptions":[],"silent_mode":false,"chat_evidence_consent":false,"chat_evidence_wipe_before_ms":0,"message_content_consent":false,"remote_session_consent":false}"#
        );
    }

    #[test]
    fn app_catalog_expands_into_rules_without_duplicates() {
        let (mut s, dir) = fresh_state("app-catalog");
        s.set_app_selection(AppSelection {
            blocked_apps: vec!["tiktok".into(), "missing".into()],
            blocked_categories: vec![],
        })
        .unwrap();
        let rules = rules_json(&s);
        assert!(rules.contains("\"tiktok.com\""));
        assert!(!rules.contains("missing"));
        assert!(opg_core::policy::parse::parse_rules_json(&rules).is_ok());
        s.set_blocked_domains(vec!["tiktok.com".into()]).unwrap();
        let parsed = opg_core::policy::parse::parse_rules_json(&rules_json(&s)).unwrap();
        assert_eq!(
            parsed
                .blocked_domains
                .iter()
                .filter(|domain| *domain == "tiktok.com")
                .count(),
            1
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn filter_subscriptions_persist_and_delete_is_idempotent() {
        let (mut s, dir) = fresh_state("filter-subscriptions");
        let path = dir.join("list.txt");
        fs::write(&path, "||ads.example^\n@@||allow.example^\n").unwrap();
        let path = path.to_str().unwrap();
        let sub = s.apply_filter_import(path, "Daftar", "ads", false).unwrap();
        assert_eq!(sub.report.skipped.exception, 1);
        assert!(s.apply_filter_import(path, "Daftar", "ads", false).is_err());
        let replaced = s
            .apply_filter_import(path, "Daftar baru", "ads", true)
            .unwrap();
        assert_eq!(replaced.id, sub.id);
        let mut reloaded = load_or_init(&dir);
        assert_eq!(reloaded.filter_subscriptions.len(), 1);
        reloaded.delete_filter_subscription(&sub.id).unwrap();
        reloaded.delete_filter_subscription(&sub.id).unwrap();
        assert!(reloaded.filter_subscriptions.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn effective_domains_merge_only_active_subscriptions() {
        let (mut s, dir) = fresh_state("effective-domains");
        s.set_blocked_domains(vec!["manual.example".into()])
            .unwrap();
        let path = dir.join("a.txt");
        fs::write(&path, "||ads.example^\n||manual.example^\n").unwrap();
        let sub = s
            .apply_filter_import(path.to_str().unwrap(), "A", "", false)
            .unwrap();
        let domains = s.effective_domains().unwrap();
        assert_eq!(domains.iter().filter(|d| *d == "manual.example").count(), 1);
        assert!(domains.contains(&"ads.example".to_string()));
        s.set_filter_subscription_enabled(&sub.id, false).unwrap();
        assert!(
            !s.effective_domains()
                .unwrap()
                .contains(&"ads.example".to_string())
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn exception_lines_never_open_domains() {
        let (mut s, dir) = fresh_state("filter-exception");
        let before = s.rules_payload_size().unwrap();
        let path = dir.join("only-exception.txt");
        fs::write(&path, "@@||allow.example^\n").unwrap();
        let sub = s
            .apply_filter_import(path.to_str().unwrap(), "Pengecualian", "", false)
            .unwrap();
        assert!(sub.blocked.is_empty());
        assert!(
            !s.effective_domains()
                .unwrap()
                .contains(&"allow.example".to_string())
        );
        assert_eq!(s.rules_payload_size().unwrap(), before);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn filter_category_reaches_the_rules_payload() {
        let (mut s, dir) = fresh_state("domain-categories");
        let path = dir.join("list.txt");
        fs::write(&path, "||ads.example^\n").unwrap();
        s.apply_filter_import(path.to_str().unwrap(), "Iklan", "ads", false)
            .unwrap();
        let rules = rules_json(&s);
        assert!(
            rules.contains(r#""domain_categories":{"ads.example":"ads"}"#),
            "{rules}"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn one_corrupt_filter_record_leaves_the_others() {
        let (mut s, dir) = fresh_state("filter-corrupt");
        let path = dir.join("good.txt");
        fs::write(&path, "||good.example^\n").unwrap();
        s.apply_filter_import(path.to_str().unwrap(), "Bagus", "", false)
            .unwrap();
        s.store.save("filter-bad.json", &"bukan langganan").unwrap();
        let reloaded = load_or_init(&dir);
        assert_eq!(reloaded.filter_subscriptions.len(), 1);
        assert_eq!(reloaded.filter_subscriptions[0].name, "Bagus");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn app_selection_and_custom_apps_persist() {
        use opg_core::webfilter::catalog::AppCategory;
        let (mut s, dir) = fresh_state("app-catalog-persist");
        s.save_custom_app(AppCatalogEntry {
            id: "myapp".into(),
            name: "My App".into(),
            category: AppCategory::Other,
            domains: vec!["my.example".into()],
        })
        .unwrap();
        s.set_app_selection(AppSelection {
            blocked_apps: vec!["myapp".into()],
            blocked_categories: vec![AppCategory::Games],
        })
        .unwrap();
        let reloaded = load_or_init(&dir);
        assert_eq!(reloaded.custom_apps.len(), 1);
        assert_eq!(reloaded.app_selection.blocked_apps, vec!["myapp"]);
        assert_eq!(
            reloaded.app_selection.blocked_categories,
            vec![AppCategory::Games]
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn app_category_expands_into_rules() {
        use opg_core::webfilter::catalog::AppCategory;
        let (mut s, dir) = fresh_state("app-category");
        s.save_custom_app(AppCatalogEntry {
            id: "mygame".into(),
            name: "My Game".into(),
            category: AppCategory::Games,
            domains: vec!["mygame.example".into()],
        })
        .unwrap();
        s.set_app_selection(AppSelection {
            blocked_apps: vec![],
            blocked_categories: vec![AppCategory::Games],
        })
        .unwrap();
        assert!(rules_json(&s).contains("\"mygame.example\""));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore]
    fn bench_rules_json_size() {
        let (mut s, dir) = fresh_state("rules-size");
        let apps = s.catalog().unwrap().entries().to_vec();
        s.set_app_selection(AppSelection {
            blocked_apps: apps.iter().map(|app| app.id.clone()).collect(),
            blocked_categories: vec![],
        })
        .unwrap();
        let json = rules_json(&s);
        eprintln!("rules json bytes with all bundled apps: {}", json.len());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn app_catalog_import_replaces_and_rejects_bundled_duplicate() {
        let (mut s, dir) = fresh_state("app-catalog-import");
        let first = r#"{"version":1,"entries":[{"id":"myapp","name":"My App","category":"other","domains":["my.example"]}]}"#;
        assert_eq!(s.import_app_catalog(first).unwrap(), 1);
        assert!(s.export_app_catalog().unwrap().contains("myapp"));
        let duplicate = r#"{"version":1,"entries":[{"id":"tiktok","name":"Fake","category":"social","domains":["fake.example"]}]}"#;
        assert!(s.import_app_catalog(duplicate).is_err());
        assert_eq!(s.custom_apps.len(), 1);
        assert!(s.import_app_catalog("{not json").is_err());
        assert_eq!(s.custom_apps.len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn legacy_rules_payload_is_accepted_by_new_core() {
        let legacy = r#"{"blocked_packages":[],"blocked_domains":["example.com"]}"#;
        let rules = opg_core::policy::parse::parse_rules_json(legacy).unwrap();
        assert_eq!(rules.blocked_domains, vec!["example.com"]);
    }

    #[test]
    fn rules_wire_format_includes_blocked_domains() {
        let json = serde_json::to_string(&RulesResponse {
            blocked_packages: vec![],
            time_limits: HashMap::new(),
            blocked_domains: vec!["example.com".into()],
            domain_categories: HashMap::new(),
            keywords: vec![],
            call_rules: CallRules::default(),
            capabilities: Capabilities::default(),
            downtime: vec![],
            always_allowed: vec![],
            zones: vec![],
            emergency_contact: String::new(),
            app_exceptions: vec![],
            silent_mode: false,
            chat_evidence_consent: false,
            chat_evidence_wipe_before_ms: 0,
            message_content_consent: false,
            remote_session_consent: false,
            remote_request: None,
            content_request: None,
        })
        .unwrap();
        assert_eq!(
            json,
            r#"{"blocked_packages":[],"time_limits":{},"blocked_domains":["example.com"],"domain_categories":{},"keywords":[],"call_rules":{"blocked":[],"allowed":[],"allowed_only":false},"capabilities":{"location":false,"comms":false,"keywords":false,"web":false,"web_history":false,"notifications":false,"data_usage":false},"downtime":[],"always_allowed":[],"zones":[],"emergency_contact":"","app_exceptions":[],"silent_mode":false,"chat_evidence_consent":false,"chat_evidence_wipe_before_ms":0,"message_content_consent":false,"remote_session_consent":false}"#
        );
    }

    #[test]
    fn status_request_usage_defaults_to_zero() {
        let r: StatusRequest =
            serde_json::from_str(r#"{"token":"t","foreground_package":"com.x","timestamp":5}"#)
                .unwrap();
        assert_eq!(r.usage_today_ms, 0);
        assert!(r.weekly_usage.is_empty());
        assert!(r.location.is_none());
        assert!(r.comms.is_none());
        assert!(r.keyword_alerts.is_empty());
        assert_eq!(r.enforcement_tier, "");
        assert_eq!(r.accessibility_on, None);
        assert!(r.paused_packages.is_empty());
    }

    #[test]
    fn accessibility_going_off_alerts_once_and_names_what_stops() {
        let alert = |before, now, tier| accessibility_alert("Pixel 7", before, now, tier);
        assert_eq!(
            alert(Some(true), Some(false), "accessibility").as_deref(),
            Some(
                "Pixel 7: the agent's Accessibility service is off. App blocking, time limits and website blocking are off until it is turned on."
            )
        );
        assert_eq!(
            alert(None, Some(false), "device_owner").as_deref(),
            Some(
                "Pixel 7: the agent's Accessibility service is off. Apps with a time limit are paused and website blocking is off until it is turned on."
            )
        );
        assert_eq!(alert(Some(false), Some(false), "accessibility"), None); // already told
        assert_eq!(alert(Some(false), Some(true), "accessibility"), None);
        assert_eq!(alert(None, None, "accessibility"), None); // an older agent says nothing
    }

    #[test]
    fn the_device_list_learns_accessibility_and_paused_apps_from_the_push() {
        let (s, dir) = fresh_state("paused");
        let pairing = paired_pixel(&dir);
        let sync = Mutex::new(s);
        let push = |on: bool| {
            let body = format!(
                r#"{{"token":"tok","foreground_package":"x","timestamp":5,"enforcement_tier":"device_owner","accessibility_on":{on},"paused_packages":["com.game"]}}"#
            );
            handle_status(&pairing, &sync, &body).1
        };
        assert!(push(true).is_empty());
        assert_eq!(push(false).len(), 1);
        assert!(push(false).is_empty());
        let status = sync.lock().unwrap().statuses["tok"].clone();
        assert_eq!(
            (status.accessibility_on, status.paused_packages),
            (Some(false), vec!["com.game".to_string()])
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_device_list_learns_the_tier_from_the_push() {
        let (s, dir) = fresh_state("tier");
        let pairing = paired_pixel(&dir);
        let sync = Mutex::new(s);
        let body = r#"{"token":"tok","foreground_package":"com.x","timestamp":5,"enforcement_tier":"device_owner"}"#;
        handle_status(&pairing, &sync, body);
        assert_eq!(
            sync.lock().unwrap().statuses["tok"].enforcement_tier,
            "device_owner"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn status_request_parses_location() {
        let r: StatusRequest = serde_json::from_str(
            r#"{"token":"t","foreground_package":"x","timestamp":5,"location":{"lat":-6.2,"lon":106.8,"accuracy_m":12.5,"time":4}}"#,
        )
        .unwrap();
        assert_eq!(
            r.location,
            Some(Location {
                lat: -6.2,
                lon: 106.8,
                accuracy_m: 12.5,
                time: 4,
                trusted: true
            })
        );
    }

    #[test]
    fn agent_seconds_become_milliseconds() {
        assert_eq!(timestamp_ms(1_797_608_063), 1_797_608_063_000);
        assert_eq!(timestamp_ms(1_797_608_063_000), 1_797_608_063_000);
        assert_eq!(timestamp_ms(0), 0);
    }

    #[test]
    fn haversine_known_distances() {
        assert!(haversine_m(-6.0, 106.0, -6.0, 106.0).abs() < 1e-6);
        // One degree of latitude on a 6371 km sphere is ~111.195 km.
        let d = haversine_m(0.0, 0.0, 1.0, 0.0);
        assert!((d - 111_195.0).abs() < 10.0, "got {d}");
    }

    #[test]
    fn every_capability_is_off_until_the_parent_turns_it_on() {
        let (s, dir) = fresh_state("caps-default");
        assert_eq!(s.capabilities, Capabilities::default());
        assert!(rules_json(&s).contains(
            r#""capabilities":{"location":false,"comms":false,"keywords":false,"web":false,"web_history":false,"notifications":false,"data_usage":false}"#
        ));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_capability_turned_on_is_sent_to_the_phone_and_survives_a_restart() {
        let (mut s, dir) = fresh_state("caps-set");
        s.set_capability("location", true).unwrap();
        s.set_capability("comms", true).unwrap();
        s.set_capability("comms", false).unwrap();
        assert!(rules_json(&s).contains(
            r#""capabilities":{"location":true,"comms":false,"keywords":false,"web":false,"web_history":false,"notifications":false,"data_usage":false}"#
        ));
        let reloaded = load_or_init(&dir);
        assert_eq!(
            reloaded.capabilities,
            Capabilities {
                location: true,
                comms: false,
                keywords: false,
                web: false,
                web_history: false,
                notifications: false,
                data_usage: false,
            }
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn remote_request_is_device_bound_and_frame_is_read_once() {
        let (mut s, dir) = fresh_state("remote");
        assert!(s.start_remote_session("dev_1", "camera_front").is_err());
        s.set_remote_session_consent(true).unwrap();
        let request = s.start_remote_session("dev_1", "camera_front").unwrap();
        assert!(
            try_rules_json(&s, "dev_1")
                .unwrap()
                .contains("remote_request")
        );
        assert!(
            !try_rules_json(&s, "dev_2")
                .unwrap()
                .contains("remote_request")
        );
        let frame = opg_core::events::remote::RemoteFrame::new(
            &request.id,
            "camera_front",
            "image/jpeg",
            "AAAA",
            3,
        )
        .unwrap();
        s.record_remote_frame(frame).unwrap();
        assert!(s.take_remote_frame(&request.id).is_some());
        assert!(s.take_remote_frame(&request.id).is_none());
        s.set_remote_session_consent(false).unwrap();
        assert!(
            !try_rules_json(&s, "dev_1")
                .unwrap()
                .contains("remote_request")
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn blocked_attempts_are_validated_and_capped() {
        let (mut s, dir) = fresh_state("blocked-attempts");
        let attempts = (0..105)
            .map(|i| {
                opg_core::events::blocked::BlockedAttempt::new(
                    "call",
                    &format!("+6281{i}"),
                    i,
                    "blocked",
                )
                .unwrap()
            })
            .collect();
        s.record_blocked_attempts("dev_1", attempts);
        let stored = s.comms.get("dev_1").unwrap();
        assert_eq!(stored.blocked_attempts.len(), 100);
        assert_eq!(stored.blocked_attempts.last().unwrap().time_ms, 104);
        let bad = opg_core::events::blocked::BlockedAttempt {
            kind: "call".into(),
            number: String::new(),
            time_ms: 1,
            action: "blocked".into(),
        };
        s.record_blocked_attempts("dev_1", vec![bad]);
        assert_eq!(s.comms.get("dev_1").unwrap().blocked_attempts.len(), 100);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn content_request_is_only_sent_to_its_device() {
        let (mut s, dir) = fresh_state("content-device");
        s.set_message_content_consent(true).unwrap();
        s.request_content(
            "dev_1",
            opg_core::events::content::ContentKind::Sms,
            "sms:1",
        )
        .unwrap();
        assert!(
            try_rules_json(&s, "dev_1")
                .unwrap()
                .contains("content_request")
        );
        assert!(
            !try_rules_json(&s, "dev_2")
                .unwrap()
                .contains("content_request")
        );
        s.set_message_content_consent(false).unwrap();
        assert!(
            !try_rules_json(&s, "dev_1")
                .unwrap()
                .contains("content_request")
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn content_result_needs_the_matching_request_and_is_read_once() {
        let (mut s, dir) = fresh_state("content-gate");
        assert!(
            s.request_content(
                "dev_1",
                opg_core::events::content::ContentKind::Sms,
                "sms:1",
            )
            .is_err()
        );
        s.set_message_content_consent(true).unwrap();
        let request = s
            .request_content(
                "dev_1",
                opg_core::events::content::ContentKind::Sms,
                "sms:1",
            )
            .unwrap();
        let wrong = opg_core::events::content::ContentResult::new("other", "tidak boleh").unwrap();
        assert!(s.record_content_result(wrong).is_err());
        assert!(s.take_content_result(&request.id).is_none());
        let right = opg_core::events::content::ContentResult::new(&request.id, "rahasia").unwrap();
        s.record_content_result(right).unwrap();
        assert_eq!(s.take_content_result(&request.id).unwrap().text, "rahasia");
        assert!(s.take_content_result(&request.id).is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_unknown_capability_is_refused_and_changes_nothing() {
        let (mut s, dir) = fresh_state("caps-unknown");
        assert!(s.set_capability("camera", true).is_err());
        assert_eq!(s.capabilities, Capabilities::default());
        assert!(!dir.join("capabilities.json").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    /// A fresh state with every sec2 capability turned on, for tests of the data they gate.
    fn consented_state(name: &str) -> (SyncState, PathBuf) {
        let (mut s, dir) = fresh_state(name);
        for c in ["location", "comms", "keywords"] {
            s.set_capability(c, true).unwrap();
        }
        (s, dir)
    }

    #[test]
    fn a_status_push_keeps_nothing_the_parent_has_not_turned_on() {
        let (s, dir) = fresh_state("caps-drop");
        let sync = SharedSyncState::new(s);
        let pairing = paired_pixel(&dir);
        let body = r#"{"token":"tok","foreground_package":"com.x","timestamp":5,
            "location":{"lat":-6.2,"lon":106.8},
            "comms":{"sms":[{"address":"+6281","kind":"received","time_ms":5}]},
            "keyword_alerts":[{"keyword":"judi","kind":"typed","app":"com.x","address":"","time_ms":5}]}"#;
        let (_, alerts) = handle_status(&pairing, &sync, body);
        let s = sync.lock().unwrap();
        assert!(alerts.is_empty());
        assert_eq!(s.statuses["tok"].foreground_package, "com.x"); // the push itself is kept
        assert!(s.statuses["tok"].location.is_none());
        assert!(!s.comms.contains_key("tok"));
        assert!(s.keyword_alerts.is_empty());
        drop(s);
        let _ = fs::remove_dir_all(&dir);
    }

    fn fresh_state(name: &str) -> (SyncState, PathBuf) {
        let dir = std::env::temp_dir().join(format!("opg-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        (load_or_init(&dir), dir)
    }

    /// Every byte of the encrypted database and its WAL, for "nothing readable
    /// reached the disk" assertions.
    fn store_bytes(dir: &Path) -> Vec<u8> {
        let mut bytes = Vec::new();
        for entry in fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            if entry.file_name().to_string_lossy().starts_with("state.db") {
                bytes.extend(fs::read(entry.path()).unwrap());
            }
        }
        bytes
    }

    #[test]
    fn location_samples_are_stored_once_and_pruned() {
        let (mut s, dir) = fresh_state("location-history");
        let now = 1_000_000_000_000u64;
        let fix = Location {
            lat: -6.2,
            lon: 106.8,
            accuracy_m: 12.0,
            time: now / 1000,
            trusted: false,
        };
        s.record_location("tok", &fix, now);
        // The same fix in the next status push is not stored twice.
        s.record_location("tok", &fix, now + 30_000);
        {
            let storage = s.store.storage.clone().unwrap();
            let page = storage
                .query(opg_core::RecordKind::Location, 0, u64::MAX, 10, 0)
                .unwrap();
            assert_eq!(page.len(), 1);
            assert!(page[0].payload_json.contains("\"trusted\":false"));
        }
        // Eight days later the old sample is gone after the hourly prune.
        let later = now + 8 * 24 * 60 * 60 * 1000;
        let newer = Location {
            time: later / 1000,
            ..fix
        };
        s.record_location("tok", &newer, later);
        let storage = s.store.storage.clone().unwrap();
        let page = storage
            .query(opg_core::RecordKind::Location, 0, u64::MAX, 10, 0)
            .unwrap();
        assert_eq!(page.len(), 1);
        assert_eq!(page[0].occurred_at_ms, later);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_corrupt_rules_record_stops_the_phone_lifting_every_limit() {
        let (_, dir) = fresh_state("corrupt-rules");
        {
            let store = StateStore::open(&dir).unwrap();
            store
                .storage
                .as_ref()
                .unwrap()
                .append(opg_core::RecordInput {
                    id: state_id("rules.json"),
                    kind: kind_for("rules.json"),
                    device_id: DEVICE_ID.into(),
                    occurred_at_ms: now_ms(),
                    payload_json: "{}".into(), // valid JSON, wrong shape for the rules
                })
                .unwrap();
        }
        let state = Mutex::new(load_or_init(&dir));
        assert!(state.lock().unwrap().rules_corrupt());
        assert_eq!(handle_rules(&state, "dev").status_code().0, 503);
        // Saving the source again clears its unreadable mark without a restart.
        state
            .lock()
            .unwrap()
            .set_blocked_packages(vec!["com.ok".into()])
            .unwrap();
        assert!(!state.lock().unwrap().rules_corrupt());
        assert_eq!(handle_rules(&state, "dev").status_code().0, 200);
    }

    #[test]
    fn a_missing_rules_file_is_not_corruption() {
        let (_, dir) = fresh_state("missing-rules");
        let state = Mutex::new(load_or_init(&dir));
        assert!(!state.lock().unwrap().rules_corrupt());
        assert_eq!(handle_rules(&state, "dev").status_code().0, 200);
    }

    #[test]
    fn two_log_rows_at_the_same_millisecond_are_both_kept() {
        let (mut state, _) = fresh_state("same-ms-log");
        let push = || Comms {
            calls: vec![CallEntry {
                number: "0812".into(),
                name: String::new(),
                kind: "incoming".into(),
                time_ms: 7,
                duration_s: 0,
            }],
            sms: vec![
                SmsEntry {
                    id: "1".into(),
                    address: "0812".into(),
                    kind: "received".into(),
                    time_ms: 7,
                    blocked: false,
                },
                SmsEntry {
                    id: "2".into(),
                    address: "0812".into(),
                    kind: "sent".into(),
                    time_ms: 7,
                    blocked: false,
                },
            ],
            contacts: vec![],
            blocked_attempts: vec![],
        };
        state.record_comms("tok", push());
        state.record_comms("tok", push()); // the same rows again must not duplicate
        assert_eq!(state.comms["tok"].calls.len(), 1);
        assert_eq!(state.comms["tok"].sms.len(), 2);
    }

    fn school() -> Zone {
        Zone {
            name: "School".into(),
            lat: -6.1754,
            lon: 106.8272,
            radius_m: 200.0,
        }
    }

    const AT_SCHOOL: Location = Location {
        lat: -6.1754,
        lon: 106.8272,
        accuracy_m: 5.0,
        time: 0,
        trusted: true,
    };
    const FAR_AWAY: Location = Location {
        lat: -6.9175,
        lon: 107.6191,
        accuracy_m: 5.0,
        time: 0,
        trusted: true,
    };

    #[test]
    fn geofence_logs_transitions_but_not_first_sighting_or_staying() {
        let (mut s, dir) = fresh_state("geofence");
        s.set_zones(vec![school()]).unwrap();
        let (zones, seeded) = s.record_location("t", &AT_SCHOOL, 1); // seeds only
        assert_eq!(zones, vec!["School"]);
        assert!(seeded.is_empty());
        assert!(s.record_location("t", &AT_SCHOOL, 2).1.is_empty()); // staying inside
        let (zones, left) = s.record_location("t", &FAR_AWAY, 3);
        assert!(zones.is_empty());
        let (_, entered) = s.record_location("t", &AT_SCHOOL, 4);
        // Each call returns exactly the events it caused: those are what get alerted.
        assert_eq!(
            left.iter().chain(&entered).cloned().collect::<Vec<_>>(),
            s.geofence_events
        );
        let got: Vec<(&str, bool, u64)> = s
            .geofence_events
            .iter()
            .map(|e| (e.zone.as_str(), e.entered, e.timestamp))
            .collect();
        assert_eq!(got, vec![("School", false, 3), ("School", true, 4)]);
        // Persisted, so the log survives a dashboard restart.
        assert_eq!(load_or_init(&dir).geofence_events, s.geofence_events);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn deleting_a_zone_does_not_log_an_exit() {
        let (mut s, dir) = fresh_state("zone-delete");
        s.set_zones(vec![school()]).unwrap();
        s.record_location("t", &AT_SCHOOL, 1);
        s.set_zones(vec![]).unwrap();
        let (zones, events) = s.record_location("t", &AT_SCHOOL, 2);
        assert!(zones.is_empty() && events.is_empty());
        assert!(s.geofence_events.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    /// Pairing state with one device, "Pixel 7", whose token is "tok".
    fn paired_pixel(dir: &Path) -> SharedPairingState {
        let devices = dir.join("paired-devices.json");
        fs::write(
            &devices,
            r#"[{"token":"tok","device_name":"Pixel 7","paired_at":0}]"#,
        )
        .unwrap();
        SharedPairingState::new(crate::pairing::load_or_init_state(devices))
    }

    #[test]
    fn status_alerts_name_the_device_and_only_for_paired_tokens() {
        let (mut s, dir) = consented_state("alerts");
        s.set_zones(vec![school()]).unwrap();
        let sync = SharedSyncState::new(s);
        let pairing = paired_pixel(&dir);
        let at = |token: &str, lat: f64, lon: f64, ts: u64| {
            format!(
                r#"{{"token":"{token}","foreground_package":"x","timestamp":{ts},"location":{{"lat":{lat},"lon":{lon}}}}}"#
            )
        };
        let alerts = |body: String| handle_status(&pairing, &sync, &body).1;
        assert!(alerts(at("tok", FAR_AWAY.lat, FAR_AWAY.lon, 1)).is_empty()); // first sighting
        assert_eq!(
            alerts(at("tok", AT_SCHOOL.lat, AT_SCHOOL.lon, 2)),
            vec!["Pixel 7 entered School"]
        );
        assert_eq!(
            alerts(at("tok", FAR_AWAY.lat, FAR_AWAY.lon, 3)),
            vec!["Pixel 7 left School"]
        );
        assert!(alerts(at("stranger", AT_SCHOOL.lat, AT_SCHOOL.lon, 4)).is_empty()); // 401, no alert
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn sos_alerts_are_stored_once_by_id_and_dismissed() {
        let (mut s, dir) = fresh_state("sos-alerts");
        let sos = PhoneSos {
            id: "abc".into(),
            time: 900,
            lat: Some(-6.2),
            lon: Some(106.8),
        };
        assert_eq!(s.record_sos("tok", vec![sos.clone()], 1000).len(), 1);
        // The phone resends until the response arrives.
        assert!(s.record_sos("tok", vec![sos], 1000).is_empty());
        assert_eq!(s.sos_alerts.len(), 1);
        s.dismiss_sos("abc");
        assert!(s.sos_alerts.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn emergency_contact_must_look_like_a_number() {
        let (mut s, dir) = fresh_state("emergency-contact");
        assert!(s.set_emergency_contact("abc".into()).is_err());
        assert!(s.set_emergency_contact("123".into()).is_err());
        s.set_emergency_contact("+62 812-3456-7890".into()).unwrap();
        assert_eq!(s.emergency_contact, "+62 812-3456-7890");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn domain_visits_are_stored_once_and_cleared_per_device() {
        let (mut s, dir) = fresh_state("domain-history");
        let now = 1_000_000_000_000u64;
        let visit_a = PhoneDomainVisit {
            domain: "https://Contoh.com/x".into(),
            count: 3,
            time: now,
        };
        let visit_b = PhoneDomainVisit {
            domain: "lain.com".into(),
            count: 1,
            time: now + 1,
        };
        s.record_domain_visits("tok-a", vec![visit_a.clone()], now);
        // A resend of the same aggregate keeps one record.
        s.record_domain_visits("tok-a", vec![visit_a], now);
        s.record_domain_visits("tok-b", vec![visit_b], now + 1);
        let history = s.domain_history(None);
        assert_eq!(history.len(), 2);
        let a = history.iter().find(|e| e.token == "tok-a").unwrap();
        assert_eq!(a.domain, "contoh.com"); // normalized
        assert_eq!(a.count, 3);
        assert_eq!(s.domain_history(Some("tok-a")).len(), 1);
        assert_eq!(s.clear_domain_history("tok-a").unwrap(), 1);
        assert!(s.domain_history(Some("tok-a")).is_empty());
        assert_eq!(s.domain_history(None).len(), 1);
        let id = s.domain_history(None)[0].id.clone();
        assert!(s.delete_domain_entry(&id).unwrap());
        assert!(s.domain_history(None).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn notification_summary_validates_and_clears_with_the_capability() {
        let (mut s, dir) = fresh_state("notifications");
        let now = 1_000_000_000_000u64;
        s.record_notifications(
            "tok",
            vec![
                PhoneNotification {
                    package: "com.contoh".into(),
                    count: 3,
                    muted: true,
                    time_ms: now,
                },
                PhoneNotification {
                    package: "bad package!".into(),
                    count: 1,
                    muted: false,
                    time_ms: now,
                },
                PhoneNotification {
                    package: "com.zero".into(),
                    count: 0,
                    muted: false,
                    time_ms: now,
                },
            ],
            now,
        );
        let all = s.notification_summary(None);
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].package, "com.contoh");
        assert!(all[0].muted);
        // A later summary for the same package replaces the earlier one.
        s.record_notifications(
            "tok",
            vec![PhoneNotification {
                package: "com.contoh".into(),
                count: 1,
                muted: false,
                time_ms: now + 1,
            }],
            now + 1,
        );
        assert_eq!(s.notification_summary(Some("tok"))[0].count, 1);
        assert_eq!(load_or_init(&dir).notification_summary(None).len(), 1);
        s.set_capability("notifications", true).unwrap();
        s.set_capability("notifications", false).unwrap();
        assert!(s.notification_summary(None).is_empty());
        // Unpairing drops it too.
        s.record_notifications(
            "tok",
            vec![PhoneNotification {
                package: "com.contoh".into(),
                count: 2,
                muted: false,
                time_ms: now,
            }],
            now,
        );
        s.forget_device_logs("tok");
        assert!(s.notification_summary(None).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn web_status_is_validated_before_it_is_shown() {
        let (s, dir) = fresh_state("web-status");
        let sync = SharedSyncState::new(s);
        let pairing = paired_pixel(&dir);
        let body =
            r#"{"token":"tok","foreground_package":"x","timestamp":5,"web_status":"active"}"#;
        handle_status(&pairing, &sync, body);
        assert_eq!(
            sync.lock().unwrap().statuses["tok"].web_status.as_deref(),
            Some("active")
        );
        let body =
            r#"{"token":"tok","foreground_package":"x","timestamp":6,"web_status":"hacked"}"#;
        handle_status(&pairing, &sync, body);
        assert_eq!(sync.lock().unwrap().statuses["tok"].web_status, None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn phone_evaluated_zone_events_replace_the_fallback_and_are_kept_once() {
        let (mut s, dir) = consented_state("phone-geofence");
        s.set_zones(vec![school()]).unwrap();
        let sync = SharedSyncState::new(s);
        let pairing = paired_pixel(&dir);
        let at = |lat: f64, events: &str| {
            format!(
                r#"{{"token":"tok","foreground_package":"x","timestamp":1000,"location":{{"lat":{lat},"lon":106.8272}},"geofence_events":{events}}}"#
            )
        };
        let alerts = |body: String| handle_status(&pairing, &sync, &body).1;
        // Seed the dashboard fallback presence outside the zone.
        assert!(alerts(at(FAR_AWAY.lat, "[]")).is_empty());
        // The phone is inside but reports no transition: the dashboard must not
        // invent one from its own evaluation.
        assert!(alerts(at(AT_SCHOOL.lat, "[]")).is_empty());
        assert!(sync.lock().unwrap().geofence_events.is_empty());
        // A real phone event is stored and alerted once, even when resent.
        let event = r#"[{"zone":"School","entered":true,"time":900}]"#;
        assert_eq!(
            alerts(at(AT_SCHOOL.lat, event)),
            vec!["Pixel 7 entered School"]
        );
        assert!(alerts(at(AT_SCHOOL.lat, event)).is_empty());
        assert_eq!(sync.lock().unwrap().geofence_events.len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn status_location_is_kept_in_history() {
        let (mut s, dir) = consented_state("location-history");
        s.capabilities.location = true;
        let sync = SharedSyncState::new(s);
        let pairing = paired_pixel(&dir);
        let now_sec = 1_797_608_699;
        let body = format!(
            r#"{{"token":"tok","foreground_package":"x","timestamp":{now_sec},"location":{{"lat":-6.23,"lon":106.87,"accuracy_m":5,"time":{now_sec},"trusted":true}},"geofence_events":[]}}"#
        );
        handle_status(&pairing, &sync, &body);
        assert!(
            sync.lock().unwrap().statuses["tok"].location.is_some(),
            "location survived consent filtering"
        );
        let history = sync.lock().unwrap().location_history(None);
        assert_eq!(
            history.len(),
            1,
            "a status location must become a history sample"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn status_request_parses_weekly_usage() {
        let r: StatusRequest = serde_json::from_str(
            r#"{"token":"t","foreground_package":"com.x","timestamp":5,"weekly_usage":{"com.a":60000}}"#,
        )
        .unwrap();
        assert_eq!(r.weekly_usage["com.a"], 60000);
    }

    fn call(number: &str, name: &str, time_ms: u64) -> CallEntry {
        CallEntry {
            number: number.into(),
            name: name.into(),
            kind: "incoming".into(),
            time_ms,
            duration_s: 0,
        }
    }

    #[test]
    fn comms_log_merges_so_deleted_rows_stay_and_names_refresh() {
        let (mut s, dir) = fresh_state("comms");
        let mom = Contact {
            name: "Mom".into(),
            number: "+6281".into(),
        };
        let first = vec![call("+6281", "", 1), call("+6282", "", 2)];
        s.record_comms(
            "t",
            Comms {
                calls: first,
                sms: vec![],
                contacts: vec![mom.clone()],
                blocked_attempts: vec![],
            },
        );
        // Row 1 was deleted on the phone, row 2 now has a cached name, row 3 is new.
        let second = vec![call("+6282", "Dad", 2), call("+6283", "", 3)];
        s.record_comms(
            "t",
            Comms {
                calls: second,
                ..Default::default()
            },
        );
        let c = &s.comms["t"];
        assert_eq!(
            c.calls,
            vec![
                call("+6283", "", 3),
                call("+6282", "Dad", 2),
                call("+6281", "", 1)
            ]
        );
        assert_eq!(c.contacts, vec![mom]); // an empty list (not granted) keeps them
        // Persisted, and gone once the device is unpaired.
        assert_eq!(load_or_init(&dir).comms, s.comms);
        s.forget_device_logs("t");
        assert!(load_or_init(&dir).comms.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn comms_log_keeps_only_the_newest_rows() {
        let (mut s, dir) = fresh_state("comms-cap");
        let calls = (0..MAX_LOG_ENTRIES as u64 + 5)
            .map(|t| call("+6281", "", t))
            .collect();
        s.record_comms(
            "t",
            Comms {
                calls,
                ..Default::default()
            },
        );
        let kept = &s.comms["t"].calls;
        assert_eq!(kept.len(), MAX_LOG_ENTRIES);
        assert_eq!(kept.last().map(|c| c.time_ms), Some(5)); // 0..=4, the oldest, dropped
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn message_text_is_never_stored_even_if_sent() {
        let (s, dir) = consented_state("comms-text");
        let sync = SharedSyncState::new(s);
        let pairing = paired_pixel(&dir);
        let body = r#"{"token":"tok","foreground_package":"x","timestamp":1,"comms":{"sms":[
            {"address":"+6281","kind":"received","time_ms":5,"body":"SECRET-TEXT"}]}}"#;
        handle_status(&pairing, &sync, body);
        assert_eq!(sync.lock().unwrap().comms["tok"].sms.len(), 1);
        let disk = String::from_utf8_lossy(&store_bytes(&dir)).into_owned();
        assert!(
            !disk.contains("SECRET-TEXT"),
            "the text must not reach the disk"
        );
        assert_eq!(sync.lock().unwrap().comms["tok"].sms[0].address, "+6281");
        let _ = fs::remove_dir_all(&dir);
    }
    /// A status push from "tok" carrying `alerts` (a JSON array).
    fn push_alerts(
        pairing: &SharedPairingState,
        sync: &SharedSyncState,
        alerts: &str,
    ) -> Vec<String> {
        let body = format!(
            r#"{{"token":"tok","foreground_package":"x","timestamp":1,"keyword_alerts":{alerts}}}"#
        );
        handle_status(pairing, sync, &body).1
    }

    const TYPED_AND_SMS: &str = r#"[
        {"keyword":"judi","kind":"typed","app":"com.whatsapp","address":"","time_ms":5},
        {"keyword":"narkoba","kind":"sms-received","app":"","address":"+6281","time_ms":6}]"#;

    #[test]
    fn keyword_alerts_notify_once_name_the_device_and_persist() {
        let (s, dir) = consented_state("keywords");
        let sync = SharedSyncState::new(s);
        let pairing = paired_pixel(&dir);
        assert_eq!(
            push_alerts(&pairing, &sync, TYPED_AND_SMS),
            vec![
                "Pixel 7 got an SMS with \"narkoba\" from +6281", // newest first
                "Pixel 7 typed \"judi\" in com.whatsapp",
            ]
        );
        // The same push again (its response got lost): stored once, no second notification.
        assert!(push_alerts(&pairing, &sync, TYPED_AND_SMS).is_empty());
        // A push that repeats one alert within itself: one notification, one row.
        let twice = r#"[{"keyword":"x","kind":"seen","app":"a","time_ms":7},{"keyword":"x","kind":"seen","app":"a","time_ms":7}]"#;
        assert_eq!(push_alerts(&pairing, &sync, twice).len(), 1);
        let stored = sync.lock().unwrap().keyword_alerts.clone();
        assert_eq!(stored.len(), 3);
        assert!(stored.iter().all(|a| a.token == "tok"));
        assert_eq!(load_or_init(&dir).keyword_alerts, stored);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn keyword_alert_keeps_no_text_and_no_payload_token() {
        let (s, dir) = consented_state("keywords-text");
        let sync = SharedSyncState::new(s);
        let pairing = paired_pixel(&dir);
        push_alerts(
            &pairing,
            &sync,
            r#"[{"token":"someone-else","keyword":"judi","kind":"seen","app":"com.x","time_ms":5,"text":"SECRET-TEXT"}]"#,
        );
        let disk = String::from_utf8_lossy(&store_bytes(&dir)).into_owned();
        assert!(
            !disk.contains("judi") && !disk.contains("SECRET-TEXT"),
            "{disk}"
        );
        assert_eq!(sync.lock().unwrap().keyword_alerts[0].token, "tok");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_backlog_of_keyword_alerts_collapses_into_one_summary_line() {
        let (s, dir) = consented_state("keywords-burst");
        let sync = SharedSyncState::new(s);
        let pairing = paired_pixel(&dir);
        let many: Vec<String> = (0..10)
            .map(|t| format!(r#"{{"keyword":"judi","kind":"seen","app":"com.x","time_ms":{t}}}"#))
            .collect();
        let lines = push_alerts(&pairing, &sync, &format!("[{}]", many.join(",")));
        assert_eq!(lines.len(), MAX_NOTIFIED_ALERTS + 1);
        assert_eq!(lines.last().unwrap(), "Pixel 7: 7 more keyword alerts");
        assert_eq!(sync.lock().unwrap().keyword_alerts.len(), 10); // all kept, only notifications capped
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn unpairing_forgets_only_that_devices_keyword_alerts() {
        let (mut s, dir) = fresh_state("keywords-unpair");
        let alert = |time_ms| KeywordAlert {
            token: String::new(),
            keyword: "judi".into(),
            kind: "seen".into(),
            app: "com.x".into(),
            address: String::new(),
            time_ms,
        };
        s.record_keyword_alerts("a", vec![alert(1)]);
        s.record_keyword_alerts("b", vec![alert(2)]);
        s.forget_device_logs("a");
        let left: Vec<String> = load_or_init(&dir)
            .keyword_alerts
            .into_iter()
            .map(|a| a.token)
            .collect();
        assert_eq!(left, vec!["b"]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn unpairing_forgets_that_devices_zone_visits_usage_and_presence() {
        let (mut s, dir) = fresh_state("unpair-history");
        s.set_zones(vec![school()]).unwrap();
        for t in ["a", "b"] {
            s.record_location(t, &FAR_AWAY, 1);
            s.record_location(t, &AT_SCHOOL, 2); // entered School
            s.set_weekly_usage(t.into(), WeeklyUsage::from([("com.x".to_string(), 60_000)]));
        }
        s.forget_device_logs("a");
        let saved = load_or_init(&dir);
        let event_tokens: Vec<&str> = saved
            .geofence_events
            .iter()
            .map(|e| e.token.as_str())
            .collect();
        assert_eq!(event_tokens, vec!["b"]);
        assert_eq!(saved.weekly_usage.keys().collect::<Vec<_>>(), vec!["b"]);
        // Paired again later, its first fix only seeds presence: no stale "left School".
        assert!(s.record_location("a", &FAR_AWAY, 3).1.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_push_that_waited_out_an_unpair_records_nothing() {
        let (s, dir) = consented_state("unpair-race");
        let sync = SharedSyncState::new(s);
        let pairing = paired_pixel(&dir);
        let body = r#"{"token":"tok","foreground_package":"x","timestamp":5,"weekly_usage":{"com.x":60000},
            "comms":{"calls":[{"number":"+62811","kind":"incoming","time_ms":1}]}}"#;
        let (status, saved) = std::thread::scope(|s| {
            let held = sync.lock().unwrap(); // the push queues behind another phone's save
            let push = s.spawn(|| handle_status(&pairing, &sync, body).0.status_code().0);
            std::thread::sleep(std::time::Duration::from_millis(200));
            // The parent unpairs meanwhile: same steps as the unpair_device command.
            pairing.lock().unwrap().unpair("tok").unwrap();
            drop(held);
            sync.lock().unwrap().forget_device_logs("tok");
            (push.join().unwrap(), load_or_init(&dir))
        });
        assert_eq!(status, 401);
        assert!(saved.weekly_usage.is_empty() && saved.comms.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_daily_limit_longer_than_a_day_is_refused() {
        let (mut s, dir) = fresh_state("limit-bounds");
        s.set_time_limits(HashMap::from([("com.x".to_string(), 1440)]))
            .unwrap();
        assert!(
            s.set_time_limits(HashMap::from([("com.x".to_string(), 1441)]))
                .is_err()
        );
        assert_eq!(load_or_init(&dir).time_limits["com.x"], 1440); // the refused one never saved
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_change_that_cannot_be_saved_never_reaches_the_phone() {
        let (mut s, dir) = fresh_state("unsaved-changes");
        s.store.storage = None; // a store that cannot write, like a full or dead disk
        assert!(
            s.set_time_limits(HashMap::from([("com.x".to_string(), 30)]))
                .is_err()
        );
        assert!(s.set_blocked_packages(vec!["com.y".into()]).is_err());
        assert!(s.set_capability("comms", true).is_err());
        let rules = rules_json(&s);
        assert!(
            !rules.contains("com.x") && !rules.contains("com.y"),
            "{rules}"
        );
        assert!(!s.capabilities.comms);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn importing_a_backup_reloads_the_running_state() {
        let (mut s, dir) = fresh_state("import-reload");
        s.set_blocked_packages(vec!["com.a".into()]).unwrap();
        let backup = dir.join("backup.opgx");
        s.export_state(
            backup.to_string_lossy().into_owned(),
            "correct horse".into(),
        )
        .unwrap();
        s.store
            .storage
            .as_ref()
            .unwrap()
            .delete(state_id("rules.json"))
            .unwrap();
        s.store.reload().unwrap();
        s.load_into();
        assert!(s.blocked_packages.is_empty());
        let report = s
            .import_state(
                backup.to_string_lossy().into_owned(),
                "correct horse".into(),
            )
            .unwrap();
        assert_eq!(report.inserted, 1);
        assert_eq!(s.blocked_packages, vec!["com.a"]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn keywords_persist_and_reach_the_phone() {
        let (mut s, dir) = fresh_state("keywords-list");
        s.set_keywords(vec!["judi online".into()]).unwrap();
        assert!(rules_json(&s).contains(r#""keywords":["judi online"]"#));
        assert_eq!(load_or_init(&dir).keywords, vec!["judi online"]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn call_rules_persist_and_reach_the_phone() {
        let (mut s, dir) = fresh_state("call-rules");
        let rules = CallRules {
            blocked: vec!["+62 812-3456".into()],
            allowed: vec![],
            allowed_only: true,
        };
        s.set_call_rules(rules.clone()).unwrap();
        assert!(rules_json(&s).contains(
            r#""call_rules":{"blocked":["+62 812-3456"],"allowed":[],"allowed_only":true}"#
        ));
        assert_eq!(load_or_init(&dir).call_rules, rules);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn call_rules_saved_before_this_version_load_as_none() {
        assert_eq!(
            serde_json::from_str::<CallRules>("{}").unwrap(),
            CallRules::default()
        );
    }

    #[test]
    fn downtime_and_always_allowed_persist_and_reach_the_phone() {
        let (mut s, dir) = fresh_state("downtime-list");
        let schedule = DowntimeSchedule {
            active: true,
            days: vec![
                opg_core::policy::model::Weekday::Mon,
                opg_core::policy::model::Weekday::Sun,
            ],
            start_minute: 1320,
            end_minute: 360,
        };
        s.set_downtime(vec![schedule.clone()]).unwrap();
        s.set_always_allowed(vec!["com.school".into()]).unwrap();
        assert!(rules_json(&s).contains(
            r#""downtime":[{"active":true,"days":["mon","sun"],"start_minute":1320,"end_minute":360}],"always_allowed":["com.school"]"#
        ));
        let saved = load_or_init(&dir);
        assert_eq!(saved.downtime, vec![schedule]);
        assert_eq!(saved.always_allowed, vec!["com.school"]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn downtime_setter_refuses_an_invalid_window_and_keeps_the_old_one() {
        let (mut s, dir) = fresh_state("downtime-invalid");
        let good = DowntimeSchedule {
            active: true,
            days: vec![opg_core::policy::model::Weekday::Mon],
            start_minute: 600,
            end_minute: 700,
        };
        s.set_downtime(vec![good.clone()]).unwrap();
        let bad = DowntimeSchedule {
            start_minute: 1440,
            ..good.clone()
        };
        assert!(s.set_downtime(vec![bad]).is_err());
        assert_eq!(s.downtime, vec![good]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn status_payload_without_enforcement_failures_still_parses() {
        let req: StatusRequest =
            serde_json::from_str(r#"{"token":"t","foreground_package":"com.x","timestamp":1}"#)
                .unwrap();
        assert!(req.enforcement_failures.is_empty());
    }

    #[test]
    fn enforcement_failures_are_deduplicated_and_capped() {
        let mut list = vec![
            EnforcementFailure {
                code: "home_failed".into(),
                package: "com.a".into(),
            },
            EnforcementFailure {
                code: "home_failed".into(),
                package: "com.a".into(),
            },
            EnforcementFailure {
                code: "home_failed".into(),
                package: "com.b".into(),
            },
        ];
        for i in 0..60 {
            list.push(EnforcementFailure {
                code: "suspend_error".into(),
                package: format!("p{i}"),
            });
        }
        let cleaned = clean_failures(list);
        assert_eq!(cleaned.len(), 50);
        assert_eq!(cleaned[0].package, "com.a");
        assert_eq!(cleaned[1].package, "com.b");
    }

    #[test]
    fn app_exceptions_are_saved_sent_and_cleared() {
        let dir = std::env::temp_dir().join(format!("opg-exc-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let mut s = load_or_init(&dir);
        assert!(s.grant_app_exception("com.game".into(), 0).is_err());
        assert!(s.grant_app_exception("com.game".into(), 61).is_err());
        s.grant_app_exception("com.game".into(), 15).unwrap();
        // Memberi lagi untuk paket yang sama mengganti entri lama, bukan menumpuk.
        s.grant_app_exception("com.game".into(), 30).unwrap();
        assert_eq!(s.app_exceptions.len(), 1);
        assert_eq!(s.app_exceptions[0].package, "com.game");

        // Pengecualian sampai ke payload aturan dan bertahan setelah restart.
        let json = rules_json(&s);
        assert!(json.contains("app_exceptions"), "{json}");
        assert!(json.contains("com.game"), "{json}");
        let saved = load_or_init(&dir);
        assert_eq!(saved.app_exceptions.len(), 1);

        s.clear_app_exceptions().unwrap();
        assert!(s.app_exceptions.is_empty());
        assert!(load_or_init(&dir).app_exceptions.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }
}
