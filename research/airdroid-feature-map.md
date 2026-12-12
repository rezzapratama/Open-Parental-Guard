# AirDroid Parental Control — feature map (from static analysis)

Source: `com.sand.airdroidkidp` v2.9.1.1 (Parent-side APK), pulled from the
official Play Store via an Android emulator, analyzed with REA + JADX in two
passes: an initial manifest/permission-level pass, then a deeper pass across
the full class inventory (40,540 classes, all 165 manifest components) and
the arm64 native library list. Static analysis only — no code logic reverse
engineered, no reproduction of their source.

**Hardening note (from the deeper pass):** the arm64 split ships
`libdexprotector.so` — DexProtector, a commercial Android anti-tamper
product. Third-party SDK classes (Play Services, Firebase, WebRTC, HiveMQ,
zbar) decompile fine; first-party `com.sand.*` business-logic classes do not
— even exact fully-qualified names from the manifest come back "not found,"
and the one first-party-adjacent class that *did* decompile had every
member renamed to single/double-letter garbage. This confirms feature-level
inventory (manifest/component/library names) is reliable, but line-by-line
logic extraction is not realistically possible here — reinforcing that this
project's clean-room approach is the only practical path, not just the
chosen one.

This is the **Parent-side app only**. The child ("Kid") agent is a separate
APK, obtained via a link after pairing — not bundled in this package.

## Feature areas (by manifest component names)

- **Pairing / account**: bind flow, login, forgot password, email/phone
  verification, unbind, third-party account login.
- **App control & screen time**: per-app control, app list, usage time
  limits, scheduled limits, category-based restrictions.
- **Content detection**: keyword-based detection, AI-assisted content query,
  image detection, social-app activity detail.
- **Safe browser / web filtering**: URL interception, category-based
  blocking, manager mode, browsing history.
- **Location & geofence**: location tracking (with an AMap/Gaode variant —
  China map SDK; bundled Play Services `FusedLocationProviderClient`),
  geofence zones (`ParentGeofenceActivity`; bundled `GeofencingClient`), and
  a dedicated driving-detection activity (`ParentDrivingDetectionActivity`).
- **Communication security**: SMS log, call/phone intercept history, contact
  management.
- **SOS / emergency alert**.
- **Remote snapshot**: scheduled/manual remote camera capture, album.
- **Remote control**: WebRTC-based screen mirroring/control.
- **Activity/event log**: per-app and aggregate activity history.
- **Device Owner mode**: `ParentUnlockKidAndroidDeviceOwnerActivity`,
  `ParentHowToOpenKidAndroidApplicationActivity`,
  `ParentInstallKidGuideActivity` — on closer inspection these are a
  **guided provisioning flow hosted in the Parent app** that walks the
  parent through enabling Device Owner mode *on the Kid device*, not
  evidence the Parent app itself holds device-owner privileges (no
  `DevicePolicyManager`/`Admin`-related class exists in this APK). The real
  enforcement still lives in the Kid APK, as already concluded — this just
  corrects *how* that conclusion is reached.
- **Billing**: in-app subscription/redeem flow (Play Billing).
- **Push/background sync**: FCM + Umeng (Chinese push SDK) + custom task
  services for parent-child data sync. The base APK also bundles a HiveMQ
  MQTT client; which transport "gopush" actually rides on is not resolvable
  through DexProtector, but MQTT is a candidate real-time channel alongside
  FCM/Umeng.
- **iOS support** (new in the deeper pass): `IosSuperviseGuideActivity` — the
  Parent app also walks a parent through Apple's Supervised/Screen Time
  setup for an iOS child device. The product is not Android-only on the
  child side; it just uses Apple's own Family Controls API there, same as
  what this project already assumed for a future iOS build.
- **Parent↔kid chat** (new): `common.ui.chatroom.*`
  (`ChatRoomActivity`/`ChatRoomSearchActivity`/`ChatRoomSettingActivity`),
  `PersonalChatActivity`, `ReportFriendActivity`, plus an AI-chat component
  (`ChatAiWebActivity`) — an in-app family messaging feature, not previously
  documented. Not core parental-control; tracked as a low-priority optional
  module (`com2`) in the architecture plan rather than silently dropped.
