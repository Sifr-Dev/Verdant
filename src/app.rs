//! The Verdant window.
//!
//! A GPUI view: a hero header with the worker state and the file picker, a
//! left card with the image, a right card with the ranked analysis, a guidance
//! card for the focused prediction, and a status line. The view owns a
//! [`ModelBackend`] and polls it on a timer, so the model never runs on the UI
//! thread and the window stays responsive while a request is in flight.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{
    div, img, linear_color_stop, linear_gradient, prelude::*, px, rgb, rgba, App, ClickEvent,
    Context, Div, FontWeight, ObjectFit, Render, RenderImage, Window, WindowBounds, WindowOptions,
};

use crate::backend::{BackendEvent, ModelBackend, ModelInfo, Prediction, Timings};
use crate::guidance::{DiseaseInfo, GuidanceDb};

const BG_TOP: u32 = 0x080f0b;
const BG_BOTTOM: u32 = 0x0c1610;
const HERO_TOP: u32 = 0x0a1f13;
const HERO_BOTTOM: u32 = 0x102d1b;
const CARD: u32 = 0x111c15;
const CARD_STROKE: u32 = 0x223628;
const TRACK: u32 = 0x1d2c22;
const ACCENT: u32 = 0x40e080;
const ACCENT_SOFT: u32 = 0x267e4c;
const TEXT_BRIGHT: u32 = 0xe6f5eb;
const TEXT_DIM: u32 = 0x8aa292;
const TEXT_FAINT: u32 = 0x5f7364;
const BODY: u32 = 0xbed0c4;
const INK: u32 = 0x061c10;
const AMBER: u32 = 0xffb300;
const RED: u32 = 0xff6961;
const FONT: &str = "Inter Variable";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(180);

/// Worker lifecycle as the header presents it.
#[derive(Debug, Clone)]
pub enum WorkerState {
    Starting,
    Ready(ModelInfo),
    Failed(String),
}

impl WorkerState {
    fn is_ready(&self) -> bool {
        matches!(self, Self::Ready(_))
    }
}

struct Outcome {
    predictions: Vec<Prediction>,
    guidance: Vec<Option<DiseaseInfo>>,
    timings: Timings,
    /// Time from sending the request to receiving the answer, measured by the
    /// interface. This is what the header reports as inference time.
    elapsed: f64,
    /// Which prediction the guidance card describes.
    focused: usize,
}

enum Analysis {
    Idle,
    Running { id: u64, started: Instant },
    Done(Outcome),
    Failed(String),
}

type Preview = (Arc<RenderImage>, (u32, u32));

/// Create the application state and register the polling task.
///
/// `image` is the optional path given on the command line. It is applied once
/// the backend reports ready.
pub fn open_window(image: Option<PathBuf>, cx: &mut App) {
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(gpui::Bounds::centered(
            None,
            gpui::size(px(1180.0), px(780.0)),
            cx,
        ))),
        titlebar: Some(gpui::TitlebarOptions {
            title: Some("Verdant".into()),
            ..Default::default()
        }),
        app_id: Some("verdant".into()),
        window_min_size: Some(gpui::size(px(900.0), px(600.0))),
        ..Default::default()
    };
    cx.open_window(options, |_window, cx| {
        cx.new(|cx| VerdantApp::new(image.clone(), cx))
    })
    .expect("the GPUI window should open");
    cx.activate(true);
}

pub struct VerdantApp {
    backend: Option<Box<dyn ModelBackend>>,
    worker_state: WorkerState,
    info: Option<ModelInfo>,
    selected: Option<PathBuf>,
    preview: Option<Arc<RenderImage>>,
    dimensions: Option<(u32, u32)>,
    analysis: Analysis,
    guidance: Option<GuidanceDb>,
    dialog_open: bool,
    pending_path: Option<PathBuf>,
    status: String,
    selftest: bool,
    trace: bool,
}

