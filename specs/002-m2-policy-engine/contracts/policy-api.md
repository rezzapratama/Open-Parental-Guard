> Catatan historis: path di dokumen ini adalah keadaan sebelum pemindahan. Peta lama → baru: specs/PATH-HISTORY.md.

# Contract: API Mesin Kebijakan `opg-core::policy`

Modul: `opg-core::policy`. Permukaan Rust dan UniFFI memakai nama dan bentuk yang sama. Android memanggil lewat binding UniFFI. Desktop memanggil crate langsung.

## Tipe

Tipe record dan enum dijelaskan di [data-model.md](../data-model.md). Ringkasan nama UniFFI:

- Record: `FamilyRules`, `CallRules`, `Capabilities`, `DowntimeSchedule`, `AppDecision`, `DomainDecision`, `CallDecision`, `EnforcementFailure`.
- Enum: `Weekday`, `AppAction`, `DecisionReason`, `CallReason`, `PolicyError`.
- Objek: `PolicyEngine`.
- Error: `PolicyError` dengan `Display` dan `std::error::Error`. Varian minimal: `MalformedJson`, `InvalidShape`, `InvalidValue`, `InvalidSchedule`.

## Fungsi modul

```rust
pub fn parse_rules_json(json: &str) -> Result<FamilyRules, PolicyError>;
pub fn validate_downtime(schedules: &[DowntimeSchedule]) -> Result<(), PolicyError>;
```

Keduanya diekspor UniFFI dengan nama `parse_rules_json` dan `validate_downtime`.

- `parse_rules_json` menerapkan aturan validasi di data-model.
- `validate_downtime` memeriksa `start_minute <= 1439`, `end_minute <= 1439`, dan `start_minute != end_minute` untuk setiap entri.

## Objek `PolicyEngine`

```rust
#[derive(uniffi::Object)]
pub struct PolicyEngine { /* Mutex<State> */ }

#[uniffi::export]
impl PolicyEngine {
    #[uniffi::constructor]
    pub fn new() -> Arc<Self>;

    pub fn replace_rules_json(&self, json: String) -> Result<(), PolicyError>;
    pub fn clear(&self);
    pub fn rules(&self) -> FamilyRules;

    pub fn decide_app(
        &self,
        package: String,
        used_ms_today: u64,
        local_minute: u32,
        weekday: Weekday,
        monotonic_ms: u64,
    ) -> AppDecision;

    pub fn check_domain(&self, text: String) -> DomainDecision;
    pub fn should_reject_call(&self, number: Option<String>) -> CallDecision;
    pub fn find_keywords(&self, text: String) -> Vec<String>;
}
```

## Perilaku yang Wajib Diuji

### `replace_rules_json` dan `clear`

- JSON rusak, bukan objek, tanpa kunci dikenal, bertipe salah, angka negatif, atau jadwal tidak valid mengembalikan `Err` dan aturan lama tidak berubah.
- Payload valid mengganti seluruh aturan dan menghapus latch downtime.
- `clear` menghasilkan `FamilyRules::default()` dan menghapus latch.
- `rules()` mengembalikan salinan snapshot yang tidak berubah oleh panggilan berikutnya.

### `decide_app`

- Paket di `blocked_packages` selalu `close`/`blocked_package`, termasuk jika ada di `always_allowed` dan saat downtime.
- Batas 0 menit: `used_ms_today = 0` sudah `close`/`time_limit_exceeded`.
- Batas 30 menit: `1_799_999` ms `allow`; `1_800_000` ms dan lebih `close`/`time_limit_exceeded`.
- Downtime aktif dan paket tidak di `always_allowed`: `close`/`downtime`.
- Downtime aktif dan paket di `always_allowed`: `allow` kecuali terkena blokir eksplisit atau batas waktu.
- Latch jam: setelah keputusan downtime aktif pada `monotonic_ms = T`, panggilan berikutnya dengan jam lokal di luar jadwal tetapi `monotonic_ms < until` tetap `close`/`downtime`. Pada `monotonic_ms >= until`, jadwal lokal dipakai lagi.
- `local_minute > 1439` tidak boleh panik. Mesin menganggap jadwal lokal tidak aktif untuk nilai itu; latch yang sudah ada tetap berlaku. Bind Android selalu mengirim 0 sampai 1439.

### `check_domain`

Urutan ekstraksi host: `trim`, lowercase, buang sebelum `://`, potong di `/`, `?`, `#`, potong di spasi pertama, ambil setelah `@` terakhir, potong di `:`, buang awalan `www.`.

Cocok jika host sama dengan domain terblokir yang sudah dinormalisasi (`trim`, lowercase, buang awalan `www.`) atau berakhiran `.domain`. Domain terblokir kosong tidak cocok. `text` kosong menghasilkan `blocked = false` dan `host = ""`.

Kasus uji wajib: `https://www.Example.com/path?q=1`, `sub.example.com:8080`, `user@example.com`, `example.com cari`, `www.` saja, domain di daftar dengan huruf besar dan awalan `www.`.

### `should_reject_call`

- `number = None` atau tanpa digit: tolak hanya saat `allowed_only`.
- Nomor di daftar blokir: tolak selalu.
- `allowed_only`: tolak jika nomor tidak cocok dengan daftar izin.
- Daftar kosong: izinkan semua, kecuali `allowed_only` menolak nomor tersembunyi/tanpa digit.
- Aturan 9 digit terakhir: berlaku jika kedua nomor punya minimal 9 digit dan jumlah digit yang dibandingkan minimal 6. Di bawah 6 digit hanya cocok persis.

### `find_keywords`

- Normalisasi NFD, buang tanda kombinasi, lowercase, gabung whitespace dan Unicode separator menjadi satu spasi, trim.
- Cocok sebagai kata utuh untuk aksara berbatas spasi. Untuk Han, Hiragana, Katakana, Thai, Lao, Khmer, Myanmar tidak perlu batas di sisi karakter tersebut.
- Kembalikan teks kata kunci asli dari aturan.
- Kata kunci kosong, spasi, atau hanya tanda baca tidak pernah cocok.
- Teks kosong mengembalikan daftar kosong.

## Kompatibilitas Binding

Setelah perubahan Rust, jalankan ulang `uniffi-bindgen` sesuai `opg-core/README.md`. Hasil yang dikomit: `android-agent/app/src/main/java/uniffi/opg_core/opg_core.kt` dan tiga `libopg_core.so` di `android-agent/app/src/main/jniLibs/{armeabi-v7a,arm64-v8a,x86_64}/`.
