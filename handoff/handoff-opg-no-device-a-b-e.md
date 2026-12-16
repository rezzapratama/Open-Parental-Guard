# Handoff: work done without a physical device (A, B, E)

## Status

A is proven end to end on the emulator. B ships the harness scripts; the
full runs still need a device. E closed the obvious dashboard gaps.

## A. Full remote pairing on the emulator

- Added an ignored live test, `pairing::tests::live_remote_pairing_server`,
  that runs the real pairing server with code `000000` and the remote path
  from `OPG_TEST_REMOTE_HOST` / `OPG_TEST_AUTH_KEY` (never printed).
- Added `RemotePairingLiveTest` (instrumented): pairs against the server,
  checks the response carries the host and key, saves the key through
  `RemoteKeyStore`, starts `RemoteNode`, and probes the dashboard.
- Result: `OK (1 test)`, `RemoteNode: tailnet node up`, probe reachable.
- Fix found by the run: `RemoteKeyStore.save` now creates
  `noBackupFilesDir` when it is missing (it failed with ENOENT after the
  app data directory was deleted). It also returns a Boolean that callers
  should check.
- Note: one failed assertion printed the auth key. That log was deleted,
  and the successful join consumed the single-use key.

How to rerun:

```
# terminal 1
cd desktop-dashboard/src-tauri
OPG_TEST_REMOTE_HOST=<dashboard tailnet ip> \
OPG_TEST_AUTH_KEY="$(cat <auth key file>)" \
cargo test live_remote_pairing_server -- --ignored --nocapture
# terminal 2
adb shell am instrument -w -e live 1 -e dashboard_addr <host:48219> \
  -e class org.openparentalguard.agent.remote.RemotePairingLiveTest \
  org.openparentalguard.agent.test/androidx.test.runner.AndroidJUnitRunner
```

The auth key is single use: each pairing test needs a fresh one.

## B. Device measurement harness

- `scripts/measure-battery.sh`: one-hour run by default, samples battery
  level and PSS every 5 minutes into a CSV, saves batterystats, and checks
  the per-hour bound (`MAX_DRAIN_PCT`, default 5). Refuses a charging device.
- `scripts/measure-failover.sh`: cuts Wi-Fi, waits for `tailnet node up`
  (`MAX_FAILOVER_SEC`, default 90), restores Wi-Fi, and fails on a process
  change or a fatal exception.
- Smoke-tested on the emulator: battery CSV produced and passed; failover
  script toggled Wi-Fi and failed cleanly in the expected way (no remote
  path configured on that app instance).
- The real battery number, the APK size and a real failover still need a
  physical device.

## E. Dashboard UI gaps

Audited every Tauri command against `main.ts`; added UI for the missing
user-facing ones:

- Web history: "Clear all web history" (asks first, clears every paired
  device through `clear_domain_history`).
- Backup: path and passphrase inputs with Export (`export_state`) and
  Import (`import_state`, shows the report).
- Left as API-only: `list_records` / `write_records` (generic storage access
  used by tests and internal views, no direct UI needed).

## Verified

- Dashboard: `cargo test` = 91 passed, 1 ignored (the live server).
- Dashboard UI: `tsc` and `vite build` clean.
- Emulator: live pairing test passed.

## F. Later work without a device (M9 detection, media wire, pairing)

- M9 model: Marqo NSFW 384 (Apache-2.0), run by LiteRT 1.4.2 after the
  asset hash matches. The instrumented test passes on the emulator (#26).
- Broad safe-set evaluation on 224 Wikimedia images (portraits, swimwear,
  breastfeeding, paintings, radiography, children playing): false positive
  8.5% at 0.40, 4.0% at 0.50, 15.2% at 0.35. Breastfeeding is the main
  source (median 0.384, max 0.703). Chosen split: 0.40 review, 0.55 flag
  (#30).
- `ImageDetection` maps one model score into `ImageScores` and calls the
  shared Rust policy through new UniFFI exports. The Kotlin binding and
  the three ABI libraries are regenerated from the same core. 116 JVM tests
  pass (#31).
- Pairing brute-force lockout is per source address, persisted, and capped
  at 64 entries (#28).
- Media capture wire contract in Rust: a header frame plus the existing data
  chunks; the receiver checks request id, kind and total size (#29).

## Limits

- Battery, APK size, RAM and real failover are unmeasured until a device
  exists.
- The Android capture path does not call the classifier yet; camera,
  microphone and screen capture still need a device.
- The tailnet ACL is still manual admin work.
- T045 (manual dashboard scenario) still needs a human.
