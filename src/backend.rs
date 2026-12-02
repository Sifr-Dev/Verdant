//! The boundary between the interface and whatever performs classification.
//!
//! The UI owns a [`ModelBackend`] and never learns how the model runs. It
//! queues an image path with [`ModelBackend::predict`], keeps drawing, and
//! receives [`BackendEvent`]s from [`ModelBackend::poll`]. The bundled
//! implementation lives in `worker` and drives a Python process; a second
//! implementation (an in-process runtime, a remote service) only has to
//! produce the same events with the same class ids.
//!
//! Backends report class ids and probabilities. Readable labels and treatment
//! guidance are applied by the interface, so every backend gets the same
//! presentation without reimplementing it.

use std::fmt;
use std::path::Path;

/// How many ranked predictions the interface asks for.
pub const TOP_K: usize = 3;

/// What a backend reports once its model is loaded.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelInfo {
    /// File name or identifier of the loaded model.
    pub model: String,
    /// Class ids in output order; a prediction's index addresses this list.
    pub classes: Vec<String>,
    /// Model input in pixels, width then height.
    pub input_size: [u32; 2],
    /// Description of the preprocessing the backend applies.
    pub preprocessing: String,
    /// Accelerator devices the backend can see, empty for CPU only.
    pub gpus: Vec<String>,
}

impl ModelInfo {
    /// Human label for a class id: `Potato___Late_blight` becomes
    /// `Potato: Late blight`.
    pub fn label(&self, class_id: &str) -> String {
        human_label(class_id)
    }

    /// Class id at an output index, if the index is in range.
    pub fn class_at(&self, index: u32) -> Option<&str> {
        self.classes.get(index as usize).map(String::as_str)
    }
}

/// One ranked class from a backend.
#[derive(Debug, Clone, PartialEq)]
pub struct Prediction {
    pub index: u32,
    pub class: String,
    pub probability: f64,
}

/// Where the backend spent its time for one request, in milliseconds.
///
/// Backends that cannot separate these phases leave the fields at zero; the
/// interface only displays the round trip it measures itself.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Timings {
    pub decode_ms: f64,
    pub preprocess_ms: f64,
    pub forward_ms: f64,
    pub total_ms: f64,
}

/// Failure classes a backend can report. They map one-to-one onto the wire
/// codes of the bundled worker and onto what the interface can explain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorCode {
    /// The model or its metadata could not be loaded.
    Startup,
    /// The requested image path does not exist.
    FileNotFound,
    /// The file exists but is not a decodable image.
    InvalidImage,
    /// The model ran but failed.
    Inference,
    /// The request could not be delivered to the backend.
    Transport,
    /// The backend produced a line the interface cannot read.
    Protocol,
    /// The backend process or service is gone.
    Exited,
    /// The backend rejected the request.
    BadRequest,
}

impl ErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Startup => "startup_failed",
            Self::FileNotFound => "file_not_found",
            Self::InvalidImage => "invalid_image",
            Self::Inference => "inference_failed",
            Self::Transport => "transport_failed",
            Self::Protocol => "protocol_error",
            Self::Exited => "exited",
            Self::BadRequest => "bad_request",
        }
    }

    /// Parse the code used by the Python worker's protocol.
    pub fn from_wire(code: &str) -> Self {
        match code {
            "startup_failed" => Self::Startup,
            "file_not_found" => Self::FileNotFound,
            "invalid_image" => Self::InvalidImage,
            "inference_failed" => Self::Inference,
            "bad_request" | "unknown_type" => Self::BadRequest,
            "protocol_error" => Self::Protocol,
            "exited" => Self::Exited,
            _ => Self::Inference,
        }
    }
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A backend failure with the detail the backend supplied.
#[derive(Debug, Clone, PartialEq)]
pub struct BackendFailure {
    pub code: ErrorCode,
    pub detail: String,
}

impl BackendFailure {
    pub fn new(code: ErrorCode, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }

    pub fn transport(detail: impl Into<String>) -> Self {
        Self::new(ErrorCode::Transport, detail)
    }
}

impl fmt::Display for BackendFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for BackendFailure {}

