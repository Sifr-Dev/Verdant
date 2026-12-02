# Verification

[English](verification.md) | [العربية](ar/verification.md)

Two test suites cover the code: Rust tests for the backend contract, protocol
and guidance, and pytest for the Python worker and data pipeline. The model
accuracy comes from a held-out split recorded in `artifacts/test_report.json`.

## Commands

Run from the repository root, with the virtual environment built as described
in the README:

```sh
cargo test --locked --all-targets
cargo clippy --locked --all-targets -- -D warnings
.venv/bin/python -m pytest ml/tests -q
```

## Rust

`cargo test --all-targets` runs 11 unit tests and 2 integration tests.

```text
running 11 tests
test backend::tests::labels_read_like_sentences ... ok
test backend::tests::wire_codes_map_to_error_classes ... ok
test backend::tests::model_info_resolves_class_indices ... ok
test worker::tests::parses_error_without_id ... ok
test worker::tests::poll_reports_a_dead_backend_only_once ... ok
test worker::tests::parses_result_with_ranked_predictions_and_timings ... ok
test worker::tests::parses_ready_message ... ok
test worker::tests::rejects_unknown_and_malformed_messages ... ok
test guidance::tests::unknown_class_has_no_guidance ... ok
test guidance::tests::guidance_carries_ordered_steps_and_sources ... ok
test guidance::tests::every_bundled_class_has_guidance ... ok

test result: ok. 11 passed; 0 failed
```

The unit tests cover label derivation, wire error mapping, protocol parsing,
the once-only exit report, and every one of the 15 class ids resolving to
guidance with at least one source.

The integration tests start the real Python worker and load the real model:

```text
running 2 tests
test worker_reports_missing_file_as_structured_error ... ok
test worker_handshake_and_prediction ... ok

test result: ok. 2 passed; 0 failed; finished in 5.01s
```

`worker_handshake_and_prediction` checks the ready handshake, the 15 class
ids, a real prediction on `assets/samples/potato-late-blight.jpg`, ordering,
probability range, the reported timings and the guidance lookup for the
predicted class. The missing-file test checks that a bad path becomes a
structured `file_not_found` error rather than a crash.

`cargo clippy --all-targets -- -D warnings` finishes with no warnings from
this crate.

## Python

```text
$ .venv/bin/python -m pytest ml/tests -q
............                                                             [100%]
12 passed in 25.67s
```

The suite covers dataset preparation, duplicate detection, split manifests,
the worker protocol, ping, ranked probabilities, timings, missing files,
paths with spaces and non-ASCII characters, malformed requests, unknown types
and shutdown. The worker tests use the committed sample image, so they run
without the dataset.

## The accuracy claim

`artifacts/test_report.json` records 95.54% accuracy over 3,095 held-out
images:

| Metric | Value |
|---|---|
| Accuracy | 0.9554119547657512 |
| Macro F1 | 0.950138860675358 |
| Weighted F1 | 0.9558073383102005 |
| Test images | 3,095 |
| Classes | 15 |

How the number was produced, from `ml/prepare_data.py`, `ml/train.py` and
`artifacts/metadata.json`:

1. PlantVillage images for pepper, potato and tomato only: 20,624 images in 15
   classes. Exact duplicates were removed before splitting.
2. A stratified 70/15/15 split with seed 42: 14,434 train, 3,095 validation,
   3,095 test.
3. VGG16 with ImageNet weights and no top, a global average pooling head, 10
   epochs with the backbone frozen, then 6 epochs with `block5` unfrozen.
   Batch 32, balanced class weights, mixed float16, horizontal flip, small
   rotation and zoom for training only.
4. Evaluation of the final model on the test split once, written to
   `artifacts/test_report.json`. `artifacts/confusion_matrix.png` is the same
   run's confusion matrix, and `artifacts/metadata.json` records the
   environment and hyperparameters.

The dataset is not committed. The report, the confusion matrix, the class
order and the metadata are the record of the run; the split cannot be replayed
without downloading PlantVillage and rebuilding the manifest.

## An independent point check

The bundled sample is a PlantVillage image labelled `Potato___Late_blight`.
It is not part of the committed split or the training manifest. Running the
worker on it returns:

```json
{"predictions": [
  {"index": 3, "class": "Potato___Late_blight", "probability": 0.9999998807907104},
  {"index": 7, "class": "Tomato_Late_blight", "probability": 1.263277482621561e-07},
  {"index": 6, "class": "Tomato_Early_blight", "probability": 1.6843816272316126e-11}
]}
```

This is one correct classification, not an accuracy measurement. It confirms
that the committed model, the preprocessing path and the class order agree on
an image the model was not trained on.

## Interface self test

The binary has a verification mode that opens the real GPUI window, waits for
the worker, classifies one image and prints the result as JSON:

```sh
WAYLAND_DISPLAY=wayland-1 \
VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json \
VERDANT_SELFTEST=1 ./target/release/verdant assets/samples/potato-late-blight.jpg
```

```json
selftest {"status":"ok","classes":15,"device":"cpu","round_trip_ms":120.739688,"model_total_ms":115.63927499810234,"decode_ms":2.5331090146210045,"preprocess_ms":0.6511689862236381,"forward_ms":112.40312000154518,"predictions":[{"class":"Potato___Late_blight","label":"Potato: Late blight","probability":0.9999998807907104},{"class":"Tomato_Late_blight","label":"Tomato: Late blight","probability":1.263277482621561e-7},{"class":"Tomato_Early_blight","label":"Tomato: Early blight","probability":1.6843816272316126e-11}]}
```

The numbers are in [benchmarks.md](benchmarks.md). The mode is used to verify
the window on a headless Wayland compositor; it exits after one result.

## Continuous integration

`.github/workflows/ci.yml` runs two jobs. The Rust job builds all targets,
runs clippy with warnings as errors, runs the unit tests, and requires the
worker integration test to either start the real worker or state in the log
that the virtual environment or model is missing. The ML job installs Pillow,
NumPy and pytest only and runs the data preparation tests; TensorFlow is not
installed there, so the worker tests are not part of CI.
