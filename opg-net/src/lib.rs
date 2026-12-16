//! opg-net — transport LAN (RP0) Pagari Saja.
//!
//! M1 = LAN-only. Menyediakan transport TCP (frame length-prefixed opg-core),
//! skema discovery murni, dan wrapper mDNS multicast (advertise/browse) di atasnya.
//! Tes multicast live ditandai `#[ignore]` — dijalankan di perangkat nyata.

pub mod discovery;
pub mod mdns;
pub mod media;
pub mod tcp;
