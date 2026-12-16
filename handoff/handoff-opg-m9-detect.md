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
1.000. Class 0 is NSFW (96.6% of NSFW images scored it highest). The evaluation
dataset was deleted afterward.

A broader safe set followed: 224 images from Wikimedia Commons (portraits,
swimwear, breastfeeding, paintings, radiography, children playing). Scores
stay low for most categories, but breastfeeding overlaps the NSFW range
(median 0.384, max 0.703). At 0.40 the overall false-positive rate is 8.5%
(breastfeeding 45.5%, swimwear 6.5%, children 5.6%, others 0%); at 0.50 it is
4.0%; at 0.35 it is 15.2%. Recall on the NSFW set is 98.1% at 0.40 and 96.6%
at 0.50. No threshold separates the two sets perfectly. Recommendation: 0.40
for review (notify the parent) and 0.55-0.60 for flag.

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
- Thresholds in `opg-core` are still defaults (review 0.5, flag 0.8). Measurements
  suggest review 0.40 and flag 0.55-0.60; map them when wiring the score.
- The NSFW dataset license was unclear, and the safe set came from a few
  Wikimedia categories, not from real family photos.
- Tailscale ACL is documented in `docs/tailscale-acl.md`; applying it needs
  an admin.

## Next

1. Wire `ImageClassifier` into a capture path and feed `nsfwScore` to
   `classify_images` and `merge_detections`.
2. Measure battery and latency on a physical device.
