//! End-to-end test of the worker process from Rust.
//!
//! Starts the real python worker (same code path the application uses),
//! waits for the ready handshake, and checks predictions for a real image.
//! Skips with a message when the python environment, model artifacts, or
//! image are not present.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use verdant::backend::{BackendEvent, ModelBackend};
use verdant::guidance::GuidanceDb;
use verdant::worker::SubprocessBackend;

fn project_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn first_image() -> Option<PathBuf> {
    fn walk(dir: &Path) -> Option<PathBuf> {
        for entry in std::fs::read_dir(dir).ok()?.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if let Some(found) = walk(&path) {
                    return Some(found);
                }
            } else {
                let is_image = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(str::to_lowercase)
                    .is_some_and(|ext| matches!(ext.as_str(), "jpg" | "jpeg" | "png"));
                if is_image {
                    return Some(path);
                }
            }
        }
        None
    }
    walk(&project_root().join("data/raw/plantvillage")).or_else(|| {
        Some(project_root().join("assets/samples/potato-late-blight.jpg")).filter(|p| p.is_file())
    })
}

fn wait_for_event(
    backend: &mut SubprocessBackend,
    mut predicate: impl FnMut(&BackendEvent) -> bool,
) -> Option<BackendEvent> {
    let deadline = Instant::now() + Duration::from_secs(240);
    while Instant::now() < deadline {
        if let Some(event) = backend.poll() {
            if predicate(&event) {
                return Some(event);
            }
            if matches!(event, BackendEvent::Exited) {
                return None;
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    None
}

fn start_backend() -> Option<SubprocessBackend> {
    let root = project_root();
    let python = root.join(".venv/bin/python");
    let script = root.join("ml/inference_worker.py");
    let model = root.join("artifacts/model.keras");
    if !python.is_file() || !model.is_file() {
        eprintln!("skipping worker integration test: no .venv or no model artifact");
        return None;
    }
    Some(SubprocessBackend::start(&python, &script, Some(&model)).expect("worker should spawn"))
}

#[test]
fn worker_handshake_and_prediction() {
    let Some(mut backend) = start_backend() else {
        return;
    };

    let ready = wait_for_event(&mut backend, |event| {
        matches!(event, BackendEvent::Ready(_))
    });
    let Some(BackendEvent::Ready(info)) = ready else {
        panic!("worker did not become ready");
    };
    assert_eq!(
        info.classes.len(),
        15,
        "ready message should list 15 classes"
    );
    assert_eq!(info.input_size, [224, 224]);

    let Some(image) = first_image() else {
        eprintln!("skipping prediction check: no image present");
        backend.shutdown();
        return;
    };

    let id = backend.predict(&image).expect("request should send");
    let event = wait_for_event(
        &mut backend,
        |event| matches!(event, BackendEvent::Predictions { id: event_id, .. } if *event_id == id),
    );
    let Some(BackendEvent::Predictions {
        predictions,
        timings,
        width,
        height,
        ..
    }) = event
    else {
        panic!("no prediction response for request {id}");
    };

    assert_eq!(predictions.len(), 3, "top_k should be 3");
    assert!(width > 0 && height > 0);
    for pair in predictions.windows(2) {
        assert!(
            pair[0].probability >= pair[1].probability,
            "predictions must be ordered by probability"
        );
    }
    for prediction in &predictions {
        assert!(
            (0.0..=1.0).contains(&prediction.probability),
            "probability out of range: {}",
            prediction.probability
        );
        assert!(!prediction.class.is_empty());
        assert!(info.classes.contains(&prediction.class));
    }
    let total: f64 = predictions.iter().map(|p| p.probability).sum();
    assert!(total <= 1.0001, "top-3 probabilities exceed 1: {total}");
    assert!(timings.total_ms > 0.0, "worker should report timings");
    assert!(timings.total_ms >= timings.forward_ms);

    let guidance = GuidanceDb::open(&project_root().join("artifacts/diseases.db"))
        .expect("guidance database should open");
    assert!(
        guidance
            .for_class(&predictions[0].class)
            .expect("guidance lookup")
            .is_some(),
        "predicted class should resolve to guidance"
    );

    backend.shutdown();
}

#[test]
fn worker_reports_missing_file_as_structured_error() {
    let Some(mut backend) = start_backend() else {
        return;
    };
    let ready = wait_for_event(&mut backend, |event| {
        matches!(event, BackendEvent::Ready(_) | BackendEvent::Error { .. })
    });
    assert!(
        matches!(ready, Some(BackendEvent::Ready(_))),
        "worker failed to start"
    );

    let missing = project_root().join("data/does-not-exist-42.jpg");
    let id = backend.predict(&missing).expect("request should send");
    let event = wait_for_event(
        &mut backend,
        |event| matches!(event, BackendEvent::Error { id: Some(event_id), .. } if *event_id == id),
    );
    let Some(BackendEvent::Error { failure, .. }) = event else {
        panic!("expected a structured error for a missing file");
    };
    assert_eq!(failure.code, verdant::backend::ErrorCode::FileNotFound);

    backend.shutdown();
}
