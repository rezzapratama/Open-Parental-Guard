> Catatan historis: path di dokumen ini adalah keadaan sebelum pemindahan. Peta lama → baru: specs/PATH-HISTORY.md.

# Contract: Sinkronisasi Wire M6

Memperluas kontrak yang ada (`contracts/sync-wire.md` M5 dan kode di
`desktop-dashboard/src-tauri/src/sync.rs`, `android-agent/.../SyncProtocol.kt`).
Semua field baru aditif; klien lama mengabaikannya.

## GET /rules

```json
{
  "...": "field lama",
  "capabilities": {"location": true, "comms": false, "keywords": false, "web": true, "web_history": true}
}
```

- `web`: filter web boleh aktif.
- `web_history`: riwayat domain boleh dicatat. Hanya berlaku bila `web` true.
- Keduanya bawaan `false`.

## POST /status

```json
{
  "...": "field lama",
  "web_status": "active",
  "domain_visits": [
    {"domain": "contoh.com", "count": 3, "time": 1765000000000}
  ]
}
```

Aturan:
- `web_status`: salah satu `active`, `consent_revoked`, `paused_other_vpn`, `off`. Opsional;
  agen lama tidak mengirimnya.
- `domain_visits`: hanya dikirim bila `web` dan `web_history` true. Dashboard membuangnya
  bila kapabilitas mati (`drop_unconsented`).
- Dashboard menjawab 200 setelah menyimpan; ponsel baru menghapus antreannya setelah itu.
  Kiriman ulang due to response yang hilang aman karena record id sama.
- Domain divalidasi: tidak kosong, maksimal 253 karakter, hanya huruf, angka, titik, dan
  tanda hubung. Entri tidak valid dibuang tanpa menolak seluruh push.

## Kompatibilitas

| Agen | Dashboard | Hasil |
|---|---|---|
| Lama | Baru | Kapabilitas web dianggap mati; tidak ada filter |
| Baru | Lama | Kunci baru diabaikan; filter tidak pernah dinyalakan |
| Baru | Baru | Filter dan riwayat berjalan |

## Uji kontrak

- `opg-core`: parser DNS, normalisasi, pencocokan, agregasi.
- `desktop-dashboard`: `domain_visits` tersimpan sekali per agregat, `web_status` terlihat,
  hapus per token, unpair menghapus.
- `android-agent` JVM: parse kapabilitas baru; body status memuat kunci baru sesuai kondisi.
