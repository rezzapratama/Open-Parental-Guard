# Security model

This is an MVP built for a single home network. Its trust model is
**LAN-only and intentionally simple** — read this before relying on it or
exposing it beyond a trusted home Wi-Fi.

## Threat model

- The dashboard's pairing/sync server (`tiny_http`, port 48219) binds all
  interfaces and speaks **HTTPS** with a self-signed certificate generated on
  first run (`sync-cert.pem`/`sync-key.pem`, rustls). The phone pins that
  certificate: it records the cert's SHA-256 at pairing (trust-on-first-use)
  and rejects any other on every later call. A passive sniffer on the LAN sees
  only ciphertext, and a later active MITM is refused. Sync fails closed: a
  phone with no pinned cert (e.g. paired before this change) does not sync
  until it is re-paired. **Residual gap:** an
  active MITM present during the single pairing handshake is trusted on first
  use (no pin stored yet) and could capture the token then. Pairing is a brief,
  user-initiated window; Tailscale (planned) closes this gap.
- A device token, once issued, **never expires and isn't rotated**. The only
  way to invalidate one is clicking "Unpair" in the dashboard (or deleting
  `paired-devices.json`).
- A paired phone pairs again only with the dashboard whose certificate it
  pinned (the same computer at a new address), so nobody, the child included,
  can move it to another dashboard and unpair it there. Only the dashboard
  that paired it can release it. If that dashboard is lost (reinstalled,
  new computer): factory reset a Device Owner phone, or clear the agent's
  storage in Settings on any other phone. A phone paired before TLS has no
  pin to check, so re-provision it if it runs in Device Owner mode.
- The sync server reads at most 1 MiB of a request body and serves each
  request on its own thread, so one huge or stalled request can't exhaust the
  dashboard's memory or hold up the phones' sync. A request that declares a
  larger body gets a 413 without the body being read, and one that doesn't
  state its length (chunked) gets a 411. It runs on a patched copy of
  tiny_http 0.12 (`desktop-dashboard/src-tauri/vendor/tiny_http`, see its
  `PATCHES.md`): an unread body is discarded in small chunks instead of one
  buffer of the declared size (a forged Content-Length used to crash the
  dashboard), request and header lines are capped, every socket read and
  write times out after 10 s, at most 64 connections are served at once, and
  rustls is 0.21.12 rather than 0.20, which has RUSTSEC-2024-0336. Any device
  on the network can still fill those 64 connections (an idle one is held
  for 10 s, a trickling one longer) and keep the phones from syncing while it
  does; they go on enforcing the last rules they received.
- Dashboard state files are written to a temp file of their own and then
  renamed into place, so a crash, a full disk or a second dashboard window
  never leaves a half-written rules or passphrase file behind. A parent's
  change that cannot be saved (rules, limits, consent, zones, the passphrase,
  an unpairing) is refused with a message and never sent to a phone, so what
  a phone enforces always survives a dashboard restart.
- The pairing code rotates after each successful pair and locks out after 5
  wrong guesses for 60 seconds. The lockout is persisted
  (`pairing-lockout.json`), so restarting the dashboard does not reset it.
- Token comparisons are plain string equality, not constant-time. On a real
  LAN (with typical jitter) this is not a practical attack, but it's a known
  simplification.
- The dashboard window is locked by a passphrase (argon2id hash, waits that
  grow after 5 wrong tries and survive a restart, relock after 5 idle
  minutes; checked in the backend for every command, not only hidden in the
  page). It protects the window, not the dashboard's data folder: anyone who
  can use your computer account can read that folder (tokens and release
  codes included) or delete `dashboard-lock.json` to reset the passphrase.
  Your computer account's own password is what guards those files.
- On the phone, a daily time limit counts the larger of Android's usage
  figures and the agent's own, which follows every app switch, window change,
  screen on, off and unlock (and checks every 15 s besides). Android saves app events to disk
  only every 20 minutes (and on an orderly shutdown), so a forced restart or
  power loss erases up to 20 minutes of its figures, and with Usage Access
  switched off it reports nothing. The agent's count survives both and loses
  at most the 15 s before a restart, so neither, nor many short sessions,
  gets the child past a limit. Two gaps remain: time on the lock screen,
  including an app shown over it such as the camera, is only in Android's
  figures; and changing the phone's date or time zone moves "today", which
  starts the day's count over, unless the phone runs in Device Owner mode,
  which locks those settings (on Android 8.0 and 8.1 only the date and time:
  a new time zone still starts the count over, though the agent sets it back
  to automatic within 30 s).
- The child can switch the agent's Accessibility service off in Settings. The
  dashboard then warns on the device and with a desktop notification. In the
  standard setup app blocking and time limits stop until it is back on; in
  Device Owner mode blocked apps stay suspended and every app with a time
  limit is suspended too, while web filtering and on-screen keyword alerts
  stop (SMS keyword alerts go on).

**Accepted for v1:** this app assumes your home Wi-Fi itself is the trust
boundary — the same assumption most consumer IoT/LAN tools make. It is not
hardened against another device already on your network.

## What this means in practice

- Don't run this on a shared or untrusted network (coworking space, school
  Wi-Fi, public Wi-Fi).
- If a child's phone is lost or sold, **unpair it** in the dashboard.
- Don't expose port 48219 to the internet (no port-forwarding, no DMZ).

## Planned hardening

LAN transport is now encrypted (`sec1`: self-signed TLS + trust-on-first-use
cert pinning, described in the threat model above). The one remaining
transport gap — an active MITM during the pairing handshake — is closed by the
optional remote-access mode (Tailscale, a later addition): its WireGuard
tunnel gives both devices authenticated, encrypted addressing end to end, on
or off the home network. Replacing trust-on-first-use with a fingerprint the
parent compares at pairing is a reasonable further step.

## Reporting a vulnerability

This is a hobby open-source project with no dedicated security team. Please
open a GitHub issue, or if it's sensitive, contact the maintainer directly
before disclosing publicly.
