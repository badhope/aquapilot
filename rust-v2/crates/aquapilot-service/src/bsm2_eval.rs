//! BSM2 plant-performance criteria: IQI/EQI, OCI, sludge production,
//! digester heating demand and effluent limit violations.
//!
//! Equations follow the public BSM2 evaluation criteria (Alex et al.) as
//! implemented by `bsm2-python` 0.0.19 `PlantPerformance`; default weights and
//! discharge limits mirror `plantperformanceinit_bsm2.py`. This module only
//! evaluates streams/results; it does not change the simulation equations.

use aquapilot_model::bsm2_units::{
    Bsm2Stream, Q, SNH, SNO, SS, TEMP, TSS, XBA, XBH, XI, XND, XP, XS,
};
use aquapilot_model::Asm1Params;

/// BSM2 default effluent discharge limits (g/m3 = mg/L).
pub const BSM2_TOTAL_COD_MAX: f64 = 100.0;
pub const BSM2_TOTAL_N_MAX: f64 = 18.0;
pub const BSM2_SNH_MAX: f64 = 4.0;
pub const BSM2_TSS_MAX: f64 = 30.0;
pub const BSM2_BOD5_MAX: f64 = 10.0;

/// BSM2 default evaluation weights and pumping/mixing factors
/// (`plantperformanceinit_bsm2.py`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bsm2PerformanceWeights {
    pub b_ss: f64,
    pub b_cod: f64,
    pub b_nkj: f64,
    pub b_no: f64,
    pub b_bod5: f64,
    pub pf_qintr: f64,
    pub pf_qr: f64,
    pub pf_qw: f64,
    pub pf_qpu: f64,
    pub pf_qtu: f64,
    pub pf_qdo: f64,
    pub me_ad_unit: f64,
    pub rho_water_kg_m3: f64,
    pub cp_water_kj_kg_k: f64,
    pub digester_temp_c: f64,
    pub methane_lhv_kwh_kg: f64,
}

impl Default for Bsm2PerformanceWeights {
    fn default() -> Self {
        Self {
            b_ss: 2.0,
            b_cod: 1.0,
            b_nkj: 30.0,
            b_no: 10.0,
            b_bod5: 2.0,
            pf_qintr: 0.004,
            pf_qr: 0.008,
            pf_qw: 0.05,
            pf_qpu: 0.075,
            pf_qtu: 0.060,
            pf_qdo: 0.004,
            me_ad_unit: 0.005,
            rho_water_kg_m3: 1000.0,
            cp_water_kj_kg_k: 4.186,
            digester_temp_c: 35.0,
            methane_lhv_kwh_kg: 50.014 / 3.6,
        }
    }
}

/// BSM2 advanced effluent quantities (all concentrations in mg/L = g/m3).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Bsm2AdvancedQuantities {
    pub kjeldahl_n: f64,
    pub total_n: f64,
    pub cod: f64,
    pub bod5: f64,
    pub bod5e: f64,
    pub x_tss: f64,
}

/// Compute hard COD / nitrogen / BOD5 / TSS quantities exactly as BSM2's
/// `PlantPerformance.advanced_quantities`.
pub fn advanced_quantities(stream: &Bsm2Stream, params: &Asm1Params) -> Bsm2AdvancedQuantities {
    let ix = params.i_xb;
    let ip = params.i_xp;
    let fp = params.f_p;
    let kjeldahl_n = stream[SNH]
        + stream[aquapilot_model::bsm2_units::SND]
        + stream[XND]
        + ix * (stream[XBH] + stream[XBA])
        + ip * (stream[XP] + stream[XI]);
    let total_n = kjeldahl_n + stream[SNO];
    let cod = stream[SS]
        + stream[aquapilot_model::bsm2_units::SI]
        + stream[XS]
        + stream[XI]
        + stream[XBH]
        + stream[XBA]
        + stream[XP];
    let bod_base = stream[SS] + stream[XS] + (1.0 - fp) * (stream[XBH] + stream[XBA]);
    let bod5 = 0.65 * bod_base;
    let bod5e = 0.25 * bod_base;
    let x_tss = 0.75 * (stream[XS] + stream[XP] + stream[XI] + stream[XBH] + stream[XBA]);
    Bsm2AdvancedQuantities {
        kjeldahl_n,
        total_n,
        cod,
        bod5,
        bod5e,
        x_tss,
    }
}

/// Influent quality index IQI [kg pollution units/d].
pub fn influent_quality_index(
    stream: &Bsm2Stream,
    params: &Asm1Params,
    weights: &Bsm2PerformanceWeights,
) -> f64 {
    let adv = advanced_quantities(stream, params);
    (weights.b_ss * stream[TSS]
        + weights.b_cod * adv.cod
        + weights.b_nkj * adv.kjeldahl_n
        + weights.b_no * stream[SNO]
        + weights.b_bod5 * adv.bod5)
        * stream[Q]
        / 1000.0
}