/// Everything a backend reports back to the interface.
#[derive(Debug)]
pub enum BackendEvent {
    /// The model is loaded and the backend accepts predictions.
    Ready(ModelInfo),
    /// The answer to a [`ModelBackend::predict`] call with the same id.
    Predictions {
        id: u64,
        path: std::path::PathBuf,
        /// Width and height of the image file as stored on disk.
        width: u32,
        height: u32,
        predictions: Vec<Prediction>,
        timings: Timings,
    },
    /// A request failed, or the backend itself failed before serving one.
    /// `id` is `Some` when the failure answers a specific request.
    Error {
        id: Option<u64>,
        failure: BackendFailure,
    },
    /// The backend stopped and will not answer again.
    Exited,
}

/// What the interface requires from a model implementation.
///
/// The methods are called from the UI thread and must not block on the model:
/// `predict` queues work, `poll` returns immediately. A backend that cannot
/// start returns an error from its constructor and is never polled.
pub trait ModelBackend {
    /// Queue one image for classification and return the request id that the
    /// matching [`BackendEvent::Predictions`] or [`BackendEvent::Error`] will
    /// carry.
    fn predict(&mut self, path: &Path) -> Result<u64, BackendFailure>;

    /// Return the next event, or `None` if nothing has arrived yet.
    fn poll(&mut self) -> Option<BackendEvent>;

    /// Ask the backend to stop and release its resources. Called once, on
    /// drop of the interface state.
    fn shutdown(&mut self);
}

/// Turn a PlantVillage class id into a readable label.
///
/// `Potato___Late_blight` becomes `Potato: Late blight`,
/// `Pepper__bell___healthy` becomes `Pepper bell: healthy`, and
/// `Tomato__Tomato_YellowLeaf__Curl_Virus` becomes
/// `Tomato: YellowLeaf Curl Virus`.
pub fn human_label(class_id: &str) -> String {
    let mut words: Vec<&str> = class_id.split('_').filter(|w| !w.is_empty()).collect();
    if words.is_empty() {
        return class_id.to_owned();
    }
    let mut crop = words[0].to_owned();
    if words.len() > 1 && words[1] == "bell" {
        crop.push_str(" bell");
        words.remove(1);
    }
    let disease = &words[1..];
    let disease_first = disease.first().map(|w| w.to_lowercase());
    let crop_first = crop.split(' ').next().unwrap_or("").to_lowercase();
    let disease = if disease_first.as_deref() == Some(crop_first.as_str()) {
        &disease[1..]
    } else {
        disease
    };
    if disease.is_empty() {
        crop
    } else {
        format!("{crop}: {}", disease.join(" "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_read_like_sentences() {
        assert_eq!(human_label("Potato___Late_blight"), "Potato: Late blight");
        assert_eq!(human_label("Potato___healthy"), "Potato: healthy");
        assert_eq!(
            human_label("Pepper__bell___Bacterial_spot"),
            "Pepper bell: Bacterial spot"
        );
        assert_eq!(
            human_label("Tomato__Tomato_YellowLeaf__Curl_Virus"),
            "Tomato: YellowLeaf Curl Virus"
        );
        assert_eq!(human_label("Tomato_healthy"), "Tomato: healthy");
        assert_eq!(human_label(""), "");
    }

    #[test]
    fn wire_codes_map_to_error_classes() {
        assert_eq!(ErrorCode::from_wire("startup_failed"), ErrorCode::Startup);
        assert_eq!(
            ErrorCode::from_wire("file_not_found"),
            ErrorCode::FileNotFound
        );
        assert_eq!(
            ErrorCode::from_wire("invalid_image"),
            ErrorCode::InvalidImage
        );
        assert_eq!(ErrorCode::from_wire("unknown_type"), ErrorCode::BadRequest);
        assert_eq!(ErrorCode::from_wire("something_new"), ErrorCode::Inference);
        assert_eq!(ErrorCode::Inference.as_str(), "inference_failed");
    }

    #[test]
    fn model_info_resolves_class_indices() {
        let info = ModelInfo {
            model: "model.keras".into(),
            classes: vec!["Potato___Late_blight".into(), "Potato___healthy".into()],
            input_size: [224, 224],
            preprocessing: "vgg16".into(),
            gpus: Vec::new(),
        };
        assert_eq!(info.class_at(0), Some("Potato___Late_blight"));
        assert_eq!(info.class_at(5), None);
        assert_eq!(info.label("Potato___healthy"), "Potato: healthy");
    }
}
