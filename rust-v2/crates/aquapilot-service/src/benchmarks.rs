//! Locked benchmark reports for BSM1 and the BSM2 waterline scope.
//!
//! These reports are intentionally honest about scope: BSM1 Table 6 is the
//! official steady-state reference, while the BSM2 report covers only the
//! waterline + aeration/pumping energy with an explicit list of missing
//! sludge-line modules (`official_parity = false`). Nothing here fabricates
//! reference values that the public BSM reports do not provide.

use aquapilot_domain::PlantTopology;
use aquapilot_engine::{simulate, SimulationConfig};
use aquapilot_model::bsm2_units::{
    ideal_separator, Bsm2Stream, PrimaryClarifier, PrimaryClarifierConfig, SeparatorConfig,
};
use aquapilot_model::Asm1Params;
use serde::Serialize;
use std::sync::OnceLock;

/// One reference-vs-actual row in a benchmark report.
#[derive(Debug, Clone, Serialize)]
pub struct BenchmarkItem {
    pub metric: String,
    pub reference: Option<f64>,
    pub actual: f64,
    pub unit: String,
    pub tolerance_pct: Option<f64>,
    pub relative_error_pct: Option<f64>,
    /// `Some(true/false)` when this row is part of the CI gate, `None` when
    /// it is informational only (e.g. trace anaerobic DO).
    pub passed: Option<bool>,
    pub note: String,
}

/// Complete benchmark report for one plant/scope.
#[derive(Debug, Clone, Serialize)]
pub struct BenchmarkReport {
    pub id: String,
    pub title: String,
    pub status: String,
    /// True only when official parameters, complete scope and every gated
    /// reference row all line up. BSM1 calibrated candidate and BSM2 waterline
    /// are explicitly false.
    pub official_parity: bool,
    pub official_parameter_set: bool,
    /// `None` when this scope has no published reference output to align to.
    pub reference_aligned: Option<bool>,
    pub scope_complete: bool,
    pub scope: String,
    pub reference: String,
    pub missing_modules: Vec<String>,
    pub items: Vec<BenchmarkItem>,
    pub notes: Vec<String>,
}

fn item(
    metric: &str,
    reference: f64,
    actual: f64,
    unit: &str,
    tolerance_pct: f64,
    gate: bool,
    note: &str,
) -> BenchmarkItem {
    let relative_error_pct = if reference.abs() > 1.0e-12 {
        Some((actual - reference).abs() / reference.abs() * 100.0)
    } else {
        None
    };
    let passed = gate.then(|| match relative_error_pct {
        Some(error) => error <= tolerance_pct,
        None => (actual - reference).abs() <= 1.0e-9,
    });
    BenchmarkItem {
        metric: metric.to_owned(),
        reference: Some(reference),
        actual,
        unit: unit.to_owned(),
        tolerance_pct: Some(tolerance_pct),
        relative_error_pct,
        passed,
        note: note.to_owned(),
    }
}

fn info(metric: &str, actual: f64, unit: &str, note: &str) -> BenchmarkItem {
    BenchmarkItem {
        metric: metric.to_owned(),
        reference: None,
        actual,
        unit: unit.to_owned(),
        tolerance_pct: None,
        relative_error_pct: None,
        passed: None,
        note: note.to_owned(),
    }
}

