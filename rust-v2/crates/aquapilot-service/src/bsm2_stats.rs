//! Official BSM2 time-series evaluation statistics: flow-weighted effluent
//! averages, 95th percentiles (SNH / total N / TSS) and violation summaries
//! (exceedance time, percent of operating time, number of occasions).
//! Mirrors `perf_plant_bsm2.m` conventions while working on Rust streams.

use crate::bsm2_eval::{advanced_quantities, Bsm2AdvancedQuantities};
use aquapilot_model::bsm2_units::{Bsm2Stream, Q, SNH, TSS};
use aquapilot_model::Asm1Params;

/// Quantile with linear interpolation between order statistics (same
/// convention as `numpy.percentile(..., method="linear")`).
pub fn percentile_linear(values: &[f64], p: f64) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let mut sorted: Vec<f64> = values.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let p = p.clamp(0.0, 100.0);
    if sorted.len() == 1 {
        return sorted[0];
    }
    let rank = p / 100.0 * (sorted.len() - 1) as f64;
    let lower = rank.floor() as usize;
    let upper = rank.ceil() as usize;
    if lower == upper {
        sorted[lower]
    } else {
        let fraction = rank - lower as f64;
        sorted[lower] + fraction * (sorted[upper] - sorted[lower])
    }
}

pub fn percentile95(values: &[f64]) -> f64 {
    percentile_linear(values, 95.0)
}

/// Flow-weighted average of a BSM2 stream over equal-duration samples.
/// Concentrations are weighted by flow; the returned Q is the arithmetic
/// (time) average flow, matching perf_plant_bsm2.m's Qeav.
pub fn flow_weighted_average_stream(streams: &[Bsm2Stream]) -> Bsm2Stream {
    if streams.is_empty() {
        return [0.0; 21];
    }
    let total_flow: f64 = streams.iter().map(|s| s[Q].max(0.0)).sum();
    let mut out = [0.0; 21];
    out[Q] = total_flow / streams.len() as f64;
    if total_flow > 1.0e-12 {
        for (index, value) in out.iter_mut().enumerate() {
            if index == Q {
                continue;
            }
            *value = streams
                .iter()
                .map(|s| s[index] * s[Q].max(0.0))
                .sum::<f64>()
                / total_flow;
        }
    }
    out
}

/// Official BSM2 violation summary for one effluent variable.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ViolationStats {
    pub limit: f64,
    pub exceedances: usize,
    pub occasions: usize,
    pub violation_days: f64,
    pub percent_time: f64,
    pub max_value: f64,
    pub max_exceedance: f64,
}

/// Count strict exceedances, contiguous violation occasions and violation
/// time/percent exactly as the BSM2 evaluation script does:
/// `min(total_time, count*sample_time)` and `min(100, .../total_time*100)`.
pub fn violation_stats(
    values: &[f64],
    limit: f64,
    sample_time_d: f64,
    total_time_d: f64,
) -> ViolationStats {
    let mut exceedances = 0usize;
    let mut occasions = 0usize;
    let mut in_run = false;
    let mut max_value = f64::NEG_INFINITY;
    let mut max_exceedance = 0.0_f64;
    for &value in values {
        if value > max_value {
            max_value = value;
        }
        let over = value > limit;
        if over {
            exceedances += 1;
            if !in_run {
                occasions += 1;
            }
            max_exceedance = max_exceedance.max(value - limit);
        }
        in_run = over;
    }
    let total = total_time_d.max(0.0);
    let violation_days = (exceedances as f64 * sample_time_d).min(total);
    let percent_time = if total > 1.0e-12 {
        (violation_days / total * 100.0).min(100.0)
    } else {
        0.0
    };
    ViolationStats {
        limit,
        exceedances,
        occasions,
        violation_days,
        percent_time,
        max_value: if max_value.is_finite() {
            max_value
        } else {
            0.0
        },
        max_exceedance,
    }
}

/// Complete time-series evaluation summary for BSM2 effluent.
#[derive(Debug, Clone, PartialEq)]
pub struct Bsm2SeriesSummary {
    pub samples: usize,
    pub evaluation_days: f64,
    pub sample_time_d: f64,
    pub flow_weighted_avg: Bsm2Stream,
    pub flow_weighted_advanced: Bsm2AdvancedQuantities,
    pub snh_p95: f64,
    pub tn_p95: f64,
    pub tss_p95: f64,
    pub cod_p95: f64,
    pub bod5_p95: f64,
    pub total_n: ViolationStats,
    pub total_cod: ViolationStats,
    pub snh: ViolationStats,
    pub tss: ViolationStats,
    pub bod5: ViolationStats,
}

