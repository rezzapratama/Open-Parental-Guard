> Catatan historis: path di dokumen ini adalah keadaan sebelum pemindahan. Peta lama → baru: specs/PATH-HISTORY.md.

# Implementation Plan: Penyimpanan Lokal Terenkripsi dan Laporan (M3)

**Branch**: `003-m3-storage-reports` | **Date**: 2026-12-15 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/003-m3-storage-reports/spec.md`

## Summary

Tambahkan modul `opg-core::storage` sebagai satu-satunya lapisan penyimpanan untuk
Android dan dashboard desktop. Data disimpan di SQLite bundled. Setiap catatan
dienkripsi dengan XChaCha20-Poly1305 dan kunci yang diturunkan dari rahasia
pemasangan. Modul menyediakan tambah, baca, laporan, retensi, ekspor/impor, dan
migrasi dari berkas JSON lama.

Fokus rencana ini adalah backend. UI dashboard menyusul.

## Technical Context

**Language/Version**: Rust 2021 untuk `opg-core`; Kotlin untuk binding Android.

**Primary Dependencies**:
- `rusqlite` dengan fitur `bundled` untuk SQLite.
- `argon2` untuk kunci ekspor dari passphrase.
- `serde`, `serde_json`, `thiserror`, `uniffi` (sudah ada).
- `hkdf`, `sha2`, dan `chacha20poly1305` (sudah ada di `opg-core`).

**Storage**: SQLite berkas tunggal per perangkat, mode WAL, transaksi untuk
setiap operasi tulis. Isi catatan berupa ciphertext AEAD. Kolom indeks
(`id`, `kind`, `device_id`, `occurred_at`) menjadi AAD.

**Testing**: `cargo test` di `opg-core`, `./gradlew :app:testDebugUnitTest` di
Android untuk binding, dan uji integrasi di `desktop-dashboard/src-tauri`.
Uji performa 100.000 peristiwa masuk gerbang SC-012.

**Target Platform**: Android 8+ (shim Kotlin) dan desktop macOS/Windows/Linux
lewat Tauri. iOS menyusul.

**Project Type**: Pustaka inti bersama dengan dua konsumen aplikasi.

**Performance Goals**: Laporan 30 hari untuk 100.000 peristiwa di bawah 2 detik
pada perangkat kelas menengah. Tambah satu catatan di bawah 5 ms.

**Constraints**:
- Tanpa koneksi jaringan dari modul storage.
- Kunci tidak pernah ditulis ke disk, log, atau pesan galat.
- Data lama tidak boleh hilang saat migrasi atau impor gagal.
- Boros ruang: ciphertext ditambah overhead AEAD dan nonce saja.

**Scale/Scope**: Satu perangkat keluarga, ratusan ribu catatan, retensi 30 hari.
Enam jenis data: peristiwa, laporan, riwayat lokasi, riwayat domain, peringatan
kata kunci, dan kegagalan penegakan.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

Konstitusi proyek v1.0.0 berlaku di `.specify/memory/constitution.md`.

- **Inti Bersama, Shim Tipis**: seluruh keputusan simpan, enkripsi, dan migrasi
  ada di `opg-core`. Android hanya menyerahkan path dan rahasia pemasangan.
- **Tanpa Server Developer**: tidak ada layanan jaringan baru. Modul storage
  membuka nol koneksi.
- **Local-First**: data tinggal di perangkat. Ekspor hanya berkas yang dipilih
  pengguna.
- **Enkripsi End-to-End**: kunci berasal dari rahasia pemasangan dan tidak
  keluar perangkat. Ekspor memakai passphrase pengguna.
- **Terbuka dan Dapat Diaudit**: skema, AAD, dan format ekspor berversi. Uji
  menolak ciphertext yang ditukar atau diubah.
- **Test-First untuk Logika Inti**: uji kripto, retensi, migrasi, dan impor
  ditulis sebelum implementasi.

Status: lolos. Tidak ada penyimpangan konstitusi.

## Project Structure

### Documentation (this feature)

```text
specs/003-m3-storage-reports/
├── spec.md
├── plan.md
├── research.md        # keputusan teknis rinci
├── data-model.md      # skema tabel dan tipe record
├── quickstart.md      # cara menjalankan uji dan skenario
├── contracts/
│   └── storage-api.md # permukaan Rust/UniFFI
└── tasks.md           # dibuat setelah plan
```

### Source Code (repository root)

```text
opg-core/
├── Cargo.toml
└── src/
    ├── lib.rs
    └── storage/
        ├── mod.rs       # objek Storage UniFFI dan API publik
        ├── schema.rs    # DDL, versi skema, migrasi internal
        ├── records.rs   # tipe record dan validasi
        ├── crypto.rs    # turunan kunci, AEAD, AAD
        ├── retention.rs # pemangkasan per jenis data
        ├── export.rs    # ekspor/impor berversi
        └── migrate.rs   # migrasi berkas JSON lama

android-agent/
└── app/src/
    ├── main/java/org/openparentalguard/agent/sync/RulesStore.kt
    └── test/java/org/openparentalguard/agent/StorageTest.kt

