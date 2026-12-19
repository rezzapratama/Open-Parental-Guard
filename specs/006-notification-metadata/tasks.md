> Catatan historis: path di dokumen ini adalah keadaan sebelum pemindahan. Peta lama → baru: specs/PATH-HISTORY.md.

# Tasks: Metadata Notifikasi, Panggilan, dan SMS

## Fase 1 - opg-core::events

- [X] T001 Tambah `opg-core/src/events/mod.rs`: `NotificationMeta`, `NotificationAggregator`, `SmsMeta`, `blacklisted_number`, dan uji kunci JSON.
- [X] T002 Daftarkan `pub mod events;` di `opg-core/src/lib.rs`.
- [X] T003 Jalankan `cargo test`, `cargo clippy`, dan `cargo fmt` di `opg-core`.

## Fase 2 - Shim Android

- [X] T004 Tambah `NotificationMetaStore.kt`: baca/tulis antrean ringkasan di SharedPreferences.
- [X] T005 Tambah `GuardNotificationListenerService.kt`: hitung notifikasi per paket dan status mute, lewati paket sendiri.
- [X] T006 Daftarkan service dan izin `BIND_NOTIFICATION_LISTENER_SERVICE` di `AndroidManifest.xml`.
- [X] T007 Tambah `notifications` ke `Capabilities` Kotlin dan `parseCapabilities`.
- [X] T008 Kirim `notification_meta` lewat `SyncProtocol.statusBody` dan `SyncClient`.
- [X] T009 Tandai SMS dari nomor terblokir di `CommsReader` tanpa mengubah proyeksi.
- [X] T010 Tambah tombol akses notifikasi di `MainActivity`.
- [X] T011 Perbarui `ProtocolTest` dan uji JVM.
- [X] T012 Bangun ulang binding Kotlin dan tiga `.so` ABI.

## Fase 3 - Dashboard

- [X] T013 Tambah `notifications` ke kapabilitas dashboard dan validasi `notification_meta` di `sync.rs`.
- [X] T014 Simpan ringkasan per perangkat, bersihkan saat unpair atau kapabilitas mati, dan sediakan perintah Tauri.
- [X] T015 Tampilkan ringkasan notifikasi dan tanda SMS terblokir di UI.
- [X] T016 Uji dashboard, clippy, dan fmt.

## Fase 4 - Verifikasi

- [X] T017 Uji di emulator: notifikasi terhitung tanpa isi, SMS terblokir ditandai, kapabilitas mati menghentikan pengumpulan.
- [X] T018 Update graphify, tulis handoff, buka PR, tunggu CI, merge.
