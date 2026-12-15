# Contract: API `opg-core::storage`

Modul: `opg-core::storage`. Permukaan Rust dan UniFFI memakai nama yang sama.
Android memanggil lewat binding UniFFI. Dashboard memanggil crate langsung.

## Tipe

```rust
#[derive(uniffi::Enum)]
pub enum RecordKind {
    Event,
    Report,
    Location,
    Domain,
    Keyword,
    EnforcementFailure,
}

#[derive(uniffi::Record)]
pub struct RecordInput {
    pub id: String,           // stabil, dibuat pemanggil, tidak boleh kosong
    pub kind: RecordKind,
    pub device_id: String,
    pub occurred_at_ms: u64,  // epoch milidetik UTC
    pub payload_json: String, // objek JSON, tanpa isi pesan atau media
}

#[derive(uniffi::Record)]
pub struct Record {
    pub id: String,
    pub kind: RecordKind,
    pub device_id: String,
    pub occurred_at_ms: u64,
    pub payload_json: String,
}

#[derive(uniffi::Record)]
pub struct ReportCount {
    pub kind: RecordKind,
    pub count: u64,
}

#[derive(uniffi::Record)]
pub struct Report {
    pub from_ms: u64,
    pub to_ms: u64,
    pub generated_at_ms: u64,
    pub counts: Vec<ReportCount>,
}

#[derive(uniffi::Record)]
pub struct ImportReport {
    pub inserted: u64,
    pub skipped: u64,
    pub conflicts: Vec<String>, // ID yang isinya berbeda
}

#[derive(uniffi::Record)]
pub struct MigrationReport {
    pub migrated: u64,
    pub skipped: u64,
    pub files: Vec<String>,
}

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum StorageError {
    #[error("path penyimpanan tidak valid")]
    InvalidPath,
    #[error("basis data tidak dapat dibuka")]
    OpenFailed,
    #[error("skema data lebih baru dari aplikasi")]
    SchemaTooNew,
    #[error("kunci salah atau data rusak")]
    KeyInvalid,
    #[error("catatan tidak valid")]
    InvalidRecord,
    #[error("berkas ekspor tidak valid")]
    InvalidExport,
    #[error("operasi penyimpanan gagal")]
    Io,
}
```

Semua error adalah kegagalan terkendali. Tidak ada panic. Pemanggil penegakan
harus menangkap error dan melanjutkan aturan yang sudah dimuat (FR-033).

## Objek

```rust
#[derive(uniffi::Object)]
pub struct Storage { /* Mutex<Connection> + kunci */ }

#[uniffi::export]
impl Storage {
    #[uniffi::constructor]
    pub fn open(path: String, pairing_secret: Vec<u8>) -> Result<Arc<Self>, StorageError>;

    pub fn close_connection(&self); // named to avoid UniFFI's own AutoCloseable close() in Kotlin

    pub fn append(&self, record: RecordInput) -> Result<(), StorageError>;
    pub fn update(&self, record: RecordInput) -> Result<(), StorageError>;
    pub fn delete(&self, id: String) -> Result<bool, StorageError>;
    pub fn delete_kind(&self, kind: RecordKind) -> Result<u64, StorageError>;
    pub fn delete_all(&self) -> Result<u64, StorageError>;

    pub fn query(
        &self,
        kind: RecordKind,
        from_ms: u64,
        to_ms: u64,
        limit: u32,
        offset: u32,
    ) -> Result<Vec<Record>, StorageError>;

    pub fn report(&self, from_ms: u64, to_ms: u64) -> Result<Report, StorageError>;

    pub fn prune(&self, now_ms: u64) -> Result<u64, StorageError>;
    pub fn retention_days(&self, kind: RecordKind) -> Result<u32, StorageError>;
    pub fn set_retention_days(&self, kind: RecordKind, days: u32) -> Result<(), StorageError>;

    pub fn export(&self, path: String, passphrase: String) -> Result<(), StorageError>;
    pub fn import(&self, path: String, passphrase: String) -> Result<ImportReport, StorageError>;
    pub fn migrate_legacy_json(&self, dir: String) -> Result<MigrationReport, StorageError>;
}
```

