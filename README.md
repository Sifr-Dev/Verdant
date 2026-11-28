<div align="center">

<img src="assets/banner.svg" alt="Verdant — leaf disease classifier" width="100%">

# Verdant

**A native desktop app that identifies plant diseases from leaf images and shows cited treatment guidance.**

<p>
  <img alt="Rust 2021" src="https://img.shields.io/badge/RUST-2021-dea584?style=for-the-badge&logo=rust&logoColor=white&labelColor=05070a">
  <img alt="TensorFlow 2.21" src="https://img.shields.io/badge/TENSORFLOW-2.21-FF6F00?style=for-the-badge&logo=tensorflow&logoColor=white&labelColor=05070a">
  <img alt="Tests: 7 cargo + 9 pytest" src="https://img.shields.io/badge/TESTS-7_CARGO_%2B_9_PYTEST-39c5cf?style=for-the-badge&labelColor=05070a">
  <img alt="License MIT" src="https://img.shields.io/badge/LICENSE-MIT-2ea043?style=for-the-badge&labelColor=05070a">
  <img alt="CI" src="https://github.com/Sifr-Dev/Verdant/actions/workflows/ci.yml/badge.svg">
</p>

</div>

> Verdant (formerly `GreenLens`) keeps the UI and the model in different
> processes: egui on one side, a long-lived TensorFlow worker on the other,
> talking one JSON object per line.

## What it is

Verdant is a Rust desktop application (egui/eframe, OpenGL) that opens a leaf
image, sends it to a local Python inference process, and displays ranked class
probabilities with inference time and live worker state. Every prediction is
joined to a committed SQLite database of disease guidance with institutional
sources. There is no browser and no web server.

The crate, binary and data paths keep their original name, `greenlens`. The
product name is Verdant, the repository is `Sifr-Dev/Verdant` (the former
`GreenLens` URL redirects), and the window title reads Verdant.

![Verdant classifying a potato leaf as late blight](assets/screenshot.png)

## Current capabilities

- **Native window, no browser** — eframe/egui with an OpenGL backend
  (`src/app.rs`, `src/main.rs`).
- **Long-lived worker process** — JSON-lines over stdin/stdout; model loading and
  inference never block the UI thread, and a crashed or silent worker is
  reported in the window rather than killing the app (`src/worker.rs`;
  `worker_integration.rs`).
- **Ranked predictions** — confidence gauge, candidate list, inference time and
  worker state (`starting`, `ready`, `failed`) (`src/app.rs`).
- **Disease guidance** — SQLite `diseases`, `steps` and `sources` tables keyed by
  class id, with clickable citations; rebuilt from `ml/disease_info.json` by
  `ml/build_diseases_db.py` (`artifacts/diseases.db`).
- **Image input** — native file dialog or a path argument:
  `greenlens path/to/leaf.jpg` (`src/main.rs`).
- **15-class VGG16 classifier** — ImageNet backbone, global average pooling head,
  two-stage fine-tuning; committed model, class order and metadata
  (`artifacts/model.keras`, `artifacts/class_names.json`,
  `artifacts/metadata.json`).
- **Held-out evaluation** — 3,095 test images: 95.5% accuracy, macro F1 0.950,
  weighted F1 0.956, with per-class precision/recall and a confusion matrix
  (`artifacts/test_report.json`, `artifacts/confusion_matrix.png`).
- **Preprocessing parity** — one module defines resize and `preprocess_input` for
  training and inference (`ml/preprocess.py`).
- **7 Cargo tests** — 5 unit tests for the wire protocol and worker lifecycle,
  2 integration tests that start the real worker and model.
- **9 pytest tests** (3 more skip without the dataset) covering the image
  pipeline, duplicate detection, split manifests and the worker protocol.
- **Nix flake** for the Rust toolchain, GUI libraries and Python 3.12
  (`flake.nix`).
- **CI with honest skips** — the Rust job requires the worker integration test to
  either run the worker or report exactly why it skipped
  (`.github/workflows/ci.yml`).

## Quick start

```sh
git clone https://github.com/Sifr-Dev/Verdant.git
cd GreenLens
python3.12 -m venv .venv
.venv/bin/pip install -r ml/requirements.txt
cargo build --release
./target/release/greenlens            # pick an image in the window
./target/release/greenlens leaf.jpg   # or open one right away
```

The binary expects `.venv/bin/python` (`.venv\Scripts\python.exe` on Windows)
and the `ml/` and `artifacts/` directories in the working directory.
`GREENLENS_HOME` points it at a different root and `GREENLENS_PYTHON` overrides
the interpreter.

Linux build prerequisites: a recent stable Rust toolchain, the egui system
libraries (`libxkbcommon`, `libwayland`, `libx11`, `libxcursor`, `libxi`,
`libxrandr`, `mesa`; names vary by distribution) and an OpenGL 3.3 driver.
Windows needs only the MSVC Rust toolchain; TensorFlow's native Windows wheel is
CPU-only, so GPU inference there requires WSL2.

## Verification

