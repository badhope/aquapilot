//! AquaPilot V2 service: persistent experiment queue and HTTP API.
//!
//! The crate is deliberately thin. Model execution is delegated to
//! `aquapilot-model` and `aquapilot-engine`; this layer owns request
//! validation, idempotency, durable status, cancellation flags, and report
//! rendering.

// Axum handlers return this error type directly; keeping the RFC 9457
// problem fields inline is more readable than boxing every handler result.
#![allow(clippy::result_large_err)]
#![recursion_limit = "512"]

pub mod accounts;
pub mod ai;
pub mod alarm;
pub mod analysis;
pub mod anomaly;
pub use benchmarks::{benchmark_reports, BenchmarkItem, BenchmarkReport};
pub mod aas;
pub mod api;
pub mod assets;
pub mod autolab;
pub mod automation;
pub mod benchmarks;
pub mod bsm2_dynamic;
pub mod bsm2_eval;
pub mod bsm2_plant;
pub mod bsm2_risk;
pub mod bsm2_stats;
pub mod bsm2_tea;
pub mod bsm2p;
pub mod calibration;
pub mod dae_init;
pub mod data;
pub mod doctor;
pub mod electro_np;
pub mod energy;
pub mod error;
pub mod estimation;
pub mod field;
pub mod field_watchdog;
pub mod fuzzy;
pub mod gateway;
pub mod industrial;
pub mod interlock;
pub mod metrics;
pub mod mhe;
pub mod ml;
pub mod mlops;
pub mod mpc;
pub mod opcua;
mod openapi;
pub mod planning;
pub mod runner;
pub mod scaling;
pub mod security;
pub mod server;
pub mod standards;
pub mod store;
pub mod study;
pub mod uncertainty;
pub mod watchdog;
pub mod worker;
pub mod workflow;

pub use api::{build_router, AppState};
pub use error::{ApiError, FieldError};
pub use runner::{run, ExperimentRequest, ModelKind, Sample};
pub use server::{serve, ServiceConfig};
pub use store::{CancelOutcome, ExperimentRecord, Store};