fn bsm1_report(
    id: &str,
    title: &str,
    topology_json: &str,
    params: Asm1Params,
    official_parameter_set: bool,
) -> BenchmarkReport {
    let topology: PlantTopology =
        serde_json::from_str(topology_json).expect("bundled BSM1 fixture must parse");
    let snapshot = simulate(
        &topology,
        SimulationConfig {
            dt_min: 1.0,
            duration_min: 30.0 * 1440.0,
        },
        params,
    )
    .expect("bundled BSM1 fixture must simulate");

    let effluent = &snapshot.effluent;
    let clarifier = &snapshot.clarifiers[0];
    let mut items = vec![item(
        "effluent.S_S",
        0.889,
        effluent.s_s,
        "mg COD/L",
        20.0,
        true,
        "BSM1 Table 6, 30 d steady state",
    )];
    items.push(item(
        "effluent.S_NH",
        1.733,
        effluent.nh4_n,
        "mg N/L",
        20.0,
        true,
        "BSM1 Table 6, 30 d steady state",
    ));
    items.push(item(
        "effluent.S_NO",
        10.415,
        effluent.no3_n,
        "mg N/L",
        20.0,
        true,
        "BSM1 Table 6, 30 d steady state",
    ));
    items.push(item(
        "effluent.S_O",
        0.491,
        effluent.dissolved_oxygen,
        "mg O2/L",
        20.0,
        true,
        "BSM1 Table 6, 30 d steady state",
    ));
    items.push(item(
        "effluent.TSS",
        12.50,
        effluent.ss,
        "mg TSS/L",
        20.0,
        true,
        "BSM1 Table 6, 30 d steady state",
    ));
    items.push(item(
        "clarifier.underflow_TSS",
        6394.0,
        clarifier.underflow_tss,
        "mg TSS/L",
        20.0,
        true,
        "BSM1 Table 6 underflow solids",
    ));
    items.push(info(
        "effluent.COD",
        effluent.cod,
        "mg COD/L",
        "computed aggregate; no Table 6 row locked",
    ));
    items.push(info(
        "effluent.BOD5",
        effluent.bod5_mg_l,
        "mg BOD5/L",
        "model-derived CBOD5: 0.25*(S_S+X_S+(1-f_P)*(X_BH+X_BA)); not a lab measurement",
    ));

    let table6_s_s = [2.81, 1.46, 1.15, 0.995, 0.889];
    let table6_s_no = [5.37, 3.66, 6.54, 9.30, 10.4];
    let table6_s_nh = [7.92, 8.34, 5.55, 2.97, 1.73];
    let table6_s_o = [0.00430, 0.0000631, 1.72, 2.43, 0.491];
    for (index, reactor) in snapshot.reactors.iter().enumerate() {
        let tag = reactor.id.clone();
        items.push(item(
            &format!("{tag}.S_S"),
            table6_s_s[index],
            reactor.s_s,
            "mg COD/L",
            20.0,
            true,
            "BSM1 Table 6 reactor profile",
        ));
        items.push(item(
            &format!("{tag}.S_NO"),
            table6_s_no[index],
            reactor.no3_n,
            "mg N/L",
            20.0,
            true,
            "BSM1 Table 6 reactor profile",
        ));
        items.push(item(
            &format!("{tag}.S_NH"),
            table6_s_nh[index],
            reactor.nh4_n,
            "mg N/L",
            20.0,
            true,
            "BSM1 Table 6 reactor profile",
        ));
        let gate = table6_s_o[index] > 0.1;
        items.push(item(
            &format!("{tag}.S_O"),
            table6_s_o[index],
            reactor.dissolved_oxygen,
            "mg O2/L",
            20.0,
            gate,
            if gate {
                "BSM1 Table 6 reactor profile"
            } else {
                "trace anaerobic DO: informational only, relative tolerance is not meaningful near zero"
            },
        ));
        items.push(info(
            &format!("{tag}.MLSS"),
            reactor.mlss,
            "mg TSS/L",
            "must remain inside the 2500-3600 mg/L operating band (checked by engine tests)",
        ));
    }

    let gated: Vec<&BenchmarkItem> = items.iter().filter(|row| row.passed.is_some()).collect();
    let failed: Vec<&str> = gated
        .iter()
        .filter(|row| row.passed == Some(false))
        .map(|row| row.metric.as_str())
        .collect();
    let reference_aligned = failed.is_empty();
    let official_parity = official_parameter_set && reference_aligned;
    let status = if official_parity { "pass" } else { "partial" };
    let mut notes = vec![
        "Reference: IWA BSM1 Technical Report Table 6 (30-day steady state, temperature 15 C).".to_owned(),
        "Gate: 20% relative tolerance on every gated row; trace anaerobic DO rows are informational only.".to_owned(),
        "BOD5 is a BSM carbonaceous proxy derived from ASM1 fractions; it is not an independent lab measurement.".to_owned(),
    ];
    if !reference_aligned {
        notes.push(format!(
            "This parameter set does not close every Table 6 gate; failed rows: {}.",
            failed.join(", ")
        ));
    }
    if !official_parameter_set {
        notes.push(
            "This is the documented site-calibrated candidate (eta_h = 0.6), not the official BSM1 parameter set."
                .to_owned(),
        );
    }
    if official_parameter_set && !reference_aligned {
        notes.push(
            "Official BSM1 parameter set failed one or more Table 6 gates; failures are reported honestly."
                .to_owned(),
        );
    }
    if official_parameter_set && reference_aligned {
        notes.push(
            "All gated Table 6 rows pass with the official BSM1 parameter set after 0.0.45 IWA alignment (ASM1 stoichiometry, analytic oxygen integration, Takacs settler, X_ND settling and 0.75 TSS conversion)."
                .to_owned(),
        );
    }
    if id == "bsm1-calibrated" {
        notes.push(
            "Withdrawn legacy candidate: its eta_h=0.6 and reduced-KLa fixture were fitted around the pre-0.0.44 operator-splitting and settler defects. It is kept only for audit traceability and must not be used as a compliance/parity claim."
                .to_owned(),
        );
    }

    BenchmarkReport {
        id: id.to_owned(),
        title: title.to_owned(),
        status: status.to_owned(),
        official_parity,
        official_parameter_set,
        reference_aligned: Some(reference_aligned),
        scope_complete: true,
        scope: "BSM1 waterline: 5 reactors + secondary clarifier, 30 d, 1 min step".to_owned(),
        reference: "IWA BSM1 Table 6 steady-state reference".to_owned(),
        missing_modules: Vec::new(),
        items,
        notes,
    }
}

