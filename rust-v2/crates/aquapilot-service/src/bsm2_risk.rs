//! Official BSM2 settling-risk module (LEQUIA expert rules): nutrient-deficient
//! bulking, low-DO bulking, low-F/M bulking, low-F/M foaming, high-RBOM
//! foaming and rising sludge. Uses the generic Mamdani engine in `fuzzy.rs`
//! and the published fuzzy rule data rebuilt as Rust tables in
//! `bsm2_risk_fis.rs`; exponential smoothing follows `smoothing_data.m`.

use crate::bsm2_eval::advanced_quantities;
use crate::fuzzy::exponential_smooth;
use aquapilot_engine::Snapshot;
use aquapilot_model::bsm2_units::{Bsm2Stream, Q, SS, XS};
use aquapilot_model::Asm1Params;

include!("bsm2_risk_fis.rs");

/// Risk-relevant operating indicators extracted from one BSM2 snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Bsm2RiskInputs {
    pub bod5_to_n: f64,
    pub fm_cod: f64,
    pub fm_bod5: f64,
    pub srt_d: f64,
    pub ss_xs_ratio: f64,
    pub reactor1_ss: f64,
    pub reactor5_ss: f64,
    pub reactor5_xbh: f64,
    pub reactor5_do: f64,
    pub reactor5_sno: f64,
    pub reactor5_temp_c: f64,
}

impl Bsm2RiskInputs {
    /// Compute the risk indicators from a simulated BSM2 waterline snapshot
    /// and the raw BSM2 influent. Reactor 1 and 5 are the first/last tanks of
    /// the five-reactor train; clarifier bottom XBH is approximated by the
    /// final reactor XBH because the public snapshot exposes clarifier TSS but
    /// not its XBH composition.
    pub fn from_snapshot(snapshot: &Snapshot, raw_influent: &Bsm2Stream) -> Self {
        let params = Asm1Params::bsm1_15c();
        let raw_adv = advanced_quantities(raw_influent, &params);
        let q_in = raw_influent[Q].max(0.0);
        let cod_in_g_d = raw_adv.cod * q_in;
        let bod5_in_g_d = raw_adv.bod5 * q_in;
        let eff_q_d = snapshot.effluent.flow_m3_h * 24.0;
        let cod_e_g_d = snapshot.effluent.cod * eff_q_d;
        let reactors = &snapshot.reactors;
        let reactor1 = reactors.first();
        let reactor5 = reactors.last();
        let biomass_g = 0.75
            * reactors
                .iter()
                .map(|r| (r.x_bh + r.x_ba) * r.volume_m3)
                .sum::<f64>()
                .max(0.0);
        let reactor_tss_g = reactors.iter().map(|r| r.ss * r.volume_m3).sum::<f64>();
        let waste_tss_g_d = snapshot
            .waste
            .as_ref()
            .map(|w| w.ss * w.flow_m3_h * 24.0)
            .unwrap_or(0.0);
        let effluent_tss_g_d = snapshot.effluent.ss * eff_q_d;
        let srt_d = if waste_tss_g_d + effluent_tss_g_d > 1.0e-12 {
            reactor_tss_g / (waste_tss_g_d + effluent_tss_g_d)
        } else {
            0.0
        };
        let bod5_to_n = if raw_adv.total_n > 1.0e-12 {
            raw_adv.bod5 / raw_adv.total_n
        } else {
            0.0
        };
        let ss_xs_ratio = if raw_influent[XS] > 1.0e-12 {
            raw_influent[SS] / raw_influent[XS]
        } else {
            0.0
        };
        let r5_ss = reactor5.map(|r| r.s_s).unwrap_or(0.0);
        let r5_xbh = reactor5.map(|r| r.x_bh).unwrap_or(0.0);
        let r5_do = reactor5.map(|r| r.dissolved_oxygen).unwrap_or(0.0);
        let r5_sno = reactor5.map(|r| r.no3_n).unwrap_or(0.0);
        let r5_temp = reactor5.map(|r| r.temperature_c).unwrap_or(15.0);
        Self {
            bod5_to_n,
            fm_cod: if biomass_g > 1.0e-12 {
                ((cod_in_g_d - (cod_e_g_d - snapshot.effluent.ss * eff_q_d * 1.0)) / biomass_g)
                    .max(0.0)
            } else {
                0.0
            },
            fm_bod5: if biomass_g > 1.0e-12 {
                (bod5_in_g_d / biomass_g).max(0.0)
            } else {
                0.0
            },
            srt_d,
            ss_xs_ratio,
            reactor1_ss: reactor1.map(|r| r.s_s).unwrap_or(0.0),
            reactor5_ss: r5_ss,
            reactor5_xbh: r5_xbh,
            reactor5_do: r5_do,
            reactor5_sno: r5_sno,
            reactor5_temp_c: r5_temp,
        }
    }

