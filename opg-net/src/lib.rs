//! opg-net — transport LAN (RP0) Pagari Saja.
//!
//! M1 = LAN-only. Menyediakan transport TCP (frame length-prefixed opg-core) dan
//! helper skema discovery murni. Wrapper mDNS multicast (advertise/browse) ditunda
//! ke wiring perangkat (multicast tak bisa diuji di container; divalidasi di HP/desktop).

pub mod discovery;
pub mod tcp;