- **Family member management** (new): `ParentFamilyMemberActivity` — implies
  a multi-child/multi-parent account model. Our pairing model already
  supports multiple paired devices, so no gap here, just confirmation.
- **QR-code pairing** (confirmed): `com.zbar.lib.CaptureActivity` +
  `libzbar.so` — pairing uses QR scanning, as the existing "possible later
  upgrade" note in `android-agent/README.md` already anticipated.

## Permissions requested (parent app)

Location (fine+coarse), camera, microphone, overlay (SYSTEM_ALERT_WINDOW),
full-screen intent, boot-completed, foreground service (incl. microphone),
Bluetooth, billing, ad-services attribution.

## Architecture finding (deeper dig)

This Parent APK has **no Accessibility Service, no Device Admin Receiver, no
VPN Service** declared anywhere in its manifest. Its only services are:

- `com.sand.airdroidkid.common.push.*` — Push/PushBind/PushKeepLive/PushJob
  services (Umeng push + a custom "gopush" action protocol), used to receive
  real-time events from the Kid device via AirDroid's own cloud backend.
- `com.sand.airdroidkid.common.services.VoipService` — live audio listen-in.
- `com.sand.airdroidkid.common.services.JwtIntentService` — backend auth
  (JWT tokens).
- `com.sand.airdroidkid.common.services.ForwardTaskService` /
  `com.sand.airdroidkidp.domain.services.*TaskService` — task sync with
  backend.

**Conclusion: Parent and Kid apps do not talk directly (no LAN/P2P in this
app).** All control (app blocking, location requests, etc.) is relayed
through AirDroid's cloud backend via push notifications. The actual
enforcement logic (Accessibility Service / Device Admin / app blocking) lives
in the separate Kid-side APK, which this analysis has not obtained yet (it's
distributed via a link generated during pairing, not a public Play Store
listing found alongside this one).

This confirms our MVP's LAN-only-first choice ([[d3e8]]) is a deliberate
simplification versus the commercial product's actual (cloud-relay)
architecture, not an attempt to replicate it.

## Relevance to our MVP scope

Our MVP (see main README) is narrower by design: Android-only child agent,
LAN-only sync, no location/camera/mic/communication-interception features.
Confirms that **Device Owner mode is how deep control is actually achieved**
in production parental-control apps — something we deferred out of MVP
(see docs/platform-notes.md) but may need for feature parity later.

## Feature → Android API mapping for our MVP

We could not obtain the Kid-side APK ("AirDroid Parental Connector",
com.sand.airdroidkidpc — confirmed on Play Store but reported "device isn't
compatible" on the generic emulator profile used here; a later retry found
no adb toolchain at all available to attempt it again, so this path is
confirmed closed for now, not just unresolved). This does not block building
equivalent features: the mapping below is a clean-room design using public
Android APIs, not derived from their enforcement code.

| AirDroid feature | Android API (our MVP) |
|---|---|
| App control & screen time | `UsageStatsManager` + `AccessibilityService` (foreground app detection) + overlay block screen |
| Safe browser / web filtering | Local `VpnService` (DNS/URL filtering, no root required) |
| Content/keyword detection | Optional later: `AccessibilityService` reads on-screen text, matches keywords |
| Location & geofence | `FusedLocationProviderClient` + Play Services Geofencing API |
| Activity/event log | Local Room/SQLite store, synced to dashboard over LAN |
| Device Owner mode | `DevicePolicyManager` + `dpm set-device-owner` — stronger control tier, deferred past MVP |
| Remote snapshot / SOS / VoIP listen-in | Out of MVP scope — privacy-sensitive, needs separate legal/ethics review before adding |

## Method note

Obtained via: Android Studio emulator (Google Play system image) → signed
into own Google account → installed app from Play Store normally → `adb
pull` of `base.apk` + `split_config.arm64_v8a.apk` → REA/JADX static
inspection (manifest + class inventory only). No APK redistribution, no code
copied.
