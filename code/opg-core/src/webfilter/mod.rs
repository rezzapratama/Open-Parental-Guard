//! Filter web dan riwayat domain bersama.
//!
//! Logika non-OS tinggal di sini: normalisasi domain, pencocokan daftar blokir,
//! parsing DNS, dan agregasi kunjungan. Shim Android hanya memasang VpnService,
//! soket, dan notifikasi.

pub mod catalog;
pub mod dns;
pub mod domain;
pub mod filterlist;
pub mod history;
pub mod model;

pub use catalog::{
    AppCatalog, AppCatalogEntry, AppCategory, AppSelection, CatalogError, DomainMatch,
};
pub use dns::{dns_nxdomain, dns_question, DnsQuestion};
pub use domain::{domain_blocked, normalize_host};
pub use filterlist::{
    FilterListError, FilterSubscription, ImportReport, ImportSample, SkippedCounts,
};
pub use history::VisitQueue;
pub use model::{WebFilterError, WebStatus, WebVisit};
