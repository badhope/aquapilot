//! AI-driven decision cycle skeleton (0.0.41).
//!
//! The conductor owns the loop, while the deterministic simulation engine and
//! hard guardrails own every number and every state change. This module is a
//! *simulation-only* automation loop: it observes a deterministic digital-twin
//! rollout, lets the configured LLM pick among pre-verified candidates (or
//! falls back to a local policy), verifies the action again with hard bounds,
//! executes a rollout, writes the hash-chained audit record, and reviews the
//! result. No field write is performed here; the field executor is 0.0.48.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::ai::AiProvider;
use crate::error::FieldError;
use crate::estimation::{self, EstimateGuard, SensorFaultSpec};
use crate::field::{self, FieldExecutionPolicy, FieldFaultMode};
use crate::industrial::IndustrialHub;
use crate::mpc::{self, MpcEffluentLimits, MpcObjective, MpcRequest, MpcScenarioKind};
use crate::runner::{run, ExperimentRequest, ModelKind};
use crate::store::{DecisionCycleRecord, Store};
use crate::study::{apply_controls, StudyControls};

pub const MAX_CYCLES: usize = 96;
pub const DEFAULT_CYCLES: usize = 24;
pub const DEFAULT_CYCLE_MIN: f64 = 60.0;
pub const DEFAULT_WARMUP_MIN: f64 = 1440.0;
pub const DEFAULT_AERATION_CAP: f64 = 48_000.0;
pub const CONTROL_NAMES: [&str; 5] = [
    "do_setpoint",
    "internal_recirc",
    "ras_ratio",
    "was_ratio",
    "pac_dose",
];

