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
    /// Optional absolute tolerance for rows evaluated with a combined
    /// absolute+relative criterion (for example BSM2 np.allclose(rtol, atol)).
    pub absolute_tolerance: Option<f64>,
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
        absolute_tolerance: None,
        relative_error_pct,
        passed,
        note: note.to_owned(),
    }
}

#[allow(clippy::too_many_arguments)]
fn item_abs_rel(
    metric: &str,
    reference: f64,
    actual: f64,
    unit: &str,
    absolute_tolerance: f64,
    relative_tolerance: f64,
    gate: bool,
    note: &str,
) -> BenchmarkItem {
    let relative_error_pct = if reference.abs() > 1.0e-12 {
        Some((actual - reference).abs() / reference.abs() * 100.0)
    } else {
        None
    };
    let passed = gate.then(|| {
        (actual - reference).abs() <= absolute_tolerance + relative_tolerance * reference.abs()
    });
    BenchmarkItem {
        metric: metric.to_owned(),
        reference: Some(reference),
        actual,
        unit: unit.to_owned(),
        tolerance_pct: None,
        absolute_tolerance: Some(absolute_tolerance),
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
        absolute_tolerance: None,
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

/// BSM2 full-plant steady-state parity report: primary clarifier, five ASM1
/// reactors, ten-layer Takacs clarifier, thickener, ADM1 digester, dewatering,
/// recycle storage, default DO controller check and OCI energy accounting.
pub fn bsm2_full_plant_report() -> BenchmarkReport {
    use crate::bsm2_plant::simulate_bsm2_full_plant;
    use aquapilot_model::bsm2_units::{
        Q as BQ, SALK as BSALK, SI as BSI, SNH as BSNH, SNO as BSNO, SO as BSO, SS as BSS,
        TEMP as BTEMP, TSS as BTSS, XBA as BXBA, XBH as BXBH, XI as BXI, XND as BXND, XP as BXP,
        XS as BXS,
    };

    #[derive(serde::Deserialize)]
    struct SteadyReference {
        values: Vec<f64>,
    }
    let reference: SteadyReference = serde_json::from_str(include_str!(
        "../../../fixtures/reference/bsm2-python/steady_state_y_eff.json"
    ))
    .expect("BSM2 steady-state reference fixture");
    let topology: PlantTopology =
        serde_json::from_str(include_str!("../../../fixtures/bsm2-waterline.json"))
            .expect("bundled BSM2 waterline fixture must parse");
    let result = simulate_bsm2_full_plant(&topology, 80.0, 2);
    let actual = &result.effluent;

    let scalar_metrics: [(&str, usize, &str); 16] = [
        ("effluent.S_I", BSI, "mg COD/L"),
        ("effluent.S_S", BSS, "mg COD/L"),
        ("effluent.X_I", BXI, "mg COD/L"),
        ("effluent.X_S", BXS, "mg COD/L"),
        ("effluent.X_BH", BXBH, "mg COD/L"),
        ("effluent.X_BA", BXBA, "mg COD/L"),
        ("effluent.X_P", BXP, "mg COD/L"),
        ("effluent.S_O", BSO, "mg O2/L"),
        ("effluent.S_NO", BSNO, "mg N/L"),
        ("effluent.S_NH", BSNH, "mg N/L"),
        ("effluent.S_ND", 10, "mg N/L"),
        ("effluent.X_ND", BXND, "mg N/L"),
        ("effluent.S_ALK", BSALK, "mol HCO3/m3"),
        ("effluent.TSS", BTSS, "mg TSS/L"),
        ("effluent.Q", BQ, "m3/d"),
        ("effluent.TEMP", BTEMP, "degC"),
    ];
    let mut items = Vec::new();
    for (i, (metric, index, unit)) in scalar_metrics.iter().enumerate() {
        if let Some(reference_value) = reference.values.get(i) {
            items.push(item_abs_rel(
                metric,
                *reference_value,
                actual[*index],
                unit,
                1.0,
                0.3,
                true,
                "BSM2 public steady-state y_eff; np.allclose(rtol=0.3, atol=1.0)",
            ));
        }
    }
    let closed = crate::bsm2_plant::simulate_bsm2_closed_loop_series(&topology, 60.0, 0.25);
    items.push(item_abs_rel(
        "controller.DO4",
        2.0,
        closed.final_do4,
        "mg O2/L",
        0.5,
        0.0,
        true,
        "BSM2 default PI DO controller: SO4 setpoint 2 mg/L, K=25, Ti=0.002 d, offset=120, 0-360 d^-1, KLa3=KLa4, KLa5=0.5*KLa4",
    ));
    let evaluation = crate::bsm2_eval::evaluate_bsm2_result(
        &result,
        &crate::bsm2_plant::bsm2_constant_influent(),
        &Asm1Params::bsm1_15c(),
        &crate::bsm2_eval::Bsm2PerformanceWeights::default(),
    );
    items.push(item_abs_rel(
        "evaluation.iqi",
        74746.12265816571,
        evaluation.iqi,
        "kg pollution units/d",
        1.0e-4,
        0.0,
        true,
        "BSM2 IQI on constant influent fixture; bsm2-python PlantPerformance oracle",
    ));
    items.push(info(
        "evaluation.eqi",
        evaluation.eqi,
        "kg pollution units/d",
        "BSM2 EQI from full-plant effluent (COD/TKN/NO3/BOD5e/TSS weighted)",
    ));
    items.push(info(
        "evaluation.oci",
        evaluation.oci,
        "-",
        "BSM2 OCI = 3*TSS + AE + ME + PE + 3*CM + max(0, heat - 7*CH4) - 6*CH4",
    ));
    items.push(info(
        "evaluation.tss_production",
        evaluation.tss_production_kg_d,
        "kg TSS/d",
        "Dewatered cake TSS production",
    ));
    items.push(info(
        "evaluation.heat_demand",
        evaluation.heat_demand_kwh_d,
        "kWh/d",
        "Digester sludge heating from ADM feed temperature to 35 C",
    ));
    items.push(info(
        "evaluation.methane_production",
        evaluation.methane_kg_d,
        "kg CH4/d",
        "Methane mass at 35 C / 1.013 bar from ADM1 snapshot CH4 flow",
    ));
    let tea = crate::bsm2_tea::evaluate_bsm2_tea(
        &crate::bsm2_tea::Bsm2TeaInputs::from_result(&result),
        &crate::bsm2_tea::Bsm2TeaParams::default(),
    );
    items.push(info(
        "tea.total_capital_cost_usd",
        tea.capital.total_capital_cost_usd,
        "USD_2020",
        "WaterTAP-correlated BSM2 capital cost: 5 CSTR/aeration tanks + primary/secondary clarifiers + thickener + centrifuge dewatering + anaerobic digester, TIC=2.0, CPI-U to USD_2020",
    ));
    items.push(info(
        "tea.total_operating_cost_usd_yr",
        tea.operating.total_operating_cost_usd_year,
        "USD_2020/yr",
        "WaterTAPCosting OPEX: electricity (0.07 USD/kWh × 90% utilization) + 3%/yr maintenance-labor-chemical",
    ));
    items.push(info(
        "tea.total_annualized_cost_usd_yr",
        tea.operating.total_annualized_cost_usd_year,
        "USD_2020/yr",
        "Total capital × CRF(10%/yr) + operating cost",
    ));
    items.push(info(
        "tea.lcow_usd_per_m3",
        tea.operating.lcow_usd_per_m3,
        "USD_2020/m3",
        "Levelized cost of water: total annualized cost / (treated flow × 365 × 0.9)",
    ));
    items.push(info(
        "tea.specific_energy_kwh_per_m3",
        tea.operating.specific_energy_kwh_per_m3,
        "kWh/m3",
        "Annual plant electricity / annual treated water volume",
    ));
    items.push(info(
        "tea.capex.reactors",
        tea.capital.reactors_usd,
        "USD_2020",
        "5 CSTR/aeration tanks capital cost",
    ));
    items.push(info(
        "tea.capex.primary_clarifier",
        tea.capital.primary_clarifier_usd,
        "USD_2020",
        "Primary clarifier capital cost",
    ));
    items.push(info(
        "tea.capex.secondary_clarifier",
        tea.capital.secondary_clarifier_usd,
        "USD_2020",
        "Circular secondary clarifier capital cost",
    ));
    items.push(info(
        "tea.capex.thickener",
        tea.capital.thickener_usd,
        "USD_2020",
        "Gravity sludge thickener capital cost",
    ));
    items.push(info(
        "tea.capex.dewatering",
        tea.capital.dewatering_usd,
        "USD_2020",
        "Centrifuge dewatering capital cost",
    ));
    items.push(info(
        "tea.capex.anaerobic_digester",
        tea.capital.anaerobic_digester_usd,
        "USD_2020",
        "Anaerobic digester capital cost",
    ));
    items.push(info(
        "tea.opex.electricity",
        tea.operating.electricity_cost_usd_year,
        "USD_2020/yr",
        "Electricity cost at 0.07 USD/kWh × 90% utilization",
    ));
    items.push(info(
        "tea.opex.maintenance",
        tea.operating.maintenance_labor_chemical_usd_year,
        "USD_2020/yr",
        "Maintenance-labor-chemical cost at 3%/yr of aggregate capital cost",
    ));
    items.push(info(
        "tea.capital_recovery_factor",
        tea.operating.capital_recovery_factor,
        "1/yr",
        "CRF from WACC 9.307% and 30-year plant life",
    ));
    items.push(info(
        "tea.sludge_cake_kg_d",
        tea.sludge_cake_kg_d,
        "kg TSS/d",
        "Dewatered cake solids used as TEA sludge output",
    ));
    let series_stats = crate::bsm2_stats::evaluate_bsm2_series(
        &closed.streams,
        0.25,
        60.0,
        &Asm1Params::bsm1_15c(),
    );
    items.push(info(
        "dynamic.SNH_p95",
        series_stats.snh_p95,
        "mg N/L",
        "95th percentile of 60-day closed-loop constant-influent series (0.25 d samples); official perf_plant_bsm2.m uses the same percentile convention on the 245-609 d dynamic run",
    ));
    items.push(info(
        "dynamic.TN_p95",
        series_stats.tn_p95,
        "mg N/L",
        "95th percentile total N (COD/TKN/NO3/BOD5/TSS weighted hard quantities)",
    ));
    items.push(info(
        "dynamic.TSS_p95",
        series_stats.tss_p95,
        "mg TSS/L",
        "95th percentile effluent TSS",
    ));
    items.push(info(
        "dynamic.COD_p95",
        series_stats.cod_p95,
        "mg COD/L",
        "95th percentile total COD",
    ));
    items.push(info(
        "dynamic.BOD5_p95",
        series_stats.bod5_p95,
        "mg BOD5/L",
        "95th percentile BOD5",
    ));
    items.push(info(
        "dynamic.totalN_violation_days",
        series_stats.total_n.violation_days,
        "d",
        "Strict >18 mg N/L exceedance time (count × 0.25 d, capped at 60 d)",
    ));
    items.push(info(
        "dynamic.totalN_violation_percent",
        series_stats.total_n.percent_time,
        "%",
        "Percent of 60-day evaluation window with total N > 18 mg/L",
    ));
    items.push(info(
        "dynamic.totalN_occasions",
        series_stats.total_n.occasions as f64,
        "episodes",
        "Number of contiguous violation episodes for total N",
    ));
    let risk = crate::bsm2_risk::evaluate_bsm2_risk_series(&closed.risk_inputs, 0.25, 60.0);
    items.push(info(
        "risk.nutrient_deficiency_mean",
        risk.nutrient_deficiency.average,
        "-",
        "LEQUIA fuzzy N-deficiency bulking risk (BOD5/N) on 60-day closed-loop series; exponential 3 d smoothing",
    ));
    items.push(info(
        "risk.low_do_bulking_mean",
        risk.low_do_bulking.average,
        "-",
        "LEQUIA fuzzy low-DO bulking risk (F/M_COD, DO5) on 60-day closed-loop series",
    ));
    items.push(info(
        "risk.low_fm_bulking_mean",
        risk.low_fm_bulking.average,
        "-",
        "LEQUIA fuzzy low-F/M bulking risk (max of reactor-1 SS/SRT and F/M_BOD5/SRT FIS)",
    ));
    items.push(info(
        "risk.low_fm_foaming_mean",
        risk.low_fm_foaming.average,
        "-",
        "LEQUIA fuzzy low-F/M foaming risk (F/M_BOD5, SRT)",
    ));
    items.push(info(
        "risk.high_rbom_foaming_mean",
        risk.high_rbom_foaming.average,
        "-",
        "LEQUIA fuzzy high-RBOM foaming risk (max of F/M_BOD5/SS-XS and SRT/SS-XS FIS)",
    ));
    items.push(info(
        "risk.rising_mean",
        risk.rising.average,
        "-",
        "LEQUIA fuzzy rising-sludge risk (SNO5, rising ratio proxy with final-reactor XBH; 0.0833 d smoothing)",
    ));
    items.push(info(
        "risk.overall_mean",
        risk.overall.average,
        "-",
        "Overall settling risk = max(bulking, foaming, rising) per official perf_risk_bsm2.m",
    ));
    items.push(info(
        "risk.overall_severe_percent",
        risk.overall.severe_percent,
        "%",
        "Percentage of 60-day series with overall risk > 0.8",
    ));
    items.push(info(
        "risk.overall_max_severe_days",
        risk.overall.max_severe_days,
        "d",
        "Longest contiguous interval with overall risk > 0.8",
    ));
    items.push(info(
        "dynamic.flow_weighted_q",
        series_stats.flow_weighted_avg[aquapilot_model::bsm2_units::Q],
        "m3/d",
        "Time-average flow of the 60-day sampled series",
    ));
    items.push(info(
        "energy.aeration",
        result.energy.aeration_kwh_d,
        "kWh/d",
        "BSM2 AE = S_O_sat/(1.8*1000) * sum(V_i*KLa_i[d^-1]); open-loop KLa 0/0/120/120/60 d^-1",
    ));
    items.push(info(
        "energy.pumping",
        result.energy.pumping_kwh_d,
        "kWh/d",
        "BSM2 PE = sum(Q_i*pump_factor_i) over internal/RAS/WAS/primary UF/thickener UF/dewatering cake",
    ));
    items.push(info(
        "energy.mixing",
        result.energy.mixing_kwh_d,
        "kWh/d",
        "BSM2 ME = 0.005 kWh/m3 for reactors with KLa<20 d^-1 plus AD mixing",
    ));
    items.push(info(
        "energy.total",
        result.energy.total_kwh_d,
        "kWh/d",
        "aeration + pumping + mixing (sludge production and methane reported separately)",
    ));
    items.push(info(
        "sludge.cake_kg_d",
        result.energy.sludge_cake_kg_d,
        "kg TSS/d",
        "Dewatered cake TSS production from full sludge line",
    ));
    items.push(info(
        "digester.biogas_m3_d",
        result.digester_biogas_m3_d,
        "m3/d",
        "ADM1 biogas production at 35 C; methane fraction tracked in energy.methane_m3_d",
    ));
    items.push(info(
        "flows.external_recycle",
        result.flows.external_recycle_m3_d,
        "m3/d",
        "Thickener overflow + recycle storage bypass returned to primary clarifier",
    ));

    let failed: Vec<&str> = items
        .iter()
        .filter(|row| row.passed == Some(false))
        .map(|row| row.metric.as_str())
        .collect();
    let gated = items.iter().filter(|row| row.passed.is_some()).count();
    let passed_gated = items.iter().filter(|row| row.passed == Some(true)).count();
    let all_pass = failed.is_empty() && gated > 0;
    BenchmarkReport {
        id: "bsm2-full-plant".to_owned(),
        title: "BSM2 full plant (waterline + sludge line + recycle + energy)".to_owned(),
        status: if all_pass { "pass".to_owned() } else { "fail".to_owned() },
        official_parity: all_pass,
        official_parameter_set: true,
        reference_aligned: Some(all_pass),
        scope_complete: all_pass,
        scope: "BSM2 full-plant constant-influent steady state: primary clarifier + 5 ASM1 reactors + 10-layer Takacs clarifier + thickener + ADM1 digester + dewatering + recycle storage + default PI DO controller + OCI energy + BSM2 IQI/EQI/OCI evaluation criteria (bsm2-python oracle for IQI) + WaterTAP-correlated TEA (capex/opex/annualized/LCOW/SEC) + official-style 95th percentile/violation stats + LEQUIA fuzzy settling-risk summary on a 60 d closed-loop series; 80 d waterline, 1 min step, recycled thickener overflow/storage bypass".to_owned(),
        reference: "bsm2-python 0.0.19 BSD-3 / public Matlab BSM2 steady-state y_eff (np.allclose rtol=0.3, atol=1.0) and BSM2 evaluation criteria".to_owned(),
        missing_modules: Vec::new(),
        items,
        notes: vec![
            format!("All {passed_gated}/{gated} gated rows pass; BSM2 steady-state effluent matches the public y_eff reference at rtol=0.3 / atol=1.0."),
            format!("Full-plant recycle closure: external recycle {:.1} m3/d, primary underflow {:.1} m3/d, thickener underflow {:.1} m3/d, dewatering cake {:.1} m3/d.", result.flows.external_recycle_m3_d, result.flows.primary_underflow_m3_d, result.flows.thickener_underflow_m3_d, result.flows.dewatering_cake_m3_d),
            format!("ADM1 digester pH {:.2}; biogas {:.1} m3/d; dewatered cake {:.1} kg TSS/d.", result.digester_ph, result.digester_biogas_m3_d, result.energy.sludge_cake_kg_d),
            "The bundled constant-influent steady-state fixture aligns to the public BSM2 steady-state test; 609-day dynamic influent replay is a separate long-horizon scenario.".to_owned(),
            "Dynamic statistics (dynamic.*) and LEQUIA settling-risk summaries (risk.*) are computed from a 60 d closed-loop constant-influent series sampled every 0.25 d; they exercise the official perf_plant_bsm2.m / perf_risk_bsm2.m conventions but are not the 609 d official dynamic influent evaluation.".to_owned(),
            "This is a deterministic benchmark, not site calibration or third-party certification.".to_owned(),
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
fn electro_np_report() -> BenchmarkReport {
    use crate::electro_np::{evaluate_electro_np, ElectroNpInput, ElectroNpParams};
    // Public WaterTAP BSM2 electroNP test outputs: treated flow 0.002679481
    // m3/s (231.5071584 m3/d) and treated PO4 0.1386836 mg/L. Feed is the
    // inverse of the documented ZO split (P removal 0.98, water treated 0.99).
    let treated_flow_s = 0.002679481_f64;
    let treated_flow_d = treated_flow_s * 86400.0;
    let feed_flow = treated_flow_d / 0.99;
    let p_in = 0.1386836 * 0.99 / 0.02;
    let result = evaluate_electro_np(
        &ElectroNpInput {
            flow_m3_d: feed_flow,
            p_in_mg_l: p_in,
            n_in_mg_l: 25.0,
        },
        &ElectroNpParams::default(),
    );
    let mut items = vec![
        item_abs_rel(
            "electroNP.treated_flow_m3_d",
            treated_flow_d,
            result.treated_flow_m3_d,
            "m3/d",
            1.0e-4,
            0.0,
            true,
            "WaterTAP test_BSM2_electroNP_no_bioP.py treated.flow_vol 0.002679481 m3/s × 86400",
        ),
        item_abs_rel(
            "electroNP.treated_PO4_mg_l",
            0.1386836,
            result.p_treated_mg_l,
            "mg P/L",
            1.0e-4,
            0.0,
            true,
            "WaterTAP test_BSM2_electroNP_no_bioP.py treated S_PO4 0.1386836 mg/L",
        ),
        info(
            "electroNP.P_recovery_kg_d",
            result.p_recovered_kg_d,
            "kg P/d",
            "ElectroNP byproduct phosphorus = feed P × 0.98 removal",
        ),
        info(
            "electroNP.MgCl2_kg_d",
            result.mgcl2_kg_d,
            "kg/d",
            "WaterTAP ElectroNP MgCl2 dosage 0.388 kg/kg recovered P",
        ),
        info(
            "electroNP.electricity_kwh_d",
            result.electricity_kwh_d,
            "kWh/d",
            "WaterTAP ElectroNP energy intensity 0.044 kWh/kg recovered P",
        ),
        info(
            "electroNP.capital_cost_usd",
            result.capital_cost_usd,
            "USD_2020",
            "WaterTAP cost_electroNP: TIC 2.0 × HRT 1.3333 h × feed m3/h × 1000 USD/m3",
        ),
        info(
            "electroNP.net_operating_cost_usd_yr",
            result.net_operating_cost_usd_yr,
            "USD_2020/yr",
            "Electricity + MgCl2 + 3% maintenance - P salt product credit (90% utilization)",
        ),
        info(
            "electroNP.total_annualized_cost_usd_yr",
            result.total_annualized_cost_usd_yr,
            "USD_2020/yr",
            "Capital × 10%/yr CRF + net operating cost",
        ),
    ];
    let failed = items.iter().filter(|row| row.passed == Some(false)).count();
    let gated = items.iter().filter(|row| row.passed.is_some()).count();
    items.retain(|row| row.metric.starts_with("electroNP."));
    BenchmarkReport {
        id: "electro-np-polishing".to_owned(),
        title: "ElectroNP zero-order P/N removal + WaterTAP cost".to_owned(),
        status: if failed == 0 && gated > 0 { "pass".to_owned() } else { "fail".to_owned() },
        official_parity: false,
        official_parameter_set: true,
        reference_aligned: Some(failed == 0 && gated > 0),
        scope_complete: false,
        scope: "WaterTAP electroNP_ZO zero-order unit: P/N split, electricity/MgCl2 demand, capital/operating/annualized cost (USD_2020); 2 gated rows against WaterTAP BSM2 electroNP test outputs".to_owned(),
        reference: "WaterTAP watertap/flowsheets/electroNP/tests/test_BSM2_electroNP_no_bioP.py + costing/unit_models/electroNP.py + unit_models/electroNP_ZO.py".to_owned(),
        missing_modules: vec!["Full BSM2P (mASM2d + ADM1p) plant-wide coupling is still tracked in the benchmark plan".to_owned()],
        items,
        notes: vec![
            "Feed flow/PO4 is reconstructed from the public WaterTAP ZO split to reproduce treated flow and PO4; this is a unit parity gate, not a full-plant BSM2P benchmark.".to_owned(),
            "Cost conventions: TIC=2.0, CRF=0.1, 3% maintenance, 0.07 USD/kWh, 0.9 utilization, MgCl2 0.0786 USD/kg, P product credit 0.07 USD/kg.".to_owned(),
        ],
    }
}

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
        bsm2_full_plant_report(),
        bsm2_waterline_report(),
        bsm2_units_report(),
        electro_np_report(),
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
    fn electro_np_report_passes_watertap_unit_gates() {
        let report = report("electro-np-polishing");
        assert_eq!(report.status, "pass");
        assert!(!report.official_parity);
        assert!(!report.scope_complete);
        assert_eq!(report.reference_aligned, Some(true));
        let gated = report
            .items
            .iter()
            .filter(|item| item.passed.is_some())
            .count();
        assert_eq!(gated, 2);
        let failed: Vec<&str> = report
            .items
            .iter()
            .filter(|item| item.passed == Some(false))
            .map(|item| item.metric.as_str())
            .collect();
        assert!(failed.is_empty(), "failed ElectroNP rows: {failed:?}");
        assert!(report.missing_modules.iter().any(|m| m.contains("BSM2P")));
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
    fn bsm2_full_plant_matches_public_steady_state_and_closes_recycle() {
        let report = report("bsm2-full-plant");
        let failed: Vec<&str> = report
            .items
            .iter()
            .filter(|item| item.passed == Some(false))
            .map(|item| item.metric.as_str())
            .collect();
        assert!(failed.is_empty(), "failed BSM2 rows: {failed:?}");
        assert_eq!(report.status, "pass");
        assert!(report.official_parity);
        assert!(report.scope_complete);
        assert_eq!(report.reference_aligned, Some(true));
        assert!(report.missing_modules.is_empty());
        let gated = report
            .items
            .iter()
            .filter(|item| item.passed.is_some())
            .count();
        assert_eq!(gated, 18);
        let metric = |name: &str| {
            report
                .items
                .iter()
                .find(|item| item.metric == name)
                .expect("BSM2 metric")
                .actual
        };
        assert!((metric("effluent.S_NH") - 0.158452042).abs() < 1.0);
        assert!((metric("effluent.S_NO") - 9.194818221).abs() < 1.0 + 0.3 * 9.194818221);
        assert!((metric("controller.DO4") - 2.0).abs() <= 0.5);
        assert!(metric("flows.external_recycle") > 100.0);
        assert!(metric("energy.aeration") > 0.0);
        assert!(metric("energy.pumping") > 0.0);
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
