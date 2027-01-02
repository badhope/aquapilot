//! B3-C3: DAE consistent-initialization core. Solves algebraic constraints
//! F(z) = 0 from an initial guess with box-bounded damped Newton iterations,
//! and diagnoses calibration parameters sitting on active bounds.

use nalgebra::{DMatrix, DVector};

#[derive(Debug, Clone, PartialEq)]
pub struct InitializationResult {
    pub z: Vec<f64>,
    pub residual_norm: f64,
    pub iterations: usize,
    pub converged: bool,
}

/// Solve `F(z)=0` with damped Newton iterations projected onto box bounds.
/// `eval` returns `(residual, jacobian)`; `None`/non-finite values are
/// rejected. The iteration stops when `||F||_inf <= tol`.
pub fn consistent_initialize<F>(
    initial: &[f64],
    bounds: &[(f64, f64)],
    tol: f64,
    max_iter: usize,
    mut eval: F,
) -> Result<InitializationResult, String>
where
    F: FnMut(&[f64]) -> Result<(Vec<f64>, Vec<Vec<f64>>), String>,
{
    let n = initial.len();
    if n == 0 || bounds.len() != n || initial.iter().any(|v| !v.is_finite()) {
        return Err("initial guess/bounds must be non-empty, aligned and finite".to_owned());
    }
    if !tol.is_finite() || tol <= 0.0 || max_iter == 0 || max_iter > 1000 {
        return Err("invalid tolerance or iteration limit".to_owned());
    }
    for (i, (lo, hi)) in bounds.iter().enumerate() {
        if !lo.is_finite() || !hi.is_finite() || lo > hi {
            return Err(format!("invalid bounds at index {i}"));
        }
    }
    let mut z: Vec<f64> = initial
        .iter()
        .enumerate()
        .map(|(i, v)| v.clamp(bounds[i].0, bounds[i].1))
        .collect();
    for iter in 0..max_iter {
        let (f, jac) = eval(&z)?;
        let m = f.len();
        if m == 0
            || jac.len() != m
            || jac.iter().any(|row| row.len() != n)
            || f.iter().any(|v| !v.is_finite())
        {
            return Err("residual/Jacobian dimensions must be consistent and finite".to_owned());
        }
        let norm = f.iter().fold(0.0_f64, |acc, v| acc.max(v.abs()));
        if norm <= tol {
            return Ok(InitializationResult {
                z,
                residual_norm: norm,
                iterations: iter,
                converged: true,
            });
        }
        let fv = DVector::from_column_slice(&f);
        let mut jm = DMatrix::zeros(m, n);
        for (r, row) in jac.iter().enumerate() {
            for (c, v) in row.iter().enumerate() {
                jm[(r, c)] = *v;
            }
        }
        // Normal equations with tiny Tikhonov regularisation so rank-deficient
        // Jacobians produce a least-squares step instead of failing.
        let mut lhs = jm.transpose() * &jm;
        for i in 0..n {
            lhs[(i, i)] += 1e-12;
        }
        let rhs = -(jm.transpose() * &fv);
        let Some(step) = lhs.lu().solve(&rhs) else {
            return Err("singular Newton system".to_owned());
        };
        let mut alpha = 1.0_f64;
        let base_norm = fv.norm();
        let mut accepted = false;
        for _ in 0..20 {
            let candidate: Vec<f64> = z
                .iter()
                .enumerate()
                .map(|(i, v)| (v + alpha * step[i]).clamp(bounds[i].0, bounds[i].1))
                .collect();
            let (fc, _) = eval(&candidate)?;
            let cnorm = fc.iter().fold(0.0_f64, |acc, v| acc.max(v.abs()));
            if fc.iter().all(|v| v.is_finite())
                && (cnorm < norm || (alpha * step.norm()).abs() == 0.0)
            {
                z = candidate;
                accepted = true;
                break;
            }
            alpha *= 0.5;
        }
        if !accepted {
            let _ = base_norm;
            return Ok(InitializationResult {
                z,
                residual_norm: norm,
                iterations: iter + 1,
                converged: false,
            });
        }
    }
    let (f, _) = eval(&z)?;
    let norm = f.iter().fold(0.0_f64, |acc, v| acc.max(v.abs()));
    Ok(InitializationResult {
        z,
        residual_norm: norm,
        iterations: max_iter,
        converged: norm <= tol,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct BoundDiagnosis {
    pub name: String,
    pub at_lower_bound: bool,
    pub at_upper_bound: bool,
    pub active: bool,
}

/// B3-C3: report which fitted calibration parameters ended on a bound.
pub fn diagnose_parameter_bounds(
    names: &[String],
    values: &[f64],
    bounds: &[(f64, f64)],
    tolerance: f64,
) -> Result<Vec<BoundDiagnosis>, String> {
    if names.len() != values.len()
        || names.len() != bounds.len()
        || !tolerance.is_finite()
        || tolerance < 0.0
    {
        return Err("names/values/bounds must align and tolerance >= 0".to_owned());
    }
    let mut out = Vec::with_capacity(values.len());
    for (i, ((name, value), (lo, hi))) in names.iter().zip(values).zip(bounds).enumerate() {
        if !value.is_finite() || !lo.is_finite() || !hi.is_finite() || lo > hi {
            return Err(format!("invalid parameter value/bounds at index {i}"));
        }
        let at_lower = (*value - *lo).abs() <= tolerance;
        let at_upper = (*value - *hi).abs() <= tolerance;
        out.push(BoundDiagnosis {
            name: name.clone(),
            at_lower_bound: at_lower,
            at_upper_bound: at_upper,
            active: at_lower || at_upper,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn damped_newton_solves_linear_dae_constraint() {
        // F(x,y) = [x + 2y - 3, 2x - y - 1] -> x=1, y=1.
        let initial = [-5.0, 4.0];
        let bounds = [(-10.0, 10.0), (-10.0, 10.0)];
        let res = consistent_initialize(&initial, &bounds, 1e-10, 50, |z| {
            Ok((
                vec![z[0] + 2.0 * z[1] - 3.0, 2.0 * z[0] - z[1] - 1.0],
                vec![vec![1.0, 2.0], vec![2.0, -1.0]],
            ))
        })
        .expect("init");
        assert!(res.converged, "resid {}", res.residual_norm);
        assert!((res.z[0] - 1.0).abs() < 1e-8 && (res.z[1] - 1.0).abs() < 1e-8);
        assert!(res.residual_norm <= 1e-10);
        assert!(consistent_initialize(&[], &[], 1e-6, 10, |_| Ok((vec![], vec![]))).is_err());
        assert!(
            consistent_initialize(&[0.0], &[(0.0, 1.0)], 0.0, 10, |_| Ok((
                vec![0.0],
                vec![vec![1.0]]
            )))
            .is_err()
        );
    }

    #[test]
    fn bound_diagnosis_flags_active_parameters() {
        let names = vec!["k_hyd".to_owned(), "mu".to_owned(), "theta".to_owned()];
        let values = [0.05, 2.0, 1.04];
        let bounds = [(0.05, 5.0), (0.1, 2.0), (0.95, 1.05)];
        let diag = diagnose_parameter_bounds(&names, &values, &bounds, 1e-9).expect("diag");
        assert!(diag[0].at_lower_bound && diag[0].active);
        assert!(diag[1].at_upper_bound && diag[1].active);
        assert!(!diag[2].active);
        assert!(diagnose_parameter_bounds(&names, &values[..1], &bounds, 1e-9).is_err());
    }
}
