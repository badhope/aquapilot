//! State estimation, soft sensors, sensor-fault detection and safe downgrade.
//!
//! 0.0.43 implements a deterministic 12-state Extended Kalman Filter (EKF) on
//! the published ASM1 single-reactor CSTR benchmark:
//! `[S_I, S_S, X_I, X_S, X_BH, X_BA, X_P, S_O, S_NO, S_NH, S_ND, X_ND]`.
//! Alkalinity is held constant for the filter because it does not enter the
//! ASM1 reaction rates used here. Online measurements are mixed-liquor COD,
//! BOD5 (BSM proxy), TSS, NH4-N, NO3-N and DO; X_BH, X_BA and X_S are hidden
//! states and are reported as soft estimates with 95% intervals, never as lab
//! measurements.
//!
//! The module also injects sensor faults (stuck, drift, bias, offline,
//! out-of-range and duplicate timestamps) into a reproducible simulation,
//! detects/localizes them, excludes bad channels from the filter, and emits a
//! safe-hold decision. The AI decision loop consumes this guard: when the
//! estimate is untrusted or a critical sensor fault is active, automatic
//! execution is blocked and the controller holds its current values.
//!
//! Scope: this is an ASM1 CSTR observer benchmark, not a full-plant ASM2d
//! observer and not a live plant measurement. Simulation truth is exposed only
//! under `hidden_state_validation` for acceptance and is clearly labelled.

#![allow(clippy::needless_range_loop)]

use aquapilot_model::{reaction_rates, Asm1Params, Asm1State};
use nalgebra::{SMatrix, SVector};
use rand::rngs::StdRng;
use rand::SeedableRng;
use rand_distr::{Distribution, Normal};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::error::FieldError;

pub const METHOD: &str = "EKF-ASM1-CSTR";
pub const MODEL_SCOPE: &str =
    "ASM1 single-reactor CSTR observer benchmark (12-state EKF; alkalinity held); not a full-plant ASM2d observer and not live plant data";
pub const MAX_FAULTS: usize = 8;
const STATE_COUNT: usize = 12;
const DETECTION_WARMUP_MIN: f64 = 120.0;
const INNOVATION_Z_LIMIT: f64 = 5.0;
const SUSPECT_STREAK_LIMIT: usize = 3;
const STUCK_RUN_LIMIT: usize = 5;
const DEFAULT_DURATION_MIN: f64 = 1440.0;
const DEFAULT_SAMPLE_EVERY_MIN: f64 = 15.0;
const DEFAULT_SEED: u64 = 20261225;
const DEFAULT_FAULT_START_MIN: f64 = 240.0;
const DEFAULT_DRIFT_WINDOW_MIN: f64 = 240.0;

const EVAL_FROM_MIN: f64 = 240.0;
const UNCERTAINTY_LIMIT_PCT: f64 = 25.0;
const MIN_DATA_QUALITY_SCORE: f64 = 80.0;

type Vec12 = SVector<f64, STATE_COUNT>;
type Mat12 = SMatrix<f64, STATE_COUNT, STATE_COUNT>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SensorName {
    Cod,
    Bod,
    Ss,
    Nh4N,
    No3N,
    Do,
}

