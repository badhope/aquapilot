//! Automatic calibration service: sensitivity, FIM/identifiability and
//! bounded Levenberg-Marquardt fitting against imported observation data.
//!
//! Safety boundary: results are simulation candidates only. They are never
//! written back to production parameters automatically (`auto_applied=false`,
//! `requires_approval=true`); an operator must review and pass a regression
//! gate before any parameter change can be applied.

use std::collections::{BTreeMap, HashMap};
use std::thread;
use std::time::Duration;

use aquapilot_domain::PlantTopology;
use aquapilot_engine::{SimulationConfig, Simulator};
use aquapilot_model::Asm1Params;
use nalgebra::{DMatrix, DVector, SymmetricEigen};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::data::{csv_text, parse_normalized, SampleRow};
use crate::store::{CalibrationJobRecord, Store};
use crate::uncertainty::{metropolis_chains, profile_likelihood_1d, McmcOptions};

const BSM1_FIXTURE: &str = include_str!("../../../fixtures/bsm1-official.json");
const DEFAULT_PARAMETERS: &[&str] = &["mu_h", "k_s", "b_h", "mu_a"];
const MAX_HORIZON_MIN: f64 = 30.0 * 1440.0;
const REGULARIZATION: f64 = 1.0e-4;
const MAX_ITERATIONS: usize = 8;
const MIN_OBSERVATIONS: usize = 3;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CalibrationRequest {
    pub name: String,
    pub dataset_id: String,
    #[serde(default = "default_model")]
    pub model: String,
    #[serde(default)]
    pub parameters: Vec<String>,
    #[serde(default)]
    pub max_iterations: Option<usize>,
    #[serde(default)]
    pub initial_parameters: HashMap<String, f64>,
    /// Run nonlinear profile-likelihood scans and Laplace-posterior MCMC
    /// diagnostics in addition to the always-present Laplace CI.
    #[serde(default)]
    pub uncertainty: bool,
}

fn default_model() -> String {
    "bsm1".to_owned()
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AutoCalibrationRequest {
    pub dataset_id: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub threshold_pct: Option<f64>,
    #[serde(default)]
    pub parameters: Vec<String>,
    #[serde(default)]
    pub uncertainty: bool,
}

/// Mean absolute normalized residual of the current official BSM1 parameter
/// set against the imported observations, expressed as percent of the mean
/// observed magnitude. Used by the automatic drift trigger; this does not
/// mutate any production parameter.
pub fn baseline_drift_pct(rows: &[SampleRow]) -> Result<f64, String> {
    let builder = ResidualBuilder::new(observations_from_rows(rows))?;
    let topology: PlantTopology =
        serde_json::from_str(BSM1_FIXTURE).map_err(|error| error.to_string())?;
    let predictions = builder.predict_rows(&topology, &Asm1Params::bsm1_15c(), &|| false)?;
    let mut total = 0.0_f64;
    let mut count = 0usize;
    for (row_index, metric, predicted) in predictions {
        let observed = builder.observations[row_index].values[&metric];
        let scale = builder.scales.get(&metric).copied().unwrap_or(1.0).max(1.0);
        total += (predicted - observed).abs() / scale;
        count += 1;
    }
    if count == 0 {
        return Err("no overlapping observations for drift check".to_owned());
    }
    Ok(total / count as f64 * 100.0)
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct ParamSpec {
    pub key: &'static str,
    pub initial: f64,
    pub min: f64,
    pub max: f64,
    pub unit: &'static str,
}

pub const CALIBRATABLE: &[ParamSpec] = &[
    ParamSpec {
        key: "mu_h",
        initial: 4.0,
        min: 1.0,
        max: 12.0,
        unit: "1/d",
    },
    ParamSpec {
        key: "k_s",
        initial: 10.0,
        min: 2.0,
        max: 80.0,
        unit: "mg COD/L",
    },
    ParamSpec {
        key: "k_o_h",
        initial: 0.2,
        min: 0.05,
        max: 1.0,
        unit: "mg O2/L",
    },
    ParamSpec {
        key: "k_no",
        initial: 0.5,
        min: 0.05,
        max: 2.0,
        unit: "mg N/L",
    },
    ParamSpec {
        key: "b_h",
        initial: 0.3,
        min: 0.1,
        max: 1.5,
        unit: "1/d",
    },
    ParamSpec {
        key: "mu_a",
        initial: 0.5,
        min: 0.1,
        max: 2.5,
        unit: "1/d",
    },
    ParamSpec {
        key: "k_nh",
        initial: 1.0,
        min: 0.1,
        max: 5.0,
        unit: "mg N/L",
    },
    ParamSpec {
        key: "k_o_a",
        initial: 0.4,
        min: 0.1,
        max: 2.0,
        unit: "mg O2/L",
    },
    ParamSpec {
        key: "b_a",
        initial: 0.05,
        min: 0.02,
        max: 0.4,
        unit: "1/d",
    },
    ParamSpec {
        key: "k_h",
        initial: 3.0,
        min: 0.5,
        max: 10.0,
        unit: "1/d",
    },
    ParamSpec {
        key: "k_a",
        initial: 0.05,
        min: 0.01,
        max: 0.3,
        unit: "m3/(g COD d)",
    },
];

fn spec_for(key: &str) -> Option<&'static ParamSpec> {
    CALIBRATABLE.iter().find(|spec| spec.key == key)
}

fn get_param(params: &Asm1Params, key: &str) -> f64 {
    match key {
        "mu_h" => params.mu_h_per_d,
        "k_s" => params.k_s,
        "k_o_h" => params.k_o_h,
        "k_no" => params.k_no,
        "b_h" => params.b_h_per_d,
        "mu_a" => params.mu_a_per_d,
        "k_nh" => params.k_nh,
        "k_o_a" => params.k_o_a,
        "b_a" => params.b_a_per_d,
        "k_h" => params.k_h_per_d,
        "k_a" => params.k_a_per_d,
        _ => f64::NAN,
    }
}

fn set_param(params: &mut Asm1Params, key: &str, value: f64) {
    match key {
        "mu_h" => params.mu_h_per_d = value,
        "k_s" => params.k_s = value,
        "k_o_h" => params.k_o_h = value,
        "k_no" => params.k_no = value,
        "b_h" => params.b_h_per_d = value,
        "mu_a" => params.mu_a_per_d = value,
        "k_nh" => params.k_nh = value,
        "k_o_a" => params.k_o_a = value,
        "b_a" => params.b_a_per_d = value,
        "k_h" => params.k_h_per_d = value,
        "k_a" => params.k_a_per_d = value,
        _ => {}
    }
}

/// One observed effluent sample (time in minutes since dataset start).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Observation {
    pub minute: f64,
    pub values: BTreeMap<String, f64>,
}

