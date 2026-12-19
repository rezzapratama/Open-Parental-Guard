# desktop-dashboard

Tauri (Rust + TypeScript) parent dashboard app for Windows and macOS. One
codebase for both platforms. Not a monitored/child agent — pairs with
`android-agent/` over the local network (MVP: LAN only) to show device
status and push rules.

## Status: functional MVP

What's here:
- Pairing server (`src-tauri/src/pairing.rs`): a `tiny_http` server on port
  48219 handling `POST /pair` (6-digit code + rotating/CSPRNG token,
  brute-force lockout).
- Rules/status server (`src-tauri/src/sync.rs`), same port: `GET /rules`
  (blocked-app list) and `POST /status` (device's foreground app + screen
  time), both token-authenticated against paired devices.
- UI (`index.html` / `src/main.ts`): shows the pairing code/address, paired
  devices with live status, a blocked-apps editor, and per-device unpair (asks to confirm first).

## Remote path (optional)

The phone can reach the dashboard over a tailnet when the LAN is away. Put
`remote.json` in the dashboard data folder before pairing:

```json
{"host": "<dashboard tailnet address>", "auth_key": "<single-use Tailscale auth key>"}
```

The pairing response then carries both. The phone wraps the key with the
Android Keystore and discards it after the first join; node state
authenticates from then on. Keep the tailnet ACL narrow: allow only port 48219
from the phone tag to the dashboard tag. The exact policy, tagging steps and
checks are in `docs/tailscale-acl.md`. Without the file, pairing is LAN-only
and unchanged.

## Dashboard passphrase

The dashboard asks for a passphrase (at least 6 characters) every time it
opens and after 5 minutes without use; the Lock button locks it at once. The
first start asks you to create one. Until it is entered, the dashboard's own
backend refuses every command except unlocking, so devices can't be unpaired
and rules can't be read or changed. The phones keep syncing meanwhile.

After 5 wrong passphrases in a row it waits 30 seconds, then twice as long
after each further wrong one, up to an hour. Restarting the dashboard doesn't
end the wait.

**Forgot it?** Quit the dashboard, delete `dashboard-lock.json` from its data
folder, and start it again to create a new one. Paired devices and rules are
kept. The data folder is
`~/Library/Application Support/com.mac.desktop-dashboard/` on macOS and
`%APPDATA%\com.mac.desktop-dashboard\` on Windows.

That also shows the limit: the passphrase guards the dashboard window, not
its data folder. Anyone who can use your computer account can delete that
file, so give the account its own password.

## Monitoring features (consent)

Location, the call & SMS log (never message text) and keyword alerts are off
until you turn them on under "Monitoring features". Turning one on first shows
what it collects and what the child sees, and needs a confirm. While a feature
is off the phone does not collect it, and the dashboard drops it if an older
agent still sends it. The child's phone always shows a notification listing
what you can see; it updates within a sync (about 30 seconds) of a change.
Turning a feature off keeps what was already collected.

## Not yet implemented

- Any sync mode beyond LAN (Tailscale is planned as a later, optional mode).

See [../../SECURITY.md](../../SECURITY.md) for the LAN trust model and known limits.

## Dev

```
npm install
npm run tauri dev
```
