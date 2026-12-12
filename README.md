# Open Parental Guard (placeholder name)

Free, open-source parental monitoring. No developer accounts, no subscriptions.

## Status: functional MVP

LAN pairing, rule sync (app block list), accessibility-service enforcement,
and real screen-time data are implemented and verified end-to-end. See
[android-agent/README.md](android-agent/README.md) and
[desktop-dashboard/README.md](desktop-dashboard/README.md) for what's done vs.
not yet, and [SECURITY.md](SECURITY.md) for the LAN trust model.

## Scope (MVP)

- **Monitored device:** Android only. iOS is not supported yet (blocked by Apple's
  distribution rules without a paid developer account — see
  [docs/platform-notes.md](docs/platform-notes.md)).
- **Parent dashboard:** one codebase, runs on Windows and macOS.
- **Sync:** LAN-only for the MVP — the child's phone and the parent's dashboard
  must be on the same Wi-Fi. Remote access via Tailscale is planned as an
  optional later mode, not required now.
- **Distribution:** GitHub only. No app store, no Play Store, no developer
  account purchase required for this project itself.

## Structure

- `android-agent/` — the Android app that runs on the child's phone and
  reports activity (app usage, screen time) over the local network.
- `desktop-dashboard/` — the parent-facing app (Windows + macOS, one codebase)
  that receives reports and lets a parent configure rules.
- `docs/` — design notes, platform limitations, compliance notes.

## Why no iOS yet

Apple requires a paid Developer Program account ($99/year) for any
non-expiring app distribution (App Store or TestFlight). Free sideloading
expires every 7 days and isn't realistic for a parent to maintain. See
[docs/platform-notes.md](docs/platform-notes.md) for the full reasoning.

## Compliance

This is a **transparent** parental-control tool, not covert monitoring
software. Anyone installing the agent on a child's device must disclose it
to the person using that device, per Google Play's policy on parental-control
apps and basic consent/transparency principles. The agent always shows a
notification listing what the parent can see, and location, the call & SMS
log and keyword alerts stay off until the parent turns them on in the dashboard. Do not use this project to
monitor a device without the knowledge of the person using it.

## License

MIT (see [LICENSE](LICENSE)) — permissive, so anyone can use, modify, and
redistribute this freely. Open to revisiting this choice before the first
real release.
