<p align="center"><img src="https://raw.githubusercontent.com/Sifr-Dev/verdant/main/.github/banner.svg" alt="Verdant" width="72" height="72"></p>

# Verdant

**Plant disease identification from leaf photographs, behind a native window.**

<p>
  <img alt="Rust 2021" src="https://img.shields.io/badge/RUST-2021-dea584?style=for-the-badge&logo=rust&logoColor=white&labelColor=05070a">
  <img alt="GPUI 0.2" src="https://img.shields.io/badge/GPUI-0.2-40e080?style=for-the-badge&labelColor=05070a">
  <img alt="TensorFlow 2.21" src="https://img.shields.io/badge/TENSORFLOW-2.21-FF6F00?style=for-the-badge&logo=tensorflow&logoColor=white&labelColor=05070a">
  <img alt="Tests: 13 cargo + 12 pytest" src="https://img.shields.io/badge/TESTS-13_CARGO_%2B_12_PYTEST-39c5cf?style=for-the-badge&labelColor=05070a">
  <img alt="License MIT" src="https://img.shields.io/badge/LICENSE-MIT-2ea043?style=for-the-badge&labelColor=05070a">
  <img alt="CI" src="https://github.com/Sifr-Dev/Verdant/actions/workflows/ci.yml/badge.svg">
</p>

[English](README.md) | [العربية](README.ar.md)

Verdant opens a leaf photo, classifies it with a VGG16 model, and shows ranked
probabilities next to treatment guidance with citations. The window is native
Rust, built with GPUI. The model runs in a separate Python process, so the
window never loads TensorFlow and never freezes on inference.

It is a study of how to put a vision model behind a native desktop interface.
It is not a product, a diagnosis, or an agronomic service.

![Verdant classifying a potato leaf as late blight](assets/screenshot.png)

## What it is

The window is a single GPUI view: a header with the worker state and the file
picker, the image on the left, the ranked analysis on the right, and a
guidance card below. Opening an image sends its path to a long-lived Python
worker over a JSON-lines pipe. The worker decodes, resizes to 224x224, applies
the VGG16 preprocessing used in training, runs the model and returns the top
three class ids with probabilities and phase timings. The interface measures
the round trip and displays it. A file dialog or a command line argument
selects the image; the preview is decoded on a background thread.

The classifier recognises 15 classes across pepper, potato and tomato. It
reaches 95.5% accuracy on 3,095 held-out PlantVillage images, which are
lab-style single leaves on plain backgrounds. The companion database,
`artifacts/diseases.db`, maps every class id to symptoms, spread, management
steps, treatment options, notes for Egypt and institutional sources. The
interface reads it directly, so guidance is identical for any backend that
produces the same class ids.

It is for Rust developers studying native interfaces over local models,
for people evaluating GPUI as an application framework, and for anyone who
wants an offline example of a model process behind a desktop window.

## Is it production ready?

No. It is a finished study with a small, tested surface.

What is finished and verified:

- The window, the worker lifecycle, the JSON protocol, the guidance lookup and
  the model boundary.
- 13 Rust tests, 12 pytest tests, clippy with warnings denied, and the
  held-out evaluation recorded in `artifacts/test_report.json`.
- Measured latency on this machine, with the method and the range in
  [docs/benchmarks.md](docs/benchmarks.md).

What is not production ready:

- Field accuracy. The dataset is PlantVillage; field photographs are outside
  the measured distribution.
- Packaging. There is no installer. The binary expects a Python 3.12 virtual
  environment next to the repository, and the model is a committed 57 MB file.
- Safety. The worker is an unsandboxed child process that reads any path it is
  given. The model has no "unknown" class and its confidence is not
  calibrated.
- Support. No updates, telemetry, crash reporting or service level.

Read [docs/limits.md](docs/limits.md) before using it for anything that
matters.

## Quick start

From a clone of this repository, on Linux with a Wayland session:

```sh
uv venv --python 3.12 .venv
uv pip install --python .venv/bin/python -r ml/requirements-inference.txt
cargo build --release
./target/release/verdant assets/samples/potato-late-blight.jpg
```

The first two commands build the Python environment. `uv` supplies Python
3.12 if the system does not have it. The inference requirements are TensorFlow
2.21.0, Pillow and NumPy; `ml/requirements.txt` adds the training packages
(scikit-learn, Matplotlib and the CUDA wheels). The virtual environment is
about 2.1 GB because of TensorFlow.

The model file is already in the repository: `artifacts/model.keras`, 57 MB,
next to `class_names.json`, `metadata.json` and `diseases.db`. Nothing is
downloaded at runtime. The binary starts the worker itself:

```text
.venv/bin/python ml/inference_worker.py --model artifacts/model.keras
```

`VERDANT_PYTHON` overrides the interpreter and `VERDANT_HOME` overrides the
project root. Run without an argument to start with an empty window and pick a
file with `Open image...`. Valid formats are JPEG, PNG, WebP and BMP.

Linux build prerequisites: Rust 1.85 or newer, `pkg-config`, the Wayland and
X11 development packages (`libwayland-dev`, `libxkbcommon-dev`, `libx11-dev`,
`libxcursor-dev`, `libxi-dev`, `libxrandr-dev` on Debian and Ubuntu),
fontconfig and freetype development files, and a Vulkan driver for the window.
A software Vulkan driver (Mesa lavapipe) is enough.

