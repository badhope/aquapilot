//! BSM2 official dynamic-influent file reader and 245-609 d evaluation-window
//! summary. File format: one sample per line, 22 whitespace-separated numeric
//! columns = time [d] followed by the 21 BSM2 stream components
//! `[S_I, S_S, X_I, X_S, X_BH, X_BA, X_P, S_O, S_NO, S_NH, S_ND, X_ND, S_ALK,
//! TSS, Q, TEMP, S_D1..S_D3, X_D4, X_D5]`.
//!
//! The 20 MB official file is an external fixture (not committed); this
//! module provides parse/slice/evaluate/CLI so a user can supply it without a
//! Python runtime.

use crate::bsm2_eval::{advanced_quantities, influent_quality_index, Bsm2PerformanceWeights};
use crate::bsm2_stats::{flow_weighted_average_stream, percentile95};
use aquapilot_model::bsm2_units::{Bsm2Stream, Q, SNH, TSS};
use aquapilot_model::Asm1Params;
use serde::Serialize;

pub const BSM2_DYNAMIC_WINDOW_START_D: f64 = 245.0;
pub const BSM2_DYNAMIC_WINDOW_END_D: f64 = 609.0;

#[derive(Debug, Clone, PartialEq)]
pub struct DynamicInfluentSample {
    pub time_d: f64,
    pub stream: Bsm2Stream,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct DynamicInfluentSummary {
    pub file_samples: usize,
    pub window_samples: usize,
    pub window_start_d: f64,
    pub window_end_d: f64,
    pub duration_days: f64,
    pub mean_flow_m3_d: f64,
    pub flow_p95_m3_d: f64,
    pub cod_p95_mg_l: f64,
    pub total_n_p95_mg_l: f64,
    pub snh_p95_mg_l: f64,
    pub tss_p95_mg_l: f64,
    pub iqi_mean_kg_pollution_units_d: f64,
    pub flow_weighted_avg: [f64; 21],
}

/// Parse whitespace-separated official `dyninfluent_bsm2.txt` content.
/// Blank lines and lines beginning with `#` are ignored; each data line must
/// have exactly 22 numeric columns.
pub fn parse_dynamic_influent(text: &str) -> Result<Vec<DynamicInfluentSample>, String> {
    let mut samples = Vec::new();
    for (line_index, raw_line) in text.lines().enumerate() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() != 22 {
            return Err(format!(
                "line {}: expected 22 columns (time + 21 stream components), got {}",
                line_index + 1,
                cols.len()
            ));
        }
        let mut values = [0.0_f64; 22];
        for (index, token) in cols.iter().enumerate() {
            values[index] = token.parse::<f64>().map_err(|error| {
                format!(
                    "line {} column {}: invalid number '{token}': {error}",
                    line_index + 1,
                    index + 1
                )
            })?;
            if !values[index].is_finite() {
                return Err(format!(
                    "line {} column {}: non-finite value",
                    line_index + 1,
                    index + 1
                ));
            }
        }
        let mut stream = [0.0_f64; 21];
        stream.copy_from_slice(&values[1..22]);
        samples.push(DynamicInfluentSample {
            time_d: values[0],
            stream,
        });
    }
    if samples.is_empty() {
        return Err("dynamic influent file contains no data rows".to_owned());
    }
    Ok(samples)
}

/// Select samples within `[start_day, end_day]` and return them plus the
/// actual window span. Matches the official `starttime=245, stoptime=609`
/// indices inclusive boundary convention.
pub fn slice_window(
    samples: &[DynamicInfluentSample],
    start_day: f64,
    end_day: f64,
) -> Result<Vec<DynamicInfluentSample>, String> {
    if !(start_day.is_finite() && end_day.is_finite()) || end_day <= start_day {
        return Err(format!(
            "invalid evaluation window [{start_day}, {end_day}]"
        ));
    }
    let selected: Vec<DynamicInfluentSample> = samples
        .iter()
        .filter(|sample| sample.time_d >= start_day && sample.time_d <= end_day)
        .cloned()
        .collect();
    if selected.is_empty() {
        return Err(format!(
            "no dynamic influent samples in window [{start_day}, {end_day}]"
        ));
    }
    Ok(selected)
}

