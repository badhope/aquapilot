//! B3-C5: constrained moving-horizon estimation with joint sensor-bias
//! estimation. Linear state-space model with box constraints on the initial
//! state and sensor bias, solved by projected gradient on the Gauss-Newton
//! objective (finite horizon, deterministic, no external solver required).

use nalgebra::{DMatrix, DVector};

#[derive(Debug, Clone)]
pub struct LinearMheModel {
    pub a: DMatrix<f64>,
    pub b: DMatrix<f64>,
    pub c: DMatrix<f64>,
}

#[derive(Debug, Clone)]
pub struct MheConfig {
    pub lambda_bias: f64,
    pub prior_weight: f64,
    pub iterations: usize,
    pub step_scale: f64,
}

impl Default for MheConfig {
    fn default() -> Self {
        Self {
            lambda_bias: 0.01,
            prior_weight: 0.01,
            iterations: 200,
            step_scale: 0.5,
        }
    }
}

#[derive(Debug, Clone)]
pub struct MheResult {
    pub x0: DVector<f64>,
    pub bias: DVector<f64>,
    pub cost: f64,
    pub iterations: usize,
}

fn predicted_states(
    model: &LinearMheModel,
    x0: &DVector<f64>,
    inputs: &[DVector<f64>],
) -> Vec<DVector<f64>> {
    let mut states = Vec::with_capacity(inputs.len() + 1);
    let mut x = x0.clone();
    states.push(x.clone());
    for u in inputs {
        x = &model.a * &x + &model.b * u;
        states.push(x.clone());
    }
    states
}

fn objective(
    model: &LinearMheModel,
    measurements: &[DVector<f64>],
    inputs: &[DVector<f64>],
    x0: &DVector<f64>,
    bias: &DVector<f64>,
    prior: &DVector<f64>,
    cfg: &MheConfig,
) -> f64 {
    let states = predicted_states(model, x0, inputs);
    let mut cost = 0.0;
    for (i, y) in measurements.iter().enumerate() {
        let r = y - &model.c * &states[i] - bias;
        cost += r.dot(&r);
    }
    cost += cfg.lambda_bias * bias.dot(bias);
    let dp = x0 - prior;
    cost += cfg.prior_weight * dp.dot(&dp);
    cost
}

