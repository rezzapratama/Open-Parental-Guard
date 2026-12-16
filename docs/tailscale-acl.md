# Tailscale ACL sempit untuk Pagari Saja

Port 48219 hanya boleh dibuka untuk ponsel yang dipasangkan. Tailscale ACL
menolak koneksi sebelum mencapai server, jadi perangkat tailnet lain tidak
bisa mencoba port itu sama sekali.

## 1. Tandai kedua node

Buat dua tag di admin Tailscale. Ganti `you@example.com` dengan login admin
Anda.

```json
{
  "tagOwners": {
    "tag:pagari-dashboard": ["you@example.com"],
    "tag:pagari-phone": ["you@example.com"]
  }
}
```

- Dashboard: jalankan `tailscale up --advertise-tags=tag:pagari-dashboard`
  di komputer dashboard, atau set tag mesin di admin console.
- Ponsel: buat auth key Tailscale dengan tag `tag:pagari-phone`. Key inilah
  yang dimasukkan ke `remote.json` atau form pairing dashboard.

Tag membuat aturan berlaku per peran, bukan per alamat IP yang bisa berubah.

## 2. Izinkan hanya port 48219

Tambahkan grant ini ke policy ACL. Tailscale memakai default deny, jadi yang
tidak disebut tidak boleh.

```json
{
  "grants": [
    {
      "src": ["tag:pagari-phone"],
      "dst": ["tag:pagari-dashboard"],
      "ip": ["tcp:48219"]
    }
  ]
}
```

Arah sebaliknya tidak perlu: dashboard tidak membuka koneksi ke ponsel.
Jangan tambahkan `tcp:*`, `*`, atau `autogroup:member` untuk port ini.

Jika Anda memakai Headscale, masukkan JSON yang sama ke policy ACL-nya.

## 3. Verifikasi

1. `tailscale status` di dashboard harus menampilkan tag
   `tag:pagari-dashboard`.
2. Dari ponsel: `nc -vz <ip-dashboard> 48219` harus tersambung.
3. Dari perangkat tailnet lain yang bukan ponsel berpasangan:
   `nc -vz <ip-dashboard> 48219` harus gagal atau timeout.
4. Pairing dan sync dari ponsel harus tetap berhasil.

## 4. Yang tetap dijaga aplikasi

ACL adalah lapisan jaringan. Server tetap memakai TLS dengan pin sertifikat,
kode pairing 6 digit yang berputar setelah dipakai, lockout 60 detik setelah
5 kode salah, dan token per perangkat untuk `/rules` dan `/status`. Jangan
mengandalkan salah satu lapisan saja.

Batas yang tersisa: lockout pairing bersifat global, jadi siapa pun yang bisa
menjangkau port bisa membuat orang tua menunggu 60 detik. ACL sempit menutup
kemungkinan itu.
