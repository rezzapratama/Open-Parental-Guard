# Handoff: remote path provisioning through pairing

## Status

Done for the backend path. A parent configures `remote.json` on the
dashboard; the next pairing hands the remote path to the phone.

## What landed

- Dashboard `pairing.rs`:
  - `RemoteConfig` (`host`, `auth_key`) read from `remote.json` beside
    `paired-devices.json`; missing or broken file = no remote path.
  - `PairResponse` gains optional `remote_host` and `remote_authkey`; absent
    fields keep the old wire format exactly.
  - Tests: wire format with and without the fields, file read with garbage
    tolerance.
- Dashboard README documents `remote.json` and the narrow ACL advice.
- Agent:
  - `PairingResult` carries `remoteHost` and `remoteAuthKey`.
  - `PairingProtocol.parseResponse` reads both optional fields.
  - `MainActivity` treats the dashboard as authoritative: on a successful
    pairing it clears the old remote host and Keystore key, then stores what
    this pairing brought (`RemoteKeyStore` for the key).
- Tests: `ProtocolTest` covers present and absent fields.

## Verified

- Dashboard: `cargo test pairing::` = 21 passed.
- Agent: `assembleDebug` and all JVM unit tests pass.

## Limits

- No dashboard UI for `remote.json` yet; the parent edits the file.
- The phone only receives the remote path at pairing time. Changing it
  needs a re-pair.
- The tailnet ACL is still manual Tailscale admin work.
- No emulator run of the full pairing with remote fields; the parsers are
  tested on both sides against the same wire shape.
- Battery and failover on a physical device are still unmeasured.

## Next

1. Dashboard UI for the remote path instead of the file.
2. Physical-device battery and failover measurement.
