# Contract: Layanan Filter Web (VpnService)

## Komponen

`org.openparentalguard.agent.service.WebFilterService : VpnService`

Manifest:

```xml
<service
    android:name=".service.WebFilterService"
    android:exported="false"
    android:permission="android.permission.BIND_VPN_SERVICE">
    <intent-filter>
        <action android:name="android.net.VpnService" />
    </intent-filter>
</service>
```

## Aksi Intent

| Aksi | Perilaku |
|---|---|
| `START` (string ekstra) | Minta TUN dan mulai loop DNS |
| `STOP` (string ekstra) | Tutup TUN dan hentikan loop |

Layanan memakai `START_NOT_STICKY`: bila sistem menghentikannya, `SyncClient` memulai ulang
saat aturan berikutnya tiba atau setelah reboot.

## Konfigurasi TUN

```kotlin
Builder()
    .setSession("Pagari Saja web filter")
    .addAddress("10.111.0.1", 32)
    .addDnsServer("10.111.0.2")
    .addRoute("10.111.0.2", 32)
```

Tidak ada default route. Hanya kueri DNS ke `10.111.0.2` yang masuk TUN.

## Loop

1. Baca satu paket IP dari deskriptor TUN.
2. Parse IPv4 + UDP (DNS) dengan `webfilter::dns` di inti.
3. Bila paket tidak dapat diparse, tulis kembali apa adanya.
4. Bila nama domain ada di daftar blokir: tulis NXDOMAIN dari inti. Bila riwayat aktif,
   catat kunjungan (tetap dicatat untuk kueri yang diblokir).
5. Bila tidak diblokir: kirim ke resolver upstream lewat `DatagramSocket` yang di-`protect`,
   tunggu jawaban, tulis kembali ke TUN. Catat kunjungan bila riwayat aktif.
6. Batas waktu upstream 5 detik; kegagalan ditulis sebagai SERVFAIL.

## State untuk SyncClient

`WebFilterState`:

| Nilai | Sumber |
|---|---|
| `active` | TUN berhasil dibuat dan loop berjalan |
| `consent_revoked` | `VpnService.prepare(context) != null` |
| `paused_other_vpn` | `establish` gagal atau VPN lain aktif |
| `off` | Kapabilitas web mati |

## Persetujuan

Hanya `MainActivity` yang memanggil `VpnService.prepare(this)` dan menampilkan dialog
sistem. Setelah disetujui, layanan mulai. Tidak ada dialog dari layanan.

## Indikator OS

Selama TUN aktif, Android menampilkan ikon kunci VPN. Itu indikator yang diwajibkan.
Layanan tidak menampilkan notifikasi tambahan kecuali dibutuhkan versi Android tertentu.

## Batas

- Tidak ada inspeksi isi, MITM, atau sertifikat.
- DoH, QUIC, resolver IP hardcoded, dan alamat IP literal melewati filter.
- IPv6: hanya bila alamat DNS IPv6 ditambahkan; M6 fokus IPv4.
- Portal captive: domain portal tidak ada di daftar blokir sehingga tetap dapat diakses
  selama kueri DNS diteruskan.

## Uji

- JVM: state transitions dan antrean agregat.
- Instrumented (opsional): `VpnService.prepare` mengembalikan Intent saat belum disetujui.
- Manual: `adb shell ping -c1 contoh.com` gagal untuk domain terblokir dan berhasil untuk domain lain.