## Semantik

### `open`

- Membuat berkas dan direktori induk bila belum ada.
- Menolak skema basis data yang lebih baru: `SchemaTooNew`.
- Menjalankan `PRAGMA journal_mode=WAL`, `foreign_keys=ON`, dan `busy_timeout`.
- Rahasia pemasangan tidak disimpan. Pemanggil wajib menghapus salinan setelah panggilan.
- Panjang rahasia minimal 16 byte; selain itu `KeyInvalid`.

### Tulis

- `append`: ID unik. ID yang sudah ada menghasilkan `InvalidRecord`.
- `update`: ID harus ada. Waktu, jenis, dan perangkat boleh berubah; catatan dienkripsi ulang.
- Setiap operasi berjalan dalam satu transaksi.
- `occurred_at_ms` 0 sampai `u64::MAX`, tetapi waktu masa depan lebih dari 24 jam ditolak.

### Baca

- Urutan stabil: `occurred_at_ms DESC, id ASC`.
- Rentang `[from_ms, to_ms)`.
- `limit` 1 sampai 1000. `offset` 0 atau lebih.
- Semua catatan didekripsi sebelum hasil dikembalikan. Satu catatan gagal berarti `KeyInvalid`, tanpa hasil sebagian.

### Retensi

- `prune(now_ms)` menghapus catatan yang `occurred_at_ms < now_ms - retensi_kind`.
- Bawaan: 30 hari untuk semua jenis, 7 hari untuk `Location`.
- Rentang konfigurasi 1 sampai 90 hari.
- Idempoten. Mengembalikan jumlah baris terhapus.
- Tidak menyentuh `meta`, material pairing, atau berkas ekspor.

### Ekspor

- Satu berkas: magic `OPGEX1`, header JSON, lalu satu ciphertext.
- Header: `version`, `kdf=argon2id`, `salt`, `m_cost`, `t_cost`, `p`, `nonce`.
- Kunci ekspor: Argon2id(passphrase, salt). Bukan kunci data.
- Plaintext: satu baris JSON per catatan, terurut `kind, occurred_at_ms, id`.
- Passphrase minimal 8 karakter.
- Berkas ditulis ke path sementara, lalu di-rename. Gagal menulis tidak meninggalkan berkas setengah.

### Impor

- Header dan ciphertext divalidasi lebih dulu.
- Semua baris diparse dan divalidasi sebelum satu transaksi tulis.
- ID yang sudah ada dengan isi sama: `skipped`.
- ID yang sudah ada dengan isi berbeda: masuk `conflicts`, tidak ditimpa.
- Gagal di tahap mana pun: tidak ada perubahan.
- Impor dua kali: hasil kedua `inserted = 0`.

### Migrasi

- Penanda `legacy_migrated_v1` di tabel `meta`.
- Sumber: `rules.json`, `blocked-domains.json`, `time-limits.json`, `weekly-usage.json`,
  `zones.json`, `geofence-events.json`, `comms.json`, `keywords.json`,
  `keyword-alerts.json`, `call-rules.json`, `capabilities.json`, `downtime.json`,
  `always-allowed.json`.
- Berkas sumber diganti nama menjadi `<nama>.migrated` setelah transaksi sukses.
- Berkas rusak: dicatat di `files`, dilewati, tidak dihapus.
- Migrasi kedua: `migrated = 0`.

## AAD

```
opg-storage-v1 \0 kind \0 id \0 device_id \0 occurred_at_ms (big-endian u64)
```

Ciphertext yang dipindah ke ID, jenis, perangkat, atau waktu lain harus gagal
didekripsi. Uji wajib menukar AAD.
