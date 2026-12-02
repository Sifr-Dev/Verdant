//! Verdant: plant disease identification from leaf photographs.
//!
//! The interface lives in `app`, the model boundary in `backend`, the bundled
//! Python worker in `worker`, and treatment guidance in `guidance`. The binary
//! in `main.rs` only opens the window, so tests can exercise the same code the
//! application runs.

pub mod app;
pub mod backend;
pub mod guidance;
pub mod worker;