impl VerdantApp {
    pub fn new(image: Option<PathBuf>, cx: &mut Context<Self>) -> Self {
        let root = project_root();
        let guidance = match GuidanceDb::open(&root.join("artifacts/diseases.db")) {
            Ok(database) => Some(database),
            Err(err) => {
                eprintln!("[verdant] guidance database unavailable: {err}");
                None
            }
        };

        let (backend, worker_state, status) = match start_backend(&root) {
            Ok(backend) => (
                Some(backend),
                WorkerState::Starting,
                "Loading the model...".to_owned(),
            ),
            Err(err) => {
                let message = format!("Could not start the model worker: {err}");
                (None, WorkerState::Failed(message.clone()), message)
            }
        };

        let selftest = std::env::var_os("VERDANT_SELFTEST").is_some();
        let trace = std::env::var_os("VERDANT_LOG").is_some();

        cx.spawn(async move |this, cx| {
            loop {
                // 16 ms keeps the gap between a worker reply and the painted
                // result below one frame without repainting while idle.
                gpui::Timer::after(Duration::from_millis(16)).await;
                let keep_polling = match this.update(cx, |app, cx| app.tick(cx)) {
                    Ok(keep_polling) => keep_polling,
                    Err(_) => break,
                };
                if !keep_polling {
                    break;
                }
            }
        })
        .detach();

        Self {
            backend,
            worker_state,
            info: None,
            selected: None,
            preview: None,
            dimensions: None,
            analysis: Analysis::Idle,
            guidance,
            dialog_open: false,
            pending_path: image,
            status,
            selftest,
            trace,
        }
    }

    /// One polling step. Returns whether the polling task should keep running.
    fn tick(&mut self, cx: &mut Context<Self>) -> bool {
        if let Some(path) = self.pending_path.clone() {
            if self.worker_state.is_ready() {
                self.pending_path = None;
                self.load(path, cx);
            }
        }

        let mut events = Vec::new();
        if let Some(backend) = &mut self.backend {
            while let Some(event) = backend.poll() {
                events.push(event);
            }
        }
        for event in events {
            self.handle_event(event, cx);
        }

        if let Analysis::Running { started, .. } = &self.analysis {
            if started.elapsed() > REQUEST_TIMEOUT {
                self.analysis =
                    Analysis::Failed("The worker did not answer within 180 seconds.".to_owned());
                self.status = "Analysis timed out.".to_owned();
                cx.notify();
            }
        }

        self.backend.is_some()
            || matches!(self.analysis, Analysis::Running { .. })
            || self.pending_path.is_some()
    }

    fn handle_event(&mut self, event: BackendEvent, cx: &mut Context<Self>) {
        match event {
            BackendEvent::Ready(info) => {
                self.status = format!(
                    "Model ready: {} classes, input {}x{}.",
                    info.classes.len(),
                    info.input_size[0],
                    info.input_size[1]
                );
                self.info = Some(info.clone());
                self.worker_state = WorkerState::Ready(info);
                if self.selected.is_some() && matches!(self.analysis, Analysis::Idle) {
                    self.start_analysis(cx);
                }
            }
            BackendEvent::Predictions {
                id,
                width,
                height,
                predictions,
                timings,
                ..
            } => {
                let elapsed = match &self.analysis {
                    Analysis::Running {
                        id: expected,
                        started,
                    } if *expected == id => started.elapsed().as_secs_f64(),
                    _ => {
                        // An answer to a request the window has moved past.
                        return;
                    }
                };
                self.dimensions = Some((width, height));
                let guidance = self.lookup_guidance(&predictions);
                let empty = predictions.is_empty();
                self.analysis = Analysis::Done(Outcome {
                    predictions,
                    guidance,
                    timings,
                    elapsed,
                    focused: 0,
                });
                self.status = if empty {
                    "The worker returned no predictions.".to_owned()
                } else {
                    "Analysis complete.".to_owned()
                };
                if self.trace {
                    eprintln!(
                        "[verdant] round trip {:.1} ms, model {:.1} ms (decode {:.1}, preprocess {:.1}, forward {:.1})",
                        elapsed * 1000.0,
                        timings.total_ms,
                        timings.decode_ms,
                        timings.preprocess_ms,
                        timings.forward_ms
                    );
                }
                if self.selftest {
                    self.print_selftest(elapsed);
                    cx.quit();
                    return;
                }
                cx.notify();
            }
            BackendEvent::Error { id, failure } => {
                let text = describe_failure(failure.code.as_str(), &failure.detail);
                match (id, &self.analysis) {
                    (Some(id), Analysis::Running { id: expected, .. }) if *expected == id => {
                        self.status = "Analysis failed.".to_owned();
                        self.analysis = Analysis::Failed(text.clone());
                        if self.selftest {
                            println!(
                                "selftest {}",
                                serde_json::json!({"status": "error", "detail": text})
                            );
                            cx.quit();
                            return;
                        }
                    }
                    (Some(_), _) => {
                        // Failure of a request the window has moved past.
                        return;
                    }
                    (None, _) if failure.code == crate::backend::ErrorCode::Protocol => {
                        self.status = format!("Unexpected message from the worker: {text}");
                    }
                    (None, _) => {
                        self.status = "The model worker reported an error.".to_owned();
                        self.worker_state = WorkerState::Failed(text.clone());
                        if matches!(self.analysis, Analysis::Running { .. }) {
                            self.analysis = Analysis::Failed(text.clone());
                        }
                        if self.selftest {
                            println!(
                                "selftest {}",
                                serde_json::json!({"status": "error", "detail": text})
                            );
                            cx.quit();
                            return;
                        }
                    }
                }
                cx.notify();
            }
            BackendEvent::Exited => {
                self.backend = None;
                if !matches!(self.worker_state, WorkerState::Failed(_)) {
                    let text = "The model worker exited unexpectedly.".to_owned();
                    self.status = text.clone();
                    self.worker_state = WorkerState::Failed(text);
                }
                if matches!(self.analysis, Analysis::Running { .. }) {
                    self.analysis = Analysis::Failed(
                        "The model worker stopped during the analysis.".to_owned(),
                    );
                }
                if self.selftest {
                    println!(
                        "selftest {}",
                        serde_json::json!({"status": "error", "detail": "worker exited"})
                    );
                    cx.quit();
                    return;
                }
                cx.notify();
            }
        }
    }

