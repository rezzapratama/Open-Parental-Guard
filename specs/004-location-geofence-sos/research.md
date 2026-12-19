> Catatan historis: path di dokumen ini adalah keadaan sebelum pemindahan. Peta lama → baru: specs/PATH-HISTORY.md.

# Research: Lokasi, Geofence, dan SOS

Tanggal: 2026-12-16. Semua keputusan didasarkan pada kode yang ada di cabang ini.

## R1. Di mana evaluasi geofence berjalan

**Keputusan**: Di perangkat anak, di `opg-core::location`, dipanggil lewat UniFFI.

**Alasan**: Spec FR-008 mewajibkan evaluasi lokal. Konstitusi I mewajibkan logika non-OS
ditulis sekali di `opg-core`. Dashboard saat ini mengevaluasi zona di
`desktop-dashboard/src-tauri/src/sync.rs` (`record_location`, `zones_containing`,
`transitions`), dengan komentar `shortcut:` yang menyebut bahwa kunjungan lebih pendek dari
satu push status tidak tercatat. Evaluasi di ponsel menutup celah itu.

**Alternatif ditolak**:
- Tetap di dashboard saja: kunjungan singkat hilang, dan ponsel tetap buta zona.
- Duplikat logika di Kotlin: melanggar konstitusi I.

## R2. Bentuk API inti

**Keputusan**: `GeofenceEvaluator` sebagai `uniffi::Object` dengan state internal
(presence per zona) yang dapat diserialisasi ke JSON. Fungsi murni lain
(`haversine_m`, `zones_containing`, `should_sample`, `sms_text`, `SosLimiter`) diekspor
sebagai fungsi atau record.

**Alasan**: Pola sama dengan `PolicyEngine` (`opg-core/src/policy/mod.rs`): objek stateful
UniFFI yang dipegang Kotlin, dengan record `uniffi::Record` di `model.rs`. State JSON kecil
bisa disimpan di antrean Android.

**Alternatif ditolak**: Fungsi stateless `evaluate(json_state, zones, lat, lon) -> json`
membuat Kotlin memegang string JSON setiap sampel; lebih rawan salah dan lebih sulit diuji
di Rust.

## R3. Histeresis radius

**Keputusan**: Masuk saat jarak <= radius. Keluar saat jarak > radius + margin, dengan
margin tetap 25 meter.

**Alasan**: Sampel akurasi GPS di dalam kota sering 10-30 meter. Tanpa margin, anak di
batas zona menghasilkan pasangan masuk/keluar berulang pada setiap sampel. Margin tetap
mudah diuji dan dijelaskan; margin berbasis akurasi membuat hasil tidak deterministik.

**Alternatif ditolak**: Margin proporsional radius (misal 10 persen). Untuk zona 100 meter
marginnya 10 meter, terlalu kecil untuk noise GPS; untuk zona 5 km marginnya 500 meter,
terlalu besar.

## R4. Seed diam-diam

**Keputusan**: Evaluasi pertama untuk satu perangkat hanya mengisi presence; tidak ada
peristiwa. Presence tidak dipersistensikan lintas proses di M5.

**Alasan**: Sesuai acceptance scenario US2-1 dan perilaku dashboard yang sudah ada. Jika
proses Android dibunuh lalu mulai lagi, kehilangan satu transisi lebih baik daripada
peristiwa `enter` palsu untuk zona yang sudah lama ditinggali anak.

**Alternatif ditolak**: Persist presence; menambah record state dan risiko state basi
(zona dihapus/berubah radius). Dicatat sebagai `shortcut:` di kode.

## R5. Kebijakan sampel

**Keputusan**: `SamplingPolicy { min_interval_s: 60, min_distance_m: 50 }`. Sampel
diterima bila selisih waktu >= 60 detik ATAU jarak >= 50 meter dari sampel terakhir yang
diterima. `LocationTracker` memakai `LocationManager` dengan `minTime = 60_000`,
`minDistance = 50f`.

**Alasan**: FR-006 menyebut 60 detik atau 50 meter, mana yang lebih dulu. Nilai ini juga
menekan konsumsi baterai (SC-005).

**Alternatif ditolak**: Interval tetap 30 detik (nilai lama di `LocationTracker`):
melanggar FR-006 dan boros baterai.

## R6. Penyimpanan sampel lokasi

**Keputusan**: Dashboard menyimpan sampel sebagai `RecordKind::Location` dengan payload
JSON `{token, lat, lon, accuracy_m, time, trusted}`. Retensi 7 hari memakai
`LOCATION_DAYS` yang sudah ada. Pemangkasan eksplisit (`Storage::prune`) setelah penulisan
sampel, bukan saat `open` (keputusan M3).

