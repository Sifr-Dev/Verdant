//! The bundled backend: a long-lived Python process that owns the model.
//!
//! `ml/inference_worker.py` loads the model once and answers one JSON object
//! per line on stdin with one JSON object per line on stdout. This module owns
//! the child process, the request ids, and a reader thread that turns every
//! response into a [`BackendEvent`]. Nothing here blocks the UI thread: writes
//! are one short line to a pipe, reads happen on a thread, and the interface
//! polls the resulting channel.

use std::io::{BufRead, BufReader, Error, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread;
use std::time::Duration;

use serde::Deserialize;

use crate::backend::{
    BackendEvent, BackendFailure, ErrorCode, ModelBackend, ModelInfo, Prediction, Timings, TOP_K,
};

/// A running Python inference process.
pub struct SubprocessBackend {
    child: Option<Child>,
    stdin: Option<ChildStdin>,
    events: Receiver<BackendEvent>,
    next_id: u64,
    exited_reported: bool,
}

#[derive(Deserialize)]
struct ReadyMessage {
    model: String,
    classes: Vec<String>,
    input_size: Vec<u32>,
    #[serde(default)]
    preprocessing: String,
    #[serde(default)]
    gpus: Vec<String>,
}

#[derive(Deserialize)]
struct ResultMessage {
    path: String,
    #[serde(default)]
    predictions: Vec<RankedPrediction>,
    #[serde(default)]
    timings: WireTimings,
}

#[derive(Deserialize)]
struct RankedPrediction {
    index: u32,
    class: String,
    probability: f64,
}

#[derive(Deserialize, Default)]
struct WireTimings {
    #[serde(default)]
    decode_ms: f64,
    #[serde(default)]
    preprocess_ms: f64,
    #[serde(default)]
    forward_ms: f64,
    #[serde(default)]
    total_ms: f64,
}

#[derive(Deserialize)]
struct ImageSize {
    width: u32,
    height: u32,
}

#[derive(Deserialize)]
struct ErrorMessage {
    #[serde(default)]
    id: Option<u64>,
    code: String,
    message: String,
}

fn model_info(message: ReadyMessage) -> ModelInfo {
    let width = message.input_size.first().copied().unwrap_or(224);
    let height = message.input_size.get(1).copied().unwrap_or(width);
    ModelInfo {
        model: message.model,
        classes: message.classes,
        input_size: [width, height],
        preprocessing: message.preprocessing,
        gpus: message.gpus,
    }
}

fn decode<T: serde::de::DeserializeOwned>(
    value: &serde_json::Value,
    target: &str,
) -> Result<T, String> {
    serde_json::from_value(value.clone()).map_err(|err| format!("bad {target} message: {err}"))
}

/// Parse one stdout line. `Err` carries a human description of the problem.
fn parse_line(line: &str) -> Result<BackendEvent, String> {
    let value: serde_json::Value =
        serde_json::from_str(line).map_err(|err| format!("not valid JSON: {err}"))?;
    let kind = value
        .get("type")
        .and_then(|value| value.as_str())
        .ok_or_else(|| "message has no type".to_owned())?;
    match kind {
        "ready" => decode::<ReadyMessage>(&value, "ready")
            .map(|message| BackendEvent::Ready(model_info(message))),
        "result" => {
            let id = value
                .get("id")
                .and_then(|value| value.as_u64())
                .ok_or_else(|| "result has no id".to_owned())?;
            let message: ResultMessage =
                decode(&value, "result").map_err(|err| format!("{err} for request {id}"))?;
            let size: ImageSize = value
                .get("original_size")
                .cloned()
                .ok_or_else(|| "result has no original_size".to_owned())
                .and_then(|value| decode(&value, "original_size"))?;
            Ok(BackendEvent::Predictions {
                id,
                path: PathBuf::from(message.path),
                width: size.width,
                height: size.height,
                predictions: message
                    .predictions
                    .into_iter()
                    .map(|prediction| Prediction {
                        index: prediction.index,
                        class: prediction.class,
                        probability: prediction.probability,
                    })
                    .collect(),
                timings: Timings {
                    decode_ms: message.timings.decode_ms,
                    preprocess_ms: message.timings.preprocess_ms,
                    forward_ms: message.timings.forward_ms,
                    total_ms: message.timings.total_ms,
                },
            })
        }
        "error" => {
            let message: ErrorMessage = decode(&value, "error")?;
            Ok(BackendEvent::Error {
                id: message.id,
                failure: BackendFailure::new(ErrorCode::from_wire(&message.code), message.message),
            })
        }
        // Liveness replies and the shutdown acknowledgement carry no state.
        "pong" | "bye" => Err(String::new()),
        other => Err(format!("unknown message type {other:?}")),
    }
}

impl SubprocessBackend {
    /// Start the worker process. `model` is passed only when explicitly set,
    /// otherwise the worker falls back to its own default path.
    pub fn start(python: &Path, script: &Path, model: Option<&Path>) -> std::io::Result<Self> {
        let mut command = Command::new(python);
        command
            .arg(script)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        if let Some(model) = model {
            command.arg("--model").arg(model);
        }
        let mut child = command.spawn()?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| Error::new(ErrorKind::BrokenPipe, "worker stdin was not piped"))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| Error::new(ErrorKind::BrokenPipe, "worker stdout was not piped"))?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| Error::new(ErrorKind::BrokenPipe, "worker stderr was not piped"))?;

        let (tx, rx) = mpsc::channel();
        spawn_stdout_reader(stdout, tx);
        thread::spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                eprintln!("[worker] {line}");
            }
        });

        Ok(Self {
            child: Some(child),
            stdin: Some(stdin),
            events: rx,
            next_id: 1,
            exited_reported: false,
        })
    }

    fn send(&mut self, value: &serde_json::Value) -> Result<(), BackendFailure> {
        let stdin = self
            .stdin
            .as_mut()
            .ok_or_else(|| BackendFailure::new(ErrorCode::Exited, "worker stdin is closed"))?;
        writeln!(stdin, "{value}")
            .and_then(|()| stdin.flush())
            .map_err(|err| BackendFailure::new(ErrorCode::Transport, err.to_string()))
    }
}

