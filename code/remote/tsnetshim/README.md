# Tailscale spike (M4, optional remote transport)

`tsnetshim` embeds one Tailscale node with `tailscale.com/tsnet`. It runs in the
app process with a fake TUN, so it does NOT take Android's single VpnService
slot. The web filter keeps running beside it.

## Why a vendored tsnet

Android app sandboxes block netlink, so `netmon.New` fails with
`netlinkrib: permission denied` inside `tsnet.Up`. The Tailscale Android app
tolerates that failure; upstream tsnet does not. `internal/tsnetpatch` is
`tsnet` from `tailscale.com v1.106.6`, BSD-3-Clause, copied unchanged except:

1. `netmon.New(...)` becomes `netmon.NewStatic()` so a blocked netlink read
   does not abort startup. Java-side network changes are not wired in yet.
2. `resolveAuthKey` keeps only the explicit auth key path. It drops the OAuth
   and workload-identity branches, which need an internal Tailscale package
   that cannot be imported from outside `tailscale.com`.

Re-copy and re-apply these patches when the Tailscale version changes.

The shim also sets two environment values before startup, because the Android
app sandbox hides host details from Go:

- `TMPDIR` points into the app-private state dir; Android has no writable `/tmp`
  and logpolicy otherwise panics.
- `TS_ASSUME_NETWORK_UP_FOR_TEST`, because the static netmon state looks
  offline and the control client would stay paused. The agent calls
  `SetNetworkUp` with the real ConnectivityManager state before every start;
  the shim only defaults to up when nobody set it (tests, CLI).

## Why tsnet

- `tsnet.Server` = wireguard-go + magicsock (direct UDP, DERP fallback) +
  gVisor netstack + control client + MagicDNS, all in process.
- Android embedding is proven by `tailscale-android` (`gomobile bind`,
  `-androidapi 26`); our minSdk is 26.
- No root, no separate Tailscale app, no system VPN.

## Shim surface

`Start(dir, authKey, hostname, controlURL)`, `Stop(handle)`, `Status(handle)`,
`Probe(handle, address)`, `Get(handle, url)`, `Post(handle, url, body, contentType)`.
Auth keys are never logged. The key may be empty when stored state already
authenticated the node. The state directory belongs under `noBackupFilesDir`.

## Measured (2026-12-16, Go 1.27.5, NDK r27c, emulator arm64 API 36)

- `tailscale.com v1.106.6` (latest available; the cached main tree said
  1.107.0 but that tag is not published).
- Final `gomobile bind -target=android/arm,android/arm64,android/amd64
  -androidapi 26`: `tsnetshim-all.aar` = 46,812,182 bytes (46.8 MB).
- Native APK cost, uncompressed: arm64 43,230,000; armeabi-v7a 41,085,160;
  x86_64 44,881,000 bytes. Debug APK with all three = 149,192,515 bytes.
- Live join to a Tailscale SaaS tailnet: `Running [100.100.142.10 ...]`.
  Join time observed 2.9 s to 12.3 s across runs (emulator load varies).
- Process PSS: 45,589 KB before start, 77,111 KB after join and probe
  (delta about 30.8 MB for the Go node).
- TCP probe through the tailnet to the desktop dashboard at
  `100.74.182.24:48219` succeeded.
- Restart after `Stop` with an empty auth key: `Running`, from stored state.
- Host `go build ./...` and `go vet ./...` pass.
- Not yet measured: battery over one hour (needs a physical device).

## Build

```sh
go install golang.org/x/mobile/cmd/gomobile@latest
go get -tool golang.org/x/mobile/cmd/gobind
export ANDROID_HOME="$HOME/Library/Android/sdk"
export ANDROID_NDK_HOME="$HOME/Library/Android/sdk/android-ndk-r27c"
export JAVA_HOME="/Applications/Android Studio.app/Contents/jbr/Contents/Home"
export PATH="$(go env GOPATH)/bin:$PATH"
gomobile bind -target=android/arm,android/arm64,android/amd64 -androidapi 26 -o tsnetshim-all.aar .
```

Then copy `tsnetshim-all.aar` to
`android-agent/app/libs/tsnetshim.aar`. That copy is committed, following the
existing `jniLibs` precedent, so Android builds need no Go toolchain. AARs in
this directory stay ignored by git.

## Next step

Join a test tailnet with an auth key, call `Start`, dial the dashboard over the
tailnet, and record handshake time, memory, battery and APK growth before
wiring it into the app.
