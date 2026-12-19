<!--
Sync Impact Report
Version change: 1.5.0 → 1.5.1
Modified principles: tidak ada
Added principles: tidak ada
Added sections: tidak ada
Removed sections: tidak ada
Modified sections:
- Alur Kerja Pengembangan: pengecualian konstitusi dari daftar berkas lokal
- Governance: konstitusi adalah berkas bersama, amendemen lewat PR
Follow-up TODOs: tidak ada
-->

# Pagari Saja (Open Parental Guard) Constitution

## Core Principles

### I. Inti Bersama, Shim Tipis

Logika non-OS ditulis sekali di Rust pada `opg-core` dan `opg-net`. Platform memakainya lewat UniFFI atau sebagai crate langsung. Shim native hanya boleh berisi API sistem per-OS, seperti AccessibilityService, UsageStats, dan Family Controls.

- Jangan menyalin logika kebijakan, kripto, atau protokol ke Kotlin, Swift, atau TypeScript.
- Fitur lintas platform dimulai dari inti bersama.
- Shim harus kecil, terdokumentasi, dan tanpa keputusan bisnis sendiri.

Rationale: satu implementasi mengurangi selisih perilaku antarplatform dan memudahkan audit keamanan.

### II. Tanpa Server Developer

Antarperangkat terhubung langsung. Urutannya LAN lewat mDNS lebih dulu, lalu P2P terenkripsi. Tidak ada server milik pengembang dan tidak ada layanan berbayar yang wajib.

- Fitur harus tetap berguna tanpa infrastruktur milik pengembang.
- Jangan menambah backend, akun pusat, atau telemetri pusat.
- Setiap layanan opsional harus jelas, mati secara bawaan, dan tidak mengunci fitur inti.

Rationale: biaya nol dan kemandirian pengguna adalah tujuan proyek.

### III. Local-First

Semua data pengguna, termasuk lokasi, riwayat, laporan, dan obrolan, tersimpan di perangkat pengguna. Tidak ada backup cloud otomatis.

- Data keluar dari perangkat hanya untuk sinkronisasi ke perangkat yang sudah dipasangkan.
- Fitur yang membaca data harus punya kapabilitas eksplisit dan bawaan mati.
- Interaksi dengan sistem anak harus transparan dan tercatat.

Rationale: data keluarga paling sensitif dan paling aman bila tetap di tangan pemiliknya.

### IV. Enkripsi End-to-End

Kunci dibuat saat pairing dan tidak pernah keluar dari perangkat. Transport antarperangkat memakai enkripsi end-to-end.

- Jangan menambah jalur yang mengirim data ke pihak ketiga.
- Perubahan protokol harus mempertahankan kerahasiaan dan keaslian pesan.
- Rahasia tidak boleh masuk log, uji, atau dokumen publik.

Rationale: privasi keluarga tidak boleh bergantung pada kepercayaan kepada penyedia layanan.

### V. Terbuka dan Dapat Diaudit

Kode sumber terbuka di bawah MPL-2.0. Keamanan bertumpu pada desain yang benar, proteksi konfigurasi, proses, dan transparansi data, bukan pada kerahasiaan kode.

- Keputusan arsitektur dicatat di `docs/` atau `specs/`.
- Klaim keamanan harus dapat diuji atau ditunjuk buktinya.
- Celah keamanan dilaporkan lewat `SECURITY.md`, bukan issue publik.

Rationale: proyek kontrol orang tua harus dapat diperiksa siapa pun yang mempercayakan perangkat keluarganya.

### VI. Test-First untuk Logika Inti

Logika inti di `opg-core`, `opg-net`, jembatan Android, dan perintah Tauri diuji sebelum dianggap selesai. Uji menetapkan perilaku, lalu implementasi menyusul.

- Setiap perubahan perilaku inti wajib menambah atau memperbarui uji.
- Setiap cabang logika baru wajib punya uji, termasuk jalur galat dan masukan tidak sah.
- Uji Rust tinggal di `#[cfg(test)] mod tests` pada berkas modul. Uji integrasi tinggal di `opg-net/tests/`.
- Uji Android tinggal di `android-agent/app/src/test/`. Uji perangkat tinggal di `android-agent/app/src/androidTest/`.
- Gerbang wajib Rust: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, dan `cargo test` pada crate yang berubah.
- Gerbang wajib Android: `./gradlew testDebugUnitTest` dan `./gradlew assembleDebug`.
- Gerbang wajib dashboard: `cargo clippy --all-targets -- -D warnings` dan `cargo test` di `desktop-dashboard/src-tauri`.
- Uji paritas wajib saat logika dipindahkan dari platform ke inti. Contoh: `PolicyParityTest.kt`.
- Kegagalan uji memblokir penutupan tugas.