impl ModelBackend for SubprocessBackend {
    fn predict(&mut self, path: &Path) -> Result<u64, BackendFailure> {
        let id = self.next_id;
        self.next_id += 1;
        self.send(&serde_json::json!({
            "id": id,
            "type": "predict",
            "path": path.to_string_lossy(),
            "top_k": TOP_K,
        }))?;
        Ok(id)
    }

    fn poll(&mut self) -> Option<BackendEvent> {
        match self.events.try_recv() {
            Ok(event) => Some(event),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                if self.exited_reported {
                    None
                } else {
                    self.exited_reported = true;
                    Some(BackendEvent::Exited)
                }
            }
        }
    }

    fn shutdown(&mut self) {
        let _ = self.send(&serde_json::json!({"id": null, "type": "shutdown"}));
        self.stdin = None;
        if let Some(mut child) = self.child.take() {
            for _ in 0..20 {
                match child.try_wait() {
                    Ok(Some(_)) => return,
                    Ok(None) => thread::sleep(Duration::from_millis(100)),
                    Err(_) => break,
                }
            }
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Drop for SubprocessBackend {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn spawn_stdout_reader(stdout: std::process::ChildStdout, tx: Sender<BackendEvent>) {
    thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            let line = match line {
                Ok(line) => line,
                Err(_) => break,
            };
            if line.trim().is_empty() {
                continue;
            }
            let event = match parse_line(&line) {
                Ok(event) => event,
                // Liveness replies are expected and carry nothing.
                Err(problem) if problem.is_empty() => continue,
                Err(problem) => BackendEvent::Error {
                    id: None,
                    failure: BackendFailure::new(ErrorCode::Protocol, problem),
                },
            };
            if tx.send(event).is_err() {
                break;
            }
        }
        let _ = tx.send(BackendEvent::Exited);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ready_message() {
        let line = r#"{"type":"ready","model":"model.keras","num_classes":2,
            "classes":["A","B"],"input_size":[224,224],
            "preprocessing":"vgg16","gpus":["/physical_device:GPU:0"]}"#;
        match parse_line(line).unwrap() {
            BackendEvent::Ready(info) => {
                assert_eq!(info.classes, vec!["A", "B"]);
                assert_eq!(info.input_size, [224, 224]);
                assert_eq!(info.gpus.len(), 1);
            }
            other => panic!("expected ready, got {other:?}"),
        }
    }

    #[test]
    fn parses_result_with_ranked_predictions_and_timings() {
        let line = r#"{"id":7,"type":"result","path":"/tmp/leaf.jpg",
            "original_size":{"width":256,"height":256},
            "timings":{"decode_ms":4.5,"preprocess_ms":3.0,"forward_ms":101.5,"total_ms":110.0},
            "predictions":[
                {"index":3,"class":"Tomato___healthy","probability":0.91},
                {"index":1,"class":"Tomato___Late_blight","probability":0.05}]}"#;
        match parse_line(line).unwrap() {
            BackendEvent::Predictions {
                id,
                width,
                predictions,
                timings,
                ..
            } => {
                assert_eq!(id, 7);
                assert_eq!((width, predictions.len()), (256, 2));
                assert!(predictions[0].probability > predictions[1].probability);
                assert!((timings.forward_ms - 101.5).abs() < f64::EPSILON);
            }
            other => panic!("expected result, got {other:?}"),
        }
    }

    #[test]
    fn parses_error_without_id() {
        let line = r#"{"type":"error","code":"startup_failed","message":"no model"}"#;
        match parse_line(line).unwrap() {
            BackendEvent::Error { id, failure } => {
                assert_eq!(id, None);
                assert_eq!(failure.code, ErrorCode::Startup);
                assert_eq!(failure.detail, "no model");
            }
            other => panic!("expected error, got {other:?}"),
        }
    }

    #[test]
    fn rejects_unknown_and_malformed_messages() {
        assert!(parse_line("not json").is_err());
        assert!(parse_line(r#"{"no":"type"}"#).is_err());
        assert!(parse_line(r#"{"type":"whatever"}"#).is_err());
        assert!(parse_line(r#"{"type":"ready"}"#).is_err());
    }

    #[test]
    fn poll_reports_a_dead_backend_only_once() {
        let (tx, rx) = mpsc::channel();
        drop(tx);
        let mut backend = SubprocessBackend {
            child: None,
            stdin: None,
            events: rx,
            next_id: 1,
            exited_reported: false,
        };
        assert!(matches!(backend.poll(), Some(BackendEvent::Exited)));
        assert!(backend.poll().is_none());
        assert!(backend.poll().is_none());
    }
}