impl SensorName {
    pub const ALL: [SensorName; 6] = [
        SensorName::Cod,
        SensorName::Bod,
        SensorName::Ss,
        SensorName::Nh4N,
        SensorName::No3N,
        SensorName::Do,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::Cod => "cod",
            Self::Bod => "bod",
            Self::Ss => "ss",
            Self::Nh4N => "nh4_n",
            Self::No3N => "no3_n",
            Self::Do => "do",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Cod => "COD",
            Self::Bod => "BOD5",
            Self::Ss => "SS",
            Self::Nh4N => "NH4-N",
            Self::No3N => "NO3-N",
            Self::Do => "DO",
        }
    }

    pub fn unit(self) -> &'static str {
        "mg/L"
    }

    pub fn index(self) -> usize {
        match self {
            Self::Cod => 0,
            Self::Bod => 1,
            Self::Ss => 2,
            Self::Nh4N => 3,
            Self::No3N => 4,
            Self::Do => 5,
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|sensor| sensor.key() == key)
    }

    pub fn physical_range(self) -> (f64, f64) {
        match self {
            Self::Cod => (0.0, 5_000.0),
            Self::Bod => (0.0, 2_000.0),
            Self::Ss => (0.0, 20_000.0),
            Self::Nh4N => (0.0, 1_000.0),
            Self::No3N => (0.0, 1_000.0),
            Self::Do => (0.0, 20.0),
        }
    }

    pub fn default_magnitude(self) -> f64 {
        match self {
            Self::Cod => 180.0,
            Self::Bod => 40.0,
            Self::Ss => 30.0,
            Self::Nh4N => 8.0,
            Self::No3N => 5.0,
            Self::Do => -2.0,
        }
    }

    pub fn absurd_value(self) -> f64 {
        match self {
            Self::Do => -5.0,
            _ => 99_999.0,
        }
    }

    /// One-sigma measurement noise used by both the simulated sensor and the
    /// filter's R matrix. Relative 2% with small floors so small signals do
    /// not get unrealistically precise.
    pub fn sigma(self, value: f64) -> f64 {
        match self {
            Self::Cod => (0.02 * value.abs()).max(2.0),
            Self::Bod => (0.02 * value.abs()).max(0.8),
            Self::Ss => (0.02 * value.abs()).max(1.5),
            Self::Nh4N => (0.02 * value.abs()).max(0.15),
            Self::No3N => (0.02 * value.abs()).max(0.12),
            Self::Do => (0.015 * value.abs()).max(0.05),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FaultKind {
    Stuck,
    Drift,
    Bias,
    Offline,
    OutOfRange,
    DuplicateTimestamp,
}

impl FaultKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stuck => "stuck",
            Self::Drift => "drift",
            Self::Bias => "bias",
            Self::Offline => "offline",
            Self::OutOfRange => "out_of_range",
            Self::DuplicateTimestamp => "duplicate_timestamp",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Stuck => "卡死",
            Self::Drift => "漂移",
            Self::Bias => "偏置",
            Self::Offline => "掉线",
            Self::OutOfRange => "越界",
            Self::DuplicateTimestamp => "重复时间戳",
        }
    }

    pub fn critical(self) -> bool {
        !matches!(self, Self::DuplicateTimestamp)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum EstimationScenario {
    #[default]
    Clean,
    DoStuck,
    Nh4Drift,
    CodOffline,
    SsOutOfRange,
    CodBias,
    Compound,
}

impl EstimationScenario {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Clean => "clean",
            Self::DoStuck => "do_stuck",
            Self::Nh4Drift => "nh4_drift",
            Self::CodOffline => "cod_offline",
            Self::SsOutOfRange => "ss_out_of_range",
            Self::CodBias => "cod_bias",
            Self::Compound => "compound",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Clean => "正常工况（对照）",
            Self::DoStuck => "DO 仪表卡死",
            Self::Nh4Drift => "NH4-N 仪表漂移",
            Self::CodOffline => "COD 仪表掉线",
            Self::SsOutOfRange => "SS 仪表越界",
            Self::CodBias => "COD 仪表偏置",
            Self::Compound => "复合故障（DO 卡死 + NH4 漂移 + COD 掉线）",
        }
    }

    pub fn specs(self) -> Vec<SensorFaultSpec> {
        let spec = |sensor, kind, start_min, end_min, magnitude| SensorFaultSpec {
            sensor,
            kind,
            start_min: Some(start_min),
            end_min,
            magnitude,
        };
        match self {
            Self::Clean => Vec::new(),
            Self::DoStuck => vec![spec(
                SensorName::Do,
                FaultKind::Stuck,
                DEFAULT_FAULT_START_MIN,
                None,
                None,
            )],
            Self::Nh4Drift => vec![spec(
                SensorName::Nh4N,
                FaultKind::Drift,
                DEFAULT_FAULT_START_MIN,
                Some(DEFAULT_FAULT_START_MIN + DEFAULT_DRIFT_WINDOW_MIN),
                Some(SensorName::Nh4N.default_magnitude()),
            )],
            Self::CodOffline => vec![spec(SensorName::Cod, FaultKind::Offline, 300.0, None, None)],
            Self::SsOutOfRange => vec![spec(
                SensorName::Ss,
                FaultKind::OutOfRange,
                DEFAULT_FAULT_START_MIN,
                None,
                None,
            )],
            Self::CodBias => vec![spec(
                SensorName::Cod,
                FaultKind::Bias,
                DEFAULT_FAULT_START_MIN,
                None,
                Some(300.0),
            )],
            Self::Compound => vec![
                spec(
                    SensorName::Do,
                    FaultKind::Stuck,
                    DEFAULT_FAULT_START_MIN,
                    None,
                    None,
                ),
                spec(
                    SensorName::Nh4N,
                    FaultKind::Drift,
                    DEFAULT_FAULT_START_MIN,
                    Some(DEFAULT_FAULT_START_MIN + DEFAULT_DRIFT_WINDOW_MIN),
                    Some(SensorName::Nh4N.default_magnitude()),
                ),
                spec(SensorName::Cod, FaultKind::Offline, 540.0, None, None),
            ],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SensorFaultSpec {
    pub sensor: SensorName,
    pub kind: FaultKind,
    #[serde(default)]
    pub start_min: Option<f64>,
    #[serde(default)]
    pub end_min: Option<f64>,
    #[serde(default)]
    pub magnitude: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EstimationRequest {
    #[serde(default = "default_estimation_name")]
    pub name: String,
    #[serde(default)]
    pub scenario: EstimationScenario,
    #[serde(default)]
    pub faults: Vec<SensorFaultSpec>,
    #[serde(default = "default_duration")]
    pub duration_min: f64,
    #[serde(default = "default_sample_every")]
    pub sample_every_min: f64,
    #[serde(default)]
    pub seed: Option<u64>,
}

fn default_estimation_name() -> String {
    "EKF 状态估计".to_owned()
}

fn default_duration() -> f64 {
    DEFAULT_DURATION_MIN
}

fn default_sample_every() -> f64 {
    DEFAULT_SAMPLE_EVERY_MIN
}

impl Default for EstimationRequest {
    fn default() -> Self {
        Self {
            name: default_estimation_name(),
            scenario: EstimationScenario::Clean,
            faults: Vec::new(),
            duration_min: DEFAULT_DURATION_MIN,
            sample_every_min: DEFAULT_SAMPLE_EVERY_MIN,
            seed: None,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ResolvedFault {
    pub sensor: SensorName,
    pub kind: FaultKind,
    pub start_min: f64,
    pub end_min: f64,
    pub magnitude: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct ResolvedEstimation {
    pub request: EstimationRequest,
    pub faults: Vec<ResolvedFault>,
    pub duration_min: f64,
    pub sample_every_min: f64,
    pub seed: u64,
}

#[derive(Debug, Clone)]
pub struct EstimationOutput {
    pub scenario: String,
    pub summary: Value,
    pub result: Value,
}

fn field(name: &str, code: &str, detail: impl Into<String>) -> FieldError {
    FieldError {
        field: name.to_owned(),
        code: code.to_owned(),
        detail: detail.into(),
    }
}

/// Resolve defaults and validate an estimation request. `duration_cap_min`
/// lets the AI loop validate its smaller guard window without duplicating the
/// fault-window rules.
pub fn resolve_request(
    request: &EstimationRequest,
    duration_cap_min: f64,
) -> Result<ResolvedEstimation, Vec<FieldError>> {
    let mut errors = Vec::new();
    let name = request.name.trim();
    if name.is_empty() || name.chars().count() > 128 || name.chars().any(char::is_control) {
        errors.push(field(
            "name",
            "invalid",
            "name must be 1-128 printable characters",
        ));
    }
    let duration = request.duration_min;
    if !duration.is_finite()
        || !(300.0..=4320.0).contains(&duration)
        || duration > duration_cap_min + 1e-9
    {
        errors.push(field(
            "duration_min",
            "out_of_range",
            format!(
                "duration_min must be finite and in [300, {}] minutes for this entry point",
                duration_cap_min.min(4320.0)
            ),
        ));
    }
    let sample = request.sample_every_min;
    if !sample.is_finite() || !(5.0..=120.0).contains(&sample) || (sample.fract()).abs() > 1e-9 {
        errors.push(field(
            "sample_every_min",
            "out_of_range",
            "sample_every_min must be a whole number in [5, 120] minutes",
        ));
    }
    let raw_faults: Vec<SensorFaultSpec> = if request.faults.is_empty() {
        request.scenario.specs()
    } else {
        request.faults.clone()
    };
    if raw_faults.len() > MAX_FAULTS {
        errors.push(field(
            "faults",
            "too_many",
            format!("at most {MAX_FAULTS} faults may be injected"),
        ));
    }
    let mut faults = Vec::new();
    for (index, spec) in raw_faults.iter().enumerate() {
        let start = spec.start_min.unwrap_or(DEFAULT_FAULT_START_MIN);
        let end_default = match spec.kind {
            FaultKind::Drift => start + DEFAULT_DRIFT_WINDOW_MIN,
            _ => duration,
        };
        let end = spec.end_min.unwrap_or(end_default);
        if !start.is_finite() || start < 0.0 || start > duration {
            errors.push(field(
                &format!("faults[{index}].start_min"),
                "out_of_range",
                "start_min must be within [0, duration_min]",
            ));
        }
        if !end.is_finite() || end <= start || end > duration + 1e-9 {
            errors.push(field(
                &format!("faults[{index}].end_min"),
                "out_of_range",
                "end_min must be greater than start_min and within duration_min",
            ));
        }
        let magnitude = match spec.kind {
            FaultKind::Drift | FaultKind::Bias => {
                let value = spec
                    .magnitude
                    .unwrap_or_else(|| spec.sensor.default_magnitude());
                if !value.is_finite() || value.abs() < 1e-6 {
                    errors.push(field(
                        &format!("faults[{index}].magnitude"),
                        "invalid",
                        "drift/bias magnitude must be finite and non-zero",
                    ));
                }
                Some(value)
            }
            _ => None,
        };
        faults.push(ResolvedFault {
            sensor: spec.sensor,
            kind: spec.kind,
            start_min: start,
            end_min: end,
            magnitude,
        });
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    Ok(ResolvedEstimation {
        request: EstimationRequest {
            name: name.to_owned(),
            ..request.clone()
        },
        faults,
        duration_min: duration,
        sample_every_min: sample,
        seed: request.seed.unwrap_or(DEFAULT_SEED),
    })
}

/// Quick validation helper for the AI decision loop's `sensor_faults`.
pub fn validate_faults(
    faults: &[SensorFaultSpec],
    duration_min: f64,
) -> Result<Vec<ResolvedFault>, Vec<FieldError>> {
    let request = EstimationRequest {
        faults: faults.to_vec(),
        duration_min,
        ..EstimationRequest::default()
    };
    resolve_request(&request, duration_min).map(|resolved| resolved.faults)
}

// ---------------------------------------------------------------------------
// Deterministic ASM1 CSTR model + EKF
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct CstrModel {
    volume_m3: f64,
    flow_m3_h: f64,
    kla_h: f64,
    temperature_c: f64,
    so_sat_mg_l: f64,
    params: Asm1Params,
    influent: Asm1State,
    salk: f64,
}

impl CstrModel {
    fn benchmark() -> Self {
        Self {
            volume_m3: 12_000.0,
            flow_m3_h: 120.0,
            kla_h: 30.0,
            temperature_c: 20.0,
            so_sat_mg_l: 8.0,
            params: Asm1Params::default(),
            influent: Asm1State::from_raw_water(420.0, 32.0, 0.8, 1.0, 300.0),
            salk: 250.0,
        }
    }

    fn truth_initial(&self) -> Asm1State {
        Asm1State::from_aggregates(2_600.0, 24.0, 2.0, 2.5, 250.0, 1_600.0, 20.0)
    }

    fn prior_initial(&self) -> Vec12 {
        let prior = Asm1State::from_aggregates(2_100.0, 30.0, 1.2, 3.2, 250.0, 1_200.0, 20.0);
        state_to_vec(&prior)
    }

    fn step_full(&self, previous: &Asm1State, dt_h: f64) -> Asm1State {
        let rates = reaction_rates(previous, &self.params, self.temperature_c);
        let rate_values = [
            rates.si, rates.ss, rates.xi, rates.xs, rates.xbh, rates.xba, rates.xp, rates.so,
            rates.sno, rates.snh, rates.snd, rates.xnd, rates.salk,
        ];
        let dilution = self.flow_m3_h / self.volume_m3;
        let prev_values = previous.values();
        let mix_values = self.influent.values();
        let mut next_values = prev_values;
        for index in 0..13 {
            next_values[index] = prev_values[index]
                + dt_h * (dilution * (mix_values[index] - prev_values[index]) + rate_values[index]);
        }
        let mut next = Asm1State::from_values(next_values);
        if self.kla_h > 0.0 {
            let oxygen = next.so + self.kla_h * dt_h * (self.so_sat_mg_l - next.so);
            next.so = oxygen.clamp(0.0, self.so_sat_mg_l);
        }
        next.clamp_non_negative();
        next
    }

    fn step_vec(&self, x: &Vec12, dt_h: f64) -> Vec12 {
        let full = vec_to_state(x, self.salk);
        state_to_vec(&self.step_full(&full, dt_h))
    }

    fn measurement_truth(&self, state: &Asm1State) -> [f64; 6] {
        [
            state.total_cod(),
            state.bod5_mg_l(self.params.f_p),
            state.suspended_solids(),
            state.snh,
            state.sno,
            state.so,
        ]
    }

    fn h_value(&self, x: &Vec12, sensor: SensorName) -> f64 {
        match sensor {
            SensorName::Cod => x[0] + x[1] + x[2] + x[3] + x[4] + x[5] + x[6],
            SensorName::Bod => 0.25 * (x[1] + x[3] + (1.0 - self.params.f_p) * (x[4] + x[5])),
            SensorName::Ss => (x[2] + x[3] + x[4] + x[5] + x[6]) / 1.42,
            SensorName::Nh4N => x[9],
            SensorName::No3N => x[8],
            SensorName::Do => x[7],
        }
    }

    fn h_row(&self, sensor: SensorName) -> Vec12 {
        let mut row = Vec12::zeros();
        match sensor {
            SensorName::Cod => {
                for index in 0..=6 {
                    row[index] = 1.0;
                }
            }
            SensorName::Bod => {
                row[1] = 0.25;
                row[3] = 0.25;
                let biomass = 0.25 * (1.0 - self.params.f_p);
                row[4] = biomass;
                row[5] = biomass;
            }
            SensorName::Ss => {
                for index in 2..=6 {
                    row[index] = 1.0 / 1.42;
                }
            }
            SensorName::Nh4N => row[9] = 1.0,
            SensorName::No3N => row[8] = 1.0,
            SensorName::Do => row[7] = 1.0,
        }
        row
    }

    fn derived_gradient(&self, key: &str) -> Option<Vec12> {
        let mut row = Vec12::zeros();
        match key {
            "cod" => {
                for index in 0..=6 {
                    row[index] = 1.0;
                }
            }
            "bod" => {
                row[1] = 0.25;
                row[3] = 0.25;
                let biomass = 0.25 * (1.0 - self.params.f_p);
                row[4] = biomass;
                row[5] = biomass;
            }
            "ss" => {
                for index in 2..=6 {
                    row[index] = 1.0 / 1.42;
                }
            }
            "tn" => {
                row[9] = 1.0;
                row[8] = 1.0;
                row[10] = 1.0;
                row[11] = 1.0;
                row[4] = 0.086;
                row[5] = 0.086;
            }
            "nh4_n" => row[9] = 1.0,
            "no3_n" => row[8] = 1.0,
            "do" => row[7] = 1.0,
            "x_bh" => row[4] = 1.0,
            "x_ba" => row[5] = 1.0,
            "xs" => row[3] = 1.0,
            _ => return None,
        }
        Some(row)
    }

    fn derived_value(&self, x: &Vec12, key: &str) -> Option<f64> {
        match key {
            "cod" => Some(self.h_value(x, SensorName::Cod)),
            "bod" => Some(self.h_value(x, SensorName::Bod)),
            "ss" => Some(self.h_value(x, SensorName::Ss)),
            "nh4_n" => Some(x[9]),
            "no3_n" => Some(x[8]),
            "do" => Some(x[7]),
            "tn" => Some(x[9] + x[8] + x[10] + x[11] + 0.086 * (x[4] + x[5])),
            "x_bh" => Some(x[4]),
            "x_ba" => Some(x[5]),
            "xs" => Some(x[3]),
            _ => None,
        }
    }
}

fn state_to_vec(state: &Asm1State) -> Vec12 {
    let values = state.values();
    Vec12::from_fn(|index, _| values[index])
}

fn vec_to_state(x: &Vec12, salk: f64) -> Asm1State {
    let mut values = [0.0; 13];
    values[..STATE_COUNT].copy_from_slice(x.as_slice());
    values[12] = salk;
    Asm1State::from_values(values)
}

fn zero_mat() -> Mat12 {
    Mat12::zeros()
}

fn symmetrize(matrix: &mut Mat12) {
    let transposed = matrix.transpose();
    *matrix = (*matrix + transposed) * 0.5;
}

/// Project an ASM1 state vector onto physical bounds: all states non-negative,
/// DO in `[0, so_sat]`, non-finite values reset to zero. Returns the number of
/// components that had to be corrected (useful for constraint diagnostics).
fn project_state_bounds(state: &mut Vec12, so_sat: f64) -> usize {
    let mut corrected = 0usize;
    for index in 0..STATE_COUNT {
        if !state[index].is_finite() || state[index] < 0.0 {
            state[index] = 0.0;
            corrected += 1;
        }
    }
    let saturation = so_sat.max(0.0);
    if state[7] > saturation {
        state[7] = saturation;
        corrected += 1;
    }
    if state[7] < 0.0 {
        state[7] = 0.0;
        corrected += 1;
    }
    corrected
}

struct Ekf {
    model: CstrModel,
    x: Vec12,
    p: Mat12,
}

impl Ekf {
    fn new(model: CstrModel, prior: Vec12) -> Self {
        let mut p = zero_mat();
        for index in 0..STATE_COUNT {
            let sigma = 0.35 * prior[index].abs().max(1.0);
            p[(index, index)] = sigma * sigma;
        }
        Self { model, x: prior, p }
    }

    fn jacobian(&self) -> Mat12 {
        let base = self.model.step_vec(&self.x, 1.0 / 60.0);
        let mut f = zero_mat();
        for j in 0..STATE_COUNT {
            let mut perturbed = self.x;
            let step = 1e-4 * self.x[j].abs().max(1.0);
            perturbed[j] += step;
            let next = self.model.step_vec(&perturbed, 1.0 / 60.0);
            for i in 0..STATE_COUNT {
                f[(i, j)] = (next[i] - base[i]) / step;
            }
        }
        f
    }

    fn predict_minute(&mut self) {
        let f = self.jacobian();
        self.x = self.model.step_vec(&self.x, 1.0 / 60.0);
        let mut p = f * self.p * f.transpose();
        for i in 0..STATE_COUNT {
            let sigma = 0.001 * self.x[i].abs().max(1.0);
            p[(i, i)] += sigma * sigma;
        }
        symmetrize(&mut p);
        self.p = p;
    }

    fn scalar_stats(&self, sensor: SensorName, observed: f64, r: f64) -> (f64, f64, f64) {
        let h = self.model.h_row(sensor);
        let ph = self.p * h;
        let predicted = self.model.h_value(&self.x, sensor);
        let s = h.dot(&ph) + r.max(1e-9);
        (predicted, s, observed - predicted)
    }

    fn scalar_update(&mut self, sensor: SensorName, observed: f64) {
        let h = self.model.h_row(sensor);
        let predicted = self.model.h_value(&self.x, sensor);
        let r = sensor.sigma(predicted).powi(2);
        let ph = self.p * h;
        let s = h.dot(&ph) + r;
        if !s.is_finite() || s <= 1e-12 {
            return;
        }
        let innovation = observed - predicted;
        let k = ph / s;
        self.x += k * innovation;
        self.clamp_state();
        // Joseph form: P = (I - k h^T) P (I - k h^T)^T + r k k^T.
        let a = Mat12::identity() - k * h.transpose();
        let mut next_p = a * self.p * a.transpose() + (k * k.transpose()) * r;
        symmetrize(&mut next_p);
        for i in 0..STATE_COUNT {
            if !next_p[(i, i)].is_finite() || next_p[(i, i)] <= 1e-12 {
                next_p[(i, i)] = 1e-12;
            }
        }
        self.p = next_p;
    }

    fn clamp_state(&mut self) {
        project_state_bounds(&mut self.x, self.model.so_sat_mg_l);
    }

    fn std(&self, index: usize) -> f64 {
        self.p[(index, index)].max(0.0).sqrt()
    }

    fn derived_std(&self, key: &str) -> f64 {
        let Some(row) = self.model.derived_gradient(key) else {
            return 0.0;
        };
        let p_row = self.p * row;
        row.dot(&p_row).max(0.0).sqrt()
    }
}

/// Deterministic standard-normal noise source for the simulated sensors.
///
/// Uses ChaCha12 (`StdRng`) seeded through `SeedableRng::seed_from_u64` and
/// `rand_distr::Normal` (Ziggurat) instead of a hand-rolled LCG + Box-Muller
/// pair, so the same request seed remains reproducible while the noise stream
/// is statistically sound and not tied to a custom generator.
struct NoiseSource {
    rng: StdRng,
    standard_normal: Normal<f64>,
}

impl NoiseSource {
    fn new(seed: u64) -> Self {
        Self {
            rng: StdRng::seed_from_u64(seed),
            standard_normal: Normal::new(0.0, 1.0).expect("unit normal parameters are valid"),
        }
    }

    fn sample_normal(&mut self) -> f64 {
        self.standard_normal.sample(&mut self.rng)
    }
}

#[derive(Debug)]
struct SensorTracker {
    status_now: &'static str,
    faulty: bool,
    critical_kind: Option<&'static str>,
    duplicated_once: bool,
    missing_streak: usize,
    constant_run: usize,
    last_value: Option<f64>,
    suspect_streak: usize,
    latest: Option<f64>,
    latest_time_min: Option<f64>,
    residual: Option<f64>,
    innovation_z: Option<f64>,
    detected_kinds: Vec<&'static str>,
}

impl SensorTracker {
    fn new() -> Self {
        Self {
            status_now: "ok",
            faulty: false,
            critical_kind: None,
            duplicated_once: false,
            missing_streak: 0,
            constant_run: 0,
            last_value: None,
            suspect_streak: 0,
            latest: None,
            latest_time_min: None,
            residual: None,
            innovation_z: None,
            detected_kinds: Vec::new(),
        }
    }

    fn begin_sample(&mut self) {
        self.residual = None;
        self.innovation_z = None;
        if self.faulty {
            self.status_now = self.critical_kind.unwrap_or("faulty");
        } else {
            self.status_now = "ok";
        }
    }
}

fn record_fault(
    faults: &mut Vec<Value>,
    tracker: &mut SensorTracker,
    sensor: SensorName,
    kind: &'static str,
    time_min: f64,
    critical: bool,
    evidence: String,
) {
    if tracker.detected_kinds.contains(&kind) {
        return;
    }
    tracker.detected_kinds.push(kind);
    if critical {
        tracker.faulty = true;
        tracker.critical_kind = Some(kind);
        tracker.status_now = kind;
    } else if !tracker.faulty {
        tracker.status_now = kind;
    }
    faults.push(json!({
        "sensor": sensor.key(),
        "sensor_label": sensor.label(),
        "kind": kind,
        "label": fault_label(kind),
        "detected_at_min": time_min,
        "critical": critical,
        "action": if critical { "excluded_from_estimator" } else { "timestamp_deduplicated" },
        "evidence": evidence,
    }));
}

fn fault_label(kind: &str) -> &'static str {
    match kind {
        "stuck" => "卡死",
        "offline" => "掉线",
        "out_of_range" => "越界",
        "duplicate_timestamp" => "重复时间戳",
        "drift_or_bias" => "漂移或偏置（残差门控）",
        _ => "传感器异常",
    }
}

fn clamp_measurement(sensor: SensorName, value: f64) -> f64 {
    let (min, max) = sensor.physical_range();
    value.clamp(min, max)
}

/// Run a deterministic state-estimation benchmark, including any injected
/// sensor faults. All numbers are produced here; callers only persist and
/// present the returned JSON.
pub fn run_estimation(request: &EstimationRequest) -> Result<EstimationOutput, Vec<FieldError>> {
    let resolved = resolve_request(request, 4320.0)?;
    let scenario = if resolved.request.faults.is_empty() {
        resolved.request.scenario.as_str().to_owned()
    } else {
        "custom".to_owned()
    };
    let scenario_label = if resolved.request.faults.is_empty() {
        resolved.request.scenario.label()
    } else {
        "自定义故障列表"
    };
    let model = CstrModel::benchmark();
    let truth_initial = model.truth_initial();
    let prior = model.prior_initial();
    let mut truth = truth_initial;
    let mut ekf = Ekf::new(model.clone(), prior);
    let mut rng = NoiseSource::new(resolved.seed);
    let mut trackers: Vec<SensorTracker> = (0..6).map(|_| SensorTracker::new()).collect();
    let mut detected_faults: Vec<Value> = Vec::new();
    let mut last_clean: [Option<f64>; 6] = [None; 6];
    let mut stuck_hold: [Option<f64>; 6] = [None; 6];
    let mut series: Vec<Value> = Vec::new();
    let mut validation_history: Vec<ValidationSample> = Vec::new();
    let mut excluded = [false; 6];

    let sample_min = resolved.sample_every_min.round() as i64;
    let total_min = resolved.duration_min.round() as i64;
    let sample_count = total_min / sample_min + 1;

    for sample_index in 0..sample_count {
        let time_min = (sample_index * sample_min) as f64;
        if sample_index > 0 {
            for _ in 0..sample_min {
                truth = model.step_full(&truth, 1.0 / 60.0);
                ekf.predict_minute();
            }
        }

        let truth_measurement = model.measurement_truth(&truth);
        let mut clean_noisy = [0.0; 6];
        for (idx, sensor) in SensorName::ALL.iter().enumerate() {
            let sigma = sensor.sigma(truth_measurement[idx]);
            clean_noisy[idx] = clamp_measurement(
                *sensor,
                truth_measurement[idx] + sigma * rng.sample_normal(),
            );
        }

        let mut readings: [Option<f64>; 6] = clean_noisy.map(Some);
        let mut duplicate_events = [false; 6];
        for fault in &resolved.faults {
            let idx = fault.sensor.index();
            let active = time_min >= fault.start_min - 1e-9 && time_min <= fault.end_min + 1e-9;
            match fault.kind {
                FaultKind::Stuck => {
                    if active {
                        if stuck_hold[idx].is_none() {
                            stuck_hold[idx] = last_clean[idx].or(Some(clean_noisy[idx]));
                        }
                        readings[idx] = stuck_hold[idx];
                    }
                }
                FaultKind::Drift => {
                    if time_min >= fault.start_min - 1e-9 {
                        let span = (fault.end_min - fault.start_min).max(1e-9);
                        let ramp = ((time_min - fault.start_min) / span).clamp(0.0, 1.0);
                        let magnitude = fault.magnitude.unwrap_or(0.0);
                        if ramp > 0.0 && magnitude != 0.0 {
                            let base = readings[idx].unwrap_or(clean_noisy[idx]);
                            readings[idx] = Some(base + magnitude * ramp);
                        }
                    }
                }
                FaultKind::Bias => {
                    if active {
                        let base = readings[idx].unwrap_or(clean_noisy[idx]);
                        readings[idx] = Some(base + fault.magnitude.unwrap_or(0.0));
                    }
                }
                FaultKind::Offline => {
                    if active {
                        readings[idx] = None;
                    }
                }
                FaultKind::OutOfRange => {
                    if active {
                        readings[idx] = Some(fault.sensor.absurd_value());
                    }
                }
                FaultKind::DuplicateTimestamp => {
                    if time_min >= fault.start_min - 1e-9 && !duplicate_events[idx] {
                        duplicate_events[idx] = true;
                    }
                }
            }
        }
        for idx in 0..6 {
            last_clean[idx] = Some(clean_noisy[idx]);
        }

        // Stage 1: deterministic data-quality checks before filter updates.
        excluded = [false; 6];
        for idx in 0..6 {
            let sensor = SensorName::ALL[idx];
            let tracker = &mut trackers[idx];
            tracker.begin_sample();
            if duplicate_events[idx] && !tracker.duplicated_once {
                tracker.duplicated_once = true;
                record_fault(
                    &mut detected_faults,
                    tracker,
                    sensor,
                    "duplicate_timestamp",
                    time_min,
                    false,
                    format!("同一时间戳 {time_min:.0} min 出现两次；保留后到行"),
                );
            }
            let reading = readings[idx];
            match reading {
                None => {
                    tracker.missing_streak += 1;
                    tracker.constant_run = 0;
                    tracker.last_value = None;
                    excluded[idx] = true;
                    if tracker.missing_streak >= 2 {
                        record_fault(
                            &mut detected_faults,
                            tracker,
                            sensor,
                            "offline",
                            time_min,
                            true,
                            format!(
                                "连续 {} 个采样缺测（no-update/掉线）",
                                tracker.missing_streak
                            ),
                        );
                    } else if !tracker.faulty {
                        tracker.status_now = "missing";
                    }
                }
                Some(value) => {
                    let (min, max) = sensor.physical_range();
                    if !value.is_finite() || value < min || value > max {
                        tracker.missing_streak = 0;
                        tracker.constant_run = 0;
                        tracker.last_value = None;
                        excluded[idx] = true;
                        record_fault(
                            &mut detected_faults,
                            tracker,
                            sensor,
                            "out_of_range",
                            time_min,
                            true,
                            format!(
                                "读数 {value:.4} {} 超出物理范围 [{min}, {max}]；已隔离",
                                sensor.unit()
                            ),
                        );
                    } else {
                        tracker.missing_streak = 0;
                        if tracker
                            .last_value
                            .is_some_and(|last| (last - value).abs() <= 1e-12)
                        {
                            tracker.constant_run += 1;
                        } else {
                            tracker.constant_run = 1;
                        }
                        tracker.last_value = Some(value);
                        tracker.latest = Some(value);
                        tracker.latest_time_min = Some(time_min);
                        if tracker.constant_run >= STUCK_RUN_LIMIT
                            && !tracker.faulty
                            && value > min + 1e-6
                            && value < max - 1e-6
                        {
                            record_fault(
                                &mut detected_faults,
                                tracker,
                                sensor,
                                "stuck",
                                time_min,
                                true,
                                format!(
                                    "连续 {} 个采样保持同一值 {value:.6} {}",
                                    tracker.constant_run,
                                    sensor.unit()
                                ),
                            );
                        }
                        if tracker.faulty {
                            excluded[idx] = true;
                        }
                    }
                }
            }
        }

        // Stage 2: EKF measurement updates with robust innovation gating.
        for idx in 0..6 {
            let sensor = SensorName::ALL[idx];
            if excluded[idx] || trackers[idx].faulty {
                continue;
            }
            let Some(observed) = readings[idx] else {
                continue;
            };
            let predicted = model.h_value(&ekf.x, sensor);
            let r = sensor.sigma(predicted).powi(2);
            let (predicted, s, innovation) = ekf.scalar_stats(sensor, observed, r);
            let z = innovation / s.sqrt();
            let tracker = &mut trackers[idx];
            tracker.residual = Some(innovation);
            tracker.innovation_z = Some(z);
            if time_min >= DETECTION_WARMUP_MIN && z.abs() > INNOVATION_Z_LIMIT {
                tracker.suspect_streak += 1;
                if tracker.suspect_streak >= SUSPECT_STREAK_LIMIT {
                    record_fault(
                        &mut detected_faults,
                        tracker,
                        sensor,
                        "drift_or_bias",
                        time_min,
                        true,
                        format!(
                            "连续 {} 个采样归一化残差 |z|>{INNOVATION_Z_LIMIT:.1}；预测 {predicted:.4}，观测 {observed:.4}，残差 {innovation:+.4} {}",
                            tracker.suspect_streak,
                            sensor.unit()
                        ),
                    );
                } else if !tracker.faulty {
                    tracker.status_now = "suspect";
                }
                continue;
            }
            tracker.suspect_streak = 0;
            ekf.scalar_update(sensor, observed);
        }

        // Snapshot estimates and truth for validation.
        let truth_vec = state_to_vec(&truth);
        let mut estimates = serde_json::Map::new();
        for key in [
            "cod", "bod", "ss", "nh4_n", "no3_n", "do", "tn", "x_bh", "x_ba", "xs",
        ] {
            let value = model.derived_value(&ekf.x, key).unwrap_or(0.0);
            let std = ekf.derived_std(key);
            estimates.insert(
                key.to_owned(),
                json!({
                    "value": value,
                    "std": std,
                    "ci95_low": (value - 1.96 * std).max(0.0),
                    "ci95_high": value + 1.96 * std,
                }),
            );
        }
        let mut sensor_series = serde_json::Map::new();
        for (idx, sensor) in SensorName::ALL.iter().enumerate() {
            let tracker = &trackers[idx];
            let displayed_status = if tracker.faulty {
                tracker.critical_kind.unwrap_or("faulty")
            } else {
                tracker.status_now
            };
            sensor_series.insert(
                sensor.key().to_owned(),
                json!({
                    "raw": readings[idx],
                    "status": displayed_status,
                    "excluded": tracker.faulty || excluded[idx],
                    "residual": tracker.residual,
                    "innovation_z": tracker.innovation_z,
                }),
            );
        }
        series.push(json!({
            "time_min": time_min,
            "sensors": sensor_series,
            "estimates": estimates,
        }));

        if time_min + 1e-9 >= EVAL_FROM_MIN {
            let mut est_vec = Vec12::zeros();
            let mut std_vec = Vec12::zeros();
            for index in 0..STATE_COUNT {
                est_vec[index] = ekf.x[index];
                std_vec[index] = ekf.std(index);
            }
            validation_history.push(ValidationSample {
                truth: truth_vec,
                estimate: est_vec,
                std: std_vec,
            });
        }
    }

    // Sensor health and final soft-sensor snapshots.
    let mut health = Vec::new();
    for (idx, sensor) in SensorName::ALL.iter().enumerate() {
        let tracker = &trackers[idx];
        let status = if tracker.faulty {
            tracker.critical_kind.unwrap_or("faulty")
        } else {
            tracker.status_now
        };
        if tracker.faulty {
            health.push(json!({
                "sensor": sensor.key(),
                "sensor_label": sensor.label(),
                "unit": sensor.unit(),
                "status": status,
                "latest": tracker.latest,
                "latest_time_min": tracker.latest_time_min,
                "residual": tracker.residual,
                "innovation_z": tracker.innovation_z,
                "excluded": true,
            }));
        } else {
            health.push(json!({
                "sensor": sensor.key(),
                "sensor_label": sensor.label(),
                "unit": sensor.unit(),
                "status": status,
                "latest": tracker.latest,
                "latest_time_min": tracker.latest_time_min,
                "residual": tracker.residual,
                "innovation_z": tracker.innovation_z,
                "excluded": excluded[idx],
            }));
        }
    }

    let soft_defs: [(&str, &str, &str); 10] = [
        ("cod", "COD", "soft_sensor"),
        ("bod", "BOD5（模型代理）", "soft_sensor"),
        ("ss", "SS", "soft_sensor"),
        ("nh4_n", "NH4-N", "soft_sensor"),
        ("no3_n", "NO3-N", "soft_sensor"),
        ("do", "DO", "soft_sensor"),
        ("tn", "TN", "soft_sensor"),
        ("x_bh", "异养菌 X_BH", "hidden_state"),
        ("x_ba", "自养菌 X_BA", "hidden_state"),
        ("xs", "慢速可降解基质 X_S", "hidden_state"),
    ];
    let mut soft_sensors = serde_json::Map::new();
    for (key, label, kind) in soft_defs {
        let value = model.derived_value(&ekf.x, key).unwrap_or(0.0);
        let std = ekf.derived_std(key);
        let relative_std_pct = if value.abs() > 1e-9 {
            100.0 * std / value.abs()
        } else {
            0.0
        };
        let measured = matches!(key, "nh4_n" | "no3_n" | "do");
        soft_sensors.insert(
            key.to_owned(),
            json!({
                "key": key,
                "label": label,
                "unit": "mg/L",
                "kind": kind,
                "value": value,
                "std": std,
                "ci95_low": (value - 1.96 * std).max(0.0),
                "ci95_high": value + 1.96 * std,
                "relative_std_pct": relative_std_pct,
                "measured": false,
                "method": METHOD,
                "note": if measured {
                    "模型状态估计值；虽有对应在线仪表，仍以滤波融合结果给出，不是实验室实测"
                } else {
                    "由在线仪表经 EKF 估计的软测量，不是实验室实测"
                },
            }),
        );
    }

    let validation = build_validation(&validation_history, &ekf.model);
    let hidden_ok = validation["within_threshold"] == Value::Bool(true);

    let uncertainty_pct = ["x_bh", "x_ba", "xs", "nh4_n", "no3_n", "do"]
        .iter()
        .map(|key| {
            let value = model.derived_value(&ekf.x, key).unwrap_or(0.0);
            let std = ekf.derived_std(key);
            if value.abs() > 1e-6 {
                100.0 * std / value.abs()
            } else {
                0.0
            }
        })
        .fold(0.0_f64, f64::max);
    let uncertainty_pct = (uncertainty_pct * 10.0).round() / 10.0;

    let critical_faults = detected_faults
        .iter()
        .filter(|fault| fault["critical"] == Value::Bool(true))
        .count();
    let fault_kinds: Vec<&str> = detected_faults
        .iter()
        .filter_map(|fault| fault["kind"].as_str())
        .collect();
    let mut data_quality = 100.0_f64;
    for kind in &fault_kinds {
        data_quality -= match *kind {
            "stuck" | "offline" | "out_of_range" => 25.0,
            "drift_or_bias" => 18.0,
            "duplicate_timestamp" => 5.0,
            _ => 10.0,
        };
    }
    let data_quality = (data_quality.clamp(0.0, 100.0) * 10.0).round() / 10.0;
    let mut faulty_sensors: Vec<&str> = detected_faults
        .iter()
        .filter(|fault| fault["critical"] == Value::Bool(true))
        .filter_map(|fault| fault["sensor"].as_str())
        .collect();
    faulty_sensors.sort_unstable();
    faulty_sensors.dedup();

    let auto_execution_allowed = critical_faults == 0
        && data_quality >= MIN_DATA_QUALITY_SCORE
        && uncertainty_pct <= UNCERTAINTY_LIMIT_PCT;
    let confidence = (1.0 - uncertainty_pct / 100.0).clamp(0.0, 1.0);
    let confidence_level = if confidence >= 0.8 {
        "high"
    } else if confidence >= 0.5 {
        "medium"
    } else {
        "low"
    };
    let safe_strategy = if auto_execution_allowed {
        json!({
            "auto_execution_allowed": true,
            "degraded": false,
            "strategy": "normal_simulation",
            "reason": format!(
                "在线通道健康；数据质量 {data_quality:.1}/100；后验不确定度 {uncertainty_pct:.1}%，低于 {UNCERTAINTY_LIMIT_PCT:.0}% 门槛"
            ),
            "hold_current_controls": false,
            "recommended_profile": {
                "do_setpoint_mg_l": 2.0,
                "internal_recirc_ratio": 1.0,
                "ras_ratio": 1.0,
                "was_ratio": 0.02,
                "pac_dose_mg_l": 0.0
            },
            "diagnostic_requests": Vec::<Value>::new(),
            "calibration_experiment_request": {
                "type": "calibration_experiment",
                "status": "not_needed",
                "suggested_endpoint": "POST /api/v1/calibrations",
                "note": "not requested while the estimate is trusted"
            },
            "simulation_only": true,
            "field_write": false
        })
    } else {
        let faulty_text = if faulty_sensors.is_empty() {
            "无严重仪表故障（主要原因是估计不确定度超限）".to_owned()
        } else {
            faulty_sensors.join("、")
        };
        json!({
            "auto_execution_allowed": false,
            "degraded": true,
            "strategy": "degraded_hold_current",
            "reason": format!(
                "检测到严重传感器异常（{faulty_text}）；数据质量 {data_quality:.1}/100，后验不确定度 {uncertainty_pct:.1}%；禁止基于坏数据自动执行，保持当前控制并请求诊断"
            ),
            "hold_current_controls": true,
            "recommended_profile": {
                "do_setpoint_mg_l": 2.0,
                "internal_recirc_ratio": 1.0,
                "ras_ratio": 1.0,
                "was_ratio": 0.02,
                "pac_dose_mg_l": 0.0
            },
            "diagnostic_requests": faulty_sensors.iter().map(|sensor| json!({
                "type": "sensor_diagnostic",
                "sensor": sensor,
                "priority": "high",
                "action": "inspect_or_replace_sensor_and_verify_with_grab_sample",
                "note": "请求人工或自动诊断实验；未恢复前不得基于该通道自动执行"
            })).collect::<Vec<_>>(),
            "calibration_experiment_request": {
                "type": "calibration_experiment",
                "status": "requested",
                "suggested_endpoint": "POST /api/v1/calibrations",
                "note": "修复仪表并采集有效数据后，用带 QC 的数据集发起候选标定；0.0.43 不自动改生产参数"
            },
            "simulation_only": true,
            "field_write": false
        })
    };

    let recommendation = if auto_execution_allowed {
        format!(
            "滤波已收敛：隐藏状态最大相对误差 {}%；在线通道健康。可继续仿真内自动闭环；现场写入仍需 0.0.46 安全执行器与人工边界确认。",
            validation["max_error_pct"].as_f64().unwrap_or(0.0)
        )
    } else {
        format!(
            "已隔离故障通道（{}），停止自动执行并保持当前控制；请求检查/更换仪表并做实验室比对，恢复后用同一工况复跑 EKF 确认残差回到 5σ 内；需要时带清洗后的数据集发起候选标定。",
            if faulty_sensors.is_empty() {
                "不确定度超限".to_owned()
            } else {
                faulty_sensors.join("、")
            }
        )
    };

    let summary = json!({
        "method": METHOD,
        "scenario": scenario,
        "scenario_label": scenario_label,
        "duration_min": resolved.duration_min,
        "sample_every_min": resolved.sample_every_min,
        "samples": sample_count,
        "data_quality_score": data_quality,
        "confidence": confidence,
        "confidence_level": confidence_level,
        "uncertainty_pct": uncertainty_pct,
        "auto_execution_allowed": auto_execution_allowed,
        "degraded": !auto_execution_allowed,
        "fault_count": detected_faults.len(),
        "critical_fault_count": critical_faults,
        "faulty_sensors": faulty_sensors,
        "max_hidden_state_error_pct": validation["max_error_pct"],
        "hidden_state_within_threshold": hidden_ok,
        "ci95_coverage_overall": validation["ci95_coverage_overall"],
        "simulation_only": true,
        "field_write": false,
    });

    let model_json = json!({
        "name": "ASM1 CSTR benchmark",
        "volume_m3": model.volume_m3,
        "flow_m3_h": model.flow_m3_h,
        "hrt_h": model.volume_m3 / model.flow_m3_h,
        "kla_h": model.kla_h,
        "temperature_c": model.temperature_c,
        "state_vector": ["S_I","S_S","X_I","X_S","X_BH","X_BA","X_P","S_O","S_NO","S_NH","S_ND","X_ND"],
        "held_constant": {"S_ALK": model.salk},
        "influent": {"cod": 420.0, "nh4_n": 32.0, "no3_n": 0.8, "do": 1.0, "alkalinity": 300.0},
        "note": MODEL_SCOPE,
    });

    let injected = resolved
        .faults
        .iter()
        .map(|fault| {
            json!({
                "sensor": fault.sensor.key(),
                "sensor_label": fault.sensor.label(),
                "kind": fault.kind.as_str(),
                "label": fault.kind.label(),
                "start_min": fault.start_min,
                "end_min": fault.end_min,
                "magnitude": fault.magnitude,
                "unit": if fault.magnitude.is_some() { Some(fault.sensor.unit()) } else { None },
            })
        })
        .collect::<Vec<_>>();

    let result = json!({
        "method": METHOD,
        "scope": MODEL_SCOPE,
        "model": model_json,
        "seed": resolved.seed,
        "simulation_only": true,
        "field_write": false,
        "summary": summary,
        "injected_faults": injected,
        "faults": detected_faults,
        "sensor_health": health,
        "soft_sensors": soft_sensors,
        "hidden_state_validation": validation,
        "safety": safe_strategy,
        "recommendation": recommendation,
        "series": series,
        "note": "0.0.43 用 ASM1 CSTR 单池基准验证 EKF/软测量/故障隔离与 AI 闭环降级；仿真真值只用于验收，不是现场实测，也不代表 ASM2d 整厂观测器。",
    });

    Ok(EstimationOutput {
        scenario,
        summary: result["summary"].clone(),
        result,
    })
}

#[derive(Debug, Clone)]
struct ValidationSample {
    truth: Vec12,
    estimate: Vec12,
    std: Vec12,
}

fn build_validation(history: &[ValidationSample], model: &CstrModel) -> Value {
    let definitions: [(&str, &str, usize, f64); 6] = [
        ("x_bh", "异养菌 X_BH", 4, 15.0),
        ("x_ba", "自养菌 X_BA", 5, 20.0),
        ("xs", "慢速可降解基质 X_S", 3, 20.0),
        ("so", "溶解氧 DO", 7, 10.0),
        ("sno", "硝态氮 NO3-N", 8, 10.0),
        ("snh", "氨氮 NH4-N", 9, 10.0),
    ];
    let mut states = Vec::new();
    let mut max_error = 0.0_f64;
    let mut within_all = true;
    let mut coverage_sum = 0.0_f64;
    if history.is_empty() {
        return json!({
            "note": "仿真真值仅用于验收，不是现场实测",
            "evaluation_from_min": EVAL_FROM_MIN,
            "thresholds_pct": {},
            "states": [],
            "within_threshold": false,
            "max_error_pct": null,
            "ci95_coverage_overall": null,
        });
    }
    for (key, label, index, threshold) in definitions {
        let mut mean_error = 0.0;
        let mut max_state_error: f64 = 0.0;
        let mut covered = 0_usize;
        for sample in history {
            let truth = sample.truth[index];
            let estimate = sample.estimate[index];
            let abs_error = (estimate - truth).abs();
            let relative = 100.0 * abs_error / truth.abs().max(1.0);
            mean_error += relative;
            max_state_error = max_state_error.max(relative);
            if abs_error <= 1.96 * sample.std[index].max(0.0) {
                covered += 1;
            }
        }
        let n = history.len() as f64;
        mean_error /= n;
        let coverage = covered as f64 / n;
        coverage_sum += coverage;
        let last = history.last().expect("non-empty history");
        let truth_final = last.truth[index];
        let estimate_final = last.estimate[index];
        let within = mean_error <= threshold;
        within_all &= within;
        max_error = max_error.max(mean_error);
        states.push(json!({
            "key": key,
            "label": label,
            "unit": "mg/L",
            "truth_final": truth_final,
            "estimate_final": estimate_final,
            "final_abs_error": (estimate_final - truth_final).abs(),
            "final_relative_error_pct": 100.0 * (estimate_final - truth_final).abs() / truth_final.abs().max(1.0),
            "mean_abs_error_pct": mean_error,
            "max_abs_error_pct": max_state_error,
            "threshold_pct": threshold,
            "within_threshold": within,
            "ci95_coverage": coverage,
        }));
    }
    let coverage_overall = coverage_sum / definitions.len() as f64;
    let thresholds: serde_json::Map<String, Value> = definitions
        .iter()
        .map(|(key, _, _, threshold)| ((*key).to_owned(), json!(threshold)))
        .collect();
    json!({
        "note": "仿真真值仅用于验收，不是现场实测；误差从 t>=240 min 起统计",
        "evaluation_from_min": EVAL_FROM_MIN,
        "evaluated_samples": history.len(),
        "thresholds_pct": thresholds,
        "states": states,
        "within_threshold": within_all,
        "max_error_pct": max_error,
        "ci95_coverage_overall": coverage_overall,
        "truth_initial_prior_note": format!("ASM1 CSTR {} m3, Q {} m3/h", model.volume_m3, model.flow_m3_h),
    })
}

/// Compact guard consumed by the AI decision loop. Does not retain the full
/// series; only the safe-execution decision and evidence summary.
#[derive(Debug, Clone)]
pub struct EstimateGuard {
    pub scenario: String,
    pub data_quality_score: f64,
    pub confidence: f64,
    pub confidence_level: String,
    pub uncertainty_pct: f64,
    pub auto_execution_allowed: bool,
    pub degraded: bool,
    pub faults: Vec<Value>,
    pub faulty_sensors: Vec<String>,
    pub safe_strategy: Value,
    pub hidden_state_within_threshold: bool,
    pub max_hidden_state_error_pct: Option<f64>,
    pub soft_sensors: Value,
    pub model_scope: String,
}

impl EstimateGuard {
    pub fn evidence_json(&self) -> Value {
        json!({
            "method": METHOD,
            "scope": self.model_scope,
            "scenario": self.scenario,
            "data_quality_score": self.data_quality_score,
            "confidence": self.confidence,
            "confidence_level": self.confidence_level,
            "uncertainty_pct": self.uncertainty_pct,
            "auto_execution_allowed": self.auto_execution_allowed,
            "degraded": self.degraded,
            "faults": self.faults,
            "faulty_sensors": self.faulty_sensors,
            "safe_strategy": self.safe_strategy,
            "hidden_state_within_threshold": self.hidden_state_within_threshold,
            "max_hidden_state_error_pct": self.max_hidden_state_error_pct,
            "soft_sensors": self.soft_sensors,
            "simulation_only": true,
            "field_write": false,
        })
    }
}

const GUARD_DURATION_MIN: f64 = 720.0;

/// Run the 12-hour EKF guard benchmark used by the AI decision loop. With an
/// empty `faults` slice this is a clean stream; injected faults are applied to
/// the same deterministic scenario every cycle.
pub fn estimation_guard(faults: &[SensorFaultSpec]) -> Result<EstimateGuard, String> {
    let request = EstimationRequest {
        name: "AI 闭环状态估计门控".to_owned(),
        scenario: if faults.is_empty() {
            EstimationScenario::Clean
        } else {
            EstimationScenario::Compound
        },
        faults: faults.to_vec(),
        duration_min: GUARD_DURATION_MIN,
        sample_every_min: DEFAULT_SAMPLE_EVERY_MIN,
        seed: None,
    };
    let output = run_estimation(&request).map_err(|errors| {
        errors
            .into_iter()
            .map(|error| format!("{}: {}", error.field, error.detail))
            .collect::<Vec<_>>()
            .join("; ")
    })?;
    let result = &output.result;
    let summary = &result["summary"];
    Ok(EstimateGuard {
        scenario: output.scenario,
        data_quality_score: summary["data_quality_score"].as_f64().unwrap_or(0.0),
        confidence: summary["confidence"].as_f64().unwrap_or(0.0),
        confidence_level: summary["confidence_level"]
            .as_str()
            .unwrap_or("low")
            .to_owned(),
        uncertainty_pct: summary["uncertainty_pct"].as_f64().unwrap_or(100.0),
        auto_execution_allowed: summary["auto_execution_allowed"] == Value::Bool(true),
        degraded: summary["degraded"] == Value::Bool(true),
        faults: result["faults"].as_array().cloned().unwrap_or_default(),
        faulty_sensors: summary["faulty_sensors"]
            .as_array()
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default(),
        safe_strategy: result["safety"].clone(),
        hidden_state_within_threshold: summary["hidden_state_within_threshold"]
            == Value::Bool(true),
        max_hidden_state_error_pct: summary["max_hidden_state_error_pct"].as_f64(),
        soft_sensors: result["soft_sensors"].clone(),
        model_scope: MODEL_SCOPE.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn default_request(scenario: EstimationScenario) -> EstimationRequest {
        EstimationRequest {
            name: format!("test-{}", scenario.as_str()),
            scenario,
            ..EstimationRequest::default()
        }
    }

    #[test]
    fn seeded_noise_is_reproducible_and_standard_normal() {
        let mut first = NoiseSource::new(42);
        let mut second = NoiseSource::new(42);
        let mut third = NoiseSource::new(43);
        let mut sum = 0.0_f64;
        let mut sum_sq = 0.0_f64;
        let count = 20_000;
        for _ in 0..count {
            let value = first.sample_normal();
            let repeated = second.sample_normal();
            assert_eq!(value.to_bits(), repeated.to_bits());
            sum += value;
            sum_sq += value * value;
        }
        let mean = sum / count as f64;
        let variance = sum_sq / count as f64 - mean * mean;
        assert!(mean.abs() < 0.05, "normal mean drifted: {mean}");
        assert!(
            (variance - 1.0).abs() < 0.08,
            "normal variance drifted: {variance}"
        );
        let mut baseline = NoiseSource::new(42);
        assert_ne!(
            baseline.sample_normal().to_bits(),
            third.sample_normal().to_bits()
        );
    }

    #[test]
    fn clean_ekf_estimates_hidden_states_within_threshold() {
        let output =
            run_estimation(&default_request(EstimationScenario::Clean)).expect("clean run");
        let result = &output.result;
        let summary = &result["summary"];
        assert_eq!(result["method"], METHOD);
        assert_eq!(summary["fault_count"], 0);
        assert_eq!(summary["data_quality_score"], 100.0);
        assert_eq!(summary["auto_execution_allowed"], true);
        assert_eq!(summary["degraded"], false);
        assert_eq!(summary["hidden_state_within_threshold"], true, "{summary}");
        assert!(
            summary["max_hidden_state_error_pct"].as_f64().unwrap() < 15.0,
            "{summary}"
        );
        assert!(
            summary["ci95_coverage_overall"].as_f64().unwrap() > 0.7,
            "{summary}"
        );
        let soft = &result["soft_sensors"];
        for key in ["x_bh", "x_ba", "xs", "cod", "tn"] {
            assert_eq!(soft[key]["measured"], false, "{key}");
            assert_eq!(soft[key]["method"], METHOD);
            let low = soft[key]["ci95_low"].as_f64().unwrap();
            let high = soft[key]["ci95_high"].as_f64().unwrap();
            let value = soft[key]["value"].as_f64().unwrap();
            assert!(low <= value && value <= high, "{key}: {low} {value} {high}");
            assert!(
                soft[key]["std"].as_f64().unwrap() > 0.0,
                "{key} std must be positive"
            );
        }
        assert!(result["series"].as_array().unwrap().len() >= 90);
        assert_eq!(result["safety"]["auto_execution_allowed"], true);
        assert_eq!(result["field_write"], false);
    }

    #[test]
    fn compound_faults_are_localized_and_block_auto_execution() {
        let output =
            run_estimation(&default_request(EstimationScenario::Compound)).expect("compound run");
        let result = &output.result;
        let summary = &result["summary"];
        let faults = result["faults"].as_array().unwrap();
        let sensors: Vec<&str> = faults
            .iter()
            .filter_map(|fault| fault["sensor"].as_str())
            .collect();
        assert!(sensors.contains(&"do"), "{faults:?}");
        assert!(sensors.contains(&"nh4_n"), "{faults:?}");
        assert!(sensors.contains(&"cod"), "{faults:?}");
        assert!(faults.iter().any(|fault| fault["kind"] == "stuck"));
        assert!(faults.iter().any(|fault| fault["kind"] == "offline"));
        assert!(faults
            .iter()
            .any(|fault| fault["kind"] == "drift_or_bias" && fault["sensor"] == "nh4_n"));
        assert_eq!(summary["auto_execution_allowed"], false, "{summary}");
        assert_eq!(summary["degraded"], true);
        assert!(summary["data_quality_score"].as_f64().unwrap() < 80.0);
        assert!(result["safety"]["hold_current_controls"] == true);
        assert!(result["safety"]["diagnostic_requests"]
            .as_array()
            .is_some_and(|items| !items.is_empty()));
        assert_eq!(
            result["safety"]["calibration_experiment_request"]["status"],
            "requested"
        );
        // Even with three bad channels the filter uses the remaining trusted
        // channels and stays close to the simulated hidden states.
        assert_eq!(summary["hidden_state_within_threshold"], true, "{summary}");
    }

    #[test]
    fn stuck_drift_offline_detected_quickly_and_located() {
        for (scenario, sensor, kind) in [
            (EstimationScenario::DoStuck, "do", "stuck"),
            (EstimationScenario::Nh4Drift, "nh4_n", "drift_or_bias"),
            (EstimationScenario::CodOffline, "cod", "offline"),
        ] {
            let output = run_estimation(&default_request(scenario)).expect("fault run");
            let faults = output.result["faults"].as_array().unwrap();
            let hit = faults.iter().find(|fault| {
                fault["sensor"] == sensor
                    && (fault["kind"] == kind || fault["kind"] == "drift_or_bias")
            });
            assert!(hit.is_some(), "{scenario:?}: {faults:?}");
            let detected_at = hit.unwrap()["detected_at_min"].as_f64().unwrap();
            assert!(
                detected_at <= 720.0,
                "{scenario:?} detected too late at {detected_at}"
            );
            assert_eq!(output.result["summary"]["auto_execution_allowed"], false);
            assert_eq!(
                output.result["summary"]["hidden_state_within_threshold"],
                true
            );
        }
    }

    #[test]
    fn bias_out_of_range_and_duplicate_are_detected() {
        let request = EstimationRequest {
            name: "custom-faults".to_owned(),
            faults: vec![
                SensorFaultSpec {
                    sensor: SensorName::Cod,
                    kind: FaultKind::Bias,
                    start_min: Some(240.0),
                    end_min: None,
                    magnitude: Some(300.0),
                },
                SensorFaultSpec {
                    sensor: SensorName::Ss,
                    kind: FaultKind::OutOfRange,
                    start_min: Some(300.0),
                    end_min: None,
                    magnitude: None,
                },
                SensorFaultSpec {
                    sensor: SensorName::Cod,
                    kind: FaultKind::DuplicateTimestamp,
                    start_min: Some(360.0),
                    end_min: None,
                    magnitude: None,
                },
            ],
            ..EstimationRequest::default()
        };
        let output = run_estimation(&request).expect("custom faults");
        let faults = output.result["faults"].as_array().unwrap();
        assert!(faults
            .iter()
            .any(|fault| fault["sensor"] == "cod" && fault["kind"] == "drift_or_bias"));
        assert!(faults
            .iter()
            .any(|fault| fault["sensor"] == "ss" && fault["kind"] == "out_of_range"));
        assert!(faults
            .iter()
            .any(|fault| fault["sensor"] == "cod" && fault["kind"] == "duplicate_timestamp"));
        assert_eq!(output.result["summary"]["auto_execution_allowed"], false);
        assert_eq!(output.result["summary"]["degraded"], true);
    }

    #[test]
    fn invalid_requests_are_rejected() {
        let request = EstimationRequest {
            name: " ".to_owned(),
            duration_min: 10.0,
            sample_every_min: 7.5,
            faults: vec![SensorFaultSpec {
                sensor: SensorName::Do,
                kind: FaultKind::Drift,
                start_min: Some(100.0),
                end_min: Some(100.0),
                magnitude: Some(0.0),
            }],
            ..EstimationRequest::default()
        };
        let errors = resolve_request(&request, 4320.0).expect_err("must reject");
        let fields: Vec<&str> = errors.iter().map(|error| error.field.as_str()).collect();
        assert!(fields.contains(&"name"));
        assert!(fields.contains(&"duration_min"));
        assert!(fields.contains(&"sample_every_min"));
        assert!(fields.iter().any(|field| field.starts_with("faults[0]")));
    }

    #[test]
    fn state_projection_counts_and_clamps_violations() {
        let mut state = Vec12::zeros();
        state[0] = -3.0;
        state[1] = f64::NAN;
        state[7] = 99.0;
        state[8] = 2.0;
        let corrected = project_state_bounds(&mut state, 8.0);
        assert_eq!(corrected, 3);
        assert_eq!(state[0], 0.0);
        assert_eq!(state[1], 0.0);
        assert_eq!(state[7], 8.0);
        assert_eq!(state[8], 2.0);
    }

    #[test]
    fn estimate_guard_reports_clean_allowed_and_fault_blocked() {
        let clean = estimation_guard(&[]).expect("clean guard");
        assert!(clean.auto_execution_allowed);
        assert!(!clean.degraded);
        let faults = EstimationScenario::Compound.specs();
        let blocked = estimation_guard(&faults).expect("fault guard");
        assert!(!blocked.auto_execution_allowed);
        assert!(blocked.degraded);
        assert!(!blocked.faulty_sensors.is_empty());
        assert_eq!(blocked.safe_strategy["hold_current_controls"], true);
    }
}
