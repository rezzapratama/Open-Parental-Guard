# Handoff: M4 remote supervisor

## Status

Done for the state machine and the sync loop wiring. Battery and a live
failover run still need a physical device or tailnet setup.

## What landed

- `RemoteSupervisor.kt`: pure Kotlin state machine, no Android types, clock
  injected. Policy:
  - remote disabled: node stops.
  - two consecutive LAN failures: node starts (hysteresis; one lost packet
    does not wake the radio).
  - SOS or queued alerts: node starts at once.
  - idle: node stops after five minutes without need or remote traffic.
  - failed start: backoff 30 s, 60 s, then 300 s; success resets it.
- `SyncClient`:
  - tries the LAN path first every tick, then counts success or failure.
  - asks the supervisor each tick and starts or stops `RemoteNode`.
  - on LAN failure, retries rules pull and status push over the tailnet in
    the same tick when the node is up.
  - remote is enabled when `remote_host` is set and either `remote_authkey`
    exists or node state is stored (the key is single use).
  - unpair clears the node state and resets the supervisor.
- `RemoteNode.hasState`: true once a join stored state, so an empty key after
  onboarding still works.
- `RemoteSupervisorTest`: 11 JVM tests covering thresholds, backoff, idle,
  urgent start, external stop and reset.

## Limits

- The auth key sits in plain SharedPreferences. `shortcut` marker in the code;
  onboarding must wrap it with Keystore and discard it after login.
- `remote_host` and `remote_authkey` are not provisioned by any UI yet.
  Onboarding is the next item.
- The LAN path is still tried first each tick, so a failed connect costs the
  usual timeout before the remote retry. Fine at a 30 s poll.
- Netmon state is still the assume-up test shortcut, not Android's real
  network state.
- No live failover run and no battery measurement yet.

## Next

1. Onboarding: parent supplies the auth key or QR from the dashboard; wrap
   with Keystore, discard after login.
2. Feed ConnectivityManager network state into netmon.
3. Physical-device battery and failover measurement.
