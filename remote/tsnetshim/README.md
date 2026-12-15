# Tailscale spike (M4, optional remote transport)

`tsnetshim` embeds one Tailscale node with `tailscale.com/tsnet`. It runs in the
app process with a fake TUN, so it does NOT take Android's single VpnService
slot. The web filter keeps running beside it.

## Why tsnet

- `tsnet.Server` = wireguard-go + magicsock (direct UDP, DERP fallback) +
  gVisor netstack + control client + MagicDNS, all in process.
- Android embedding is proven by `tailscale-android` (`gomobile bind`,
  `-androidapi 26`); our minSdk is 26.
- No root, no separate Tailscale app, no system VPN.

## Shim surface

`Start(dir, authKey, hostname, controlURL)`, `Stop(handle)`, `Status(handle)`,
`Get(handle, url)`, `Post(handle, url, body, contentType)`. Auth keys are never
logged. The node state directory belongs under `noBackupFilesDir`.

## Measured (2026-12-16, Go 1.27.5, NDK r27c)

- `tailscale.com v1.106.6` (latest available; the cached main tree said
  1.107.0 but that tag is not published).
- `gomobile bind -target=android/arm64 -androidapi 26`:
  `tsnetshim.aar` = 15,099,941 bytes (15.1 MB), arm64 only.
- Host `go build ./...` and `go vet ./...` pass.
- Not yet measured: x86_64 AAR, RAM, handshake time, battery, APK growth.
- Not yet proven: a live tailnet join, because it needs an auth key.

## Build

```sh
go install golang.org/x/mobile/cmd/gomobile@latest
go get -tool golang.org/x/mobile/cmd/gobind
export ANDROID_HOME="$HOME/Library/Android/sdk"
export ANDROID_NDK_HOME="$HOME/Library/Android/sdk/android-ndk-r27c"
export JAVA_HOME="/Applications/Android Studio.app/Contents/jbr/Contents/Home"
export PATH="$(go env GOPATH)/bin:$PATH"
gomobile bind -target=android/arm64 -androidapi 26 -o tsnetshim.aar .
```

The AAR is a build artifact and is ignored by git.

## Next step

Join a test tailnet with an auth key, call `Start`, dial the dashboard over the
tailnet, and record handshake time, memory, battery and APK growth before
wiring it into the app.