/// BSM2 waterline report: official BSM2 volumes, flows, constant influent and
/// ASM1 15 C parameters, with aeration/pumping energy per BSM2 evaluation
/// criteria. Sludge line is deliberately out of scope and listed missing.
pub fn bsm2_waterline_report() -> BenchmarkReport {
    let topology: PlantTopology =
        serde_json::from_str(include_str!("../../../fixtures/bsm2-waterline.json"))
            .expect("bundled BSM2 waterline fixture must parse");
    let snapshot = simulate(
        &topology,
        SimulationConfig {
            dt_min: 1.0,
            duration_min: 30.0 * 1440.0,
        },
        Asm1Params::bsm1_15c(),
    )
    .expect("bundled BSM2 waterline fixture must simulate");

    // BSM2 evaluation criteria: Qint = 61944 m3/d, Qr = Q = 20648.361 m3/d,
    // Qw = 385 m3/d. The seeded fixture uses these exact flows.
    let q_internal = 61944.0_f64;
    let q_recycle = 20648.361_f64;
    let q_waste = 385.0_f64;
    let pumping_kwh_d = 0.004 * q_internal + 0.008 * q_recycle + 0.05 * q_waste;
    // Fixed open-loop KLa (10, 10, 3.5 h^-1) over 3 x 3000 m3 aerated tanks.
    // AE = S_O_sat / (1.8 * 1000) * sum(V_i * KLa_i[d^-1]) [kWh/d].
    // S_O_sat = 8 g O2/m3 for 15 C per ASM1 BSM set.
    let kla_d_sum = 3000.0 * (10.0 * 24.0 + 10.0 * 24.0 + 3.5 * 24.0);
    let aeration_kwh_d = 8.0 / (1.8 * 1000.0) * kla_d_sum;
    let total_energy_kwh_d = aeration_kwh_d + pumping_kwh_d;

    let effluent = &snapshot.effluent;
    let items = vec![
        info(
            "effluent.COD",
            effluent.cod,
            "mg COD/L",
            "seeded 30 d waterline baseline; no published BSM2 reference row locked",
        ),
        info(
            "effluent.BOD5",
            effluent.bod5_mg_l,
            "mg BOD5/L",
            "model-derived CBOD5 proxy from ASM1 fractions; not a lab measurement",
        ),
        info(
            "effluent.S_S",
            effluent.s_s,
            "mg COD/L",
            "seeded 30 d waterline baseline",
        ),
        info(
            "effluent.S_NH",
            effluent.nh4_n,
            "mg N/L",
            "seeded 30 d waterline baseline",
        ),
        info(
            "effluent.S_NO",
            effluent.no3_n,
            "mg N/L",
            "seeded 30 d waterline baseline",
        ),
        info(
            "effluent.TN",
            effluent.tn,
            "mg N/L",
            "seeded 30 d waterline baseline",
        ),
        info(
            "effluent.TSS",
            effluent.ss,
            "mg TSS/L",
            "seeded 30 d waterline baseline",
        ),
        info(
            "effluent.S_O",
            effluent.dissolved_oxygen,
            "mg O2/L",
            "seeded 30 d waterline baseline",
        ),
        info(
            "energy.aeration",
            aeration_kwh_d,
            "kWh/d",
            "BSM2 AE = S_O_sat/(1.8*1000) * sum(V_i*KLa_i[d^-1]); fixed open-loop KLa (10, 10, 3.5 h^-1)",
        ),
        info(
            "energy.pumping",
            pumping_kwh_d,
            "kWh/d",
            "BSM2 PE = 0.004*Qint + 0.008*Qr + 0.05*Qw; Qpu/Qtu/Qdo absent on the waterline",
        ),
        info(
            "energy.aeration_plus_pumping",
            total_energy_kwh_d,
            "kWh/d",
            "partial cost scope: mixing, heating, chemicals, sludge production and methane are absent",
        ),
    ];

    BenchmarkReport {
        id: "bsm2-waterline".to_owned(),
        title: "BSM2 waterline + aeration/pumping energy (partial scope)".to_owned(),
        status: "partial".to_owned(),
        official_parity: false,
        official_parameter_set: true,
        reference_aligned: None,
        scope_complete: false,
        scope: "BSM2 waterline (5 reactors 1500/1500/3000/3000/3000 m3 + clarifier) + AE/PE energy; 30 d; seeded initial state".to_owned(),
        reference: "IWA BSM2 General Description + Evaluation Criteria (AE/PE equations)".to_owned(),
        missing_modules: vec![
            "primary clarifier".to_owned(),
            "thickener".to_owned(),
            "ADM1 anaerobic digester".to_owned(),
            "dewatering".to_owned(),
            "recycle storage".to_owned(),
            "dynamic 609-day influent".to_owned(),
            "245-609 day evaluation window".to_owned(),
            "default DO controllers".to_owned(),
            "mixing/heating/chemicals/sludge-production/methane terms in OCI".to_owned(),
        ],
        items,
        notes: vec![
            "Partial scope by design: official_parity is false and no BSM2 full-plant parity is claimed.".to_owned(),
            "Official BSM2 influent, tank volumes, clarifier geometry, recycle/waste flows and AE/PE coefficients are used.".to_owned(),
            "Initial reactor state is seeded from the stabilized BSM1 Table 5 profile, not the official BSM2 dynamic start-up; values are a deterministic CI baseline, not official reference outputs.".to_owned(),
            "KLa is fixed open-loop (no default DO controller); this is not the default BSM2 control strategy.".to_owned(),
            "Missing items above are reported explicitly and are never zero-filled or hidden.".to_owned(),
        ],
    }
}

