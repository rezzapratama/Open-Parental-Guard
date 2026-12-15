# Data Model: Mesin Kebijakan M2

Model ini tinggal di `opg-core::policy`. Tipe yang sama dipakai untuk validasi JSON dashboard, binding UniFFI Android, dan uji Rust.

## FamilyRules

Satu set kebijakan untuk satu perangkat anak.

| Field | Tipe | Bawaan jika kunci tidak ada | Aturan validasi |
|---|---|---|---|
| `blocked_packages` | `Vec<String>` | `[]` | Semua elemen string |
| `time_limits` | `HashMap<String, u32>` | `{}` | Nilai bilangan bulat 0 sampai `u32::MAX`; menit; 0 sah dan berarti langsung blokir |
| `blocked_domains` | `Vec<String>` | `[]` | Semua elemen string |
| `keywords` | `Vec<String>` | `[]` | Semua elemen string |
| `call_rules` | `CallRules` | nilai bawaan | Lihat di bawah |
| `capabilities` | `Capabilities` | nilai bawaan | Lihat di bawah |
| `downtime` | `Vec<DowntimeSchedule>` | `[]` | Setiap entri wajib lengkap dan valid |
| `always_allowed` | `Vec<String>` | `[]` | Semua elemen string; dicocokkan persis dengan nama paket |

`HashMap` dipakai karena UniFFI 0.28 hanya mendukung `HashMap` lintas FFI, bukan `BTreeMap`. Urutan wire `/rules` tetap dijamin oleh `RulesResponse` di dashboard. `FamilyRules` adalah record UniFFI. `PolicyError` dikembalikan saat parse atau validasi gagal.

### CallRules

| Field | Tipe | Bawaan jika field tidak ada | Validasi |
|---|---|---|---|
| `blocked` | `Vec<String>` | `[]` | Semua elemen string |
| `allowed` | `Vec<String>` | `[]` | Semua elemen string |
| `allowed_only` | `bool` | `false` | Harus boolean |

### Capabilities

| Field | Tipe | Bawaan | Validasi |
|---|---|---|---|
| `location` | `bool` | `false` | Harus boolean |
| `comms` | `bool` | `false` | Harus boolean |
| `keywords` | `bool` | `false` | Harus boolean |

### DowntimeSchedule

| Field | Tipe | Validasi |
|---|---|---|
| `active` | `bool` | Wajib ada; harus boolean |
| `days` | `Vec<Weekday>` | Wajib ada; array string hari |
| `start_minute` | `u32` | Wajib ada; bilangan bulat 0 sampai 1439 |
| `end_minute` | `u32` | Wajib ada; bilangan bulat 0 sampai 1439; tidak sama dengan `start_minute` |

`Weekday` adalah enum `mon`, `tue`, `wed`, `thu`, `fri`, `sat`, `sun` dalam JSON huruf kecil. Enum UniFFI memakai nama varian yang sama. Hari menyatakan hari mulai jendela.

Entri downtime yang kehilangan salah satu field menolak seluruh payload. Entri dengan `active = false` atau `days = []` sah dan tidak pernah berlaku. Entri duplikat dan beririsan sah; irisan dihitung satu blokir.

## Keputusan

### AppDecision

| Field | Tipe | Nilai |
|---|---|---|
| `action` | `AppAction` | `allow`, `close` |
| `reason` | `DecisionReason` | `allowed`, `blocked_package`, `time_limit_exceeded`, `downtime` |

Urutan presedensi:

1. `blocked_package` menang atas semua alasan.
2. `time_limit_exceeded` menang atas downtime.
3. `downtime` menang atas `allowed`, kecuali paket ada di `always_allowed`.
4. Selain itu `allowed`.

`always_allowed` tidak mengecualikan `blocked_package` atau `time_limit_exceeded`.

### DomainDecision

| Field | Tipe | Arti |
|---|---|---|
| `blocked` | `bool` | Host cocok dengan domain terblokir |
| `host` | `String` | Host hasil ekstraksi; kosong jika tidak ada token mirip host |
| `matched_domain` | `Option<String>` | Domain terblokir yang cocok setelah normalisasi |

### CallDecision

| Field | Tipe | Nilai |
|---|---|---|
| `reject` | `bool` | Keputusan tolak panggilan masuk |
| `reason` | `CallReason` | `allowed`, `blocked_number`, `not_allowed`, `hidden_or_invalid` |

Nomor tersembunyi atau tanpa digit menghasilkan `hidden_or_invalid` dan hanya ditolak saat `allowed_only = true`. Daftar blokir selalu menang atas daftar izin.

### Kata kunci

`find_keywords(text)` mengembalikan `Vec<String>` berisi kata kunci asli yang cocok, tanpa duplikat, mengikuti urutan daftar aturan. Kata kunci kosong atau tanpa huruf/angka setelah normalisasi tidak pernah dikembalikan.

## State PolicyEngine

`PolicyEngine` adalah objek stateful dengan state:

| State | Tipe | Arti |
|---|---|---|
| `rules` | `FamilyRules` | Snapshot aturan berlaku; awal semua kosong |
| `downtime_latch` | `Option<u64>` | Batas waktu monotonik blokir downtime yang sedang aktif |

Transisi:

