//! Multi-objective constrained MPC for the ASM2d plant (V2 0.0.46).
//!
//! The optimizer is intentionally a *linearized gain MPC*: the nonlinear
//! ASM2d plant is simulated around the current operating point to identify a
//! local normalized gain matrix, then a constrained quadratic program is
//! solved with Clarabel (interior point) using nalgebra for matrix assembly.
//! The QP plans a 24-72 h control trajectory with bounds, per-step move limits
//! and soft effluent constraints. The first control move is verified against
//! the full ASM2d simulator before it is recommended; if the solver fails or
//! the verified move does not improve the objective, the current controls are
//! held. This is a simulation-only advisory layer: `field_write` is always
//! false and no actuator command bypasses the existing guardrail pipeline.

use aquapilot_model::asm2d::Asm2dParams;
use aquapilot_model::asm2d_plant::{
    simulate_asm2d, Asm2dPlantConfig, Asm2dPlantSnapshot, Asm2dSimulationConfig,
};
use clarabel::algebra::CscMatrix;
use clarabel::solver::{
    DefaultSettingsBuilder, DefaultSolver, IPSolver, NonnegativeConeT, SolverStatus,
};
use nalgebra::{DMatrix, DVector};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uom::si::f64::{MassConcentration, Ratio, Time};
use uom::si::mass_concentration::milligram_per_liter;
use uom::si::ratio::ratio;
use uom::si::time::hour;

use crate::error::FieldError;
use crate::runner::ModelKind;
use crate::study::{apply_controls, StudyControls};

const DEFAULT_CONFIG: &str = include_str!("../../../fixtures/a2o-asm2d-pac-tertiary.json");

pub const CONTROL_NAMES: [&str; 5] = [
    "do_setpoint",
    "internal_recirc",
    "ras_ratio",
    "was_ratio",
    "pac_dose",
];

/// Safe design envelope for MPC. It is a subset of the automation whitelist in
/// `automation.rs`; the automation guardrail remains the final authority.
const CONTROL_BOUNDS: [(f64, f64, f64); 5] = [
    (1.0, 4.0, 0.10),    // DO setpoint, mg/L, max step per control interval
    (0.5, 4.0, 0.5),     // internal recycle ratio
    (0.4, 1.5, 0.2),     // RAS ratio
    (0.005, 0.05, 0.01), // WAS ratio
    (0.0, 60.0, 15.0),   // PAC dose, mg/L
];
const CONTROL_PERTURBATION: [f64; 5] = [0.25, 0.25, 0.1, 0.005, 5.0];
const PAC_NORM_MG_L: f64 = 60.0;
const EFFLUENT_MARGIN: f64 = 0.80;
const SLACK_PENALTY: f64 = 1.0e3;
const MAX_Q_MATRIX_DIM: usize = 256;

fn default_request_name() -> String {
    "滚动 MPC".to_owned()
}

fn default_horizon_h() -> f64 {
    48.0
}

fn default_stages() -> usize {
    4
}

fn default_model() -> ModelKind {
    ModelKind::Asm2d
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MpcEffluentLimits {
    #[serde(default = "default_cod_limit")]
    pub cod: f64,
    #[serde(default = "default_bod_limit")]
    pub bod5: f64,
    #[serde(default = "default_ss_limit")]
    pub ss: f64,
    #[serde(default = "default_nh4_limit")]
    pub nh4_n: f64,
    #[serde(default = "default_tn_limit")]
    pub tn: f64,
    #[serde(default = "default_tp_limit")]
    pub tp: f64,
}

fn default_cod_limit() -> f64 {
    50.0
}
fn default_bod_limit() -> f64 {
    10.0
}
fn default_ss_limit() -> f64 {
    10.0
}
fn default_nh4_limit() -> f64 {
    5.0
}
fn default_tn_limit() -> f64 {
    15.0
}
fn default_tp_limit() -> f64 {
    0.5
}

impl Default for MpcEffluentLimits {
    fn default() -> Self {
        Self {
            cod: default_cod_limit(),
            bod5: default_bod_limit(),
            ss: default_ss_limit(),
            nh4_n: default_nh4_limit(),
            tn: default_tn_limit(),
            tp: default_tp_limit(),
        }
    }
}

impl MpcEffluentLimits {
    fn as_array(self) -> [f64; 6] {
        [self.cod, self.bod5, self.ss, self.nh4_n, self.tn, self.tp]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MpcScenarioKind {
    #[default]
    Normal,
    Storm,
    LowTemp,
    ShockLoad,
    FanFault,
}

impl MpcScenarioKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Storm => "storm",
            Self::LowTemp => "low_temp",
            Self::ShockLoad => "shock_load",
            Self::FanFault => "fan_fault",
        }
    }
}