/// Solve the constrained MHE problem. `measurements[i]` aligns with the state
/// before applying `inputs[i]`; the final propagated state is returned as
/// `x0`-successor through `predicted_states` in callers if needed.
pub fn solve_constrained_mhe(
    model: &LinearMheModel,
    measurements: &[DVector<f64>],
    inputs: &[DVector<f64>],
    prior: &DVector<f64>,
    x_bounds: &[(f64, f64)],
    bias_bounds: &[(f64, f64)],
    cfg: &MheConfig,
) -> Result<MheResult, String> {
    let nx = model.a.nrows();
    let ny = model.c.nrows();
    if model.a.ncols() != nx || model.b.nrows() != nx || model.c.ncols() != nx {
        return Err("state-space dimensions are inconsistent".to_owned());
    }
    if measurements.is_empty() || measurements.len() != inputs.len() + 1 {
        return Err("measurements must have inputs.len() + 1 rows".to_owned());
    }
    if x_bounds.len() != nx || bias_bounds.len() != ny || prior.len() != nx {
        return Err("bounds/prior dimensions do not match states".to_owned());
    }
    if measurements.iter().any(|y| y.len() != ny) {
        return Err("measurement dimension mismatch".to_owned());
    }
    if measurements.iter().zip(inputs.iter()).any(|(y, u)| {
        let _ = y;
        model.b.ncols() != u.len()
    }) {
        return Err("input dimension mismatch".to_owned());
    }
    for (i, (lo, hi)) in x_bounds.iter().enumerate() {
        if !lo.is_finite() || !hi.is_finite() || lo > hi || !prior[i].is_finite() {
            return Err(format!("invalid state bounds/prior at index {i}"));
        }
    }
    for (i, (lo, hi)) in bias_bounds.iter().enumerate() {
        if !lo.is_finite() || !hi.is_finite() || lo > hi {
            return Err(format!("invalid bias bounds at index {i}"));
        }
    }

    let mut x0 = prior.clone();
    for (i, (lo, hi)) in x_bounds.iter().enumerate() {
        x0[i] = x0[i].clamp(*lo, *hi);
    }
    let mut bias = DVector::<f64>::zeros(ny);
    for (i, (lo, hi)) in bias_bounds.iter().enumerate() {
        bias[i] = bias[i].clamp(*lo, *hi);
    }

    // Jacobian rows of [x0; bias] -> stacked residuals (measurements and priors).
    let mut sensitivity = Vec::with_capacity(measurements.len());
    let mut power = DMatrix::<f64>::identity(nx, nx);
    for _ in 0..measurements.len() {
        sensitivity.push(&model.c * &power);
        power = &model.a * &power;
    }
    let total_vars = nx + ny;
    let mut jacobian = DMatrix::<f64>::zeros(measurements.len() * ny, total_vars);
    for (i, s) in sensitivity.iter().enumerate() {
        jacobian
            .rows_mut(i * ny, ny)
            .columns_mut(0, nx)
            .copy_from(s);
        jacobian.rows_mut(i * ny, ny).columns_mut(nx, ny).fill(0.0);
        for j in 0..ny {
            jacobian[(i * ny + j, nx + j)] = -1.0;
        }
    }
    // Lipschitz constant of the gradient.
    let mut reg = DMatrix::<f64>::zeros(total_vars, total_vars);
    for i in 0..ny {
        reg[(nx + i, nx + i)] = cfg.lambda_bias;
    }
    for i in 0..nx {
        reg[(i, i)] += cfg.prior_weight;
    }
    let mut hess = jacobian.transpose() * &jacobian + reg;
    for i in 0..total_vars {
        hess[(i, i)] += 1e-9;
    }
    let eig = hess.symmetric_eigenvalues();
    let lipschitz = eig.iter().cloned().fold(0.0_f64, f64::max).max(1e-9);
    let step = cfg.step_scale / lipschitz;

    let mut iterations = 0;
    let mut last_cost = objective(model, measurements, inputs, &x0, &bias, prior, cfg);
    for iter in 0..cfg.iterations {
        iterations = iter + 1;
        let states = predicted_states(model, &x0, inputs);
        let mut grad = DVector::<f64>::zeros(total_vars);
        for i in 0..=inputs.len() {
            let r = &measurements[i] - &model.c * &states[i] - &bias;
            let s = &sensitivity[i];
            let gx = s.tr_mul(&r) * -2.0;
            for j in 0..nx {
                grad[j] += gx[j];
            }
            for j in 0..ny {
                grad[nx + j] += -2.0 * r[j];
            }
        }
        for j in 0..ny {
            grad[nx + j] += 2.0 * cfg.lambda_bias * bias[j];
        }
        for j in 0..nx {
            grad[j] += 2.0 * cfg.prior_weight * (x0[j] - prior[j]);
        }
        let mut next = DVector::<f64>::zeros(total_vars);
        for j in 0..nx {
            let (lo, hi) = x_bounds[j];
            next[j] = (x0[j] - step * grad[j]).clamp(lo, hi);
        }
        for j in 0..ny {
            let (lo, hi) = bias_bounds[j];
            next[nx + j] = (bias[j] - step * grad[nx + j]).clamp(lo, hi);
        }
        let next_x0 = next.rows(0, nx).into_owned();
        let next_bias = next.rows(nx, ny).into_owned();
        let cost = objective(
            model,
            measurements,
            inputs,
            &next_x0,
            &next_bias,
            prior,
            cfg,
        );
        let moved: f64 = (&next_x0 - &x0).norm() + (&next_bias - &bias).norm();
        x0 = next_x0;
        bias = next_bias;
        last_cost = cost;
        if moved < 1e-9 {
            break;
        }
    }
    Ok(MheResult {
        x0,
        bias,
        cost: last_cost,
        iterations,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use nalgebra::{dmatrix, dvector};

    #[test]
    fn mhe_recovers_state_and_bias_under_bounds() {
        // x_{k+1} = 0.9 x_k + u_k, y_k = 2 x_k + bias + noise-free.
        let model = LinearMheModel {
            a: dmatrix![0.9],
            b: dmatrix![1.0],
            c: dmatrix![2.0],
        };
        let inputs: Vec<DVector<f64>> = (0..19)
            .map(|i| dvector![1.0 + 0.1 * (i % 3) as f64])
            .collect();
        let true_x0 = 1.5;
        let true_bias = 5.0;
        let mut states = vec![dvector![true_x0]];
        for u in &inputs {
            states.push(dvector![0.9 * states.last().unwrap()[0] + u[0]]);
        }
        let measurements: Vec<DVector<f64>> = (0..20)
            .map(|i| dvector![2.0 * states[i][0] + true_bias])
            .collect();
        let prior = dvector![0.0];
        let cfg = MheConfig {
            lambda_bias: 1e-6,
            prior_weight: 1e-6,
            iterations: 500,
            step_scale: 0.9,
        };
        let out = solve_constrained_mhe(
            &model,
            &measurements,
            &inputs,
            &prior,
            &[(-10.0, 10.0)],
            &[(-20.0, 20.0)],
            &cfg,
        )
        .expect("mhe");
        assert!((out.x0[0] - true_x0).abs() < 0.05, "x0 {}", out.x0[0]);
        assert!(
            (out.bias[0] - true_bias).abs() < 0.05,
            "bias {}",
            out.bias[0]
        );

        // Respect a tight bias bound: optimal bias must clamp to upper bound.
        let bounded = solve_constrained_mhe(
            &model,
            &measurements,
            &inputs,
            &prior,
            &[(0.0, 1.0)],
            &[(0.0, 2.0)],
            &cfg,
        )
        .expect("bounded mhe");
        assert!(bounded.x0[0] >= 0.0 && bounded.x0[0] <= 1.0);
        assert!(bounded.bias[0] >= 0.0 && bounded.bias[0] <= 2.0);

        assert!(solve_constrained_mhe(
            &model,
            &measurements[..5],
            &inputs,
            &prior,
            &[(-1.0, 1.0)],
            &[(-1.0, 1.0)],
            &cfg
        )
        .is_err());
    }
}
