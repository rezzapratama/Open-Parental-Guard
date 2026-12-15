# android-agent

Kotlin Android app that runs on the child's device, syncs rules with the
parent dashboard, and enforces them — over the local network (MVP: LAN only).

## Status: functional MVP

What's here:
- `MainActivity` — manual LAN pairing screen (dashboard IP, port, 6-digit code);
  while the phone is paired it pairs again only with the same dashboard.
- `pairing/PairingClient` — pairs with the dashboard, stores the issued token.
- `sync/SyncClient` — polls the dashboard every 30s: pushes this device's
  foreground app + today's screen time, pulls the current blocked-app list.
- `sync/UsageStatsReader` — real screen-time data via `UsageStatsManager`
  (user must grant "Usage Access" manually in Settings — can't be requested
  at install time). Today's time is counted from the OS's app events
  (`sync/ForegroundTime`): per app, and screen time with overlaps counted once.
  The agent also keeps its own count (`sync/UsageLedger`), following every app
  switch, window change and screen on, off and unlock, and uses whichever is
  larger: Android saves app events only every 20 minutes, so a forced restart
  loses up to that much, and without Usage Access it reports nothing.
- `service/AppMonitorAccessibilityService` — sends a blocked or over-budget app
  home (`GLOBAL_ACTION_HOME`) on every app switch, and every 15 s for each app
  window on screen (split screen included). An app in picture-in-picture is not
  closed by HOME, so the phone keeps returning home while a blocked or
  over-limit one stays open there (its time counts through the agent's own
  count; Android's leaves it out).
  User must enable it manually in Settings > Accessibility after install.
- `service/SyncForegroundService` — keeps polling/enforcement alive while the
  app is backgrounded; `service/BootReceiver` starts it again after a reboot.
- `sync/DeviceOwnerTier` — the optional Device Owner mode
  ([../docs/device-owner.md](../docs/device-owner.md)): suspends blocked and
  over-limit apps with `DevicePolicyManager`, so they stay closed with
  Accessibility off, and locks uninstall, safe mode, factory reset, new users
  and the date and time.

## Native core (opg-core)

`app/src/main/jniLibs/<abi>/libopg_core.so` adalah hasil build `opg-core` untuk
Android. ABI yang tersedia: `arm64-v8a`, `armeabi-v7a`, `x86_64`.

- Binding Kotlin dibuat dengan UniFFI.
- Uji instrumented membuktikan `.so` per-ABI termuat dan FFI berjalan:
  `./gradlew connectedDebugAndroidTest` (butuh emulator atau perangkat).
- `.so` dikomit sementara karena otomasi `cargo-ndk` belum ada. Bangun ulang
  setelah perubahan FFI di `opg-core`.

## Not yet implemented

- Local storage (Room/SQLite) for historical activity logs.

See [../research/airdroid-feature-map.md](../research/airdroid-feature-map.md)
for the feature → Android API mapping this app follows, and
[../SECURITY.md](../SECURITY.md) for the LAN trust model and known limits.
