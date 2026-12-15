# Contract: `/rules`, `/status`, dan Perintah Dashboard

## `GET /rules?token=<token>`

Respons sukses 200 adalah objek JSON dengan urutan kunci:

```json
{
  "blocked_packages": ["com.example.game"],
  "time_limits": {"com.example.video": 30},
  "blocked_domains": ["example.com"],
  "keywords": ["judol"],
  "call_rules": {
    "blocked": ["+6281234567890"],
    "allowed": ["081234567890"],
    "allowed_only": false
  },
  "capabilities": {
    "location": false,
    "comms": false,
    "keywords": true
  },
  "downtime": [
    {
      "active": true,
      "days": ["mon", "tue", "wed", "thu", "fri", "sat", "sun"],
      "start_minute": 1260,
      "end_minute": 390
    }
  ],
  "always_allowed": ["com.example.phone"]
}
```

Ketentuan:

- Enam kunci pertama mempertahankan nama, bentuk, urutan, dan tipe yang sekarang.
- `downtime` dan `always_allowed` selalu ada di respons dashboard baru. Keduanya aditif.
- `start_minute` dan `end_minute` adalah menit sejak tengah malam waktu lokal perangkat, 0 sampai 1439. Contoh: 21.00 = 1260, 06.30 = 390.
- `days` memakai nama hari huruf kecil: `mon`, `tue`, `wed`, `thu`, `fri`, `sat`, `sun`.
- `active: false` atau `days: []` berarti jadwal tidak berlaku.
- Agen Android lama mengabaikan dua kunci baru.
- Respons 401, 410, dan penolakan pairing tidak berubah.

### Penerimaan Android

`SyncClient` melakukan langkah berikut setiap siklus poll:

1. Ambil `/rules`.
2. Jika HTTP atau jaringan gagal: pertahankan aturan lama, lewati push status siklus ini seperti sekarang.
3. Jika respons 410 dengan kode rilis cocok: jalankan `unpairedByParent`, yang memanggil `PolicyEngine.clear()`.
4. Jika respons 200: panggil `replace_rules_json`. Jika `Err`, jangan ubah aturan atau cache. Catat `rules_rejected`. Lanjut ke langkah 6.
5. Jika `Ok`: tulis payload ke cache `rules_cache.rules_json`.
6. Terapkan kebijakan Device Owner dan kirim `/status`, termasuk daftar kegagalan siklus ini.
7. Jika dashboard tidak terjangkau pada langkah 6, kekalkan aturan lama dan coba lagi siklus berikutnya.

Cache yang berhasil ditulis hanya payload yang sudah lolos validasi. Saat proses mulai, cache dimuat lewat `replace_rules_json`. Cache rusak diabaikan dan tidak mengganti aturan memori.

## `POST /status`

Field lama tidak berubah. Tambah satu field aditif:

```json
{
  "enforcement_failures": [
    {"code": "accessibility_off", "package": ""},
    {"code": "suspend_refused", "package": "com.example.game"}
  ]
}
```

Ketentuan:

- `enforcement_failures` opsional. Nilai bawaan `[]` saat field tidak ada, sehingga agen lama tetap diterima.
- `code` wajib string. `package` string; kosong untuk kegagalan tingkat perangkat.
- Nilai `code`: `accessibility_off`, `suspend_refused`, `suspend_error`, `home_failed`, `rules_rejected`, `usage_unavailable`.
- Server menduplikasi berdasarkan `(code, package)` dan membatasi 50 entri per perangkat.
- Server menyimpan daftar pada `DeviceStatus` sebagai status langsung; restart dashboard mengosongkannya, sama seperti `paused_packages`.
- Field ini tidak bergantung kapabilitas dan tidak melewati `drop_unconsented`.
- Respons sukses tetap `{"status":"ok"}`. Body salah tetap 400. Token tidak terdaftar tetap 401.

## Perintah Tauri Dashboard

| Perintah | Argumen | Hasil | Validasi dan simpan |
|---|---|---|---|
| `get_downtime` | tidak ada | `Vec<DowntimeSchedule>` | Baca state |
| `set_downtime` | `schedules: Vec<DowntimeSchedule>` | `Result<(), String>` | `validate_downtime` lalu `save_then_keep` ke `downtime.json` |
| `get_always_allowed` | tidak ada | `Vec<String>` | Baca state |
| `set_always_allowed` | `packages: Vec<String>` | `Result<(), String>` | `save_then_keep` ke `always-allowed.json` |

Daftar perintah didaftarkan di handler Tauri bersama perintah aturan lain. Setelah `set_downtime` atau `set_always_allowed` berhasil, dashboard tidak perlu restart. Perubahan disimpan di state dan terlihat pada `/rules` berikutnya. Jika validasi atau simpan gagal, state lama tetap berlaku.

Panel dashboard menampilkan kegagalan penegakan dari `DeviceStatus.enforcement_failures` di samping status perangkat.

## Tes Kontrak Wajib

Desktop: tes JSON eksak `/rules` diperbarui untuk delapan kunci dengan urutan di atas. Tes status memastikan payload lama tanpa `enforcement_failures` tetap diterima dan payload baru menyimpan daftar kegagalan.

Android JVM: cache berisi payload lama tanpa field baru tetap dimuat; payload dengan tipe salah ditolak dan aturan lama di `PolicyEngine` tidak berubah; `statusBody` mengirim `enforcement_failures` dan menghilangkannya saat kosong atau tetap sebagai `[]` (pilih satu, konsisten dengan field aditif lain). Keputusan: selalu kirim array kosong hanya jika fitur tersedia; agen lama tidak mengirim field. Agen baru mengirim `enforcement_failures` selalu, terurut menurut `code` lalu `package`, agar deterministik.
