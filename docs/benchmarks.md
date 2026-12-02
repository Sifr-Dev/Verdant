# Benchmarks

[English](benchmarks.md) | [العربية](ar/benchmarks.md)

All numbers in this file were measured on the machine described below, with
the commands shown. Nothing is estimated from hardware specifications.

## Machine

| | |
|---|---|
| CPU | AMD Ryzen 7 7435HS, 8 cores, 16 threads |
| Memory | 16 GB |
| GPU | NVIDIA GeForce RTX 4060 Laptop, not visible to TensorFlow |
| TensorFlow | 2.21.0, CPU execution |
| Rust | 1.100.0, release profile |
| Display | Wayland, headless sway 1.x with lavapipe for the window checks |

TensorFlow prints `Could not find cuda drivers on your machine, GPU will not be
used` and reports an empty GPU list. The RTX 4060 is present but the Python
environment has no CUDA runtime, so every model number below is CPU
inference.

The host was shared with other builds during part of the session. The table
of runs records that; the variance is in the numbers, not hidden.

## Model latency

Command:

```sh
cargo run --release --example bench -- assets/samples/potato-late-blight.jpg 20
```

The example starts the same `SubprocessBackend` the window uses, waits for the
ready message, sends one cold request, then 20 measured requests and reports
percentiles. The interface round trip is measured in Rust from the write of
the request to the receipt of the matching result, with a 2 ms poll interval.
The model total and forward time are measured inside Python with
`time.perf_counter`.

Three consecutive runs at the end of the session:

| Run | round trip min | p50 | p90 | max | model total p50 | forward p50 |
|---|---|---|---|---|---|---|
| 1 | 89.7 | 99.7 | 102.3 | 104.5 | 98.2 | 97.0 |
| 2 | 97.1 | 107.4 | 112.4 | 116.5 | 106.5 | 104.7 |
| 3 | 94.9 | 108.5 | 112.1 | 116.8 | 107.3 | 105.9 |

All values are milliseconds over 20 requests. Earlier idle runs on the same
machine gave p50 values from 87.7 to 97.9 ms. The first run of the session,
made while a release build was still linking, had p50 145.8 ms; a second run
during other heavy builds had p50 198.8 ms. CPU contention moves the p50 by a
factor of two, which is why the table records three runs and the range.

Cold request, the first prediction after the model loads, was 122.6 to 139.4
ms in these runs and 234.2 to 261.4 ms under load. It is slower than steady
state because it includes TensorFlow graph warm-up.

Worker start, from process spawn to the `ready` message, was 2.00 to 2.07 s in
these runs, 1.75 to 2.14 s across all idle runs and 2.81 to 9.58 s under load.
This covers Python start, TensorFlow import and `load_model`.

Phase split at p50 in run 1:

| Phase | p50 |
|---|---|
| decode and resize | 1.1 ms |
| VGG16 preprocessing | 0.1 ms |
| forward pass | 97.0 ms |
| total inside `predict` | 98.2 ms |

The forward pass is the cost. Decoding and preprocessing together are under
1.5 ms for a 256x256 JPEG.

## Window round trip

The window adds a 16 ms polling period and the event handling on top of the
worker's own time. Three runs of the interface self test in the release
binary, on a headless Wayland compositor at 1180x780:

```text
ui round trip 120.7 ms  model 115.6 ms  forward 112.4 ms
ui round trip 122.2 ms  model 119.6 ms  forward 116.1 ms
ui round trip 131.3 ms  model 116.1 ms  forward 112.7 ms
```

The extra 3 to 15 ms is the polling period plus JSON and channel handling.
The window repaints only after the result is in state, so this figure ends at
the result being available to render, not at the frame reaching the display.
The frame itself is one more compositor refresh.

## Accuracy

From `artifacts/test_report.json`, a single evaluation of the final model on
the held-out test split:

| Metric | Value |
|---|---|
| Accuracy | 0.9554 |
| Macro F1 | 0.9501 |
| Weighted F1 | 0.9558 |
| Images | 3,095 |
| Classes | 15 |

This is a PlantVillage result: lab-style single-leaf photographs on plain
backgrounds. The split and training procedure are described in
[verification.md](verification.md). Field photographs are outside the
measured distribution and the number does not describe them.

## What these numbers mean

- On this CPU, a classification is about 100 ms at the median, or about 10 per
  second, with one request in flight. The interface stays responsive because
  the model runs in another process.
- The window is not the bottleneck: it adds about one polling period.
- The GPU in the machine is unused. A CUDA-visible environment would change
  the forward pass number; that is not measured here.
