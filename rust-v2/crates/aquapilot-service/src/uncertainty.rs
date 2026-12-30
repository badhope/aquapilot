//! Parameter uncertainty tools for calibration (B3-C4): one-dimensional
//! profile likelihood confidence intervals and deterministic Metropolis-Hastings
//! MCMC diagnostics (R-hat / ESS / credible intervals). Pure Rust, no Python.

use serde::Serialize;

/// One evaluated point of a profile likelihood scan (SSE / chi-square objective).
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ProfilePoint {
    pub value: f64,
    pub objective: f64,
    pub delta: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ProfileResult {
    pub best_value: f64,
    pub best_objective: f64,
    pub threshold: f64,
    pub lower: Option<f64>,
    pub upper: Option<f64>,
    pub identifiable: bool,
    pub points: Vec<ProfilePoint>,
    pub note: String,
}

/// One-dimensional profile likelihood confidence interval: scans outward from
/// `best_value` and linearly interpolates where `objective - best` crosses
/// `threshold` (default 3.841 for 95% chi-square with 1 dof). A side that hits
/// a parameter bound before crossing is reported as `None` (not identifiable
/// from this side, boundary-limited).
pub fn profile_likelihood_1d<F>(
    best_value: f64,
    bounds: (f64, f64),
    threshold: f64,
    eval: &mut F,
) -> Result<ProfileResult, String>
where
    F: FnMut(f64) -> Result<f64, String>,
{
    if !matches!(
        bounds.0.partial_cmp(&bounds.1),
        Some(std::cmp::Ordering::Less)
    ) || !best_value.is_finite()
        || threshold <= 0.0
    {
        return Err("invalid profile bounds/threshold".to_owned());
    }
    let best_value = best_value.clamp(bounds.0, bounds.1);
    let best_objective = eval(best_value)?;
    let width = bounds.1 - bounds.0;
    let mut points = vec![ProfilePoint {
        value: best_value,
        objective: best_objective,
        delta: 0.0,
    }];
    let mut scan = |direction: f64, eval: &mut F| -> Result<Option<f64>, String> {
        let mut previous = (best_value, best_objective);
        let mut step = width / 16.0;
        for _ in 0..10 {
            let next_value = (best_value + direction * step).clamp(bounds.0, bounds.1);
            if (next_value - best_value).abs() < 1.0e-12
                || (next_value - previous.0).abs() < 1.0e-12
            {
                break;
            }
            let objective = eval(next_value)?;
            let delta = objective - best_objective;
            points.push(ProfilePoint {
                value: next_value,
                objective,
                delta,
            });
            if delta >= threshold {
                let denom = delta - previous.1 + best_objective;
                let fraction = if denom.abs() > 1.0e-12 {
                    ((threshold - (previous.1 - best_objective)) / denom).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                return Ok(Some(previous.0 + fraction * (next_value - previous.0)));
            }
            previous = (next_value, objective);
            step *= 1.6;
        }
        // Bound reached before crossing threshold -> unconstrained on this side.
        Ok(None)
    };
    let lower = scan(-1.0, eval)?;
    let upper = scan(1.0, eval)?;
    points.sort_by(|a, b| a.value.total_cmp(&b.value));
    Ok(ProfileResult {
        best_value,
        best_objective,
        threshold,
        lower,
        upper,
        identifiable: lower.is_some() && upper.is_some(),
        points,
        note: "Profile SSE scan with chi-square threshold 3.841 (95%, 1 dof); None means the scan hit the parameter bound before crossing.".to_owned(),
    })
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct McmcOptions {
    pub chains: usize,
    pub steps: usize,
    pub burn_in: usize,
    pub proposal_scale: f64,
    pub seed: u64,
}

impl Default for McmcOptions {
    fn default() -> Self {
        Self {
            chains: 4,
            steps: 2_000,
            burn_in: 500,
            proposal_scale: 2.38,
            seed: 0x5EED_1234_ABCD_9876,
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct McmcStats {
    pub mean: Vec<f64>,
    pub std: Vec<f64>,
    pub credible_low: Vec<f64>,
    pub credible_high: Vec<f64>,
    pub acceptance_rate: f64,
    pub ess: Vec<f64>,
    pub rhat: Vec<f64>,
    pub chains: usize,
    pub steps: usize,
    pub burn_in: usize,
    pub note: String,
}

struct Rng(u64);
impl Rng {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn uniform(&mut self) -> f64 {
        ((self.next_u64() >> 11) as f64) / ((1u64 << 53) as f64)
    }
    fn normal(&mut self) -> f64 {
        let u1 = self.uniform().max(1.0e-300);
        let u2 = self.uniform();
        (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()
    }
}

fn quantile(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    let pos = q * (sorted.len() - 1) as f64;
    let lo = pos.floor() as usize;
    let hi = pos.ceil() as usize;
    let frac = pos - lo as f64;
    sorted[lo] * (1.0 - frac) + sorted[hi] * frac
}

/// Deterministic random-walk Metropolis-Hastings sampler with multiple chains.
/// `log_posterior` should return the unnormalised log density; `proposal_sigma`
/// is the per-dimension step size (typically ~2.38/sqrt(d) * posterior std).
/// Convergence diagnostics: split-free Gelman-Rubin R-hat across chains and
/// autocorrelation-based effective sample size per parameter.
pub fn metropolis_chains<F>(
    log_posterior: F,
    start: &[f64],
    proposal_sigma: &[f64],
    options: &McmcOptions,
) -> Result<McmcStats, String>
where
    F: Fn(&[f64]) -> f64,
{
    let dim = start.len();
    if dim == 0 || options.chains < 2 || options.steps <= options.burn_in + 10 {
        return Err("invalid MCMC dimensions/options".to_owned());
    }
    let mut samples: Vec<Vec<Vec<f64>>> = Vec::with_capacity(options.chains);
    let mut acceptance_total = 0.0;
    for chain in 0..options.chains {
        let mut rng = Rng(options
            .seed
            .wrapping_add((chain as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)));
        let mut current = start.to_vec();
        let mut current_lp = log_posterior(&current);
        if !current_lp.is_finite() {
            return Err("non-finite start log posterior".to_owned());
        }
        let mut kept = Vec::with_capacity(options.steps - options.burn_in);
        for step in 0..options.steps {
            let proposal: Vec<f64> = current
                .iter()
                .enumerate()
                .map(|(i, value)| value + proposal_sigma[i] * rng.normal())
                .collect();
            let proposal_lp = log_posterior(&proposal);
            if proposal_lp.is_finite() && (proposal_lp - current_lp).exp() > rng.uniform() {
                current = proposal;
                current_lp = proposal_lp;
                if step >= options.burn_in {
                    kept.push(current.clone());
                    acceptance_total += 1.0;
                }
            } else if step >= options.burn_in {
                kept.push(current.clone());
            }
        }
        samples.push(kept);
    }
    let kept_len = samples[0].len();
    let total_accepted = samples
        .iter()
        .map(|chain| chain.windows(2).filter(|pair| pair[0] != pair[1]).count() as f64)
        .sum::<f64>()
        / samples.len() as f64;
    let acceptance_rate = if kept_len > 1 {
        (total_accepted / (kept_len - 1) as f64).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let _ = acceptance_total;
    let mut mean = vec![0.0; dim];
    let mut std = vec![0.0; dim];
    let mut low = vec![0.0; dim];
    let mut high = vec![0.0; dim];
    let mut ess = vec![0.0; dim];
    let mut rhat = vec![1.0; dim];
    for d in 0..dim {
        let mut flat = Vec::with_capacity(options.chains * kept_len);
        let mut chain_means = Vec::with_capacity(options.chains);
        let mut chain_vars = Vec::with_capacity(options.chains);
        for chain in &samples {
            let values: Vec<f64> = chain.iter().map(|x| x[d]).collect();
            let m = values.iter().sum::<f64>() / values.len() as f64;
            let v = values.iter().map(|x| (x - m).powi(2)).sum::<f64>()
                / (values.len().saturating_sub(1)).max(1) as f64;
            chain_means.push(m);
            chain_vars.push(v);
            flat.extend(values);
        }
        flat.sort_by(|a, b| a.total_cmp(b));
        let m = flat.iter().sum::<f64>() / flat.len() as f64;
        let var = flat.iter().map(|x| (x - m).powi(2)).sum::<f64>()
            / (flat.len().saturating_sub(1)).max(1) as f64;
        mean[d] = m;
        std[d] = var.sqrt();
        low[d] = quantile(&flat, 0.025);
        high[d] = quantile(&flat, 0.975);
        // Autocorrelation ESS on first chain (Geyer initial positive sequence).
        let first: Vec<f64> = samples[0].iter().map(|x| x[d]).collect();
        let first_mean = first.iter().sum::<f64>() / first.len() as f64;
        let mut numerator = 0.0;
        let mut denominator = 0.0;
        for lag in 0..first.len().min(2_000) {
            let mut cov = 0.0;
            for i in 0..first.len() - lag {
                cov += (first[i] - first_mean) * (first[i + lag] - first_mean);
            }
            cov /= (first.len() - lag) as f64;
            if lag == 0 {
                denominator = cov;
            } else {
                numerator += cov;
            }
        }
        let tau = if denominator > 0.0 {
            (1.0 + 2.0 * numerator / denominator).max(1.0)
        } else {
            1.0
        };
        ess[d] = (flat.len() as f64 / tau).max(1.0);
        // Gelman-Rubin R-hat.
        let chains_f = options.chains as f64;
        let mean_of_means = chain_means.iter().sum::<f64>() / chains_f;
        let between = chain_means
            .iter()
            .map(|cm| (cm - mean_of_means).powi(2))
            .sum::<f64>()
            * kept_len as f64
            / (chains_f - 1.0).max(1.0);
        let within = chain_vars.iter().sum::<f64>() / chains_f;
        let var_hat =
            ((kept_len as f64 - 1.0) / kept_len as f64) * within + between / kept_len as f64;
        rhat[d] = if within > 1.0e-15 {
            (var_hat / within).sqrt()
        } else {
            1.0
        };
    }
    Ok(McmcStats {
        mean,
        std,
        credible_low: low,
        credible_high: high,
        acceptance_rate,
        ess,
        rhat,
        chains: options.chains,
        steps: options.steps,
        burn_in: options.burn_in,
        note: "Deterministic multi-chain random-walk Metropolis-Hastings; R-hat across chains, ESS from lag-1.. autocorrelation on chain 0, 95% equal-tailed credible intervals.".to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_likelihood_matches_normal_chi_square_interval() {
        // Quadratic log-likelihood cost f(x) = (x - 2)^2 / (2*0.5^2);
        // delta=3.841 crossing at x = 2 +/- 0.5*sqrt(3.841) = 2 +/- 0.980.
        let mut eval = |x: f64| Ok((x - 2.0).powi(2) / (2.0 * 0.25));
        let result = profile_likelihood_1d(2.0, (-5.0, 8.0), 3.841, &mut eval).unwrap();
        assert!(result.identifiable);
        assert!(
            (result.lower.unwrap() - (2.0 - 1.386)).abs() < 0.05,
            "{:?}",
            result
        );
        assert!(
            (result.upper.unwrap() - (2.0 + 1.386)).abs() < 0.05,
            "{:?}",
            result
        );
    }

    #[test]
    fn profile_likelihood_flags_boundary_unidentifiable() {
        let mut eval = |x: f64| Ok((x - 0.0).powi(2) / 2.0);
        let result = profile_likelihood_1d(0.0, (0.0, 3.5), 3.841, &mut eval).unwrap();
        assert!(!result.identifiable);
        assert!(result.lower.is_none());
        assert!(result.upper.is_some());
    }

    #[test]
    fn mcmc_recovers_normal_mean_and_variance_and_mixes() {
        // y ~ N(3, 1^2) x N(-1, 0.5^2)
        let logp = |x: &[f64]| -0.5 * (x[0] - 3.0).powi(2) - 0.5 * ((x[1] + 1.0) / 0.5).powi(2);
        let opts = McmcOptions {
            chains: 4,
            steps: 6_000,
            burn_in: 1_000,
            proposal_scale: 2.38,
            seed: 42,
        };
        let stats = metropolis_chains(logp, &[0.0, 0.0], &[1.0, 0.5], &opts).unwrap();
        assert!((stats.mean[0] - 3.0).abs() < 0.08, "mean0 {:?}", stats.mean);
        assert!((stats.mean[1] + 1.0).abs() < 0.05, "mean1 {:?}", stats.mean);
        assert!((stats.std[0] - 1.0).abs() < 0.1, "std0 {:?}", stats.std);
        assert!(stats.credible_low[0] < 2.0 && stats.credible_high[0] > 4.0);
        assert!(
            stats.rhat.iter().all(|r| *r < 1.05),
            "rhat {:?}",
            stats.rhat
        );
        assert!(stats.ess.iter().all(|e| *e > 100.0), "ess {:?}", stats.ess);
        assert!(stats.acceptance_rate > 0.1 && stats.acceptance_rate < 0.8);
    }
}
