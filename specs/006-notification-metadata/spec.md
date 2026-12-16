# Feature Specification: Metadata Notifikasi, Panggilan, dan SMS

**Feature Branch**: `006-notification-metadata`
**Created**: 2026-12-16
**Status**: Implemented; validasi perangkat tertunda
**Input**: User description: "M7: metadata notifikasi (jumlah/mute), metadata panggilan/SMS, dan blacklist. Tanpa isi pesan."

## User Scenarios & Testing

### Primary User Story

Orang tua melihat ringkasan aktivitas perangkat anak: berapa notifikasi tiap aplikasi dan apakah aplikasinya dibisukan, log panggilan dan SMS terakhir, serta nomor yang diblokir. Orang tua TIDAK pernah melihat judul notifikasi, isi SMS, atau rekaman panggilan.

### Acceptance Scenarios

1. **Diberikan** perangkat anak yang dipasangkan dan kapabilitas `notifications` menyala, **ketika** aplikasi mengirim tiga notifikasi, **maka** dashboard menampilkan satu baris untuk paket itu dengan hitungan 3 dan status mute terakhir.
2. **Diberikan** kapabilitas `notifications` mati, **ketika** notifikasi datang, **maka** tidak ada metadata notifikasi yang disimpan atau dikirim.
3. **Diberikan** nomor `+6281` ada di daftar blokir, **ketika** SMS masuk dari nomor itu, **maka** baris metadata SMS ditandai `blocked` dan tidak ada isi pesan yang tersimpan di mana pun.
4. **Diberikan** log panggilan dan SMS tersinkron, **maka** setiap baris hanya berisi nomor, jenis, waktu, dan durasi panggilan.

### Edge Cases

- Paket notifikasi kosong atau lebih dari 128 karakter DITOLAK.
- Hitungan notifikasi per paket dibatasi `u32` dan antrean maksimal 200 paket.
- Notifikasi dari aplikasi OPG sendiri TIDAK dicatat.
- Nomor telepon dinormalisasi sebelum dicocokkan dengan daftar blokir.

## Requirements

### Functional Requirements

- **FR-001**: `opg-core::events` HARUS menyediakan tipe metadata notifikasi yang hanya berisi `package`, `count`, `muted`, dan `time_ms`.
- **FR-002**: Tipe metadata SMS HANYA berisi `address`, `kind` (`received`/`sent`), `time_ms`, dan `blocked`. Tipe ini TIDAK BOLEH punya parameter atau field untuk isi pesan.
- **FR-003**: Serialisasi metadata HARUS menghasilkan tepat kunci yang diizinkan. Uji HARUS memastikan tidak ada kunci `text`, `title`, `body`, `message`, atau `content`.
- **FR-004**: Shim Android HANYA BOLEH membaca kolom yang diizinkan. Proyeksi SMS tetap `ADDRESS, TYPE, DATE`.
- **FR-005**: Pencocokan blacklist nomor HARUS memakai normalisasi nomor yang sudah ada di `policy::matcher`.
- **FR-006**: Kapabilitas `notifications` HARUS mati secara bawaan. Metadata notifikasi hanya dikumpulkan bila kapabilitas menyala.
- **FR-007**: Log panggilan/SMS yang sudah ada (kapabilitas `comms`) tetap memakai bentuknya sekarang, ditambah tanda `blocked` dari daftar blokir panggilan.

### Non-Functional Requirements

- Metadata notifikasi adalah ringkasan terbaru per paket, bukan riwayat tanpa batas.
- Beban baterai kecil: listener hanya menghitung dan menyimpan preferensi lokal.

### Key Entities

- **NotificationMeta**: ringkasan per paket aplikasi.
- **SmsMeta**: satu baris metadata SMS tanpa isi.
- **NotificationAggregator**: agregat per paket dengan batas ukuran.

## Review & Acceptance Checklist

- [ ] Tidak ada field isi pesan pada tipe metadata maupun payload wire.
- [ ] Uji Rust menegaskan kunci JSON yang dihasilkan.
- [ ] Uji JVM menegaskan proyeksi SMS tidak berubah.
- [ ] Dashboard menampilkan metadata dan tanda blokir tanpa membuka isi.