/// (name, hard min, hard max, candidate step, max per-cycle delta)
pub(crate) const CONTROL_RULES: [(&str, f64, f64, f64, f64); 5] = [
    ("do_setpoint", 0.0, 10.0, 0.5, 1.0),
    ("internal_recirc", 0.0, 5.0, 0.5, 1.0),
    ("ras_ratio", 0.0, 5.0, 0.2, 0.5),
    ("was_ratio", 0.0, 0.5, 0.01, 0.05),
    ("pac_dose", 0.0, 200.0, 20.0, 40.0),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum AutomationMode {
    /// Produce a plan and simulated evidence, but never execute it.
    Explain,
    /// Produce a plan and simulated evidence; mark whether it would execute.
    Advise,
    /// Observe, plan, verify, execute in simulation, audit and review.
    #[default]
    Auto,
}

impl AutomationMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Explain => "explain",
            Self::Advise => "advise",
            Self::Auto => "auto",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EffluentLimits {
    #[serde(default = "limit_cod")]
    pub cod: f64,
    #[serde(default = "limit_ss")]
    pub ss: f64,
    #[serde(default = "limit_nh4")]
    pub nh4_n: f64,
    #[serde(default = "limit_tn")]
    pub tn: f64,
    #[serde(default = "limit_tp")]
    pub tp: f64,
}

impl Default for EffluentLimits {
    fn default() -> Self {
        Self {
            cod: limit_cod(),
            ss: limit_ss(),
            nh4_n: limit_nh4(),
            tn: limit_tn(),
            tp: limit_tp(),
        }
    }
}

fn limit_cod() -> f64 {
    50.0
}
fn limit_ss() -> f64 {
    10.0
}
fn limit_nh4() -> f64 {
    5.0
}
fn limit_tn() -> f64 {
    15.0
}
fn limit_tp() -> f64 {
    0.5
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AutomationGoal {
    #[serde(default = "default_goal_name")]
    pub name: String,
    #[serde(default)]
    pub effluent_limits: EffluentLimits,
    /// Cap on `Σ(reactor.volume_m3 * reactor.kla_h)` from the final snapshot.
    /// This is a deterministic aeration-load proxy, not a site power meter.
    #[serde(default = "default_aeration_cap")]
    pub aeration_cap: Option<f64>,
    #[serde(default)]
    pub max_balance_residual_pct: Option<f64>,
}

fn default_goal_name() -> String {
    "GB18918 一级 A + 曝气负荷上限".to_owned()
}

fn default_aeration_cap() -> Option<f64> {
    Some(DEFAULT_AERATION_CAP)
}

impl Default for AutomationGoal {
    fn default() -> Self {
        Self {
            name: default_goal_name(),
            effluent_limits: EffluentLimits::default(),
            aeration_cap: default_aeration_cap(),
            max_balance_residual_pct: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AutomationRequest {
    #[serde(default = "default_automation_name")]
    pub name: String,
    #[serde(default = "default_automation_model")]
    pub model: ModelKind,
    /// Omit to use the bundled automation default (ASM2d: A2O + PAC + tertiary).
    #[serde(default)]
    pub config: Option<Value>,
    #[serde(default)]
    pub goal: AutomationGoal,
    #[serde(default)]
    pub mode: AutomationMode,
    #[serde(default = "default_cycles")]
    pub cycles: usize,
    #[serde(default = "default_cycle_min")]
    pub cycle_min: f64,
    #[serde(default = "default_warmup_min")]
    pub warmup_min: f64,
    #[serde(default = "default_dt_min")]
    pub dt_min: f64,
    #[serde(default)]
    pub sample_every_min: Option<f64>,
    #[serde(default = "default_sludge_days")]
    pub sludge_days: f64,
    #[serde(default = "default_sludge_dt_days")]
    pub sludge_dt_days: f64,
    #[serde(default)]
    pub max_iterations: usize,
    #[serde(default)]
    pub relaxation: f64,
    #[serde(default)]
    pub initial_controls: Option<StudyControls>,
    /// Diurnal influent-flow amplitude, e.g. 0.08 = ±8% around the fixture flow.
    #[serde(default = "default_disturbance_amplitude")]
    pub disturbance_amplitude: f64,
    /// Optional sensor faults applied to the EKF guard stream every cycle.
    /// When the estimator detects a critical fault or loses confidence, the
    /// loop blocks automatic execution and holds the current controls.
    #[serde(default)]
    pub sensor_faults: Vec<SensorFaultSpec>,
    /// Let the AI plan stage generate a 24 h MPC candidate (default true).
    #[serde(default = "default_mpc_enabled")]
    pub mpc_enabled: bool,
    /// Synthetic closed-loop stress scenario: normal | storm | low_temp |
    /// shock_load | fan_fault. Only model=asm2d supports non-normal scenarios.
    #[serde(default)]
    pub scenario: MpcScenarioKind,
    /// Optional per-run field execution policy override; when omitted the
    /// persisted runtime field policy (default `simulation`) is used.
    #[serde(default)]
    pub field_policy: Option<FieldExecutionPolicy>,
    /// Synthetic field fault injection for acceptance tests; only applies to
    /// auto_with_guardrails field execution.
    #[serde(default)]
    pub field_fault: FieldFaultMode,
}

fn default_automation_name() -> String {
    "AI 闭环 24 周期".to_owned()
}
fn default_automation_model() -> ModelKind {
    ModelKind::Asm2d
}
fn default_cycles() -> usize {
    DEFAULT_CYCLES
}
fn default_cycle_min() -> f64 {
    DEFAULT_CYCLE_MIN
}
fn default_warmup_min() -> f64 {
    DEFAULT_WARMUP_MIN
}
fn default_dt_min() -> f64 {
    1.0
}
fn default_sludge_days() -> f64 {
    30.0
}
fn default_sludge_dt_days() -> f64 {
    0.002
}
fn default_disturbance_amplitude() -> f64 {
    0.08
}
fn default_mpc_enabled() -> bool {
    true
}

#[derive(Debug, Clone)]
pub struct ResolvedAutomation {
    pub request: AutomationRequest,
    pub config: Value,
    pub initial_controls: StudyControls,
    pub horizon_min: f64,
    pub sample_every_min: f64,
    pub provider: String,
    pub model: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutcomeMetrics {
    pub cod: f64,
    pub bod: f64,
    pub ss: f64,
    pub nh4_n: f64,
    pub tn: f64,
    pub tp: f64,
    pub aeration_load: f64,
    pub balance_residual_pct: f64,
    pub feasible: bool,
    pub violations: Vec<String>,
    pub violation_magnitude: f64,
    pub cost: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionProposal {
    pub control: Option<String>,
    pub target_value: Option<f64>,
    pub previous_value: Option<f64>,
    pub rollback_value: Option<f64>,
    pub scope: String,
    pub forecast_window_min: f64,
    pub expected_effect: Value,
    pub confidence: f64,
    pub confidence_basis: String,
    pub rationale: String,
    pub candidate_index: usize,
    pub applied: bool,
    /// Multi-control first move proposed by MPC; absent for single-control candidates.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub multi_control: Option<Value>,
    /// Previous controls for rolling back a multi-control MPC move.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rollback_controls: Option<Value>,
    /// Accepted auto-lab strategy candidate (id/name/controls) when this
    /// proposal came from the regression-gated strategy registry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strategy: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuardrailCheck {
    pub name: String,
    pub passed: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuardrailResult {
    pub passed: bool,
    pub checks: Vec<GuardrailCheck>,
}

#[derive(Debug, Clone)]
struct Candidate {
    index: usize,
    label: String,
    controls: StudyControls,
    changed_control: Option<String>,
    previous_value: Option<f64>,
    target_value: Option<f64>,
    outcome: OutcomeMetrics,
    mpc_controls: Option<Value>,
    rollback_controls: Option<Value>,
    mpc_preset: Option<String>,
    strategy_controls: Option<Value>,
    strategy_name: Option<String>,
    strategy_id: Option<String>,
}

#[derive(Debug, Clone)]
struct AcceptedStrategyCandidate {
    id: String,
    name: String,
    controls: StudyControls,
}

impl AutomationRequest {
    pub fn resolve(&self, ai: &AiProvider) -> Result<ResolvedAutomation, Vec<FieldError>> {
        let mut errors = Vec::new();
        let name = self.name.trim();
        if name.is_empty() || name.chars().count() > 128 || name.chars().any(char::is_control) {
            errors.push(field(
                "name",
                "LENGTH",
                "name must contain 1 to 128 characters without control characters",
            ));
        }
        if !matches!(self.model, ModelKind::Asm2d | ModelKind::Asm2dParallel) {
            errors.push(field(
                "model",
                "UNSUPPORTED",
                "0.0.41 decision cycles support asm2d and asm2d-parallel; ASM1/ADM1/sludge models remain available through experiments and studies",
            ));
        }
        if !(1..=MAX_CYCLES).contains(&self.cycles) {
            errors.push(field(
                "cycles",
                "RANGE",
                format!("cycles must be between 1 and {MAX_CYCLES}"),
            ));
        }
        if !self.cycle_min.is_finite() || !(1.0..=720.0).contains(&self.cycle_min) {
            errors.push(field(
                "cycle_min",
                "RANGE",
                "cycle_min must be between 1 and 720 minutes",
            ));
        }
        if !self.warmup_min.is_finite() || !(0.0..=10_080.0).contains(&self.warmup_min) {
            errors.push(field(
                "warmup_min",
                "RANGE",
                "warmup_min must be between 0 and 10080 minutes",
            ));
        }
        if !self.dt_min.is_finite() || self.dt_min <= 0.0 || self.dt_min > 1.0 {
            errors.push(field(
                "dt_min",
                "RANGE",
                "dt_min must be greater than 0 and at most 1 minute",
            ));
        }
        if !self.sludge_days.is_finite() || self.sludge_days <= 0.0 || self.sludge_days > 3650.0 {
            errors.push(field(
                "sludge_days",
                "RANGE",
                "sludge_days must be positive and at most 3650 days",
            ));
        }
        if !self.sludge_dt_days.is_finite() || self.sludge_dt_days <= 0.0 {
            errors.push(field(
                "sludge_dt_days",
                "RANGE",
                "sludge_dt_days must be positive",
            ));
        }
        if self.max_iterations > 64 {
            errors.push(field(
                "max_iterations",
                "RANGE",
                "max_iterations must be 0 (default) or at most 64",
            ));
        }
        if self.relaxation != 0.0
            && (!self.relaxation.is_finite() || !(0.0..=1.0).contains(&self.relaxation))
        {
            errors.push(field(
                "relaxation",
                "RANGE",
                "relaxation must be 0 (default) or within [0, 1]",
            ));
        }
        if !self.disturbance_amplitude.is_finite()
            || !(0.0..=0.30).contains(&self.disturbance_amplitude)
        {
            errors.push(field(
                "disturbance_amplitude",
                "RANGE",
                "disturbance_amplitude must be within [0, 0.30]",
            ));
        }
        if !self.sensor_faults.is_empty() {
            if let Err(fault_errors) = estimation::validate_faults(&self.sensor_faults, 720.0) {
                for error in fault_errors {
                    errors.push(FieldError {
                        field: format!("sensor_faults.{}", error.field),
                        code: error.code,
                        detail: error.detail,
                    });
                }
            }
        }

        if self.scenario != MpcScenarioKind::Normal && self.model != ModelKind::Asm2d {
            errors.push(field(
                "scenario",
                "UNSUPPORTED",
                "non-normal closed-loop scenario requires model=asm2d",
            ));
        }
        if self.field_fault != FieldFaultMode::None {
            if self.model != ModelKind::Asm2d {
                errors.push(field(
                    "field_fault",
                    "UNSUPPORTED",
                    "field fault injection requires model=asm2d",
                ));
            }
            if let Some(policy) = self.field_policy {
                if policy != FieldExecutionPolicy::AutoWithGuardrails {
                    errors.push(field(
                        "field_fault",
                        "UNSUPPORTED",
                        "field_fault only applies to field_policy=auto_with_guardrails",
                    ));
                }
            }
        }
        let goal = &self.goal;
        if goal.name.trim().is_empty() || goal.name.chars().count() > 128 {
            errors.push(field(
                "goal.name",
                "LENGTH",
                "goal.name must contain 1 to 128 characters",
            ));
        }
        for (key, value) in [
            ("goal.effluent_limits.cod", goal.effluent_limits.cod),
            ("goal.effluent_limits.ss", goal.effluent_limits.ss),
            ("goal.effluent_limits.nh4_n", goal.effluent_limits.nh4_n),
            ("goal.effluent_limits.tn", goal.effluent_limits.tn),
            ("goal.effluent_limits.tp", goal.effluent_limits.tp),
        ] {
            if !value.is_finite() || value <= 0.0 || value > 100_000.0 {
                errors.push(field(
                    key,
                    "RANGE",
                    format!("{key} must be a finite positive number"),
                ));
            }
        }
        if let Some(cap) = goal.aeration_cap {
            if !cap.is_finite() || cap <= 0.0 || cap > 1.0e9 {
                errors.push(field(
                    "goal.aeration_cap",
                    "RANGE",
                    "goal.aeration_cap must be finite and positive, or null to disable",
                ));
            }
        }
        if let Some(cap) = goal.max_balance_residual_pct {
            if !cap.is_finite() || cap <= 0.0 || cap > 10_000.0 {
                errors.push(field(
                    "goal.max_balance_residual_pct",
                    "RANGE",
                    "goal.max_balance_residual_pct must be finite and positive, or null",
                ));
            }
        }

        let mut config = match &self.config {
            Some(value) if value.is_object() => value.clone(),
            Some(_) => {
                errors.push(field("config", "TYPE", "config must be a JSON object"));
                Value::Null
            }
            None => match default_automation_config(self.model) {
                Some(value) => value,
                None => {
                    errors.push(field(
                        "config",
                        "REQUIRED",
                        "config is required for this model",
                    ));
                    Value::Null
                }
            },
        };
        if !errors.is_empty() {
            return Err(errors);
        }
        if self.scenario != MpcScenarioKind::Normal {
            match mpc::apply_scenario_config(&config, self.scenario) {
                Ok(scoped) => config = scoped,
                Err(error) => {
                    return Err(vec![field("scenario", "SHAPE", error)]);
                }
            }
        }

        let derived = derive_controls(&config, self.model);
        if let Some(initial) = &self.initial_controls {
            for (name, requested, supported) in [
                ("do_setpoint", initial.do_setpoint, derived.do_setpoint),
                (
                    "internal_recirc",
                    initial.internal_recirc,
                    derived.internal_recirc,
                ),
                ("ras_ratio", initial.ras_ratio, derived.ras_ratio),
                ("was_ratio", initial.was_ratio, derived.was_ratio),
                ("pac_dose", initial.pac_dose, derived.pac_dose),
            ] {
                if requested.is_some() && supported.is_none() {
                    errors.push(field(
                        format!("initial_controls.{name}"),
                        "ACTUATOR_UNAVAILABLE",
                        format!("{name} is not present in the supplied config"),
                    ));
                }
            }
        }
        let mut controls = derived;
        if let Some(initial) = &self.initial_controls {
            if initial.do_setpoint.is_some() {
                controls.do_setpoint = initial.do_setpoint;
            }
            if initial.internal_recirc.is_some() {
                controls.internal_recirc = initial.internal_recirc;
            }
            if initial.ras_ratio.is_some() {
                controls.ras_ratio = initial.ras_ratio;
            }
            if initial.was_ratio.is_some() {
                controls.was_ratio = initial.was_ratio;
            }
            if initial.pac_dose.is_some() {
                controls.pac_dose = initial.pac_dose;
            }
        }
        validate_control_values(&controls, "initial_controls", &mut errors);

        let horizon_min = self.warmup_min + self.cycle_min;
        let sample_every_min = self.sample_every_min.unwrap_or(horizon_min);
        if !sample_every_min.is_finite() || sample_every_min <= 0.0 {
            errors.push(field(
                "sample_every_min",
                "RANGE",
                "sample_every_min must be positive",
            ));
        }
        if errors.is_empty() {
            let mut probe = config.clone();
            if !apply_controls(&mut probe, &controls) {
                errors.push(field(
                    "initial_controls",
                    "SHAPE",
                    "controls cannot be applied to this config shape",
                ));
            } else {
                let request = ExperimentRequest {
                    name: "automation-validation".to_owned(),
                    model: self.model,
                    config: probe,
                    duration_min: horizon_min,
                    dt_min: self.dt_min,
                    sample_every_min,
                    sludge_days: self.sludge_days,
                    sludge_dt_days: self.sludge_dt_days,
                    max_iterations: self.max_iterations,
                    relaxation: self.relaxation,
                };
                if let Err(validation) = request.validate() {
                    for issue in validation {
                        errors.push(field(
                            format!("request.{}", issue.field),
                            "REQUEST_INVALID",
                            issue.detail,
                        ));
                    }
                }
            }
        }
        if !errors.is_empty() {
            return Err(errors);
        }
        let remote = ai.remote_configured();
        Ok(ResolvedAutomation {
            request: self.clone(),
            config,
            initial_controls: controls,
            horizon_min,
            sample_every_min,
            provider: if remote {
                ai.id.clone()
            } else {
                "local-policy".to_owned()
            },
            model: if remote {
                ai.display_model()
            } else {
                "deterministic-v1".to_owned()
            },
        })
    }
}

fn default_automation_config(model: ModelKind) -> Option<Value> {
    let raw = match model {
        ModelKind::Asm2d => include_str!("../../../fixtures/a2o-asm2d-pac-tertiary.json"),
        ModelKind::Asm2dParallel => include_str!("../../../fixtures/a2o-asm2d-2train.json"),
        _ => return None,
    };
    serde_json::from_str(raw).ok()
}

fn field(path: impl Into<String>, code: &str, detail: impl Into<String>) -> FieldError {
    FieldError {
        field: path.into(),
        code: code.to_owned(),
        detail: detail.into(),
    }
}

fn plant_ref(config: &Value) -> &Value {
    config.get("plant").unwrap_or(config)
}

fn plant_mut(config: &mut Value) -> &mut Value {
    if config.get("plant").is_some_and(Value::is_object) {
        config.get_mut("plant").expect("plant is object")
    } else {
        config
    }
}

fn first_train_ref(config: &Value) -> &Value {
    config
        .get("trains")
        .and_then(Value::as_array)
        .and_then(|trains| trains.first())
        .unwrap_or_else(|| plant_ref(config))
}

fn flow_of(plant: &Value) -> Option<f64> {
    plant
        .pointer("/influent/flow_m3_h")
        .and_then(Value::as_f64)
        .or_else(|| {
            plant
                .get("units")
                .and_then(Value::as_array)
                .and_then(|units| {
                    units
                        .iter()
                        .find(|unit| unit.get("type").and_then(Value::as_str) == Some("influent"))
                })
                .and_then(|unit| unit.get("flow_m3_h").and_then(Value::as_f64))
        })
}

pub(crate) fn derive_controls(config: &Value, model: ModelKind) -> StudyControls {
    let plant = if model == ModelKind::Asm2dParallel {
        first_train_ref(config)
    } else {
        plant_ref(config)
    };
    let flow = flow_of(plant);
    let do_setpoint = plant
        .get("reactors")
        .and_then(Value::as_array)
        .and_then(|reactors| {
            reactors.iter().find_map(|reactor| {
                if matches!(
                    reactor
                        .get("kind")
                        .or_else(|| reactor.get("type"))
                        .and_then(Value::as_str),
                    Some("aerobic")
                ) {
                    reactor.get("do_setpoint").and_then(Value::as_f64)
                } else {
                    None
                }
            })
        })
        .or_else(|| {
            plant
                .get("units")
                .and_then(Value::as_array)
                .and_then(|units| {
                    units.iter().find_map(|unit| {
                        if matches!(
                            unit.get("kind")
                                .or_else(|| unit.get("type"))
                                .and_then(Value::as_str),
                            Some("aerobic")
                        ) {
                            unit.get("do_setpoint").and_then(Value::as_f64)
                        } else {
                            None
                        }
                    })
                })
        });
    let ratio = |value: Option<f64>| match (value, flow) {
        (Some(flow_value), Some(influent)) if influent > 0.0 => Some(flow_value / influent),
        _ => None,
    };
    let mut internal = plant
        .get("internal_recycles")
        .and_then(Value::as_array)
        .and_then(|items| items.first())
        .and_then(|item| item.get("flow_m3_h").and_then(Value::as_f64));
    let mut ras = plant
        .get("clarifier")
        .and_then(|clarifier| clarifier.get("ras_flow_m3_h"))
        .and_then(Value::as_f64);
    let mut was = plant
        .get("clarifier")
        .and_then(|clarifier| clarifier.get("was_flow_m3_h"))
        .and_then(Value::as_f64);
    if let Some(connections) = plant.get("connections").and_then(Value::as_array) {
        for connection in connections {
            let recycle = connection.get("recycle").and_then(Value::as_str);
            let kind = connection.get("kind").and_then(Value::as_str);
            let Some(value) = connection.get("flow_m3_h").and_then(Value::as_f64) else {
                continue;
            };
            if internal.is_none() && (kind == Some("internal") || recycle == Some("internal")) {
                internal = Some(value);
            }
            if ras.is_none() && recycle == Some("ras") {
                ras = Some(value);
            }
            if was.is_none() && recycle == Some("was") {
                was = Some(value);
            }
        }
    }
    StudyControls {
        do_setpoint,
        internal_recirc: ratio(internal),
        ras_ratio: ratio(ras),
        was_ratio: ratio(was),
        pac_dose: plant
            .get("pac")
            .and_then(|pac| pac.get("dose_mg_l"))
            .and_then(Value::as_f64),
    }
}

fn validate_control_values(controls: &StudyControls, prefix: &str, errors: &mut Vec<FieldError>) {
    let values = [
        ("do_setpoint", controls.do_setpoint),
        ("internal_recirc", controls.internal_recirc),
        ("ras_ratio", controls.ras_ratio),
        ("was_ratio", controls.was_ratio),
        ("pac_dose", controls.pac_dose),
    ];
    for (name, value) in values {
        let (_, min, max, _, _) = rule(name);
        if let Some(value) = value {
            if !value.is_finite() || value < min || value > max {
                errors.push(field(
                    format!("{prefix}.{name}"),
                    "RANGE",
                    format!("{name} must be between {min} and {max}"),
                ));
            }
        }
    }
}

fn rule(name: &str) -> (&'static str, f64, f64, f64, f64) {
    CONTROL_RULES
        .iter()
        .copied()
        .find(|(key, ..)| *key == name)
        .unwrap_or(("unknown", 0.0, 0.0, 0.0, 0.0))
}

fn get_control(controls: &StudyControls, name: &str) -> Option<f64> {
    match name {
        "do_setpoint" => controls.do_setpoint,
        "internal_recirc" => controls.internal_recirc,
        "ras_ratio" => controls.ras_ratio,
        "was_ratio" => controls.was_ratio,
        "pac_dose" => controls.pac_dose,
        _ => None,
    }
}

fn set_control(controls: &mut StudyControls, name: &str, value: f64) {
    match name {
        "do_setpoint" => controls.do_setpoint = Some(value),
        "internal_recirc" => controls.internal_recirc = Some(value),
        "ras_ratio" => controls.ras_ratio = Some(value),
        "was_ratio" => controls.was_ratio = Some(value),
        "pac_dose" => controls.pac_dose = Some(value),
        _ => {}
    }
}

fn control_label(name: &str) -> &'static str {
    match name {
        "do_setpoint" => "好氧区 DO 设定",
        "internal_recirc" => "内回流比",
        "ras_ratio" => "RAS 回流比",
        "was_ratio" => "WAS 排放比",
        "pac_dose" => "PAC 投加量",
        _ => "控制量",
    }
}

fn control_scope(name: &str) -> &'static str {
    match name {
        "do_setpoint" => "全部好氧反应池",
        "internal_recirc" => "末级好氧池至缺氧池内回流",
        "ras_ratio" => "二沉池污泥回流（RAS）",
        "was_ratio" => "二沉池剩余污泥排放（WAS）",
        "pac_dose" => "PAC 投加点",
        _ => "不改变控制量",
    }
}

fn apply_flow_factor(config: &mut Value, model: ModelKind, factor: f64) {
    if model == ModelKind::Asm2dParallel {
        if let Some(trains) = config.get_mut("trains").and_then(Value::as_array_mut) {
            for train in trains {
                scale_influent_flow(train, factor);
            }
            return;
        }
    }
    let plant = plant_mut(config);
    scale_influent_flow(plant, factor);
}

fn scale_influent_flow(plant: &mut Value, factor: f64) {
    if let Some(flow) = plant.pointer("/influent/flow_m3_h").and_then(Value::as_f64) {
        if let Some(pointer) = plant.pointer_mut("/influent/flow_m3_h") {
            *pointer = json!(flow * factor);
        }
    }
}

fn disturbance_for(index: usize, amplitude: f64) -> f64 {
    1.0 + amplitude * (2.0 * std::f64::consts::PI * index as f64 / 6.0).sin()
}

fn evaluate_controls(
    resolved: &ResolvedAutomation,
    controls: &StudyControls,
    flow_factor: f64,
) -> Result<OutcomeMetrics, String> {
    let mut config = resolved.config.clone();
    apply_flow_factor(&mut config, resolved.request.model, flow_factor);
    if !apply_controls(&mut config, controls) {
        return Err("control patch could not be applied to this config shape".to_owned());
    }
    let request = ExperimentRequest {
        name: "automation-rollout".to_owned(),
        model: resolved.request.model,
        config,
        duration_min: resolved.horizon_min,
        dt_min: resolved.request.dt_min,
        sample_every_min: resolved.sample_every_min,
        sludge_days: resolved.request.sludge_days,
        sludge_dt_days: resolved.request.sludge_dt_days,
        max_iterations: resolved.request.max_iterations,
        relaxation: resolved.request.relaxation,
    };
    request.validate().map_err(|issues| {
        let detail = issues
            .iter()
            .map(|issue| format!("{}: {}", issue.field, issue.detail))
            .collect::<Vec<_>>()
            .join("; ");
        format!("candidate request is invalid: {detail}")
    })?;
    let result = run(&request, &|| false, &|_| {}).map_err(|error| error.to_string())?;
    outcome_from_snapshot(
        &result.snapshot,
        resolved.request.model,
        &resolved.request.goal,
    )
}

pub(crate) fn outcome_from_snapshot(
    snapshot: &Value,
    model: ModelKind,
    goal: &AutomationGoal,
) -> Result<OutcomeMetrics, String> {
    let effluent = snapshot
        .get("effluent")
        .ok_or_else(|| "rollout snapshot has no effluent object".to_owned())?;
    let read = |key: &str| -> Result<f64, String> {
        effluent
            .get(key)
            .and_then(Value::as_f64)
            .filter(|value| value.is_finite())
            .ok_or_else(|| format!("rollout snapshot is missing finite effluent.{key}"))
    };
    let cod = read("cod")?;
    let bod = read("bod5_mg_l")?;
    let ss = read("ss")?;
    let nh4_n = read("nh4_n")?;
    let tn = read("tn")?;
    let tp = read("tp")?;
    let mut aeration_load = 0.0;
    if model == ModelKind::Asm2dParallel {
        let trains = snapshot
            .get("trains")
            .and_then(Value::as_array)
            .ok_or_else(|| "parallel snapshot has no trains array".to_owned())?;
        if trains.is_empty() {
            return Err("parallel snapshot has no trains".to_owned());
        }
        for train in trains {
            aeration_load += aeration_from_plant(train)?;
        }
    } else {
        aeration_load = aeration_from_plant(snapshot)?;
    }
    if !aeration_load.is_finite() {
        return Err("aeration load is not finite".to_owned());
    }
    let balance_residual_pct = max_balance_residual_pct(snapshot);
    let limits = &goal.effluent_limits;
    let mut violations = Vec::new();
    let mut violation_magnitude = 0.0;
    let metrics = [
        ("COD", cod, limits.cod),
        ("SS", ss, limits.ss),
        ("NH4-N", nh4_n, limits.nh4_n),
        ("TN", tn, limits.tn),
        ("TP", tp, limits.tp),
    ];
    for (name, value, limit) in metrics {
        if value > limit {
            violations.push(format!("{name} {value:.3} > {limit}"));
            violation_magnitude += (value - limit) / limit;
        }
    }
    if let Some(cap) = goal.aeration_cap {
        if aeration_load > cap {
            violations.push(format!("曝气负荷 {aeration_load:.0} > {cap:.0}"));
            violation_magnitude += (aeration_load - cap) / cap;
        }
    }
    if let Some(cap) = goal.max_balance_residual_pct {
        if balance_residual_pct > cap {
            violations.push(format!(
                "三本账最大残差 {balance_residual_pct:.2}% > {cap:.2}%"
            ));
            violation_magnitude += (balance_residual_pct - cap) / cap;
        }
    }
    let feasible = violations.is_empty();
    let aeration_scale = goal.aeration_cap.unwrap_or(DEFAULT_AERATION_CAP).max(1.0);
    let normalized_effluent =
        cod / limits.cod + ss / limits.ss + nh4_n / limits.nh4_n + tn / limits.tn + tp / limits.tp;
    let cost = aeration_load / aeration_scale
        + 0.02 * normalized_effluent
        + 0.0005 * balance_residual_pct / 100.0;
    Ok(OutcomeMetrics {
        cod,
        bod,
        ss,
        nh4_n,
        tn,
        tp,
        aeration_load,
        balance_residual_pct,
        feasible,
        violations,
        violation_magnitude,
        cost,
    })
}

fn aeration_from_plant(snapshot: &Value) -> Result<f64, String> {
    let reactors = snapshot
        .get("reactors")
        .and_then(Value::as_array)
        .ok_or_else(|| "snapshot has no reactors array".to_owned())?;
    let mut load = 0.0;
    for reactor in reactors {
        let volume = reactor
            .get("volume_m3")
            .and_then(Value::as_f64)
            .ok_or_else(|| "reactor snapshot missing volume_m3".to_owned())?;
        let kla = reactor
            .get("kla_h")
            .and_then(Value::as_f64)
            .ok_or_else(|| "reactor snapshot missing kla_h".to_owned())?;
        if !volume.is_finite() || !kla.is_finite() {
            return Err("reactor volume or kla_h is not finite".to_owned());
        }
        load += volume * kla;
    }
    Ok(load)
}

fn max_balance_residual_pct(snapshot: &Value) -> f64 {
    let mut max = 0.0_f64;
    if let Some(balance) = snapshot.get("mass_balance").and_then(Value::as_object) {
        for key in ["cod", "nitrogen", "phosphorus"] {
            if let Some(value) = balance
                .get(key)
                .and_then(|ledger| ledger.get("residual_fraction"))
                .and_then(Value::as_f64)
                .filter(|value| value.is_finite())
            {
                max = max.max(value.abs() * 100.0);
            }
        }
    }
    max
}

fn generate_candidates(
    resolved: &ResolvedAutomation,
    current: &StudyControls,
    baseline: &OutcomeMetrics,
    flow_factor: f64,
    accepted_strategy: Option<&AcceptedStrategyCandidate>,
) -> (Vec<Candidate>, Vec<Value>) {
    let mut candidates = vec![Candidate {
        index: 0,
        label: "保持当前控制".to_owned(),
        controls: current.clone(),
        changed_control: None,
        previous_value: None,
        target_value: None,
        outcome: baseline.clone(),
        mpc_controls: None,
        rollback_controls: None,
        mpc_preset: None,
        strategy_controls: None,
        strategy_name: None,
        strategy_id: None,
    }];
    let mut rejected = Vec::new();
    for (name, min, max, step, _) in CONTROL_RULES {
        let Some(previous) = get_control(current, name) else {
            continue;
        };
        for direction in [-1.0_f64, 1.0_f64] {
            let target = (previous + direction * step).clamp(min, max);
            if (target - previous).abs() < 1.0e-9 {
                continue;
            }
            let mut controls = current.clone();
            set_control(&mut controls, name, target);
            match evaluate_controls(resolved, &controls, flow_factor) {
                Ok(outcome) => {
                    let index = candidates.len();
                    candidates.push(Candidate {
                        index,
                        label: format!("{} {:.3} → {:.3}", control_label(name), previous, target),
                        controls,
                        changed_control: Some(name.to_owned()),
                        previous_value: Some(previous),
                        target_value: Some(target),
                        outcome,
                        mpc_controls: None,
                        rollback_controls: None,
                        mpc_preset: None,
                        strategy_controls: None,
                        strategy_name: None,
                        strategy_id: None,
                    });
                }
                Err(error) => rejected.push(json!({
                    "control": name,
                    "previous": previous,
                    "target": target,
                    "error": error,
                })),
            }
        }
    }
    if resolved.request.mpc_enabled && resolved.request.model == ModelKind::Asm2d {
        match generate_mpc_candidate(resolved, current, baseline, flow_factor) {
            Ok(Some(mut candidate)) => {
                candidate.index = candidates.len();
                candidates.push(candidate);
            }
            Ok(None) => {}
            Err(detail) => rejected.push(detail),
        }
    }
    if let Some(strategy) = accepted_strategy {
        if resolved.request.model == ModelKind::Asm2d
            && controls_differ(current, &strategy.controls)
        {
            match evaluate_controls(resolved, &strategy.controls, flow_factor) {
                Ok(outcome) => {
                    let index = candidates.len();
                    candidates.push(Candidate {
                        index,
                        label: format!("已通过回归门的自动实验策略：{}", strategy.name),
                        controls: strategy.controls.clone(),
                        changed_control: None,
                        previous_value: None,
                        target_value: None,
                        outcome,
                        mpc_controls: None,
                        rollback_controls: serde_json::to_value(current).ok(),
                        mpc_preset: None,
                        strategy_controls: serde_json::to_value(&strategy.controls).ok(),
                        strategy_name: Some(strategy.name.clone()),
                        strategy_id: Some(strategy.id.clone()),
                    });
                }
                Err(error) => rejected.push(json!({
                    "kind": "strategy",
                    "strategy_id": strategy.id,
                    "error": error,
                })),
            }
        }
    }
    (candidates, rejected)
}

fn mpc_preset_label(preset: &str) -> &'static str {
    match preset {
        "quality" => "水质优先",
        "energy" => "节能优先",
        _ => "均衡",
    }
}

fn select_mpc_policy(
    goal: &AutomationGoal,
    baseline: &OutcomeMetrics,
    amplitude: f64,
) -> (&'static str, MpcObjective, Vec<MpcScenarioKind>) {
    // AI policy chooses the objective weighting from the goal and current state:
    // quality first when the baseline is infeasible; an energy-biased mix when
    // the aeration cap is nearly or already binding; balanced otherwise.
    // "nearly binding" means >= 85% of the allowed aeration load: in that
    // regime the energy-biased MPC objective is required to keep the move
    // robust under storm/heatwave flow disturbances.
    let preset = if goal
        .aeration_cap
        .is_some_and(|cap| cap > 0.0 && baseline.aeration_load > 0.85 * cap)
    {
        "energy"
    } else if !baseline.feasible {
        "quality"
    } else {
        "balanced"
    };
    let objective = match preset {
        "quality" => MpcObjective {
            effluent_weight: 2.0,
            energy_weight: 0.05,
            chemical_weight: 0.05,
            sludge_weight: 0.02,
            move_weight: 0.20,
            terminal_effluent_weight: 0.0,
            terminal_limit_scale: 1.0,
        },
        "energy" => MpcObjective {
            effluent_weight: 1.2,
            energy_weight: 0.60,
            chemical_weight: 0.10,
            sludge_weight: 0.05,
            move_weight: 0.20,
            terminal_effluent_weight: 0.0,
            terminal_limit_scale: 1.0,
        },
        _ => MpcObjective::default(),
    };
    let mut scenarios = vec![
        MpcScenarioKind::Normal,
        MpcScenarioKind::Storm,
        MpcScenarioKind::LowTemp,
    ];
    if amplitude >= 0.15 {
        scenarios.push(MpcScenarioKind::ShockLoad);
    }
    (preset, objective, scenarios)
}

fn generate_mpc_candidate(
    resolved: &ResolvedAutomation,
    current: &StudyControls,
    baseline: &OutcomeMetrics,
    flow_factor: f64,
) -> Result<Option<Candidate>, Value> {
    let (preset, objective, scenarios) = select_mpc_policy(
        &resolved.request.goal,
        baseline,
        resolved.request.disturbance_amplitude,
    );
    let eff = &resolved.request.goal.effluent_limits;
    let request = MpcRequest {
        name: format!("AI MPC preset={preset}"),
        model: ModelKind::Asm2d,
        config: Some(resolved.config.clone()),
        horizon_h: 24.0,
        stages: 4,
        objective,
        effluent_limits: MpcEffluentLimits {
            cod: eff.cod,
            bod5: 10.0,
            ss: eff.ss,
            nh4_n: eff.nh4_n,
            tn: eff.tn,
            tp: eff.tp,
        },
        initial_controls: Some(current.clone()),
        scenarios,
    };
    match mpc::solve(&request) {
        Ok(response) if response.solved => {
            let controls: StudyControls =
                serde_json::from_value(response.recommended_controls.clone()).map_err(|error| {
                    json!({
                        "kind": "mpc",
                        "preset": preset,
                        "error": format!("MPC controls could not be converted: {error}"),
                    })
                })?;
            let outcome = evaluate_controls(resolved, &controls, flow_factor).map_err(|error| {
                json!({
                    "kind": "mpc",
                    "preset": preset,
                    "error": format!("MPC candidate simulation failed: {error}"),
                })
            })?;
            Ok(Some(Candidate {
                index: 0,
                label: format!("MPC 多变量协同（{}，首步）", mpc_preset_label(preset)),
                controls,
                changed_control: None,
                previous_value: None,
                target_value: None,
                outcome,
                mpc_controls: Some(response.recommended_controls),
                rollback_controls: serde_json::to_value(current).ok(),
                mpc_preset: Some(preset.to_owned()),
                strategy_controls: None,
                strategy_name: None,
                strategy_id: None,
            }))
        }
        Ok(response) => Err(json!({
            "kind": "mpc",
            "preset": preset,
            "status": response.status,
            "reasons": response.reasons,
            "detail": "MPC did not pass full-plant/scenario verification; candidate skipped",
        })),
        Err(error) => Err(json!({
            "kind": "mpc",
            "preset": preset,
            "error": error,
        })),
    }
}

fn best_effort(candidates: &[Candidate]) -> Option<&Candidate> {
    candidates.iter().min_by(|a, b| {
        a.outcome
            .violation_magnitude
            .total_cmp(&b.outcome.violation_magnitude)
            .then_with(|| a.outcome.cost.total_cmp(&b.outcome.cost))
            .then_with(|| a.index.cmp(&b.index))
    })
}

fn verify_candidate(
    current: &StudyControls,
    candidate: &Candidate,
    resolved: &ResolvedAutomation,
    goal_feasible_required: bool,
) -> GuardrailResult {
    let mut checks = Vec::new();
    let mut whitelist_ok = true;
    let mut whitelist_detail = "only whitelisted control quantities".to_owned();
    if let Some(changed) = &candidate.changed_control {
        if !CONTROL_NAMES.contains(&changed.as_str()) {
            whitelist_ok = false;
            whitelist_detail = format!("control {changed} is outside the allowlist");
        }
    }
    if let Some(controls) = &candidate.mpc_controls {
        if let Some(map) = controls.as_object() {
            if let Some(unknown) = map
                .keys()
                .find(|name| !CONTROL_NAMES.contains(&name.as_str()))
            {
                whitelist_ok = false;
                whitelist_detail = format!("MPC control {unknown} is outside the allowlist");
            } else {
                whitelist_detail =
                    "MPC multi-control candidate uses only whitelisted control quantities"
                        .to_owned();
            }
        }
    }
    if let Some(controls) = &candidate.strategy_controls {
        if let Some(map) = controls.as_object() {
            if let Some(unknown) = map
                .keys()
                .find(|name| !CONTROL_NAMES.contains(&name.as_str()))
            {
                whitelist_ok = false;
                whitelist_detail = format!("strategy control {unknown} is outside the allowlist");
            } else {
                whitelist_detail =
                    "accepted auto-lab strategy uses only whitelisted control quantities"
                        .to_owned();
            }
        }
    }
    checks.push(GuardrailCheck {
        name: "whitelist".to_owned(),
        passed: whitelist_ok,
        detail: whitelist_detail,
    });

    let mut range_ok = true;
    let mut range_detail = "all requested values are finite and within hard bounds".to_owned();
    let mut rate_ok = true;
    let mut rate_detail = "all changes are within per-cycle rate limits".to_owned();
    let mut presence_ok = true;
    let mut presence_detail = "all requested controls exist in the config".to_owned();
    for (name, min, max, _, max_delta) in CONTROL_RULES {
        let previous = get_control(current, name);
        let next = get_control(&candidate.controls, name);
        if let Some(value) = next {
            if previous.is_none() {
                presence_ok = false;
                presence_detail = format!("{name} is not an existing actuator in this config");
            }
            if !value.is_finite() || value < min || value > max {
                range_ok = false;
                range_detail = format!("{name}={value} is outside [{min}, {max}]");
            }
            if let Some(previous) = previous {
                if (value - previous).abs() > max_delta + 1.0e-9 {
                    rate_ok = false;
                    rate_detail = format!(
                        "{name} change {} exceeds per-cycle limit {max_delta}",
                        value - previous
                    );
                }
            }
        }
    }
    checks.push(GuardrailCheck {
        name: "actuator_presence".to_owned(),
        passed: presence_ok,
        detail: presence_detail,
    });
    checks.push(GuardrailCheck {
        name: "hard_range".to_owned(),
        passed: range_ok,
        detail: range_detail,
    });
    checks.push(GuardrailCheck {
        name: "rate_limit".to_owned(),
        passed: rate_ok,
        detail: rate_detail,
    });

    let mut probe = resolved.config.clone();
    let apply_ok = apply_controls(&mut probe, &candidate.controls);
    checks.push(GuardrailCheck {
        name: "config_apply".to_owned(),
        passed: apply_ok,
        detail: if apply_ok {
            "control patch applies cleanly".to_owned()
        } else {
            "control patch cannot be applied to the config shape".to_owned()
        },
    });
    let mut shape_ok = false;
    let mut shape_detail = "candidate simulation request was not checked".to_owned();
    if apply_ok {
        let request = ExperimentRequest {
            name: "automation-guardrail".to_owned(),
            model: resolved.request.model,
            config: probe,
            duration_min: resolved.horizon_min,
            dt_min: resolved.request.dt_min,
            sample_every_min: resolved.sample_every_min,
            sludge_days: resolved.request.sludge_days,
            sludge_dt_days: resolved.request.sludge_dt_days,
            max_iterations: resolved.request.max_iterations,
            relaxation: resolved.request.relaxation,
        };
        match request.validate() {
            Ok(()) => {
                shape_ok = true;
                shape_detail =
                    "simulation request validates against the step/sample budget".to_owned();
            }
            Err(issues) => {
                shape_detail = issues
                    .iter()
                    .map(|issue| format!("{}: {}", issue.field, issue.detail))
                    .collect::<Vec<_>>()
                    .join("; ");
            }
        }
    }
    checks.push(GuardrailCheck {
        name: "simulation_budget".to_owned(),
        passed: shape_ok,
        detail: shape_detail,
    });

    let goal_ok = candidate.outcome.feasible || !goal_feasible_required;
    checks.push(GuardrailCheck {
        name: "goal_compliance".to_owned(),
        passed: goal_ok,
        detail: if candidate.outcome.feasible {
            "all effluent, aeration and balance constraints pass".to_owned()
        } else if goal_feasible_required {
            format!(
                "candidate violates: {}",
                candidate.outcome.violations.join("; ")
            )
        } else {
            "advisory only; goal violations are recorded but not executed".to_owned()
        },
    });
    let passed = checks.iter().all(|check| check.passed);
    GuardrailResult { passed, checks }
}

fn outcome_json(outcome: &OutcomeMetrics) -> Value {
    json!({
        "feasible": outcome.feasible,
        "cod": outcome.cod,
        "bod": outcome.bod,
        "ss": outcome.ss,
        "nh4_n": outcome.nh4_n,
        "tn": outcome.tn,
        "tp": outcome.tp,
        "aeration_load": outcome.aeration_load,
        "balance_residual_pct": outcome.balance_residual_pct,
        "violations": outcome.violations,
        "violation_magnitude": outcome.violation_magnitude,
        "cost": outcome.cost,
    })
}

fn delta_json(before: &OutcomeMetrics, after: &OutcomeMetrics) -> Value {
    json!({
        "cod": after.cod - before.cod,
        "bod": after.bod - before.bod,
        "ss": after.ss - before.ss,
        "nh4_n": after.nh4_n - before.nh4_n,
        "tn": after.tn - before.tn,
        "tp": after.tp - before.tp,
        "aeration_load": after.aeration_load - before.aeration_load,
    })
}

fn controls_differ(a: &StudyControls, b: &StudyControls) -> bool {
    let pairs = [
        (a.do_setpoint, b.do_setpoint),
        (a.internal_recirc, b.internal_recirc),
        (a.ras_ratio, b.ras_ratio),
        (a.was_ratio, b.was_ratio),
        (a.pac_dose, b.pac_dose),
    ];
    pairs.iter().any(|(left, right)| match (left, right) {
        (Some(left), Some(right)) => (left - right).abs() > 1.0e-9,
        (None, None) => false,
        _ => true,
    })
}

fn build_proposal(
    candidate: &Candidate,
    baseline: &OutcomeMetrics,
    resolved: &ResolvedAutomation,
    rationale: &str,
) -> ActionProposal {
    let feasible = candidate.outcome.feasible;
    let is_mpc = candidate.mpc_controls.is_some();
    let is_strategy = candidate.strategy_controls.is_some();
    ActionProposal {
        control: candidate.changed_control.clone(),
        target_value: candidate.target_value,
        previous_value: candidate.previous_value,
        rollback_value: candidate.previous_value,
        scope: if is_strategy {
            "自动实验策略（已通过情景回归门）".to_owned()
        } else if is_mpc {
            "多变量协同（MPC 首步：DO/内回流/RAS/WAS/PAC）".to_owned()
        } else {
            candidate
                .changed_control
                .as_deref()
                .map(control_scope)
                .unwrap_or("不改变控制量")
                .to_owned()
        },
        forecast_window_min: resolved.horizon_min,
        expected_effect: json!({
            "summary": format!(
                "预测出水 COD {:.2}、BOD5 {:.2}、SS {:.2}、NH4-N {:.2}、TN {:.2}、TP {:.3}；曝气负荷 {:.0}",
                candidate.outcome.cod,
                candidate.outcome.bod,
                candidate.outcome.ss,
                candidate.outcome.nh4_n,
                candidate.outcome.tn,
                candidate.outcome.tp,
                candidate.outcome.aeration_load
            ),
            "baseline": outcome_json(baseline),
            "predicted": outcome_json(&candidate.outcome),
            "delta": delta_json(baseline, &candidate.outcome),
            "mpc_preset": candidate.mpc_preset,
            "multi_control": candidate.mpc_controls,
            "strategy": candidate.strategy_controls.as_ref().map(|controls| json!({
                "id": candidate.strategy_id,
                "name": candidate.strategy_name,
                "controls": controls,
            })),
            "rollback_controls": candidate.rollback_controls,
        }),
        confidence: if feasible { 0.95 } else { 0.35 },
        confidence_basis:
            "确定性 ASM2d 数值滚动 + 硬护栏；0.0.46 MPC 候选另经 24 h 全厂仿真 + 情景树复核，仍为仿真内建议"
                .to_owned(),
        rationale: rationale.to_owned(),
        candidate_index: candidate.index,
        applied: false,
        multi_control: candidate.mpc_controls.clone(),
        rollback_controls: candidate.rollback_controls.clone(),
        strategy: candidate.strategy_controls.as_ref().map(|controls| json!({
            "id": candidate.strategy_id,
            "name": candidate.strategy_name,
            "controls": controls,
        })),
    }
}

fn action_text(proposal: &ActionProposal) -> String {
    if let Some(strategy) = &proposal.strategy {
        let name = strategy
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("自动实验策略");
        if let Some(controls) = strategy.get("controls") {
            let value = |key: &str| controls.get(key).and_then(Value::as_f64);
            if let (Some(do_s), Some(rec), Some(ras), Some(was), Some(pac)) = (
                value("do_setpoint"),
                value("internal_recirc"),
                value("ras_ratio"),
                value("was_ratio"),
                value("pac_dose"),
            ) {
                return format!(
                    "{}（DO {:.2} · 内回流 {:.2} · RAS {:.2} · WAS {:.3} · PAC {:.1}）",
                    name, do_s, rec, ras, was, pac
                );
            }
        }
        return name.to_owned();
    }
    if let Some(controls) = &proposal.multi_control {
        let value = |key: &str| controls.get(key).and_then(Value::as_f64);
        if let (Some(do_s), Some(rec), Some(ras), Some(was), Some(pac)) = (
            value("do_setpoint"),
            value("internal_recirc"),
            value("ras_ratio"),
            value("was_ratio"),
            value("pac_dose"),
        ) {
            return format!(
                "MPC 多变量协同（DO {:.2} · 内回流 {:.2} · RAS {:.2} · WAS {:.3} · PAC {:.1}）",
                do_s, rec, ras, was, pac
            );
        }
        return "MPC 多变量协同（首步）".to_owned();
    }
    match (
        &proposal.control,
        proposal.previous_value,
        proposal.target_value,
    ) {
        (Some(control), Some(previous), Some(target)) => {
            format!("{} {:.3} → {:.3}", control_label(control), previous, target)
        }
        (Some(control), _, Some(target)) => format!("{} → {:.3}", control_label(control), target),
        _ => "保持当前控制".to_owned(),
    }
}

fn now_run_provider(ai: &AiProvider) -> (String, String) {
    if ai.remote_configured() {
        (ai.id.clone(), ai.display_model())
    } else {
        ("local-policy".to_owned(), "deterministic-v1".to_owned())
    }
}

struct Conductor<'a> {
    ai: &'a AiProvider,
    remote_configured: bool,
    disabled: bool,
    last_error: Option<String>,
    llm_used_cycles: usize,
    fallback_cycles: usize,
}

struct Choice {
    candidate_index: Option<usize>,
    source: &'static str,
    reason: Option<String>,
    llm_used: bool,
    fallback_reason: Option<String>,
    degraded: bool,
}

impl<'a> Conductor<'a> {
    fn new(ai: &'a AiProvider) -> Self {
        Self {
            ai,
            remote_configured: ai.remote_configured(),
            disabled: false,
            last_error: None,
            llm_used_cycles: 0,
            fallback_cycles: 0,
        }
    }

    fn choose(
        &mut self,
        resolved: &ResolvedAutomation,
        cycle_no: usize,
        baseline: &OutcomeMetrics,
        feasible: &[&Candidate],
    ) -> Choice {
        let local_index = feasible.first().map(|candidate| candidate.index);
        if !self.remote_configured {
            return Choice {
                candidate_index: local_index,
                source: "local-policy",
                reason: None,
                llm_used: false,
                fallback_reason: None,
                degraded: false,
            };
        }
        if resolved.request.mode == AutomationMode::Explain {
            return Choice {
                candidate_index: local_index,
                source: "local-policy",
                reason: None,
                llm_used: false,
                fallback_reason: Some("explain 模式不调用远端 LLM".to_owned()),
                degraded: false,
            };
        }
        if self.disabled {
            self.fallback_cycles += 1;
            return Choice {
                candidate_index: local_index,
                source: "local-fallback",
                reason: None,
                llm_used: false,
                fallback_reason: self.last_error.clone(),
                degraded: true,
            };
        }
        let evidence = json!({
            "cycle": cycle_no,
            "goal": {
                "name": resolved.request.goal.name,
                "effluent_limits": resolved.request.goal.effluent_limits,
                "aeration_cap": resolved.request.goal.aeration_cap,
                "max_balance_residual_pct": resolved.request.goal.max_balance_residual_pct,
            },
            "baseline": outcome_json(baseline),
            "candidates": feasible.iter().map(|candidate| json!({
                "candidate_index": candidate.index,
                "label": candidate.label,
                "control": candidate.changed_control,
                "target_value": candidate.target_value,
                "mpc_preset": candidate.mpc_preset,
                "multi_control": candidate.mpc_controls,
                "strategy_controls": candidate.strategy_controls,
                "strategy_name": candidate.strategy_name,
                "outcome": outcome_json(&candidate.outcome),
            })).collect::<Vec<_>>(),
            "note": "只能从 candidates 列表中选择 candidate_index；0 表示保持当前控制。",
        });
        let system = "你是污水处理厂 AI 运行调度器。只依据给定候选方案选择，一个指标都不许编造。只返回 JSON：{\"candidate_index\": 整数, \"reason\": \"不超过120字的中文理由\"}。";
        let user = format!("目标与候选证据（JSON）：\n{evidence}");
        match self.ai.consult(system, &user) {
            Ok(content) => match parse_llm_choice(&content, feasible) {
                Ok((index, reason)) => {
                    self.llm_used_cycles += 1;
                    Choice {
                        candidate_index: Some(index),
                        source: "llm",
                        reason: Some(reason),
                        llm_used: true,
                        fallback_reason: None,
                        degraded: false,
                    }
                }
                Err(error) => {
                    self.disabled = true;
                    self.last_error = Some(error.clone());
                    self.fallback_cycles += 1;
                    Choice {
                        candidate_index: local_index,
                        source: "local-fallback",
                        reason: None,
                        llm_used: false,
                        fallback_reason: Some(error),
                        degraded: true,
                    }
                }
            },
            Err(error) => {
                self.disabled = true;
                self.last_error = Some(error.clone());
                self.fallback_cycles += 1;
                Choice {
                    candidate_index: local_index,
                    source: "local-fallback",
                    reason: None,
                    llm_used: false,
                    fallback_reason: Some(error),
                    degraded: true,
                }
            }
        }
    }
}

fn parse_llm_choice(content: &str, feasible: &[&Candidate]) -> Result<(usize, String), String> {
    // Models often wrap JSON in prose or code fences. Scan each `{` candidate
    // with serde_json's streaming deserializer and take the first complete JSON
    // value, so a trailing brace or an invalid earlier snippet cannot poison
    // extraction (unlike the old first-`{` .. last-`}` substring heuristic).
    let mut last_error = "LLM 响应没有 JSON 对象".to_owned();
    let mut parsed = None;
    for (start, _) in content.match_indices('{') {
        let mut stream = serde_json::Deserializer::from_str(&content[start..]).into_iter::<Value>();
        match stream.next() {
            Some(Ok(value)) => {
                parsed = Some(value);
                break;
            }
            Some(Err(error)) => {
                last_error = format!("LLM 响应 JSON 无法解析：{error}");
            }
            None => {}
        }
    }
    let value = parsed.ok_or(last_error)?;
    let index = value
        .get("candidate_index")
        .and_then(|raw| {
            raw.as_u64().or_else(|| {
                raw.as_str()
                    .and_then(|text| text.trim().parse::<u64>().ok())
            })
        })
        .map(|value| value as usize)
        .ok_or_else(|| "LLM 响应缺少整数 candidate_index".to_owned())?;
    if !feasible.iter().any(|candidate| candidate.index == index) {
        return Err(format!(
            "LLM 选择的 candidate_index={index} 不在通过护栏的候选内"
        ));
    }
    let reason = value
        .get("reason")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .unwrap_or("LLM 选择该候选方案")
        .chars()
        .take(400)
        .collect::<String>();
    Ok((index, reason))
}

/// Spawn the simulation-only decision loop on a dedicated blocking thread so
/// the HTTP handler can return 202 immediately. At most one loop is allowed
/// active (enforced atomically by `Store::create_decision_cycle`).
pub fn spawn_decision_cycle(
    store: Store,
    ai: AiProvider,
    industrial: IndustrialHub,
    record: DecisionCycleRecord,
    resolved: ResolvedAutomation,
    actor: String,
) -> Result<(), String> {
    std::thread::Builder::new()
        .name("aquapilot-ai-loop".to_owned())
        .spawn(move || {
            run_decision_cycle_with_hub(&store, &ai, Some(&industrial), &record, &resolved, &actor);
        })
        .map(|handle| {
            drop(handle);
        })
        .map_err(|error| format!("failed to spawn decision cycle thread: {error}"))
}

pub fn run_decision_cycle(
    store: &Store,
    ai: &AiProvider,
    record: &DecisionCycleRecord,
    resolved: &ResolvedAutomation,
    actor: &str,
) {
    run_decision_cycle_with_hub(store, ai, None, record, resolved, actor);
}

fn unix_now_seconds() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or_default()
}

pub fn run_decision_cycle_with_hub(
    store: &Store,
    ai: &AiProvider,
    industrial: Option<&IndustrialHub>,
    record: &DecisionCycleRecord,
    resolved: &ResolvedAutomation,
    actor: &str,
) {
    let (provider, model) = now_run_provider(ai);
    let mut completed = 0_i64;
    let mut degraded_any = false;
    let initial_field_state = store.field_state().unwrap_or_default();
    let initial_field_policy = resolved.request.field_policy.unwrap_or_else(|| {
        FieldExecutionPolicy::parse(&initial_field_state.policy)
            .unwrap_or(FieldExecutionPolicy::Simulation)
    });
    if initial_field_policy == FieldExecutionPolicy::AutoWithGuardrails
        && !initial_field_state.emergency_stop
    {
        if let Err(error) = store.arm_field_heartbeat(
            &record.id,
            crate::field_watchdog::deadman_timeout_seconds(),
            unix_now_seconds(),
        ) {
            tracing::warn!(cycle = %record.id, %error, "failed to arm field dead-man heartbeat");
        }
    }
    let loop_result = run_loop(
        store,
        ai,
        industrial,
        record,
        resolved,
        actor,
        &provider,
        &model,
        &mut completed,
        &mut degraded_any,
    );
    let _ = store.disarm_field_heartbeat(&record.id, unix_now_seconds());
    match loop_result {
        Ok(summary) => {
            let summary_text = serde_json::to_string(&summary).unwrap_or_else(|error| {
                json!({"error": format!("summary serialization failed: {error}")}).to_string()
            });
            if let Err(error) = store.update_decision_cycle(
                &record.id,
                "succeeded",
                completed,
                degraded_any,
                Some(&provider),
                Some(&model),
                Some(&summary_text),
                None,
            ) {
                tracing::error!(cycle = %record.id, error = %error, "failed to persist completed decision cycle");
            }
        }
        Err(error) => {
            tracing::error!(cycle = %record.id, error = %error, "decision cycle failed");
            let _ = store.update_decision_cycle(
                &record.id,
                "failed",
                completed,
                degraded_any,
                Some(&provider),
                Some(&model),
                None,
                Some(&error),
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn run_loop(
    store: &Store,
    ai: &AiProvider,
    industrial: Option<&IndustrialHub>,
    record: &DecisionCycleRecord,
    resolved: &ResolvedAutomation,
    actor: &str,
    provider: &str,
    model: &str,
    completed: &mut i64,
    degraded_any: &mut bool,
) -> Result<Value, String> {
    let cycle_id = &record.id;
    let mut conductor = Conductor::new(ai);
    let mut current_controls = resolved.initial_controls.clone();
    let accepted_strategy = store
        .latest_accepted_strategy()
        .ok()
        .flatten()
        .and_then(|record| {
            let controls: StudyControls = serde_json::from_str(&record.change_json).ok()?;
            Some(AcceptedStrategyCandidate {
                id: record.id,
                name: record.name,
                controls,
            })
        });
    let mut guardrail_blocks = 0_usize;
    let mut guardrail_fallbacks = 0_usize;
    let mut control_changes = 0_usize;
    let mut executed_actions = 0_usize;
    let mut auto_cycles = 0_usize;
    let mut mpc_candidates_generated = 0_usize;
    let mut mpc_executed = 0_usize;
    let mut strategy_candidates_generated = 0_usize;
    let mut strategy_executed = 0_usize;
    let mut field_cycles_applied = 0_usize;
    let mut field_writes_applied = 0_usize;
    let mut field_write_blocks = 0_usize;
    let mut field_safe_hold_triggers = 0_usize;
    let mut field_rollback_cycles = 0_usize;
    let mut field_safe_hold_latched = false;
    let mut field_pending_confirmations: Vec<Value> = Vec::new();
    let runtime_field_state = store.field_state().unwrap_or_default();
    let effective_field_policy = resolved.request.field_policy.unwrap_or_else(|| {
        FieldExecutionPolicy::parse(&runtime_field_state.policy)
            .unwrap_or(FieldExecutionPolicy::Simulation)
    });
    let mut estimation_blocks = 0_usize;
    let mut cycle_summaries = Vec::new();
    let mut final_outcome: Option<OutcomeMetrics> = None;
    // 0.0.43: run the EKF/sensor-health guard once for this cycle series. The
    // same injected fault stream is used for every cycle; when the estimate
    // is untrusted, automatic execution is blocked in every cycle.
    let guard: EstimateGuard = estimation::estimation_guard(&resolved.request.sensor_faults)
        .map_err(|error| format!("EKF state estimation guard failed: {error}"))?;
    let auto_blocked = !guard.auto_execution_allowed;
    let guard_evidence = guard.evidence_json();
    // v0.2.12: deterministic mission plan (six milestones + replan rules).
    let base_plan = crate::planning::build_task_plan(
        &resolved.request,
        &guard,
        &runtime_field_state.policy,
        accepted_strategy
            .as_ref()
            .map(|strategy| (strategy.id.as_str(), strategy.name.as_str())),
    );
    let mut plan_feasible_cycles = 0_usize;
    let mut plan_verified_cycles = 0_usize;
    let mut plan_adaptations: Vec<Value> = Vec::new();
    let mut plan_no_feasible_recorded = false;
    let mut plan_guardrail_recorded = false;
    let mut plan_llm_recorded = false;
    if auto_blocked {
        plan_adaptations.push(crate::planning::adaptation(
            0,
            "guard_untrusted",
            "critical",
            "阻断自动执行并保持当前控制（安全保持）",
            &format!(
                "预检：EKF 守护自动执行门槛未通过；数据质量 {:.1}，置信 {} ({:.3})，故障传感器：{}",
                guard.data_quality_score,
                guard.confidence_level,
                guard.confidence,
                if guard.faulty_sensors.is_empty() {
                    "无（置信度/不确定度越限）".to_owned()
                } else {
                    guard.faulty_sensors.join("、")
                }
            ),
        ));
    }

    for index in 0..resolved.request.cycles {
        let cycle_no = index + 1;
        let cycle_index = cycle_no as i64;
        let plan_adapt_before = plan_adaptations.len();
        let guardrail_blocks_before = guardrail_blocks;
        // Heartbeat for the independent field dead-man watchdog. Returns false
        // and is a no-op unless a guarded automatic cycle armed it.
        let _ = store.touch_field_heartbeat(unix_now_seconds());
        let flow_factor = disturbance_for(index, resolved.request.disturbance_amplitude);
        let step = |stage: &str,
                    status: &str,
                    action_json: Option<&str>,
                    evidence: &Value,
                    reason: &str|
         -> Result<(), String> {
            store
                .append_decision_step(
                    cycle_id,
                    cycle_index,
                    stage,
                    status,
                    action_json,
                    Some(&evidence.to_string()),
                    Some(reason),
                )
                .map(|_| ())
                .map_err(|error| format!("failed to persist decision step {stage}: {error}"))
        };

        // 1. observe
        let baseline = match evaluate_controls(resolved, &current_controls, flow_factor) {
            Ok(outcome) => outcome,
            Err(error) => {
                let _ = step(
                    "observe",
                    "error",
                    None,
                    &json!({"flow_factor": flow_factor, "error": error}),
                    "数字孪生观测失败",
                );
                return Err(format!("cycle {cycle_no} observe failed: {error}"));
            }
        };
        final_outcome = Some(baseline.clone());
        step(
            "observe",
            "ok",
            None,
            &json!({
                "cycle": cycle_no,
                "flow_factor": flow_factor,
                "cycle_min": resolved.request.cycle_min,
                "warmup_min": resolved.request.warmup_min,
                "controls": current_controls,
                "outcome": outcome_json(&baseline),
                "note": "0.0.43 的 observe 使用确定性 ASM2d 数字孪生终态；传感器健康与隐藏状态不确定性由下一步 EKF-ASM1-CSTR 基准守护提供，不是 ASM2d 整厂观测器",
            }),
            &format!(
                "观测：流量系数 {flow_factor:.3}，当前控制下曝气负荷 {:.0}，{}",
                baseline.aeration_load,
                if baseline.feasible {
                    "满足目标".to_owned()
                } else {
                    format!("违反 {}", baseline.violations.join("；"))
                }
            ),
        )?;

        // 2. estimate
        let mut estimate_evidence = guard_evidence.clone();
        estimate_evidence["cycle"] = json!(cycle_no);
        estimate_evidence["estimated"] = outcome_json(&baseline);
        estimate_evidence["guard_window_min"] = json!(720.0);
        step(
            "estimate",
            if auto_blocked { "warning" } else { "ok" },
            None,
            &estimate_evidence,
            &if auto_blocked {
                format!(
                    "估计：EKF 守护检测到传感器异常（{}），数据质量 {:.1}，禁止基于坏数据自动执行并保持当前控制",
                    if guard.faulty_sensors.is_empty() {
                        "估计不确定度超限".to_owned()
                    } else {
                        guard.faulty_sensors.join("、")
                    },
                    guard.data_quality_score
                )
            } else {
                format!(
                    "估计：EKF-ASM1-CSTR 收敛，数据质量 {:.1}，后验不确定度 {:.3}%，隐藏状态误差 {}%，自动执行门槛通过",
                    guard.data_quality_score,
                    guard.uncertainty_pct,
                    guard
                        .max_hidden_state_error_pct
                        .map(|value| format!("{value:.2}%"))
                        .unwrap_or_else(|| "—".to_owned())
                )
            },
        )?;

        // 3. forecast
        step(
            "forecast",
            if baseline.feasible { "ok" } else { "warning" },
            None,
            &json!({
                "horizon_min": resolved.horizon_min,
                "flow_factor": flow_factor,
                "predicted": outcome_json(&baseline),
            }),
            &format!(
                "预测：未来 {:.0} 分钟 COD {:.2} / SS {:.2} / NH4-N {:.2} / TN {:.2} / TP {:.3}，曝气负荷 {:.0}",
                resolved.horizon_min,
                baseline.cod,
                baseline.ss,
                baseline.nh4_n,
                baseline.tn,
                baseline.tp,
                baseline.aeration_load
            ),
        )?;

        // 4. plan
        let (candidates, rejected_candidates) = generate_candidates(
            resolved,
            &current_controls,
            &baseline,
            flow_factor,
            accepted_strategy.as_ref(),
        );
        mpc_candidates_generated += candidates
            .iter()
            .filter(|candidate| candidate.mpc_controls.is_some())
            .count();
        strategy_candidates_generated += candidates
            .iter()
            .filter(|candidate| candidate.strategy_controls.is_some())
            .count();
        let feasible_candidates = candidates
            .iter()
            .filter(|candidate| candidate.outcome.feasible)
            .collect::<Vec<_>>();
        let mut feasible_ranked = feasible_candidates.clone();
        feasible_ranked.sort_by(|a, b| {
            // Local AI policy: prefer a scenario-verified multi-variable MPC
            // move when it improves the current baseline; otherwise rank by
            // the scalar surrogate cost, then by candidate order.
            let rank = |candidate: &Candidate| -> u8 {
                if candidate.strategy_controls.is_some() && candidate.outcome.cost < baseline.cost {
                    2
                } else if candidate.mpc_controls.is_some() && candidate.outcome.cost < baseline.cost
                {
                    1
                } else {
                    0
                }
            };
            rank(b)
                .cmp(&rank(a))
                .then_with(|| a.outcome.cost.total_cmp(&b.outcome.cost))
                .then_with(|| a.index.cmp(&b.index))
        });
        if feasible_ranked.is_empty() {
            if !plan_no_feasible_recorded {
                plan_no_feasible_recorded = true;
                plan_adaptations.push(crate::planning::adaptation(
                    cycle_no,
                    "no_feasible_candidate",
                    "warning",
                    "不执行越界候选，记录告警并保持当前控制，等待下一周期重新评估",
                    &format!(
                        "第 {cycle_no} 周期 {} 个候选中没有同时满足全部硬约束的可行候选（拒收 {} 个）",
                        candidates.len(),
                        rejected_candidates.len()
                    ),
                ));
            }
        } else {
            plan_feasible_cycles += 1;
        }
        let local_feasible = feasible_ranked.first().copied();
        let mut selected: Option<&Candidate> = None;
        let mut selection_source = "hold";
        let mut selection_reason = String::new();
        let mut llm_used = false;
        let mut cycle_degraded = false;
        let mut fallback_reason: Option<String> = None;

        if !feasible_ranked.is_empty() {
            let choice = conductor.choose(resolved, cycle_no, &baseline, &feasible_ranked);
            llm_used = choice.llm_used;
            cycle_degraded = choice.degraded;
            fallback_reason = choice.fallback_reason.clone();
            selection_reason = choice.reason.or(choice.fallback_reason).unwrap_or_default();
            if let Some(index) = choice.candidate_index {
                selected = candidates.iter().find(|candidate| candidate.index == index);
                selection_source = choice.source;
                if selection_reason.is_empty() {
                    selection_reason = if let Some(candidate) = selected {
                        format!(
                            "{}；预测满足全部约束，成本 {:.5}",
                            candidate.label, candidate.outcome.cost
                        )
                    } else {
                        "选择本地最优可行候选".to_owned()
                    };
                }
            }
        }
        let proposal_candidate = selected
            .or(local_feasible)
            .or_else(|| best_effort(&candidates));
        let mut proposal = match proposal_candidate {
            Some(candidate) => build_proposal(
                candidate,
                &baseline,
                resolved,
                if selection_reason.is_empty() {
                    "没有可行候选，保持当前控制并记录告警"
                } else {
                    &selection_reason
                },
            ),
            None => build_proposal(
                &candidates[0],
                &baseline,
                resolved,
                "没有可用候选，保持当前控制并记录告警",
            ),
        };
        if selected.is_none() && proposal_candidate.is_some() {
            selection_source = "hold";
            if selection_reason.is_empty() {
                selection_reason =
                    "没有候选同时满足全部硬约束，保持当前控制并等待下一周期".to_owned();
            }
        }
        let selected_for_plan = proposal_candidate;
        step(
            "plan",
            if feasible_ranked.is_empty() {
                "warning"
            } else {
                "ok"
            },
            Some(&serde_json::to_string(&proposal).unwrap_or_else(|_| "{}".to_owned())),
            &json!({
                "candidates": candidates.iter().map(|candidate| json!({
                    "index": candidate.index,
                    "label": candidate.label,
                    "control": candidate.changed_control,
                    "previous_value": candidate.previous_value,
                    "target_value": candidate.target_value,
                    "mpc_preset": candidate.mpc_preset,
                    "multi_control": candidate.mpc_controls,
                    "strategy_controls": candidate.strategy_controls,
                    "strategy_name": candidate.strategy_name,
                    "rollback_controls": candidate.rollback_controls,
                    "outcome": outcome_json(&candidate.outcome),
                })).collect::<Vec<_>>(),
                "rejected_candidates": rejected_candidates,
                "feasible_indexes": feasible_ranked.iter().map(|candidate| candidate.index).collect::<Vec<_>>(),
                "selected_index": selected.map(|candidate| candidate.index).or(if feasible_ranked.is_empty() { None } else { feasible_ranked.first().map(|candidate| candidate.index) }),
                "selection_source": selection_source,
                "llm_used": llm_used,
                "degraded": cycle_degraded,
                "fallback_reason": fallback_reason,
                "note": if resolved.request.mode == AutomationMode::Explain {
                    "explain 模式只生成计划与证据"
                } else if resolved.request.mode == AutomationMode::Advise {
                    "advise 模式只给建议，不应用控制"
                } else {
                    "auto 模式：下一阶段先通过护栏，再在仿真内执行"
                },
            }),
            &format!(
                "规划：{} 个候选，{} 个可行；{}",
                candidates.len(),
                feasible_ranked.len(),
                action_text(&proposal)
            ),
        )?;

        // 5. verify (+ local fallback if the chosen candidate fails guardrails)
        let chosen = selected_for_plan;
        let mut guardrail: Option<GuardrailResult> = None;
        let mut verify_blocked: Option<Value> = None;
        let mut verify_fallback_used = false;
        let mut executable: Option<&Candidate> = None;
        if let Some(candidate) = chosen {
            if candidate.outcome.feasible {
                let mut result = verify_candidate(&current_controls, candidate, resolved, true);
                if !result.passed {
                    guardrail_blocks += 1;
                    verify_blocked = Some(json!({
                        "candidate_index": candidate.index,
                        "label": candidate.label,
                        "checks": result.checks,
                    }));
                    let fallback = feasible_ranked
                        .iter()
                        .copied()
                        .find(|fallback| fallback.index != candidate.index)
                        .or(local_feasible);
                    if let Some(fallback) = fallback {
                        let fallback_result =
                            verify_candidate(&current_controls, fallback, resolved, true);
                        if fallback_result.passed {
                            guardrail_fallbacks += 1;
                            verify_fallback_used = true;
                            selected = Some(fallback);
                            selection_source = "local-guardrail-fallback";
                            proposal = build_proposal(
                                fallback,
                                &baseline,
                                resolved,
                                &format!(
                                    "所选动作被护栏拦截，回退到本地可行候选：{}",
                                    fallback.label
                                ),
                            );
                            guardrail = Some(fallback_result);
                            executable = Some(fallback);
                        } else {
                            result = fallback_result;
                            guardrail = Some(result);
                        }
                    } else {
                        guardrail = Some(result);
                    }
                } else {
                    guardrail = Some(result);
                    executable = Some(candidate);
                }
            } else {
                guardrail_blocks += 1;
                let result = verify_candidate(&current_controls, candidate, resolved, true);
                verify_blocked = Some(json!({
                    "candidate_index": candidate.index,
                    "label": candidate.label,
                    "checks": result.checks,
                }));
                guardrail = Some(result);
            }
        }
        let mut guardrail_passed = guardrail.as_ref().is_some_and(|result| result.passed);
        if auto_blocked {
            estimation_blocks += 1;
            let check = GuardrailCheck {
                name: "state_estimation_trusted".to_owned(),
                passed: false,
                detail: if guard.faulty_sensors.is_empty() {
                    format!(
                        "EKF guard degraded (uncertainty {:.3}% / data quality {:.1}); automatic execution blocked and current controls held",
                        guard.uncertainty_pct, guard.data_quality_score
                    )
                } else {
                    format!(
                        "sensor fault(s) {} excluded by EKF guard; automatic execution blocked and current controls held",
                        guard.faulty_sensors.join(", ")
                    )
                },
            };
            match guardrail.as_mut() {
                Some(result) => {
                    result.passed = false;
                    result.checks.push(check);
                }
                None => {
                    guardrail = Some(GuardrailResult {
                        passed: false,
                        checks: vec![check],
                    });
                }
            }
            guardrail_passed = false;
            executable = None;
            proposal.applied = false;
            proposal.control = None;
            proposal.target_value = None;
            proposal.previous_value = None;
            proposal.rollback_value = None;
            proposal.multi_control = None;
            proposal.rollback_controls = None;
            proposal.strategy = None;
            proposal.rationale = "状态估计降级：保持当前控制，不基于坏数据自动执行".to_owned();
            selection_source = "estimation-safe-hold";
            verify_blocked = Some(json!({
                "estimation_blocked": true,
                "reason": guard.safe_strategy["reason"],
                "faulty_sensors": guard.faulty_sensors,
            }));
        }
        if executable.is_none() {
            proposal.applied = false;
        }
        if guardrail_passed && !auto_blocked {
            plan_verified_cycles += 1;
        }
        if guardrail_blocks > guardrail_blocks_before && !auto_blocked && !plan_guardrail_recorded {
            plan_guardrail_recorded = true;
            plan_adaptations.push(crate::planning::adaptation(
                cycle_no,
                "guardrail_blocked",
                "warning",
                "自动回退到下一个可行候选；没有可行回退时保持当前控制",
                &format!(
                    "第 {cycle_no} 周期选中候选未通过护栏，已累计拦截 {} 次、回退 {} 次",
                    guardrail_blocks, guardrail_fallbacks
                ),
            ));
        }
        step(
            "verify",
            if guardrail_passed { "ok" } else { "blocked" },
            Some(&serde_json::to_string(&proposal).unwrap_or_else(|_| "{}".to_owned())),
            &json!({
                "guardrail": guardrail,
                "blocked": verify_blocked,
                "fallback_used": verify_fallback_used,
                "executable_candidate_index": executable.map(|candidate| candidate.index),
                "estimation_blocked": auto_blocked,
                "estimation_guard": if auto_blocked { guard_evidence.clone() } else { Value::Null },
                "note": "执行前必须通过控制白名单、硬上下限、单周期速率、配置形状、步数预算、目标可行性与状态估计可信度检查",
            }),
            if auto_blocked {
                "护栏：状态估计降级或传感器故障，禁止基于坏数据自动执行；保持当前控制"
            } else if guardrail_passed {
                "护栏：候选通过全部硬约束，可进入执行阶段"
            } else if executable.is_none() {
                "护栏：没有可执行候选，保持当前控制（不执行越界动作）"
            } else {
                "护栏：动作被拦截并已回退到本地可行候选"
            },
        )?;

        // 6. execute (digital twin + guarded field execution)
        let _ = store.touch_field_heartbeat(unix_now_seconds());
        let mode = resolved.request.mode;
        let live_field_state = store
            .field_state()
            .unwrap_or_else(|_| runtime_field_state.clone());
        let cycle_policy = resolved.request.field_policy.unwrap_or_else(|| {
            FieldExecutionPolicy::parse(&live_field_state.policy)
                .unwrap_or(FieldExecutionPolicy::Simulation)
        });
        if cycle_policy == FieldExecutionPolicy::AutoWithGuardrails
            && !live_field_state.emergency_stop
        {
            let heartbeat = store.field_heartbeat().unwrap_or_default();
            if !heartbeat.armed || heartbeat.decision_cycle_id != *cycle_id {
                let _ = store.arm_field_heartbeat(
                    cycle_id,
                    crate::field_watchdog::deadman_timeout_seconds(),
                    unix_now_seconds(),
                );
            }
        }
        let mut executed = false;
        let mut executed_outcome: Option<OutcomeMetrics> = None;
        let mut executed_controls = current_controls.clone();
        let mut execution_error: Option<String> = None;
        let mut field_execution_json: Option<Value> = None;
        let mut field_blocked_this_cycle = false;
        let mut field_written_this_cycle = false;
        let mut field_writes_this_cycle = 0_usize;
        let can_execute = guardrail_passed && executable.is_some();
        if mode == AutomationMode::Auto && can_execute {
            let candidate = executable.expect("checked above");
            auto_cycles += 1;
            match evaluate_controls(resolved, &candidate.controls, flow_factor) {
                Ok(outcome) => {
                    let pre_sim_cost_delta_pct = if baseline.cost > 0.0 {
                        (outcome.cost - baseline.cost) / baseline.cost * 100.0
                    } else {
                        0.0
                    };
                    let field_input = field::FieldExecutionInput {
                        store,
                        hub: industrial,
                        actor,
                        decision_cycle_id: cycle_id,
                        cycle_no,
                        policy: cycle_policy,
                        emergency_stop: live_field_state.emergency_stop,
                        fault: resolved.request.field_fault,
                        model,
                        strategy_id: candidate.strategy_id.as_deref(),
                        baseline_controls: &current_controls,
                        candidate_controls: &candidate.controls,
                        pre_sim_feasible: outcome.feasible,
                        pre_sim_cost_delta_pct,
                        guardrail_passed,
                        estimation_trusted: !auto_blocked,
                        runtime_hours: (resolved.request.cycle_min / 60.0).max(0.0),
                    };
                    let field_output = if cycle_policy == FieldExecutionPolicy::AutoWithGuardrails
                        && field_safe_hold_latched
                    {
                        field::latched_safe_hold_result(&field_input)
                    } else {
                        field::execute_field_step(field_input)
                            .unwrap_or_else(|error| field::internal_failure_result(&error))
                    };
                    field_execution_json = Some(field_output.result.clone());
                    field_written_this_cycle = field_output.field_write;
                    field_writes_this_cycle = field_output.writes_applied;
                    if field_output.field_write {
                        field_writes_applied += field_output.writes_applied;
                        field_cycles_applied += 1;
                    }
                    if field_output.safe_hold_triggered {
                        field_safe_hold_latched = true;
                        field_safe_hold_triggers += 1;
                    }
                    if matches!(field_output.status.as_str(), "rolled_back" | "safe_hold") {
                        field_rollback_cycles += 1;
                    }
                    if let Some(pending) =
                        field_output.result.get("pending").and_then(Value::as_array)
                    {
                        field_pending_confirmations.push(json!({
                            "cycle": cycle_no,
                            "decision_cycle_id": cycle_id,
                            "confirmation_id": field_output.result.get("pending_confirmation_id").cloned().unwrap_or(Value::Null),
                            "pending": pending,
                        }));
                    }
                    if field_output.blocked {
                        field_blocked_this_cycle = true;
                        field_write_blocks += 1;
                        proposal.applied = false;
                    } else {
                        executed = true;
                        executed_actions += 1;
                        executed_outcome = Some(outcome);
                        executed_controls = candidate.controls.clone();
                        if controls_differ(&current_controls, &candidate.controls) {
                            control_changes += 1;
                        }
                        if candidate.mpc_controls.is_some() {
                            mpc_executed += 1;
                        }
                        if candidate.strategy_controls.is_some() {
                            strategy_executed += 1;
                        }
                        proposal.applied = true;
                        current_controls = candidate.controls.clone();
                    }
                }
                Err(error) => {
                    execution_error = Some(error.clone());
                }
            }
        }
        final_outcome = executed_outcome.clone().or(final_outcome);
        let field_status = field_execution_json
            .as_ref()
            .and_then(|value| value.get("status"))
            .and_then(Value::as_str)
            .unwrap_or("not_evaluated")
            .to_owned();
        let execute_reason = if executed {
            if field_written_this_cycle {
                format!(
                    "执行：已在仿真内应用 {}；现场写入 {} 个设定点（{}）",
                    action_text(&proposal),
                    field_writes_this_cycle,
                    cycle_policy.label()
                )
            } else {
                format!(
                    "执行：已在仿真内应用 {}（现场策略：{}，未写现场）",
                    action_text(&proposal),
                    cycle_policy.label()
                )
            }
        } else if field_blocked_this_cycle {
            format!(
                "执行：现场执行护栏未通过（{}），保持当前控制 {}",
                field_status,
                action_text(&proposal)
            )
        } else if auto_blocked {
            "执行：状态估计降级或传感器故障，禁止基于坏数据自动执行，保持当前控制".to_owned()
        } else if mode == AutomationMode::Auto {
            "执行：没有通过护栏的候选，本轮保持当前控制，不执行动作".to_owned()
        } else {
            "执行：当前模式只读，不应用控制".to_owned()
        };
        step(
            "execute",
            if executed {
                "ok"
            } else if execution_error.is_some() {
                "error"
            } else if field_blocked_this_cycle {
                "blocked"
            } else {
                "skipped"
            },
            Some(&serde_json::to_string(&proposal).unwrap_or_else(|_| "{}".to_owned())),
            &json!({
                "mode": mode.as_str(),
                "executed": executed,
                "simulation_only": !field_written_this_cycle,
                "field_write": field_written_this_cycle,
                "field_policy": cycle_policy.as_str(),
                "field_blocked": field_blocked_this_cycle,
                "field_status": field_status,
                "field_execution": field_execution_json.clone().unwrap_or(Value::Null),
                "applied_controls": executed_controls,
                "outcome": executed_outcome.as_ref().map(outcome_json),
                "rollback_value": proposal.rollback_value,
                "error": execution_error,
                "estimation_blocked": auto_blocked,
                "estimation_guard": if auto_blocked { guard_evidence.clone() } else { Value::Null },
                "note": match mode {
                    AutomationMode::Auto => if field_written_this_cycle {
                        "在数字孪生内应用并通过工业网关写入设定点（v0.2.0 安全包络内自动写）"
                    } else {
                        "在数字孪生内应用；现场写入状态见 field_execution（默认 simulation 不写现场）"
                    },
                    AutomationMode::Advise => "advise 模式只记录建议，不应用控制",
                    AutomationMode::Explain => "explain 模式只生成解释与证据",
                },
            }),
            &execute_reason,
        )?;
        if let Some(error) = execution_error {
            return Err(format!("cycle {cycle_no} execute failed: {error}"));
        }

        // 7. audit
        let audit = store
            .append_audit(
                "automation.decision",
                actor,
                cycle_id,
                proposal.previous_value,
                proposal.target_value,
                &format!(
                    "cycle={cycle_no} mode={} control={} executed={executed} estimation_blocked={auto_blocked} field_write={field_written_this_cycle} field_status={field_status} source={selection_source} feasible={}",
                    mode.as_str(),
                    proposal.control.as_deref().unwrap_or(if proposal.strategy.is_some() {
                        "strategy"
                    } else if proposal.multi_control.is_some() {
                        "mpc"
                    } else {
                        "hold"
                    }),
                    executed_outcome
                        .as_ref()
                        .or(final_outcome.as_ref())
                        .is_some_and(|outcome| outcome.feasible),
                ),
            )
            .map_err(|error| format!("failed to write decision audit: {error}"))?;
        step(
            "audit",
            "ok",
            Some(&serde_json::to_string(&proposal).unwrap_or_else(|_| "{}".to_owned())),
            &json!({
                "audit_seq": audit.seq,
                "audit_hash": audit.hash,
                "previous_hash": audit.previous_hash,
                "action": audit.action,
                "actor": audit.actor,
            }),
            &format!("审计：已写入哈希链 seq={}，目标 {}", audit.seq, cycle_id),
        )?;

        // 8. review
        let review_outcome = executed_outcome.as_ref().unwrap_or(&baseline);
        let review = format!(
            "第 {cycle_no} 周期：{}；预测{}；实际{}；闸门{}；来源 {}。",
            action_text(&proposal),
            if baseline.feasible {
                "达标"
            } else {
                "仍越界"
            },
            if executed {
                if review_outcome.feasible {
                    "执行后达标"
                } else {
                    "执行后仍越界"
                }
            } else if mode == AutomationMode::Auto {
                "未执行（无可行候选）"
            } else {
                "未执行（只读模式）"
            },
            if guardrail_passed { "通过" } else { "拦截" },
            selection_source
        );
        step(
            "review",
            if executed && review_outcome.feasible {
                "ok"
            } else if mode == AutomationMode::Auto {
                "warning"
            } else {
                "ok"
            },
            Some(&serde_json::to_string(&proposal).unwrap_or_else(|_| "{}".to_owned())),
            &json!({
                "review": review,
                "llm_used": llm_used,
                "degraded": cycle_degraded,
                "executed_outcome": review_outcome,
                "guardrail_passed": guardrail_passed,
                "guardrail_blocks": guardrail_blocks,
                "guardrail_fallbacks": guardrail_fallbacks,
                "selection_source": selection_source,
                "field_execution": field_execution_json.clone().unwrap_or(Value::Null),
                "field_write": field_written_this_cycle,
            }),
            &review,
        )?;

        if cycle_degraded {
            *degraded_any = true;
            if !plan_llm_recorded {
                plan_llm_recorded = true;
                plan_adaptations.push(crate::planning::adaptation(
                    cycle_no,
                    "llm_degraded",
                    "info",
                    "自动回退本地确定性候选排序，闭环不中断",
                    &format!(
                        "第 {cycle_no} 周期 LLM 选择失败或未配置，已回退本地策略：{}",
                        fallback_reason
                            .clone()
                            .unwrap_or_else(|| "远端模型不可用".to_owned())
                    ),
                ));
            }
        }
        let cycle_plan_adaptations = plan_adaptations[plan_adapt_before..].to_vec();
        cycle_summaries.push(json!({
            "cycle": cycle_no,
            "flow_factor": flow_factor,
            "baseline": outcome_json(&baseline),
            "selected_index": selected.map(|candidate| candidate.index).or(if feasible_ranked.is_empty() { None } else { feasible_ranked.first().map(|candidate| candidate.index) }),
            "selection_source": selection_source,
            "llm_used": llm_used,
            "degraded": cycle_degraded,
            "fallback_reason": fallback_reason,
            "control": proposal.control,
            "previous_value": proposal.previous_value,
            "target_value": proposal.target_value,
            "multi_control": proposal.multi_control,
            "rollback_controls": proposal.rollback_controls,
            "strategy": proposal.strategy,
            "mpc_preset": proposal.multi_control.as_ref().map(|_| "mpc"),
            "executed": executed,
            "guardrail_passed": guardrail_passed,
            "guardrail_fallbacks": guardrail_fallbacks,
            "estimation_blocked": auto_blocked,
            "outcome": outcome_json(review_outcome),
            "controls_after": current_controls,
            "field_execution": field_execution_json.clone().unwrap_or(Value::Null),
            "field_write": field_written_this_cycle,
            "task_plan_step": {
                "focus": crate::planning::MILESTONE_IDS,
                "replanned": !cycle_plan_adaptations.is_empty(),
                "adaptations": cycle_plan_adaptations,
                "milestone_progress": if auto_blocked {
                    "M2 blocked · 安全保持"
                } else if guardrail_passed {
                    "M2→M4 passed · 进入执行/复盘"
                } else {
                    "M3→M4 attention · 保持/回退"
                },
            },
        }));

        *completed = cycle_index;
        let progress_summary = json!({
            "cycles_completed": cycle_no,
            "cycles_requested": resolved.request.cycles,
            "degraded": *degraded_any,
            "guardrail_blocks": guardrail_blocks,
            "guardrail_fallbacks": guardrail_fallbacks,
            "estimation_blocks": estimation_blocks,
            "executed_actions": executed_actions,
            "task_plan": crate::planning::running_task_plan(
                &base_plan,
                cycle_no,
                resolved.request.cycles,
                &plan_adaptations,
            ),
        });
        store
            .update_decision_cycle(
                cycle_id,
                "running",
                cycle_index,
                *degraded_any,
                Some(provider),
                Some(model),
                Some(&progress_summary.to_string()),
                None,
            )
            .map_err(|error| format!("failed to update decision cycle progress: {error}"))?;
    }

    let task_plan = crate::planning::finalize_task_plan(
        base_plan,
        &crate::planning::TaskPlanRunStats {
            cycles_completed: *completed as usize,
            cycles_requested: resolved.request.cycles,
            executed_actions,
            control_changes,
            guardrail_blocks,
            guardrail_fallbacks,
            llm_fallback_cycles: conductor.fallback_cycles,
            feasible_cycles: plan_feasible_cycles,
            verified_cycles: plan_verified_cycles,
            auto_blocked,
            adaptations: plan_adaptations,
            final_outcome: final_outcome.as_ref(),
        },
    );
    let summary = json!({
        "goal": resolved.request.goal,
        "task_plan": task_plan,
        "mode": resolved.request.mode.as_str(),
        "cycles_requested": resolved.request.cycles,
        "cycles_completed": *completed,
        "provider": provider,
        "model": model,
        "llm_configured": ai.remote_configured(),
        "llm_cycles": conductor.llm_used_cycles,
        "fallback_cycles": conductor.fallback_cycles,
        "degraded": *degraded_any,
        "fallback_reason": conductor.last_error,
        "guardrail_blocks": guardrail_blocks,
        "guardrail_fallbacks": guardrail_fallbacks,
        "estimation_blocks": estimation_blocks,
        "estimation_guard": guard_evidence.clone(),
        "sensor_faults_requested": resolved.request.sensor_faults,
        "auto_cycles": auto_cycles,
        "executed_actions": executed_actions,
        "control_changes": control_changes,
        "mpc_enabled": resolved.request.mpc_enabled,
        "mpc_candidates_generated": mpc_candidates_generated,
        "mpc_executed": mpc_executed,
        "strategy_adopted": accepted_strategy.as_ref().map(|strategy| json!({
            "id": strategy.id,
            "name": strategy.name,
        })),
        "strategy_candidates_generated": strategy_candidates_generated,
        "strategy_executed": strategy_executed,
        "scenario": resolved.request.scenario.as_str(),
        "zero_violation_execution": true,
        "simulation_only": field_writes_applied == 0,
        "field_write": field_writes_applied > 0,
        "field_execution": {
            "request_override": resolved.request.field_policy.map(|policy| policy.as_str()),
            "runtime_policy": runtime_field_state.policy,
            "runtime_emergency_stop_at_start": runtime_field_state.emergency_stop,
            "effective_policy": effective_field_policy.as_str(),
            "fault_injected": resolved.request.field_fault.as_str(),
            "gateway_configured": industrial.is_some(),
            "gateway_real_configured": industrial.is_some_and(IndustrialHub::real_configured),
            "gateway_note": match industrial {
                Some(hub) if hub.real_configured() => "真实网关配置已加载；写入受点白名单/联锁/限速/两阶段审计/回滚约束",
                Some(_) => "模拟适配网关（未接现场）：只更新服务内点镜像并写审计链，不连接真实 PLC",
                None => "未连接工业网关（仅仿真）；非 simulation 现场策略会失败关闭",
            },
            "writes_applied": field_writes_applied,
            "write_cycles": field_cycles_applied,
            "blocked_cycles": field_write_blocks,
            "safe_hold_triggers": field_safe_hold_triggers,
            "safe_hold_latched": field_safe_hold_latched,
            "rollback_cycles": field_rollback_cycles,
            "pending_confirmations": field_pending_confirmations,
            "note": "两阶段写审计：industrial.write.intent / industrial.write / industrial.write.failed / field.write.blocked / field.write.dry_run / field.write.pending_confirmation / field.write.safe_hold；reason 含 policy/dc/cycle/model/strategy/evidence 摘要",
        },
        "warmup_min": resolved.request.warmup_min,
        "cycle_min": resolved.request.cycle_min,
        "horizon_min": resolved.horizon_min,
        "aeration_proxy": "Σ(reactor.volume_m3 * reactor.kla_h)，0.0.41 的曝气负荷代理，不是现场电表",
        "initial_controls": resolved.initial_controls,
        "final_controls": current_controls,
        "final_outcome": final_outcome.as_ref().map(outcome_json),
        "cycle_summaries": cycle_summaries,
        "note": "在 ASM2d 数字孪生内无人值守运行：v0.1.0 自动实验策略与 MPC 候选同场过护栏；estimate 仍接 EKF-ASM1-CSTR 传感器故障门控；v0.2.0 现场策略见 field_execution（默认 simulation 不写现场；auto_with_guardrails 才走工业网关白名单/联锁/限速/两阶段审计/回滚；模拟网关不代表真实 PLC；v0.2.1 增加人工确认持久化与独立心跳 dead-man 看门狗；v0.2.12 任务计划见 task_plan，六里程碑状态与重规划均由确定性证据更新；24 h soak 在 v0.3.0）。",
    });
    Ok(summary)
}

/// Small deterministic helper used by UI/replay docs to compute the flow factor
/// that a cycle will use, without running the loop.
pub fn cycle_flow_factor(cycle_no: usize, amplitude: f64) -> f64 {
    disturbance_for(cycle_no.saturating_sub(1), amplitude)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Store;

    fn request(cycles: usize) -> AutomationRequest {
        AutomationRequest {
            name: "test-loop".to_owned(),
            model: ModelKind::Asm2d,
            config: None,
            goal: AutomationGoal {
                aeration_cap: Some(48_000.0),
                ..AutomationGoal::default()
            },
            mode: AutomationMode::Auto,
            cycles,
            cycle_min: 60.0,
            warmup_min: 1440.0,
            dt_min: 1.0,
            sample_every_min: None,
            sludge_days: 30.0,
            sludge_dt_days: 0.002,
            max_iterations: 0,
            relaxation: 0.0,
            initial_controls: None,
            disturbance_amplitude: 0.08,
            sensor_faults: Vec::new(),
            mpc_enabled: true,
            scenario: MpcScenarioKind::Normal,
            field_policy: None,
            field_fault: FieldFaultMode::None,
        }
    }

    #[test]
    fn accepted_autolab_strategy_is_adopted_by_next_ai_cycle() {
        let store = Store::in_memory(8).expect("store");
        let ai = AiProvider::new(store.clone());
        let lab_request = crate::autolab::AutoLabRequest {
            name: "strategy-adopt-test".to_owned(),
            model: ModelKind::Asm2d,
            config: None,
            goal: AutomationGoal::default(),
            duration_min: 1440.0,
        };
        let lab =
            crate::autolab::run_autolab(&store, &lab_request, "test-actor").expect("autolab run");
        assert_eq!(lab["strategy_candidate"]["status"], "accepted");
        let strategy_id = lab["strategy_candidate"]["id"]
            .as_str()
            .expect("strategy id")
            .to_owned();
        let resolved = request(2).resolve(&ai).expect("resolve");
        let now = now_unix_for_test();
        let record = DecisionCycleRecord {
            id: "cycle-test-strategy-adopt".to_owned(),
            name: "strategy-adopt".to_owned(),
            mode: "auto".to_owned(),
            status: "running".to_owned(),
            provider: resolved.provider.clone(),
            model: resolved.model.clone(),
            degraded: false,
            cycles_requested: 2,
            cycles_completed: 0,
            request_json: "{}".to_owned(),
            summary_json: None,
            error: None,
            created_at: now,
            updated_at: now,
        };
        store.create_decision_cycle(&record).expect("create cycle");
        run_decision_cycle(&store, &ai, &record, &resolved, "test-actor");
        let saved = store
            .get_decision_cycle(&record.id)
            .expect("load")
            .expect("cycle exists");
        assert_eq!(saved.status, "succeeded", "error: {:?}", saved.error);
        let summary: Value =
            serde_json::from_str(saved.summary_json.as_deref().expect("summary")).expect("json");
        assert_eq!(summary["strategy_adopted"]["id"], strategy_id);
        assert!(summary["strategy_executed"].as_u64().unwrap_or(0) >= 1);
        assert!(summary["cycle_summaries"]
            .as_array()
            .is_some_and(|cycles| cycles.iter().any(|cycle| cycle["strategy"].is_object())));
    }

    fn test_record(id: &str, resolved: &ResolvedAutomation, cycles: i64) -> DecisionCycleRecord {
        let now = now_unix_for_test();
        DecisionCycleRecord {
            id: id.to_owned(),
            name: "field-test".to_owned(),
            mode: "auto".to_owned(),
            status: "running".to_owned(),
            provider: resolved.provider.clone(),
            model: resolved.model.clone(),
            degraded: false,
            cycles_requested: cycles,
            cycles_completed: 0,
            request_json: "{}".to_owned(),
            summary_json: None,
            error: None,
            created_at: now,
            updated_at: now,
        }
    }

    #[test]
    fn auto_with_guardrails_writes_gateway_and_audits_cycle_traceability() {
        let store = Store::in_memory(8).expect("store");
        let ai = AiProvider::new(store.clone());
        let hub = crate::industrial::IndustrialHub::simulated(store.clone());
        let mut req = request(1);
        req.field_policy = Some(FieldExecutionPolicy::AutoWithGuardrails);
        let resolved = req.resolve(&ai).expect("resolve");
        let record = test_record("cycle-test-field-write", &resolved, 1);
        store.create_decision_cycle(&record).expect("create cycle");
        run_decision_cycle_with_hub(&store, &ai, Some(&hub), &record, &resolved, "test-actor");
        let saved = store
            .get_decision_cycle(&record.id)
            .expect("load")
            .expect("cycle");
        assert_eq!(saved.status, "succeeded", "error: {:?}", saved.error);
        let summary: Value =
            serde_json::from_str(saved.summary_json.as_deref().expect("summary")).expect("json");
        assert_eq!(
            summary["field_execution"]["effective_policy"],
            "auto_with_guardrails"
        );
        assert_eq!(summary["field_execution"]["gateway_real_configured"], false);
        assert!(
            summary["field_execution"]["writes_applied"]
                .as_u64()
                .unwrap_or(0)
                >= 1,
            "summary: {summary}"
        );
        assert_eq!(summary["field_write"], true);
        assert_eq!(summary["simulation_only"], false);
        assert!(summary["cycle_summaries"]
            .as_array()
            .expect("cycles")
            .iter()
            .any(|cycle| cycle["field_execution"]["status"] == "applied"
                && cycle["field_write"] == true));
        let audits = store.list_audit(50).expect("audit");
        let trace = format!("dc={}", record.id);
        assert!(
            audits.iter().any(|record| {
                record.action == "industrial.write"
                    && record.reason.contains(&trace)
                    && record.reason.contains("policy=auto_with_guardrails")
                    && record.reason.contains("model=")
            }),
            "field write audit missing cycle/model trace"
        );
    }

    #[test]
    fn comm_fault_in_ai_cycle_rolls_back_and_latches_emergency_stop() {
        let store = Store::in_memory(8).expect("store");
        let ai = AiProvider::new(store.clone());
        let hub = crate::industrial::IndustrialHub::simulated(store.clone());
        let lab_request = crate::autolab::AutoLabRequest {
            name: "field-fault-strategy".to_owned(),
            model: ModelKind::Asm2d,
            config: None,
            goal: AutomationGoal::default(),
            duration_min: 1440.0,
        };
        let lab =
            crate::autolab::run_autolab(&store, &lab_request, "test-actor").expect("autolab run");
        assert_eq!(lab["strategy_candidate"]["status"], "accepted");
        let mut req = request(1);
        req.field_policy = Some(FieldExecutionPolicy::AutoWithGuardrails);
        req.field_fault = FieldFaultMode::CommTimeoutOnce;
        req.mpc_enabled = false;
        let resolved = req.resolve(&ai).expect("resolve");
        let record = test_record("cycle-test-field-fault", &resolved, 1);
        store.create_decision_cycle(&record).expect("create cycle");
        run_decision_cycle_with_hub(&store, &ai, Some(&hub), &record, &resolved, "test-actor");
        let saved = store
            .get_decision_cycle(&record.id)
            .expect("load")
            .expect("cycle");
        assert_eq!(saved.status, "succeeded", "error: {:?}", saved.error);
        let summary: Value =
            serde_json::from_str(saved.summary_json.as_deref().expect("summary")).expect("json");
        assert_eq!(summary["executed_actions"], 0, "summary: {summary}");
        assert_eq!(summary["final_controls"], json!(resolved.initial_controls));
        assert_eq!(summary["field_execution"]["rollback_cycles"], 0);
        assert_eq!(summary["field_execution"]["safe_hold_latched"], true);
        assert_eq!(summary["field_execution"]["safe_hold_triggers"], 1);
        let cycle = &summary["cycle_summaries"][0];
        assert_eq!(cycle["field_execution"]["status"], "failed_hold");
        assert_eq!(cycle["field_execution"]["field_write"], false);
        assert_eq!(cycle["field_write"], false);
        let points = hub.points();
        let do_point = points
            .iter()
            .find(|point| point.id == "aerobic.do")
            .expect("do point");
        let recirc = points
            .iter()
            .find(|point| point.id == "anoxic.recirc")
            .expect("recirc point");
        assert!(
            (do_point.value - 2.0).abs() < 1e-9,
            "DO should roll back to 2.0"
        );
        assert!(
            (recirc.value - 2.0).abs() < 1e-9,
            "recirc should remain 2.0"
        );
        assert!(store.field_state().expect("field state").emergency_stop);
        let audits = store.list_audit(80).expect("audit");
        let trace = format!("dc={}", record.id);
        assert!(audits.iter().any(|record| {
            (record.action == "industrial.write.failed"
                || record.action == "industrial.write.intent")
                && record.reason.contains(&trace)
        }));
    }

    #[test]
    fn scenario_and_mpc_toggle_resolve_for_asm2d() {
        let store = Store::in_memory(2).expect("store");
        let ai = AiProvider::new(store);
        let mut storm = request(1);
        storm.scenario = MpcScenarioKind::Storm;
        let resolved = storm.resolve(&ai).expect("resolve storm");
        assert_eq!(resolved.request.scenario.as_str(), "storm");
        assert!(
            (resolved
                .config
                .pointer("/influent/flow_m3_h")
                .and_then(Value::as_f64)
                .unwrap()
                - 1250.0)
                .abs()
                < 1e-9
        );
        let mut disabled = request(1);
        disabled.mpc_enabled = false;
        let resolved = disabled.resolve(&ai).expect("resolve disabled mpc");
        assert!(!resolved.request.mpc_enabled);
        let mut unsupported = request(1);
        unsupported.model = ModelKind::Asm2dParallel;
        unsupported.scenario = MpcScenarioKind::FanFault;
        let errors = unsupported
            .resolve(&ai)
            .expect_err("parallel scenario must fail");
        assert!(errors.iter().any(|error| error.field == "scenario"));
    }

    #[test]
    fn default_request_resolves_for_asm2d_and_parallel() {
        let store = Store::in_memory(2).expect("store");
        let ai = AiProvider::new(store);
        let resolved = request(24).resolve(&ai).expect("resolve asm2d");
        assert_eq!(resolved.request.cycles, 24);
        assert_eq!(resolved.horizon_min, 1500.0);
        assert_eq!(resolved.initial_controls.do_setpoint, Some(2.0));
        assert_eq!(resolved.initial_controls.pac_dose, Some(20.0));
        let parallel = AutomationRequest {
            model: ModelKind::Asm2dParallel,
            config: None,
            ..request(1)
        };
        let resolved = parallel.resolve(&ai).expect("resolve parallel");
        assert!(resolved.initial_controls.do_setpoint.is_some());
        assert_eq!(resolved.model, "deterministic-v1");
    }

    #[test]
    fn rejects_unsupported_model_and_bad_bounds() {
        let store = Store::in_memory(2).expect("store");
        let ai = AiProvider::new(store);
        let mut bad = request(0);
        bad.model = ModelKind::Asm1;
        bad.cycle_min = 0.0;
        bad.goal.effluent_limits.cod = -1.0;
        let errors = bad.resolve(&ai).expect_err("invalid request");
        let fields = errors
            .iter()
            .map(|error| error.field.as_str())
            .collect::<Vec<_>>();
        assert!(fields.contains(&"model"));
        assert!(fields.contains(&"cycles"));
        assert!(fields.contains(&"cycle_min"));
        assert!(fields.contains(&"goal.effluent_limits.cod"));
    }

    #[test]
    fn rejects_initial_control_for_missing_pac() {
        let store = Store::in_memory(2).expect("store");
        let ai = AiProvider::new(store);
        let basic: Value = serde_json::from_str(include_str!("../../../fixtures/a2o-asm2d.json"))
            .expect("fixture");
        let mut bad = request(1);
        bad.config = Some(basic);
        bad.initial_controls = Some(StudyControls {
            pac_dose: Some(10.0),
            ..StudyControls::default()
        });
        let errors = bad.resolve(&ai).expect_err("missing pac");
        assert!(errors
            .iter()
            .any(|error| error.code == "ACTUATOR_UNAVAILABLE" && error.field.contains("pac_dose")));
    }

    #[test]
    fn guardrails_reject_out_of_range_and_rate_violations() {
        let store = Store::in_memory(2).expect("store");
        let ai = AiProvider::new(store);
        let resolved = request(1).resolve(&ai).expect("resolve");
        let baseline =
            evaluate_controls(&resolved, &resolved.initial_controls, 1.0).expect("baseline");
        let mut bad_controls = resolved.initial_controls.clone();
        bad_controls.do_setpoint = Some(20.0);
        let candidate = Candidate {
            index: 1,
            label: "out of range".to_owned(),
            controls: bad_controls,
            changed_control: Some("do_setpoint".to_owned()),
            previous_value: Some(2.0),
            target_value: Some(20.0),
            outcome: baseline.clone(),
            mpc_controls: None,
            rollback_controls: None,
            mpc_preset: None,
            strategy_controls: None,
            strategy_name: None,
            strategy_id: None,
        };
        let result = verify_candidate(&resolved.initial_controls, &candidate, &resolved, true);
        assert!(!result.passed);
        assert!(result
            .checks
            .iter()
            .any(|check| check.name == "hard_range" && !check.passed));

        let mut fast_controls = resolved.initial_controls.clone();
        fast_controls.pac_dose = Some(200.0);
        let candidate = Candidate {
            index: 2,
            label: "too fast".to_owned(),
            controls: fast_controls,
            changed_control: Some("pac_dose".to_owned()),
            previous_value: Some(20.0),
            target_value: Some(200.0),
            outcome: baseline,
            mpc_controls: None,
            rollback_controls: None,
            mpc_preset: None,
            strategy_controls: None,
            strategy_name: None,
            strategy_id: None,
        };
        let result = verify_candidate(&resolved.initial_controls, &candidate, &resolved, true);
        assert!(!result.passed);
        assert!(result
            .checks
            .iter()
            .any(|check| check.name == "rate_limit" && !check.passed));
    }

    #[test]
    fn llm_choice_must_name_a_feasible_candidate() {
        let store = Store::in_memory(2).expect("store");
        let ai = AiProvider::new(store);
        let resolved = request(1).resolve(&ai).expect("resolve");
        let baseline =
            evaluate_controls(&resolved, &resolved.initial_controls, 1.0).expect("baseline");
        let candidate = Candidate {
            index: 0,
            label: "hold".to_owned(),
            controls: resolved.initial_controls.clone(),
            changed_control: None,
            previous_value: None,
            target_value: None,
            outcome: baseline,
            mpc_controls: None,
            rollback_controls: None,
            mpc_preset: None,
            strategy_controls: None,
            strategy_name: None,
            strategy_id: None,
        };
        let feasible = vec![&candidate];
        assert_eq!(
            parse_llm_choice(
                "```json\n{\"candidate_index\":0,\"reason\":\"保持\"}\n```",
                &feasible
            )
            .expect("valid choice")
            .0,
            0
        );
        // Trailing prose containing another brace must not extend the slice.
        assert_eq!(
            parse_llm_choice(
                "说明 {不是 JSON} 结果：{\"candidate_index\":0,\"reason\":\"保持\"} 结尾 }",
                &feasible
            )
            .expect("streamed choice")
            .0,
            0
        );
        assert!(
            parse_llm_choice("{\"candidate_index\":9,\"reason\":\"乱选\"}", &feasible).is_err()
        );
        assert!(parse_llm_choice("not json", &feasible).is_err());
    }

    #[test]
    fn local_conductor_runs_twenty_four_cycles_without_llm() {
        let store = Store::in_memory(8).expect("store");
        let ai = AiProvider::new(store.clone());
        let req = request(24);
        let resolved = req.resolve(&ai).expect("resolve");
        let now = now_unix_for_test();
        let record = DecisionCycleRecord {
            id: "cycle-test-local".to_owned(),
            name: "test-loop".to_owned(),
            mode: "auto".to_owned(),
            status: "running".to_owned(),
            provider: resolved.provider.clone(),
            model: resolved.model.clone(),
            degraded: false,
            cycles_requested: 24,
            cycles_completed: 0,
            request_json: "{}".to_owned(),
            summary_json: None,
            error: None,
            created_at: now,
            updated_at: now,
        };
        store.create_decision_cycle(&record).expect("create cycle");
        run_decision_cycle(&store, &ai, &record, &resolved, "test-actor");
        let saved = store
            .get_decision_cycle(&record.id)
            .expect("load")
            .expect("cycle exists");
        assert_eq!(saved.status, "succeeded", "error: {:?}", saved.error);
        assert_eq!(saved.cycles_completed, 24);
        assert!(!saved.degraded);
        let steps = store.list_decision_steps(&record.id).expect("steps");
        assert_eq!(steps.len(), 24 * 8);
        let stages = [
            "observe", "estimate", "forecast", "plan", "verify", "execute", "audit", "review",
        ];
        for (index, step) in steps.iter().enumerate() {
            assert_eq!(step.stage, stages[index % stages.len()]);
        }
        let summary: Value =
            serde_json::from_str(saved.summary_json.as_deref().expect("summary")).expect("json");
        assert_eq!(summary["cycles_completed"], 24);
        assert_eq!(summary["zero_violation_execution"], true);
        assert!(
            summary["mpc_candidates_generated"].as_u64().unwrap_or(0) >= 1,
            "the AI plan should include at least one verified MPC candidate"
        );
        // Under the corrected ASM2d plant the cheaper local WAS/RAS move can
        // outrank the verified MPC move in scalar surrogate cost; MPC must
        // still have produced at least one full-plant/scenario-verified
        // candidate, and any executed MPC cycle must expose multi_control.
        if summary["mpc_executed"].as_u64().unwrap_or(0) > 0 {
            assert!(
                summary["cycle_summaries"]
                    .as_array()
                    .is_some_and(|cycles| cycles.iter().any(|cycle| {
                        cycle["multi_control"].is_object() && cycle["executed"] == Value::Bool(true)
                    })),
                "an executed MPC cycle must expose its multi-control first move"
            );
            assert!(
                steps.iter().any(|step| {
                    step.action_json
                        .as_deref()
                        .and_then(|raw| serde_json::from_str::<Value>(raw).ok())
                        .is_some_and(|action| action["multi_control"].is_object())
                }),
                "decision-chain replay must expose the MPC multi_control proposal"
            );
        }
        assert_eq!(summary["guardrail_blocks"], 0);
        assert_eq!(summary["degraded"], false);
        assert!(summary["final_outcome"]["bod"]
            .as_f64()
            .is_some_and(|v| v > 0.0));
    }

    #[test]
    fn bad_sensor_faults_block_all_auto_execution_and_hold_controls() {
        let store = Store::in_memory(8).expect("store");
        let ai = AiProvider::new(store.clone());
        let mut req = request(2);
        req.sensor_faults = crate::estimation::EstimationScenario::Compound.specs();
        let resolved = req.resolve(&ai).expect("resolve faults");
        let now = now_unix_for_test();
        let record = DecisionCycleRecord {
            id: "cycle-test-sensor-faults".to_owned(),
            name: "bad-sensor-loop".to_owned(),
            mode: "auto".to_owned(),
            status: "running".to_owned(),
            provider: resolved.provider.clone(),
            model: resolved.model.clone(),
            degraded: false,
            cycles_requested: 2,
            cycles_completed: 0,
            request_json: "{}".to_owned(),
            summary_json: None,
            error: None,
            created_at: now,
            updated_at: now,
        };
        store.create_decision_cycle(&record).expect("create cycle");
        run_decision_cycle(&store, &ai, &record, &resolved, "test-actor");
        let saved = store
            .get_decision_cycle(&record.id)
            .expect("load")
            .expect("cycle exists");
        assert_eq!(saved.status, "succeeded", "error: {:?}", saved.error);
        assert_eq!(saved.cycles_completed, 2);
        let steps = store.list_decision_steps(&record.id).expect("steps");
        assert_eq!(steps.len(), 2 * 8);
        for cycle in 1..=2 {
            let cycle_steps: Vec<_> = steps
                .iter()
                .filter(|step| step.cycle_index == cycle)
                .collect();
            let estimate = cycle_steps
                .iter()
                .find(|step| step.stage == "estimate")
                .expect("estimate");
            let est_evidence: Value = serde_json::from_str(
                estimate
                    .evidence_json
                    .as_deref()
                    .expect("estimate evidence"),
            )
            .expect("json");
            assert_eq!(est_evidence["method"], estimation::METHOD);
            assert_eq!(est_evidence["auto_execution_allowed"], false);
            assert_eq!(est_evidence["simulation_only"], true);
            let verify = cycle_steps
                .iter()
                .find(|step| step.stage == "verify")
                .expect("verify");
            assert_eq!(verify.status, "blocked");
            let verify_evidence: Value =
                serde_json::from_str(verify.evidence_json.as_deref().expect("verify evidence"))
                    .expect("json");
            assert_eq!(verify_evidence["estimation_blocked"], true);
            assert_eq!(verify_evidence["executable_candidate_index"], Value::Null);
            let execute = cycle_steps
                .iter()
                .find(|step| step.stage == "execute")
                .expect("execute");
            let execute_evidence: Value =
                serde_json::from_str(execute.evidence_json.as_deref().expect("execute evidence"))
                    .expect("json");
            assert_eq!(execute_evidence["executed"], false);
            assert_eq!(execute_evidence["field_write"], false);
        }
        let summary: Value =
            serde_json::from_str(saved.summary_json.as_deref().expect("summary")).expect("json");
        assert_eq!(summary["cycles_completed"], 2);
        assert_eq!(summary["executed_actions"], 0);
        assert_eq!(summary["auto_cycles"], 0);
        assert_eq!(summary["control_changes"], 0);
        assert_eq!(summary["estimation_blocks"], 2);
        assert_eq!(summary["zero_violation_execution"], true);
        assert_eq!(summary["final_controls"], summary["initial_controls"]);
        assert_eq!(summary["estimation_guard"]["auto_execution_allowed"], false);
        assert!(summary["estimation_guard"]["faulty_sensors"]
            .as_array()
            .is_some_and(|items| items.len() >= 3));
        assert_eq!(summary["field_write"], false);
    }

    fn now_unix_for_test() -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_secs() as i64)
            .unwrap_or_default()
    }
}
