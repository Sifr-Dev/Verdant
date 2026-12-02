//! Measure worker latency through the same backend the window uses.
//!
//! Runs one warm-up request, then a fixed number of measured requests, and
//! prints the interface round trip and the worker's own phase timings.
//!
//!   cargo run --release --example bench -- assets/samples/potato-late-blight.jpg 20

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use verdant::backend::{BackendEvent, ModelBackend, ModelInfo, Timings};
use verdant::worker::SubprocessBackend;

fn project_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn wait_for(
    backend: &mut SubprocessBackend,
    predicate: impl Fn(&BackendEvent) -> bool,
) -> Option<BackendEvent> {
    let deadline = Instant::now() + Duration::from_secs(300);
    while Instant::now() < deadline {
        if let Some(event) = backend.poll() {
            if predicate(&event) {
                return Some(event);
            }
            if matches!(event, BackendEvent::Exited) {
                return None;
            }
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    None
}

fn percentile(sorted: &[f64], fraction: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    let index = ((sorted.len() - 1) as f64 * fraction).round() as usize;
    sorted[index]
}

fn main() {
    let mut args = std::env::args_os().skip(1);
    let image = args
        .next()
        .map(PathBuf::from)
        .unwrap_or_else(|| project_root().join("assets/samples/potato-late-blight.jpg"));
    let count: usize = args
        .next()
        .and_then(|value| value.to_string_lossy().parse().ok())
        .unwrap_or(20);

    let root = project_root();
    let python = root.join(".venv/bin/python");
    let script = root.join("ml/inference_worker.py");
    let model = root.join("artifacts/model.keras");
    if !python.is_file() || !model.is_file() {
        eprintln!("missing .venv/bin/python or artifacts/model.keras");
        std::process::exit(2);
    }

    let started = Instant::now();
    let mut backend =
        SubprocessBackend::start(&python, &script, Some(&model)).expect("worker should start");
    let info = match wait_for(&mut backend, |event| {
        matches!(event, BackendEvent::Ready(_))
    }) {
        Some(BackendEvent::Ready(info)) => info,
        _ => {
            eprintln!("worker did not become ready");
            std::process::exit(1);
        }
    };
    let load_ms = started.elapsed().as_secs_f64() * 1000.0;
    println!(
        "model: {} classes, input {}x{}, device: {}",
        info.classes.len(),
        info.input_size[0],
        info.input_size[1],
        device(&info)
    );
    println!("worker start to ready: {load_ms:.1} ms");

    let first = measure_one(&mut backend, &image);
    println!(
        "first request (cold): round trip {:.1} ms, model {:.1} ms",
        first.0, first.1.total_ms
    );

    let mut round_trips = Vec::with_capacity(count);
    let mut model_totals = Vec::with_capacity(count);
    let mut decodes = Vec::with_capacity(count);
    let mut preprocesses = Vec::with_capacity(count);
    let mut forwards = Vec::with_capacity(count);
    for _ in 0..count {
        let (round_trip, timings) = measure_one(&mut backend, &image);
        round_trips.push(round_trip);
        model_totals.push(timings.total_ms);
        decodes.push(timings.decode_ms);
        preprocesses.push(timings.preprocess_ms);
        forwards.push(timings.forward_ms);
    }
    backend.shutdown();

    for (label, values) in [
        ("round trip ms", round_trips),
        ("model total ms", model_totals),
        ("decode ms", decodes),
        ("preprocess ms", preprocesses),
        ("forward ms", forwards),
    ] {
        let mut sorted = values;
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
        println!(
            "{label}: min {:.1}  p50 {:.1}  p90 {:.1}  max {:.1}  (n={})",
            sorted[0],
            percentile(&sorted, 0.5),
            percentile(&sorted, 0.9),
            sorted[sorted.len() - 1],
            sorted.len()
        );
    }
}

fn device(info: &ModelInfo) -> &'static str {
    if info.gpus.is_empty() {
        "cpu"
    } else {
        "gpu"
    }
}

/// Returns the interface round trip in milliseconds and the worker's phases.
fn measure_one(backend: &mut SubprocessBackend, image: &Path) -> (f64, Timings) {
    let started = Instant::now();
    let id = backend.predict(image).expect("request should send");
    let event = wait_for(
        backend,
        |event| matches!(event, BackendEvent::Predictions { id: event_id, .. } if *event_id == id),
    );
    let round_trip = started.elapsed().as_secs_f64() * 1000.0;
    match event {
        Some(BackendEvent::Predictions { timings, .. }) => (round_trip, timings),
        other => panic!("expected predictions, got {other:?}"),
    }
}