- `replace_rules_json(json)` yang valid mengganti `rules`, menghapus latch, dan selesai. Payload tidak valid tidak mengubah apa pun.
- `clear()` mengganti `rules` dengan nilai kosong dan menghapus latch.
- `decide_app` menghapus latch saat `monotonic_ms >= until_elapsed_ms`.
- Jika hasil tanpa latch adalah `downtime`, mesin menghitung sisa menit sampai jendela downtime berakhir dan menyimpan `until_elapsed_ms = monotonic_ms + sisa_menit * 60_000`.
- Selama latch ada dan `monotonic_ms < until_elapsed_ms`, downtime dianggap aktif walaupun jam lokal atau hari masukan sudah di luar jadwal. Paket di `always_allowed` tetap lolos dari downtime.
- Latch hanya memengaruhi alasan `downtime`. Blokir eksplisit dan batas waktu dihitung ulang setiap panggilan.

Mesin tidak membaca jam. Pemanggil memberi `local_minute` (0 sampai 1439), `weekday`, dan `monotonic_ms`. `weekday` untuk `local_minute` adalah hari lokal saat ini.

## Pemakaian Harian

Bukan state mesin. Android menghitung total milidetik pakai hari ini per paket dalam zona waktu lokal perangkat. Batas berlaku jika `used_ms_today >= limit_menit * 60_000` dengan perkalian `saturating_mul`. Pergantian hari tetap ditentukan `UsageLedger` pada tengah malam lokal.

Satuan baku: batas waktu dalam menit, pemakaian dalam milidetik. Spec menulis pemakaian sebagai menit ringkas; mesin dan API selalu memakai milidetik.

## Pemetaan Aksi Penegakan

Spec menyebut lima aksi penegakan. Mesin hanya memutuskan bagian murni, sedangkan Android menjalankan aksi OS.

| Aksi di spec | Sumber |
|---|---|
| izinkan | `AppDecision` dengan `action = allow` |
| tutup | `AppDecision` dengan `action = close`; Android mengirim ke home atau menangguhkan |
| tangguhkan | Tindak lanjut Android atas `close` saat Device Owner |
| tolak | `CallDecision` dengan `reject = true` |
| peringatan | Hasil kata kunci dan `KeywordAlerts`, bukan aksi mesin |

## Kegagalan Penegakan

`EnforcementFailure` adalah record wire dan record UniFFI:

| Field | Tipe | Arti |
|---|---|---|
| `code` | `String` | Kode kegagalan |
| `package` | `String` | Nama paket; kosong untuk kegagalan tingkat perangkat |

Kode yang dikenal: `accessibility_off`, `suspend_refused`, `suspend_error`, `home_failed`, `rules_rejected`, `usage_unavailable`. Dashboard menyimpan daftar ini pada `DeviceStatus` sebagai status langsung.

## Bentuk JSON dan Evolusi

`/rules` mengirim objek dengan urutan kunci:

```text
blocked_packages, time_limits, blocked_domains, keywords,
call_rules, capabilities, downtime, always_allowed
```

Enam kunci pertama tidak berubah bentuk dan urutannya. Dua kunci terakhir bersifat aditif. Agen Android lama mengabaikan kunci yang tidak dikenal.

Aturan kompatibilitas parser baru:

- Payload lama tanpa `downtime` atau `always_allowed` membaca keduanya sebagai kosong.
- Payload baru tanpa salah satu dari enam kunci lama membaca kunci itu sebagai bawaan.
- Objek tanpa satu pun dari delapan kunci dikenal ditolak.
- Kunci asing di tingkat atas atau di dalam objek aturan diabaikan untuk kompatibilitas maju.
- `null` bukan nilai yang sah untuk field mana pun yang ada.
- Kunci ganda dalam satu objek JSON mengikuti nilai terakhir yang diberikan parser; dashboard tidak pernah mengirim kunci ganda.

## Penyimpanan Dashboard

| Data | File di `data_dir` | Bentuk |
|---|---|---|
| Daftar blokir aplikasi | `rules.json` | Array string polos, tidak berubah |
| Batas waktu | `time-limits.json` | Objek paket ke menit |
| Domain terblokir | `blocked-domains.json` | Array string |
| Kata kunci | `keywords.json` | Array string |
| Aturan panggilan | `call-rules.json` | Objek `CallRules` |
| Kapabilitas | `capabilities.json` | Objek `Capabilities` |
| Downtime | `downtime.json` | Array `DowntimeSchedule` |
| Selalu-diizinkan | `always-allowed.json` | Array string |

File rusak atau hilang dimuat sebagai nilai kosong, mengikuti perilaku `load_or_init` yang ada. Penulisan memakai `save_then_keep`: state di memori hanya berubah setelah file tersimpan.

## Cache Android

Cache SharedPreferences `rules_cache.rules_json` menyimpan payload `/rules` terakhir yang lolos validasi. Cache ditulis hanya setelah `replace_rules_json` berhasil. Saat proses mulai, cache dimuat lewat parser yang sama. Jika cache rusak, agen mencatat peringatan dan belum memuat aturan sampai sinkronisasi berikutnya berhasil. Aturan baik terakhir di memori tidak pernah diganti oleh payload rusak.