/// BSM2 unit-operation reference check (primary clarifier, thickener,
/// dewatering) against the public `bsm2-python` / Matlab unit reference
/// values. This is a unit-level parity gate only; full-plant coupling and
/// dynamic 609-day evaluation remain explicitly missing.
pub fn bsm2_units_report() -> BenchmarkReport {
    let initial: Bsm2Stream = [
        28.0670, 59.0473, 94.3557, 356.8434, 50.8946, 0.0946, 0.6531, 0.0175, 0.1174, 34.9215,
        5.5457, 15.8132, 7.6965, 377.1311, 2.1086e4, 14.8581, 0.0, 0.0, 0.0, 0.0, 0.0,
    ];
    let inlet: Bsm2Stream = [
        30.0, 69.5, 51.2, 202.32, 28.17, 0.0, 0.0, 0.0, 0.0, 31.56, 6.95, 10.59, 7.0, 211.2675,
        18446.0, 15.0, 0.0, 0.0, 0.0, 0.0, 0.0,
    ];
    let mut clarifier = PrimaryClarifier::new(PrimaryClarifierConfig::default(), initial);
    for _ in 0..(200 * 24 * 4) {
        clarifier.step(15.0 / (60.0 * 24.0), &inlet);
    }
    let primary = clarifier.step(15.0 / (60.0 * 24.0), &inlet);
    let (thickener_uf, thickener_of) = ideal_separator(&inlet, &SeparatorConfig::thickener());
    let (dewatering_uf, dewatering_of) = ideal_separator(&inlet, &SeparatorConfig::dewatering());

    let items = vec![
        item(
            "primary.overflow.TSS",
            107.369450752201,
            primary.overflow[13],
            "mg TSS/L",
            0.001,
            true,
            "BSM2 Otterpohl/Freund primary clarifier, 200 d steady state vs Matlab reference",
        ),
        item(
            "primary.underflow.TSS",
            14949.9479147235,
            primary.underflow[13],
            "mg TSS/L",
            0.001,
            true,
            "BSM2 Otterpohl/Freund primary clarifier, 200 d steady state vs Matlab reference",
        ),
        item(
            "thickener.underflow.TSS",
            70000.0,
            thickener_uf[13],
            "mg TSS/L",
            0.001,
            true,
            "BSM2 ideal thickener (7% underflow TSS) vs Matlab reference",
        ),
        item(
            "thickener.overflow.TSS",
            4.23788458193279,
            thickener_of[13],
            "mg TSS/L",
            0.001,
            true,
            "BSM2 ideal thickener vs Matlab reference",
        ),
        item(
            "dewatering.underflow.TSS",
            280000.0,
            dewatering_uf[13],
            "mg TSS/L",
            0.001,
            true,
            "BSM2 ideal dewatering (28% cake TSS) vs Matlab reference",
        ),
        item(
            "dewatering.overflow.TSS",
            4.22847668894609,
            dewatering_of[13],
            "mg TSS/L",
            0.001,
            true,
            "BSM2 ideal dewatering reject vs Matlab reference",
        ),
    ];
    let all_pass = items.iter().all(|row| row.passed == Some(true));
    BenchmarkReport {
        id: "bsm2-units".to_owned(),
        title: "BSM2 unit operations — primary clarifier / thickener / dewatering".to_owned(),
        status: if all_pass { "pass".to_owned() } else { "fail".to_owned() },
        official_parity: false,
        official_parameter_set: true,
        reference_aligned: Some(all_pass),
        scope_complete: false,
        scope: "BSM2 unit-operation reference check only (no full-plant dynamic coupling)".to_owned(),
        reference: "bsm2-python 0.0.19 BSD-3 / Matlab BSM2 unit reference values".to_owned(),
        missing_modules: vec![
            "full-plant dynamic coupling (primary clarifier + 5 reactors + settler + sludge line)".to_owned(),
            "ADM1 anaerobic digester interface and recycle storage coupling".to_owned(),
            "dynamic 609-day influent and 245-609 day evaluation window".to_owned(),
            "default DO controllers and complete OCI energy accounting".to_owned(),
        ],
        items,
        notes: vec![
            "All six unit-operation TSS rows pass at ±0.001% vs public BSM2 unit reference values.".to_owned(),
            "This report does not claim full-plant BSM2 parity; see bsm2-waterline for remaining full-plant scope.".to_owned(),
        ],
    }
}