desktop-dashboard/
├── src-tauri/src/
│   ├── sync.rs
│   └── lib.rs
└── src-tauri/tests/storage_integration.rs
```

**Structure Decision**: Modul baru masuk ke pustaka inti yang sudah ada.
Android dan desktop memakai permukaan yang sama. Tidak ada direktori proyek baru.

## Desain Ringkas

### Skema

Satu tabel catatan generik:

```sql
CREATE TABLE records (
  id          TEXT PRIMARY KEY,
  kind        TEXT NOT NULL,
  device_id   TEXT NOT NULL,
  occurred_at INTEGER NOT NULL, -- epoch milidetik UTC
  nonce       BLOB NOT NULL,
  payload     BLOB NOT NULL     -- AEAD ciphertext
);
CREATE INDEX records_kind_time ON records(kind, occurred_at);
CREATE INDEX records_time ON records(occurred_at);
CREATE TABLE meta (key TEXT PRIMARY KEY, value BLOB NOT NULL);
```

`meta` menyimpan versi skema, salt tetap, dan penanda migrasi. Laporan agregat
disimpan di tabel `reports` dengan bentuk yang sama.

### Kripto

- `data_key = HKDF-SHA256(rahasia_pemasangan, salt="opg-storage-salt-v1",
  info="opg-storage-key-v1")`.
- Subkey per tujuan: `storage`, `export-wrap`, `report`.
- Nonce XChaCha20-Poly1305 24 byte acak per catatan.
- AAD: `opg-storage-v1` + `kind` + `id` + `device_id` + `occurred_at` big-endian.
- Ekspor: `salt` dan parameter Argon2id di header. Kunci ekspor diturunkan dari
  passphrase. Isi berupa JSONL terenkripsi.

### Retensi

- Default 30 hari untuk peristiwa, laporan, domain, kata kunci, kegagalan.
- Riwayat lokasi mentah 7 hari.
- Peristiwa geofence 30 hari.
- Batas dapat diubah 1 sampai 90 hari lewat API.
- Pemangkasan berjalan saat start dan sekali sehari. Satu transaksi per jenis.

### Migrasi

- Berjalan saat `Storage::open` pertama kali.
- Penanda `legacy_migrated_v1` di `meta`.
- Sumber: berkas JSON di direktori dashboard.
- Setelah sukses, berkas sumber diganti nama menjadi `*.migrated`.
- Gagal di tengah: transaksi dibatalkan, berkas asli tetap.

### API

Permukaan lengkap ada di `contracts/storage-api.md`. Bentuk ringkas:

```rust
#[uniffi::export]
impl Storage {
    #[uniffi::constructor]
    pub fn open(path: String, pairing_secret: Vec<u8>) -> Result<Arc<Self>, StorageError>;
    pub fn append(&self, record: RecordInput) -> Result<(), StorageError>;
    pub fn update(&self, record: RecordInput) -> Result<(), StorageError>;
    pub fn delete(&self, id: String) -> Result<bool, StorageError>;
    pub fn delete_kind(&self, kind: RecordKind) -> Result<u64, StorageError>;
    pub fn delete_all(&self) -> Result<u64, StorageError>;
    pub fn query(&self, kind: RecordKind, from_ms: u64, to_ms: u64, limit: u32, offset: u32) -> Result<Vec<Record>, StorageError>;
    pub fn report(&self, from_ms: u64, to_ms: u64) -> Result<Report, StorageError>;
    pub fn prune(&self, now_ms: u64) -> Result<u64, StorageError>;
    pub fn retention_days(&self, kind: RecordKind) -> Result<u32, StorageError>;
    pub fn set_retention_days(&self, kind: RecordKind, days: u32) -> Result<(), StorageError>;
    pub fn export(&self, path: String, passphrase: String) -> Result<(), StorageError>;
    pub fn import(&self, path: String, passphrase: String) -> Result<ImportReport, StorageError>;
    pub fn migrate_legacy_json(&self, dir: String) -> Result<MigrationReport, StorageError>;
}
```

## Urutan Implementasi

1. Tipe record, `StorageError`, dan uji kripto (roundtrip, tamper, AAD swap).
2. Skema SQLite, `open`, `append`, `query`, dan uji transaksi.
3. Retensi dan uji batas (tepat di bawah, tepat di atas).
4. Laporan dan uji performa 100.000 peristiwa.
5. Ekspor/impor dan uji kegagalan tanpa efek samping.
6. Migrasi JSON lama dan uji idempotensi.
7. Binding Kotlin, uji JVM, dan uji integrasi desktop.
8. Migrasi pemakai: `RulesStore`, `SyncClient`, dan `sync.rs`.

## Risiko

- Kompilasi SQLite bundled untuk tiga ABI Android menambah waktu build NDK.
- Rahasia pemasangan harus tersedia saat `Storage::open`; unpair menghapus akses.
- Passphrase ekspor yang lemah tidak dapat diselamatkan Argon2id sepenuhnya.
- Migrasi berkas lama harus diuji dengan data terpotong dan duplikat.

## Complexity Tracking

| Penyimpangan | Alasan | Alternatif yang ditolak |
|---|---|---|
| Desain inti M3 menyebut SQLCipher; rencana ini memakai SQLite + AEAD per catatan | Enkripsi tetap di `opg-core`, dependensi native lebih ringan, dan AAD mengikat metadata ke ciphertext | SQLCipher: seluruh basis data terenkripsi, tetapi memaksa OpenSSL/SQLCipher untuk Android, desktop, dan uji |