/// Evaluate a uniformly sampled BSM2 effluent series with the official
/// 95th percentile and violation conventions. `evaluation_days` is the
/// analysis window (e.g. 364 for the official 245-609 d window); when it is
/// omitted, `samples * sample_time_d` is used.
pub fn evaluate_bsm2_series(
    streams: &[Bsm2Stream],
    sample_time_d: f64,
    evaluation_days: f64,
    params: &Asm1Params,
) -> Bsm2SeriesSummary {
    let weighted = flow_weighted_average_stream(streams);
    let weighted_advanced = advanced_quantities(&weighted, params);
    let mut snh_values = Vec::with_capacity(streams.len());
    let mut tn_values = Vec::with_capacity(streams.len());
    let mut cod_values = Vec::with_capacity(streams.len());
    let mut bod5_values = Vec::with_capacity(streams.len());
    let mut tss_values = Vec::with_capacity(streams.len());
    for stream in streams {
        let adv = advanced_quantities(stream, params);
        snh_values.push(stream[SNH]);
        tn_values.push(adv.total_n);
        cod_values.push(adv.cod);
        bod5_values.push(adv.bod5);
        tss_values.push(stream[TSS]);
    }
    let total_days = if evaluation_days > 0.0 {
        evaluation_days
    } else {
        streams.len() as f64 * sample_time_d
    };
    Bsm2SeriesSummary {
        samples: streams.len(),
        evaluation_days: total_days,
        sample_time_d,
        flow_weighted_avg: weighted,
        flow_weighted_advanced: weighted_advanced,
        snh_p95: percentile95(&snh_values),
        tn_p95: percentile95(&tn_values),
        tss_p95: percentile95(&tss_values),
        cod_p95: percentile95(&cod_values),
        bod5_p95: percentile95(&bod5_values),
        total_n: violation_stats(
            &tn_values,
            crate::bsm2_eval::BSM2_TOTAL_N_MAX,
            sample_time_d,
            total_days,
        ),
        total_cod: violation_stats(
            &cod_values,
            crate::bsm2_eval::BSM2_TOTAL_COD_MAX,
            sample_time_d,
            total_days,
        ),
        snh: violation_stats(
            &snh_values,
            crate::bsm2_eval::BSM2_SNH_MAX,
            sample_time_d,
            total_days,
        ),
        tss: violation_stats(
            &tss_values,
            crate::bsm2_eval::BSM2_TSS_MAX,
            sample_time_d,
            total_days,
        ),
        bod5: violation_stats(
            &bod5_values,
            crate::bsm2_eval::BSM2_BOD5_MAX,
            sample_time_d,
            total_days,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aquapilot_model::bsm2_units::{SI, SNO, SS, XBA, XBH, XI, XP, XS};

    #[allow(clippy::too_many_arguments)]
    fn stream(
        q: f64,
        nh: f64,
        no: f64,
        si: f64,
        ss: f64,
        xi: f64,
        xs: f64,
        xbh: f64,
        xba: f64,
        xp: f64,
        tss: f64,
    ) -> Bsm2Stream {
        let mut s = [0.0; 21];
        s[Q] = q;
        s[SNH] = nh;
        s[SNO] = no;
        s[SI] = si;
        s[SS] = ss;
        s[XI] = xi;
        s[XS] = xs;
        s[XBH] = xbh;
        s[XBA] = xba;
        s[XP] = xp;
        s[TSS] = tss;
        s
    }

    #[test]
    fn percentile_matches_numpy_linear_oracle() {
        // numpy.percentile([1,2,3,4,5], 95) = 4.8
        assert!((percentile95(&[1.0, 2.0, 3.0, 4.0, 5.0]) - 4.8).abs() < 1e-12);
        assert!((percentile95(&[0.0, 10.0]) - 9.5).abs() < 1e-12);
        assert!(percentile95(&[]).abs() < 1e-12);
        assert!((percentile95(&[7.0]) - 7.0).abs() < 1e-12);
    }

    #[test]
    fn violation_stats_count_occasions_days_and_percent() {
        let s = violation_stats(&[1.0, 2.0, 3.0, 1.0, 5.0, 6.0, 1.0], 2.5, 0.25, 1.75);
        assert_eq!(s.exceedances, 3);
        assert_eq!(s.occasions, 2);
        assert!((s.violation_days - 0.75).abs() < 1e-12);
        assert!((s.percent_time - 0.75 / 1.75 * 100.0).abs() < 1e-12);
        assert!((s.max_value - 6.0).abs() < 1e-12);
        assert!((s.max_exceedance - 3.5).abs() < 1e-12);
    }

    #[test]
    fn flow_weighted_average_uses_flow_and_time_mean_flow() {
        let a = stream(100.0, 10.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        let b = stream(300.0, 2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        let avg = flow_weighted_average_stream(&[a, b]);
        assert!((avg[Q] - 200.0).abs() < 1e-12);
        assert!((avg[SNH] - 4.0).abs() < 1e-12);
    }

    #[test]
    fn series_evaluation_computes_p95_and_violation_limits() {
        let params = Asm1Params::bsm1_15c();
        let low = stream(1000.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0);
        let high = stream(
            1000.0, 8.0, 20.0, 10.0, 20.0, 10.0, 10.0, 10.0, 10.0, 10.0, 40.0,
        );
        let series = [low, low, high];
        let summary = evaluate_bsm2_series(&series, 0.25, 0.75, &params);
        assert_eq!(summary.samples, 3);
        // linear p95 of [1,1,8]: rank = 0.95*2 = 1.9 -> 1 + 0.9*7 = 7.3
        assert!((summary.snh_p95 - 7.3).abs() < 1e-9, "{}", summary.snh_p95);
        assert!((summary.snh.max_value - 8.0).abs() < 1e-12);
        assert_eq!(summary.snh.occasions, 1);
        assert!((summary.snh.violation_days - 0.25).abs() < 1e-12);
        assert_eq!(summary.total_n.occasions, 1);
        assert!(summary.total_n.exceedances >= 1);
    }

    #[test]
    fn empty_series_is_zeroed() {
        let params = Asm1Params::bsm1_15c();
        let summary = evaluate_bsm2_series(&[], 0.25, 0.0, &params);
        assert_eq!(summary.samples, 0);
        assert_eq!(summary.snh_p95, 0.0);
        assert_eq!(summary.total_n.occasions, 0);
        assert_eq!(summary.flow_weighted_avg[Q], 0.0);
    }
}