**Alasan**: FR-003. `opg-core/src/storage/retention.rs` sudah menetapkan
`LOCATION_DAYS = 7`. Ponsel hanya menyimpan fix terakhir dan antrean yang belum terkirim.

**Alternatif ditolak**: Menyimpan semua sampel di ponsel juga; menggandakan data sensitif
tanpa kebutuhan.

## R7. Protokol kabel

**Keputusan**: Perluas payload yang ada, tanpa endpoint baru:
- `/rules` menambah `zones` dan `emergency_contact`.
- `/status` menambah `geofence_events` (array, selalu ada dari agen M5) dan `sos`
  (array antrean).
- Kehadiran kunci `geofence_events` menandai agen M5. Bila kunci tidak ada, dashboard
  memakai evaluasi lama sebagai fallback untuk APK lama.

**Alasan**: `RulesResponse` di `sync.rs` dan `SyncProtocol.kt` sudah berevolusi dengan cara
ini (kunci opsional). APK lama mengabaikan kunci baru; dashboard lama mengabaikan field
baru. Tanpa versi protokol baru, tidak ada downgrade yang rusak.

**Alternatif ditolak**: Endpoint `/events` terpisah. Menambah jalur autentikasi, server, dan
uji baru untuk data yang sudah muat di push status 30 detik.

## R8. SOS dan cadangan SMS

**Keputusan**: SOS adalah record antrean di ponsel:
`{id (UUID acak), time, lat?, lon?, status, channel}`. Urutan kirim: push data ke dashboard
lewat `/status`. Bila push gagal ATAU jaringan tidak tersedia, kirim SMS ke
`emergency_contact` yang dikirim dashboard lewat `/rules`. Teks SMS:
`SOS dari <nama perangkat> pukul <HH:MM>. Buka Pagari Saja.` Tanpa koordinat.
Percobaan yang gagal disimpan dan dicoba lagi pada siklus berikutnya. `SosLimiter`
membatasi satu SOS per 60 detik; tombol ditekan berulang dalam jendela itu diabaikan.

**Alasan**: FR-010 sampai FR-012, SC-004. SMS hanya ke nomor yang dikonfigurasi orang tua.
Nama perangkat berasal dari pairing, bukan data lokasi.

**Alternatif ditolak**:
- Kirim SMS selalu (duplikat): membocorkan lebih banyak dan berbiaya.
- Koordinat di SMS: melanggar FR-011 dan SC-004.
- `id` dari waktu saja: dua penekanan pada detik yang sama bisa bertabrakan; UUID lebih aman
  dan dashboard memakainya untuk dedupe saat push ulang.

## R9. Izin Android

**Keputusan**:
- `ACCESS_FINE_LOCATION` dan `ACCESS_BACKGROUND_LOCATION` sudah ada di manifest; alur izin
  di `MainActivity.requestLocationAccess` dipertahankan.
- Tambah `FOREGROUND_SERVICE_LOCATION` dan `SEND_SMS` (izin runtime diminta saat tombol SOS
  pertama ditekan).
- Layanan depan `SyncForegroundService` menambah tipe `location` hanya saat kapabilitas
  lokasi aktif, memakai `FOREGROUND_SERVICE_TYPE_LOCATION` pada `startForeground`.

**Alasan**: FR-002 dan kewajiban Android 14 (`targetSdk 35`): tipe layanan depan harus
dideklarasikan dan izinnya dipegang. `SEND_SMS` adalah izin berbahaya, jadi diminta di
konteks aksi pengguna.

**Alternatif ditolak**: Meminta `SEND_SMS` saat pairing; menolak membuat seluruh pairing
gagal padahal SOS adalah fitur opsional.

## R10. Tampilan dashboard

**Keputusan**: Panel yang ada diperluas:
- Daftar peristiwa geofence yang sudah ada tetap dipakai, kini juga dari push ponsel.
- Banner SOS di atas konten: nama perangkat, waktu, lokasi terakhir bila ada, tombol tutup.
- Satu input nomor darurat di dekat kontrol zona dan kapabilitas lokasi.

**Alasan**: FR-013 dan FR-015. `main.ts` sudah punya daftar zona (`set_zones`) dan daftar
peristiwa (`entered`/`left`), jadi tidak ada halaman baru.

**Alternatif ditolak**: Halaman Lokasi baru; menambah navigasi dan uji untuk tiga elemen.
