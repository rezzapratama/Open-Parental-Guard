# Handoff: M9 detection (keyword + image merge)

## Status

Merged in #26 (`490fef6`). Connected and smoke-tested on the emulator. Model choice: Marqo NSFW 384
(`marqo-nsfw-384.tflite`, Apache-2.0, 22.6 MB, SHA-256
`16f4ff3d07f23b9f8a335e0dc813d329a63b4ff3c9b3e255fae4afc15be0620b`).
LiteRT 1.4.2 is the Android runtime; newer releases need a newer Kotlin than
this project's 2.0.21.

Parent's decisions: NSFW first, then violence and self-harm.

Evaluation on 592 NSFW images and 78 safe images (cats and mountains):
AUC 0.998; at threshold 0.40 recall 98.1%, false positive 0%, precision
1.000. Class 0 is NSFW (96.6% of NSFW images scored it highest). The safe set
is narrow, so the false-positive rate on people, swimwear, art or medical
images is still unknown. The evaluation dataset was deleted afterward.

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
- `ImageClassifier`: reads the asset, refuses a hash mismatch, runs LiteRT
  with 2 threads, preprocesses to 384x384 RGB CHW / 255, and returns the
  softmax NSFW score (class 0). The Apache-2.0 text ships beside the model.

## Verified

- `opg-core`: 10 detect tests pass; clippy clean; the new file passes rustfmt.
- Android: `ModelAssetTest` passes on the JVM (known SHA-256 values, exact
  lowercase match only).
- Android: `testDebugUnitTest`, `assembleDebug` and `assembleDebugAndroidTest`
  pass; `ImageClassifierTest` passes on the emulator (neutral image scores
  below 0.5).

## Limits

- The classifier is an isolated building block: nothing calls it yet from
  capture or sync. Camera, screen capture, and OS indicators need a device.
- Thresholds in `opg-core` are still defaults (review 0.5, flag 0.8). For this
  model the measured sweet spot is about 0.40; map it when wiring the score.
- The safe evaluation set was narrow and the NSFW dataset license was unclear.
- Tailscale ACL is documented in `docs/tailscale-acl.md`; applying it needs
  an admin.

## Next

1. Wire `ImageClassifier` into a capture path and feed `nsfwScore` to
   `classify_images` and `merge_detections`.
2. Test false positives on a broader safe set (people, swimwear, art,
   medical) and tune the threshold.
3. Measure battery and latency on a physical device.
