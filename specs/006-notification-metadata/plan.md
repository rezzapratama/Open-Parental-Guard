> Catatan historis: path di dokumen ini adalah keadaan sebelum pemindahan. Peta lama → baru: specs/PATH-HISTORY.md.

# Implementation Plan: Metadata Notifikasi, Panggilan, dan SMS

**Branch**: `006-notification-metadata` | **Date**: 2026-12-16 | **Spec**: [spec.md](./spec.md)
**Input**: Feature specification from `specs/006-notification-metadata/spec.md`

## Summary

Tambah `opg-core::events` sebagai pemilik bentuk metadata notifikasi dan SMS, plus
pencocokan blacklist nomor. Shim Android mengumpulkan ringkasan notifikasi per paket
lewat `NotificationListenerService`, menandai SMS dari nomor terblokir, dan mengirim
keduanya lewat `/status`. Dashboard menyimpan ringkasan terenkripsi di berkas state
dan menampilkannya tanpa isi.

## Technical Context

- **Bahasa**: Rust (`opg-core`), Kotlin (Android), TypeScript (dashboard Tauri).
- **Binding**: UniFFI. Regenerasi `opg_core.kt` setelah perubahan API.
- **Penyimpanan Android**: SharedPreferences untuk antrean metadata notifikasi;
  isi notifikasi tidak pernah dibaca.
- **Wire**: `/status` membawa `notification_meta` sebagai array objek dengan
  kunci tetap. Dashboard memvalidasi setiap field.
- **Kapabilitas**: `notifications` ditambahkan ke `Capabilities` di core, Kotlin, dan
  dashboard. `comms` tetap mengatur log panggilan/SMS.
- **Blacklist**: sumber tunggal tetap `call_rules.blocked`. SMS dari nomor itu diberi
  tanda `blocked`; panggilan sudah ditolak `CallGuardService`.

## Constitution Check

- Metadata saja: tipe Rust tidak punya field isi pesan, dan proyeksi SMS tetap tiga kolom.
- Data tetap di perangkat kecuali log yang sudah disetujui ortu lewat dashboard.
- Tanpa akar: notifikasi lewat API resmi `NotificationListenerService`.

## Project Structure

```text
opg-core/src/events/mod.rs          Metadata notifikasi, SMS, blacklist, uji
android-agent/.../sync/NotificationMetaStore.kt
android-agent/.../service/GuardNotificationListenerService.kt
android-agent/.../sync/SyncProtocol.kt
android-agent/.../sync/SyncClient.kt
android-agent/.../sync/CommsReader.kt
desktop-dashboard/src-tauri/src/sync.rs
desktop-dashboard/src/main.ts
```

## Complexity Tracking

Tidak ada kompleksitas tambahan yang memerlukan justifikasi.