pub fn observations_from_rows(rows: &[SampleRow]) -> Vec<Observation> {
    rows.iter()
        .map(|row| Observation {
            minute: row.minute,
            values: BTreeMap::from([
                ("cod", row.cod),
                ("bod", row.bod5),
                ("ss", row.ss),
                ("nh4_n", row.nh4_n),
                ("tn", row.tn),
                ("do", row.do_mg_l),
            ])
            .into_iter()
            .filter_map(|(metric, value)| value.map(|value| (metric.to_owned(), value)))
            .collect(),
        })
        .filter(|observation| !observation.values.is_empty())
        .collect()
}

/// Simulate the BSM1 fixture and return effluent observations at the requested
/// minute marks. Primarily used to build synthetic recovery tests/fixtures.
pub fn simulate_bsm1_observations(
    params: &Asm1Params,
    times: &[f64],
) -> Result<Vec<Observation>, String> {
    let topology: PlantTopology =
        serde_json::from_str(BSM1_FIXTURE).map_err(|error| error.to_string())?;
    if times
        .iter()
        .any(|time| !time.is_finite() || *time < 0.0 || *time > MAX_HORIZON_MIN)
    {
        return Err("observation time is outside [0, 30 day] simulation horizon".to_owned());
    }
    let horizon = times.iter().copied().fold(0.0_f64, f64::max).max(1.0);
    let mut sim = Simulator::new(
        &topology,
        SimulationConfig {
            dt_min: 1.0,
            duration_min: horizon,
        },
        *params,
    )
    .map_err(|error| error.to_string())?;
    let mut result = Vec::new();
    let mut minute = 0.0_f64;
    let mut targets: Vec<f64> = times.to_vec();
    targets.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mut next = 0usize;
    while next < targets.len() {
        let target = targets[next];
        if minute + 1.0e-9 >= target {
            let snapshot = sim.snapshot();
            let effluent = &snapshot.effluent;
            result.push(Observation {
                minute: target,
                values: BTreeMap::from([
                    ("cod".to_owned(), effluent.cod),
                    ("bod".to_owned(), effluent.bod5_mg_l),
                    ("ss".to_owned(), effluent.ss),
                    ("nh4_n".to_owned(), effluent.nh4_n),
                    ("tn".to_owned(), effluent.tn),
                    ("do".to_owned(), effluent.dissolved_oxygen),
                ]),
            });
            next += 1;
            continue;
        }
        if minute + 1.0e-9 >= horizon {
            break;
        }
        sim.step().map_err(|error| error.to_string())?;
        minute += 1.0;
    }
    Ok(result)
}

struct ResidualBuilder {
    observations: Vec<Observation>,
    scales: BTreeMap<String, f64>,
    horizon_min: f64,
}

impl ResidualBuilder {
    fn new(observations: Vec<Observation>) -> Result<Self, String> {
        let mut usable = Vec::new();
        for mut observation in observations {
            observation
                .values
                .retain(|_, value| value.is_finite() && *value >= 0.0);
            if !observation.minute.is_finite() || observation.minute < 0.0 {
                continue;
            }
            if observation.minute > MAX_HORIZON_MIN {
                return Err(format!(
                    "observation minute {:.1} exceeds the 30-day calibration horizon",
                    observation.minute
                ));
            }
            if !observation.values.is_empty() {
                usable.push(observation);
            }
        }
        if usable.len() < MIN_OBSERVATIONS {
            return Err(format!(
                "need at least {MIN_OBSERVATIONS} valid observations with core water metrics, got {}",
                usable.len()
            ));
        }
        let mut totals: BTreeMap<String, (f64, usize)> = BTreeMap::new();
        for observation in &usable {
            for (metric, value) in &observation.values {
                let entry = totals.entry(metric.clone()).or_insert((0.0, 0));
                entry.0 += value.abs();
                entry.1 += 1;
            }
        }
        let scales = totals
            .into_iter()
            .map(|(metric, (sum, count))| (metric, (sum / count.max(1) as f64).max(1.0)))
            .collect::<BTreeMap<_, _>>();
        let horizon_min = usable
            .iter()
            .map(|observation| observation.minute)
            .fold(0.0_f64, f64::max)
            .max(1.0);
        Ok(Self {
            observations: usable,
            scales,
            horizon_min,
        })
    }