/// Effluent quality index EQI [kg pollution units/d] with optional plant and
/// activated-sludge bypass streams (entries after the 5th reactor). Follows
/// BSM2's flow-weighted bypass mixing and BOD5e for the main effluent.
pub fn effluent_quality_index(
    stream: &Bsm2Stream,
    plant_bypass: Option<&Bsm2Stream>,
    as_bypass: Option<&Bsm2Stream>,
    params: &Asm1Params,
    weights: &Bsm2PerformanceWeights,
) -> f64 {
    let zero = [0.0; 21];
    let pbp = plant_bypass.unwrap_or(&zero);
    let abp = as_bypass.unwrap_or(&zero);
    let qe = stream[Q] + pbp[Q] + abp[Q];
    if qe <= 1.0e-12 {
        return 0.0;
    }
    let adv_main = advanced_quantities(stream, params);
    let adv_pbp = advanced_quantities(pbp, params);
    let adv_abp = advanced_quantities(abp, params);
    let mix = |a: f64, b: f64, c: f64| (a * stream[Q] + b * pbp[Q] + c * abp[Q]) / qe;
    let tsse = mix(stream[TSS], pbp[TSS], abp[TSS]);
    let cod = mix(adv_main.cod, adv_pbp.cod, adv_abp.cod);
    let nkje = mix(adv_main.kjeldahl_n, adv_pbp.kjeldahl_n, adv_abp.kjeldahl_n);
    let snoe = mix(stream[SNO], pbp[SNO], abp[SNO]);
    let bod5e = mix(adv_main.bod5e, adv_pbp.bod5, adv_abp.bod5);
    (weights.b_ss * tsse
        + weights.b_cod * cod
        + weights.b_nkj * nkje
        + weights.b_no * snoe
        + weights.b_bod5 * bod5e)
        * qe
        / 1000.0
}

/// BSM2 operational cost index OCI [-]. Energy terms are kWh/d, `tss` and
/// `cm` are kg TSS/d and kg COD/d (added carbon), `he` is digester heat
/// demand kWh/d and `mp` is methane production kg CH4/d.
pub fn operational_cost_index(
    pe: f64,
    ae: f64,
    me: f64,
    tss: f64,
    cm: f64,
    he: f64,
    mp: f64,
) -> f64 {
    let tss_cost = 3.0 * tss;
    let ae_cost = ae;
    let me_cost = me;
    let pe_cost = pe;
    let cm_cost = 3.0 * cm;
    let he_cost = (he - 7.0 * mp).max(0.0);
    let mp_income = 6.0 * mp;
    tss_cost + ae_cost + me_cost + pe_cost + cm_cost + he_cost - mp_income
}

/// Pumping energy [kWh/d] for BSM2 flows (m3/d): internal recycle, RAS,
/// wastage, primary underflow, thickener underflow, dewatering cake.
pub fn pumping_energy_kwh_d(
    q_internal: f64,
    q_ras: f64,
    q_was: f64,
    q_primary_underflow: f64,
    q_thickener_underflow: f64,
    q_dewatering: f64,
    weights: &Bsm2PerformanceWeights,
) -> f64 {
    q_internal * weights.pf_qintr
        + q_ras * weights.pf_qr
        + q_was * weights.pf_qw
        + q_primary_underflow * weights.pf_qpu
        + q_thickener_underflow * weights.pf_qtu
        + q_dewatering * weights.pf_qdo
}

/// Aeration energy [kWh/d]: `sum(S_O_sat * V * KLa) / 1.8e3`.
pub fn aeration_energy_kwh_d(kla_d_inv: &[f64], volumes_m3: &[f64], so_sat_mg_l: f64) -> f64 {
    kla_d_inv
        .iter()
        .zip(volumes_m3)
        .map(|(kla, v)| so_sat_mg_l * v * kla)
        .sum::<f64>()
        / 1800.0
}

/// Mixing energy [kWh/d]: 0.005 kWh/m3 for reactors with KLa < 20 d^-1 plus
/// aerobic-digester mixing. (BSM2 mixing energy is already a daily rate.)
pub fn mixing_energy_kwh_d(
    kla_d_inv: &[f64],
    volumes_m3: &[f64],
    adm_volume_m3: f64,
    me_ad_unit: f64,
) -> f64 {
    let asm = kla_d_inv
        .iter()
        .zip(volumes_m3)
        .map(|(kla, v)| if *kla < 20.0 { 0.005 * v } else { 0.0 })
        .sum::<f64>();
    asm + me_ad_unit * adm_volume_m3
}

