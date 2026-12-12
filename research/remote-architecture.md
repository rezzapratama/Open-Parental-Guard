# Remote connectivity & remote-media: how AirDroid does it, what we do

REA pass over AirDroid Kid `base.apk` (`com.sand.airdroidkidp` v2.9.1.1,
40540 classes, 2026-12-11). The APK is never executed; this is static evidence
(DEX strings + manifest), so it shows what the code *can* do, not runtime
behavior.

## What AirDroid's child app actually contains

**Permissions present:** CAMERA, RECORD_AUDIO, MODIFY_AUDIO_SETTINGS,
FOREGROUND_SERVICE_MICROPHONE, SYSTEM_ALERT_WINDOW,
FOREGROUND_SERVICE_CONNECTED_DEVICE, ACCESS_FINE/COARSE_LOCATION,
POST_NOTIFICATIONS, ACCESS_NOTIFICATION_POLICY, INTERNET.

**Permissions absent:** READ_SMS, READ_CALL_LOG, READ_CONTACTS,
BIND_DEVICE_ADMIN, and there is no MediaProjection *permission* (that API is
runtime-consented, not a manifest permission).

**Transport (the "no-VPN remote" mechanism):**
- **FCM** (`FirebaseMessagingService`) — a push wakes the dormant child app.
- **MQTT over WebSocket** (`mqttWebSocketInitializerProvider`, Netty WS
  handshakers) — the persistent command channel to AirDroid's **cloud MQTT
  broker** (control plane: block app, request location, start a session).
- **WebRTC** (`org.webrtc.*`, `CameraVideoCapturer`, `AudioFrameProcessor`,
  `PeerConnection$IceServer`) — the media plane for remote camera, audio and
  screen, with AirDroid's **STUN/TURN** servers for NAT traversal/relay.
- **MediaProjection / VirtualDisplay** — screen mirroring (OS forces a visible
  cast indicator).
- **DevicePolicyManager** referenced but lightly (no DeviceAdminReceiver /
  setCameraDisabled / lockNow in the strings) — not a device-owner lockdown.

**Conclusion on "no-VPN remote":** every remote path depends on AirDroid-run,
always-on, public servers (FCM sender, the MQTT broker, STUN/TURN). There is
no magic that bypasses NAT. Reaching a phone that is **not on your network**
needs one of exactly two things: a public relay/signaling server someone
operates, or a VPN/overlay (Tailscale) that gives the devices direct
addresses. AirDroid pays for the first.

## What we do (decision)

Open Parental Guard has **no cloud and no paid accounts** (c1q8). So:

1. **LAN-first, zero-setup, no VPN.** On the home Wi-Fi the dashboard is
   directly reachable, so:
   - Control plane = the existing HTTP sync server (port 48219). Already works,
     no setup.
   - Media plane = **WebRTC with the dashboard as the signaling server**.
     On one LAN the phone and dashboard reach each other directly, so WebRTC
     connects peer-to-peer with **no STUN/TURN/relay needed**. Remote camera,
     audio and screen all work on the home network with zero extra
     infrastructure — this is the "tanpa VPN, tidak ribet" path.
2. **Off-LAN remote is optional** (user: VPN is optional). It is the only part
   that needs more than the home network, and the honest options are:
   - **Tailscale** — free, ~zero-config, private (WireGuard). The devices get
     stable addresses; LAN code works unchanged. Recommended when wanted.
   - **Self-hosted relay** — the parent runs an MQTT broker + TURN on a VPS.
     More setup/cost than Tailscale.
   - We do **not** operate a shared cloud relay: it would need paid hosting and
     an account system (breaks c1q8) and would make this project the data
     processor for children's camera/mic streams.
   `net1` builds the transport as a swappable layer; LAN works today, Tailscale
   plugs in, a relay is a later option.

## Remote-media features (rmc): built, but overt

Matching AirDroid's capability, built the way a parental tool must be so it is
not covert surveillance:
- A **persistent foreground-service notification** while monitoring is active,
  and the app is **never hidden**.
- Rely on the OS privacy indicators (Android 12+ camera/mic dots, the
  MediaProjection cast icon) — we do not try to suppress them.
- `rmc1` remote camera (WebRTC video), `rmc2`/`rmc3` audio + SOS sound (WebRTC
  audio), `rmc4` screen via MediaProjection over WebRTC. Camera/mic run only
  while a foreground service of the matching type is up.

**SMS/call *content* (old rmc5): dropped.** AirDroid's own child app has no
READ_SMS / READ_CALL_LOG / READ_CONTACTS and does not read message or call
content. "Like AirDroid" therefore means we do **not** build content
interception. Call/SMS **metadata** (com1) is already built; call blocking
(com3) is built. Reading notification content stays out for the same reason
AirDroid leaves it out.
