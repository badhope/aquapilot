//! MLOps core utilities (B4-M2/M4/M6): deterministic cross-validation folds,
//! metric aggregation with confidence intervals, drift diagnostics (PSI / KS /
//! mean shift) and model-card metadata. Pure Rust; no Python runtime.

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

struct Rng(u64);
impl Rng {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, upper: usize) -> usize {
        if upper <= 1 {
            0
        } else {
            (self.next_u64() % upper as u64) as usize
        }
    }
}

fn shuffled_indices(n: usize, seed: u64) -> Vec<usize> {
    let mut indices: Vec<usize> = (0..n).collect();
    let mut rng = Rng(seed);
    for i in (1..n).rev() {
        let j = rng.below(i + 1);
        indices.swap(i, j);
    }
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
        let mut rng = Rng(seed ^ (cursor as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        for i in (1..class_indices.len()).rev() {
            let j = rng.below(i + 1);
            class_indices.swap(i, j);
        }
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