    fn predict_rows(
        &self,
        topology: &PlantTopology,
        params: &Asm1Params,
        cancel: &dyn Fn() -> bool,
    ) -> Result<Vec<(usize, String, f64)>, String> {
        let mut sim = Simulator::new(
            topology,
            SimulationConfig {
                dt_min: 1.0,
                duration_min: self.horizon_min,
            },
            *params,
        )
        .map_err(|error| error.to_string())?;
        let mut predictions = Vec::new();
        let mut minute = 0.0_f64;
        for (row_index, observation) in self.observations.iter().enumerate() {
            while minute + 1.0e-9 < observation.minute {
                if cancel() {
                    return Err("__cancelled__".to_owned());
                }
                if minute + 1.0e-9 >= self.horizon_min {
                    return Err("simulation horizon ended before observation".to_owned());
                }
                sim.step().map_err(|error| error.to_string())?;
                minute += 1.0;
            }
            let snapshot = sim.snapshot();
            let effluent = &snapshot.effluent;
            let predicted = [
                ("cod", effluent.cod),
                ("bod", effluent.bod5_mg_l),
                ("ss", effluent.ss),
                ("nh4_n", effluent.nh4_n),
                ("tn", effluent.tn),
                ("do", effluent.dissolved_oxygen),
            ];
            for (metric, value) in predicted {
                if observation.values.contains_key(metric) {
                    predictions.push((row_index, metric.to_owned(), value));
                }
            }
        }
        Ok(predictions)
    }

    fn residuals(
        &self,
        topology: &PlantTopology,
        params: &Asm1Params,
        cancel: &dyn Fn() -> bool,
    ) -> Result<Vec<f64>, String> {
        let predictions = self.predict_rows(topology, params, cancel)?;
        let mut residuals = Vec::with_capacity(predictions.len());
        for (row_index, metric, predicted) in predictions {
            let observed = self.observations[row_index].values[&metric];
            let scale = self.scales.get(&metric).copied().unwrap_or(1.0).max(1.0);
            residuals.push((predicted - observed) / scale);
        }
        Ok(residuals)
    }
}

fn prior_penalty(values: &[f64], initial: &[f64], spans: &[f64]) -> f64 {
    values
        .iter()
        .zip(initial)
        .zip(spans)
        .map(|((value, initial), span)| ((value - initial) / span.max(1.0e-9)).powi(2))
        .sum::<f64>()
        * REGULARIZATION
        * 0.5
}

fn cost(residuals: &[f64], values: &[f64], initial: &[f64], spans: &[f64]) -> f64 {
    0.5 * residuals.iter().map(|value| value * value).sum::<f64>()
        + prior_penalty(values, initial, spans)
}

fn residual_jacobian(
    builder: &ResidualBuilder,
    topology: &PlantTopology,
    params_at: &dyn Fn(&[f64]) -> Asm1Params,
    values: &[f64],
    residuals: &[f64],
    specs: &[&ParamSpec],
    cancel: &dyn Fn() -> bool,
) -> Result<Vec<Vec<f64>>, String> {
    let n = values.len();
    let m = residuals.len();
    let mut jacobian = vec![vec![0.0; n]; m];
    for (column, spec) in specs.iter().enumerate() {
        let span = spec.max - spec.min;
        let step = (values[column].abs() * 1.0e-3).max(span * 1.0e-4);
        let mut plus = values.to_vec();
        let mut minus = values.to_vec();
        plus[column] = (values[column] + step).min(spec.max);
        minus[column] = (values[column] - step).max(spec.min);
        let actual_step = plus[column] - minus[column];
        if actual_step.abs() < 1.0e-12 {
            continue;
        }
        let r_plus = builder.residuals(topology, &params_at(&plus), cancel)?;
        let r_minus = builder.residuals(topology, &params_at(&minus), cancel)?;
        if r_plus.len() != m || r_minus.len() != m {
            return Err("residual count changed between finite-difference evaluations".to_owned());
        }
        for row in 0..m {
            jacobian[row][column] = (r_plus[row] - r_minus[row]) / actual_step;
        }
    }
    Ok(jacobian)
}

fn matrix_to_rows(matrix: &DMatrix<f64>) -> Vec<Vec<f64>> {
    (0..matrix.nrows())
        .map(|row| (0..matrix.ncols()).map(|col| matrix[(row, col)]).collect())
        .collect()
}

fn normal_equations(jacobian: &[Vec<f64>], residuals: &[f64]) -> (Vec<Vec<f64>>, Vec<f64>) {
    let rows = jacobian.len();
    let n = jacobian.first().map_or(0, Vec::len);
    if rows == 0 || n == 0 || residuals.len() != rows {
        return (vec![vec![0.0; n]; n], vec![0.0; n]);
    }
    let j = DMatrix::from_fn(rows, n, |row, col| jacobian[row][col]);
    let r = DVector::from_column_slice(residuals);
    let jtj = j.transpose() * &j;
    let jtr = j.transpose() * r;
    (matrix_to_rows(&jtj), jtr.iter().copied().collect())
}

/// Solve a dense square system with nalgebra's partial-pivoting LU solver.
fn solve_linear(matrix: Vec<Vec<f64>>, rhs: Vec<f64>) -> Option<Vec<f64>> {
    let n = rhs.len();
    if n == 0 || matrix.len() != n || matrix.iter().any(|row| row.len() != n) {
        return None;
    }
    let a = DMatrix::from_fn(n, n, |row, col| matrix[row][col]);
    let b = DVector::from_column_slice(&rhs);
    let solution = a.lu().solve(&b)?;
    solution
        .iter()
        .all(|value| value.is_finite())
        .then(|| solution.iter().copied().collect())
}

/// Invert a dense square matrix with nalgebra's LU-based inverse.
fn invert_matrix(matrix: &[Vec<f64>]) -> Option<Vec<Vec<f64>>> {
    let n = matrix.len();
    if n == 0 || matrix.iter().any(|row| row.len() != n) {
        return None;
    }
    let a = DMatrix::from_fn(n, n, |row, col| matrix[row][col]);
    let inverse = a.try_inverse()?;
    let rows = matrix_to_rows(&inverse);
    rows.iter()
        .flatten()
        .all(|value| value.is_finite())
        .then_some(rows)
}