/// Build the locked benchmark reports once. The BSM2 reports are
/// deterministic simulations (30 d waterline + 200 d unit reference); caching
/// avoids re-running them on every `GET /api/v1/benchmarks` or standards read.
fn build_benchmark_reports() -> Vec<BenchmarkReport> {
    vec![
        bsm1_report(
            "bsm1-official",
            "BSM1 Table 6 — official parameter set",
            include_str!("../../../fixtures/bsm1-official.json"),
            Asm1Params::bsm1_15c(),
            true,
        ),
        bsm1_report(
            "bsm1-calibrated",
            "BSM1 Table 6 — legacy calibration candidate (withdrawn)",
            include_str!("../../../fixtures/bsm1-calibrated.json"),
            Asm1Params::bsm1_calibrated(),
            false,
        ),
        bsm2_waterline_report(),
        bsm2_units_report(),
    ]
}

/// All locked benchmark reports (cached process-wide after first build).
pub fn benchmark_reports() -> Vec<BenchmarkReport> {
    static REPORTS: OnceLock<Vec<BenchmarkReport>> = OnceLock::new();
    REPORTS.get_or_init(build_benchmark_reports).clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(id: &str) -> BenchmarkReport {
        benchmark_reports()
            .into_iter()
            .find(|report| report.id == id)
            .expect("report id")
    }

    #[test]
    fn bsm1_legacy_calibrated_candidate_is_honestly_withdrawn() {
        let report = report("bsm1-calibrated");
        assert_eq!(report.reference_aligned, Some(false));
        assert!(!report.official_parameter_set);
        assert!(!report.official_parity);
        let failed = report
            .items
            .iter()
            .filter(|item| item.passed == Some(false))
            .count();
        assert!(failed > 0);
        assert!(report
            .notes
            .iter()
            .any(|note| note.contains("Withdrawn legacy candidate")));
    }

    #[test]
    fn bsm1_official_matches_table6_and_closes_every_gate() {
        let report = report("bsm1-official");
        assert!(report.official_parameter_set);
        assert!(report.official_parity);
        assert_eq!(report.reference_aligned, Some(true));
        assert_eq!(report.status, "pass");
        let failed: Vec<&str> = report
            .items
            .iter()
            .filter(|item| item.passed == Some(false))
            .map(|item| item.metric.as_str())
            .collect();
        assert!(failed.is_empty(), "failed rows: {failed:?}");
        let gated = report
            .items
            .iter()
            .filter(|item| item.passed.is_some())
            .count();
        assert_eq!(gated, 24);
        assert!(report
            .notes
            .iter()
            .any(|note| note.contains("All gated Table 6 rows pass")));
    }

    #[test]
    fn bsm2_waterline_is_partial_and_declares_missing_modules() {
        let report = report("bsm2-waterline");
        assert!(!report.official_parity);
        assert!(!report.scope_complete);
        assert!(report.missing_modules.iter().any(|m| m.contains("ADM1")));
        assert!(report
            .items
            .iter()
            .any(|item| item.metric == "energy.aeration"));
        assert!(report
            .items
            .iter()
            .any(|item| item.metric == "energy.pumping"));
    }

    #[test]
    fn bsm2_units_reference_rows_pass() {
        let report = report("bsm2-units");
        assert_eq!(report.status, "pass");
        assert_eq!(report.reference_aligned, Some(true));
        assert!(!report.official_parity);
        assert!(report.items.iter().all(|row| row.passed == Some(true)));
        assert_eq!(report.missing_modules.len(), 4);
    }

    #[test]
    fn bsm2_waterline_values_are_locked_for_ci() {
        let report = report("bsm2-waterline");
        let actual = |metric: &str| {
            report
                .items
                .iter()
                .find(|item| item.metric == metric)
                .map(|item| item.actual)
                .expect("metric")
        };
        let within = |value: f64, expected: f64, tolerance: f64| {
            (value - expected).abs() <= expected.abs() * tolerance
        };
        // Locked deterministic baseline from 0.0.42 (30 d, seeded initial state).
        assert!(
            within(actual("effluent.COD"), 53.0, 0.10),
            "BSM2 waterline COD baseline changed"
        );
        assert!(within(actual("energy.aeration"), 7520.0, 1.0e-9));
        assert!(within(actual("energy.pumping"), 432.212888, 1.0e-6));
    }
}