    fn lookup_guidance(&self, predictions: &[Prediction]) -> Vec<Option<DiseaseInfo>> {
        let Some(database) = &self.guidance else {
            return vec![None; predictions.len()];
        };
        predictions
            .iter()
            .map(|prediction| match database.for_class(&prediction.class) {
                Ok(guidance) => guidance,
                Err(err) => {
                    eprintln!("[verdant] guidance lookup failed: {err}");
                    None
                }
            })
            .collect()
    }

    fn print_selftest(&self, elapsed: f64) {
        let Analysis::Done(Outcome {
            predictions,
            timings,
            ..
        }) = &self.analysis
        else {
            return;
        };
        let summary = serde_json::json!({
            "status": "ok",
            "classes": self.info.as_ref().map(|info| info.classes.len()).unwrap_or(0),
            "device": if self.info.as_ref().map(|info| info.gpus.is_empty()).unwrap_or(true) { "cpu" } else { "gpu" },
            "round_trip_ms": elapsed * 1000.0,
            "model_total_ms": timings.total_ms,
            "decode_ms": timings.decode_ms,
            "preprocess_ms": timings.preprocess_ms,
            "forward_ms": timings.forward_ms,
            "predictions": predictions.iter().map(|prediction| serde_json::json!({
                "class": prediction.class,
                "label": self.info.as_ref().map(|info| info.label(&prediction.class)).unwrap_or_else(|| prediction.class.clone()),
                "probability": prediction.probability,
            })).collect::<Vec<_>>(),
        });
        println!("selftest {summary}");
    }

    fn load(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let name = file_name_of(&path);
        self.selected = Some(path.clone());
        self.preview = None;
        self.dimensions = None;
        self.analysis = Analysis::Idle;
        self.status = format!("Selected {name}.");

        let decode_path = path.clone();
        let task = cx.background_spawn(async move { decode_preview(&decode_path) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            this.update(cx, |app, cx| app.set_preview(result, cx)).ok();
        })
        .detach();

        self.start_analysis(cx);
    }

    fn set_preview(&mut self, result: Result<Preview, String>, cx: &mut Context<Self>) {
        match result {
            Ok((image, dimensions)) => {
                self.preview = Some(image);
                self.dimensions = Some(dimensions);
            }
            Err(err) => {
                self.status = format!("Could not read that image: {err}");
            }
        }
        cx.notify();
    }

    fn start_analysis(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.selected.clone() else {
            return;
        };
        if !self.worker_state.is_ready() {
            return;
        }
        let Some(backend) = self.backend.as_mut() else {
            return;
        };
        match backend.predict(&path) {
            Ok(id) => {
                self.analysis = Analysis::Running {
                    id,
                    started: Instant::now(),
                };
                self.status = "Running inference...".to_owned();
            }
            Err(err) => {
                self.analysis = Analysis::Failed(format!("Could not send the request: {err}"));
                self.status = "Analysis failed.".to_owned();
            }
        }
        cx.notify();
    }

