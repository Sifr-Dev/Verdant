# Architecture

[English](architecture.md) | [العربية](ar/architecture.md)

Verdant is a GPUI window that owns a model backend. The bundled backend is a
long-lived Python process running TensorFlow; the window never loads a model
and never blocks on inference. Treatment guidance lives in a SQLite database
that the Rust side reads directly.

```text
┌───────────────────────────┐        JSON lines        ┌──────────────────────────┐
│ GPUI window (Rust)        │  stdin ───────────────▶  │ inference_worker.py      │
│ src/app.rs                │  stdout ◀───────────────  │ TensorFlow, model.keras  │
│                           │                          └──────────────────────────┘
│ backend trait             │
│ Box<dyn ModelBackend>     │        read-only
│                           │  ────────────────▶  artifacts/diseases.db
└───────────────────────────┘
```

## The window

`src/app.rs` is a single GPUI view. It has three regions: a hero header with
the worker state and the file picker, a two column body with the image and the
ranked analysis, and a guidance card below them. A status bar shows the last
action and the model's input size, device and class count.

The view owns `Box<dyn ModelBackend>` and a `GuidanceDb`. It starts a polling
task that wakes every 16 ms, drains backend events and repaints only when
state changed. The 16 ms period bounds the delay between a worker reply and
the painted result to one frame; measured overhead is in
[benchmarks.md](benchmarks.md).

The file dialog and image decoding run on the GPUI background executor. The
dialog uses `rfd` with the XDG desktop portal on Linux. The preview is decoded
to RGBA and uploaded as a GPUI `RenderImage`; a 256x256 JPEG is small enough
that this is not a visible cost.

## The model boundary

`src/backend.rs` defines the contract the window depends on:

```rust
pub trait ModelBackend {
    fn predict(&mut self, path: &Path) -> Result<u64, BackendFailure>;
    fn poll(&mut self) -> Option<BackendEvent>;
    fn shutdown(&mut self);
}
```

`predict` queues one image and returns a request id. `poll` returns
immediately with the next event or `None`. The events are:

- `Ready(ModelInfo)`: the model is loaded. `ModelInfo` carries the model name,
  class ids in output order, input size, preprocessing description and visible
  accelerator devices.
- `Predictions { id, path, width, height, predictions, timings }`: the answer
  to one request. Predictions carry an output index, a class id and a
  probability. `timings` separates decode, preprocessing, forward pass and
  total time inside the backend.
- `Error { id, failure }`: a failure with an `ErrorCode` and a detail string.
  `id` is `Some` when the failure answers a specific request.
- `Exited`: the backend stopped and will not answer again.

The interface is responsible for labels and for guidance. That keeps the
backend contract narrow: a backend reports the class ids its model produces,
and every backend is presented with the same type, the same confidence gauge
and the same guidance lookup. A backend that cannot report phase timings
returns zeroed `Timings`; the window only displays the round trip it measures
itself.

## The bundled backend

`src/worker.rs` implements `ModelBackend` with a child process. On startup it
runs:

```text
.venv/bin/python ml/inference_worker.py --model artifacts/model.keras
```

The interpreter and project root are resolved from `VERDANT_PYTHON` and
`VERDANT_HOME`, then from the working directory, then from the executable's
location. The worker resolves its own defaults for the class mapping and
metadata, both under `artifacts/`.

Three pipes are created. stdin carries requests, stdout carries the protocol
and nothing else, and stderr carries TensorFlow and Python diagnostics, which
are forwarded to the terminal with a `[worker]` prefix. A dedicated reader
thread parses stdout lines and sends events over an `mpsc` channel, so the
window's poll call is a non-blocking `try_recv`.

`shutdown` sends a `shutdown` request, closes stdin and waits up to two
seconds before killing the process. It is called from `Drop` as well, so
closing the window does not leave a Python process behind.

## Protocol

One JSON object per line in each direction. This is the complete protocol
version 0. The window and the worker ship together; there is no negotiation.

Request:

```json
{"id": 2, "type": "predict", "path": "/home/sifr/leaf.jpg", "top_k": 3}
```

