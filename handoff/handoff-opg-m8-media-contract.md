# Handoff: M8 media contract (camera, microphone, screen)

## Status

Backend contract done in Rust. Android capture, OS indicators, and every
real camera/mic/screen path still need a device.

Decision from the parent: camera photos, short microphone recordings, and
screen capture are all in the first release.

## What landed

`opg-core::media`:

- `MediaKind` (Camera, Microphone, Screen) with an allowlist of MIME types
  per kind.
- `MediaRequest { id, kind, max_bytes, max_duration_ms, snapshot_only }`
  and `validate`: safe id, size and duration inside the policy for that
  kind, no duration for a camera photo.
- `MediaLimits::for_kind`: camera 8 MB, microphone 4 MB / 60 s, screen
  8 MB / 30 s.
- `MediaCapture { request_id, kind, mime, captured_at_ms, data }` and
  `validate(&request)`: matching request and kind, allowed MIME, non-empty,
  within the requested size.
- `MediaChunk` with a binary wire format (`OPGM`, version, seq, last flag,
  id, raw data), `chunk_data` (256 KB pieces), and `MediaAssembler`
  (ordered, bounded, refuses overflow before buffering it).
- Nothing stores media: the module only validates, splits, and reassembles.

`opg-net::media`:

- `send_chunks` puts one chunk in one existing TCP frame.
- `recv_media` reads frames until the last chunk and returns the assembled
  bytes within the request limit.

## Verified

- `opg-core`: 9 media tests pass; clippy clean.
- `opg-net`: 2 media tests pass over a real TCP pair; clippy clean.

## Limits

- No Android capture code: CameraX, AudioRecord, and MediaProjection wait
  for a device. The OS privacy indicators cannot be tested here either.
- No dashboard controls yet; a request UI is only useful once capture can
  answer it.
- Streaming is chunked over the LAN/Tailscale transport; no WebRTC path.