    /// Falling-sludge risk ratio proxy: `SNO_high_limit / Rdn2 + t_delay`,
    /// following the published `perf_risk_bsm2.m` expression with the final
    /// reactor XBH standing in for clarifier-bottom XBH.
    pub fn rising_ratio(&self) -> f64 {
        let temp = self.reactor5_temp_c;
        let sno_high_limit = 11.003972 * (-0.020295 * temp).exp();
        let mu_h = 4.0 * (((4.0_f64 / 3.0).ln() / 5.0) * (temp - 15.0)).exp();
        let rd_n2 = ((1.0 - 0.67) / (2.86 * 0.67))
            * (mu_h * (self.reactor5_ss / (10.0 + self.reactor5_ss).max(1.0e-9)))
            * (self.reactor5_sno / (0.5 + self.reactor5_sno).max(1.0e-9))
            * self.reactor5_xbh
            * 0.8;
        if rd_n2 <= 1.0e-12 {
            return 0.0;
        }
        let t_delay = self.reactor5_do / (2.86 * rd_n2);
        sno_high_limit / rd_n2 + t_delay
    }
}

/// Summary of one risk curve, following the official thresholds: severe
/// risk `> 0.8`, any risk `> 0.0001`, average risk = time-weighted mean,
/// longest severe run = contiguous `> 0.8` run length.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RiskSummary {
    pub average: f64,
    pub severe_percent: f64,
    pub any_percent: f64,
    pub max: f64,
    pub max_severe_days: f64,
}

pub fn summarize_risk(values: &[f64], sample_time_d: f64, total_time_d: f64) -> RiskSummary {
    if values.is_empty() || total_time_d <= 0.0 {
        return RiskSummary::default();
    }
    let n = values.len();
    let severe_count = values.iter().filter(|&&v| v > 0.8).count();
    let any_count = values.iter().filter(|&&v| v > 0.0001).count();
    let average = values.iter().sum::<f64>() * sample_time_d / total_time_d;
    let max = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let mut longest = 0usize;
    let mut run = 0usize;
    for &v in values {
        if v > 0.8 {
            run += 1;
            longest = longest.max(run);
        } else {
            run = 0;
        }
    }
    RiskSummary {
        average,
        severe_percent: (severe_count as f64 / n as f64 * 100.0).min(100.0),
        any_percent: (any_count as f64 / n as f64 * 100.0).min(100.0),
        max: if max.is_finite() { max } else { 0.0 },
        max_severe_days: (longest as f64 * sample_time_d).min(total_time_d),
    }
}

/// Full set of risk summaries for one series.
#[derive(Debug, Clone, PartialEq)]
pub struct Bsm2RiskSummary {
    pub samples: usize,
    pub evaluation_days: f64,
    pub nutrient_deficiency: RiskSummary,
    pub low_do_bulking: RiskSummary,
    pub low_fm_bulking: RiskSummary,
    pub low_fm_foaming: RiskSummary,
    pub high_rbom_foaming: RiskSummary,
    pub rising: RiskSummary,
    pub bulking: RiskSummary,
    pub foaming: RiskSummary,
    pub overall: RiskSummary,
}

fn curve_summary(values: &[f64], sample_time_d: f64, total_time_d: f64) -> RiskSummary {
    summarize_risk(values, sample_time_d, total_time_d)
}