Startup message:

```json
{"type": "ready", "model": "model.keras",
 "classes": ["Pepper__bell___Bacterial_spot", "Potato___Late_blight"],
 "input_size": [224, 224],
 "preprocessing": "PIL resize (bilinear) to 224x224, then keras.applications.vgg16.preprocess_input",
 "gpus": []}
```

Result, abridged from a real run on `assets/samples/potato-late-blight.jpg`:

```json
{"id": 2, "type": "result",
 "path": "/home/sifr/Workspaces/sifr/repos/Verdant/assets/samples/potato-late-blight.jpg",
 "original_size": {"width": 256, "height": 256},
 "predictions": [
   {"index": 3, "class": "Potato___Late_blight", "probability": 0.9999998807907104},
   {"index": 7, "class": "Tomato_Late_blight", "probability": 1.263277482621561e-07}
 ],
 "timings": {"decode_ms": 6.46, "preprocess_ms": 1.81, "forward_ms": 142.59, "total_ms": 152.75}}
```

Error:

```json
{"id": 3, "type": "error", "code": "file_not_found", "message": "no such file: /missing.jpg"}
```

Liveness and shutdown:

```json
{"id": 1, "type": "ping"}
{"id": 1, "type": "pong"}
{"id": 9, "type": "shutdown"}
{"id": 9, "type": "bye"}
```

Error codes:

| Code | Meaning |
|---|---|
| `startup_failed` | the model, class mapping or metadata could not be loaded |
| `file_not_found` | the image path does not exist |
| `invalid_image` | the file exists but Pillow cannot decode it |
| `inference_failed` | the model raised during prediction |
| `bad_request` | the request is not a JSON object, has no type, or has a bad field |
| `unknown_type` | the request type is not one of `ping`, `predict`, `shutdown` |

The worker answers every request with exactly one line. A malformed line
produces a `bad_request` error rather than a crash.

## Guidance

`artifacts/diseases.db` is built from `ml/disease_info.json` by
`ml/build_diseases_db.py` and committed. It has three tables: `diseases` keyed
by class id, `steps` for ordered management and treatment actions, and
`sources` for citations.

`src/guidance.rs` opens the database read-only and performs one indexed
lookup per predicted class when a result arrives. The lookup stays on the UI
thread because it is three primary-key queries against a 100 KB file. Keeping
it in Rust means a second backend does not need to know about SQLite, and the
guidance cannot drift between backends.

A backend whose classes are not in this database still works: the window shows
predictions and omits the guidance card.

## Threading and lifetime

| Thread | Work |
|---|---|
| GPUI main thread | input, rendering, backend polling, SQLite lookups |
| worker stdout reader | one thread per worker, parses lines into events |
| worker stderr reader | one thread per worker, logs diagnostics |
| GPUI background executor | file dialog, image decode |

There is one request in flight at a time. The window records the request id and
the `Instant` when the request was sent; a result with a different id is
ignored, which prevents an old answer from overwriting a newer image. A request
that has not answered after 180 seconds is marked failed.

The backend is owned by the view and shut down when the view is dropped. The
polling task holds a weak handle to the view, so it exits when the window
closes.

## A second backend

The window needs no changes to accept another implementation. A second backend
must:

1. Load or connect to a model that produces the same class ids, or a different
   set of class ids. The interface takes the class list from `ModelInfo`.
2. Implement the three trait methods without blocking the UI thread. A
   subprocess, a worker pool or an in-process runtime with its own thread all
   fit the contract.
3. Emit `Ready` once, then one `Predictions` or `Error` per request id, then
   `Exited` when it stops.
4. Report timings in milliseconds. Zeroes are accepted and only suppress the
   phase breakdown in logs.

Concretely, an ONNX Runtime backend would need the `ort` crate, the model
exported from `artifacts/model.keras` to ONNX, and preprocessing that matches
`ml/preprocess.py` byte for byte. That parity has to be checked against the
TensorFlow backend on the same images before its output can be trusted. The
repository does not ship that backend, and nothing in the window assumes it
will.
