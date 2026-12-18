# Platform notes

## Android (child device) — supported in MVP

Needs one of:
- Accessibility Service (app usage, foreground-app detection) — easiest to
  install, no factory reset needed.
- UsageStatsManager (screen time / app usage stats) — requires the user to
  grant "Usage Access" manually in Settings once.
- Device Owner mode (full control, via `dpm set-device-owner` during initial
  device provisioning) — much stronger, but only practical on a device that
  is being set up fresh for the child (factory reset required).

Default: Accessibility Service + UsageStatsManager. Device Owner mode is an
optional extra tier on top (enf3, see device-owner.md), not a replacement.

Roles that gate a feature:
- **Call Screening** (`android.app.role.CALL_SCREENING`): needed to reject
  calls. Granted from the app. Emergency numbers (112, 110, 113, 118, 119,
  911, 999, 000) always pass, even when no rules are loaded.
- **Default SMS app** (`android.app.role.SMS`): needed to truly block SMS.
  A non-default app can only read metadata. Pagari Saja does not request this
  role, so SMS from blocked numbers are marked, not blocked.
- **Camera and microphone** (`CAMERA`, `RECORD_AUDIO`): needed for
  parent-requested remote sessions. The sync service must run with the
  `camera` and `microphone` foreground-service types while capturing.
- **Screen capture**: uses the Accessibility Service's `takeScreenshot`
  (Android 11+), so it needs the accessibility service enabled. A session is
  one still or one short clip, not a live stream, and the child sees a notice.

## iOS — not supported yet

Apple has no free distribution path for a real end user:
- App Store / TestFlight both require a paid Apple Developer Program
  account ($99/year).
- Free sideloading via Xcode's personal team expires after 7 days and must
  be re-signed from a Mac with Xcode each week — not realistic for a parent
  to maintain on a child's phone.
- Third-party sideloading tools (AltStore, Sideloadly) hit the same 7-day
  Apple-imposed limit when using a free Apple ID.

Even with distribution solved, iOS's actual monitoring capability is capped
by Apple's **Family Controls / Screen Time API** (iOS 16+): app blocking by
category and time limits, but no granular activity log, no arbitrary
screenshotting, no background location without MDM supervision.

Revisit iOS once: (a) a $99/year Apple Developer account is acquired, and
(b) scope is narrowed to what Family Controls actually allows.

## Windows / macOS (parent dashboard) — supported in MVP

Dashboard-only, not a monitored agent. One codebase (Electron or Tauri)
covering both, since the dashboard just needs to render data and talk to the
Android agent over the LAN — no OS-level monitoring APIs required on the
parent's own machine.

## Sync strategy

- **MVP:** LAN-only. Agent and dashboard discover each other on the same
  Wi-Fi (e.g. mDNS/Bonjour or a simple broadcast + pairing code). No server
  to deploy, no account to create.
- **Later:** optional Tailscale-based remote mode, so a parent can check the
  dashboard from outside the house. Opt-in, not required for the LAN-only
  path to keep working.