Rationale: inti dipakai semua platform, sehingga satu bug kecil berdampak luas.

### VII. Tanpa Rahasia di Repositori (NON-NEGOTIABLE)

API key, token, password, private key, kredensial lain, path lokal sensitif, dan data pribadi dilarang ditulis ke kode sumber, dokumen spesifikasi, rencana kerja, catatan proyek, hasil riset REA, memory agen, atau handoff agen.

- Rahasia hanya boleh dibaca dari environment variable atau berkas lokal yang terdaftar di `.gitignore`.
- Berkas hasil riset REA, memory agen, dan handoff agen disimpan lokal dan diabaikan `.gitignore`.
- Berkas itu mengikuti aturan yang sama seperti kode sumber.
- Jangan menempelkan nilai rahasia ke uji, fixture, contoh konfigurasi, log, atau pesan commit.
- Contoh konfigurasi memakai placeholder, bukan nilai nyata.
- Rahasia yang sudah tercommit wajib dirotasi dan dibersihkan dari riwayat.

Rationale: repositori bersifat publik dan dapat diaudit. Satu rahasia bocor membahayakan pengguna dan perangkat yang dipasangkan.

### VIII. Kode Rapi dan Modular

Setiap modul menangani satu domain. Ikuti pembagian yang sudah ada: `crypto`, `pairing`, `session`, `wire`, `policy`, `storage`, `webfilter`, `location`, `media`, `detect`, dan `events`.

- `opg-core` tetap murni tanpa I/O. I/O jaringan tinggal di `opg-net`.
- Perintah Tauri dan service Android tetap tipis. Keputusan bisnis tinggal di inti bersama.
- Fungsi publik memakai nama yang jelas dan parameter eksplisit. Tambahkan dokumen satu baris bila maksud tidak langsung terbaca.
- Jangan menambah abstraksi, opsi konfigurasi, atau lapisan baru tanpa pemakai nyata.
- Hapus kode mati, duplikasi logika, dan komentar usang pada perubahan yang menyentuhnya.
- Jaga satu PR untuk satu tujuan. Pisahkan refaktor dari perubahan perilaku.

Rationale: batas modul yang jelas membuat perubahan kecil, aman, dan mudah ditinjau.

### IX. Penanganan Galat Konsisten

Setiap modul memakai enum galat sendiri dengan `thiserror::Error`. Enum yang menyeberang UniFFI wajib memakai `uniffi::Error`.

- Pesan galat berbahasa Indonesia dan menyebut kondisi gagal.
- `unwrap`, `expect`, dan `panic!` hanya untuk invarian yang terbukti. Selain itu kembalikan galat.
- Jangan menelan galat. Blok `catch` wajib memetakan ke galat domain, mencatat konteks, atau mempertahankan state terakhir yang sah.
- Lapisan FFI memetakan galat inti ke tipe platform. Tauri memakai `Result<T, String>`. Android menangkap tipe `*Exception` dari UniFFI.
- Operasi yang mengubah state wajib atomik. Kegagalan berarti state lama tetap utuh.
- Jangan memakai galat generik bila galat domain sudah tersedia.

Rationale: galat yang eksplisit mencegah kegagalan senyap pada fitur keselamatan anak.

### X. Kompatibilitas Terjaga

Format wire, skema storage, JSON kebijakan, dan permukaan UniFFI adalah kontrak publik.

- Perubahan kontrak bersifat aditif. Perubahan yang memutus wajib menaikkan versi protokol.
- Setiap perubahan yang memutus wajib menyediakan jalur migrasi dan rencana rollback.
- Setiap migrasi storage wajib punya uji naik-versi dan uji data lama tetap terbaca.
- Fitur lama wajib lulus uji sebelum dan sesudah perubahan.
- Jangan menghapus atau mengganti nama API publik, varian enum, atau field JSON tanpa spec dan persetujuan.

Rationale: perangkat lama dan data pengguna tidak boleh rusak oleh pembaruan.

### XI. Arsitektur Beku Tanpa Persetujuan

Perubahan arsitektur dasar wajib lewat spec di `specs/<nomor>-<fitur>/` dan persetujuan maintainer sebelum penulisan kode.

- Yang termasuk arsitektur dasar: batas crate, model transport, model penyimpanan, permukaan FFI, dan pemindahan logika inti ke platform.
- Usulan wajib memuat alasan, dampak, alternatif yang ditolak, dan rencana migrasi.
- Tanpa persetujuan, kerjakan perubahan di dalam batas arsitektur yang ada.
- Pelanggaran yang disetujui dicatat di Complexity Tracking pada plan.

Rationale: arsitektur yang stabil menjaga keamanan, kompatibilitas, dan biaya perawatan.

### XII. Pemisahan Folder Berdasarkan Tanggung Jawab

