//! ML laboratory: dataset construction, train/validation/test splitting,
//! real model training (Ridge, MLP neural network, Random Forest), evaluation,
//! model registry and inference.
//!
//! Neural-network training uses Hugging Face's `candle` (CPU, pure Rust);
//! linear/tree models use `smartcore`. Datasets are kept as versioned,
//! content-hashed CSV snapshots; every run stores split hashes, hyperparameters,
//! metrics, loss curve, predictions, permutation importance and an artifact so
//! experiments are reproducible and auditable.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::process::Command;
use std::sync::{Arc, OnceLock};

use candle_core::{DType, Device, Tensor, Var};
use candle_nn::{AdamW, Linear, Module, Optimizer, ParamsAdamW};
use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::{RngExt, SeedableRng};
use rand_distr::Distribution;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use smartcore::ensemble::random_forest_regressor::{
    RandomForestRegressor, RandomForestRegressorParameters,
};
use smartcore::linalg::basic::matrix::DenseMatrix;
use smartcore::linear::ridge_regression::{RidgeRegression, RidgeRegressionParameters};

use crate::error::FieldError;
use crate::runner::samples_csv;
use crate::store::{MlDatasetRecord, MlRunRecord, Store};

pub const SOURCE_SYNTHETIC: &str = "synthetic_plant";
pub const SOURCE_UCI: &str = "uci_public";
pub const SOURCE_DATASET: &str = "dataset";
pub const SOURCE_EXPERIMENT: &str = "experiment";
pub const SOURCE_UPLOAD: &str = "upload";

pub const MODELS: &[&str] = &["ridge", "mlp", "random_forest"];
pub const DEVICE_OPTIONS: &[&str] = &["auto", "cpu", "cuda", "metal"];

pub const SYNTHETIC_COLUMNS: &[&str] = &[
    "time_min",
    "flow_m3_h",
    "temperature_c",
    "do_mg_l",
    "kla_d1",
    "mlss_mg_l",
    "srt_d",
    "pac_mg_l",
    "influent_cod",
    "influent_bod",
    "influent_ss",
    "influent_nh4",
    "influent_tn",
    "influent_tp",
    "effluent_cod",
    "effluent_bod",
    "effluent_ss",
    "effluent_nh4",
    "effluent_tn",
    "effluent_tp",
];

#[derive(Debug, Clone)]
pub struct ParsedTable {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<f64>>,
}

// ---------------------------------------------------------------------------
// Device capability probe and adaptive MLP backend selection
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct DeviceCaps {
    backend: Option<&'static str>,
    gpu_available: bool,
    reason: Option<String>,
    hardware: Value,
    compiled_features: Vec<String>,
    cpu_cores: usize,
}

struct ResolvedDevice {
    device: Device,
    info: Value,
}

fn detect_gpu_hardware() -> Value {
    #[cfg(target_os = "macos")]
    {
        return json!({
            "present": true,
            "vendor": "apple",
            "name": "Apple Metal GPU",
            "memory_mb": Value::Null,
            "probe": "macos-target",
        });
    }
    #[cfg(not(target_os = "macos"))]
    {
        if let Ok(output) = Command::new("nvidia-smi")
            .args([
                "--query-gpu=name,memory.total",
                "--format=csv,noheader,nounits",
            ])
            .output()
        {
            if output.status.success() {
                let text = String::from_utf8_lossy(&output.stdout);
                if let Some(line) = text.lines().find(|line| !line.trim().is_empty()) {
                    let mut parts = line.split(',');
                    let name = parts.next().unwrap_or("NVIDIA GPU").trim().to_owned();
                    let memory_mb = parts.next().and_then(|v| v.trim().parse::<f64>().ok());
                    return json!({
                        "present": true,
                        "vendor": "nvidia",
                        "name": name,
                        "memory_mb": memory_mb,
                        "probe": "nvidia-smi",
                    });
                }
            }
        }
        if Path::new("/dev/nvidia0").exists() || Path::new("/proc/driver/nvidia/version").exists() {
            return json!({
                "present": true,
                "vendor": "nvidia",
                "name": "NVIDIA GPU (kernel driver detected; nvidia-smi unavailable)",
                "memory_mb": Value::Null,
                "probe": "driver",
            });
        }
        json!({
            "present": false,
            "vendor": Value::Null,
            "name": Value::Null,
            "memory_mb": Value::Null,
            "probe": "none",
        })
    }
}

#[allow(unused_mut, unused_assignments)]
fn detect_device_caps() -> DeviceCaps {
    let hardware = detect_gpu_hardware();
    let cpu_cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    let mut compiled_features: Vec<String> = Vec::new();
    #[cfg(feature = "ml-cuda")]
    compiled_features.push("cuda".to_owned());
    #[cfg(target_os = "macos")]
    compiled_features.push("metal".to_owned());

    let hardware_present = hardware["present"].as_bool().unwrap_or(false);
    let vendor = hardware["vendor"].as_str().unwrap_or("");
    let gpu_name = hardware["name"].as_str().unwrap_or("GPU");
    let mut backend: Option<&'static str> = None;
    let mut gpu_available = false;
    let mut reason: Option<String> = None;

    #[cfg(feature = "ml-cuda")]
    {
        if hardware_present && vendor == "nvidia" {
            match Device::new_cuda(0) {
                Ok(_) => {
                    backend = Some("cuda");
                    gpu_available = true;
                }
                Err(error) => {
                    reason = Some(format!("CUDA 初始化失败：{error}"));
                }
            }
        } else {
            reason = Some("未检测到 NVIDIA CUDA GPU".to_owned());
        }
    }
    #[cfg(all(not(target_os = "macos"), not(feature = "ml-cuda")))]
    {
        if hardware_present && vendor == "nvidia" {
            reason = Some(format!(
                "检测到 NVIDIA GPU（{gpu_name}），但当前二进制未启用 CUDA 支持；请使用 `cargo build --release --features ml-cuda` 构建 GPU 版"
            ));
        } else {
            reason = Some(
                "未检测到可用的 GPU 加速设备（需要 NVIDIA CUDA GPU；当前为纯 CPU 构建）".to_owned(),
            );
        }
    }
    #[cfg(target_os = "macos")]
    {
        match Device::new_metal(0) {
            Ok(_) => {
                backend = Some("metal");
                gpu_available = true;
                reason = None;
            }
            Err(error) => {
                reason = Some(format!("Metal 初始化失败：{error}"));
                backend = None;
                gpu_available = false;
            }
        }
    }
    if !gpu_available && reason.is_none() {
        reason = Some("未检测到可用的 GPU 加速设备".to_owned());
    }
    DeviceCaps {
        backend,
        gpu_available,
        reason,
        hardware,
        compiled_features,
        cpu_cores,
    }
}

fn device_caps() -> &'static DeviceCaps {
    static CAPS: OnceLock<DeviceCaps> = OnceLock::new();
    CAPS.get_or_init(detect_device_caps)
}

fn backend_label(backend: &str) -> &'static str {
    match backend {
        "cuda" => "CUDA GPU",
        "metal" => "Metal GPU",
        _ => "CPU",
    }
}

fn device_message(caps: &DeviceCaps) -> String {
    if caps.gpu_available {
        let hw = caps.hardware["name"].as_str().unwrap_or("GPU");
        format!(
            "GPU 可用：MLP 将使用 {} 加速（{}）；Ridge / 随机森林固定由 smartcore 在 CPU 执行。",
            backend_label(caps.backend.unwrap_or("cpu")),
            hw
        )
    } else {
        format!(
            "GPU 不可用，MLP 训练将自动降级为 CPU：{}",
            caps.reason
                .as_deref()
                .unwrap_or("未检测到可用的 GPU 加速设备")
        )
    }
}

fn create_accelerator_device(backend: &str) -> Result<Device, String> {
    match backend {
        "cuda" => {
            #[cfg(feature = "ml-cuda")]
            {
                Device::new_cuda(0).map_err(|error| format!("CUDA 初始化失败：{error}"))
            }
            #[cfg(not(feature = "ml-cuda"))]
            {
                Err("当前二进制未启用 CUDA 支持".to_owned())
            }
        }
        "metal" => {
            #[cfg(target_os = "macos")]
            {
                Device::new_metal(0).map_err(|error| format!("Metal 初始化失败：{error}"))
            }
            #[cfg(not(target_os = "macos"))]
            {
                Err("当前平台不支持 Metal".to_owned())
            }
        }
        other => Err(format!("unsupported accelerator `{other}`")),
    }
}

/// Public capability report used by `GET /api/v1/ml/device` and the console.
pub fn device_info() -> Value {
    let caps = device_caps();
    let auto_backend = caps.backend.unwrap_or("cpu");
    let hw_name = caps.hardware["name"].as_str();
    json!({
        "schema": "aquapilot.ml_device.v1",
        "generated_at": now_seconds(),
        "cpu_cores": caps.cpu_cores,
        "hardware": caps.hardware,
        "hardware_present": caps.hardware["present"].as_bool().unwrap_or(false),
        "accelerator_compiled": !caps.compiled_features.is_empty(),
        "compiled_features": caps.compiled_features,
        "gpu_available": caps.gpu_available,
        "auto_backend": auto_backend,
        "auto_backend_label": backend_label(auto_backend),
        "degraded": !caps.gpu_available,
        "reason": caps.reason,
        "message": device_message(caps),
        "gpu_name": hw_name,
        "requested_options": [
            {"value": "auto", "label": "自动：优先 GPU，不可用自动降级 CPU"},
            {"value": "cpu", "label": "仅 CPU"},
            {"value": "cuda", "label": "CUDA GPU（不可用则降级 CPU）"},
            {"value": "metal", "label": "Metal GPU（不可用则降级 CPU）"}
        ],
        "models": {
            "mlp": {
                "runtime": "candle 0.11.1",
                "auto_backend": auto_backend,
                "gpu_available": caps.gpu_available,
                "degraded": !caps.gpu_available,
                "reason": caps.reason
            },
            "ridge": {
                "runtime": "smartcore 0.10.1",
                "device": "cpu",
                "note": "Ridge 岭回归固定由 smartcore 在 CPU 执行"
            },
            "random_forest": {
                "runtime": "smartcore 0.10.1",
                "device": "cpu",
                "note": "随机森林固定由 smartcore 在 CPU 执行"
            }
        },
        "fallback_policy": "请求 auto/GPU 但设备或构建不支持时自动降级为 CPU 训练，并在 metrics.device、报告和控制台明确提示不可用原因。"
    })
}

