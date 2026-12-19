//! Tipe aturan dan keputusan mesin kebijakan.
//!
//! Semua tipe di sini dipakai bersama oleh Rust, UniFFI (Android), dan
//! dashboard desktop (crate langsung). Bentuk JSON mengikuti
//! `specs/002-m2-policy-engine/data-model.md`.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Satu set kebijakan untuk satu perangkat anak.
#[derive(uniffi::Record, Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct FamilyRules {
    pub blocked_packages: Vec<String>,
    pub time_limits: HashMap<String, u32>,
    pub blocked_domains: Vec<String>,
    /// Domain ke label kategori untuk halaman blokir. Aditif.
    pub domain_categories: HashMap<String, String>,
    pub keywords: Vec<String>,
    pub call_rules: CallRules,
    pub capabilities: Capabilities,
    pub downtime: Vec<DowntimeSchedule>,
    pub always_allowed: Vec<String>,
    /// Pengecualian sementara dari orang tua. Aditif: klien lama mengabaikannya.
    pub app_exceptions: Vec<super::exception::TemporaryException>,
    /// Mode senyap dengan consent wali tercatat. Indikator OS tetap tampil.
    pub silent_mode: bool,
    /// Consent bukti tangkapan layar obrolan AI. Aditif.
    pub chat_evidence_consent: bool,
    /// Hapus bukti obrolan yang lebih lama dari waktu ini. Idempoten.
    pub chat_evidence_wipe_before_ms: u64,
    /// Opsi orang tua untuk menampilkan isi satu pesan atas permintaan. Aditif.
    pub message_content_consent: bool,
    /// Opsi orang tua untuk sesi kamera, mikrofon, atau layar. Aditif.
    pub remote_session_consent: bool,
}

/// Aturan panggilan masuk.
#[derive(uniffi::Record, Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct CallRules {
    pub blocked: Vec<String>,
    pub allowed: Vec<String>,
    pub allowed_only: bool,
}

/// Kapabilitas sensor yang diizinkan orang tua.
#[derive(uniffi::Record, Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct Capabilities {
    pub location: bool,
    pub comms: bool,
    pub keywords: bool,
    /// Web filter; domain history also needs web_history.
    #[serde(default)]
    pub web: bool,
    /// Store the domains the filter sees.
    #[serde(default)]
    pub web_history: bool,
    /// Per-app notification counts and mute state; never the content.
    #[serde(default)]
    pub notifications: bool,
    /// Per-app mobile and Wi-Fi bytes, never traffic content.
    #[serde(default)]
    pub data_usage: bool,
}

/// Satu jendela downtime. Hari menyatakan hari mulai jendela.
#[derive(uniffi::Record, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct DowntimeSchedule {
    pub active: bool,
    pub days: Vec<Weekday>,
    pub start_minute: u32,
    pub end_minute: u32,
}

/// Hari dalam sepekan. JSON memakai huruf kecil.
#[derive(uniffi::Enum, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Weekday {
    Mon,
    Tue,
    Wed,
    Thu,
    Fri,
    Sat,
    Sun,
}

/// Aksi penegakan aplikasi yang murni diputuskan mesin.
#[derive(uniffi::Enum, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AppAction {
    Allow,
    Close,
}

/// Alasan keputusan aplikasi.
#[derive(uniffi::Enum, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DecisionReason {
    Allowed,
    BlockedPackage,
    TimeLimitExceeded,
    Downtime,
}

/// Keputusan untuk satu paket aplikasi.
#[derive(uniffi::Record, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct AppDecision {
    pub action: AppAction,
    pub reason: DecisionReason,
}

/// Keputusan untuk satu teks domain atau URL.
#[derive(uniffi::Record, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct DomainDecision {
    pub blocked: bool,
    pub host: String,
    pub matched_domain: Option<String>,
    /// Label kategori domain yang cocok, bila orang tua memberinya. Aditif.
    pub category: Option<String>,
}

/// Alasan keputusan panggilan masuk.
#[derive(uniffi::Enum, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CallReason {
    Allowed,
    BlockedNumber,
    NotAllowed,
    HiddenOrInvalid,
}

/// Keputusan untuk satu nomor panggilan masuk.
#[derive(uniffi::Record, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct CallDecision {
    pub reject: bool,
    pub reason: CallReason,
}

/// Kegagalan penegakan yang dilaporkan perangkat ke dashboard.
#[derive(uniffi::Record, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct EnforcementFailure {
    pub code: String,
    pub package: String,
}

/// Kesalahan parse atau validasi aturan.
#[derive(Debug, thiserror::Error, uniffi::Error, PartialEq, Eq)]
pub enum PolicyError {
    #[error("JSON aturan rusak")]
    MalformedJson,
    #[error("bentuk aturan tidak valid")]
    InvalidShape,
    #[error("nilai aturan tidak valid")]
    InvalidValue,
    #[error("jadwal downtime tidak valid")]
    InvalidSchedule,
    #[error("pengecualian sementara tidak valid")]
    InvalidException,
}