Setiap direktori wajib menangani satu tanggung jawab. Kode eksekusi, dokumentasi, konfigurasi, aset, dan skrip bantuan tidak boleh dicampur dalam satu folder.

- Logika inti tinggal di `opg-core` dan `opg-net`. CLI diagnosa tinggal di `opg-cli`.
- Shim platform tinggal di `android-agent` dan `ios-agent`. Dashboard tinggal di `desktop-dashboard`.
- Dokumentasi dan spesifikasi tinggal di `docs/` dan `specs/`. Aset merek tinggal di folder aset yang ditetapkan.
- Skrip bantuan tinggal di `scripts/` dan tidak boleh berisi logika produksi.
- Setiap pemindahan berkas wajib memperbarui semua path impor dan referensi.
- Setiap pemindahan berkas wajib lulus pengujian dan build yang terdampak.
- Pemisahan folder yang mengubah arsitektur dasar wajib mengikuti Prinsip XI.

Rationale: satu folder untuk satu tanggung jawab membuat struktur mudah dipahami, ditinjau, dan dirawat.

### XIII. Kebersihan Repositori

Repositori hanya boleh berisi kode sumber, tes, konfigurasi, dan aset final. Panduan merek dan logo resmi tinggal di `docs/brand/` atau `assets/brand/`.

- Dilarang membuat atau menyimpan catatan brainstorming, memory pribadi, atau file draf di dalam repo.
- File sementara, hasil build, dan berkas alat lokal wajib masuk `.gitignore`.
- Aset non-final dan berkas kerja pribadi tinggal di luar repo.
- Panduan merek dan logo resmi wajib berada di `docs/brand/` atau `assets/brand/`.
- Setiap PR wajib memeriksa kepatuhan pada aturan ini.

Rationale: repositori publik yang bersih menjaga keamanan, auditabilitas, dan kejelasan riwayat.

## Batasan Teknis

- Bahasa: Rust 2021 untuk inti; Kotlin untuk Android; TypeScript untuk dashboard Tauri; Swift untuk iOS nanti.
- Android: `minSdk 26`, `targetSdk 35`, JDK 17 untuk Gradle.
- Desktop: Tauri.
- Antarmuka utama berbahasa Indonesia. Istilah teknis, nama API, dan pesan sistem tetap dalam bentuk asli.
- Lisensi proyek: MPL-2.0.
- Jangan menambah dependensi yang menuntut server developer atau akun berbayar.
- `.so` per-ABI dibangun dan dikomit manual sampai otomasi `cargo-ndk` tersedia.

## Alur Kerja Pengembangan

- Tidak ada push langsung ke `main`. Semua perubahan lewat pull request.
- CI `.github/workflows/core-ci.yml` adalah gerbang inti Rust.
- Android diverifikasi dengan `./gradlew testDebugUnitTest` dan uji instrumented pada emulator bila tersedia.
- Setiap PR memeriksa empat hal: uji, penanganan galat, kompatibilitas, dan batas arsitektur.
- Refaktor dan perubahan perilaku tidak dicampur dalam satu PR.
- Perubahan arsitektur dasar wajib punya spec dan persetujuan maintainer sebelum kode.
- Setiap rencana fitur wajib memeriksa kepatuhan pada konstitusi ini di bagian Constitution Check.
- Pelanggaran prinsip harus dicatat di Complexity Tracking beserta alasan dan alternatif yang ditolak.
- Spesifikasi dan rencana disimpan di `specs/<nomor>-<fitur>/`.
- Berkas lokal agen dan alat (`.claude/`, `.enola/`, `AGENTS.md`, `graphify-out/`, `memory/`, `handoff/`, dan sejenisnya) tidak dimasukkan ke PR.
- Pengecualian: `.specify/memory/constitution.md` dibagi lewat repo karena menjadi acuan kontributor.

## Governance

Konstitusi ini mengungguli praktik lain untuk pekerjaan agen di repositori ini.

- Amandemen dilakukan dengan menyunting `.specify/memory/constitution.md` dan mencatat Sync Impact Report di bagian atas berkas.
- Versi memakai semver. MAJOR untuk penghapusan atau redefinisi prinsip. MINOR untuk prinsip atau bagian baru. PATCH untuk klarifikasi.
- Tanggal memakai format ISO `YYYY-MM-DD`.
- Setiap PR harus memeriksa kepatuhan. Ketidakpatuhan harus dijelaskan dan disetujui sebelum merge.
- Perubahan arsitektur tanpa persetujuan maintainer adalah pelanggaran konstitusi.
- Berkas ini dibagi lewat repo sebagai acuan kontributor. Amendemen masuk PR tersendiri yang hanya berisi perubahan konstitusi dan Sync Impact Report.

**Version**: 1.5.1 | **Ratified**: 2026-12-15 | **Last Amended**: 2026-12-19
