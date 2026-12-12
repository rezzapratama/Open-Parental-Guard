//! Wrapper mDNS multicast di atas skema TXT murni `discovery`. Anak meng-
//! *advertise* layanan `_opg._tcp`; ortu *browse* dan memvalidasi TXT lewat
//! `discovery::parse_txt`, lalu menyambung TCP ke alamat+port yang ditemukan.
//!
//! Multicast tak dapat diuji andal di container CI, jadi tes live ditandai
//! `#[ignore]` dan dijalankan di perangkat nyata (Mac/HP di satu LAN).

use crate::discovery::{build_txt, parse_txt, SERVICE_TYPE};
use mdns_sd::{ServiceDaemon, ServiceEvent, ServiceInfo};
use std::collections::HashMap;
use std::net::IpAddr;
use std::time::Duration;

#[derive(Debug, thiserror::Error)]
pub enum MdnsError {
    #[error("mdns: {0}")]
    Daemon(#[from] mdns_sd::Error),
}

/// Peer opg yang ditemukan: alamat + port TCP tujuan sambung.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredPeer {
    pub addr: IpAddr,
    pub port: u16,
}

/// Handle advertise. Selama hidup, layanan tetap diumumkan; `drop` melepasnya.
pub struct Advertiser {
    daemon: ServiceDaemon,
    fullname: String,
}

/// Umumkan perangkat ini sebagai layanan `_opg._tcp` di port `port`.
/// `instance` = nama instance unik (mis. nama perangkat).
pub fn advertise(instance: &str, port: u16) -> Result<Advertiser, MdnsError> {
    let daemon = ServiceDaemon::new()?;
    let props: HashMap<String, String> = build_txt(port).into_iter().collect();
    let host = format!("{instance}.local.");
    let info = ServiceInfo::new(SERVICE_TYPE, instance, &host, "", port, props)?
        .enable_addr_auto();
    let fullname = info.get_fullname().to_string();
    daemon.register(info)?;
    Ok(Advertiser { daemon, fullname })
}

impl Drop for Advertiser {
    fn drop(&mut self) {
        // Best-effort: lepas layanan agar peer tak lihat alamat basi.
        let _ = self.daemon.unregister(&self.fullname);
        let _ = self.daemon.shutdown();
    }
}

/// Browse layanan `_opg._tcp`. Pegang handle untuk tarik peer tervalidasi.
pub struct Browser {
    daemon: ServiceDaemon,
    rx: mdns_sd::Receiver<ServiceEvent>,
}

/// Mulai browse. Peer yang TXT-nya tak cocok skema (`parse_txt`) diabaikan.
pub fn browse() -> Result<Browser, MdnsError> {
    let daemon = ServiceDaemon::new()?;
    let rx = daemon.browse(SERVICE_TYPE)?;
    Ok(Browser { daemon, rx })
}

impl Browser {
    /// Tunggu sampai satu peer opg valid ter-resolve, atau `timeout` habis.
    /// Mengembalikan `None` bila timeout tanpa peer valid.
    pub fn next_peer(&self, timeout: Duration) -> Option<DiscoveredPeer> {
        let deadline = std::time::Instant::now() + timeout;
        loop {
            let left = deadline.checked_duration_since(std::time::Instant::now())?;
            let event = self.rx.recv_timeout(left).ok()?;
            if let ServiceEvent::ServiceResolved(info) = event {
                let props: Vec<(String, String)> = info
                    .get_properties()
                    .iter()
                    .map(|p| (p.key().to_string(), p.val_str().to_string()))
                    .collect();
                if let Some(port) = parse_txt(&props) {
                    if let Some(addr) = info.get_addresses().iter().next() {
                        return Some(DiscoveredPeer {
                            addr: *addr,
                            port,
                        });
                    }
                }
            }
        }
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        let _ = self.daemon.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "multicast: jalankan di perangkat nyata (satu LAN), bukan container CI"]
    fn advertise_lalu_browse_temukan_diri() {
        let _adv = advertise("opg-uji", 5555).unwrap();
        let browser = browse().unwrap();
        let peer = browser
            .next_peer(Duration::from_secs(5))
            .expect("peer opg mestinya ter-resolve");
        assert_eq!(peer.port, 5555);
    }
}