/// Digester heating demand [kWh/d] for a sludge flow at `temp_c` heated to
/// `target_temp_c`. Uses the BSM2 water density/specific heat convention.
pub fn digester_heat_demand_kwh_d(
    flow_m3_d: f64,
    temp_c: f64,
    target_temp_c: f64,
    weights: &Bsm2PerformanceWeights,
) -> f64 {
    flow_m3_d * weights.rho_water_kg_m3 * weights.cp_water_kj_kg_k * (target_temp_c - temp_c)
        / 3600.0
}

/// Convert methane volumetric flow [m3/d at digester temperature and 1.013
/// bar] to kg CH4/d using the BSM2 gas-production convention.
pub fn methane_mass_kg_d(methane_m3_d: f64, temp_c: f64) -> f64 {
    let r = 0.08314462618; // L*bar/(mol*K)
    methane_m3_d * 1.0130 * 16.04 / (r * (273.15 + temp_c))
}

/// Effluent limit checks (strictly greater than limit, as in BSM2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Bsm2LimitViolations {
    pub total_cod: bool,
    pub total_n: bool,
    pub snh: bool,
    pub tss: bool,
    pub bod5: bool,
}

impl Bsm2LimitViolations {
    pub fn any(&self) -> bool {
        self.total_cod || self.total_n || self.snh || self.tss || self.bod5
    }
}

pub fn effluent_limit_violations(stream: &Bsm2Stream, params: &Asm1Params) -> Bsm2LimitViolations {
    let adv = advanced_quantities(stream, params);
    Bsm2LimitViolations {
        total_cod: adv.cod > BSM2_TOTAL_COD_MAX,
        total_n: adv.total_n > BSM2_TOTAL_N_MAX,
        snh: stream[SNH] > BSM2_SNH_MAX,
        tss: stream[TSS] > BSM2_TSS_MAX,
        bod5: adv.bod5 > BSM2_BOD5_MAX,
    }
}

/// Complete BSM2 steady-state evaluation summary.
#[derive(Debug, Clone, PartialEq)]
pub struct Bsm2Evaluation {
    pub advanced: Bsm2AdvancedQuantities,
    pub iqi: f64,
    pub eqi: f64,
    pub oci: f64,
    pub tss_production_kg_d: f64,
    pub added_carbon_kg_d: f64,
    pub heat_demand_kwh_d: f64,
    pub methane_kg_d: f64,
    pub violations: Bsm2LimitViolations,
}