    fn open_dialog(&mut self, cx: &mut Context<Self>) {
        if self.dialog_open {
            return;
        }
        self.dialog_open = true;
        self.status = "Waiting for the file dialog...".to_owned();
        cx.notify();

        let task = cx.background_spawn(async move {
            rfd::FileDialog::new()
                .add_filter("Images", &["jpg", "jpeg", "png", "webp", "bmp"])
                .set_title("Open a leaf image")
                .pick_file()
        });
        cx.spawn(async move |this, cx| {
            let file = task.await;
            this.update(cx, |app, cx| {
                app.dialog_open = false;
                match file {
                    Some(path) => app.load(path, cx),
                    None => {
                        app.status = "No file was selected.".to_owned();
                        cx.notify();
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    fn elapsed(&self) -> Option<f64> {
        match &self.analysis {
            Analysis::Done(outcome) => Some(outcome.elapsed),
            _ => None,
        }
    }

    fn status_pill(&self) -> Div {
        let (color, text) = match &self.worker_state {
            WorkerState::Starting => (AMBER, "loading model"),
            WorkerState::Ready(_) => (ACCENT, "model ready"),
            WorkerState::Failed(_) => (RED, "worker failed"),
        };
        div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .px(px(14.0))
            .py(px(7.0))
            .rounded_full()
            .bg(rgba(0x00000080))
            .border_1()
            .border_color(rgba(color_with_alpha(color, 0x8c)))
            .child(div().size(px(9.0)).rounded_full().bg(rgb(color)))
            .child(div().text_size(px(13.5)).text_color(rgb(color)).child(text))
    }

    fn header(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex_none()
            .flex()
            .items_center()
            .justify_between()
            .px(px(28.0))
            .py(px(18.0))
            .bg(linear_gradient(
                180.0,
                linear_color_stop(rgb(HERO_TOP), 0.0),
                linear_color_stop(rgb(HERO_BOTTOM), 1.0),
            ))
            .border_b_1()
            .border_color(rgba(0x40e08024))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(1.0))
                    .child(
                        div()
                            .text_size(px(38.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(ACCENT))
                            .child("Verdant"),
                    )
                    .child(
                        div()
                            .text_size(px(13.5))
                            .text_color(rgb(TEXT_DIM))
                            .child("Plant disease identification from leaf photographs"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(14.0))
                    .child(
                        div()
                            .id("open-image")
                            .px(px(18.0))
                            .py(px(11.0))
                            .rounded_lg()
                            .bg(rgb(ACCENT))
                            .text_color(rgb(INK))
                            .text_size(px(15.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .cursor_pointer()
                            .hover(|style| style.bg(rgb(0x63ee9c)))
                            .child("Open image...")
                            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                this.open_dialog(cx)
                            })),
                    )
                    .child(self.status_pill()),
            )
    }

    fn section_title(&self, text: &'static str, trailing: Option<String>) -> Div {
        div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_size(px(11.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(TEXT_FAINT))
                    .child(text),
            )
            .when_some(trailing, |this, trailing| this.child(chip(trailing)))
    }

    fn image_column(&self) -> Div {
        let mut column = div().flex_1().min_w(px(0.0)).flex().flex_col();
        column = column
            .child(self.section_title("IMAGE", None))
            .child(div().h(px(8.0)));
        let body = match &self.preview {
            Some(image) => card()
                .child(
                    img(image.clone())
                        .w_full()
                        .h(px(360.0))
                        .object_fit(ObjectFit::Contain)
                        .rounded_xl(),
                )
                .child(div().h(px(10.0))),
            None => card()
                .h(px(392.0))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(6.0))
                .child(
                    div()
                        .text_size(px(18.0))
                        .text_color(rgb(TEXT_DIM))
                        .child("No image selected"),
                )
                .child(
                    div()
                        .text_size(px(13.0))
                        .text_color(rgb(TEXT_FAINT))
                        .child("Choose a leaf photo to begin"),
                ),
        };
        column = column.child(body);
        if let Some(path) = &self.selected {
            column = column.child(
                div()
                    .h(px(12.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(14.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(TEXT_BRIGHT))
                            .child(file_name_of(path)),
                    )
                    .when_some(self.dimensions, |this, (width, height)| {
                        this.child(chip(format!("{width} x {height}")))
                    }),
            );
        }
        column
    }

    fn results_column(&self, cx: &mut Context<Self>) -> Div {
        let trailing = self.elapsed().map(|seconds| format!("{seconds:.1} s"));
        let mut body = card();
        if let WorkerState::Failed(message) = &self.worker_state {
            body = body
                .child(
                    div()
                        .text_size(px(17.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(RED))
                        .child("The model is not available"),
                )
                .child(div().h(px(6.0)))
                .child(
                    div()
                        .text_size(px(13.5))
                        .text_color(rgb(TEXT_DIM))
                        .child(message.clone()),
                )
                .child(div().h(px(6.0)))
                .child(
                    div().text_size(px(12.5)).text_color(rgb(TEXT_FAINT)).child(
                        "Check that the python environment and artifacts/model.keras exist.",
                    ),
                );
            return div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .child(self.section_title("ANALYSIS", trailing))
                .child(div().h(px(8.0)))
                .child(body);
        }

        body = body
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        div()
                            .id("analyze-again")
                            .px(px(14.0))
                            .py(px(8.0))
                            .rounded_lg()
                            .border_1()
                            .border_color(rgb(CARD_STROKE))
                            .bg(rgb(0x142219))
                            .text_size(px(14.0))
                            .text_color(rgb(if self.can_analyze() { TEXT_BRIGHT } else { TEXT_FAINT }))
                            .when(self.can_analyze(), |this| {
                                this.cursor_pointer()
                                    .hover(|style| style.bg(rgb(0x1a2a20)).border_color(rgb(ACCENT_SOFT)))
                            })
                            .child("Analyze again")
                            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                if this.can_analyze() {
                                    this.start_analysis(cx);
                                }
                            })),
                    ),
            )
            .child(div().h(px(16.0)))
            .child(self.analysis_body(cx))
            .child(div().h(px(18.0)))
            .child(div().h(px(1.0)).w_full().bg(rgb(CARD_STROKE)))
            .child(div().h(px(10.0)))
            .child(
                div()
                    .text_size(px(11.5))
                    .line_height(px(17.0))
                    .text_color(rgb(TEXT_FAINT))
                    .child(
                        "Preliminary, image-based identification only, not a diagnosis. Image quality, lighting, and plant variety all affect the result.",
                    ),
            );

        div()
            .flex_1()
            .min_w(px(0.0))
            .flex()
            .flex_col()
            .child(self.section_title("ANALYSIS", trailing))
            .child(div().h(px(8.0)))
            .child(body)
    }

    fn can_analyze(&self) -> bool {
        self.worker_state.is_ready()
            && self.selected.is_some()
            && !matches!(self.analysis, Analysis::Running { .. })
    }

    fn analysis_body(&self, cx: &mut Context<Self>) -> Div {
        match &self.analysis {
            Analysis::Idle => div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    div()
                        .text_size(px(15.0))
                        .text_color(rgb(TEXT_DIM))
                        .child("Pick a leaf photo to begin."),
                )
                .child(skeleton(0.72))
                .child(skeleton(0.5))
                .child(skeleton(0.32)),
            Analysis::Running { .. } => div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .text_size(px(16.0))
                        .text_color(rgb(TEXT_BRIGHT))
                        .child("Running inference..."),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(rgb(TEXT_FAINT))
                        .child("The model is looking at the leaf"),
                ),
            Analysis::Failed(message) => div()
                .flex()
                .flex_col()
                .gap(px(5.0))
                .child(
                    div()
                        .text_size(px(17.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(RED))
                        .child("Analysis failed"),
                )
                .child(
                    div()
                        .text_size(px(13.5))
                        .text_color(rgb(TEXT_DIM))
                        .child(message.clone()),
                ),
            Analysis::Done(outcome) if outcome.predictions.is_empty() => div()
                .text_size(px(14.0))
                .text_color(rgb(AMBER))
                .child("The worker returned no predictions."),
            Analysis::Done(outcome) => self.prediction_detail(outcome, cx),
        }
    }

    fn prediction_detail(&self, outcome: &Outcome, cx: &mut Context<Self>) -> Div {
        let top = &outcome.predictions[0];
        let label = self
            .info
            .as_ref()
            .map(|info| info.label(&top.class))
            .unwrap_or_else(|| top.class.clone());
        let mut detail = div().flex().flex_col().child(
            div()
                .flex()
                .items_center()
                .gap(px(20.0))
                .child(confidence_gauge(top.probability))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .child(
                            div()
                                .text_size(px(10.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(TEXT_FAINT))
                                .child("MOST LIKELY"),
                        )
                        .child(
                            div()
                                .text_size(px(24.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(ACCENT))
                                .child(label),
                        )
                        .child(
                            div()
                                .text_size(px(12.5))
                                .text_color(rgb(TEXT_DIM))
                                .child(top.class.clone()),
                        ),
                ),
        );

        if outcome.predictions.len() > 1 {
            detail = detail.child(div().h(px(20.0))).child(
                div()
                    .text_size(px(10.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(TEXT_FAINT))
                    .child("OTHER CANDIDATES"),
            );
            for (index, prediction) in outcome.predictions.iter().enumerate().skip(1) {
                let selected = index == outcome.focused;
                let label = self
                    .info
                    .as_ref()
                    .map(|info| info.label(&prediction.class))
                    .unwrap_or_else(|| prediction.class.clone());
                detail = detail.child(div().h(px(7.0))).child(
                    div()
                        .id(("candidate", index))
                        .px(px(10.0))
                        .py(px(8.0))
                        .rounded_lg()
                        .bg(rgb(if selected { 0x11281a } else { CARD }))
                        .cursor_pointer()
                        .hover(|style| style.bg(rgb(0x16251c)))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_size(px(14.0))
                                        .text_color(rgb(if selected {
                                            ACCENT
                                        } else {
                                            TEXT_BRIGHT
                                        }))
                                        .child(label),
                                )
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .text_color(rgb(TEXT_DIM))
                                        .child(format!("{:.1}%", prediction.probability * 100.0)),
                                ),
                        )
                        .child(div().h(px(5.0)))
                        .child(bar(
                            prediction.probability as f32,
                            if selected { ACCENT } else { ACCENT_SOFT },
                        ))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            this.focus(index, cx)
                        })),
                );
            }
            detail = detail.child(div().h(px(10.0))).child(
                div()
                    .text_size(px(11.5))
                    .text_color(rgb(TEXT_FAINT))
                    .child("Click a candidate to see its guidance below."),
            );
        }
        detail
    }

    fn focus(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Analysis::Done(outcome) = &mut self.analysis {
            if index < outcome.predictions.len() {
                outcome.focused = index;
                cx.notify();
            }
        }
    }

    fn guidance_card(&self, cx: &mut Context<Self>) -> Option<Div> {
        let Analysis::Done(outcome) = &self.analysis else {
            return None;
        };
        let disease = outcome.guidance.get(outcome.focused)?.as_ref()?;

        let accent = if disease.healthy { ACCENT } else { AMBER };
        let top = div()
            .flex()
            .items_center()
            .gap(px(10.0))
            .child(
                div()
                    .text_size(px(21.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(if disease.healthy { ACCENT } else { TEXT_BRIGHT }))
                    .child(disease.name.clone()),
            )
            .when_some(disease.pathogen.clone(), |this, pathogen| {
                this.child(
                    div()
                        .text_size(px(13.0))
                        .italic()
                        .text_color(rgb(TEXT_DIM))
                        .child(pathogen),
                )
            });

        let feedback = div()
            .px(px(14.0))
            .py(px(11.0))
            .rounded_lg()
            .bg(rgb(if disease.healthy { 0x0d2f1d } else { 0x2e240e }))
            .child(
                div()
                    .text_size(px(10.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(accent))
                    .child(if disease.healthy {
                        "KEEP IT UP"
                    } else {
                        "WHAT TO DO"
                    }),
            )
            .child(div().h(px(3.0)))
            .child(
                div()
                    .text_size(px(14.0))
                    .line_height(px(20.0))
                    .text_color(rgb(TEXT_BRIGHT))
                    .child(disease.feedback.clone()),
            );

        let mut left = div().flex_1().min_w(px(0.0)).flex().flex_col();
        left = left.child(guidance_text("ABOUT", &disease.about));
        if let Some(symptoms) = &disease.symptoms {
            left = left.child(guidance_text("SYMPTOMS", symptoms));
        }
        if let Some(spread) = &disease.spread {
            left = left.child(guidance_text("HOW IT SPREADS", spread));
        }

        let mut right = div().flex_1().min_w(px(0.0)).flex().flex_col();
        if !disease.management.is_empty() {
            right = right.child(step_list(
                if disease.healthy {
                    "PREVENTION"
                } else {
                    "HOW TO COMBAT IT"
                },
                &disease.management,
            ));
        }
        if !disease.treatment.is_empty() {
            right = right.child(step_list("TREATMENT OPTIONS", &disease.treatment));
            right = right.child(
                div()
                    .text_size(px(11.5))
                    .line_height(px(17.0))
                    .text_color(rgb(TEXT_FAINT))
                    .child("Active ingredients are examples from the cited sources. Always follow the locally registered product label."),
            );
            right = right.child(div().h(px(12.0)));
        }
        if let Some(egypt) = &disease.egypt {
            right = right.child(guidance_text("LOCAL CONTEXT (EGYPT)", egypt));
        }
        if !disease.sources.is_empty() {
            right = right.child(
                div()
                    .text_size(px(10.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(TEXT_FAINT))
                    .child("SOURCES"),
            );
            for (index, source) in disease.sources.iter().enumerate() {
                let url = source.url.clone();
                right = right
                    .child(div().h(px(7.0)))
                    .child(
                        div()
                            .id(("source", index))
                            .text_size(px(13.0))
                            .text_color(rgb(ACCENT))
                            .underline()
                            .cursor_pointer()
                            .child(source.title.clone())
                            .on_click(
                                cx.listener(move |_, _: &ClickEvent, _, cx| cx.open_url(&url)),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(rgb(TEXT_FAINT))
                            .child(source.publisher.clone()),
                    );
            }
        }

        let card = card()
            .child(top)
            .child(div().h(px(12.0)))
            .child(feedback)
            .child(div().h(px(16.0)))
            .child(
                div()
                    .flex()
                    .gap(px(26.0))
                    .items_start()
                    .child(left)
                    .child(right),
            );

        Some(
            div()
                .flex()
                .flex_col()
                .child(self.section_title("DISEASE GUIDANCE", None))
                .child(div().h(px(8.0)))
                .child(card),
        )
    }

    fn status_bar(&self) -> Div {
        div()
            .flex_none()
            .flex()
            .items_center()
            .justify_between()
            .px(px(28.0))
            .py(px(9.0))
            .bg(rgb(0x09100c))
            .border_t_1()
            .border_color(rgb(CARD_STROKE))
            .child(
                div()
                    .text_size(px(12.5))
                    .text_color(rgb(TEXT_DIM))
                    .child(self.status.clone()),
            )
            .child(div().flex().items_center().gap(px(8.0)).when_some(
                self.info.as_ref(),
                |this, info| {
                    this.child(chip(if info.gpus.is_empty() { "cpu" } else { "gpu" }))
                        .child(chip(format!(
                            "input {}x{}",
                            info.input_size[0], info.input_size[1]
                        )))
                        .child(chip(format!("{} classes", info.classes.len())))
                },
            ))
    }
}

impl Render for VerdantApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut main = div().flex().flex_col().gap(px(24.0)).child(
            div()
                .flex()
                .gap(px(26.0))
                .items_start()
                .child(self.image_column())
                .child(self.results_column(cx)),
        );
        if let Some(guidance) = self.guidance_card(cx) {
            main = main.child(guidance);
        }

        div()
            .flex()
            .flex_col()
            .size_full()
            .font_family(FONT)
            .bg(linear_gradient(
                180.0,
                linear_color_stop(rgb(BG_TOP), 0.0),
                linear_color_stop(rgb(BG_BOTTOM), 1.0),
            ))
            .text_color(rgb(BODY))
            .child(self.header(cx))
            .child(
                div()
                    .id("main-scroll")
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_y_scroll()
                    .px(px(28.0))
                    .py(px(24.0))
                    .child(main),
            )
            .child(self.status_bar())
    }
}

fn card() -> Div {
    div()
        .p(px(18.0))
        .rounded_2xl()
        .bg(rgb(CARD))
        .border_1()
        .border_color(rgb(CARD_STROKE))
        .shadow_lg()
}

fn chip(text: impl Into<gpui::SharedString>) -> Div {
    div()
        .px(px(10.0))
        .py(px(4.0))
        .rounded_lg()
        .bg(rgb(0x111c15))
        .text_size(px(11.5))
        .text_color(rgb(TEXT_DIM))
        .child(text.into())
}

fn bar(fraction: f32, color: u32) -> Div {
    let fraction = fraction.clamp(0.0, 1.0);
    div()
        .h(px(8.0))
        .w_full()
        .rounded_full()
        .bg(rgb(TRACK))
        .child(
            div()
                .h(px(8.0))
                .w(gpui::relative(fraction.max(0.03)))
                .rounded_full()
                .bg(rgb(color)),
        )
}

fn skeleton(fraction: f32) -> Div {
    div()
        .h(px(9.0))
        .w(gpui::relative(fraction))
        .rounded_full()
        .bg(rgb(TRACK))
}

fn confidence_gauge(probability: f64) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(9.0))
        .w(px(150.0))
        .child(
            div()
                .text_size(px(34.0))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(TEXT_BRIGHT))
                .child(format!("{:.0}%", probability * 100.0)),
        )
        .child(bar(probability as f32, ACCENT))
        .child(
            div()
                .text_size(px(11.0))
                .text_color(rgb(TEXT_FAINT))
                .child("confidence"),
        )
}