fn default_scenarios() -> Vec<MpcScenarioKind> {
    vec![
        MpcScenarioKind::Normal,
        MpcScenarioKind::Storm,
        MpcScenarioKind::LowTemp,
    ]
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MpcObjective {
    /// Weight on squared normalized effluent concentrations.
    #[serde(default = "default_effluent_weight")]
    pub effluent_weight: f64,
    /// Weight on squared normalized aeration load (energy proxy).
    #[serde(default = "default_energy_weight")]
    pub energy_weight: f64,
    /// Weight on squared PAC dose / 60 mg/L.
    #[serde(default = "default_chemical_weight")]
    pub chemical_weight: f64,
    /// Weight on squared WAS flow / baseline WAS flow.
    #[serde(default = "default_sludge_weight")]
    pub sludge_weight: f64,
    /// Weight on normalized control moves.
    #[serde(default = "default_move_weight")]
    pub move_weight: f64,
    /// Extra multiplier on terminal-stage effluent weights (0 = disabled;
    /// terminal effluent weight = effluent_weight * (1 + this value)).
    #[serde(default)]
    pub terminal_effluent_weight: f64,
    /// Scale on terminal-stage effluent margin constraints in (0.5..=1.0);
    /// 1.0 keeps the nominal margin, 0.8 tightens the terminal margin by 20%.
    #[serde(default = "default_terminal_limit_scale")]
    pub terminal_limit_scale: f64,
}

fn default_terminal_limit_scale() -> f64 {
    1.0
}

fn default_effluent_weight() -> f64 {
    1.0
}
fn default_energy_weight() -> f64 {
    0.15
}
fn default_chemical_weight() -> f64 {
    0.10
}
fn default_sludge_weight() -> f64 {
    0.05
}
fn default_move_weight() -> f64 {
    0.20
}

impl Default for MpcObjective {
    fn default() -> Self {
        Self {
            effluent_weight: default_effluent_weight(),
            energy_weight: default_energy_weight(),
            chemical_weight: default_chemical_weight(),
            sludge_weight: default_sludge_weight(),
            move_weight: default_move_weight(),
            terminal_effluent_weight: 0.0,
            terminal_limit_scale: 1.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MpcRequest {
    #[serde(default = "default_request_name")]
    pub name: String,
    #[serde(default = "default_model")]
    pub model: ModelKind,
    /// Optional ASM2d plant configuration. Omit for the bundled A2O + PAC +
    /// tertiary fixture.
    #[serde(default)]
    pub config: Option<Value>,
    /// Prediction horizon. The V2 contract is 24-72 h (typed with uom).
    #[serde(default = "default_horizon_h")]
    pub horizon_h: f64,
    /// Number of control stages in the horizon (2-8).
    #[serde(default = "default_stages")]
    pub stages: usize,
    #[serde(default)]
    pub objective: MpcObjective,
    #[serde(default)]
    pub effluent_limits: MpcEffluentLimits,
    #[serde(default)]
    pub initial_controls: Option<StudyControls>,
    /// Synthetic robustness scenarios checked after the nominal QP move.
    /// Default: normal + storm (+25% flow) + low temperature (-5 C).
    #[serde(default = "default_scenarios")]
    pub scenarios: Vec<MpcScenarioKind>,
}

impl MpcRequest {
    pub fn validate(&self) -> Result<(), Vec<FieldError>> {
        let mut errors = Vec::new();
        if self.name.trim().is_empty()
            || self.name.chars().count() > 128
            || self.name.chars().any(char::is_control)
        {
            errors.push(field(
                "name",
                "LENGTH",
                "name must contain 1 to 128 characters without control characters",
            ));
        }
        if self.model != ModelKind::Asm2d {
            errors.push(field(
                "model",
                "UNSUPPORTED",
                "MPC 0.0.46 supports the coupled ASM2d plant (model=asm2d)",
            ));
        }
        let horizon = Time::new::<hour>(if self.horizon_h.is_finite() {
            self.horizon_h
        } else {
            f64::NAN
        });
        let horizon_h = horizon.get::<hour>();
        if !horizon_h.is_finite() || !(24.0..=72.0).contains(&horizon_h) {
            errors.push(field(
                "horizon_h",
                "RANGE",
                "horizon_h must be between 24 and 72 hours",
            ));
        }
        if !(2..=8).contains(&self.stages) {
            errors.push(field(
                "stages",
                "RANGE",
                "stages must be between 2 and 8 control intervals",
            ));
        }
        for (name, value) in [
            ("effluent_weight", self.objective.effluent_weight),
            ("energy_weight", self.objective.energy_weight),
            ("chemical_weight", self.objective.chemical_weight),
            ("sludge_weight", self.objective.sludge_weight),
            ("move_weight", self.objective.move_weight),
            (
                "terminal_effluent_weight",
                self.objective.terminal_effluent_weight,
            ),
        ] {
            if !value.is_finite() || value < 0.0 || value > 1.0e4 {
                errors.push(field(
                    &format!("objective.{name}"),
                    "RANGE",
                    "objective weights must be finite and within [0, 10000]",
                ));
            }
        }
        if !self.objective.terminal_limit_scale.is_finite()
            || !(0.5..=1.0).contains(&self.objective.terminal_limit_scale)
        {
            errors.push(field(
                "objective.terminal_limit_scale",
                "RANGE",
                "objective.terminal_limit_scale must be within [0.5, 1.0]",
            ));
        }
        if self.objective.effluent_weight
            + self.objective.energy_weight
            + self.objective.chemical_weight
            + self.objective.sludge_weight
            <= 0.0
        {
            errors.push(field(
                "objective",
                "RANGE",
                "at least one process objective weight must be positive",
            ));
        }
        for (name, value) in [
            ("cod", self.effluent_limits.cod),
            ("bod5", self.effluent_limits.bod5),
            ("ss", self.effluent_limits.ss),
            ("nh4_n", self.effluent_limits.nh4_n),
            ("tn", self.effluent_limits.tn),
            ("tp", self.effluent_limits.tp),
        ] {
            let concentration =
                MassConcentration::new::<milligram_per_liter>(if value.is_finite() {
                    value
                } else {
                    f64::NAN
                });
            let mg_l = concentration.get::<milligram_per_liter>();
            if !mg_l.is_finite() || mg_l <= 0.0 {
                errors.push(field(
                    &format!("effluent_limits.{name}"),
                    "RANGE",
                    "effluent limits must be finite and positive mg/L",
                ));
            }
        }
        if let Some(config) = &self.config {
            if !config.is_object() {
                errors.push(field("config", "TYPE", "config must be a JSON object"));
            }
        }
        if self.scenarios.is_empty() || self.scenarios.len() > 4 {
            errors.push(field(
                "scenarios",
                "RANGE",
                "scenarios must contain 1 to 4 scenario kinds",
            ));
        }
        let mut seen = Vec::new();
        for scenario in &self.scenarios {
            if seen.contains(scenario) {
                errors.push(field(
                    "scenarios",
                    "DUPLICATE",
                    "scenario kinds must not repeat",
                ));
            }
            seen.push(*scenario);
        }
        if let Some(initial) = &self.initial_controls {
            for (index, (name, value)) in [
                ("do_setpoint", initial.do_setpoint),
                ("internal_recirc", initial.internal_recirc),
                ("ras_ratio", initial.ras_ratio),
                ("was_ratio", initial.was_ratio),
                ("pac_dose", initial.pac_dose),
            ]
            .into_iter()
            .enumerate()
            {
                if let Some(value) = value {
                    let (min, max, _) = CONTROL_BOUNDS[index];
                    let ok = if index == 0 {
                        let c =
                            MassConcentration::new::<milligram_per_liter>(if value.is_finite() {
                                value
                            } else {
                                f64::NAN
                            });
                        let v = c.get::<milligram_per_liter>();
                        v.is_finite() && v >= min && v <= max
                    } else if index == 1 || index == 2 {
                        let r =
                            Ratio::new::<ratio>(if value.is_finite() { value } else { f64::NAN });
                        let v = r.get::<ratio>();
                        v.is_finite() && v >= min && v <= max
                    } else {
                        value.is_finite() && value >= min && value <= max
                    };
                    if !ok {
                        errors.push(field(
                            &format!("initial_controls.{name}"),
                            "RANGE",
                            format!("{name} must be within [{min}, {max}]"),
                        ));
                    }
                }
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}

fn field(name: &str, code: &str, detail: impl Into<String>) -> FieldError {
    FieldError {
        field: name.to_owned(),
        code: code.to_owned(),
        detail: detail.into(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MpcControls {
    pub do_setpoint: f64,
    pub internal_recirc: f64,
    pub ras_ratio: f64,
    pub was_ratio: f64,
    pub pac_dose: f64,
}

impl MpcControls {
    fn as_array(self) -> [f64; 5] {
        [
            self.do_setpoint,
            self.internal_recirc,
            self.ras_ratio,
            self.was_ratio,
            self.pac_dose,
        ]
    }

    fn from_array(values: [f64; 5]) -> Self {
        Self {
            do_setpoint: values[0],
            internal_recirc: values[1],
            ras_ratio: values[2],
            was_ratio: values[3],
            pac_dose: values[4],
        }
    }

    fn to_study(self) -> StudyControls {
        StudyControls {
            do_setpoint: Some(self.do_setpoint),
            internal_recirc: Some(self.internal_recirc),
            ras_ratio: Some(self.ras_ratio),
            was_ratio: Some(self.was_ratio),
            pac_dose: Some(self.pac_dose),
        }
    }

    fn to_map(self) -> Value {
        json!({
            "do_setpoint": self.do_setpoint,
            "internal_recirc": self.internal_recirc,
            "ras_ratio": self.ras_ratio,
            "was_ratio": self.was_ratio,
            "pac_dose": self.pac_dose,
        })
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct MpcControlSpec {
    pub name: &'static str,
    pub unit: &'static str,
    pub min: f64,
    pub max: f64,
    pub max_step: f64,
}

pub fn control_specs() -> Vec<MpcControlSpec> {
    [
        ("do_setpoint", "mg/L"),
        ("internal_recirc", "ratio"),
        ("ras_ratio", "ratio"),
        ("was_ratio", "ratio"),
        ("pac_dose", "mg/L"),
    ]
    .into_iter()
    .zip(CONTROL_BOUNDS)
    .map(|((name, unit), (min, max, max_step))| MpcControlSpec {
        name,
        unit,
        min,
        max,
        max_step,
    })
    .collect()
}

#[derive(Debug, Clone, Serialize)]
pub struct MpcEffluent {
    pub cod: f64,
    pub bod5: f64,
    pub ss: f64,
    pub nh4_n: f64,
    pub tn: f64,
    pub tp: f64,
}

impl MpcEffluent {
    fn as_array(&self) -> [f64; 6] {
        [self.cod, self.bod5, self.ss, self.nh4_n, self.tn, self.tp]
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct MpcOutcome {
    pub effluent: MpcEffluent,
    pub aeration_load: f64,
    pub pac_dose_mg_l: f64,
    pub waste_flow_m3_h: f64,
    pub objective: f64,
    pub violation_magnitude: f64,
    pub violations: Vec<String>,
    pub feasible: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct MpcStage {
    pub stage: usize,
    pub start_h: f64,
    pub end_h: f64,
    pub controls: Value,
}

#[derive(Debug, Clone, Serialize)]
pub struct MpcQpInfo {
    pub variables: usize,
    pub constraints: usize,
    pub stages: usize,
    pub solver_iterations: u32,
    pub solver_time_ms: f64,
    pub solver_status: String,
    pub linearization_simulations: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct MpcResponse {
    pub name: String,
    pub method: &'static str,
    pub numeric_stack: Value,
    pub simulation_only: bool,
    pub field_write: bool,
    pub status: String,
    pub solved: bool,
    pub horizon_h: f64,
    pub control_interval_h: f64,
    pub effluent_margin: f64,
    pub controls_spec: Vec<MpcControlSpec>,
    pub current_controls: Value,
    pub recommended_controls: Value,
    pub plan: Vec<MpcStage>,
    pub qp: MpcQpInfo,
    pub baseline: MpcOutcome,
    pub candidate: MpcOutcome,
    pub objective_improvement_pct: f64,
    pub normalized_gains: Vec<Vec<f64>>,
    pub output_labels: Vec<&'static str>,
    pub effluent_limits: MpcEffluentLimits,
    pub robustness: MpcRobustness,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MpcScenarioEvaluation {
    pub scenario: &'static str,
    pub baseline_objective: f64,
    pub candidate_objective: f64,
    pub improvement_pct: f64,
    pub baseline_violation_magnitude: f64,
    pub candidate_violation_magnitude: f64,
    pub baseline_feasible: bool,
    pub candidate_feasible: bool,
    pub guardrail_ok: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct MpcRobustness {
    pub scenarios: Vec<MpcScenarioEvaluation>,
    pub mean_baseline_objective: f64,
    pub mean_candidate_objective: f64,
    pub cvar50_baseline: f64,
    pub cvar50_candidate: f64,
    pub worst_degradation_pct: f64,
    pub robust: bool,
    pub note: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct MpcParetoPoint {
    pub preset: &'static str,
    pub objective_weights: MpcObjective,
    pub status: String,
    pub solved: bool,
    pub baseline_objective: f64,
    pub candidate_objective: f64,
    pub improvement_pct: f64,
    pub reference_balanced_objective: f64,
    pub effluent_index: f64,
    pub pareto_optimal: bool,
    pub recommended_controls: Value,
    pub candidate_effluent: MpcEffluent,
    pub candidate_aeration_load: f64,
    pub candidate_pac_dose_mg_l: f64,
    pub candidate_waste_flow_m3_h: f64,
    pub robust: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct MpcParetoResponse {
    pub name: String,
    pub method: &'static str,
    pub simulation_only: bool,
    pub field_write: bool,
    pub points: Vec<MpcParetoPoint>,
    pub recommended_preset: Option<&'static str>,
    pub recommended_controls: Value,
    pub selection_reason: String,
}

/// Solve one MPC plan for an ASM2d plant configuration.
pub fn solve(request: &MpcRequest) -> Result<MpcResponse, String> {
    if let Err(validation) = request.validate() {
        return Err(validation
            .iter()
            .map(|issue| format!("{}: {}", issue.field, issue.detail))
            .collect::<Vec<_>>()
            .join("; "));
    }
    let config: Value = match &request.config {
        Some(config) => config.clone(),
        None => serde_json::from_str(DEFAULT_CONFIG).map_err(|error| error.to_string())?,
    };
    let current = resolve_current_controls(&config, &request.initial_controls)?;
    let horizon_min = request.horizon_h * 60.0;
    let stages = request.stages;
    let interval_h = request.horizon_h / stages as f64;
    // 1. Baseline full-plant rollout.
    let mut baseline_outcome = simulate_outcome(&config, current, horizon_min, request)?;
    baseline_outcome.objective = score_outcome(&baseline_outcome, &baseline_outcome, request);
    // 2. Local finite-difference identification around the current controls.
    let base_vec = normalized_vector(&baseline_outcome, &baseline_outcome, request);
    let mut gains = vec![vec![0.0_f64; 5]; 9];
    let mut linearization_simulations = 1usize;
    for j in 0..5 {
        let (min, max, _) = CONTROL_BOUNDS[j];
        let mut perturbed = current.as_array();
        let delta = if perturbed[j] + CONTROL_PERTURBATION[j] <= max {
            CONTROL_PERTURBATION[j]
        } else {
            -(perturbed[j] - min).min(CONTROL_PERTURBATION[j])
        };
        if delta.abs() < 1.0e-9 {
            continue;
        }
        perturbed[j] += delta;
        let outcome = simulate_outcome(
            &config,
            MpcControls::from_array(perturbed),
            horizon_min,
            request,
        )?;
        linearization_simulations += 1;
        let vec = normalized_vector(&outcome, &baseline_outcome, request);
        for i in 0..9 {
            let gain = (vec[i] - base_vec[i]) / delta;
            gains[i][j] = if gain.is_finite() { gain } else { 0.0 };
        }
    }

    // 3. Build and solve the constrained QP with Clarabel.
    let n_u = 5usize;
    let n_slack = 6usize;
    let nvar = stages * (n_u + n_slack);
    if nvar > MAX_Q_MATRIX_DIM {
        return Err("MPC variable count exceeds the internal QP bound".to_owned());
    }
    let weights = [
        request.objective.effluent_weight,
        request.objective.effluent_weight,
        request.objective.effluent_weight,
        request.objective.effluent_weight,
        request.objective.effluent_weight,
        request.objective.effluent_weight,
        request.objective.energy_weight,
        request.objective.chemical_weight,
        request.objective.sludge_weight,
    ];
    let mut p = DMatrix::<f64>::zeros(nvar, nvar);
    let mut q = DVector::<f64>::zeros(nvar);
    let u0 = current.as_array();
    for (i, weight) in weights.iter().enumerate() {
        if *weight <= 0.0 {
            continue;
        }
        for k in 0..stages {
            let mut row = DVector::<f64>::zeros(nvar);
            let mut constant = base_vec[i];
            for j in 0..n_u {
                let coeff = gains[i][j];
                row[k * n_u + j] = coeff;
                constant -= coeff * u0[j];
            }
            let terminal_multiplier =
                if k + 1 == stages && i < 6 && request.objective.terminal_effluent_weight > 0.0 {
                    1.0 + request.objective.terminal_effluent_weight
                } else {
                    1.0
                };
            add_squared_term(
                &mut p,
                &mut q,
                &row,
                constant,
                *weight * terminal_multiplier,
            );
        }
    }
    for k in 0..stages {
        for j in 0..n_u {
            let range = CONTROL_BOUNDS[j].1 - CONTROL_BOUNDS[j].0;
            let scale = range.max(1.0e-9);
            let mut row = DVector::<f64>::zeros(nvar);
            row[k * n_u + j] = 1.0 / scale;
            let mut constant = 0.0;
            if k == 0 {
                constant = -u0[j] / scale;
            } else {
                row[(k - 1) * n_u + j] = -1.0 / scale;
            }
            add_squared_term(
                &mut p,
                &mut q,
                &row,
                constant,
                request.objective.move_weight,
            );
        }
        for i in 0..n_slack {
            let idx = stages * n_u + k * n_slack + i;
            p[(idx, idx)] += 2.0 * SLACK_PENALTY;
            q[idx] += 1.0;
        }
    }

    let mut rows: Vec<Vec<f64>> = Vec::new();
    let mut rhs: Vec<f64> = Vec::new();
    let mut add_ineq = |coeffs: &[(usize, f64)], bound: f64| {
        let mut row = vec![0.0; nvar];
        for (idx, value) in coeffs {
            row[*idx] += *value;
        }
        rows.push(row);
        rhs.push(bound);
    };
    for k in 0..stages {
        for j in 0..n_u {
            let (min, max, step) = CONTROL_BOUNDS[j];
            let x = k * n_u + j;
            add_ineq(&[(x, 1.0)], max);
            add_ineq(&[(x, -1.0)], -min);
            if k == 0 {
                add_ineq(&[(x, 1.0)], u0[j] + step);
                add_ineq(&[(x, -1.0)], -u0[j] + step);
            } else {
                let prev = (k - 1) * n_u + j;
                add_ineq(&[(x, 1.0), (prev, -1.0)], step);
                add_ineq(&[(x, -1.0), (prev, 1.0)], step);
            }
        }
        for i in 0..n_slack {
            let slack = stages * n_u + k * n_slack + i;
            add_ineq(&[(slack, -1.0)], 0.0);
            let mut coeffs: Vec<(usize, f64)> = (0..n_u)
                .filter(|j| gains[i][*j].abs() > 0.0)
                .map(|j| (k * n_u + j, gains[i][j]))
                .collect();
            coeffs.push((slack, -1.0));
            let margin_scale = if k + 1 == stages {
                request.objective.terminal_limit_scale
            } else {
                1.0
            };
            let bound = EFFLUENT_MARGIN * margin_scale - base_vec[i]
                + (0..n_u).map(|j| gains[i][j] * u0[j]).sum::<f64>();
            add_ineq(&coeffs, bound);
        }
    }
    let rows_len = rows.len();
    let a = dense_rows_to_csc(&rows);
    let b = rhs;
    let p_csc = dense_matrix_to_csc(&p);
    let q_vec = q.as_slice().to_vec();
    let settings = DefaultSettingsBuilder::default()
        .max_iter(200)
        .time_limit(5.0)
        .verbose(false)
        .build()
        .map_err(|error| format!("Clarabel settings error: {error}"))?;
    let mut solver = DefaultSolver::new(
        &p_csc,
        &q_vec,
        &a,
        &b,
        &[NonnegativeConeT(rows_len)],
        settings,
    )
    .map_err(|error| format!("Clarabel problem setup failed: {error}"))?;
    solver.solve();
    let solution = &solver.solution;
    let solver_status = match solution.status {
        SolverStatus::Solved => "solved",
        SolverStatus::AlmostSolved => "almost_solved",
        SolverStatus::PrimalInfeasible => "primal_infeasible",
        SolverStatus::AlmostPrimalInfeasible => "almost_primal_infeasible",
        SolverStatus::DualInfeasible => "dual_infeasible",
        SolverStatus::AlmostDualInfeasible => "almost_dual_infeasible",
        SolverStatus::MaxIterations => "max_iterations",
        SolverStatus::MaxTime => "time_limit",
        SolverStatus::Unsolved => "unsolved",
        _ => "other",
    };
    let solver_ok = matches!(
        solution.status,
        SolverStatus::Solved | SolverStatus::AlmostSolved
    );
    let mut reasons: Vec<String> = Vec::new();
    if !solver_ok {
        reasons.push(format!(
            "QP solver status={solver_status}; holding current controls"
        ));
    }

    // 4. Extract plan, clamp defensively, and verify first move in full plant.
    let mut plan_vec = vec![u0; stages];
    if solver_ok && solution.x.len() == nvar {
        for k in 0..stages {
            for j in 0..n_u {
                let (min, max, _) = CONTROL_BOUNDS[j];
                let value = solution.x[k * n_u + j];
                if value.is_finite() {
                    plan_vec[k][j] = value.clamp(min, max);
                }
            }
            for j in 0..n_u {
                let (min, max, step) = CONTROL_BOUNDS[j];
                let previous = if k == 0 { u0[j] } else { plan_vec[k - 1][j] };
                plan_vec[k][j] = plan_vec[k][j]
                    .clamp(previous - step, previous + step)
                    .clamp(min, max);
            }
        }
    }
    let recommended = MpcControls::from_array(plan_vec[0]);
    let mut candidate_outcome = baseline_outcome.clone();
    let mut accepted = false;
    let mut nominal_ok = false;
    if solver_ok {
        match simulate_outcome(&config, recommended, horizon_min, request) {
            Ok(mut outcome) => {
                outcome.objective = score_outcome(&outcome, &baseline_outcome, request);
                let guardrail_ok = outcome.violations.len() <= baseline_outcome.violations.len()
                    && outcome.violation_magnitude <= baseline_outcome.violation_magnitude + 1.0e-6;
                let objective_improved = outcome.objective < baseline_outcome.objective * 0.999;
                candidate_outcome = outcome;
                if guardrail_ok && objective_improved {
                    nominal_ok = true;
                } else {
                    reasons.push(format!(
                        "full-plant verification rejected first move (objective {:.6} vs baseline {:.6}, guardrail_ok={guardrail_ok})",
                        candidate_outcome.objective, baseline_outcome.objective
                    ));
                }
            }
            Err(error) => reasons.push(format!("full-plant verification failed: {error}")),
        }
    }
    let mut robustness = MpcRobustness {
        scenarios: Vec::new(),
        mean_baseline_objective: 0.0,
        mean_candidate_objective: 0.0,
        cvar50_baseline: 0.0,
        cvar50_candidate: 0.0,
        worst_degradation_pct: 0.0,
        robust: false,
        note: "not evaluated (solver or nominal verification did not pass)".to_owned(),
    };
    if solver_ok && nominal_ok {
        match evaluate_robustness(
            &config,
            current,
            recommended,
            &baseline_outcome,
            &candidate_outcome,
            horizon_min,
            request,
        ) {
            Ok(report) => {
                let robust_ok = report.robust;
                robustness = report;
                if robust_ok {
                    accepted = true;
                } else {
                    reasons.push(
                        "scenario robustness check rejected first move; holding current controls"
                            .to_owned(),
                    );
                }
            }
            Err(error) => {
                reasons.push(format!("scenario robustness evaluation failed: {error}"));
            }
        }
    }
    if !accepted {
        plan_vec = vec![u0; stages];
    }
    let recommended_controls = if accepted { recommended } else { current };
    let improvement_pct = if baseline_outcome.objective.abs() > 1.0e-12 {
        (baseline_outcome.objective - candidate_outcome.objective)
            / baseline_outcome.objective.abs()
            * 100.0
    } else {
        0.0
    };
    let status = if accepted {
        "solved".to_owned()
    } else if !solver_ok {
        "fallback_solver".to_owned()
    } else if nominal_ok {
        "fallback_robustness".to_owned()
    } else if reasons.is_empty() {
        "fallback_no_improvement".to_owned()
    } else {
        "fallback_verification_failed".to_owned()
    };
    if status == "fallback_no_improvement" {
        reasons.push(
            "QP first move did not improve the full-plant objective; holding current controls"
                .to_owned(),
        );
    }
    let plan = plan_vec
        .iter()
        .enumerate()
        .map(|(k, values)| MpcStage {
            stage: k + 1,
            start_h: k as f64 * interval_h,
            end_h: (k + 1) as f64 * interval_h,
            controls: MpcControls::from_array(*values).to_map(),
        })
        .collect();
    let qp = MpcQpInfo {
        variables: nvar,
        constraints: rows_len,
        stages,
        solver_iterations: solution.iterations,
        solver_time_ms: solution.solve_time * 1000.0,
        solver_status: solver_status.to_owned(),
        linearization_simulations,
    };
    Ok(MpcResponse {
        name: request.name.trim().to_owned(),
        method: "linearized-gain-mpc-clarabel",
        numeric_stack: json!({
            "optimizer": "clarabel 0.11.1 (Interior Point QP)",
            "linear_algebra": "nalgebra 0.35.0 (gain identification and Hessian assembly)",
            "units": "uom 0.38.0 (typed horizon, DO and ratio units)",
            "simulation_backend": "aquapilot-model ASM2d (nonlinear full-plant verification)",
        }),
        simulation_only: true,
        field_write: false,
        status,
        solved: accepted,
        horizon_h: request.horizon_h,
        control_interval_h: interval_h,
        effluent_margin: EFFLUENT_MARGIN,
        controls_spec: control_specs(),
        current_controls: current.to_map(),
        recommended_controls: recommended_controls.to_map(),
        plan,
        qp,
        baseline: baseline_outcome,
        candidate: candidate_outcome,
        objective_improvement_pct: improvement_pct,
        normalized_gains: gains,
        output_labels: vec![
            "COD/limit",
            "BOD5/limit",
            "SS/limit",
            "NH4-N/limit",
            "TN/limit",
            "TP/limit",
            "aeration/base",
            "PAC/60mgL",
            "WAS/base",
        ],
        effluent_limits: request.effluent_limits,
        robustness,
        reasons,
    })
}

fn add_squared_term(
    p: &mut DMatrix<f64>,
    q: &mut DVector<f64>,
    row: &DVector<f64>,
    constant: f64,
    weight: f64,
) {
    if weight <= 0.0 {
        return;
    }
    *p += (row * row.transpose()) * (2.0 * weight);
    *q += row * (2.0 * weight * constant);
}

pub fn apply_scenario_config(config: &Value, scenario: MpcScenarioKind) -> Result<Value, String> {
    let mut next = config.clone();
    match scenario {
        MpcScenarioKind::Normal => {}
        MpcScenarioKind::Storm => {
            let flow = next
                .pointer("/influent/flow_m3_h")
                .and_then(Value::as_f64)
                .ok_or_else(|| "scenario storm requires influent.flow_m3_h".to_owned())?;
            let flow_ptr = next
                .pointer_mut("/influent/flow_m3_h")
                .ok_or_else(|| "scenario storm requires influent.flow_m3_h".to_owned())?;
            *flow_ptr = json!(flow * 1.25);
        }
        MpcScenarioKind::LowTemp => {
            let reactors = next
                .get_mut("reactors")
                .and_then(Value::as_array_mut)
                .ok_or_else(|| "scenario low_temp requires reactors array".to_owned())?;
            for reactor in reactors {
                if let Some(temp) = reactor.get_mut("temperature_c") {
                    if let Some(value) = temp.as_f64() {
                        *temp = json!((value - 5.0).max(10.0));
                    }
                }
            }
        }
        MpcScenarioKind::ShockLoad => {
            let state = next
                .pointer_mut("/influent/state")
                .and_then(Value::as_object_mut)
                .ok_or_else(|| "scenario shock_load requires influent.state object".to_owned())?;
            for key in [
                "sf", "sa", "si", "snh4", "spo4", "xi", "xs", "xh", "xpao", "xpp", "xpha", "xaut",
                "xmeoh", "xmep",
            ] {
                if let Some(value) = state.get(key).and_then(Value::as_f64) {
                    state.insert(key.to_owned(), json!(value * 1.25));
                }
            }
        }
        MpcScenarioKind::FanFault => {
            let reactors = next
                .get_mut("reactors")
                .and_then(Value::as_array_mut)
                .ok_or_else(|| "scenario fan_fault requires reactors array".to_owned())?;
            let mut adjusted = 0usize;
            for reactor in reactors {
                if reactor.get("kind").and_then(Value::as_str) == Some("aerobic") {
                    if let Some(kla) = reactor.get_mut("kla_h") {
                        if let Some(value) = kla.as_f64() {
                            *kla = json!(value * 0.5);
                            adjusted += 1;
                        }
                    }
                }
            }
            if adjusted == 0 {
                return Err(
                    "scenario fan_fault requires at least one aerobic reactor with kla_h"
                        .to_owned(),
                );
            }
        }
    }
    Ok(next)
}

fn evaluate_robustness(
    config: &Value,
    current: MpcControls,
    recommended: MpcControls,
    nominal_baseline: &MpcOutcome,
    nominal_candidate: &MpcOutcome,
    horizon_min: f64,
    request: &MpcRequest,
) -> Result<MpcRobustness, String> {
    let mut rows = Vec::new();
    for scenario in &request.scenarios {
        let (baseline, mut candidate) = if *scenario == MpcScenarioKind::Normal {
            (nominal_baseline.clone(), nominal_candidate.clone())
        } else {
            let scoped = apply_scenario_config(config, *scenario)?;
            let mut baseline = simulate_outcome(&scoped, current, horizon_min, request)?;
            baseline.objective = score_outcome(&baseline, &baseline, request);
            let mut candidate = simulate_outcome(&scoped, recommended, horizon_min, request)?;
            candidate.objective = score_outcome(&candidate, &baseline, request);
            (baseline, candidate)
        };
        if *scenario == MpcScenarioKind::Normal {
            candidate.objective = nominal_candidate.objective;
        }
        let improvement_pct = if baseline.objective.abs() > 1.0e-12 {
            (baseline.objective - candidate.objective) / baseline.objective.abs() * 100.0
        } else {
            0.0
        };
        let guardrail_ok = candidate.violations.len() <= baseline.violations.len()
            && candidate.violation_magnitude <= baseline.violation_magnitude + 1.0e-6;
        rows.push(MpcScenarioEvaluation {
            scenario: scenario.as_str(),
            baseline_objective: baseline.objective,
            candidate_objective: candidate.objective,
            improvement_pct,
            baseline_violation_magnitude: baseline.violation_magnitude,
            candidate_violation_magnitude: candidate.violation_magnitude,
            baseline_feasible: baseline.feasible,
            candidate_feasible: candidate.feasible,
            guardrail_ok,
        });
    }
    let mean_baseline =
        rows.iter().map(|row| row.baseline_objective).sum::<f64>() / rows.len().max(1) as f64;
    let mean_candidate =
        rows.iter().map(|row| row.candidate_objective).sum::<f64>() / rows.len().max(1) as f64;
    let cvar50_baseline = cvar50(
        &rows
            .iter()
            .map(|row| row.baseline_objective)
            .collect::<Vec<_>>(),
    );
    let cvar50_candidate = cvar50(
        &rows
            .iter()
            .map(|row| row.candidate_objective)
            .collect::<Vec<_>>(),
    );
    let worst_degradation_pct = rows
        .iter()
        .filter(|row| row.baseline_objective.abs() > 1.0e-12)
        .map(|row| {
            (row.candidate_objective - row.baseline_objective) / row.baseline_objective.abs()
                * 100.0
        })
        .fold(f64::NEG_INFINITY, f64::max);
    let robust = !rows.is_empty()
        && rows.iter().all(|row| row.guardrail_ok)
        && mean_candidate < mean_baseline
        && worst_degradation_pct <= 2.0;
    Ok(MpcRobustness {
        scenarios: rows,
        mean_baseline_objective: mean_baseline,
        mean_candidate_objective: mean_candidate,
        cvar50_baseline,
        cvar50_candidate,
        worst_degradation_pct,
        robust,
        note: "Deterministic scenario tree (normal, storm +25% flow, low temperature -5 C, shock load +25% organics/nutrients when selected); CVaR50 averages the worst half of scenario objectives. Synthetic stress tests, not site forecasts.".to_owned(),
    })
}

fn cvar50(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
    let count = ((sorted.len() as f64) * 0.5).ceil().max(1.0) as usize;
    sorted.iter().take(count).sum::<f64>() / count as f64
}

fn effluent_index(effluent: &MpcEffluent, limits: &MpcEffluentLimits) -> f64 {
    let values = effluent.as_array();
    let limits = limits.as_array();
    values
        .iter()
        .zip(limits.iter())
        .map(|(value, limit)| value / limit)
        .sum()
}

/// Weight presets for the Pareto comparison endpoint.
pub fn pareto_presets() -> Vec<(&'static str, MpcObjective)> {
    vec![
        (
            "quality",
            MpcObjective {
                effluent_weight: 2.0,
                energy_weight: 0.05,
                chemical_weight: 0.05,
                sludge_weight: 0.02,
                move_weight: 0.20,
                terminal_effluent_weight: 0.0,
                terminal_limit_scale: 1.0,
            },
        ),
        ("balanced", MpcObjective::default()),
        (
            "energy",
            MpcObjective {
                effluent_weight: 0.5,
                energy_weight: 0.80,
                chemical_weight: 0.15,
                sludge_weight: 0.10,
                move_weight: 0.30,
                terminal_effluent_weight: 0.0,
                terminal_limit_scale: 1.0,
            },
        ),
        (
            "chemical",
            MpcObjective {
                effluent_weight: 1.0,
                energy_weight: 0.10,
                chemical_weight: 0.70,
                sludge_weight: 0.05,
                move_weight: 0.20,
                terminal_effluent_weight: 0.0,
                terminal_limit_scale: 1.0,
            },
        ),
    ]
}

/// Solve four objective-weight presets and choose the lowest default-weight
/// full-plant objective among verified solutions.
pub fn solve_pareto(request: &MpcRequest) -> Result<MpcParetoResponse, String> {
    request.validate().map_err(|errors| {
        errors
            .iter()
            .map(|issue| format!("{}: {}", issue.field, issue.detail))
            .collect::<Vec<_>>()
            .join("; ")
    })?;
    let base_request = MpcRequest {
        objective: MpcObjective::default(),
        ..request.clone()
    };
    let config: Value = match &base_request.config {
        Some(config) => config.clone(),
        None => serde_json::from_str(DEFAULT_CONFIG).map_err(|error| error.to_string())?,
    };
    let current = resolve_current_controls(&config, &base_request.initial_controls)?;
    let horizon_min = base_request.horizon_h * 60.0;
    let baseline = simulate_outcome(&config, current, horizon_min, &base_request)?;
    let mut baseline = baseline;
    baseline.objective = score_outcome(&baseline, &baseline, &base_request);
    let mut points = Vec::new();
    for (preset, weights) in pareto_presets() {
        let mut candidate_request = base_request.clone();
        candidate_request.objective = weights;
        let response = solve(&candidate_request)?;
        let reference_balanced_objective =
            score_outcome(&response.candidate, &response.baseline, &base_request);
        points.push(MpcParetoPoint {
            preset,
            objective_weights: weights,
            status: response.status.clone(),
            solved: response.solved,
            baseline_objective: response.baseline.objective,
            candidate_objective: response.candidate.objective,
            improvement_pct: response.objective_improvement_pct,
            reference_balanced_objective,
            effluent_index: effluent_index(&response.candidate.effluent, &response.effluent_limits),
            pareto_optimal: false,
            recommended_controls: response.recommended_controls.clone(),
            candidate_effluent: response.candidate.effluent.clone(),
            candidate_aeration_load: response.candidate.aeration_load,
            candidate_pac_dose_mg_l: response.candidate.pac_dose_mg_l,
            candidate_waste_flow_m3_h: response.candidate.waste_flow_m3_h,
            robust: response.robustness.robust,
        });
    }
    let solved: Vec<usize> = points
        .iter()
        .enumerate()
        .filter(|(_, point)| point.solved)
        .map(|(index, _)| index)
        .collect();
    for &i in &solved {
        let candidate = &points[i];
        let dominated = solved.iter().any(|&j| {
            if i == j {
                return false;
            }
            let other = &points[j];
            let eps = |value: f64| 1.0e-4 * value.abs().max(1.0);
            let no_worse = other.effluent_index
                <= candidate.effluent_index + eps(candidate.effluent_index)
                && other.candidate_aeration_load
                    <= candidate.candidate_aeration_load + eps(candidate.candidate_aeration_load)
                && other.candidate_pac_dose_mg_l
                    <= candidate.candidate_pac_dose_mg_l + eps(candidate.candidate_pac_dose_mg_l)
                && other.candidate_waste_flow_m3_h
                    <= candidate.candidate_waste_flow_m3_h
                        + eps(candidate.candidate_waste_flow_m3_h);
            let strictly_better = other.effluent_index
                < candidate.effluent_index - eps(candidate.effluent_index)
                || other.candidate_aeration_load
                    < candidate.candidate_aeration_load - eps(candidate.candidate_aeration_load)
                || other.candidate_pac_dose_mg_l
                    < candidate.candidate_pac_dose_mg_l - eps(candidate.candidate_pac_dose_mg_l)
                || other.candidate_waste_flow_m3_h
                    < candidate.candidate_waste_flow_m3_h
                        - eps(candidate.candidate_waste_flow_m3_h);
            no_worse && strictly_better
        });
        points[i].pareto_optimal = !dominated;
    }
    let best = points
        .iter()
        .filter(|point| point.solved && point.pareto_optimal)
        .min_by(|a, b| {
            a.reference_balanced_objective
                .partial_cmp(&b.reference_balanced_objective)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
    let (recommended_preset, recommended_controls, selection_reason) = match best {
        Some(point) => (
            Some(point.preset),
            point.recommended_controls.clone(),
            format!(
                "chose {} as the lowest default-weight full-plant objective among {} non-dominated verified points ({} of {} presets verified); candidate score {:.6}",
                point.preset,
                points.iter().filter(|candidate| candidate.pareto_optimal).count(),
                solved.len(),
                points.len(),
                point.reference_balanced_objective
            ),
        ),
        None => (
            None,
            current.to_map(),
            "no preset passed full-plant verification; holding current controls".to_owned(),
        ),
    };
    Ok(MpcParetoResponse {
        name: request.name.trim().to_owned(),
        method: "linearized-gain-mpc-clarabel-pareto",
        simulation_only: true,
        field_write: false,
        points,
        recommended_preset,
        recommended_controls,
        selection_reason,
    })
}

fn resolve_current_controls(
    config: &Value,
    initial: &Option<StudyControls>,
) -> Result<MpcControls, String> {
    let influent_flow = config
        .pointer("/influent/flow_m3_h")
        .and_then(Value::as_f64)
        .filter(|value| value.is_finite() && *value > 0.0)
        .ok_or_else(|| "ASM2d config is missing a positive influent.flow_m3_h".to_owned())?;
    let do_setpoint = config
        .get("reactors")
        .and_then(Value::as_array)
        .and_then(|reactors| {
            reactors.iter().find_map(|reactor| {
                if reactor.get("kind").and_then(Value::as_str) == Some("aerobic") {
                    reactor.get("do_setpoint").and_then(Value::as_f64)
                } else {
                    None
                }
            })
        })
        .unwrap_or(2.0);
    let internal_recirc = config
        .get("internal_recycles")
        .and_then(Value::as_array)
        .and_then(|recycles| recycles.first())
        .and_then(|recycle| recycle.get("flow_m3_h"))
        .and_then(Value::as_f64)
        .map(|flow| flow / influent_flow)
        .unwrap_or(2.0);
    let ras_ratio = config
        .pointer("/clarifier/ras_flow_m3_h")
        .and_then(Value::as_f64)
        .map(|flow| flow / influent_flow)
        .unwrap_or(1.0);
    let was_ratio = config
        .pointer("/clarifier/was_flow_m3_h")
        .and_then(Value::as_f64)
        .map(|flow| flow / influent_flow)
        .unwrap_or(0.02);
    let pac_dose = config
        .pointer("/pac/dose_mg_l")
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    let mut values = [do_setpoint, internal_recirc, ras_ratio, was_ratio, pac_dose];
    for (j, value) in values.iter_mut().enumerate() {
        let (min, max, _) = CONTROL_BOUNDS[j];
        *value = value.clamp(min, max);
    }
    if let Some(initial) = initial {
        for (j, value) in [
            initial.do_setpoint,
            initial.internal_recirc,
            initial.ras_ratio,
            initial.was_ratio,
            initial.pac_dose,
        ]
        .into_iter()
        .enumerate()
        {
            if let Some(value) = value {
                let (min, max, _) = CONTROL_BOUNDS[j];
                if !value.is_finite() || value < min || value > max {
                    return Err(format!(
                        "initial_controls.{} must be within [{min}, {max}]",
                        CONTROL_NAMES[j]
                    ));
                }
                values[j] = value;
            }
        }
    }
    Ok(MpcControls::from_array(values))
}

fn simulate_outcome(
    config: &Value,
    controls: MpcControls,
    duration_min: f64,
    request: &MpcRequest,
) -> Result<MpcOutcome, String> {
    let mut patched = config.clone();
    if !apply_controls(&mut patched, &controls.to_study()) {
        return Err("control patch could not be applied to the ASM2d plant config".to_owned());
    }
    let plant: Asm2dPlantConfig = serde_json::from_value(patched)
        .map_err(|error| format!("invalid ASM2d config: {error}"))?;
    let snapshot = simulate_asm2d(
        plant,
        Asm2dSimulationConfig {
            dt_min: 1.0,
            duration_min,
        },
        Asm2dParams::default(),
    )
    .map_err(|error| format!("ASM2d simulation failed: {error}"))?;
    outcome_from_snapshot(&snapshot, controls, request)
}

fn outcome_from_snapshot(
    snapshot: &Asm2dPlantSnapshot,
    controls: MpcControls,
    request: &MpcRequest,
) -> Result<MpcOutcome, String> {
    let effluent = MpcEffluent {
        cod: snapshot.effluent.cod,
        bod5: snapshot.effluent.bod5_mg_l,
        ss: snapshot.effluent.ss,
        nh4_n: snapshot.effluent.nh4_n,
        tn: snapshot.effluent.tn,
        tp: snapshot.effluent.tp,
    };
    let values = [
        effluent.cod,
        effluent.bod5,
        effluent.ss,
        effluent.nh4_n,
        effluent.tn,
        effluent.tp,
    ];
    if values.iter().any(|value| !value.is_finite()) {
        return Err("ASM2d snapshot contains non-finite effluent values".to_owned());
    }
    let aeration_load: f64 = snapshot
        .reactors
        .iter()
        .map(|reactor| reactor.volume_m3 * reactor.kla_h)
        .sum();
    if !aeration_load.is_finite() {
        return Err("ASM2d snapshot contains a non-finite aeration load".to_owned());
    }
    let limits = request.effluent_limits.as_array();
    let mut violations = Vec::new();
    let mut violation_magnitude = 0.0;
    for (name, value, limit) in [
        ("COD", effluent.cod, limits[0]),
        ("BOD5", effluent.bod5, limits[1]),
        ("SS", effluent.ss, limits[2]),
        ("NH4-N", effluent.nh4_n, limits[3]),
        ("TN", effluent.tn, limits[4]),
        ("TP", effluent.tp, limits[5]),
    ] {
        if value > limit {
            violations.push(format!("{name} {value:.3} > {limit}"));
            violation_magnitude += (value - limit) / limit;
        }
    }
    let feasibility = violations.is_empty();
    let pac_dose = snapshot
        .pac
        .as_ref()
        .map(|pac| pac.dose_mg_l)
        .unwrap_or(controls.pac_dose);
    let waste_flow = snapshot.waste.flow_m3_h;
    Ok(MpcOutcome {
        effluent,
        aeration_load,
        pac_dose_mg_l: pac_dose,
        waste_flow_m3_h: waste_flow,
        objective: 0.0,
        violation_magnitude,
        violations,
        feasible: feasibility,
    })
}

fn score_outcome(outcome: &MpcOutcome, baseline: &MpcOutcome, request: &MpcRequest) -> f64 {
    let normalized = normalized_vector_for_outcome(outcome, baseline, request);
    let weights = [
        request.objective.effluent_weight,
        request.objective.effluent_weight,
        request.objective.effluent_weight,
        request.objective.effluent_weight,
        request.objective.effluent_weight,
        request.objective.effluent_weight,
        request.objective.energy_weight,
        request.objective.chemical_weight,
        request.objective.sludge_weight,
    ];
    weights
        .iter()
        .zip(normalized.iter())
        .map(|(weight, value)| weight * value * value)
        .sum()
}

fn normalized_vector(
    outcome: &MpcOutcome,
    baseline: &MpcOutcome,
    request: &MpcRequest,
) -> [f64; 9] {
    normalized_vector_for_outcome(outcome, baseline, request)
}

fn normalized_vector_for_outcome(
    outcome: &MpcOutcome,
    baseline: &MpcOutcome,
    request: &MpcRequest,
) -> [f64; 9] {
    let limits = request.effluent_limits.as_array();
    let effluent = outcome.effluent.as_array();
    let aeration_den = baseline.aeration_load.max(1.0);
    let waste_den = baseline.waste_flow_m3_h.max(1.0e-9);
    [
        effluent[0] / limits[0],
        effluent[1] / limits[1],
        effluent[2] / limits[2],
        effluent[3] / limits[3],
        effluent[4] / limits[4],
        effluent[5] / limits[5],
        outcome.aeration_load / aeration_den,
        outcome.pac_dose_mg_l / PAC_NORM_MG_L,
        outcome.waste_flow_m3_h / waste_den,
    ]
}

fn dense_rows_to_csc(rows: &[Vec<f64>]) -> CscMatrix<f64> {
    // Clarabel's standard dense-row conversion builds the sorted CSC arrays.
    CscMatrix::from(rows)
}

fn dense_matrix_to_csc(matrix: &DMatrix<f64>) -> CscMatrix<f64> {
    // Convert the nalgebra matrix to row slices and reuse Clarabel's conversion
    // instead of hand-assembling colptr/rowval/nzval.
    let rows = (0..matrix.nrows())
        .map(|row| (0..matrix.ncols()).map(|col| matrix[(row, col)]).collect())
        .collect::<Vec<Vec<f64>>>();
    CscMatrix::from(&rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture_request() -> MpcRequest {
        MpcRequest {
            name: "mpc-test".to_owned(),
            model: ModelKind::Asm2d,
            config: None,
            horizon_h: 24.0,
            stages: 2,
            objective: MpcObjective::default(),
            effluent_limits: MpcEffluentLimits::default(),
            initial_controls: None,
            scenarios: default_scenarios(),
        }
    }

    #[test]
    fn terminal_constraint_parameters_validate_and_solve() {
        let mut request = fixture_request();
        request.objective.terminal_limit_scale = 0.8;
        request.objective.terminal_effluent_weight = 1.0;
        request
            .validate()
            .expect("terminal parameters should validate");
        let response = solve(&request).expect("terminal-constrained solve");
        assert_eq!(response.qp.stages, 2);
        request.objective.terminal_limit_scale = 0.2;
        let errors = request
            .validate()
            .expect_err("terminal scale below 0.5 must fail");
        assert!(errors
            .iter()
            .any(|error| error.field == "objective.terminal_limit_scale"));
        request.objective.terminal_limit_scale = 0.8;
        request.objective.terminal_effluent_weight = -1.0;
        let errors = request
            .validate()
            .expect_err("negative terminal weight must fail");
        assert!(errors
            .iter()
            .any(|error| error.field == "objective.terminal_effluent_weight"));
    }

    #[test]
    fn scenario_transforms_change_only_the_expected_fields() {
        let base: Value = serde_json::from_str(DEFAULT_CONFIG).expect("fixture");
        let storm = apply_scenario_config(&base, MpcScenarioKind::Storm).expect("storm");
        assert!((storm["influent"]["flow_m3_h"].as_f64().unwrap() - 1250.0).abs() < 1e-9);
        let low = apply_scenario_config(&base, MpcScenarioKind::LowTemp).expect("low");
        for reactor in low["reactors"].as_array().unwrap() {
            assert_eq!(reactor["temperature_c"].as_f64().unwrap(), 15.0);
        }
        let shock = apply_scenario_config(&base, MpcScenarioKind::ShockLoad).expect("shock");
        assert!((shock["influent"]["state"]["snh4"].as_f64().unwrap() - 37.5).abs() < 1e-9);
        let fan = apply_scenario_config(&base, MpcScenarioKind::FanFault).expect("fan");
        let aerobic = fan["reactors"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|reactor| reactor["kind"] == "aerobic")
            .collect::<Vec<_>>();
        assert!(!aerobic.is_empty());
        for reactor in aerobic {
            assert!((reactor["kla_h"].as_f64().unwrap() - 4.0).abs() < 1e-9);
        }
    }

    #[test]
    fn validates_horizon_units_and_control_bounds() {
        let mut request = fixture_request();
        request.horizon_h = 1.0;
        let errors = request.validate().expect_err("1 h horizon must fail");
        assert!(errors.iter().any(|error| error.field == "horizon_h"));
        request.horizon_h = 48.0;
        request.initial_controls = Some(StudyControls {
            do_setpoint: Some(9.0),
            ..StudyControls::default()
        });
        let errors = request.validate().expect_err("DO 9 mg/L must fail");
        assert!(errors
            .iter()
            .any(|error| error.field == "initial_controls.do_setpoint"));
    }

    #[test]
    fn pareto_endpoint_returns_four_points_and_a_safe_recommendation() {
        let request = fixture_request();
        let response = solve_pareto(&request).expect("MPC pareto");
        assert_eq!(response.points.len(), 4);
        assert!(response.simulation_only);
        assert!(!response.field_write);
        if response.recommended_preset.is_some() {
            assert!(response.points.iter().any(|point| point.solved));
            let chosen = response
                .points
                .iter()
                .find(|point| Some(point.preset) == response.recommended_preset)
                .unwrap();
            assert!(chosen.pareto_optimal);
            let best = response
                .points
                .iter()
                .filter(|point| point.solved && point.pareto_optimal)
                .map(|point| point.reference_balanced_objective)
                .fold(f64::INFINITY, f64::min);
            assert!((chosen.reference_balanced_objective - best).abs() < 1.0e-9);
        } else {
            assert!(response
                .selection_reason
                .contains("holding current controls"));
        }
    }

    #[test]
    fn solves_a_verified_qp_or_falls_back_safely() {
        let request = fixture_request();
        let response = solve(&request).expect("MPC solve");
        assert_eq!(response.method, "linearized-gain-mpc-clarabel");
        assert!(response.simulation_only);
        assert!(!response.field_write);
        assert_eq!(response.plan.len(), 2);
        assert!(response.qp.variables > 0);
        assert!(response.qp.constraints > 0);
        for (name, value) in response.recommended_controls.as_object().unwrap() {
            let index = CONTROL_NAMES
                .iter()
                .position(|candidate| *candidate == name.as_str())
                .unwrap();
            let (min, max, _) = CONTROL_BOUNDS[index];
            let value = value.as_f64().unwrap();
            assert!(value >= min && value <= max, "{name}={value} out of bounds");
        }
        if response.solved {
            assert!(response.objective_improvement_pct > 0.0);
        } else {
            assert!(response.status.starts_with("fallback"));
        }
    }
}
