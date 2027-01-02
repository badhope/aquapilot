//! MLOps core utilities (B4-M2/M4/M6): deterministic cross-validation folds,
//! metric aggregation with confidence intervals, drift diagnostics (PSI / KS /
//! mean shift) and model-card metadata. Pure Rust; no Python runtime.

use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::{RngExt, SeedableRng};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fold {
    pub train: Vec<usize>,
    pub test: Vec<usize>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct FoldSummary {
    pub folds: usize,
    pub values: Vec<f64>,
    pub mean: f64,
    pub std: f64,
    pub ci95_low: f64,
    pub ci95_high: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct DriftReport {
    pub psi: f64,
    pub ks_statistic: f64,
    pub mean_shift_pct: f64,
    pub drifted: bool,
    pub note: String,
}

fn shuffled_indices(n: usize, seed: u64) -> Vec<usize> {
    let mut indices: Vec<usize> = (0..n).collect();
    let mut rng = StdRng::seed_from_u64(seed);
    indices.shuffle(&mut rng);
    indices
}

/// Deterministic K-fold split; each sample appears in exactly one test fold.
pub fn kfold_indices(n: usize, k: usize, seed: u64) -> Result<Vec<Fold>, String> {
    if k < 2 || n < k {
        return Err(format!("k-fold requires k>=2 and n>=k (n={n}, k={k})"));
    }
    let order = shuffled_indices(n, seed);
    let mut folds: Vec<Fold> = (0..k)
        .map(|_| Fold {
            train: Vec::with_capacity(n - n / k),
            test: Vec::new(),
        })
        .collect();
    for (pos, sample) in order.into_iter().enumerate() {
        let test_fold = pos % k;
        for (fold_index, fold) in folds.iter_mut().enumerate() {
            if fold_index == test_fold {
                fold.test.push(sample);
            } else {
                fold.train.push(sample);
            }
        }
    }
    Ok(folds)
}

/// Deterministic stratified K-fold split: each class is distributed round-robin
/// across test folds, so every fold sees approximately the same class balance.
pub fn stratified_kfold_indices(
    labels: &[usize],
    k: usize,
    seed: u64,
) -> Result<Vec<Fold>, String> {
    if k < 2 || labels.len() < k {
        return Err(format!(
            "stratified k-fold requires k>=2 and n>=k (n={}, k={k})",
            labels.len()
        ));
    }
    let mut by_class: std::collections::BTreeMap<usize, Vec<usize>> =
        std::collections::BTreeMap::new();
    for (index, label) in labels.iter().enumerate() {
        by_class.entry(*label).or_default().push(index);
    }
    let mut test_folds: Vec<Vec<usize>> = vec![Vec::new(); k];
    let mut cursor = 0usize;
    for class_indices in by_class.values_mut() {
        class_indices.sort_unstable();
        // Internal deterministic shuffle of each class before round-robin.
        let mut rng =
            StdRng::seed_from_u64(seed ^ (cursor as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        class_indices.shuffle(&mut rng);
        for sample in class_indices.iter() {
            test_folds[cursor % k].push(*sample);
            cursor += 1;
        }
    }
    let mut folds = Vec::with_capacity(k);
    for test_fold in &mut test_folds {
        let mut test = test_fold.clone();
        test.sort_unstable();
        let test_set: std::collections::HashSet<usize> = test.iter().copied().collect();
        let train: Vec<usize> = (0..labels.len())
            .filter(|index| !test_set.contains(index))
            .collect();
        folds.push(Fold { train, test });
    }
    Ok(folds)
}

/// Expanding-window time-series splits: fold i trains on `[0, cut_i)` and tests
/// on the following contiguous block. No future sample leaks into training.
pub fn time_series_folds(n: usize, k: usize) -> Result<Vec<Fold>, String> {
    if k < 2 || n < k + 1 {
        return Err(format!(
            "time-series folds require k>=2 and n>=k+1 (n={n}, k={k})"
        ));
    }
    let initial_train = n / (k + 1);
    if initial_train == 0 {
        return Err("time-series folds need at least one initial training sample".to_owned());
    }
    let remaining = n - initial_train;
    let mut folds = Vec::with_capacity(k);
    for fold in 0..k {
        let start = initial_train + remaining * fold / k;
        let end = initial_train + remaining * (fold + 1) / k;
        folds.push(Fold {
            train: (0..start).collect(),
            test: (start..end).collect(),
        });
    }
    Ok(folds)
}

/// Mean / sample std / normal 95% CI (`mean ± 1.96 * std / sqrt(k)`) over folds.
pub fn summarize_folds(values: &[f64]) -> Result<FoldSummary, String> {
    if values.is_empty() || values.iter().any(|value| !value.is_finite()) {
        return Err("fold metrics must be non-empty finite numbers".to_owned());
    }
    let n = values.len() as f64;
    let mean = values.iter().sum::<f64>() / n;
    let variance = if values.len() > 1 {
        values
            .iter()
            .map(|value| (value - mean).powi(2))
            .sum::<f64>()
            / (n - 1.0)
    } else {
        0.0
    };
    let std = variance.sqrt();
    let half = 1.959_963_984_540_054 * std / n.sqrt();
    Ok(FoldSummary {
        folds: values.len(),
        values: values.to_vec(),
        mean,
        std,
        ci95_low: mean - half,
        ci95_high: mean + half,
    })
}

fn psi_component(expected_pct: f64, actual_pct: f64) -> f64 {
    let expected = expected_pct.max(0.000_1);
    let actual = actual_pct.max(0.000_1);
    (actual - expected) * (actual / expected).ln()
}

/// Population Stability Index with equal-frequency (decile) bins of the
/// expected baseline, plus a tiny epsilon so empty bins stay finite.
pub fn psi(expected: &[f64], actual: &[f64], bins: usize) -> Result<f64, String> {
    if expected.is_empty() || actual.is_empty() || bins < 2 {
        return Err("PSI requires non-empty samples and bins>=2".to_owned());
    }
    let mut sorted = expected.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let mut edges = Vec::with_capacity(bins + 1);
    edges.push(f64::NEG_INFINITY);
    for i in 1..bins {
        let pos = i as f64 * (sorted.len() - 1) as f64 / bins as f64;
        let lo = pos.floor() as usize;
        let hi = pos.ceil() as usize;
        let frac = pos - lo as f64;
        edges.push(sorted[lo] * (1.0 - frac) + sorted[hi] * frac);
    }
    edges.push(f64::INFINITY);
    let bin_counts = |values: &[f64]| -> Vec<f64> {
        let mut counts = vec![0.0; bins];
        for value in values {
            let mut placed = bins - 1;
            for bin in 0..bins {
                if *value <= edges[bin + 1] {
                    placed = bin;
                    break;
                }
            }
            counts[placed] += 1.0;
        }
        counts
    };
    let expected_counts = bin_counts(expected);
    let actual_counts = bin_counts(actual);
    let expected_total = expected.len() as f64;
    let actual_total = actual.len() as f64;
    let mut psi_value = 0.0;
    for bin in 0..bins {
        psi_value += psi_component(
            expected_counts[bin] / expected_total,
            actual_counts[bin] / actual_total,
        );
    }
    Ok(psi_value)
}

/// Two-sample Kolmogorov-Smirnov statistic `sup |F_expected - F_actual|`.
pub fn ks_statistic(expected: &[f64], actual: &[f64]) -> Result<f64, String> {
    if expected.is_empty() || actual.is_empty() {
        return Err("KS requires non-empty samples".to_owned());
    }
    let mut a = expected.to_vec();
    let mut b = actual.to_vec();
    a.sort_by(|x, y| x.total_cmp(y));
    b.sort_by(|x, y| x.total_cmp(y));
    let (mut i, mut j, mut d) = (0usize, 0usize, 0.0_f64);
    while i < a.len() && j < b.len() {
        if a[i] <= b[j] {
            i += 1;
        } else {
            j += 1;
        }
        let cdf_a = i as f64 / a.len() as f64;
        let cdf_b = j as f64 / b.len() as f64;
        d = d.max((cdf_a - cdf_b).abs());
    }
    Ok(d)
}

/// Drift report combining PSI (>= 0.25 significant), KS (>= 0.2) and mean shift.
pub fn drift_report(expected: &[f64], actual: &[f64]) -> Result<DriftReport, String> {
    if expected
        .iter()
        .chain(actual)
        .any(|value| !value.is_finite())
    {
        return Err("drift inputs must be finite".to_owned());
    }
    let psi_value = psi(expected, actual, 10)?;
    let ks_value = ks_statistic(expected, actual)?;
    let expected_mean = expected.iter().sum::<f64>() / expected.len() as f64;
    let actual_mean = actual.iter().sum::<f64>() / actual.len() as f64;
    let mean_shift_pct = if expected_mean.abs() > 1.0e-12 {
        (actual_mean - expected_mean) / expected_mean.abs() * 100.0
    } else {
        0.0
    };
    Ok(DriftReport {
        psi: psi_value,
        ks_statistic: ks_value,
        mean_shift_pct,
        drifted: psi_value >= 0.25 || ks_value >= 0.20,
        note: "PSI uses decile bins of the baseline with epsilon=1e-4; drifted if PSI>=0.25 or KS>=0.20.".to_owned(),
    })
}

/// Structured model card shown next to registered runs.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ModelCard {
    pub model_name: String,
    pub model_kind: String,
    pub dataset_id: String,
    pub dataset_hash: String,
    pub features: Vec<String>,
    pub target: String,
    pub metrics: serde_json::Value,
    pub hyperparameters: serde_json::Value,
    pub training_note: String,
}

impl ModelCard {
    pub fn to_markdown(&self) -> String {
        format!(
            "# Model Card · {}\n\n- kind: `{}`\n- dataset: `{}` (`{}`)\n- target: `{}`\n- features: {}\n- metrics: `{}`\n- hyperparameters: `{}`\n- note: {}\n",
            self.model_name,
            self.model_kind,
            self.dataset_id,
            self.dataset_hash,
            self.target,
            self.features.join(", "),
            self.metrics,
            self.hyperparameters,
            self.training_note
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kfold_covers_every_sample_once_in_test() {
        let folds = kfold_indices(10, 5, 7).expect("folds");
        assert_eq!(folds.len(), 5);
        let mut seen = Vec::new();
        for fold in &folds {
            assert_eq!(fold.test.len(), 2);
            assert_eq!(fold.train.len() + fold.test.len(), 10);
            seen.extend(fold.test.iter().copied());
        }
        seen.sort_unstable();
        assert_eq!(seen, (0..10).collect::<Vec<_>>());
        assert_eq!(folds, kfold_indices(10, 5, 7).expect("deterministic"));
    }

    #[test]
    fn stratified_folds_keep_class_balance() {
        let labels = [0, 0, 0, 0, 1, 1, 1, 1];
        let folds = stratified_kfold_indices(&labels, 2, 11).expect("stratified");
        for fold in &folds {
            assert_eq!(fold.test.len(), 4);
            let positives = fold.test.iter().filter(|i| labels[**i] == 1).count();
            assert_eq!(positives, 2);
        }
    }

    #[test]
    fn time_series_folds_do_not_leak_future() {
        let folds = time_series_folds(10, 3).expect("time series");
        for fold in &folds {
            let max_train = *fold.train.iter().max().unwrap();
            let min_test = *fold.test.iter().min().unwrap();
            assert!(max_train < min_test);
        }
    }

    #[test]
    fn drift_detects_shift_and_summary_has_ci() {
        let expected: Vec<f64> = (0..100).map(|i| i as f64 * 0.1).collect();
        let actual: Vec<f64> = (0..100).map(|i| 5.0 + i as f64 * 0.1).collect();
        let stable = drift_report(&expected, &expected).expect("stable");
        assert!(!stable.drifted);
        assert!(stable.psi.abs() < 1e-9);
        let shifted = drift_report(&expected, &actual).expect("shifted");
        assert!(shifted.drifted);
        assert!(shifted.psi > 0.25);
        assert!(shifted.ks_statistic > 0.5);
        let summary = summarize_folds(&[0.8, 0.85, 0.9, 0.95]).expect("summary");
        assert!((summary.mean - 0.875).abs() < 1e-9);
        assert!(summary.ci95_low < summary.mean && summary.mean < summary.ci95_high);
        let card = ModelCard {
            model_name: "mlp".to_owned(),
            model_kind: "mlp".to_owned(),
            dataset_id: "d1".to_owned(),
            dataset_hash: "abc".to_owned(),
            features: vec!["x".to_owned()],
            target: "y".to_owned(),
            metrics: serde_json::json!({"r2": 0.9}),
            hyperparameters: serde_json::json!({"hidden": 16}),
            training_note: "synthetic".to_owned(),
        };
        let md = card.to_markdown();
        assert!(md.contains("Model Card · mlp") && md.contains("r2"));
    }
}

/// One rung of a successive-halving hyperparameter search: keep `trials`
/// candidates and give each `resource_per_trial` units (epochs/rows).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HalvingRung {
    pub trials: usize,
    pub resource_per_trial: f64,
}

/// Deterministic successive-halving schedule: start with `trials` candidates
/// at `min_resource`, divide trial count by `reduction_factor` (rounding up,
/// at least 1), and multiply resource by the same factor until 1 trial remains.
pub fn successive_halving_schedule(
    trials: usize,
    min_resource: f64,
    reduction_factor: f64,
) -> Result<Vec<HalvingRung>, String> {
    if trials == 0 || !min_resource.is_finite() || min_resource <= 0.0 {
        return Err("successive halving needs trials>=1 and min_resource>0".to_owned());
    }
    if !reduction_factor.is_finite() || reduction_factor <= 1.0 {
        return Err("successive halving reduction_factor must be > 1".to_owned());
    }
    let mut rungs = Vec::new();
    let mut active = trials;
    let mut resource = min_resource;
    loop {
        rungs.push(HalvingRung {
            trials: active,
            resource_per_trial: resource,
        });
        if active <= 1 {
            break;
        }
        active = ((active as f64) / reduction_factor).ceil().max(1.0) as usize;
        resource *= reduction_factor;
    }
    Ok(rungs)
}

/// Indices of the best `keep` scores (higher is better; ties keep index order).
pub fn top_k_indices(scores: &[f64], keep: usize) -> Result<Vec<usize>, String> {
    if keep == 0 || keep > scores.len() || scores.iter().any(|v| !v.is_finite()) {
        return Err("top_k requires finite scores and 1<=keep<=len".to_owned());
    }
    let mut order: Vec<usize> = (0..scores.len()).collect();
    order.sort_by(|a, b| scores[*b].total_cmp(&scores[*a]).then(a.cmp(b)));
    order.truncate(keep);
    Ok(order)
}

/// Prune a trial population to `max(1, ceil(len * keep_ratio))` survivors.
pub fn prune_trials(scores: &[f64], keep_ratio: f64) -> Result<Vec<usize>, String> {
    if scores.is_empty() || !keep_ratio.is_finite() || !(0.0..=1.0).contains(&keep_ratio) {
        return Err("prune_trials requires non-empty scores and keep_ratio in [0,1]".to_owned());
    }
    let keep = ((scores.len() as f64) * keep_ratio).ceil().max(1.0) as usize;
    top_k_indices(scores, keep.min(scores.len()))
}

#[cfg(test)]
mod halving_tests {
    use super::*;

    #[test]
    fn halving_schedule_reaches_single_trial() {
        let rungs = successive_halving_schedule(8, 4.0, 2.0).expect("schedule");
        assert_eq!(rungs.len(), 4);
        assert_eq!(rungs[0].trials, 8);
        assert_eq!(rungs[0].resource_per_trial, 4.0);
        assert_eq!(rungs[3].trials, 1);
        assert_eq!(rungs[3].resource_per_trial, 32.0);
        assert!(successive_halving_schedule(0, 1.0, 2.0).is_err());
        assert!(successive_halving_schedule(4, 1.0, 1.0).is_err());
    }

    #[test]
    fn top_k_and_prune_are_deterministic() {
        let scores = [0.5, 0.9, 0.7, 0.9, 0.1];
        assert_eq!(top_k_indices(&scores, 2).unwrap(), vec![1, 3]);
        let survivors = prune_trials(&scores, 0.5).unwrap();
        assert_eq!(survivors, vec![1, 3, 2]);
        assert!(top_k_indices(&scores, 0).is_err());
        assert!(prune_trials(&scores, 1.5).is_err());
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ParamRange {
    pub name: String,
    pub min: f64,
    pub max: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SearchTrial {
    pub id: usize,
    pub params: std::collections::BTreeMap<String, f64>,
    pub score: f64,
}

/// Deterministic seeded random search over bounded numeric hyperparameters.
/// `eval` returns a score to maximise; results keep trial id order, and the
/// best trial is the highest score (ties keep lower id).
pub fn random_search<F>(
    ranges: &[ParamRange],
    trials: usize,
    seed: u64,
    mut eval: F,
) -> Result<Vec<SearchTrial>, String>
where
    F: FnMut(&std::collections::BTreeMap<String, f64>) -> Result<f64, String>,
{
    if ranges.is_empty() || trials == 0 || trials > 10_000 {
        return Err("random_search needs 1..=10000 trials and at least one range".to_owned());
    }
    for range in ranges {
        if !range.min.is_finite() || !range.max.is_finite() || range.min >= range.max {
            return Err(format!(
                "invalid range for {}: min must be < max",
                range.name
            ));
        }
    }
    let mut rng = StdRng::seed_from_u64(seed);
    let mut results = Vec::with_capacity(trials);
    for id in 0..trials {
        let mut params = std::collections::BTreeMap::new();
        for range in ranges {
            let value = rng.random_range(range.min..=range.max);
            params.insert(range.name.clone(), value);
        }
        let score = eval(&params)?;
        if !score.is_finite() {
            return Err(format!("trial {id} returned non-finite score"));
        }
        results.push(SearchTrial { id, params, score });
    }
    Ok(results)
}

/// Best trial by score (maximise); ties keep the lower trial id.
pub fn best_trial(trials: &[SearchTrial]) -> Option<&SearchTrial> {
    trials
        .iter()
        .max_by(|a, b| a.score.total_cmp(&b.score).then(b.id.cmp(&a.id)))
}

#[cfg(test)]
mod search_tests {
    use super::*;

    #[test]
    fn random_search_is_reproducible_and_finds_best() {
        let ranges = vec![
            ParamRange {
                name: "x".to_owned(),
                min: -2.0,
                max: 2.0,
            },
            ParamRange {
                name: "y".to_owned(),
                min: -2.0,
                max: 2.0,
            },
        ];
        let eval = |p: &std::collections::BTreeMap<String, f64>| {
            let x = p["x"];
            let y = p["y"];
            Ok(-((x - 0.5).powi(2) + (y + 0.25).powi(2)))
        };
        let first = random_search(&ranges, 200, 7, eval).expect("search");
        let second = random_search(&ranges, 200, 7, eval).expect("search");
        assert_eq!(first, second);
        let best = best_trial(&first).expect("best");
        assert!(best.score > -0.05, "best score {}", best.score);
        assert!(random_search(&ranges, 0, 7, eval).is_err());
    }
}

/// Markdown report for a completed hyperparameter search: best trial first,
/// then a compact table of all trials.
pub fn search_report_markdown(ranges: &[ParamRange], trials: &[SearchTrial]) -> String {
    let mut out = String::from("# Hyperparameter Search Report\n\n");
    out.push_str(&format!(
        "- Trials: {}\n- Parameters: {}\n",
        trials.len(),
        ranges.len()
    ));
    if let Some(best) = best_trial(trials) {
        out.push_str(&format!(
            "- Best trial: #{} (score {:.6})\n\n",
            best.id, best.score
        ));
        out.push_str("| trial | score | params |\n|---|---|---|\n");
        for trial in [best]
            .into_iter()
            .chain(trials.iter().filter(|t| t.id != best.id))
        {
            let params = ranges
                .iter()
                .filter_map(|r| {
                    trial
                        .params
                        .get(&r.name)
                        .map(|v| format!("{}={v:.4}", r.name))
                })
                .collect::<Vec<_>>()
                .join(", ");
            out.push_str(&format!(
                "| {} | {:.6} | {} |\n",
                trial.id, trial.score, params
            ));
        }
    }
    out
}

#[cfg(test)]
mod search_report_tests {
    use super::*;

    #[test]
    fn search_report_puts_best_first() {
        let ranges = vec![ParamRange {
            name: "lr".to_owned(),
            min: 0.001,
            max: 0.1,
        }];
        let trials = vec![
            SearchTrial {
                id: 0,
                params: [("lr".to_owned(), 0.1)].into(),
                score: 0.5,
            },
            SearchTrial {
                id: 1,
                params: [("lr".to_owned(), 0.01)].into(),
                score: 0.9,
            },
        ];
        let md = search_report_markdown(&ranges, &trials);
        assert!(md.starts_with("# Hyperparameter Search Report"));
        assert!(md.contains("Best trial: #1"));
        let best_pos = md.find("| 1 |").expect("best row");
        let other_pos = md.find("| 0 |").expect("other row");
        assert!(best_pos < other_pos);
        assert!(md.contains("lr=0.0100"));
        assert!(!search_report_markdown(&ranges, &[]).contains("Best trial"));
    }
}

/// Successive-halving search: sample `initial_trials` candidates once, then
/// evaluate survivors with growing resource budgets and prune after each round.
/// `eval(params, resource)` returns the score to maximise. Returned trials hold
/// their final score (best last-round survivor ranked by `best_trial`).
pub fn successive_halving_search<F>(
    ranges: &[ParamRange],
    initial_trials: usize,
    min_resource: f64,
    reduction_factor: f64,
    seed: u64,
    mut eval: F,
) -> Result<Vec<SearchTrial>, String>
where
    F: FnMut(&std::collections::BTreeMap<String, f64>, f64) -> Result<f64, String>,
{
    if ranges.is_empty() {
        return Err("search needs at least one range".to_owned());
    }
    for range in ranges {
        if !range.min.is_finite() || !range.max.is_finite() || range.min >= range.max {
            return Err(format!(
                "invalid range for {}: min must be < max",
                range.name
            ));
        }
    }
    let schedule = successive_halving_schedule(initial_trials, min_resource, reduction_factor)?;
    let mut rng = StdRng::seed_from_u64(seed);
    let mut candidates: Vec<SearchTrial> = (0..initial_trials)
        .map(|id| {
            let params = ranges
                .iter()
                .map(|r| (r.name.clone(), rng.random_range(r.min..=r.max)))
                .collect();
            SearchTrial {
                id,
                params,
                score: f64::NEG_INFINITY,
            }
        })
        .collect();
    for (round, rung) in schedule.iter().enumerate() {
        let survivors = rung.trials;
        let resource = rung.resource_per_trial;
        for trial in candidates.iter_mut().take(survivors) {
            let score = eval(&trial.params, resource)?;
            if !score.is_finite() {
                return Err(format!("trial {} returned non-finite score", trial.id));
            }
            trial.score = score;
        }
        candidates.sort_by(|a, b| b.score.total_cmp(&a.score).then(a.id.cmp(&b.id)));
        candidates.truncate(survivors);
        if round + 1 < schedule.len() && candidates.len() <= 1 {
            break;
        }
    }
    Ok(candidates)
}

#[cfg(test)]
mod halving_search_tests {
    use super::*;

    #[test]
    fn successive_halving_search_keeps_best_and_respects_schedule() {
        let ranges = vec![ParamRange {
            name: "x".to_owned(),
            min: -1.0,
            max: 1.0,
        }];
        let calls = std::rc::Rc::new(std::cell::Cell::new(0usize));
        let eval_calls = std::rc::Rc::clone(&calls);
        let eval =
            |p: &std::collections::BTreeMap<String, f64>, resource: f64| -> Result<f64, String> {
                eval_calls.set(eval_calls.get() + 1);
                if resource < 2.0 {
                    return Err("resource below minimum".to_owned());
                }
                Ok(-(p["x"] - 0.3).powi(2))
            };
        let out = successive_halving_search(&ranges, 8, 2.0, 2.0, 11, eval).expect("search");
        assert_eq!(out.len(), 1);
        assert_eq!(calls.get(), 8 + 4 + 2 + 1);
        let best = &out[0];
        assert!(
            (best.params["x"] - 0.3).abs() < 0.5,
            "x={}",
            best.params["x"]
        );
        let eval2 = |_p: &std::collections::BTreeMap<String, f64>,
                     _r: f64|
         -> Result<f64, String> { Ok(0.0) };
        assert!(successive_halving_search(&ranges, 0, 2.0, 2.0, 11, eval2).is_err());
    }
}

/// Column-wise median imputation (NaN treated as missing); empty column -> 0.0.
pub fn median_impute(rows: &mut [Vec<f64>]) -> Vec<f64> {
    let cols = rows.first().map_or(0, Vec::len);
    let mut medians = Vec::with_capacity(cols);
    for col in 0..cols {
        let mut values: Vec<f64> = rows
            .iter()
            .map(|r| r[col])
            .filter(|v| v.is_finite())
            .collect();
        let median = if values.is_empty() {
            0.0
        } else {
            values.sort_by(|a, b| a.total_cmp(b));
            let mid = values.len() / 2;
            if values.len() % 2 == 0 {
                (values[mid - 1] + values[mid]) / 2.0
            } else {
                values[mid]
            }
        };
        for row in rows.iter_mut() {
            if !row[col].is_finite() {
                row[col] = median;
            }
        }
        medians.push(median);
    }
    medians
}

/// Z-score standardisation; constant columns get scale 1.0 (centred to 0).
pub fn standardize(rows: &mut [Vec<f64>]) -> Vec<(f64, f64)> {
    let cols = rows.first().map_or(0, Vec::len);
    let n = rows.len() as f64;
    let mut stats = Vec::with_capacity(cols);
    for col in 0..cols {
        let mean = rows.iter().map(|r| r[col]).sum::<f64>() / n.max(1.0);
        let var = rows.iter().map(|r| (r[col] - mean).powi(2)).sum::<f64>() / n.max(1.0);
        let scale = if var > 1e-12 { var.sqrt() } else { 1.0 };
        for row in rows.iter_mut() {
            row[col] = (row[col] - mean) / scale;
        }
        stats.push((mean, scale));
    }
    stats
}

/// Deterministic permutation importance: shuffle one column at a time using
/// `seed` and report the mean absolute score drop (baseline - permuted).
pub fn permutation_importance<F>(
    features: &[Vec<f64>],
    targets: &[f64],
    seed: u64,
    scoring: F,
) -> Result<Vec<f64>, String>
where
    F: Fn(&[Vec<f64>], &[f64]) -> Result<f64, String>,
{
    if features.is_empty() || targets.len() != features.len() {
        return Err("features/targets must be non-empty and aligned".to_owned());
    }
    let cols = features[0].len();
    if cols == 0 {
        return Err("features need at least one column".to_owned());
    }
    if features.iter().any(|r| r.len() != cols) {
        return Err("ragged feature matrix".to_owned());
    }
    let baseline = scoring(features, targets)?;
    let mut rng = StdRng::seed_from_u64(seed);
    let mut importances = Vec::with_capacity(cols);
    for col in 0..cols {
        let mut shuffled = features.to_vec();
        let mut column: Vec<f64> = shuffled.iter().map(|r| r[col]).collect();
        for i in (1..column.len()).rev() {
            let j = rng.random_range(0..=i);
            column.swap(i, j);
        }
        for (row, value) in shuffled.iter_mut().zip(column) {
            row[col] = value;
        }
        let permuted = scoring(&shuffled, targets)?;
        importances.push(baseline - permuted);
    }
    Ok(importances)
}

#[cfg(test)]
mod preprocess_tests {
    use super::*;

    #[test]
    fn median_impute_and_standardize_are_stable() {
        let mut rows = vec![vec![1.0, f64::NAN], vec![3.0, 4.0], vec![5.0, 8.0]];
        let medians = median_impute(&mut rows);
        assert_eq!(medians, vec![3.0, 6.0]);
        assert_eq!(rows[0][1], 6.0);
        let stats = standardize(&mut rows);
        assert!((stats[0].0 - 3.0).abs() < 1e-9);
        let mean: f64 = rows.iter().map(|r| r[0]).sum::<f64>() / 3.0;
        assert!(mean.abs() < 1e-9);
        let mut constant = vec![vec![2.0, 0.0], vec![2.0, 0.0]];
        let st = standardize(&mut constant);
        assert_eq!(st[0].1, 1.0);
        assert_eq!(constant[0][0], 0.0);
    }

    #[test]
    fn permutation_importance_ranks_informative_feature_higher() {
        let features: Vec<Vec<f64>> = (0..40)
            .map(|i| vec![i as f64, if i % 2 == 0 { 1.0 } else { 0.0 }])
            .collect();
        let targets: Vec<f64> = features.iter().map(|r| 2.0 * r[0]).collect();
        let score = |rows: &[Vec<f64>], ys: &[f64]| -> Result<f64, String> {
            let mse = rows
                .iter()
                .zip(ys)
                .map(|(r, y)| (2.0 * r[0] - y).powi(2))
                .sum::<f64>()
                / ys.len() as f64;
            Ok(-mse)
        };
        let imp = permutation_importance(&features, &targets, 3, score).expect("importance");
        assert!(imp[0] > imp[1], "importance {imp:?}");
        assert!(permutation_importance(&features[..1], &targets, 3, score).is_err());
    }
}

/// B4-M5: SHA-256 hex content hash for dataset/model versioning.
pub fn content_hash(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    hex::encode(Sha256::digest(bytes))
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AliasEntry {
    pub alias: String,
    pub run_id: String,
    pub version: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AliasTable {
    entries: std::collections::BTreeMap<String, AliasEntry>,
}

impl AliasTable {
    /// Point an alias at a run/model version. Empty names or run ids are
    /// rejected; version must increase monotonically per alias.
    pub fn set(&mut self, alias: &str, run_id: &str, version: u64) -> Result<AliasEntry, String> {
        if alias.trim().is_empty() || run_id.trim().is_empty() || version == 0 {
            return Err("alias, run_id and version (>0) are required".to_owned());
        }
        if let Some(prev) = self.entries.get(alias) {
            if version <= prev.version {
                return Err(format!(
                    "alias {alias} version must increase (current {})",
                    prev.version
                ));
            }
        }
        let entry = AliasEntry {
            alias: alias.to_owned(),
            run_id: run_id.to_owned(),
            version,
        };
        self.entries.insert(alias.to_owned(), entry.clone());
        Ok(entry)
    }

    pub fn resolve(&self, alias: &str) -> Option<&AliasEntry> {
        self.entries.get(alias)
    }

    pub fn list(&self) -> Vec<&AliasEntry> {
        self.entries.values().collect()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ModelLineage {
    pub run_id: String,
    pub dataset_hash: String,
    pub parent_run_id: Option<String>,
    pub feature_schema: Vec<String>,
}

/// B4-M5: lineage registry with parent links; registering a run whose parent
/// chain would form a cycle is rejected, and ancestor queries are ordered
/// from immediate parent to root.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LineageGraph {
    nodes: std::collections::BTreeMap<String, ModelLineage>,
}

impl LineageGraph {
    pub fn register(&mut self, lineage: ModelLineage) -> Result<(), String> {
        if lineage.run_id.trim().is_empty() || lineage.dataset_hash.trim().is_empty() {
            return Err("run_id and dataset_hash are required".to_owned());
        }
        if lineage.feature_schema.iter().any(|f| f.trim().is_empty()) {
            return Err("feature schema names must be non-empty".to_owned());
        }
        if let Some(parent) = &lineage.parent_run_id {
            let mut cursor = Some(parent.clone());
            let mut hops = 0;
            while let Some(id) = cursor {
                if id == lineage.run_id {
                    return Err("lineage parent link would create a cycle".to_owned());
                }
                hops += 1;
                if hops > 10_000 {
                    return Err("lineage chain too deep".to_owned());
                }
                cursor = self.nodes.get(&id).and_then(|n| n.parent_run_id.clone());
            }
        }
        self.nodes.insert(lineage.run_id.clone(), lineage);
        Ok(())
    }

    pub fn get(&self, run_id: &str) -> Option<&ModelLineage> {
        self.nodes.get(run_id)
    }

    pub fn ancestors(&self, run_id: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut cursor = self.nodes.get(run_id).and_then(|n| n.parent_run_id.clone());
        let mut hops = 0;
        while let Some(id) = cursor {
            out.push(id.clone());
            hops += 1;
            if hops > 10_000 {
                break;
            }
            cursor = self.nodes.get(&id).and_then(|n| n.parent_run_id.clone());
        }
        out
    }

    pub fn children(&self, run_id: &str) -> Vec<String> {
        self.nodes
            .values()
            .filter(|n| n.parent_run_id.as_deref() == Some(run_id))
            .map(|n| n.run_id.clone())
            .collect()
    }
}

#[cfg(test)]
mod lineage_tests {
    use super::*;

    #[test]
    fn aliases_require_monotonic_versions_and_resolve() {
        let mut table = AliasTable::default();
        table.set("champion", "run-1", 1).expect("set");
        assert_eq!(table.resolve("champion").expect("resolve").run_id, "run-1");
        assert!(table.set("champion", "run-2", 1).is_err());
        table.set("champion", "run-2", 2).expect("upgrade");
        assert_eq!(table.resolve("champion").expect("resolve").version, 2);
        assert!(table.set("", "run", 3).is_err());
        assert!(table.resolve("missing").is_none());
        assert_eq!(table.list().len(), 1);
    }

    #[test]
    fn lineage_tracks_ancestors_and_rejects_cycles() {
        assert_eq!(
            content_hash(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let mut g = LineageGraph::default();
        for (id, parent) in [("r1", None), ("r2", Some("r1")), ("r3", Some("r2"))] {
            g.register(ModelLineage {
                run_id: id.to_owned(),
                dataset_hash: content_hash(id.as_bytes()),
                parent_run_id: parent.map(str::to_owned),
                feature_schema: vec!["x1".to_owned()],
            })
            .expect("register");
        }
        assert_eq!(g.ancestors("r3"), vec!["r2".to_owned(), "r1".to_owned()]);
        assert_eq!(g.children("r2"), vec!["r3".to_owned()]);
        let err = g.register(ModelLineage {
            run_id: "r1".to_owned(),
            dataset_hash: content_hash(b"x"),
            parent_run_id: Some("r3".to_owned()),
            feature_schema: vec![],
        });
        assert!(err.is_err());
        assert!(g.get("r1").expect("r1").parent_run_id.is_none());
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RepeatedCvSummary {
    pub seeds: usize,
    pub total_folds: usize,
    pub mean: f64,
    pub std: f64,
    pub ci95_low: f64,
    pub ci95_high: f64,
}

/// B4-M2: aggregate repeated cross-validation rounds. Each seed contributes
/// its fold scores; the mean/std and normal 95% CI are computed over all
/// fold scores so repeated runs shrink the interval without inventing data.
pub fn aggregate_repeated_cv(rounds: &[Vec<f64>]) -> Result<RepeatedCvSummary, String> {
    if rounds.is_empty() || rounds.iter().any(Vec::is_empty) {
        return Err("repeated CV needs at least one non-empty round".to_owned());
    }
    let pooled: Vec<f64> = rounds.iter().flat_map(|r| r.iter().copied()).collect();
    if pooled.iter().any(|v| !v.is_finite()) {
        return Err("CV scores must be finite".to_owned());
    }
    let n = pooled.len() as f64;
    let mean = pooled.iter().sum::<f64>() / n;
    let std = (pooled.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (n - 1.0).max(1.0)).sqrt();
    let half = 1.96 * std / n.sqrt();
    Ok(RepeatedCvSummary {
        seeds: rounds.len(),
        total_folds: pooled.len(),
        mean,
        std,
        ci95_low: mean - half,
        ci95_high: mean + half,
    })
}

#[cfg(test)]
mod repeated_cv_tests {
    use super::*;

    #[test]
    fn repeated_cv_aggregates_rounds_and_rejects_empty() {
        let summary =
            aggregate_repeated_cv(&[vec![0.8, 0.9, 1.0], vec![0.7, 0.8, 0.9]]).expect("cv");
        assert_eq!(summary.seeds, 2);
        assert_eq!(summary.total_folds, 6);
        assert!((summary.mean - 0.85).abs() < 1e-9);
        assert!(summary.std > 0.0);
        assert!(summary.ci95_low < summary.mean && summary.mean < summary.ci95_high);
        assert!(aggregate_repeated_cv(&[]).is_err());
        assert!(aggregate_repeated_cv(&[vec![]]).is_err());
        assert!(aggregate_repeated_cv(&[vec![f64::NAN]]).is_err());
    }
}