fn guidance_text(heading: &'static str, body: &str) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(5.0))
        .pb(px(14.0))
        .child(
            div()
                .text_size(px(10.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(TEXT_FAINT))
                .child(heading),
        )
        .child(
            div()
                .text_size(px(13.0))
                .line_height(px(19.0))
                .text_color(rgb(BODY))
                .child(body.to_owned()),
        )
}

fn step_list(heading: &'static str, steps: &[String]) -> Div {
    let mut list = div().flex().flex_col().gap(px(5.0)).pb(px(10.0)).child(
        div()
            .text_size(px(10.5))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(TEXT_FAINT))
            .child(heading),
    );
    for step in steps {
        list = list.child(
            div()
                .text_size(px(13.0))
                .line_height(px(19.0))
                .text_color(rgb(BODY))
                .child(format!("- {step}")),
        );
    }
    list
}

fn color_with_alpha(color: u32, alpha: u8) -> u32 {
    ((color & 0x00ff_ffff) << 8) | u32::from(alpha)
}

fn describe_failure(code: &str, message: &str) -> String {
    match code {
        "startup_failed" => format!(
            "The model could not be loaded: {message}. Check that artifacts/model.keras exists \
             and was trained for this python environment."
        ),
        "file_not_found" => format!("The file was not found: {message}"),
        "invalid_image" => format!("The image could not be read: {message}"),
        "inference_failed" => format!("Inference failed: {message}"),
        "transport_failed" => format!("The request could not be sent: {message}"),
        _ => format!("Worker error ({code}): {message}"),
    }
}