/// Symmetric eigenvalues via nalgebra's `SymmetricEigen`, sorted descending.
fn symmetric_eigenvalues(matrix: &[Vec<f64>]) -> Vec<f64> {
    let n = matrix.len();
    if n == 0 || matrix.iter().any(|row| row.len() != n) {
        return Vec::new();
    }
    let a = DMatrix::from_fn(n, n, |row, col| matrix[row][col]);
    let mut eigenvalues: Vec<f64> = SymmetricEigen::new(a).eigenvalues.iter().copied().collect();
    eigenvalues.sort_by(|left, right| right.partial_cmp(left).unwrap_or(std::cmp::Ordering::Equal));
    eigenvalues
}

#[derive(Debug, Clone)]
pub struct CalibrationRunError {
    pub cancelled: bool,
    pub message: String,
}

pub fn run_calibration(
    request: &CalibrationRequest,
    rows: &[SampleRow],
    cancel: &dyn Fn() -> bool,
) -> Result<Value, CalibrationRunError> {
    let fail = |message: String| CalibrationRunError {
        cancelled: false,
        message,
    };
    if request.model != "bsm1" {
        return Err(fail(format!(
            "calibration currently supports model `bsm1` only, got `{}`",
            request.model
        )));
    }
    let observations = observations_from_rows(rows);
    let builder = ResidualBuilder::new(observations).map_err(fail)?;
    let parameter_keys: Vec<&str> = if request.parameters.is_empty() {
        DEFAULT_PARAMETERS.to_vec()
    } else {
        request.parameters.iter().map(String::as_str).collect()
    };
    let mut seen = std::collections::BTreeSet::new();
    let mut specs = Vec::new();
    for key in &parameter_keys {
        if !seen.insert(*key) {
            return Err(fail(format!("duplicate calibration parameter `{key}`")));
        }
        let Some(spec) = spec_for(key) else {
            return Err(fail(format!(
                "parameter `{key}` is not calibratable; allowed: {}",
                CALIBRATABLE
                    .iter()
                    .map(|spec| spec.key)
                    .collect::<Vec<_>>()
                    .join(", ")
            )));
        };
        specs.push(spec);
    }
    if specs.is_empty() {
        return Err(fail(
            "at least one calibration parameter is required".to_owned(),
        ));
    }
    let topology: PlantTopology =
        serde_json::from_str(BSM1_FIXTURE).map_err(|error| fail(error.to_string()))?;

    let base_params = Asm1Params::bsm1_15c();
    let mut initial = Vec::with_capacity(specs.len());
    for spec in &specs {
        let value = request
            .initial_parameters
            .get(spec.key)
            .copied()
            .unwrap_or_else(|| get_param(&base_params, spec.key));
        if !value.is_finite() || value < spec.min || value > spec.max {
            return Err(fail(format!(
                "initial value for {}={value} is outside [{}, {}]",
                spec.key, spec.min, spec.max
            )));
        }
        initial.push(value);
    }
    let spans: Vec<f64> = specs.iter().map(|spec| spec.max - spec.min).collect();
    let params_at = |values: &[f64]| -> Asm1Params {
        let mut params = base_params;
        for (index, spec) in specs.iter().enumerate() {
            set_param(&mut params, spec.key, values[index]);
        }
        params
    };

    let initial_residuals = builder
        .residuals(&topology, &params_at(&initial), cancel)
        .map_err(|message| CalibrationRunError {
            cancelled: message == "__cancelled__",
            message,
        })?;
    let initial_cost = cost(&initial_residuals, &initial, &initial, &spans);
    let residual_count = initial_residuals.len();
    let mut values = initial.clone();
    let mut residuals = initial_residuals.clone();
    let mut current_cost = initial_cost;
    let mut damping = 1.0e-2_f64;
    let max_iterations = request
        .max_iterations
        .unwrap_or(MAX_ITERATIONS)
        .clamp(1, 20);
    let mut trace = Vec::new();

    for iteration in 1..=max_iterations {
        if cancel() {
            return Err(CalibrationRunError {
                cancelled: true,
                message: "__cancelled__".to_owned(),
            });
        }
        let jacobian = residual_jacobian(
            &builder, &topology, &params_at, &values, &residuals, &specs, cancel,
        )
        .map_err(|message| CalibrationRunError {
            cancelled: message == "__cancelled__",
            message,
        })?;
        let (jtj, jtr) = normal_equations(&jacobian, &residuals);
        let mut accepted = false;
        let mut applied_step = 0.0_f64;
        for _trial in 0..4 {
            let n = values.len();
            let mut system = jtj.clone();
            let mut rhs = vec![0.0; n];
            for (i, row) in system.iter_mut().enumerate() {
                for (j, cell) in row.iter_mut().enumerate() {
                    if i == j {
                        *cell += damping * jtj[i][i].max(1.0e-6);
                    }
                }
                rhs[i] = -jtr[i];
            }
            let Some(delta) = solve_linear(system, rhs) else {
                damping *= 10.0;
                continue;
            };
            let mut candidate = values.clone();
            for i in 0..n {
                candidate[i] = (values[i] + delta[i]).clamp(specs[i].min, specs[i].max);
            }
            applied_step = candidate
                .iter()
                .zip(&values)
                .map(|(a, b)| (a - b).abs())
                .fold(0.0_f64, f64::max);
            if applied_step <= 1.0e-10 {
                break;
            }
            let candidate_residuals = builder
                .residuals(&topology, &params_at(&candidate), cancel)
                .map_err(|message| CalibrationRunError {
                    cancelled: message == "__cancelled__",
                    message,
                })?;
            let candidate_cost = cost(&candidate_residuals, &candidate, &initial, &spans);
            if candidate_cost < current_cost - 1.0e-12 {
                values = candidate;
                residuals = candidate_residuals;
                current_cost = candidate_cost;
                damping = (damping * 0.3).max(1.0e-8);
                accepted = true;
                break;
            }
            damping *= 10.0;
        }
        trace.push(json!({
            "iteration": iteration,
            "cost": current_cost,
            "damping": damping,
            "max_step": applied_step,
            "accepted": accepted,
        }));
        if !accepted || applied_step < 1.0e-4 {
            break;
        }
    }

    if cancel() {
        return Err(CalibrationRunError {
            cancelled: true,
            message: "__cancelled__".to_owned(),
        });
    }

    // Final Jacobian / FIM at the calibrated candidate.
    let final_jacobian = residual_jacobian(
        &builder, &topology, &params_at, &values, &residuals, &specs, cancel,
    )
    .map_err(|message| CalibrationRunError {
        cancelled: message == "__cancelled__",
        message,
    })?;
    let (fim, _) = normal_equations(&final_jacobian, &residuals);
    let eigenvalues = symmetric_eigenvalues(&fim);
    let max_eigen = eigenvalues.first().copied().unwrap_or(0.0).max(0.0);
    let min_eigen = eigenvalues.last().copied().unwrap_or(0.0).max(0.0);
    let rank = eigenvalues
        .iter()
        .filter(|value| **value > (max_eigen * 1.0e-8).max(1.0e-12))
        .count();
    let condition_number = if min_eigen > 1.0e-12 {
        max_eigen / min_eigen
    } else {
        f64::INFINITY
    };
    let sse: f64 = residuals.iter().map(|value| value * value).sum();
    let degrees = residual_count.saturating_sub(specs.len()).max(1) as f64;
    let sigma_squared = (sse / degrees).max(1.0e-12);
    let mut posterior_cov = vec![vec![0.0; specs.len()]; specs.len()];
    for (index, row) in posterior_cov.iter_mut().enumerate() {
        for (col, cell) in row.iter_mut().enumerate() {
            *cell = if index == col {
                (fim[index][index] * (1.0 + 1.0e-6)).max(1.0e-12).recip()
            } else {
                0.0
            };
        }
    }
    // Ridge-regularized inverse keeps the covariance defined when FIM is rank deficient.
    let mut regularized_fim = fim.clone();
    let ridge = max_eigen.max(1.0) * 1.0e-9;
    for (index, row) in regularized_fim.iter_mut().enumerate() {
        row[index] += ridge;
    }
    if let Some(inverse) = invert_matrix(&regularized_fim) {
        posterior_cov = inverse;
    }
    let posterior_std: Vec<f64> = (0..specs.len())
        .map(|index| (posterior_cov[index][index].max(0.0) * sigma_squared).sqrt())
        .collect();
    let mut correlation = vec![vec![0.0; specs.len()]; specs.len()];
    for i in 0..specs.len() {
        correlation[i][i] = 1.0;
        for j in (i + 1)..specs.len() {
            let denominator = (posterior_cov[i][i].max(0.0) * posterior_cov[j][j].max(0.0)).sqrt();
            let value = if denominator > 1.0e-18 {
                posterior_cov[i][j] / denominator
            } else {
                0.0
            };
            correlation[i][j] = value;
            correlation[j][i] = value;
        }
    }
    let mut strong_pairs = Vec::new();
    for i in 0..specs.len() {
        for j in (i + 1)..specs.len() {
            if correlation[i][j].abs() >= 0.95 {
                strong_pairs.push(json!({
                    "a": specs[i].key,
                    "b": specs[j].key,
                    "correlation": correlation[i][j],
                }));
            }
        }
    }
    let fim_diagonal: Vec<f64> = (0..specs.len()).map(|index| fim[index][index]).collect();
    let sensitivities: Vec<f64> = (0..specs.len())
        .map(|column| {
            final_jacobian
                .iter()
                .map(|row| row[column] * row[column])
                .sum::<f64>()
                .sqrt()
        })
        .collect();
    let mut parameters = Vec::new();
    for (index, spec) in specs.iter().enumerate() {
        let range = (spec.max - spec.min).max(1.0e-9);
        let relative_std = posterior_std[index] / values[index].abs().max(1.0e-9);
        let at_bound = (values[index] - spec.min).abs() <= range * 0.02
            || (spec.max - values[index]).abs() <= range * 0.02;
        let identifiability = if at_bound || rank < specs.len() {
            if at_bound {
                "at_bound"
            } else {
                "weak"
            }
        } else if relative_std <= 0.25 {
            "identifiable"
        } else if relative_std <= 1.0 {
            "weak"
        } else {
            "unidentifiable"
        };
        parameters.push(json!({
            "key": spec.key,
            "unit": spec.unit,
            "initial": initial[index],
            "calibrated": values[index],
            "min": spec.min,
            "max": spec.max,
            "delta": values[index] - initial[index],
            "posterior_std": posterior_std[index],
            "relative_std": relative_std,
            "sensitivity": sensitivities[index],
            "fim_diagonal": fim_diagonal[index],
            "at_bound": at_bound,
            "identifiability": identifiability,
        }));
    }

    let laplace_ci95: Vec<Value> = (0..specs.len())
        .map(|index| {
            let half = 1.959_963_984_540_054 * posterior_std[index];
            json!({
                "key": specs[index].key,
                "estimate": values[index],
                "lower": (values[index] - half).max(specs[index].min),
                "upper": (values[index] + half).min(specs[index].max),
                "std": posterior_std[index],
            })
        })
        .collect();
    let mut uncertainty = json!({
        "laplace_ci95": laplace_ci95,
        "profile_likelihood": Value::Null,
        "mcmc_laplace": Value::Null,
        "note": "Laplace CI from regularized FIM posterior covariance; enable `uncertainty: true` for nonlinear profile scans and MCMC diagnostics.",
    });
    if request.uncertainty {
        let mut profiles = serde_json::Map::new();
        for (index, spec) in specs.iter().enumerate() {
            let mut eval = |candidate_value: f64| -> Result<f64, String> {
                if cancel() {
                    return Err("__cancelled__".to_owned());
                }
                let mut candidate = values.clone();
                candidate[index] = candidate_value;
                let candidate_residuals =
                    builder.residuals(&topology, &params_at(&candidate), cancel)?;
                Ok(candidate_residuals.iter().map(|value| value * value).sum())
            };
            let profile = profile_likelihood_1d(
                values[index],
                (spec.min, spec.max),
                3.841_458_820_694_134,
                &mut eval,
            )
            .map_err(|message| CalibrationRunError {
                cancelled: message == "__cancelled__",
                message,
            })?;
            profiles.insert(
                spec.key.to_owned(),
                serde_json::to_value(profile).unwrap_or(Value::Null),
            );
        }
        let dim = specs.len();
        let proposal_sigma: Vec<f64> = posterior_std
            .iter()
            .map(|std| (std * 2.38 / (dim as f64).sqrt()).max(1.0e-12))
            .collect();
        let log_posterior = |delta: &[f64]| -> f64 {
            let mut quad = 0.0;
            for i in 0..dim {
                for j in 0..dim {
                    quad += delta[i] * fim[i][j] * delta[j];
                }
            }
            -0.5 * quad / sigma_squared
        };
        let mcmc_options = McmcOptions {
            chains: 2,
            steps: 4_000,
            burn_in: 1_000,
            proposal_scale: 2.38,
            seed: 0xCA11_B4A7_0000_0001,
        };
        let mcmc = metropolis_chains(
            log_posterior,
            &vec![0.0; dim],
            &proposal_sigma,
            &mcmc_options,
        )
        .ok();
        uncertainty = json!({
            "laplace_ci95": uncertainty["laplace_ci95"],
            "profile_likelihood": Value::Object(profiles),
            "mcmc_laplace": mcmc,
            "note": "Profile likelihood uses real simulation SSE scans (95% chi-square 3.841); MCMC samples the quadratic Laplace posterior derived from FIM/sigma^2 (diagnostics R-hat/ESS, not a full nonlinear MCMC).",
        });
    }

    let predictions = builder
        .predict_rows(&topology, &params_at(&values), cancel)
        .map_err(|message| CalibrationRunError {
            cancelled: message == "__cancelled__",
            message,
        })?;
    let mut residual_rows = Vec::new();
    let mut normalized_squared = 0.0_f64;
    let mut normalized_sum = 0.0_f64;
    let mut max_abs = 0.0_f64;
    for (row_index, metric, predicted) in &predictions {
        let observation = &builder.observations[*row_index];
        let observed = observation.values[metric];
        let scale = builder.scales.get(metric).copied().unwrap_or(1.0).max(1.0);
        let normalized = (predicted - observed) / scale;
        normalized_squared += normalized * normalized;
        normalized_sum += normalized;
        max_abs = max_abs.max(normalized.abs());
        residual_rows.push(json!({
            "minute": observation.minute,
            "metric": metric,
            "observed": observed,
            "predicted": predicted,
            "residual": predicted - observed,
            "normalized_residual": normalized,
        }));
    }
    let count = residual_rows.len().max(1) as f64;
    let initial_sse: f64 = initial_residuals.iter().map(|value| value * value).sum();
    let final_sse: f64 = residuals.iter().map(|value| value * value).sum();
    let reduction_pct = if initial_sse > 1.0e-12 {
        ((initial_sse - final_sse) / initial_sse * 100.0).clamp(-100.0, 100.0)
    } else {
        0.0
    };
    let identifiable_count = parameters
        .iter()
        .filter(|parameter| parameter["identifiability"] == "identifiable")
        .count();
    let recommendation = if identifiable_count == specs.len() && !strong_pairs.is_empty() {
        "candidate passed residual fit but has strongly correlated parameters; review correlation pairs and add excitation/observations before approval".to_owned()
    } else if identifiable_count == specs.len() {
        "candidate fit converged with all selected parameters identifiable; requires manual approval and regression gate before any production parameter change".to_owned()
    } else {
        format!(
            "{identifiable_count}/{} selected parameters identifiable; review weak/at-bound parameters and add informative observations; candidate is not auto-applied",
            specs.len()
        )
    };

    let fim_scaling = crate::scaling::diagnose_matrix_scaling(&fim).ok();
    Ok(json!({
        "model": "bsm1",
        "dataset_id": request.dataset_id,
        "simulation_only": true,
        "auto_applied": false,
        "requires_approval": true,
        "production_parameters_changed": false,
        "parameters": parameters,
        "objective": {
            "initial": initial_cost,
            "final": current_cost,
            "initial_sse": initial_sse,
            "final_sse": final_sse,
            "reduction_pct": reduction_pct,
            "residual_count": residual_count,
            "regularization_lambda": REGULARIZATION,
            "regularization_note": "weak Tikhonov prior toward initial values normalized by parameter span",
        },
        "iterations": trace,
        "residuals": residual_rows,
        "residual_summary": {
            "count": residual_rows.len(),
            "rmse_normalized": (normalized_squared / count).sqrt(),
            "mean_normalized": normalized_sum / count,
            "max_abs_normalized": max_abs,
            "note": "normalized residual = (predicted - observed) / max(mean |observed|, 1); observed rows and scale factors are reported",
        },
        "fim": {
            "eigenvalues": eigenvalues,
            "rank": rank,
            "parameter_count": specs.len(),
            "condition_number": condition_number,
            "diagonal": fim_diagonal,
            "matrix": fim,
            "note": "Fisher information = J^T J of data residuals at the calibrated candidate; unregularized",
        },
        "fim_scaling": fim_scaling,
        "correlation_matrix": correlation,
        "strong_correlation_pairs": strong_pairs,
        "uncertainty": uncertainty,
        "posterior": {
            "sigma_squared": sigma_squared,
            "degrees_of_freedom": degrees,
            "note": "diagonal covariance ~ sigma^2 * (FIM + tiny ridge)^-1; weak/rank-deficient directions are flagged",
        },
        "observations": {
            "rows": builder.observations.len(),
            "horizon_min": builder.horizon_min,
            "metrics": builder.scales.keys().cloned().collect::<Vec<_>>(),
            "scales": builder.scales,
        },
        "recommendation": recommendation,
    }))
}

