# Handoff: M9 detection (keyword + image merge)

## Status

Core side done. The image model runtime is not connected yet: it waits for a
model file, its license, and a device to validate accuracy.

Parent's decisions: NSFW first, then violence and self-harm. Runtime
recommendation is TFLite/LiteRT in the Android shim.

## What landed

- `opg-core::detect::merge_detections`: one event per category from keyword
  matches plus image findings. A matching keyword raises the verdict to
  `Flag`; clear categories with no keyword are dropped; duplicate and blank
  keywords are ignored; category order is stable.
- `KeywordMatch` (word plus category, mapped by policy) and
  `DetectionEvent` (category, verdict, optional image score, keywords) with
  `has_keyword` / `has_image`.
- `ModelAsset` in the Android agent: SHA-256 of a model file, checked against
  the recorded lowercase hash before the model is loaded.

## Verified

- `opg-core`: 10 detect tests pass; clippy clean; the new file passes rustfmt.
- Android: `ModelAssetTest` passes on the JVM (known SHA-256 values, exact
  lowercase match only).

## Limits

- No model file, no TFLite dependency, no classifier yet. No image is
  processed.
- Camera, screen capture, and OS indicators need a device.
- Thresholds are defaults (review 0.5, flag 0.8); they must be tuned on a
  labeled image set before the categories mean anything.
- Tailscale ACL is documented in `docs/tailscale-acl.md`; applying it needs
  an admin.

## Next

1. Parent provides or approves an NSFW model plus license.
2. Load it in the shim after `ModelAsset.matches`, then feed scores to
   `classify_images` and `merge_detections`.
3. Tune thresholds on a device with a labeled set.