## Real output

This is the self-test mode of the release binary, which opens the window,
classifies `assets/samples/potato-late-blight.jpg` and prints the result before
exiting:

```text
selftest {"status":"ok","classes":15,"device":"cpu","round_trip_ms":120.739688,"model_total_ms":115.63927499810234,"decode_ms":2.5331090146210045,"preprocess_ms":0.6511689862236381,"forward_ms":112.40312000154518,"predictions":[{"class":"Potato___Late_blight","label":"Potato: Late blight","probability":0.9999998807907104},{"class":"Tomato_Late_blight","label":"Tomato: Late blight","probability":1.263277482621561e-7},{"class":"Tomato_Early_blight","label":"Tomato: Early blight","probability":1.6843816272316126e-11}]}
```

The same request over the worker protocol:

```json
{"id": 2, "type": "result", "path": "/home/sifr/Workspaces/sifr/repos/Verdant/assets/samples/potato-late-blight.jpg", "original_size": {"width": 256, "height": 256}, "predictions": [{"index": 3, "class": "Potato___Late_blight", "probability": 0.9999998807907104}, {"index": 7, "class": "Tomato_Late_blight", "probability": 1.263277482621561e-07}, {"index": 6, "class": "Tomato_Early_blight", "probability": 1.6843816272316126e-11}], "timings": {"decode_ms": 13.692526990780607, "preprocess_ms": 2.5069979892577976, "forward_ms": 137.04494200646877, "total_ms": 154.79279099963605}, "id": 2}
```

![Treatment guidance for late blight with cited sources](assets/screenshot_guidance.png)

## How it works

| Path | Responsibility |
|---|---|
| `src/main.rs` | GPUI application, window, bundled font |
| `src/app.rs` | the view, polling, file dialog, guidance rendering |
| `src/backend.rs` | `ModelBackend` trait, events, labels, error codes |
| `src/worker.rs` | subprocess backend, JSON-lines protocol, lifecycle |
| `src/guidance.rs` | read-only SQLite lookups by class id |
| `ml/inference_worker.py` | TensorFlow predictor, timings, error responses |
| `ml/preprocess.py` | resize and preprocessing shared by training and inference |
| `ml/train.py` | two-stage VGG16 fine-tuning and the test report |
| `ml/build_diseases_db.py` | builds `artifacts/diseases.db` from `ml/disease_info.json` |
| `artifacts/` | model, class order, metadata, reports, guidance database |
| `docs/` | architecture, verification, benchmarks, limits |

The backend contract is three methods: queue an image, poll events, shut down.
The bundled implementation owns a Python child process and a reader thread on
its stdout. A second implementation can use ONNX Runtime, a worker pool or a
remote service without touching the window; [docs/architecture.md](docs/architecture.md)
states what it must provide.

The four deep documents are also available in Arabic under [docs/ar/](docs/ar/).

## Verification

```sh
cargo test --locked --all-targets
cargo clippy --locked --all-targets -- -D warnings
.venv/bin/python -m pytest ml/tests -q
```

```text
cargo test: 11 unit tests and 2 integration tests passed
pytest:     12 passed in 25.67s
clippy:     no warnings
```

The integration tests start the real worker and model. The held-out result is
95.54% accuracy, macro F1 0.9501 and weighted F1 0.9558 on 3,095 images. That
number comes from one evaluation recorded in `artifacts/test_report.json`;
[docs/verification.md](docs/verification.md) describes the split, the training
and the limit of the claim.

## Benchmarks

On this machine (Ryzen 7 7435HS, TensorFlow 2.21 on CPU, no CUDA runtime),
20 requests per run through the same backend the window uses:

| Measure | Result |
|---|---|
| Model total, p50 | 98.2 to 107.3 ms |
| Forward pass, p50 | 97.0 to 105.9 ms |
| Interface round trip, p50 | 99.7 to 108.5 ms |
| Cold first request | 122.6 to 139.4 ms |
| Worker start to ready | 2.00 to 2.07 s |
| Window round trip, three runs | 120.7 to 131.3 ms |

The window adds about one 16 ms polling period. A run made while other builds
shared the host reached a p50 of 198.8 ms; CPU contention moves the number by
a factor of two. The commands, the full tables and the phase split are in
[docs/benchmarks.md](docs/benchmarks.md).

<p align="center"><picture><source media="(prefers-color-scheme: light)" srcset="assets/brand/lockup-horizontal-light.svg"><img src="assets/brand/lockup-horizontal-dark.svg" alt="Sifr" width="240"></picture><br><sub><a href="https://sifr.is-a.dev/p/verdant/">Verdant</a> · part of <a href="https://sifr.is-a.dev">Sifr</a></sub></p>

## License

MIT. See [LICENSE](LICENSE).

Copyright (c) 2026 Mohamed Salahi.

The bundled Inter font is covered by `assets/fonts/LICENSE-Inter.txt`. The
sample leaf and the training data come from PlantVillage (Mohanty, Hughes and
Salathé, 2016); `assets/samples/potato-late-blight.jpg` is included as a test
input.