/// Background worker loop: claims queued calibration jobs and processes them
/// one at a time, honoring cancellation requests between simulation steps.
pub fn spawn_calibration_worker(store: Store) {
    let _ = thread::Builder::new()
        .name("aquapilot-calibration".to_owned())
        .spawn(move || loop {
            match store.claim_next_calibration_job() {
                Ok(Some(job)) => process_job(&store, &job),
                Ok(None) => thread::sleep(Duration::from_millis(40)),
                Err(error) => {
                    tracing::error!(%error, "calibration worker claim failed");
                    thread::sleep(Duration::from_millis(200));
                }
            }
        });
}

fn process_job(store: &Store, job: &CalibrationJobRecord) {
    let job_id = job.id.clone();
    let cancel = || store.calibration_cancel_requested(&job_id).unwrap_or(false);
    let request: CalibrationRequest = match serde_json::from_str(&job.request_json) {
        Ok(request) => request,
        Err(error) => {
            let message = format!("calibration request JSON is invalid: {error}");
            let _ = store.update_calibration_job(&job.id, "failed", None, Some(&message));
            let _ = store.append_audit(
                "calibration.failed",
                "calibration-worker",
                &job.id,
                None,
                None,
                &message,
            );
            return;
        }
    };
    let dataset = match store.get_dataset(&request.dataset_id) {
        Ok(Some(dataset)) => dataset,
        Ok(None) => {
            let message = format!("dataset `{}` not found", request.dataset_id);
            let _ = store.update_calibration_job(&job.id, "failed", None, Some(&message));
            let _ = store.append_audit(
                "calibration.failed",
                "calibration-worker",
                &job.id,
                None,
                None,
                &message,
            );
            return;
        }
        Err(error) => {
            let message = format!("failed to load dataset: {error}");
            let _ = store.update_calibration_job(&job.id, "failed", None, Some(&message));
            return;
        }
    };
    let rows = match parse_normalized(&dataset.csv_text) {
        Ok(rows) => rows,
        Err(message) => {
            let _ = store.update_calibration_job(&job.id, "failed", None, Some(&message));
            let _ = store.append_audit(
                "calibration.failed",
                "calibration-worker",
                &job.id,
                None,
                None,
                &message,
            );
            return;
        }
    };
    match run_calibration(&request, &rows, &cancel) {
        Ok(result) => {
            let result_json = result.to_string();
            if let Err(error) =
                store.update_calibration_job(&job.id, "succeeded", Some(&result_json), None)
            {
                tracing::error!(%error, "failed to store calibration result");
                return;
            }
            let summary = result["recommendation"]
                .as_str()
                .unwrap_or("calibration completed; requires manual approval");
            let _ = store.append_audit(
                "calibration.completed",
                "calibration-worker",
                &job.id,
                None,
                None,
                summary,
            );
        }
        Err(error) if error.cancelled => {
            let _ = store.update_calibration_job(&job.id, "cancelled", None, None);
            let _ = store.append_audit(
                "calibration.cancelled",
                "calibration-worker",
                &job.id,
                None,
                None,
                "calibration cancelled by operator request",
            );
        }
        Err(error) => {
            let _ = store.update_calibration_job(&job.id, "failed", None, Some(&error.message));
            let _ = store.append_audit(
                "calibration.failed",
                "calibration-worker",
                &job.id,
                None,
                None,
                &error.message,
            );
        }
    }
}