fn start_backend(root: &Path) -> std::io::Result<Box<dyn ModelBackend>> {
    let python = std::env::var("VERDANT_PYTHON")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            let unix = root.join(".venv/bin/python");
            if unix.is_file() {
                unix
            } else {
                root.join(".venv/Scripts/python.exe")
            }
        });
    let script = root.join("ml/inference_worker.py");
    let model = root.join("artifacts/model.keras");
    let model = model.is_file().then_some(model);
    crate::worker::SubprocessBackend::start(&python, &script, model.as_deref())
        .map(|backend| Box::new(backend) as Box<dyn ModelBackend>)
}

/// Find the project so the worker script, model and guidance database are
/// found no matter where the binary starts. `VERDANT_HOME` overrides this.
pub fn project_root() -> PathBuf {
    if let Ok(home) = std::env::var("VERDANT_HOME") {
        return PathBuf::from(home);
    }
    if let Ok(cwd) = std::env::current_dir() {
        if cwd.join("ml/inference_worker.py").is_file() {
            return cwd;
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe
            .parent()
            .and_then(|p| p.parent())
            .and_then(|p| p.parent())
        {
            if dir.join("ml/inference_worker.py").is_file() {
                return dir.to_path_buf();
            }
        }
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

fn decode_preview(path: &Path) -> Result<Preview, String> {
    let image = image::open(path).map_err(|err| err.to_string())?;
    let rgba = image.to_rgba8();
    let (width, height) = rgba.dimensions();
    let frame = image::Frame::new(rgba);
    Ok((
        Arc::new(RenderImage::new(smallvec::smallvec![frame])),
        (width, height),
    ))
}

fn file_name_of(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}
