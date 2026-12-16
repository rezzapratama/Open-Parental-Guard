# Handoff: M4 remote transport, embedded tsnet spike

## Status

Done and verified on the emulator. The optional remote transport now runs a
real Tailscale node inside the app process, with no separate Tailscale app and
no extra VpnService.

## What landed

- `remote/tsnetshim`: Go shim over `tsnet` with `Start`, `Stop`, `Status`,
  `Probe`, `Get`, `Post`. Auth keys are never logged. The key may be empty when
  stored state already authenticated the node.
- `remote/tsnetshim/internal/tsnetpatch`: vendored `tsnet` from
  `tailscale.com v1.106.6`, BSD-3-Clause. Two patches: `netmon.NewStatic`
  (Android blocks netlink) and a reduced `resolveAuthKey` (explicit key only,
  no internal Tailscale package).
- Shim environment before startup: `TMPDIR` into the app state dir (Android
  has no writable `/tmp`) and `TS_ASSUME_NETWORK_UP_FOR_TEST=1` (the static
  netmon state looks offline, which would pause the control client).
- `android-agent/app/libs/tsnetshim.aar`: committed AAR, 46.8 MB, ABIs
  armeabi-v7a, arm64-v8a, x86_64. Follows the existing `jniLibs` precedent.
- `RemoteNode.kt`: start/status/probe/stop/clear. State lives in
  `noBackupFilesDir/remote-node`. `clear` stops the node and deletes state for
  unpair.
- `RemoteNodeTest.kt`: instrumented live test. It skips without a pushed key.

## Measured

- Join to a Tailscale SaaS tailnet: `Running [100.100.142.10 ...]`, 2.9 s to
  12.3 s depending on emulator load.
- PSS delta for the node: about 30.8 MB (45,589 KB to 77,111 KB).
- TCP probe through the tailnet to the desktop dashboard at
  `100.74.182.24:48219`: success.
- Restart after stop with an empty key: `Running` from stored state.
- Native APK cost per ABI: about 41 MB (armv7), 43 MB (arm64), 45 MB (x86_64).

## Limits

- Battery over one hour is not measured. It needs a physical device.
- The static netmon state is a test shortcut. Real network changes should come
  from Java (ConnectivityManager) later, like the Tailscale Android app does.
- The node is only started by the test. `RemoteSupervisor` (adaptive on/off,
  hysteresis, backoff) is not wired into the agent yet.
- The Tailscale control server sees node metadata (addresses, timing), not
  content. The `opg-core` end-to-end layer must stay above this transport.
- Tailnet ACLs must be narrow: tag the child node and the dashboard node, and
  allow only port 48219 between them.

## Next

1. Add `RemoteSupervisor` to the agent: node off when `remote` is off, on when
   LAN fails or a queue/SOS exists, sleep when idle.
2. Feed real Android network state into netmon instead of the assume-up knob.
3. Onboarding: the parent supplies the auth key or QR from the dashboard. The
   child never logs in. Wrap the key with Keystore, discard it after login.
4. Battery and APK measurements on a physical device.
