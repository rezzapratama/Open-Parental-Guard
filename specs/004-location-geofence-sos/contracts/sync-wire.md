> Catatan historis: path di dokumen ini adalah keadaan sebelum pemindahan. Peta lama → baru: specs/PATH-HISTORY.md.

# Contract: Sinkronisasi Wire M5

Dokumen ini memperluas kontrak HTTP yang sudah ada di `desktop-dashboard/src-tauri/src/sync.rs`
dan `android-agent/app/src/main/java/org/openparentalguard/agent/sync/SyncProtocol.kt`.
Semua field baru bersifat aditif. Klien lama mengabaikannya.

## GET /rules?token=...

Respons 200 `application/json` (bentuk sekarang di `RulesResponse`):

```json
{
  "blocked_packages": ["com.example"],
  "time_limits": {"com.example": 60},
  "blocked_domains": ["example.com"],
  "keywords": ["darurat"],
  "call_rules": {"blocked": [], "allowed": [], "allowed_only": false},
  "capabilities": {"location": true, "comms": false, "keywords": false},
  "downtime": {},
  "always_allowed": [],
  "zones": [
    {"name": "Sekolah", "lat": -6.2, "lon": 106.8, "radius_m": 300.0}
  ],
  "emergency_contact": "+6281234567890"
}
```

Aturan:
- `zones` selalu ada, boleh kosong. Zona tidak valid tidak pernah dikirim.
- `emergency_contact` selalu ada; string kosong berarti belum diatur.
- 503 `state_corrupt` / `state_unserializable` tetap berlaku; agen mempertahankan aturan lama.

## POST /status?token=... (body JSON)

Bentuk sekarang di `StatusRequest`. Field baru:

```json
{
  "token": "a1b2c3",
  "foreground_package": "com.example",
  "timestamp": 1765000000000,
  "location": {"lat": -6.2, "lon": 106.8, "accuracy_m": 12.0, "time": 1765000000, "trusted": true},

  "geofence_events": [
    {"zone": "Sekolah", "entered": true, "time": 1765000000000}
  ],
  "sos": [
    {"id": "6f1c2f0e-...", "time": 1765000000000, "lat": -6.2, "lon": 106.8}
  ]
}
```

Aturan:
- `geofence_events`: array, selalu dikirim oleh agen M5 (boleh kosong). Agen lama tidak
  mengirim kunci ini. Dashboard hanya menjalankan evaluasi zona lokalnya bila kunci tidak
  ada (fallback APK lama). Bila kunci ada, dashboard mempercayai ponsel.
- `sos`: array antrean yang belum diterima. Dashboard menyimpan per `id` dan mengabaikan
  duplikat. Respons 200 berarti ponsel boleh menghapus antrean.
- `location.trusted`: opsional, default `true`. `false` bila Android melaporkan mock
  location; dashboard menyimpannya tetapi menandai di UI.
- Bila kapabilitas `location` mati, dashboard membuang `location` dan `geofence_events`.
  `sos` tetap diterima: keselamatan tidak bergantung pada kapabilitas lokasi.
- Koordinat tidak pernah dicatat di log dashboard maupun ponsel.

## Respons /status

200 dengan ringkasan yang sudah ada. 401 `unauthorized` bila token tidak dikenal.

## Kompatibilitas

| Agen | Dashboard | Hasil |
|---|---|---|
| Lama | Baru | Fallback evaluasi zona di dashboard; tanpa SOS |
| Baru | Lama | Field baru diabaikan; zona tidak terkirim sehingga tidak ada peristiwa |
| Baru | Baru | Evaluasi di ponsel; dashboard menyimpan peristiwa dan SOS |

## Uji kontrak

- `opg-core`: validasi `Zone`, histeresis, seed diam-diam, kebijakan sampel.
- `desktop-dashboard`: `/status` dengan `geofence_events` tidak menggandakan peristiwa;
  tanpa kunci tetap memakai fallback; `sos` dedupe per `id`; sampel lokasi disimpan sebagai
  record `location` dan dipangkas.
- `android-agent` JVM: parse `zones` + `emergency_contact`; body status memuat
  `geofence_events` hanya dari agen M5; state geofence bolak-balik JSON.
