//! Batch-2 solver spike: Dormand-Prince RK45 adaptive explicit ODE solver.
//!
//! This module is intentionally not wired into the production fixed-step
//! simulator yet (B2-N1 spike, B2-N2 will decide production integration
//! after a stiff implicit solver comparison). It gives AquaPilot a measured,
//! license-clean Rust baseline for adaptive step/error control.

use std::time::Instant;

/// Adaptive RK45 (Dormand-Prince 5(4)) options.
#[derive(Debug, Clone, Copy)]
pub struct Rk45Options {
    pub rtol: f64,
    pub atol: f64,
    pub initial_dt: f64,
    pub min_dt: f64,
    pub max_dt: f64,
    pub max_steps: usize,
}

impl Default for Rk45Options {
    fn default() -> Self {
        Self {
            rtol: 1.0e-5,
            atol: 1.0e-5,
            initial_dt: 1.0e-2,
            min_dt: 1.0e-9,
            max_dt: 1.0,
            max_steps: 200_000,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Rk45Stats {
    pub steps: usize,
    pub rejected: usize,
    pub rhs_evals: usize,
    pub final_dt: f64,
}

#[derive(Debug, Clone)]
pub struct Rk45Outcome {
    pub y: Vec<f64>,
    pub stats: Rk45Stats,
    pub elapsed_ms: f64,
}

/// Integrate `dy/dt = f(t, y)` from `t0` to `t1` with embedded RK45 error
/// control. Returns the final state and step/rhs counters.
pub fn rk45_integrate<F>(
    y0: &[f64],
    t0: f64,
    t1: f64,
    mut f: F,
    opts: &Rk45Options,
) -> Result<Rk45Outcome, String>
where
    F: FnMut(f64, &[f64]) -> Vec<f64>,
{
    if y0.is_empty() || !t0.is_finite() || !t1.is_finite() || t1 < t0 {
        return Err("invalid RK45 integration bounds".to_owned());
    }
    let n = y0.len();
    let mut y = y0.to_vec();
    let mut t = t0;
    let mut h = opts.initial_dt.clamp(opts.min_dt, opts.max_dt);
    let mut stats = Rk45Stats::default();
    let started = Instant::now();
    let mut k1 = f(t, &y);
    stats.rhs_evals += 1;
    while t < t1 - 1e-15 {
        if stats.steps + stats.rejected >= opts.max_steps {
            return Err("RK45 exceeded max_steps".to_owned());
        }
        let h_try = h.min(t1 - t).min(opts.max_dt);
        let mut y_stage = vec![0.0; n];
        for i in 0..n {
            y_stage[i] = y[i] + h_try * (0.2 * k1[i]);
        }
        let k2 = f(t + h_try * 0.2, &y_stage);
        for i in 0..n {
            y_stage[i] = y[i] + h_try * (3.0 / 40.0 * k1[i] + 9.0 / 40.0 * k2[i]);
        }
        let k3 = f(t + h_try * 0.3, &y_stage);
        for i in 0..n {
            y_stage[i] =
                y[i] + h_try * (44.0 / 45.0 * k1[i] - 56.0 / 15.0 * k2[i] + 32.0 / 9.0 * k3[i]);
        }
        let k4 = f(t + h_try * 0.8, &y_stage);
        for i in 0..n {
            y_stage[i] = y[i]
                + h_try
                    * (19372.0 / 6561.0 * k1[i] - 25360.0 / 2187.0 * k2[i]
                        + 64448.0 / 6561.0 * k3[i]
                        - 212.0 / 729.0 * k4[i]);
        }
        let k5 = f(t + h_try * 8.0 / 9.0, &y_stage);
        for i in 0..n {
            y_stage[i] = y[i]
                + h_try
                    * (9017.0 / 3168.0 * k1[i] - 355.0 / 33.0 * k2[i]
                        + 46732.0 / 5247.0 * k3[i]
                        + 49.0 / 176.0 * k4[i]
                        - 5103.0 / 18656.0 * k5[i]);
        }
        let k6 = f(t + h_try, &y_stage);
        stats.rhs_evals += 5;
        // 5th order solution
        let mut y_next = vec![0.0; n];
        for i in 0..n {
            y_next[i] = y[i]
                + h_try
                    * (35.0 / 384.0 * k1[i] + 500.0 / 1113.0 * k3[i] + 125.0 / 192.0 * k4[i]
                        - 2187.0 / 6784.0 * k5[i]
                        + 11.0 / 84.0 * k6[i]);
        }
        let k7 = f(t + h_try, &y_next);
        stats.rhs_evals += 1;
        // error estimate (4th vs 5th order)
        let mut err_sq = 0.0;
        for i in 0..n {
            let y4 = y[i]
                + h_try
                    * (5179.0 / 57600.0 * k1[i] + 7571.0 / 16695.0 * k3[i] + 393.0 / 640.0 * k4[i]
                        - 92097.0 / 339200.0 * k5[i]
                        + 187.0 / 2100.0 * k6[i]
                        + 1.0 / 40.0 * k7[i]);
            let scale = opts.atol + opts.rtol * y[i].abs().max(y_next[i].abs());
            let ratio = (y_next[i] - y4) / scale.max(1.0e-30);
            err_sq += ratio * ratio;
        }
        let err = (err_sq / n as f64).sqrt();
        if !err.is_finite() {
            h *= 0.25;
            stats.rejected += 1;
            if h < opts.min_dt {
                return Err("RK45 non-finite error estimate".to_owned());
            }
            continue;
        }
        if err <= 1.0 {
            t += h_try;
            y = y_next;
            k1 = k7;
            stats.steps += 1;
            let factor = if err < 1e-16 {
                5.0
            } else {
                (0.9 * err.powf(-0.2)).clamp(0.2, 5.0)
            };
            // If the step was truncated by t1, do not grow h based on it.
            if h_try >= h - 1e-15 {
                h = (h * factor).clamp(opts.min_dt, opts.max_dt);
            }
        } else {
            let factor = (0.9 * err.powf(-0.2)).clamp(0.1, 0.5);
            h = (h_try * factor).max(opts.min_dt);
            stats.rejected += 1;
            if h <= opts.min_dt {
                return Err("RK45 step below min_dt".to_owned());
            }
        }
        stats.final_dt = h;
    }
    Ok(Rk45Outcome {
        y,
        stats,
        elapsed_ms: started.elapsed().as_secs_f64() * 1000.0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use aquapilot_model::{reaction_rates, Asm1Params, Asm1State};

    #[test]
    fn rk45_solves_linear_decay_to_tolerance() {
        let opts = Rk45Options {
            rtol: 1e-7,
            atol: 1e-9,
            ..Rk45Options::default()
        };
        let out = rk45_integrate(&[1.0], 0.0, 2.0, |_t, y| vec![-0.5 * y[0]], &opts).unwrap();
        let exact = (-1.0_f64).exp();
        assert!((out.y[0] - exact).abs() < 1e-6, "{} vs {exact}", out.y[0]);
        assert!(out.stats.steps < 100, "steps {}", out.stats.steps);
    }

    fn fixed_rk4_asm1(y0: &[f64], params: &Asm1Params, t_end: f64, dt: f64) -> (Vec<f64>, usize) {
        let rhs = |y: &[f64]| -> Vec<f64> {
            let state = Asm1State::from_values(y.try_into().unwrap());
            reaction_rates(&state, params, 20.0).values().to_vec()
        };
        let mut y = y0.to_vec();
        let mut t = 0.0;
        let mut steps = 0;
        while t < t_end - 1e-12 {
            let h = dt.min(t_end - t);
            let k1 = rhs(&y);
            let y2: Vec<f64> = y.iter().zip(&k1).map(|(a, b)| a + 0.5 * h * b).collect();
            let k2 = rhs(&y2);
            let y3: Vec<f64> = y.iter().zip(&k2).map(|(a, b)| a + 0.5 * h * b).collect();
            let k3 = rhs(&y3);
            let y4: Vec<f64> = y.iter().zip(&k3).map(|(a, b)| a + h * b).collect();
            let k4 = rhs(&y4);
            for i in 0..y.len() {
                y[i] += h / 6.0 * (k1[i] + 2.0 * k2[i] + 2.0 * k3[i] + k4[i]);
                y[i] = y[i].max(0.0);
            }
            t += h;
            steps += 1;
        }
        (y, steps)
    }

    #[test]
    fn asm1_batch_solver_spike_accuracy_and_steps() {
        let params = Asm1Params::default();
        let state = Asm1State {
            ss: 120.0,
            xs: 80.0,
            xbh: 1500.0,
            xba: 200.0,
            xp: 50.0,
            so: 2.0,
            sno: 1.0,
            snh: 25.0,
            snd: 2.0,
            xnd: 3.0,
            salk: 220.0,
            ..Asm1State::zeros()
        };
        let y0 = state.values().to_vec();
        let t_end = 24.0;
        let started = Instant::now();
        let (reference, fixed_steps) = fixed_rk4_asm1(&y0, &params, t_end, 0.001);
        let fixed_ms = started.elapsed().as_secs_f64() * 1000.0;

        let opts = Rk45Options {
            rtol: 1e-5,
            atol: 1e-5,
            initial_dt: 1e-2,
            min_dt: 1e-9,
            max_dt: 0.25,
            max_steps: 200_000,
        };
        let started = Instant::now();
        let out = rk45_integrate(
            &y0,
            0.0,
            t_end,
            |_t, y| {
                let s = Asm1State::from_values(y.try_into().unwrap());
                reaction_rates(&s, &params, 20.0).values().to_vec()
            },
            &opts,
        )
        .expect("adaptive ASM1");
        let adaptive_ms = started.elapsed().as_secs_f64() * 1000.0;
        let mut max_rel = 0.0_f64;
        for (a, b) in out.y.iter().zip(&reference) {
            let denom = b.abs().max(1.0);
            max_rel = max_rel.max((a - b).abs() / denom);
        }
        eprintln!(
            "solver-spike asm1_batch t=24h fixed_rk4(dt=1e-3h) steps={fixed_steps} ms={fixed_ms:.3}; rk45 steps={} rejected={} rhs={} ms={adaptive_ms:.3} max_rel_err={max_rel:.3e}",
            out.stats.steps, out.stats.rejected, out.stats.rhs_evals
        );
        assert!(
            out.y.iter().all(|v| v.is_finite() && *v >= -1e-3),
            "state min {} clamp tolerance exceeded",
            out.y.iter().fold(f64::INFINITY, |a, b| a.min(*b))
        );
        assert!(max_rel < 5e-3, "max relative error {max_rel}");
        assert!(out.stats.steps < fixed_steps);
    }
}
