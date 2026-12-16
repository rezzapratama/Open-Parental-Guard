# Handoff: real network state for the remote node

## Status

Done and verified on the emulator.

## What landed

- `tsnetshim.SetNetworkUp(up)`: sets `TS_ASSUME_NETWORK_UP_FOR_TEST` from
  Java. `Start` only defaults it to up when nobody set it, so tests and CLI
  use still work.
- `NetworkState.isOnline(context)`: ConnectivityManager active network with
  `NET_CAPABILITY_INTERNET`. `ACCESS_NETWORK_STATE` was already declared.
- `RemoteNode.start` passes the current state into the shim before joining.
- `RemoteSupervisor.tick` takes `online`: offline starts nothing and stops a
  running node at once, so the radio is not kept for a useless retry.
- Two more JVM tests (13 total): offline never starts, offline stops.

## Measured (emulator arm64 API 36, AAR rebuilt for three ABIs)

- Live join with real network state: `Running [100.125.63.95 ...]`, 3.4 s.
- Restart after stop with an empty auth key: `Running`.
- PSS after join and restart: about 69.8 MB.
- AAR: 46,820,342 bytes.

## Limits

- ConnectivityManager is read per tick, not pushed as a callback. The
  control client is only checked at start, so a network loss while joined
  relies on tsnet's own reconnect.
- Netmon itself is still the static snapshot; this state only replaces the
  always-up assumption.
- Battery over one hour still needs a physical device.

## Next

1. Onboarding: parent supplies the auth key or QR from the dashboard; wrap
   with Keystore, discard after login.
2. Physical-device battery and failover measurement.