/// Evaluate the six published BSM2 settling-risk curves over a sampled
/// series. Raw fuzzy outputs are smoothed with the official exponential
/// filter (3 d for bulking/foaming, 0.0833 d for rising).
pub fn evaluate_bsm2_risk_series(
    inputs: &[Bsm2RiskInputs],
    sample_time_d: f64,
    evaluation_days: f64,
) -> Bsm2RiskSummary {
    let total_days = if evaluation_days > 0.0 {
        evaluation_days
    } else {
        inputs.len() as f64 * sample_time_d
    };
    if inputs.is_empty() {
        let empty = RiskSummary::default();
        return Bsm2RiskSummary {
            samples: 0,
            evaluation_days: total_days,
            nutrient_deficiency: empty,
            low_do_bulking: empty,
            low_fm_bulking: empty,
            low_fm_foaming: empty,
            high_rbom_foaming: empty,
            rising: empty,
            bulking: empty,
            foaming: empty,
            overall: empty,
        };
    }
    let fis_def = fis_deficiency();
    let fis_low_do = fis_lowdobulking();
    let fis_low_fm1 = fis_ftombulking_1();
    let fis_low_fm2 = fis_ftombulking_2();
    let fis_foam1 = fis_foaming1863_1();
    let fis_foam2 = fis_foaming1863_2();
    let fis_rising = fis_rising();

    let mut n_def = Vec::with_capacity(inputs.len());
    let mut low_do = Vec::with_capacity(inputs.len());
    let mut low_fm1 = Vec::with_capacity(inputs.len());
    let mut low_fm2 = Vec::with_capacity(inputs.len());
    let mut foam1 = Vec::with_capacity(inputs.len());
    let mut foam2 = Vec::with_capacity(inputs.len());
    let mut rising = Vec::with_capacity(inputs.len());
    for input in inputs {
        n_def.push(fis_def.evaluate(&[input.bod5_to_n]));
        let fm_cod = input.fm_cod.clamp(0.0, 4.0);
        let do5 = input.reactor5_do.clamp(0.0, 8.0);
        low_do.push(fis_low_do.evaluate(&[fm_cod, do5]));
        let ss_xs = input.ss_xs_ratio.clamp(0.0, 1.5);
        let srt = input.srt_d.clamp(0.0, 20.0);
        let fm_bod5 = input.fm_bod5.clamp(0.0, 1.5);
        low_fm1.push(fis_low_fm1.evaluate(&[input.reactor1_ss.clamp(0.0, 130.0), srt]));
        low_fm2.push(fis_low_fm2.evaluate(&[fm_bod5, srt]));
        foam1.push(fis_foam1.evaluate(&[fm_bod5, ss_xs]));
        foam2.push(fis_foam2.evaluate(&[srt, ss_xs]));
        rising.push(
            fis_rising.evaluate(&[input.reactor5_sno.clamp(0.0, 40.0), input.rising_ratio()]),
        );
    }
    let smooth = |v: Vec<f64>, tau: f64| exponential_smooth(&v, sample_time_d, tau);
    let n_def = smooth(n_def, 3.0);
    let low_do = smooth(low_do, 3.0);
    let low_fm1 = smooth(low_fm1, 3.0);
    let low_fm2 = smooth(low_fm2, 3.0);
    let foam1 = smooth(foam1, 3.0);
    let foam2 = smooth(foam2, 3.0);
    let rising = smooth(rising, 0.0833);
    let low_fm_bulking: Vec<f64> = low_fm1
        .iter()
        .zip(&low_fm2)
        .map(|(a, b)| a.max(*b))
        .collect();
    // Official Foaming combines low-F/M foaming and high-RBOM foaming curves
    // via the max operator; we expose both components and their max.
    let low_fm_foaming: Vec<f64> = low_fm2.clone();
    let high_rbom_foaming: Vec<f64> = foam1.iter().zip(&foam2).map(|(a, b)| a.max(*b)).collect();
    let bulking: Vec<f64> = n_def
        .iter()
        .zip(&low_do)
        .zip(&low_fm_bulking)
        .map(|((a, b), c)| a.max(*b).max(*c))
        .collect();
    let foaming: Vec<f64> = low_fm_foaming
        .iter()
        .zip(&high_rbom_foaming)
        .map(|(a, b)| a.max(*b))
        .collect();
    let overall: Vec<f64> = bulking
        .iter()
        .zip(&foaming)
        .zip(&rising)
        .map(|((a, b), c)| a.max(*b).max(*c))
        .collect();
    let s = |v: &[f64]| curve_summary(v, sample_time_d, total_days);
    Bsm2RiskSummary {
        samples: inputs.len(),
        evaluation_days: total_days,
        nutrient_deficiency: s(&n_def),
        low_do_bulking: s(&low_do),
        low_fm_bulking: s(&low_fm_bulking),
        low_fm_foaming: s(&low_fm_foaming),
        high_rbom_foaming: s(&high_rbom_foaming),
        rising: s(&rising),
        bulking: s(&bulking),
        foaming: s(&foaming),
        overall: s(&overall),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn risk_summary_matches_official_thresholds() {
        let s = summarize_risk(&[0.0, 0.9, 0.85, 0.1, 0.0002], 0.25, 1.25);
        assert!((s.max - 0.9).abs() < 1e-12);
        assert!((s.severe_percent - 40.0).abs() < 1e-12);
        assert!((s.any_percent - 80.0).abs() < 1e-12);
        assert!((s.max_severe_days - 0.5).abs() < 1e-12);
        assert!((s.average - (0.0 + 0.9 + 0.85 + 0.1 + 0.0002) * 0.25 / 1.25).abs() < 1e-12);
    }

    #[test]
    fn empty_risk_series_is_zeroed() {
        let summary = evaluate_bsm2_risk_series(&[], 0.25, 0.0);
        assert_eq!(summary.samples, 0);
        assert_eq!(summary.overall.average, 0.0);
        assert_eq!(summary.nutrient_deficiency.severe_percent, 0.0);
    }

    #[test]
    fn fuzzy_risk_curves_are_bounded_and_high_load_raises_deficiency() {
        let low = Bsm2RiskInputs {
            bod5_to_n: 5.0,
            fm_cod: 0.2,
            fm_bod5: 0.1,
            srt_d: 10.0,
            ss_xs_ratio: 0.2,
            reactor1_ss: 5.0,
            reactor5_ss: 2.0,
            reactor5_xbh: 1000.0,
            reactor5_do: 2.0,
            reactor5_sno: 3.0,
            reactor5_temp_c: 15.0,
        };
        let high = Bsm2RiskInputs {
            bod5_to_n: 80.0,
            fm_cod: 2.5,
            fm_bod5: 1.0,
            srt_d: 15.0,
            ss_xs_ratio: 1.1,
            reactor1_ss: 80.0,
            reactor5_ss: 10.0,
            reactor5_xbh: 2500.0,
            reactor5_do: 0.2,
            reactor5_sno: 12.0,
            reactor5_temp_c: 20.0,
        };
        let summary = evaluate_bsm2_risk_series(&[low, low, high, high], 0.25, 1.0);
        assert_eq!(summary.samples, 4);
        assert!(summary.overall.max.is_finite());
        assert!(summary.nutrient_deficiency.max >= 0.0);
        let low_only = evaluate_bsm2_risk_series(&[low, low, low, low], 0.25, 1.0);
        let high_only = evaluate_bsm2_risk_series(&[high, high, high, high], 0.25, 1.0);
        assert!(
            high_only.nutrient_deficiency.average > low_only.nutrient_deficiency.average + 0.05
        );
        for r in [
            summary.nutrient_deficiency,
            summary.low_do_bulking,
            summary.low_fm_bulking,
            summary.low_fm_foaming,
            summary.high_rbom_foaming,
            summary.rising,
            summary.bulking,
            summary.foaming,
            summary.overall,
        ] {
            assert!(r.average.is_finite());
            assert!((-1.0..=2.0).contains(&r.average));
            assert!(r.severe_percent >= 0.0 && r.severe_percent <= 100.0);
        }
    }

    #[test]
    fn rising_ratio_is_positive_for_typical_state() {
        let input = Bsm2RiskInputs {
            reactor5_ss: 2.0,
            reactor5_xbh: 1500.0,
            reactor5_do: 2.0,
            reactor5_sno: 8.0,
            reactor5_temp_c: 15.0,
            ..Bsm2RiskInputs::default()
        };
        let ratio = input.rising_ratio();
        assert!(ratio.is_finite() && ratio > 0.0, "ratio={ratio}");
    }
}
