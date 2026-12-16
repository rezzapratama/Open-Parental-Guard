# Handoff: Keystore-wrapped remote auth key

## Status

Done and verified on the emulator. First slice of onboarding.

## What landed

- `RemoteKeyStore`:
  - the auth key is AES/GCM encrypted, and the AES key lives in the
    AndroidKeyStore under `pagari-remote-authkey`;
  - the wrapped blob is `noBackupFilesDir/remote-authkey`; the host stays in
    prefs because it is not a secret;
  - `save`, `load`, `hasKey`, `discardKey`, `clear` (deletes blob and the
    Keystore entry);
  - exceptions are logged without the key.
- `SyncClient`:
  - migrates the legacy plain `remote_authkey` pref into the Keystore blob
    and removes it;
  - reads the key only through `RemoteKeyStore`;
  - after a successful join, discards the key: node state authenticates
    from then on;
  - unpair clears the blob and the Keystore key.
- `RemoteKeyStoreTest`: wrap/unwrap round trip, no plaintext on disk,
  discard leaves nothing readable, clear removes everything.

## Measured (emulator arm64 API 36)

- Full instrumented suite: `OK (6 tests)`.
- JVM unit tests and `assembleDebug` pass.

## Limits

- Nothing provisions `remote_host` or the auth key yet: no dashboard UI, no
  pairing-response field.
- If the Keystore key is lost (factory reset, re-enrollment), the wrapped
  key is unreadable and the parent must provision it again.
- The host is not authenticated: it is only an address, and the tailnet ACL
  plus the pinned dashboard cert carry the trust.

## Next

1. Dashboard supplies `remote_host` and the auth key in the pairing
   response; the phone parses it and stores it through `RemoteKeyStore`.
2. Physical-device battery and failover measurement.