/// Evaluate a full-plant BSM2 result with the default criteria. `influent` is
/// the raw BSM2 influent; `result.energy` carries the plant energy terms.
pub fn evaluate_bsm2_result(
    result: &crate::bsm2_plant::Bsm2FullPlantResult,
    influent: &Bsm2Stream,
    params: &Asm1Params,
    weights: &Bsm2PerformanceWeights,
) -> Bsm2Evaluation {
    let advanced = advanced_quantities(&result.effluent, params);
    let iqi = influent_quality_index(influent, params, weights);
    let eqi = effluent_quality_index(&result.effluent, None, None, params, weights);
    let tss_production_kg_d = result.energy.sludge_cake_kg_d;
    let heat_demand_kwh_d = digester_heat_demand_kwh_d(
        result.adm_feed[Q],
        result.adm_feed[TEMP],
        weights.digester_temp_c,
        weights,
    );
    let methane_kg_d = methane_mass_kg_d(result.energy.methane_m3_d, weights.digester_temp_c);
    let oci = operational_cost_index(
        result.energy.pumping_kwh_d,
        result.energy.aeration_kwh_d,
        result.energy.mixing_kwh_d,
        tss_production_kg_d,
        0.0,
        heat_demand_kwh_d,
        methane_kg_d,
    );
    let violations = effluent_limit_violations(&result.effluent, params);
    Bsm2Evaluation {
        advanced,
        iqi,
        eqi,
        oci,
        tss_production_kg_d,
        added_carbon_kg_d: 0.0,
        heat_demand_kwh_d,
        methane_kg_d,
        violations,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aquapilot_model::bsm2_units::{Q as BQ, TEMP as BTEMP};

    fn reference_stream() -> Bsm2Stream {
        [
            28.067, 59.0473, 94.3557, 356.8434, 50.8946, 0.0946, 0.6531, 0.0175, 0.1174, 34.9215,
            5.5457, 15.8132, 7.6965, 377.1311, 21086.0, 14.8581, 0.0, 0.0, 0.0, 0.0, 0.0,
        ]
    }

    #[test]
    fn advanced_quantities_match_bsm2_python_oracle() {
        let params = Asm1Params::bsm1_15c();
        let adv = advanced_quantities(&reference_stream(), &params);
        let expected = Bsm2AdvancedQuantities {
            kjeldahl_n: 66.06006400000001,
            total_n: 66.17746400000001,
            cod: 589.9557,
            bod5: 300.8204966,
            bod5e: 115.70019099999999,
            x_tss: 377.13105,
        };
        assert!((adv.kjeldahl_n - expected.kjeldahl_n).abs() < 1e-9);
        assert!((adv.total_n - expected.total_n).abs() < 1e-9);
        assert!((adv.cod - expected.cod).abs() < 1e-9);
        assert!((adv.bod5 - expected.bod5).abs() < 1e-8);
        assert!((adv.bod5e - expected.bod5e).abs() < 1e-8);
        assert!((adv.x_tss - expected.x_tss).abs() < 1e-8);
    }

    #[test]
    fn constant_influent_iqi_matches_bsm2_python_oracle() {
        let params = Asm1Params::bsm1_15c();
        let w = Bsm2PerformanceWeights::default();
        let stream = crate::bsm2_plant::bsm2_constant_influent();
        let iqi = influent_quality_index(&stream, &params, &w);
        assert!((iqi - 74746.12265816571).abs() < 1e-5, "iqi={iqi}");
    }

    #[test]
    fn iqi_and_eqi_match_bsm2_python_oracle() {
        let params = Asm1Params::bsm1_15c();
        let w = Bsm2PerformanceWeights::default();
        let stream = reference_stream();
        let iqi = influent_quality_index(&stream, &params, &w);
        let eqi = effluent_quality_index(&stream, None, None, &params, &w);
        assert!((iqi - 82843.4108711352).abs() < 1e-5, "iqi={iqi}");
        assert!((eqi - 75036.517343372).abs() < 1e-5, "eqi={eqi}");
    }

    #[test]
    fn oci_and_heat_demand_match_bsm2_python_oracle() {
        let w = Bsm2PerformanceWeights::default();
        let stream = reference_stream();
        let heat = digester_heat_demand_kwh_d(stream[BQ], stream[BTEMP], 35.0, &w);
        assert!((heat - 493845.7957867778).abs() < 0.01, "heat={heat}");
        let oci = operational_cost_index(388.17, 3341.3867, 240.0, 6574.87, 0.0, 30356.6, 550.0);
        // tss 3*6574.87 + ae + me + pe + max(0, he - 3850) - 3300
        let expected =
            3.0 * 6574.87 + 3341.3867 + 240.0 + 388.17 + (30356.6 - 3850.0) - 6.0 * 550.0;
        assert!((oci - expected).abs() < 1e-9);
    }

    #[test]
    fn pumping_and_energy_helpers_follow_bsm2_weights() {
        let w = Bsm2PerformanceWeights::default();
        let pumping = pumping_energy_kwh_d(
            crate::bsm2_plant::BSM2_Q_INTERNAL,
            crate::bsm2_plant::BSM2_QR,
            crate::bsm2_plant::BSM2_QW,
            100.0,
            100.0,
            100.0,
            &w,
        );
        let expected =
            61944.0 * 0.004 + 20648.361 * 0.008 + 300.0 * 0.05 + 100.0 * (0.075 + 0.060 + 0.004);
        assert!((pumping - expected).abs() < 1e-9);
        let ae = aeration_energy_kwh_d(
            &[0.0, 0.0, 120.0, 120.0, 60.0],
            &[1500.0, 1500.0, 3000.0, 3000.0, 3000.0],
            8.0,
        );
        // (120*3000 + 120*3000 + 60*3000)*8/1800 = 4000
        assert!((ae - 4000.0).abs() < 1e-9, "ae={ae}");
        let me = mixing_energy_kwh_d(
            &[0.0, 0.0, 120.0, 120.0, 60.0],
            &[1500.0, 1500.0, 3000.0, 3000.0, 3000.0],
            3400.0,
            0.005,
        );
        assert!(
            (me - (0.005 * 3000.0 + 0.005 * 3400.0)).abs() < 1e-9,
            "me={me}"
        );
    }

    #[test]
    fn methane_mass_conversion_and_violation_limits() {
        let kg = methane_mass_kg_d(1000.0, 35.0);
        assert!((kg - 634.19).abs() < 0.5, "kg={kg}");
        let params = Asm1Params::bsm1_15c();
        let stream = reference_stream();
        let v = effluent_limit_violations(&stream, &params);
        assert!(v.total_cod && v.total_n && v.snh && v.tss && v.bod5);
        let mut clean = stream;
        clean[SS] = 1.0;
        clean[aquapilot_model::bsm2_units::SI] = 1.0;
        clean[XS] = 1.0;
        clean[XI] = 1.0;
        clean[XBH] = 1.0;
        clean[XBA] = 1.0;
        clean[XP] = 1.0;
        clean[SNO] = 1.0;
        clean[SNH] = 1.0;
        clean[aquapilot_model::bsm2_units::SND] = 1.0;
        clean[XND] = 1.0;
        clean[TSS] = 1.0;
        assert!(!effluent_limit_violations(&clean, &params).any());
    }
}