fn resolve_ml_device(model_kind: &str, requested: Option<&str>) -> Result<ResolvedDevice, String> {
    let requested = requested
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("auto")
        .to_ascii_lowercase();
    if !DEVICE_OPTIONS.contains(&requested.as_str()) {
        return Err("device must be auto, cpu, cuda or metal".to_owned());
    }
    let caps = device_caps();
    let base = |backend_used: &str,
                degraded: bool,
                reason: Option<String>,
                applicable: bool,
                message: String| {
        json!({
            "model_kind": model_kind,
            "requested": requested,
            "backend_used": backend_used,
            "backend_label": backend_label(backend_used),
            "gpu_available": caps.gpu_available,
            "degraded": degraded,
            "applicable": applicable,
            "reason": reason,
            "message": message,
            "hardware": caps.hardware,
            "compiled_features": caps.compiled_features,
            "cpu_cores": caps.cpu_cores,
        })
    };
    if model_kind != "mlp" {
        let explicit_gpu = matches!(requested.as_str(), "cuda" | "metal");
        let (degraded, reason, message) = if explicit_gpu {
            (
                true,
                Some(format!(
                    "{} 不支持 GPU 加速，固定由 smartcore 在 CPU 执行",
                    if model_kind == "ridge" {
                        "Ridge 岭回归"
                    } else {
                        "随机森林"
                    }
                )),
                format!(
                    "请求的 {} 不可用于该模型，已降级为 CPU 训练（Ridge / 随机森林固定使用 CPU）",
                    requested.to_ascii_uppercase()
                ),
            )
        } else if requested == "cpu" {
            (false, None, "已按请求使用 CPU 训练".to_owned())
        } else {
            (
                false,
                if caps.gpu_available {
                    None
                } else {
                    caps.reason.clone()
                },
                format!(
                    "{} 固定由 smartcore 在 CPU 执行；MLP 当前{}",
                    if model_kind == "ridge" {
                        "Ridge 岭回归"
                    } else {
                        "随机森林"
                    },
                    if caps.gpu_available {
                        "可使用 GPU 加速"
                    } else {
                        "无可用 GPU（自动降级 CPU）"
                    }
                ),
            )
        };
        return Ok(ResolvedDevice {
            device: Device::Cpu,
            info: base("cpu", degraded, reason, false, message),
        });
    }

    let mut backend_used = "cpu";
    let mut degraded = false;
    let mut reason: Option<String> = None;
    let device = match requested.as_str() {
        "cpu" => Device::Cpu,
        "auto" => {
            if caps.gpu_available {
                let backend = caps.backend.unwrap_or("cpu");
                match create_accelerator_device(backend) {
                    Ok(device) => {
                        backend_used = backend;
                        device
                    }
                    Err(error) => {
                        degraded = true;
                        reason = Some(format!("GPU 初始化失败：{error}"));
                        Device::Cpu
                    }
                }
            } else {
                degraded = true;
                reason = caps
                    .reason
                    .clone()
                    .or_else(|| Some("未检测到可用的 GPU 加速设备".to_owned()));
                Device::Cpu
            }
        }
        "cuda" | "metal" => {
            let wanted = requested.as_str();
            if caps.gpu_available && caps.backend == Some(wanted) {
                match create_accelerator_device(wanted) {
                    Ok(device) => {
                        backend_used = wanted;
                        device
                    }
                    Err(error) => {
                        degraded = true;
                        reason = Some(format!(
                            "{} 初始化失败：{error}",
                            wanted.to_ascii_uppercase()
                        ));
                        Device::Cpu
                    }
                }
            } else {
                degraded = true;
                let detail =
                    if caps.gpu_available && caps.backend.is_some() && caps.backend != Some(wanted)
                    {
                        format!(
                            "当前设备/构建可用 {}，不支持请求的 {}；已自动降级为 CPU 训练",
                            backend_label(caps.backend.unwrap_or("cpu")),
                            wanted.to_ascii_uppercase()
                        )
                    } else {
                        format!(
                            "请求 {} 不可用：{}；已自动降级为 CPU 训练",
                            wanted.to_ascii_uppercase(),
                            caps.reason
                                .as_deref()
                                .unwrap_or("未检测到可用的 GPU 加速设备")
                        )
                    };
                reason = Some(detail);
                Device::Cpu
            }
        }
        _ => return Err("device must be auto, cpu, cuda or metal".to_owned()),
    };
    let message = if degraded {
        format!(
            "GPU 不可用，已自动降级为 CPU 训练：{}",
            reason.as_deref().unwrap_or("未检测到可用的 GPU 加速设备")
        )
    } else if backend_used == "cpu" {
        "已按请求使用 CPU 训练".to_owned()
    } else {
        format!("MLP 使用 {} 加速训练", backend_label(backend_used))
    };
    Ok(ResolvedDevice {
        device,
        info: base(backend_used, degraded, reason, true, message),
    })
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MlDatasetRequest {
    pub name: String,
    pub source: String,
    #[serde(default)]
    pub dataset_id: Option<String>,
    #[serde(default)]
    pub experiment_id: Option<String>,
    #[serde(default)]
    pub csv: Option<String>,
    #[serde(default)]
    pub rows: Option<usize>,
    #[serde(default)]
    pub seed: Option<u64>,
}

fn default_train() -> f64 {
    0.70
}
fn default_val() -> f64 {
    0.15
}
fn default_test() -> f64 {
    0.15
}
fn default_seed() -> u64 {
    42
}
fn default_order() -> String {
    "chronological".to_owned()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SplitSpec {
    #[serde(default = "default_train")]
    pub train: f64,
    #[serde(default = "default_val")]
    pub val: f64,
    #[serde(default = "default_test")]
    pub test: f64,
    #[serde(default = "default_seed")]
    pub seed: u64,
    #[serde(default = "default_order")]
    pub order: String,
}

impl Default for SplitSpec {
    fn default() -> Self {
        Self {
            train: 0.70,
            val: 0.15,
            test: 0.15,
            seed: 42,
            order: "chronological".to_owned(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelParams {
    #[serde(default)]
    pub alpha: Option<f64>,
    #[serde(default)]
    pub hidden_layers: Option<Vec<usize>>,
    #[serde(default)]
    pub learning_rate: Option<f64>,
    #[serde(default)]
    pub epochs: Option<usize>,
    #[serde(default)]
    pub l2: Option<f64>,
    #[serde(default)]
    pub n_trees: Option<usize>,
    #[serde(default)]
    pub max_depth: Option<usize>,
    #[serde(default)]
    pub min_samples_leaf: Option<usize>,
    /// MLP training device policy: auto (default, GPU when usable else CPU),
    /// cpu, cuda or metal. Unavailable GPU requests degrade to CPU and report why.
    #[serde(default)]
    pub device: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MlRunRequest {
    #[serde(default)]
    pub name: String,
    pub dataset_id: String,
    pub target: String,
    pub features: Vec<String>,
    pub model_kind: String,
    #[serde(default)]
    pub model_name: String,
    #[serde(default)]
    pub params: ModelParams,
    #[serde(default)]
    pub split: SplitSpec,
}

// ---------------------------------------------------------------------------
// CSV / table utilities

pub fn table_to_csv(columns: &[String], rows: &[Vec<f64>]) -> String {
    let header: Vec<&str> = columns.iter().map(String::as_str).collect();
    let records: Vec<Vec<String>> = rows
        .iter()
        .map(|row| {
            row.iter()
                .map(|v| {
                    if v.is_finite() {
                        format_number(*v)
                    } else {
                        String::new()
                    }
                })
                .collect()
        })
        .collect();
    crate::data::csv_text(&header, records)
}

fn format_number(value: f64) -> String {
    if value == 0.0 {
        return "0".to_owned();
    }
    let abs = value.abs();
    if (1e-4..1e9).contains(&abs) {
        let mut s = format!("{value:.6}");
        if s.contains('.') {
            while s.ends_with('0') {
                s.pop();
            }
            if s.ends_with('.') {
                s.pop();
            }
        }
        s
    } else {
        format!("{value:.8e}")
    }
}

/// Parse a generic numeric CSV. Empty cells become NaN (filtered later per
/// selected target/features). Non-numeric non-empty cells are rejected with row/column info.
pub fn parse_numeric_csv(csv: &str, max_rows: usize) -> Result<ParsedTable, String> {
    let csv = csv.trim_start_matches('\u{feff}');
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(true)
        .flexible(false)
        .comment(Some(b'#'))
        .from_reader(csv.as_bytes());
    let headers = reader
        .headers()
        .map_err(|error| format!("invalid CSV header: {error}"))?
        .clone();
    let columns: Vec<String> = headers.iter().map(|h| h.trim().to_owned()).collect();
    if columns.len() < 2 {
        return Err("CSV must contain at least two numeric columns".to_owned());
    }
    if columns.len() > 96 {
        return Err("CSV has more than 96 columns; split the dataset before training".to_owned());
    }
    if columns.iter().any(|c| c.is_empty()) {
        return Err("CSV header contains an empty column name".to_owned());
    }
    let mut seen = HashSet::new();
    for c in &columns {
        if !seen.insert(c.as_str()) {
            return Err(format!("duplicate column `{c}` in CSV header"));
        }
    }
    let mut rows = Vec::new();
    for (row_index, record) in reader.records().enumerate() {
        let record = record.map_err(|error| format!("CSV row {}: {error}", row_index + 2))?;
        if record.iter().all(|v| v.trim().is_empty()) {
            continue;
        }
        if rows.len() >= max_rows {
            return Err(format!(
                "dataset has more than {max_rows} rows; downsample or split it"
            ));
        }
        let mut row = Vec::with_capacity(columns.len());
        for (col_index, raw) in record.iter().enumerate() {
            let text = raw.trim();
            if text.is_empty()
                || text.eq_ignore_ascii_case("na")
                || text.eq_ignore_ascii_case("nan")
                || text.eq_ignore_ascii_case("null")
            {
                row.push(f64::NAN);
                continue;
            }
            let value: f64 = text.parse().map_err(|_| {
                format!(
                    "non-numeric value `{text}` at row {} column `{}`",
                    row_index + 2,
                    columns.get(col_index).map(String::as_str).unwrap_or("?")
                )
            })?;
            if !value.is_finite() {
                row.push(f64::NAN);
            } else {
                row.push(value);
            }
        }
        if row.len() != columns.len() {
            return Err(format!(
                "row {} has {} fields, header has {}",
                row_index + 2,
                row.len(),
                columns.len()
            ));
        }
        rows.push(row);
    }
    if rows.is_empty() {
        return Err("CSV has no data rows".to_owned());
    }
    Ok(ParsedTable { columns, rows })
}

pub fn table_from_record(record: &MlDatasetRecord) -> Result<ParsedTable, String> {
    parse_numeric_csv(&record.csv_text, 20000)
}

/// Generate a clearly-labelled synthetic wastewater plant dataset. The response
/// is nonlinear (DO/SRT/temperature/PAC interactions) so ML models have real
/// structure to learn; it is demo/test data, not a real plant record.
pub fn synthetic_plant_table(rows: usize, seed: u64) -> Result<ParsedTable, String> {
    let rows = rows.clamp(120, 5000);
    let mut rng = StdRng::seed_from_u64(seed);
    let mut data_rows = Vec::with_capacity(rows);
    let mut w = 0.0_f64;
    for i in 0..rows {
        w += 0.035;
        let diurnal = (w + seed as f64 * 0.01).sin();
        // Stationary operating-condition variation (multiple short cycles + jitter) so a
        // chronological test split is not forced to extrapolate an unseen season.
        let seasonal = 0.55 * ((i as f64 * 0.117 + seed as f64 * 0.07).sin())
            + 0.45 * rng.random_range(-0.75..0.75);
        let flow = (860.0 + 150.0 * diurnal + 55.0 * seasonal + rng.random_range(-25.0..25.0))
            .clamp(420.0, 1350.0);
        let temperature = (19.5 + 6.5 * seasonal + rng.random_range(-0.6..0.6)).clamp(8.0, 29.0);
        let do_set = (2.0 + 0.45 * diurnal + rng.random_range(-0.25..0.25)).clamp(0.5, 3.8);
        let kla = (120.0 + 45.0 * do_set + 12.0 * diurnal + rng.random_range(-12.0..12.0))
            .clamp(40.0, 320.0);
        let mlss = (3100.0 + 650.0 * diurnal + 420.0 * seasonal + rng.random_range(-180.0..180.0))
            .clamp(1500.0, 5200.0);
        let srt = (14.0 + 3.0 * seasonal + rng.random_range(-1.2..1.2)).clamp(6.0, 24.0);
        let pac = (18.0 + 9.0 * diurnal + rng.random_range(-5.0..5.0)).clamp(0.0, 45.0);

        let inf_cod = (430.0 + 95.0 * diurnal + 55.0 * seasonal + rng.random_range(-35.0..35.0))
            .clamp(180.0, 760.0);
        let inf_bod = (inf_cod * (0.43 + rng.random_range(-0.035..0.035))).clamp(80.0, 360.0);
        let inf_ss = (inf_cod * (0.52 + rng.random_range(-0.06..0.06))).clamp(100.0, 460.0);
        let inf_nh4 =
            (31.0 + 7.0 * diurnal + 4.5 * seasonal + rng.random_range(-2.4..2.4)).clamp(12.0, 55.0);
        let inf_tn = (inf_nh4 * 1.38 + 4.5 + rng.random_range(-2.0..2.0)).clamp(18.0, 80.0);
        let inf_tp = (4.4 + 1.1 * diurnal + rng.random_range(-0.55..0.55)).clamp(1.8, 8.5);

        // Nonlinear process-response surface (illustrative but plausible).
        let temp_factor = ((temperature - 12.0) / 14.0).clamp(0.15, 1.25);
        let do_factor = (do_set / 2.0).clamp(0.25, 1.9);
        let srt_factor = (srt / 14.0).clamp(0.45, 1.55);
        let mlss_factor = (mlss / 3200.0).clamp(0.5, 1.6);
        let cod_removal = (0.76
            + 0.075 * (srt_factor - 1.0)
            + 0.055 * (do_factor - 1.0).tanh()
            + 0.035 * (temp_factor - 1.0)
            + 0.04 * (pac / 40.0))
            .clamp(0.55, 0.95);
        let effluent_cod =
            (inf_cod * (1.0 - cod_removal) * 1.08 + 9.0 + rng.random_range(-3.0..3.0))
                .clamp(8.0, 120.0);
        let effluent_bod =
            (inf_bod * (1.0 - cod_removal * 0.96) * 0.85 + 3.0 + rng.random_range(-1.8..1.8))
                .clamp(2.0, 60.0);

        let settle = (0.88
            + 0.055 * (srt_factor - 1.0)
            + 0.04 * do_factor.ln().max(-0.8)
            + 0.03 * (mlss_factor - 1.0))
            .clamp(0.6, 0.97);
        let effluent_ss =
            (inf_ss * (1.0 - settle) * 0.42 + mlss * 0.0045 + 2.0 + rng.random_range(-1.2..1.2))
                .clamp(1.5, 45.0);

        let nitrif = (0.42
            + 0.38 * (do_factor - 0.35).max(0.0) / 1.4
            + 0.22 * (srt_factor - 0.6)
            + 0.16 * (temp_factor - 0.7))
            .clamp(0.08, 1.0);
        let effluent_nh4 =
            (inf_nh4 * (1.0 - nitrif) * 0.95 + 2.2 + rng.random_range(-0.9..0.9)).clamp(0.5, 32.0);
        // Denitrification peaks at moderate DO (non-monotonic), so a nonlinear model shines.
        let denit = (0.40
            + 0.36 * (-((do_set - 1.15) / 0.85).powi(2)).exp()
            + 0.10 * (1.0 - (inf_cod / 760.0)))
            .clamp(0.15, 0.9);
        let effluent_tn = ((effluent_nh4 + 0.45 * nitrif.max(0.2) * inf_tn * (1.0 - denit)) * 0.93
            + 1.8
            + rng.random_range(-0.8..0.8))
        .clamp(1.5, 42.0);
        let tp_removal = (0.35
            + 0.38 * (pac / 45.0)
            + 0.12 * (do_factor - 0.4).max(0.0) / 1.4
            + 0.10 * (1.0 - (inf_cod / 760.0)))
            .clamp(0.10, 0.93);
        let effluent_tp =
            (inf_tp * (1.0 - tp_removal) * 0.55 + 0.15 + rng.random_range(-0.08..0.08))
                .clamp(0.05, 5.5);

        let mut row = vec![
            (i as f64) * 30.0,
            round2(flow),
            round2(temperature),
            round2(do_set),
            round2(kla),
            round2(mlss),
            round2(srt),
            round2(pac),
            round2(inf_cod),
            round2(inf_bod),
            round2(inf_ss),
            round2(inf_nh4),
            round2(inf_tn),
            round2(inf_tp),
            round3(effluent_cod),
            round3(effluent_bod),
            round3(effluent_ss),
            round3(effluent_nh4),
            round3(effluent_tn),
            round3(effluent_tp),
        ];
        debug_assert_eq!(row.len(), SYNTHETIC_COLUMNS.len());
        if i == 0 {
            // keep first row deterministic shape
            row[0] = 0.0;
        }
        data_rows.push(row);
    }
    Ok(ParsedTable {
        columns: SYNTHETIC_COLUMNS.iter().map(|s| (*s).to_owned()).collect(),
        rows: data_rows,
    })
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}
fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

pub fn summarize_table(table: &ParsedTable) -> Value {
    let mut stats = Vec::with_capacity(table.columns.len());
    for (ci, name) in table.columns.iter().enumerate() {
        let vals: Vec<f64> = table
            .rows
            .iter()
            .filter_map(|row| row.get(ci).copied().filter(|v| v.is_finite()))
            .collect();
        let n = vals.len();
        let missing = table.rows.len().saturating_sub(n);
        let (mean, std, min, max, median, p95) = if n == 0 {
            (None, None, None, None, None, None)
        } else {
            let sum: f64 = vals.iter().sum();
            let mean = sum / n as f64;
            let var: f64 = vals.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n.max(1) as f64;
            let mut sorted = vals.clone();
            sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            let median = sorted[n / 2];
            let p95 = sorted[((n as f64 * 0.95).ceil() as usize)
                .saturating_sub(1)
                .min(n - 1)];
            (
                Some(round6(mean)),
                Some(round6(var.sqrt())),
                Some(round6(sorted[0])),
                Some(round6(sorted[n - 1])),
                Some(round6(median)),
                Some(round6(p95)),
            )
        };
        stats.push(json!({
            "name": name,
            "count": n,
            "missing": missing,
            "mean": mean,
            "std": std,
            "min": min,
            "max": max,
            "median": median,
            "p95": p95,
            "kind": if n > 0 && vals.iter().all(|v| (*v - v.round()).abs() < 1e-9) && vals.iter().all(|v| v.abs() <= 20.0) { "categorical" } else { "numeric" },
        }));
    }
    let preview: Vec<Value> = table
        .rows
        .iter()
        .take(12)
        .map(|row| {
            let mut obj = serde_json::Map::new();
            for (ci, name) in table.columns.iter().enumerate() {
                obj.insert(
                    name.clone(),
                    match row.get(ci).copied().filter(|v| v.is_finite()) {
                        Some(v) => json!(round6(v)),
                        None => Value::Null,
                    },
                );
            }
            Value::Object(obj)
        })
        .collect();
    json!({
        "stats": stats,
        "preview": preview,
        "row_count": table.rows.len(),
        "column_count": table.columns.len(),
        "missing_cells": table.rows.iter().flatten().filter(|v| !v.is_finite()).count(),
    })
}

fn round6(v: f64) -> f64 {
    (v * 1_000_000.0).round() / 1_000_000.0
}

pub fn dataset_view(record: &MlDatasetRecord, include_preview: bool) -> Value {
    let columns: Value = serde_json::from_str(&record.columns_json).unwrap_or_else(|_| json!([]));
    let mut summary: Value =
        serde_json::from_str(&record.summary_json).unwrap_or_else(|_| json!({}));
    if !include_preview {
        if let Some(obj) = summary.as_object_mut() {
            obj.remove("preview");
        }
    }
    json!({
        "id": record.id,
        "name": record.name,
        "source": record.source,
        "sha256": record.sha256,
        "row_count": record.row_count,
        "columns": columns,
        "summary": summary,
        "created_at": record.created_at,
        "csv_url": format!("/api/v1/ml/datasets/{}/csv", record.id),
    })
}

/// Build a dataset record from a request. Returns `(columns, rows, sha256, note)`.
pub fn build_dataset_table(
    store: &Store,
    request: &MlDatasetRequest,
) -> Result<(ParsedTable, String), Vec<FieldError>> {
    let name = request.name.trim();
    let mut errors = Vec::new();
    if name.is_empty() || name.chars().count() > 120 {
        errors.push(FieldError {
            field: "name".to_owned(),
            code: if name.is_empty() { "empty" } else { "too_long" }.to_owned(),
            detail: "dataset name must be 1-120 characters".to_owned(),
        });
    }
    let source = request.source.trim();
    let (table, note) = match source {
        SOURCE_SYNTHETIC => {
            let rows = request.rows.unwrap_or(900);
            let seed = request.seed.unwrap_or(42);
            match synthetic_plant_table(rows, seed) {
                Ok(table) => (
                    table,
                    "合成示例：按典型 A2O 工艺响应关系（DO/SRT/温度/MLSS/PAC 非线性）生成，仅用于演示训练/测试流程，不代表任何真实污水厂运行记录。".to_owned(),
                ),
                Err(message) => {
                    errors.push(FieldError { field: "rows".to_owned(), code: "invalid".to_owned(), detail: message });
                    (ParsedTable { columns: vec![], rows: vec![] }, String::new())
                }
            }
        }
        SOURCE_UCI => {
            match crate::data::parse_dataset(crate::data::public_case_csv(), &HashMap::new())
                .and_then(|parsed| parse_numeric_csv(&parsed.normalized_csv, 20000))
            {
                Ok(table) => {
                    let note = format!("UCI 公开污水厂数据集（30 天日尺度，{} 行，经单位归一化）；字段仅含 minute/flow/cod/bod/ss/ph。真实公开数据，可用作基线回归或数据体检。", table.rows.len());
                    (table, note)
                }
                Err(message) => {
                    errors.push(FieldError {
                        field: "source".to_owned(),
                        code: "invalid_public".to_owned(),
                        detail: message,
                    });
                    (
                        ParsedTable {
                            columns: vec![],
                            rows: vec![],
                        },
                        String::new(),
                    )
                }
            }
        }
        SOURCE_DATASET => {
            let Some(id) = request.dataset_id.as_deref() else {
                errors.push(FieldError {
                    field: "dataset_id".to_owned(),
                    code: "required".to_owned(),
                    detail: "dataset source requires dataset_id".to_owned(),
                });
                return Err(errors);
            };
            match store.get_dataset(id) {
                Ok(Some(record)) => match parse_numeric_csv(&record.csv_text, 20000) {
                    Ok(table) => {
                        let note = format!(
                            "来自数据体检数据集 `{}`（{} 行，sha256 {}…）；已做单位归一化。",
                            record.name,
                            record.row_count,
                            record.sha256_prefix()
                        );
                        (table, note)
                    }
                    Err(message) => {
                        errors.push(FieldError {
                            field: "dataset_id".to_owned(),
                            code: "invalid_csv".to_owned(),
                            detail: message,
                        });
                        (
                            ParsedTable {
                                columns: vec![],
                                rows: vec![],
                            },
                            String::new(),
                        )
                    }
                },
                Ok(None) => {
                    errors.push(FieldError {
                        field: "dataset_id".to_owned(),
                        code: "not_found".to_owned(),
                        detail: format!("dataset `{id}` not found"),
                    });
                    return Err(errors);
                }
                Err(error) => {
                    errors.push(FieldError {
                        field: "dataset_id".to_owned(),
                        code: "store_error".to_owned(),
                        detail: error.to_string(),
                    });
                    return Err(errors);
                }
            }
        }
        SOURCE_EXPERIMENT => {
            let Some(id) = request.experiment_id.as_deref() else {
                errors.push(FieldError {
                    field: "experiment_id".to_owned(),
                    code: "required".to_owned(),
                    detail: "experiment source requires experiment_id".to_owned(),
                });
                return Err(errors);
            };
            match store.get(id) {
                Ok(Some(record)) => {
                    let samples: Vec<crate::runner::Sample> = record
                        .samples_json
                        .as_deref()
                        .and_then(|raw| serde_json::from_str(raw).ok())
                        .unwrap_or_default();
                    if samples.is_empty() {
                        errors.push(FieldError {
                            field: "experiment_id".to_owned(),
                            code: "no_samples".to_owned(),
                            detail: "experiment has no recorded samples yet or is not finished"
                                .to_owned(),
                        });
                        return Err(errors);
                    }
                    let csv = samples_csv(&samples);
                    match parse_numeric_csv(&csv, 20000) {
                        Ok(table) => {
                            let note = format!("来自实验 `{}`（{}，{} 个采样点）的 samples.csv；包含分钟级出水指标，可用于时序预测或跨实验对照。", record.name, record.id, samples.len());
                            (table, note)
                        }
                        Err(message) => {
                            errors.push(FieldError {
                                field: "experiment_id".to_owned(),
                                code: "invalid_samples".to_owned(),
                                detail: message,
                            });
                            (
                                ParsedTable {
                                    columns: vec![],
                                    rows: vec![],
                                },
                                String::new(),
                            )
                        }
                    }
                }
                Ok(None) => {
                    errors.push(FieldError {
                        field: "experiment_id".to_owned(),
                        code: "not_found".to_owned(),
                        detail: format!("experiment `{id}` not found"),
                    });
                    return Err(errors);
                }
                Err(error) => {
                    errors.push(FieldError {
                        field: "experiment_id".to_owned(),
                        code: "store_error".to_owned(),
                        detail: error.to_string(),
                    });
                    return Err(errors);
                }
            }
        }
        SOURCE_UPLOAD => {
            let Some(csv) = request.csv.as_deref() else {
                errors.push(FieldError {
                    field: "csv".to_owned(),
                    code: "required".to_owned(),
                    detail: "upload source requires csv".to_owned(),
                });
                return Err(errors);
            };
            if csv.trim().is_empty() {
                errors.push(FieldError {
                    field: "csv".to_owned(),
                    code: "empty".to_owned(),
                    detail: "csv is empty".to_owned(),
                });
                return Err(errors);
            }
            match parse_numeric_csv(csv, 20000) {
                Ok(table) => (
                    table,
                    "操作员上传的数值 CSV；仅保留数值列，空值在训练时按所选字段做完整案例分析。"
                        .to_owned(),
                ),
                Err(message) => {
                    errors.push(FieldError {
                        field: "csv".to_owned(),
                        code: "invalid_csv".to_owned(),
                        detail: message,
                    });
                    return Err(errors);
                }
            }
        }
        other => {
            errors.push(FieldError { field: "source".to_owned(), code: "unknown".to_owned(), detail: format!("unknown source `{other}`; expected synthetic_plant, uci_public, dataset, experiment or upload") });
            return Err(errors);
        }
    };
    if !errors.is_empty() {
        return Err(errors);
    }
    // Basic guard: need at least 20 rows and at least 2 finite columns for ML.
    if table.rows.len() < 20 {
        errors.push(FieldError {
            field: "source".to_owned(),
            code: "too_few_rows".to_owned(),
            detail: format!(
                "dataset has {} rows; at least 20 are required for train/val/test splitting",
                table.rows.len()
            ),
        });
    }
    let usable_cols = table
        .columns
        .iter()
        .enumerate()
        .filter(|(ci, _)| {
            table
                .rows
                .iter()
                .filter(|r| r.get(*ci).copied().is_some_and(f64::is_finite))
                .count()
                >= 20
        })
        .count();
    if usable_cols < 2 {
        errors.push(FieldError {
            field: "source".to_owned(),
            code: "too_few_columns".to_owned(),
            detail: "dataset needs at least two numeric columns with 20+ valid values".to_owned(),
        });
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    Ok((table, note))
}

trait ShaPrefix {
    fn sha256_prefix(&self) -> String;
}
impl ShaPrefix for crate::store::DatasetRecord {
    fn sha256_prefix(&self) -> String {
        hex::encode(Sha256::digest(self.csv_text.as_bytes()))
            .chars()
            .take(12)
            .collect()
    }
}

pub fn make_ml_dataset_record(
    name: &str,
    source: &str,
    table: &ParsedTable,
    note: String,
) -> MlDatasetRecord {
    let csv_text = table_to_csv(&table.columns, &table.rows);
    let sha256 = hex::encode(Sha256::digest(csv_text.as_bytes()));
    let mut summary = summarize_table(table);
    if let Some(obj) = summary.as_object_mut() {
        obj.insert("note".to_owned(), json!(note));
    }
    MlDatasetRecord {
        id: format!("mlds-{}", uuid::Uuid::new_v4().simple()),
        name: name.trim().to_owned(),
        source: source.to_owned(),
        sha256,
        row_count: table.rows.len() as i64,
        columns_json: serde_json::to_string(&table.columns).unwrap_or_else(|_| "[]".to_owned()),
        summary_json: summary.to_string(),
        csv_text,
        created_at: now_seconds(),
    }
}

fn now_seconds() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

// ---------------------------------------------------------------------------
// Splitting

#[derive(Debug, Clone)]
pub struct SplitIndices {
    pub train: Vec<usize>,
    pub val: Vec<usize>,
    pub test: Vec<usize>,
}

pub fn validate_split(split: &SplitSpec) -> Result<(), Vec<FieldError>> {
    let mut errors = Vec::new();
    let mut field = |name: &str, code: &str, detail: String| {
        errors.push(FieldError {
            field: name.to_owned(),
            code: code.to_owned(),
            detail,
        });
    };
    if !split.train.is_finite() || !split.val.is_finite() || !split.test.is_finite() {
        field(
            "split",
            "invalid",
            "split ratios must be finite numbers".to_owned(),
        );
    } else {
        for (name, v) in [
            ("train", split.train),
            ("val", split.val),
            ("test", split.test),
        ] {
            if v < 0.05 || v > 0.90 {
                field(
                    &format!("split.{name}"),
                    "range",
                    "ratio must be within 0.05..0.90".to_owned(),
                );
            }
        }
        let sum = split.train + split.val + split.test;
        if (sum - 1.0).abs() > 1e-6 {
            field(
                "split",
                "sum",
                format!("train + val + test must equal 1.0 (got {sum:.4})"),
            );
        }
    }
    if !matches!(split.order.as_str(), "chronological" | "random") {
        field(
            "split.order",
            "enum",
            "order must be chronological or random".to_owned(),
        );
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

pub fn split_indices(n: usize, split: &SplitSpec) -> Result<SplitIndices, String> {
    validate_split(split).map_err(|errors| {
        errors
            .into_iter()
            .map(|e| e.detail)
            .collect::<Vec<_>>()
            .join("; ")
    })?;
    if n < 24 {
        return Err(format!(
            "need at least 24 complete rows for train/val/test, got {n}"
        ));
    }
    let n_train = ((n as f64 * split.train).floor() as usize).max(1);
    let n_val = ((n as f64 * split.val).floor() as usize).max(1);
    let n_test = ((n as f64 * split.test).floor() as usize).max(1);
    if n_train + n_val + n_test > n {
        return Err(format!(
            "split needs {n_train}+{n_val}+{n_test} rows but only {n} complete rows are available"
        ));
    }
    let mut indices: Vec<usize> = (0..n).collect();
    if split.order == "random" {
        let mut rng = StdRng::seed_from_u64(split.seed);
        indices.shuffle(&mut rng);
    }
    let test_start = n_train + n_val;
    let test_end = test_start + n_test;
    Ok(SplitIndices {
        train: indices[..n_train].to_vec(),
        val: indices[n_train..test_start].to_vec(),
        test: indices[test_start..test_end].to_vec(),
    })
}

// ---------------------------------------------------------------------------
// Validation & API helpers

pub fn validate_run_request(
    table: &ParsedTable,
    request: &MlRunRequest,
) -> Result<(), Vec<FieldError>> {
    let mut errors = Vec::new();
    if !MODELS.contains(&request.model_kind.as_str()) {
        errors.push(FieldError {
            field: "model_kind".to_owned(),
            code: "enum".to_owned(),
            detail: "model_kind must be ridge, mlp or random_forest".to_owned(),
        });
    }
    let colset: HashSet<&str> = table.columns.iter().map(String::as_str).collect();
    if !colset.contains(request.target.as_str()) {
        errors.push(FieldError {
            field: "target".to_owned(),
            code: "not_found".to_owned(),
            detail: format!("target column `{}` not found", request.target),
        });
    }
    if request.features.is_empty() || request.features.len() > 40 {
        errors.push(FieldError {
            field: "features".to_owned(),
            code: "range".to_owned(),
            detail: "select 1-40 feature columns".to_owned(),
        });
    }
    let mut seen = HashSet::new();
    for feature in &request.features {
        if feature == &request.target {
            errors.push(FieldError {
                field: "features".to_owned(),
                code: "leakage".to_owned(),
                detail: "target column cannot also be a feature".to_owned(),
            });
        }
        if !colset.contains(feature.as_str()) {
            errors.push(FieldError {
                field: "features".to_owned(),
                code: "not_found".to_owned(),
                detail: format!("feature column `{feature}` not found"),
            });
        }
        if !seen.insert(feature.as_str()) {
            errors.push(FieldError {
                field: "features".to_owned(),
                code: "duplicate".to_owned(),
                detail: format!("duplicate feature `{feature}`"),
            });
        }
    }
    if let Err(mut split_errors) = validate_split(&request.split) {
        errors.append(&mut split_errors);
    }
    if let Some(device) = &request.params.device {
        let normalized = device.trim().to_ascii_lowercase();
        if normalized.is_empty() || !DEVICE_OPTIONS.contains(&normalized.as_str()) {
            errors.push(FieldError {
                field: "params.device".to_owned(),
                code: "enum".to_owned(),
                detail: "device must be auto, cpu, cuda or metal".to_owned(),
            });
        }
    }
    match request.model_kind.as_str() {
        "ridge" => {
            if let Some(a) = request.params.alpha {
                if !a.is_finite() || a < 0.0 || a > 1e6 {
                    errors.push(FieldError {
                        field: "params.alpha".to_owned(),
                        code: "range".to_owned(),
                        detail: "alpha must be within 0..1e6".to_owned(),
                    });
                }
            }
        }
        "mlp" => {
            if let Some(layers) = &request.params.hidden_layers {
                if layers.is_empty()
                    || layers.len() > 4
                    || layers.iter().any(|h| *h == 0 || *h > 256)
                {
                    errors.push(FieldError {
                        field: "params.hidden_layers".to_owned(),
                        code: "range".to_owned(),
                        detail: "hidden_layers must be 1-4 layers with 1-256 units each".to_owned(),
                    });
                }
            }
            if let Some(lr) = request.params.learning_rate {
                if !lr.is_finite() || lr < 1e-5 || lr > 1.0 {
                    errors.push(FieldError {
                        field: "params.learning_rate".to_owned(),
                        code: "range".to_owned(),
                        detail: "learning_rate must be within 1e-5..1.0".to_owned(),
                    });
                }
            }
            if let Some(epochs) = request.params.epochs {
                if !(5..=1000).contains(&epochs) {
                    errors.push(FieldError {
                        field: "params.epochs".to_owned(),
                        code: "range".to_owned(),
                        detail: "epochs must be within 5..1000".to_owned(),
                    });
                }
            }
            if let Some(l2) = request.params.l2 {
                if !l2.is_finite() || !(0.0..=0.5).contains(&l2) {
                    errors.push(FieldError {
                        field: "params.l2".to_owned(),
                        code: "range".to_owned(),
                        detail: "l2 must be within 0..0.5".to_owned(),
                    });
                }
            }
        }
        "random_forest" => {
            if let Some(n) = request.params.n_trees {
                if !(1..=300).contains(&n) {
                    errors.push(FieldError {
                        field: "params.n_trees".to_owned(),
                        code: "range".to_owned(),
                        detail: "n_trees must be within 1..300".to_owned(),
                    });
                }
            }
            if let Some(depth) = request.params.max_depth {
                if depth == 0 || depth > 64 {
                    errors.push(FieldError {
                        field: "params.max_depth".to_owned(),
                        code: "range".to_owned(),
                        detail: "max_depth must be within 1..64".to_owned(),
                    });
                }
            }
        }
        _ => {}
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

pub fn run_view(record: &MlRunRecord) -> Value {
    let parse = |raw: &Option<String>| -> Value {
        raw.as_deref()
            .and_then(|s| serde_json::from_str(s).ok())
            .unwrap_or(Value::Null)
    };
    let metrics = parse(&record.metrics_json);
    let device = metrics.get("device").cloned().unwrap_or(Value::Null);
    json!({
        "id": record.id,
        "name": record.name,
        "dataset_id": record.dataset_id,
        "model_name": record.model_name,
        "model_kind": record.model_kind,
        "status": record.status,
        "target": record.target,
        "features": parse(&Some(record.features_json.clone())),
        "split": parse(&Some(record.split_json.clone())),
        "params": parse(&Some(record.params_json.clone())),
        "metrics": metrics,
        "device": device,
        "curve": parse(&record.curve_json),
        "predictions": parse(&record.predictions_json),
        "importance": parse(&record.importance_json),
        "stage": record.stage,
        "created_at": record.created_at,
        "started_at": record.started_at,
        "finished_at": record.finished_at,
        "actor": record.actor,
        "error": record.error,
        "has_artifact": record.artifact_json.is_some(),
        "report_url": format!("/api/v1/ml/runs/{}/report.md", record.id),
        "predict_url": format!("/api/v1/ml/runs/{}/predict", record.id),
    })
}

pub fn normalize_model_name(request: &MlRunRequest) -> String {
    if !request.model_name.trim().is_empty() {
        return request.model_name.trim().chars().take(80).collect();
    }
    format!("{}-{}", request.target, request.model_kind)
}

pub fn create_queued_run(
    store: &Store,
    request: &MlRunRequest,
    actor: &str,
) -> Result<MlRunRecord, Vec<FieldError>> {
    let mut errors = Vec::new();
    let dataset = match store.get_ml_dataset(&request.dataset_id) {
        Ok(Some(record)) => Some(record),
        Ok(None) => {
            errors.push(FieldError {
                field: "dataset_id".to_owned(),
                code: "not_found".to_owned(),
                detail: format!("ML dataset `{}` not found", request.dataset_id),
            });
            None
        }
        Err(error) => {
            errors.push(FieldError {
                field: "dataset_id".to_owned(),
                code: "store_error".to_owned(),
                detail: error.to_string(),
            });
            None
        }
    };
    if let Some(dataset) = &dataset {
        match table_from_record(dataset) {
            Ok(table) => {
                if let Err(mut request_errors) = validate_run_request(&table, request) {
                    errors.append(&mut request_errors);
                } else {
                    // Check complete-row count for the selected columns before queueing.
                    let mut complete = 0usize;
                    if let (Some(ti), Ok(features)) = (
                        table.columns.iter().position(|c| c == &request.target),
                        request
                            .features
                            .iter()
                            .map(|f| table.columns.iter().position(|c| c == f).ok_or(()))
                            .collect::<Result<Vec<_>, _>>(),
                    ) {
                        for row in &table.rows {
                            if row.get(ti).copied().is_some_and(f64::is_finite)
                                && features
                                    .iter()
                                    .all(|fi| row.get(*fi).copied().is_some_and(f64::is_finite))
                            {
                                complete += 1;
                            }
                        }
                    }
                    if complete < 24 {
                        errors.push(FieldError { field: "features".to_owned(), code: "insufficient_rows".to_owned(), detail: format!("only {complete} complete rows for selected target + features; need at least 24") });
                    } else if let Ok(split) = split_indices(complete, &request.split) {
                        if split.train.len() < 8 || split.val.len() < 2 || split.test.len() < 2 {
                            errors.push(FieldError { field: "split".to_owned(), code: "too_small".to_owned(), detail: format!("split too small: train {} / val {} / test {}; need train>=8, val>=2, test>=2", split.train.len(), split.val.len(), split.test.len()) });
                        }
                    }
                }
            }
            Err(message) => {
                errors.push(FieldError {
                    field: "dataset_id".to_owned(),
                    code: "invalid_dataset".to_owned(),
                    detail: message,
                });
            }
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let model_name = normalize_model_name(request);
    let name = if request.name.trim().is_empty() {
        format!("{} · {}", model_name, request.model_kind)
    } else {
        request.name.trim().chars().take(120).collect()
    };
    let record = MlRunRecord {
        id: format!("mlrun-{}", uuid::Uuid::new_v4().simple()),
        name,
        dataset_id: request.dataset_id.clone(),
        model_name,
        model_kind: request.model_kind.clone(),
        status: "queued".to_owned(),
        target: request.target.clone(),
        features_json: serde_json::to_string(&request.features).unwrap_or_else(|_| "[]".to_owned()),
        split_json: serde_json::to_string(&request.split).unwrap_or_else(|_| "{}".to_owned()),
        params_json: serde_json::to_string(&request.params).unwrap_or_else(|_| "{}".to_owned()),
        metrics_json: None,
        curve_json: None,
        predictions_json: None,
        importance_json: None,
        artifact_json: None,
        report_md: None,
        error: None,
        stage: "candidate".to_owned(),
        created_at: now_seconds(),
        started_at: None,
        finished_at: None,
        actor: actor.to_owned(),
    };
    store.insert_ml_run(&record).map_err(|error| {
        vec![FieldError {
            field: "store".to_owned(),
            code: "store_error".to_owned(),
            detail: error.to_string(),
        }]
    })?;
    Ok(record)
}

/// Create a queued run and spawn a background training thread.
pub fn start_run(
    store: &Store,
    request: &MlRunRequest,
    actor: &str,
) -> Result<MlRunRecord, Vec<FieldError>> {
    let record = create_queued_run(store, request, actor)?;
    let run_id = record.id.clone();
    let store_clone = store.clone();
    let spawned = std::thread::Builder::new()
        .name(format!("ml-train-{}", &run_id[..12.min(run_id.len())]))
        .spawn(move || {
            if let Err(error) = run_training_job(&store_clone, &run_id) {
                let _ = store_clone.finish_ml_run(
                    &run_id,
                    "failed",
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                    Some(&error),
                );
            }
        });
    if let Err(error) = spawned {
        let _ = store.finish_ml_run(
            &record.id,
            "failed",
            None,
            None,
            None,
            None,
            None,
            None,
            Some(&format!("failed to spawn trainer: {error}")),
        );
        return Err(vec![FieldError {
            field: "worker".to_owned(),
            code: "spawn_failed".to_owned(),
            detail: error.to_string(),
        }]);
    }
    Ok(record)
}

/// Synchronous training used by workflow runs.
pub fn train_sync(
    store: &Store,
    request: &MlRunRequest,
    actor: &str,
) -> Result<MlRunRecord, String> {
    let record = create_queued_run(store, request, actor).map_err(|errors| {
        errors
            .into_iter()
            .map(|e| format!("{}: {}", e.field, e.detail))
            .collect::<Vec<_>>()
            .join("; ")
    })?;
    if let Err(error) = run_training_job(store, &record.id) {
        let _ = store.finish_ml_run(
            &record.id,
            "failed",
            None,
            None,
            None,
            None,
            None,
            None,
            Some(&error),
        );
        return Err(error);
    }
    store
        .get_ml_run(&record.id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "run disappeared".to_owned())
}

// ---------------------------------------------------------------------------
// Training engine

struct FeatureData {
    x_train_raw: Vec<Vec<f64>>,
    x_val_raw: Vec<Vec<f64>>,
    x_test_raw: Vec<Vec<f64>>,
    y_train: Vec<f64>,
    y_val: Vec<f64>,
    y_test: Vec<f64>,
    train_indices: Vec<usize>,
    val_indices: Vec<usize>,
    test_indices: Vec<usize>,
}

fn scalar_mean_std(values: &[f64]) -> (f64, f64) {
    if values.is_empty() {
        return (0.0, 1.0);
    }
    let mean = values.iter().sum::<f64>() / values.len() as f64;
    let var = values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / values.len() as f64;
    (mean, var.sqrt().max(1e-12))
}

fn standardize_rows(rows: &[Vec<f64>], means: &[f64], stds: &[f64]) -> Vec<Vec<f64>> {
    rows.iter()
        .map(|row| {
            row.iter()
                .enumerate()
                .map(|(i, v)| (v - means[i]) / stds[i])
                .collect()
        })
        .collect()
}

fn regression_metrics(y_true: &[f64], y_pred: &[f64]) -> Value {
    let n = y_true.len().min(y_pred.len());
    if n == 0 {
        return json!({"n": 0});
    }
    let mut abs_sum = 0.0;
    let mut sq_sum = 0.0;
    let mut max_abs = 0.0_f64;
    let mut mape_sum = 0.0;
    let mut mape_n = 0usize;
    let mut y_mean = 0.0;
    for i in 0..n {
        let e = y_pred[i] - y_true[i];
        abs_sum += e.abs();
        sq_sum += e * e;
        max_abs = max_abs.max(e.abs());
        if y_true[i].abs() > 1e-9 {
            mape_sum += (e / y_true[i]).abs();
            mape_n += 1;
        }
        y_mean += y_true[i];
    }
    y_mean /= n as f64;
    let sst: f64 = (0..n).map(|i| (y_true[i] - y_mean).powi(2)).sum();
    let sse = sq_sum;
    let r2 = if sst > 1e-12 {
        1.0 - sse / sst
    } else if sse < 1e-12 {
        1.0
    } else {
        0.0
    };
    let mae = abs_sum / n as f64;
    let rmse = (sse / n as f64).sqrt();
    let mape = if mape_n > 0 {
        Some((mape_sum / mape_n as f64) * 100.0)
    } else {
        None
    };
    json!({
        "n": n,
        "mae": round6(mae),
        "rmse": round6(rmse),
        "r2": round6(r2),
        "mape_pct": mape.map(round6),
        "max_abs_error": round6(max_abs),
    })
}

fn zscore_metrics_from_standardized(metrics_std_mse: f64, y_std: f64) -> f64 {
    metrics_std_mse * y_std * y_std
}

type RidgeModel = RidgeRegression<f64, f64, DenseMatrix<f64>, Vec<f64>>;
type ForestModel = RandomForestRegressor<f64, f64, DenseMatrix<f64>, Vec<f64>>;

#[derive(Clone)]
struct MlpLayer {
    w: Vec<Vec<f64>>, // [out][in]
    b: Vec<f64>,
}

type Predictor = dyn Fn(&[Vec<f64>]) -> Result<Vec<f64>, String>;

struct TrainedModel {
    artifact: Value,
    predict: Box<Predictor>,
}

fn dense_from_rows(rows: &[Vec<f64>]) -> Result<DenseMatrix<f64>, String> {
    if rows.is_empty() {
        return Err("empty matrix".to_owned());
    }
    let refs: Vec<&[f64]> = rows.iter().map(Vec::as_slice).collect();
    DenseMatrix::from_2d_array(&refs)
        .map_err(|error| format!("matrix construction failed: {error:?}"))
}

fn predict_ridge(model: &RidgeModel, rows: &[Vec<f64>]) -> Result<Vec<f64>, String> {
    let x = dense_from_rows(rows)?;
    model
        .predict(&x)
        .map_err(|error| format!("ridge predict failed: {error:?}"))
}

fn predict_forest(model: &ForestModel, rows: &[Vec<f64>]) -> Result<Vec<f64>, String> {
    let x = dense_from_rows(rows)?;
    model
        .predict(&x)
        .map_err(|error| format!("forest predict failed: {error:?}"))
}

fn mlp_forward(layers: &[MlpLayer], rows: &[Vec<f64>]) -> Result<Vec<f64>, String> {
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let mut current = row.clone();
        for (li, layer) in layers.iter().enumerate() {
            let mut next = vec![0.0; layer.w.len()];
            for (j, weights) in layer.w.iter().enumerate() {
                if weights.len() != current.len() {
                    return Err(format!("MLP artifact dimension mismatch at layer {li}"));
                }
                let mut z = layer.b.get(j).copied().unwrap_or(0.0);
                for (i, w) in weights.iter().enumerate() {
                    z += w * current[i];
                }
                if li + 1 < layers.len() {
                    z = z.max(0.0);
                }
                next[j] = z;
            }
            current = next;
        }
        out.push(current.first().copied().unwrap_or(0.0));
    }
    Ok(out)
}

fn train_ridge(
    x_train: &[Vec<f64>],
    y_train: &[f64],
    x_val: &[Vec<f64>],
    x_test: &[Vec<f64>],
    params: &ModelParams,
) -> Result<TrainedModel, String> {
    let alpha = params.alpha.unwrap_or(1.0);
    let x = dense_from_rows(x_train)?;
    let y = y_train.to_vec();
    let fit = RidgeRegressionParameters::default()
        .with_alpha(alpha)
        .with_normalize(false)
        .with_fit_intercept(true);
    let model: RidgeModel = RidgeRegression::fit(&x, &y, fit)
        .map_err(|error| format!("ridge fit failed: {error:?}"))?;
    use smartcore::linalg::basic::arrays::Array as _;
    let c = model.coefficients();
    let coefficient_vec: Vec<f64> = (0..c.shape().1).map(|i| *c.get((0, i))).collect();
    let intercept = *model.intercept();
    let model_serde =
        serde_json::to_value(&model).map_err(|error| format!("ridge serialize failed: {error}"))?;
    let model = Arc::new(model);
    let artifact = json!({
        "kind": "ridge",
        "version": 1,
        "model_serde": model_serde,
        "coefficients": coefficient_vec,
        "intercept": intercept,
        "alpha": alpha,
    });
    let _ = (x_val, x_test);
    Ok(TrainedModel {
        artifact,
        predict: Box::new(move |rows| predict_ridge(&model, rows)),
    })
}

fn train_forest(
    x_train: &[Vec<f64>],
    y_train: &[f64],
    params: &ModelParams,
) -> Result<TrainedModel, String> {
    let n_trees = params.n_trees.unwrap_or(40);
    let mut fit = RandomForestRegressorParameters::default()
        .with_n_trees(n_trees)
        .with_min_samples_leaf(params.min_samples_leaf.unwrap_or(2))
        .with_seed(42);
    if let Some(depth) = params.max_depth {
        fit = fit.with_max_depth(depth as u16);
    }
    let x = dense_from_rows(x_train)?;
    let y = y_train.to_vec();
    let model: ForestModel = RandomForestRegressor::fit(&x, &y, fit)
        .map_err(|error| format!("random forest fit failed: {error:?}"))?;
    let model_serde = serde_json::to_value(&model)
        .map_err(|error| format!("forest serialize failed: {error}"))?;
    let model = Arc::new(model);
    let artifact = json!({
        "kind": "random_forest",
        "version": 1,
        "model_serde": model_serde,
        "n_trees": n_trees,
        "max_depth": params.max_depth,
        "min_samples_leaf": params.min_samples_leaf.unwrap_or(2),
    });
    Ok(TrainedModel {
        artifact,
        predict: Box::new(move |rows| predict_forest(&model, rows)),
    })
}

fn train_mlp(
    x_train_std: &[Vec<f64>],
    y_train: &[f64],
    x_val_std: &[Vec<f64>],
    y_val: &[f64],
    params: &ModelParams,
    seed: u64,
    dev: &Device,
) -> Result<(TrainedModel, Vec<Value>), String> {
    let hidden = params.hidden_layers.clone().unwrap_or_else(|| vec![24, 12]);
    let lr = params.learning_rate.unwrap_or(0.01);
    let epochs = params.epochs.unwrap_or(160);
    let l2 = params.l2.unwrap_or(1e-4);
    let n_features = x_train_std
        .first()
        .map(Vec::len)
        .ok_or_else(|| "empty training matrix".to_owned())?;
    let (y_mean, y_std) = scalar_mean_std(y_train);
    let y_train_std: Vec<f64> = y_train.iter().map(|v| (v - y_mean) / y_std).collect();
    let mut init_rng = StdRng::seed_from_u64(seed ^ 0x5EED_1234);
    let normal =
        rand_distr::Normal::new(0.0_f64, 1.0).map_err(|error| format!("normal init: {error}"))?;

    let x_train_t = Tensor::from_vec(
        x_train_std
            .iter()
            .flatten()
            .map(|v| *v as f32)
            .collect::<Vec<f32>>(),
        (x_train_std.len(), n_features),
        dev,
    )
    .map_err(|error| format!("tensor x_train failed: {error}"))?;
    let y_train_t = Tensor::from_vec(
        y_train_std.iter().map(|v| *v as f32).collect::<Vec<f32>>(),
        (y_train_std.len(), 1),
        dev,
    )
    .map_err(|error| format!("tensor y_train failed: {error}"))?;
    let x_val_t = Tensor::from_vec(
        x_val_std
            .iter()
            .flatten()
            .map(|v| *v as f32)
            .collect::<Vec<f32>>(),
        (x_val_std.len(), n_features),
        dev,
    )
    .map_err(|error| format!("tensor x_val failed: {error}"))?;
    let y_val_t = Tensor::from_vec(
        y_val
            .iter()
            .map(|v| ((v - y_mean) / y_std) as f32)
            .collect::<Vec<f32>>(),
        (y_val.len(), 1),
        dev,
    )
    .map_err(|error| format!("tensor y_val failed: {error}"))?;

    // Deterministic Kaiming-normal init so identical seed + split reproduce the same model.
    let mut vars: Vec<Var> = Vec::new();
    let mut layers: Vec<Linear> = Vec::new();
    let mut prev = n_features;
    let mut dims = hidden.clone();
    dims.push(1);
    for (i, h) in dims.iter().enumerate() {
        let scale = (2.0 / prev as f64).sqrt();
        let mut weights = Vec::with_capacity(h * prev);
        for _ in 0..(h * prev) {
            let v: f64 = normal.sample(&mut init_rng);
            weights.push((v * scale) as f32);
        }
        let w_tensor = Tensor::from_vec(weights, (*h, prev), dev)
            .map_err(|error| format!("mlp layer {i} weight: {error}"))?;
        let b_tensor = Tensor::zeros(*h, DType::F32, dev)
            .map_err(|error| format!("mlp layer {i} bias: {error}"))?;
        let w_var =
            Var::from_tensor(&w_tensor).map_err(|error| format!("mlp layer {i} var w: {error}"))?;
        let b_var =
            Var::from_tensor(&b_tensor).map_err(|error| format!("mlp layer {i} var b: {error}"))?;
        layers.push(Linear::new((*w_var).clone(), Some((*b_var).clone())));
        vars.push(w_var);
        vars.push(b_var);
        prev = *h;
    }

    let opt_params = ParamsAdamW {
        lr,
        weight_decay: l2,
        ..Default::default()
    };
    let mut opt = AdamW::new(vars, opt_params).map_err(|error| format!("adamw init: {error}"))?;

    let forward = |x: &Tensor| -> candle_core::Result<Tensor> {
        let mut h = x.clone();
        for (i, layer) in layers.iter().enumerate() {
            h = layer.forward(&h)?;
            if i + 1 < layers.len() {
                h = h.relu()?;
            }
        }
        Ok(h)
    };

    let mut curve = Vec::with_capacity(epochs);
    let mut best_val = f64::INFINITY;
    let mut best_layers: Option<Vec<MlpLayer>> = None;
    let mut best_epoch = 0usize;
    let mut stale = 0usize;
    let y_std_sq = y_std * y_std;
    for epoch in 1..=epochs {
        let pred = forward(&x_train_t).map_err(|error| format!("mlp forward failed: {error}"))?;
        let diff = (&pred - &y_train_t).map_err(|error| format!("mlp diff failed: {error}"))?;
        let loss = diff
            .sqr()
            .and_then(|t| t.mean_all())
            .map_err(|error| format!("mlp loss failed: {error}"))?;
        opt.backward_step(&loss)
            .map_err(|error| format!("mlp backward failed: {error}"))?;
        let train_mse_std =
            loss.to_scalar::<f32>()
                .map_err(|error| format!("mlp loss scalar: {error}"))? as f64;
        let vpred =
            forward(&x_val_t).map_err(|error| format!("mlp val forward failed: {error}"))?;
        let vdiff = (&vpred - &y_val_t).map_err(|error| format!("mlp val diff failed: {error}"))?;
        let vloss = vdiff
            .sqr()
            .and_then(|t| t.mean_all())
            .map_err(|error| format!("mlp val loss failed: {error}"))?;
        let val_mse_std = vloss
            .to_scalar::<f32>()
            .map_err(|error| format!("mlp val scalar: {error}"))? as f64;
        let train_mse = zscore_metrics_from_standardized(train_mse_std, y_std);
        let val_mse = zscore_metrics_from_standardized(val_mse_std, y_std);
        if epoch == 1 || epoch % ((epochs / 80).max(1)) == 0 || epoch == epochs {
            curve.push(json!({
                "epoch": epoch,
                "train_loss": round6(train_mse),
                "val_loss": round6(val_mse),
                "train_rmse": round6(train_mse.sqrt()),
                "val_rmse": round6(val_mse.sqrt()),
            }));
        }
        if val_mse_std < best_val - 1e-7 {
            best_val = val_mse_std;
            best_epoch = epoch;
            stale = 0;
            let mut snapshot = Vec::with_capacity(layers.len());
            for layer in &layers {
                let w = layer
                    .weight()
                    .to_vec2::<f32>()
                    .map_err(|error| format!("mlp weight snapshot: {error}"))?;
                let b = layer
                    .bias()
                    .ok_or_else(|| "mlp missing bias".to_owned())?
                    .to_vec1::<f32>()
                    .map_err(|error| format!("mlp bias snapshot: {error}"))?;
                snapshot.push(MlpLayer {
                    w: w.into_iter()
                        .map(|r| r.into_iter().map(|v| v as f64).collect())
                        .collect(),
                    b: b.into_iter().map(|v| v as f64).collect(),
                });
            }
            best_layers = Some(snapshot);
        } else {
            stale += 1;
        }
        if stale >= 60 && epoch >= 80 {
            break;
        }
        let _ = y_std_sq;
    }

    let mut out_layers = Vec::new();
    for layer in &layers {
        let w = layer
            .weight()
            .to_vec2::<f32>()
            .map_err(|error| format!("mlp weight export: {error}"))?;
        let b = layer
            .bias()
            .ok_or_else(|| "mlp missing bias".to_owned())?
            .to_vec1::<f32>()
            .map_err(|error| format!("mlp bias export: {error}"))?;
        out_layers.push(MlpLayer {
            w: w.into_iter()
                .map(|r| r.into_iter().map(|v| v as f64).collect())
                .collect(),
            b: b.into_iter().map(|v| v as f64).collect(),
        });
    }
    let chosen = best_layers.unwrap_or(out_layers);
    let chosen_json: Vec<Value> = chosen.iter().map(|l| json!({"w": l.w, "b": l.b})).collect();
    let artifact = json!({
        "kind": "mlp",
        "version": 1,
        "input_dim": n_features,
        "hidden_layers": hidden,
        "layers": chosen_json,
        "target_mean": y_mean,
        "target_std": y_std,
        "best_epoch": best_epoch,
        "learning_rate": lr,
        "l2": l2,
        "epochs": epochs,
    });
    // Closure stores standardized input, manual forward, then inverse target scaling.
    let frozen = chosen;
    let predict = Box::new(move |rows: &[Vec<f64>]| -> Result<Vec<f64>, String> {
        let std_out = mlp_forward(&frozen, rows)?;
        Ok(std_out.into_iter().map(|z| z * y_std + y_mean).collect())
    });
    Ok((TrainedModel { artifact, predict }, curve))
}

fn compute_permutation_importance(
    predict: &Predictor,
    x: &[Vec<f64>],
    y: &[f64],
    base_mse: f64,
    features: &[String],
    seed: u64,
) -> Vec<Value> {
    if x.is_empty() || features.is_empty() {
        return Vec::new();
    }
    let n = x.len();
    let mut rng = StdRng::seed_from_u64(seed ^ 0x9E37_79B9_7F4A_7C15);
    let repeats = 3usize;
    let mut items: Vec<(String, f64)> = Vec::with_capacity(features.len());
    for (fi, name) in features.iter().enumerate() {
        let mut increase_sum = 0.0;
        let mut valid_repeats = 0usize;
        for _ in 0..repeats {
            let mut perm: Vec<usize> = (0..n).collect();
            perm.shuffle(&mut rng);
            let mut x_perm = x.to_vec();
            for (row_i, src_i) in perm.iter().enumerate() {
                x_perm[row_i][fi] = x[*src_i][fi];
            }
            if let Ok(pred) = predict(&x_perm) {
                let mse = pred
                    .iter()
                    .zip(y.iter())
                    .map(|(p, t)| (p - t).powi(2))
                    .sum::<f64>()
                    / n.max(1) as f64;
                increase_sum += (mse - base_mse).max(0.0);
                valid_repeats += 1;
            }
        }
        let inc = if valid_repeats > 0 {
            increase_sum / valid_repeats as f64
        } else {
            0.0
        };
        items.push((name.clone(), inc));
    }
    let total: f64 = items.iter().map(|(_, v)| *v).sum();
    let mut out: Vec<Value> = items
        .into_iter()
        .map(|(name, inc)| {
            json!({
                "name": name,
                "importance": if total > 1e-12 { round6(inc / total) } else { 0.0 },
                "rmse_increase": round6(inc.sqrt()),
            })
        })
        .collect();
    out.sort_by(|a, b| {
        b["importance"]
            .as_f64()
            .unwrap_or(0.0)
            .partial_cmp(&a["importance"].as_f64().unwrap_or(0.0))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    out
}

struct TrainingOutput {
    metrics: Value,
    curve: Vec<Value>,
    predictions: Value,
    importance: Vec<Value>,
    artifact: Value,
    report_md: String,
}

fn assemble_predictions(y_true: &[f64], y_pred: &[f64], indices: &[usize]) -> Value {
    let items: Vec<Value> = y_true
        .iter()
        .zip(y_pred.iter())
        .enumerate()
        .take(60)
        .map(|(i, (t, p))| {
            json!({
                "row_index": indices.get(i).copied().unwrap_or(i),
                "actual": round6(*t),
                "predicted": round6(*p),
                "residual": round6(p - t),
            })
        })
        .collect();
    json!({"split": "test", "total": y_true.len(), "sample": items})
}

fn build_report(
    request: &MlRunRequest,
    dataset: &MlDatasetRecord,
    metrics: &Value,
    curve_len: usize,
    importance: &[Value],
    model_name: &str,
    split_info: &Value,
) -> String {
    let mut out = String::new();
    out.push_str(&format!("# ML 训练报告 · {}\n\n", model_name));
    out.push_str(&format!(
        "- 运行名称：{}\n- 数据集：{}（`{}`，{} 行，sha256 `{}`）\n",
        request.name,
        dataset.name,
        dataset.id,
        dataset.row_count,
        &dataset.sha256[..16.min(dataset.sha256.len())]
    ));
    out.push_str(&format!(
        "- 模型：{}（{}）\n- 目标列：{}\n- 特征列：{}\n",
        request.model_kind,
        model_name,
        request.target,
        request.features.join(", ")
    ));
    if let Some(dev) = metrics.get("device") {
        let reason = dev["reason"]
            .as_str()
            .filter(|v| !v.is_empty())
            .map(|v| format!("（原因：{v}）"))
            .unwrap_or_default();
        out.push_str(&format!(
            "- 训练设备：请求 {} → 实际 {}，降级={}{}\n",
            dev["requested"].as_str().unwrap_or("auto"),
            dev["backend_used"].as_str().unwrap_or("cpu"),
            dev["degraded"].as_bool().unwrap_or(false),
            reason
        ));
    }
    out.push_str(&format!(
        "- 划分：train {:.0}% / val {:.0}% / test {:.0}%，order={}，seed={}\n",
        request.split.train * 100.0,
        request.split.val * 100.0,
        request.split.test * 100.0,
        request.split.order,
        request.split.seed
    ));
    out.push_str(&format!(
        "- 样本数：{}（train {} / val {} / test {}）\n\n",
        split_info["n_complete"], split_info["n_train"], split_info["n_val"], split_info["n_test"]
    ));
    out.push_str("## 指标\n\n| 数据集 | MAE | RMSE | R² | MAPE% | Max Abs |\n| --- | ---: | ---: | ---: | ---: | ---: |\n");
    for split in ["train", "val", "test"] {
        let m = &metrics[split];
        out.push_str(&format!(
            "| {} | {:.4} | {:.4} | {:.4} | {} | {:.4} |\n",
            split,
            m["mae"].as_f64().unwrap_or(0.0),
            m["rmse"].as_f64().unwrap_or(0.0),
            m["r2"].as_f64().unwrap_or(0.0),
            m["mape_pct"]
                .as_f64()
                .map(|v| format!("{v:.2}"))
                .unwrap_or_else(|| "—".to_owned()),
            m["max_abs_error"].as_f64().unwrap_or(0.0)
        ));
    }
    out.push_str(&format!(
        "\n- 训练曲线点数：{curve_len}\n\n## 特征重要性（测试集置换重要性，前 10）\n\n"
    ));
    for item in importance.iter().take(10) {
        out.push_str(&format!(
            "- {}：{:.1}%（RMSE 增加 {:.4}）\n",
            item["name"].as_str().unwrap_or("?"),
            item["importance"].as_f64().unwrap_or(0.0) * 100.0,
            item["rmse_increase"].as_f64().unwrap_or(0.0)
        ));
    }
    out.push_str("\n## 说明\n\n- 本报告由 AquaPilot ML 实验室自动生成；训练/验证/测试使用同一次固定划分，测试集不参与训练与早停。\n- 合成数据集仅用于流程验证，不代表真实污水厂运行数据；真实项目请导入现场历史数据并复核数据质量。\n");
    out
}

fn train_and_evaluate(
    request: &MlRunRequest,
    dataset: &MlDatasetRecord,
    model_name: &str,
) -> Result<TrainingOutput, String> {
    let table = table_from_record(dataset)?;
    validate_run_request(&table, request).map_err(|errors| {
        errors
            .into_iter()
            .map(|e| format!("{}: {}", e.field, e.detail))
            .collect::<Vec<_>>()
            .join("; ")
    })?;
    let target_idx = table
        .columns
        .iter()
        .position(|c| c == &request.target)
        .ok_or_else(|| "target column missing".to_owned())?;
    let feature_idx: Vec<usize> = request
        .features
        .iter()
        .map(|f| {
            table
                .columns
                .iter()
                .position(|c| c == f)
                .ok_or_else(|| format!("feature `{f}` missing"))
        })
        .collect::<Result<_, _>>()?;
    let mut xs_raw = Vec::new();
    let mut ys = Vec::new();
    let mut source_rows = Vec::new();
    for (ri, row) in table.rows.iter().enumerate() {
        let y = row.get(target_idx).copied().filter(|v| v.is_finite());
        let feats: Option<Vec<f64>> = feature_idx
            .iter()
            .map(|fi| row.get(*fi).copied().filter(|v| v.is_finite()))
            .collect();
        if let (Some(y), Some(feats)) = (y, feats) {
            xs_raw.push(feats);
            ys.push(y);
            source_rows.push(ri);
        }
    }
    let n = xs_raw.len();
    let split = split_indices(n, &request.split)?;
    let pick = |indices: &[usize]| -> (Vec<Vec<f64>>, Vec<f64>, Vec<usize>) {
        let x = indices.iter().map(|i| xs_raw[*i].clone()).collect();
        let y = indices.iter().map(|i| ys[*i]).collect();
        let orig = indices.iter().map(|i| source_rows[*i]).collect();
        (x, y, orig)
    };
    let (x_train_raw, y_train, train_orig) = pick(&split.train);
    let (x_val_raw, y_val, val_orig) = pick(&split.val);
    let (x_test_raw, y_test, test_orig) = pick(&split.test);
    let data = FeatureData {
        x_train_raw,
        x_val_raw,
        x_test_raw,
        y_train: y_train.clone(),
        y_val: y_val.clone(),
        y_test: y_test.clone(),
        train_indices: train_orig,
        val_indices: val_orig,
        test_indices: test_orig,
    };
    // Feature scaler from train only (used by MLP; also stored for artifacts).
    let p = feature_idx.len();
    let mut means = vec![0.0; p];
    let mut stds = vec![1.0; p];
    for j in 0..p {
        let col: Vec<f64> = data.x_train_raw.iter().map(|r| r[j]).collect();
        let (m, s) = scalar_mean_std(&col);
        means[j] = m;
        stds[j] = s;
    }
    let x_train_std = standardize_rows(&data.x_train_raw, &means, &stds);
    let x_val_std = standardize_rows(&data.x_val_raw, &means, &stds);
    let x_test_std = standardize_rows(&data.x_test_raw, &means, &stds);

    let resolved = resolve_ml_device(&request.model_kind, request.params.device.as_deref())?;
    let device_info = resolved.info;
    let (trained, curve) = match request.model_kind.as_str() {
        "ridge" => (
            train_ridge(
                &data.x_train_raw,
                &data.y_train,
                &data.x_val_raw,
                &data.x_test_raw,
                &request.params,
            )?,
            vec![
                json!({"epoch": 1, "train_loss": null, "val_loss": null, "note": "closed-form ridge"}),
            ],
        ),
        "random_forest" => (
            train_forest(&data.x_train_raw, &data.y_train, &request.params)?,
            vec![json!({"epoch": 1, "train_loss": null, "val_loss": null, "note": "bagged trees"})],
        ),
        "mlp" => train_mlp(
            &x_train_std,
            &data.y_train,
            &x_val_std,
            &data.y_val,
            &request.params,
            request.split.seed,
            &resolved.device,
        )?,
        other => return Err(format!("unsupported model `{other}`")),
    };
    let (x_train_pred_input, x_val_pred_input, x_test_pred_input) = if request.model_kind == "mlp" {
        (&x_train_std, &x_val_std, &x_test_std)
    } else {
        (&data.x_train_raw, &data.x_val_raw, &data.x_test_raw)
    };
    let pred_train = (trained.predict)(x_train_pred_input)?;
    let pred_val = (trained.predict)(x_val_pred_input)?;
    let pred_test = (trained.predict)(x_test_pred_input)?;
    let m_train = regression_metrics(&data.y_train, &pred_train);
    let m_val = regression_metrics(&data.y_val, &pred_val);
    let m_test = regression_metrics(&data.y_test, &pred_test);
    let base_test_mse = pred_test
        .iter()
        .zip(data.y_test.iter())
        .map(|(p, t)| (p - t).powi(2))
        .sum::<f64>()
        / data.y_test.len().max(1) as f64;
    let importance = compute_permutation_importance(
        &*trained.predict,
        &data.x_test_raw,
        &data.y_test,
        base_test_mse,
        &request.features,
        request.split.seed,
    );
    let split_info = json!({
        "n_complete": n,
        "n_train": data.train_indices.len(),
        "n_val": data.val_indices.len(),
        "n_test": data.test_indices.len(),
        "train_ratio": request.split.train,
        "val_ratio": request.split.val,
        "test_ratio": request.split.test,
        "seed": request.split.seed,
        "order": request.split.order,
        "complete_case_rows": source_rows,
        "train_row_indices": data.train_indices,
        "val_row_indices": data.val_indices,
        "test_row_indices": data.test_indices,
        "split_sha256": hex::encode(Sha256::digest(format!("{:?}|{:?}|{:?}", data.train_indices, data.val_indices, data.test_indices).as_bytes())),
    });
    let metrics = json!({
        "train": m_train,
        "val": m_val,
        "test": m_test,
        "split": split_info,
        "model_kind": request.model_kind,
        "params": request.params,
        "target": request.target,
        "features": request.features,
        "scaler": {"mean": means, "std": stds},
        "artifact_version": 1,
        "trained_at": now_seconds(),
        "device": device_info,
    });
    // Embed scaler + feature names in artifact for inference.
    let mut artifact = trained.artifact;
    if let Some(obj) = artifact.as_object_mut() {
        obj.insert("feature_names".to_owned(), json!(request.features));
        obj.insert("target".to_owned(), json!(request.target));
        obj.insert("scaler_mean".to_owned(), json!(means));
        obj.insert("scaler_std".to_owned(), json!(stds));
        obj.insert("model_kind".to_owned(), json!(request.model_kind));
        obj.insert(
            "trained_device".to_owned(),
            metrics["device"]["backend_used"].clone(),
        );
        obj.insert(
            "device_requested".to_owned(),
            metrics["device"]["requested"].clone(),
        );
    }
    let predictions = assemble_predictions(&data.y_test, &pred_test, &data.test_indices);
    let report_md = build_report(
        request,
        dataset,
        &metrics,
        curve.len(),
        &importance,
        model_name,
        &split_info,
    );
    Ok(TrainingOutput {
        metrics,
        curve,
        predictions,
        importance,
        artifact,
        report_md,
    })
}

/// Execute a queued/running run to completion. Always updates the record.
pub fn run_training_job(store: &Store, run_id: &str) -> Result<(), String> {
    let record = store
        .get_ml_run(run_id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| format!("ML run `{run_id}` not found"))?;
    if record.status == "succeeded" {
        return Ok(());
    }
    store
        .mark_ml_run_running(run_id)
        .map_err(|error| error.to_string())?;
    let dataset = store
        .get_ml_dataset(&record.dataset_id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| format!("ML dataset `{}` not found", record.dataset_id))?;
    let features: Vec<String> =
        serde_json::from_str(&record.features_json).map_err(|error| error.to_string())?;
    let split: SplitSpec =
        serde_json::from_str(&record.split_json).map_err(|error| error.to_string())?;
    let params: ModelParams = serde_json::from_str(&record.params_json).unwrap_or_default();
    let request = MlRunRequest {
        name: record.name.clone(),
        dataset_id: record.dataset_id.clone(),
        target: record.target.clone(),
        features,
        model_kind: record.model_kind.clone(),
        model_name: record.model_name.clone(),
        params,
        split,
    };
    let started = now_seconds();
    let result = train_and_evaluate(&request, &dataset, &record.model_name);
    let _ = started;
    match result {
        Ok(out) => {
            let metrics_s = serde_json::to_string(&out.metrics).ok();
            let curve_s = serde_json::to_string(&out.curve).ok();
            let pred_s = serde_json::to_string(&out.predictions).ok();
            let imp_s = serde_json::to_string(&out.importance).ok();
            let art_s = serde_json::to_string(&out.artifact).ok();
            store
                .finish_ml_run(
                    run_id,
                    "succeeded",
                    metrics_s.as_deref(),
                    curve_s.as_deref(),
                    pred_s.as_deref(),
                    imp_s.as_deref(),
                    art_s.as_deref(),
                    Some(&out.report_md),
                    None,
                )
                .map_err(|error| error.to_string())?;
            let _ = store.append_audit(
                "ml.run.succeeded",
                &record.actor,
                run_id,
                None,
                out.metrics["test"]["rmse"].as_f64(),
                &format!(
                    "model={} target={} dataset={} metrics={}",
                    record.model_kind, record.target, record.dataset_id, out.metrics["test"]
                ),
            );
            Ok(())
        }
        Err(error) => {
            store
                .finish_ml_run(
                    run_id,
                    "failed",
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                    Some(&error),
                )
                .map_err(|e| e.to_string())?;
            let _ = store.append_audit("ml.run.failed", &record.actor, run_id, None, None, &error);
            Err(error)
        }
    }
}

// ---------------------------------------------------------------------------
// Inference

pub fn predict_with_artifact(
    run: &MlRunRecord,
    input_rows: &[HashMap<String, f64>],
) -> Result<Vec<f64>, String> {
    let artifact_raw = run
        .artifact_json
        .as_deref()
        .ok_or_else(|| "run has no model artifact".to_owned())?;
    let artifact: Value = serde_json::from_str(artifact_raw).map_err(|error| error.to_string())?;
    let feature_names: Vec<String> = artifact["feature_names"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    if feature_names.is_empty() {
        return Err("artifact is missing feature_names".to_owned());
    }
    let means: Vec<f64> = artifact["scaler_mean"]
        .as_array()
        .map(|a| a.iter().filter_map(Value::as_f64).collect())
        .unwrap_or_default();
    let stds: Vec<f64> = artifact["scaler_std"]
        .as_array()
        .map(|a| a.iter().filter_map(Value::as_f64).collect())
        .unwrap_or_default();
    let mut raw_rows = Vec::with_capacity(input_rows.len());
    for (i, row) in input_rows.iter().enumerate() {
        let mut values = Vec::with_capacity(feature_names.len());
        for f in &feature_names {
            let v = row
                .get(f)
                .copied()
                .filter(|v| v.is_finite())
                .ok_or_else(|| format!("row {i}: missing or non-finite feature `{f}`"))?;
            values.push(v);
        }
        raw_rows.push(values);
    }
    let kind = artifact["model_kind"]
        .as_str()
        .or_else(|| artifact["kind"].as_str())
        .unwrap_or("");
    match kind {
        "ridge" => {
            let model: RidgeModel = serde_json::from_value(artifact["model_serde"].clone())
                .map_err(|error| format!("ridge artifact decode failed: {error}"))?;
            predict_ridge(&model, &raw_rows)
        }
        "random_forest" => {
            let model: ForestModel = serde_json::from_value(artifact["model_serde"].clone())
                .map_err(|error| format!("forest artifact decode failed: {error}"))?;
            predict_forest(&model, &raw_rows)
        }
        "mlp" => {
            let std_rows: Vec<Vec<f64>> = raw_rows
                .iter()
                .map(|row| {
                    row.iter()
                        .enumerate()
                        .map(|(i, v)| (v - means[i]) / stds[i].max(1e-12))
                        .collect()
                })
                .collect();
            let layers_json = artifact["layers"]
                .as_array()
                .ok_or_else(|| "mlp artifact missing layers".to_owned())?;
            let mut layers = Vec::new();
            for layer in layers_json {
                let w: Vec<Vec<f64>> = serde_json::from_value(layer["w"].clone())
                    .map_err(|error| error.to_string())?;
                let b: Vec<f64> = serde_json::from_value(layer["b"].clone())
                    .map_err(|error| error.to_string())?;
                layers.push(MlpLayer { w, b });
            }
            let y_mean = artifact["target_mean"].as_f64().unwrap_or(0.0);
            let y_std = artifact["target_std"].as_f64().unwrap_or(1.0);
            Ok(mlp_forward(&layers, &std_rows)?
                .into_iter()
                .map(|z| z * y_std + y_mean)
                .collect())
        }
        other => Err(format!("unsupported artifact kind `{other}`")),
    }
}

/// Simple deterministic smoke helper used by unit tests and UI defaults.
pub fn default_synthetic_request(dataset_id: &str) -> MlRunRequest {
    MlRunRequest {
        name: "合成厂 NH4-N 预测 · MLP".to_owned(),
        dataset_id: dataset_id.to_owned(),
        target: "effluent_nh4".to_owned(),
        features: vec![
            "flow_m3_h",
            "temperature_c",
            "do_mg_l",
            "kla_d1",
            "mlss_mg_l",
            "srt_d",
            "pac_mg_l",
            "influent_cod",
            "influent_bod",
            "influent_ss",
            "influent_nh4",
            "influent_tn",
            "influent_tp",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect(),
        model_kind: "mlp".to_owned(),
        model_name: "nh4-mlp".to_owned(),
        params: ModelParams::default(),
        split: SplitSpec::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numeric_csv_parses_allows_missing_and_rejects_text() {
        let table = parse_numeric_csv("a,b,c\n1,2,\n3,4,5\n", 100).unwrap();
        assert_eq!(table.columns, vec!["a", "b", "c"]);
        assert_eq!(table.rows.len(), 2);
        assert!(table.rows[0][2].is_nan());
        let err = parse_numeric_csv("a,b\n1,oops\n", 100).unwrap_err();
        assert!(err.contains("non-numeric"));
    }

    #[test]
    fn split_is_deterministic_and_chronological_or_random() {
        let split = SplitSpec {
            train: 0.7,
            val: 0.15,
            test: 0.15,
            seed: 7,
            order: "random".to_owned(),
        };
        let a = split_indices(100, &split).unwrap();
        let b = split_indices(100, &split).unwrap();
        assert_eq!(a.train, b.train);
        assert_eq!(a.train.len(), 70);
        assert_eq!(a.val.len(), 15);
        assert_eq!(a.test.len(), 15);
        let chrono = SplitSpec {
            order: "chronological".to_owned(),
            ..split
        };
        let c = split_indices(100, &chrono).unwrap();
        assert_eq!(c.train[0], 0);
        assert_eq!(c.test.last().copied(), Some(99));
        let bad = SplitSpec {
            train: 0.8,
            ..Default::default()
        };
        assert!(validate_split(&bad).is_err());
    }

    #[test]
    fn synthetic_plant_has_expected_columns_and_nonlinear_signal() {
        let t = synthetic_plant_table(240, 42).unwrap();
        assert_eq!(t.columns.len(), SYNTHETIC_COLUMNS.len());
        assert_eq!(t.rows.len(), 240);
        let y: Vec<f64> = t.rows.iter().map(|r| r[17]).collect();
        let (mean, std) = scalar_mean_std(&y);
        assert!(mean > 0.0 && std > 0.0);
    }

    #[test]
    fn ridge_mlp_forest_train_evaluate_and_predict() {
        let store = Store::in_memory(2).unwrap();
        let table = synthetic_plant_table(180, 42).unwrap();
        let record =
            make_ml_dataset_record("synthetic", SOURCE_SYNTHETIC, &table, "test".to_owned());
        store.insert_ml_dataset(&record).unwrap();
        let features = vec![
            "flow_m3_h",
            "temperature_c",
            "do_mg_l",
            "kla_d1",
            "mlss_mg_l",
            "srt_d",
            "influent_cod",
            "influent_nh4",
            "influent_tn",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect::<Vec<_>>();
        for kind in ["ridge", "mlp", "random_forest"] {
            let mut req = MlRunRequest {
                name: format!("test-{kind}"),
                dataset_id: record.id.clone(),
                target: "effluent_nh4".to_owned(),
                features: features.clone(),
                model_kind: kind.to_owned(),
                model_name: format!("nh4-{kind}"),
                params: ModelParams {
                    hidden_layers: if kind == "mlp" {
                        Some(vec![8, 4])
                    } else {
                        None
                    },
                    epochs: if kind == "mlp" { Some(40) } else { None },
                    n_trees: if kind == "random_forest" {
                        Some(8)
                    } else {
                        None
                    },
                    ..Default::default()
                },
                split: SplitSpec {
                    train: 0.7,
                    val: 0.15,
                    test: 0.15,
                    seed: 11,
                    order: "random".to_owned(),
                },
            };
            req.model_name = format!("nh4-{kind}");
            let run =
                train_sync(&store, &req, "test").unwrap_or_else(|e| panic!("{kind} failed: {e}"));
            assert_eq!(run.status, "succeeded", "{kind} error: {:?}", run.error);
            let metrics: Value =
                serde_json::from_str(run.metrics_json.as_deref().unwrap()).unwrap();
            assert!(metrics["test"]["rmse"].as_f64().unwrap().is_finite());
            assert!(
                metrics["device"]["backend_used"].is_string(),
                "{kind} device info missing"
            );
            if kind == "mlp" {
                assert_eq!(metrics["device"]["requested"], "auto");
                assert!(metrics["device"]["message"].is_string());
                if !device_info()["gpu_available"].as_bool().unwrap() {
                    assert_eq!(metrics["device"]["degraded"], true);
                    assert!(!metrics["device"]["reason"]
                        .as_str()
                        .unwrap_or("")
                        .is_empty());
                }
            }
            let mut row = HashMap::new();
            for (i, f) in features.iter().enumerate() {
                row.insert(f.clone(), table.rows[0][i].max(0.0));
            }
            let pred = predict_with_artifact(&run, &[row]).unwrap();
            assert_eq!(pred.len(), 1);
            assert!(pred[0].is_finite());
        }
    }

    #[test]
    fn device_probe_and_adaptive_fallback_policy() {
        let info = device_info();
        assert_eq!(info["schema"], "aquapilot.ml_device.v1");
        assert!(info["cpu_cores"].as_u64().unwrap() >= 1);
        assert_eq!(info["requested_options"].as_array().unwrap().len(), 4);
        assert!(info["message"].as_str().unwrap().contains("GPU"));
        let gpu_available = info["gpu_available"].as_bool().unwrap();
        if !gpu_available {
            assert_eq!(info["degraded"], true);
            assert_eq!(info["auto_backend"], "cpu");
            assert!(!info["reason"].as_str().unwrap_or("").is_empty());
            assert!(info["message"].as_str().unwrap().contains("降级"));
        } else {
            assert!(["cuda", "metal"].contains(&info["auto_backend"].as_str().unwrap()));
        }

        let auto = resolve_ml_device("mlp", None).unwrap();
        assert_eq!(auto.info["model_kind"], "mlp");
        assert_eq!(auto.info["requested"], "auto");
        if gpu_available {
            assert_ne!(auto.info["backend_used"], "cpu");
            assert_eq!(auto.info["degraded"], false);
        } else {
            assert_eq!(auto.info["backend_used"], "cpu");
            assert_eq!(auto.info["degraded"], true);
            assert!(!auto.info["reason"].as_str().unwrap().is_empty());
            assert!(auto.info["message"].as_str().unwrap().contains("降级"));
        }

        let cpu = resolve_ml_device("mlp", Some("cpu")).unwrap();
        assert_eq!(cpu.info["backend_used"], "cpu");
        assert_eq!(cpu.info["degraded"], false);
        assert_eq!(cpu.info["requested"], "cpu");

        let cuda = resolve_ml_device("mlp", Some("cuda")).unwrap();
        if gpu_available && info["auto_backend"] == "cuda" {
            assert_eq!(cuda.info["backend_used"], "cuda");
            assert_eq!(cuda.info["degraded"], false);
        } else {
            assert_eq!(cuda.info["backend_used"], "cpu");
            assert_eq!(cuda.info["degraded"], true);
            assert!(!cuda.info["reason"].as_str().unwrap().is_empty());
            assert!(cuda.info["message"].as_str().unwrap().contains("降级"));
        }

        let ridge = resolve_ml_device("ridge", None).unwrap();
        assert_eq!(ridge.info["backend_used"], "cpu");
        assert_eq!(ridge.info["applicable"], false);
        assert_eq!(ridge.info["degraded"], false);
        let ridge_gpu = resolve_ml_device("ridge", Some("cuda")).unwrap();
        assert_eq!(ridge_gpu.info["degraded"], true);
        assert!(ridge_gpu.info["reason"].as_str().unwrap().contains("CPU"));

        assert!(resolve_ml_device("mlp", Some("tpu")).is_err());
    }
}