/// Summarize an evaluation window with the same quantities used by the BSM2
/// performance report: flow-weighted mean stream, 95th percentiles of flow /
/// COD / total N / NH4-N / TSS, and mean IQI (kg pollution units/d).
pub fn evaluate_window(
    all_samples: &[DynamicInfluentSample],
    start_day: f64,
    end_day: f64,
) -> Result<DynamicInfluentSummary, String> {
    let selected = slice_window(all_samples, start_day, end_day)?;
    let streams: Vec<Bsm2Stream> = selected.iter().map(|s| s.stream).collect();
    let weighted = flow_weighted_average_stream(&streams);
    let params = Asm1Params::bsm1_15c();
    let weights = Bsm2PerformanceWeights::default();
    let mut flows = Vec::with_capacity(streams.len());
    let mut cods = Vec::with_capacity(streams.len());
    let mut tns = Vec::with_capacity(streams.len());
    let mut snhs = Vec::with_capacity(streams.len());
    let mut tsss = Vec::with_capacity(streams.len());
    let mut iqis = Vec::with_capacity(streams.len());
    for stream in &streams {
        let adv = advanced_quantities(stream, &params);
        flows.push(stream[Q]);
        cods.push(adv.cod);
        tns.push(adv.total_n);
        snhs.push(stream[SNH]);
        tsss.push(stream[TSS]);
        iqis.push(influent_quality_index(stream, &params, &weights));
    }
    let duration = end_day - start_day;
    Ok(DynamicInfluentSummary {
        file_samples: all_samples.len(),
        window_samples: selected.len(),
        window_start_d: start_day,
        window_end_d: end_day,
        duration_days: duration,
        mean_flow_m3_d: weighted[Q],
        flow_p95_m3_d: percentile95(&flows),
        cod_p95_mg_l: percentile95(&cods),
        total_n_p95_mg_l: percentile95(&tns),
        snh_p95_mg_l: percentile95(&snhs),
        tss_p95_mg_l: percentile95(&tsss),
        iqi_mean_kg_pollution_units_d: iqis.iter().sum::<f64>() / iqis.len().max(1) as f64,
        flow_weighted_avg: weighted,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SYNTHETIC: &str = "# time SI SS XI XS XBH XBA XP SO SNO SNH SND XND SALK TSS Q TEMP D1 D2 D3 D4 D5\n0.0 10 20 30 40 50 0 0 0 0 20 5 15 7 100 10000 15 0 0 0 0 0\n1.0 10 21 30 41 50 0 0 0 0 21 5 15 7 101 11000 15 0 0 0 0 0\n245.0 10 22 30 42 50 0 0 0 0 22 5 15 7 102 12000 15 0 0 0 0 0\n609.0 10 23 30 43 50 0 0 0 0 23 5 15 7 103 13000 15 0 0 0 0 0\n610.0 10 24 30 44 50 0 0 0 0 24 5 15 7 104 14000 15 0 0 0 0 0\n";

    #[test]
    fn parser_reads_22_columns_and_rejects_bad_rows() {
        let samples = parse_dynamic_influent(SYNTHETIC).expect("synthetic dynamic influent");
        assert_eq!(samples.len(), 5);
        assert_eq!(samples[0].time_d, 0.0);
        assert_eq!(samples[0].stream[Q], 10000.0);
        assert_eq!(samples[4].stream[Q], 14000.0);
        assert!(parse_dynamic_influent("0.0 1.0 2.0\n").is_err());
        assert!(parse_dynamic_influent("# empty\n").is_err());
    }

    #[test]
    fn window_slice_matches_official_245_609_bounds() {
        let samples = parse_dynamic_influent(SYNTHETIC).unwrap();
        let selected = slice_window(&samples, 245.0, 609.0).unwrap();
        assert_eq!(selected.len(), 2);
        assert_eq!(selected[0].time_d, 245.0);
        assert_eq!(selected[1].time_d, 609.0);
        assert!(slice_window(&samples, 245.0, 244.0).is_err());
    }

    #[test]
    fn window_summary_computes_flow_weighted_mean_p95_and_iqi() {
        let samples = parse_dynamic_influent(SYNTHETIC).unwrap();
        let summary = evaluate_window(&samples, 245.0, 609.0).unwrap();
        assert_eq!(summary.file_samples, 5);
        assert_eq!(summary.window_samples, 2);
        assert_eq!(summary.duration_days, 364.0);
        assert!((summary.mean_flow_m3_d - 12500.0).abs() < 1e-9);
        assert!((summary.flow_p95_m3_d - 12950.0).abs() < 1e-9);
        assert!(summary.cod_p95_mg_l > 0.0);
        assert!(summary.iqi_mean_kg_pollution_units_d > 0.0);
    }
}