fn rows_from_observations(observations: &[Observation]) -> Vec<SampleRow> {
    observations
        .iter()
        .map(|observation| SampleRow {
            minute: observation.minute,
            cod: observation.values.get("cod").copied(),
            bod5: observation.values.get("bod").copied(),
            ss: observation.values.get("ss").copied(),
            nh4_n: observation.values.get("nh4_n").copied(),
            tn: observation.values.get("tn").copied(),
            do_mg_l: observation.values.get("do").copied(),
            ..SampleRow::default()
        })
        .collect()
}

/// Build a clearly synthetic observation dataset used by tests/demo. The
/// caller knows it comes from the BSM1 model, not a real plant.
pub fn synthetic_observations(
    _topology: &PlantTopology,
    params: &Asm1Params,
    times: &[f64],
) -> Result<Vec<SampleRow>, String> {
    Ok(rows_from_observations(&simulate_bsm1_observations(
        params, times,
    )?))
}

/// Create a CSV from synthetic BSM1 observations (clearly marked by caller as
/// synthetic). Used by tests and acceptance scripts.
pub fn observations_to_csv(rows: &[SampleRow]) -> String {
    let header = [
        "time_min",
        "flow_m3_h",
        "cod_mg_l",
        "bod5_mg_l",
        "ss_mg_l",
        "nh4_n_mg_l",
        "tn_mg_l",
        "do_mg_l",
    ];
    let fmt = |value: Option<f64>| value.map_or_else(String::new, |value| value.to_string());
    csv_text(
        &header,
        rows.iter().map(|row| {
            vec![
                row.minute.to_string(),
                row.flow_m3_h.unwrap_or(1000.0).to_string(),
                fmt(row.cod),
                fmt(row.bod5),
                fmt(row.ss),
                fmt(row.nh4_n),
                fmt(row.tn),
                fmt(row.do_mg_l),
            ]
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::parse_dataset;

    fn base_params() -> Asm1Params {
        Asm1Params::bsm1_15c()
    }

    #[test]
    fn recovers_known_mu_h_and_mu_a_from_synthetic_observations() {
        let mut truth = base_params();
        truth.mu_h_per_d = 5.0;
        truth.mu_a_per_d = 0.7;
        // Observations at 6, 18, 30, 42, 54 and 66 hours over a 4-day horizon.
        let times = vec![360.0, 1080.0, 1800.0, 2520.0, 3240.0, 3960.0];
        let rows = rows_from_observations(
            &simulate_bsm1_observations(&truth, &times).expect("synthetic observations"),
        );
        let csv = observations_to_csv(&rows);
        let parsed = parse_dataset(&csv, &HashMap::new()).expect("parse synthetic CSV");
        let normalized = parse_normalized(&parsed.normalized_csv).expect("normalized rows");
        let request = CalibrationRequest {
            name: "recover".to_owned(),
            dataset_id: "synthetic".to_owned(),
            model: "bsm1".to_owned(),
            parameters: vec!["mu_h".to_owned(), "mu_a".to_owned()],
            max_iterations: Some(8),
            initial_parameters: HashMap::new(),
            uncertainty: true,
        };
        let result = run_calibration(&request, &normalized, &|| false).expect("calibration");
        assert_eq!(result["auto_applied"], false);
        assert_eq!(
            result["uncertainty"]["laplace_ci95"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        assert!(
            result["uncertainty"]["profile_likelihood"]["mu_h"]["points"]
                .as_array()
                .unwrap()
                .len()
                >= 3
        );
        assert!(
            result["uncertainty"]["profile_likelihood"]["mu_h"]["best_objective"]
                .as_f64()
                .unwrap()
                .is_finite()
        );
        assert!(result["uncertainty"]["mcmc_laplace"]["rhat"].is_array());
        assert!(result["uncertainty"]["mcmc_laplace"]["ess"].is_array());
        assert_eq!(result["requires_approval"], true);
        assert_eq!(result["production_parameters_changed"], false);
        let params = result["parameters"].as_array().expect("parameters");
        let recovered_mu = params.iter().find(|p| p["key"] == "mu_h").expect("mu_h")["calibrated"]
            .as_f64()
            .expect("number");
        let recovered_mua = params.iter().find(|p| p["key"] == "mu_a").expect("mu_a")["calibrated"]
            .as_f64()
            .expect("number");
        assert!(
            (recovered_mu - 5.0).abs() / 5.0 < 0.15,
            "recovered mu_h {recovered_mu} should be close to 5.0"
        );
        assert!(
            (recovered_mua - 0.7).abs() / 0.7 < 0.20,
            "recovered mu_a {recovered_mua} should be close to 0.7"
        );
        assert!(result["fim"]["rank"].as_u64().unwrap() >= 1);
        assert!(
            result["objective"]["final"].as_f64().unwrap()
                < result["objective"]["initial"].as_f64().unwrap()
        );
    }

    #[test]
    fn rejects_unknown_parameter_and_short_data() {
        let request = CalibrationRequest {
            name: "bad".to_owned(),
            dataset_id: "x".to_owned(),
            model: "bsm1".to_owned(),
            parameters: vec!["y_h".to_owned()],
            max_iterations: None,
            initial_parameters: HashMap::new(),
            uncertainty: false,
        };
        let rows = vec![SampleRow {
            minute: 60.0,
            cod: Some(40.0),
            ..SampleRow::default()
        }];
        let error = run_calibration(&request, &rows, &|| false).expect_err("must fail");
        assert!(!error.cancelled);
    }

    #[test]
    fn cancellation_is_reported() {
        let times = vec![360.0, 1080.0, 1800.0, 2520.0];
        let rows = rows_from_observations(
            &simulate_bsm1_observations(&base_params(), &times).expect("rows"),
        );
        let request = CalibrationRequest {
            name: "cancel".to_owned(),
            dataset_id: "synthetic".to_owned(),
            model: "bsm1".to_owned(),
            parameters: vec!["mu_h".to_owned()],
            max_iterations: None,
            initial_parameters: HashMap::new(),
            uncertainty: false,
        };
        let error = run_calibration(&request, &rows, &|| true).expect_err("cancelled");
        assert!(error.cancelled);
    }

    #[test]
    fn nalgebra_linear_algebra_helpers_are_consistent() {
        let matrix = vec![vec![4.0, 1.0], vec![1.0, 3.0]];
        let solution = solve_linear(matrix.clone(), vec![1.0, 2.0]).expect("solution");
        assert!((4.0 * solution[0] + solution[1] - 1.0).abs() < 1.0e-10);
        assert!((solution[0] + 3.0 * solution[1] - 2.0).abs() < 1.0e-10);
        let inverse = invert_matrix(&matrix).expect("inverse");
        assert!(
            (matrix[0][0] * inverse[0][0] + matrix[0][1] * inverse[1][0] - 1.0).abs() < 1.0e-10
        );
        assert!((matrix[0][0] * inverse[0][1] + matrix[0][1] * inverse[1][1]).abs() < 1.0e-10);
        let eigenvalues = symmetric_eigenvalues(&matrix);
        let expected_high = 3.5 + 0.5 * 5.0_f64.sqrt();
        let expected_low = 3.5 - 0.5 * 5.0_f64.sqrt();
        assert!((eigenvalues[0] - expected_high).abs() < 1.0e-10);
        assert!((eigenvalues[1] - expected_low).abs() < 1.0e-10);
        let singular = vec![vec![1.0, 2.0], vec![2.0, 4.0]];
        assert!(solve_linear(singular.clone(), vec![1.0, 2.0]).is_none());
        assert!(invert_matrix(&singular).is_none());
    }
}