```sh
cargo test --locked --all-targets
.venv/bin/python -m pytest ml/tests -q
cargo clippy --locked --all-targets -- -D warnings
```

Observed on this machine (2026-11-28; Rust 1.100.0, Python 3.12.15, TensorFlow
2.21.0, AMD Ryzen 7 7435HS, Linux 7.3.4):

```text
cargo test --all-targets
  5 unit tests passed
  2 integration tests passed (real worker + model, 3.2 s)

pytest ml/tests -q
  9 passed, 3 skipped in 24.37 s
  skip reason: "dataset not present" (PlantVillage images are not committed)
```

CI runs a Rust job (build, clippy, unit tests, worker integration with explicit
skip reporting) and an ML job that installs only Pillow, NumPy and pytest and
runs `ml/tests/test_prepare.py`. TensorFlow is deliberately not installed in
that job: worker tests need a dataset and model artifact the runner does not
have, and the workflow says so instead of reporting a hollow pass.

## Architecture

| Path | Responsibility |
|---|---|
| `src/main.rs` | Window setup and optional image argument |
| `src/app.rs` | egui UI, analysis state, guidance panel |
| `src/worker.rs` | Worker subprocess, JSON-lines protocol, lifecycle and errors |
| `ml/inference_worker.py` | Long-lived predictor, guidance lookup, error codes |
| `ml/preprocess.py` | Shared resize and `preprocess_input` |
| `ml/prepare_data.py` | Deduplication, stratified split manifest |
| `ml/train.py` | Two-stage VGG16 fine-tuning |
| `ml/build_diseases_db.py` | Builds `artifacts/diseases.db` |
| `artifacts/` | Model, class order, metadata, reports, guidance database |
| `tests/worker_integration.rs` | Drives the real worker and model |
| `ml/tests/` | Image pipeline, split and protocol tests |

## Benchmarks

### Model accuracy

Held-out test split from `artifacts/test_report.json` — 3,095 images, 15 classes,
stratified 70/15/15 split with seed 42 (train 14,434 / val 3,095 / test 3,095):

| Metric | Value |
|---|---|
| Accuracy | 0.9554 |
| Macro F1 | 0.9501 |
| Weighted F1 | 0.9558 |

Per-class precision/recall and the confusion matrix are in
`artifacts/test_report.json` and `artifacts/confusion_matrix.png`. Training used
16 epochs (10 frozen-backbone + 6 fine-tuning `block5`), batch 32, balanced class
weights, mixed float16, on a single RTX 4060 (`artifacts/metadata.json`).

**This is a controlled-dataset result.** PlantVillage is lab-style single-leaf
photography with uniform backgrounds; it contains near-duplicate photos beyond
the exact copies that were dropped. The score does not describe field
conditions.

### Inference latency

Worker round trip (JPEG decode, resize, forward pass, top-k, guidance lookup) on
a synthetic 512×512 JPEG, 20 sequential requests after model load.

- **Hardware:** AMD Ryzen 7 7435HS (8C/16T), no GPU visible to TensorFlow in this
  environment, so this is CPU inference.
- **Methodology:** one request per line over the worker's stdin; timer from write
  to the matching response line; model loaded once.
- **Result:** min 101.9 ms, p50 113.4 ms, p90 120.9 ms, max 209.0 ms.

The image is synthetic, not a real leaf; this measures the pipeline cost, not
accuracy. A GPU-visible environment should be faster, but that was not measured
here.

## Limitations

- Trained on PlantVillage only: 15 classes across pepper, potato and tomato.
  Other crops, nutrient deficiencies and pest damage are out of scope and will be
  forced into one of the 15 classes.
- Lab-style images: field photos, complex backgrounds and lighting shifts are not
  represented in training or evaluation.
- Near-duplicate images remain in the dataset beyond exact duplicates, so the
  reported accuracy is optimistic even for PlantVillage-style input.
- Guidance is curated from extension services and Egyptian institutions; it is
  not a substitute for a local agronomist, and pesticide examples must follow the
  locally registered label.
- The dataset is not committed, so the split cannot be reproduced without
  downloading PlantVillage; the committed manifest and reports are the record of
  the run.
- Inference is CPU-bound in environments without a visible GPU; there is no
  batching, quantisation or ONNX path.
- The worker is a subprocess with no sandboxing; it reads the image path it is
  given.
- Packaging is a cargo binary plus a Python virtualenv, not a single-file
  installer.

## Roadmap (NOT IMPLEMENTED)

- A field-image test set and an honest field-condition accuracy report.
- More crops and non-disease classes (deficiency, pest damage, unknown).
- GPU/quantised inference path with measured latency.
- Model versioning and an in-app "model not found" bootstrap.
- A packaged release (AppImage / MSI) that bundles the worker environment.
- Batch analysis of a folder with CSV export.
- Per-prediction confidence calibration.

## License

MIT for the code. See [LICENSE](LICENSE). The bundled Inter font is covered by
`assets/fonts/LICENSE-Inter.txt`; model weights derive from ImageNet-pretrained
VGG16 and are distributed here for this project.
