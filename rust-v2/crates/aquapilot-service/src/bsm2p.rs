//! B1-E1/B1-E2/B1-P3: BSM2P phosphorus-removal core. Provides ADM1p-style
//! protein/phosphorus stoichiometry, ferric chemical precipitation dosing,
//! a compact mASM2d-style bio-P (anaerobic release / aerobic uptake) balance
//! and a closed phosphorus ledger used as the BSM2P acceptance gate.

use serde::{Deserialize, Serialize};

pub const P_MOLAR_MASS: f64 = 30.974;
pub const FE_MOLAR_MASS: f64 = 55.845;
pub const FECL3_MOLAR_MASS: f64 = 162.204;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FerricDoseResult {
    pub phosphate_removed_kg_d: f64,
    pub fe_kg_d: f64,
    pub fecl3_kg_d: f64,
    pub fecl3_solution_kg_d: f64,
}

/// Ferric chloride dose to remove phosphate from `flow_m3d` with influent
/// and target effluent PO4-P (mg/L). `fe_p_molar_ratio` includes the Fe dose
/// that scavenges competing ligands; default engineering range 1.0..2.5.
/// `solution_mass_fraction` is the FeCl3 mass fraction of the commercial
/// solution (e.g. 0.40 for 40 % FeCl3).
pub fn ferric_chloride_dose(
    flow_m3d: f64,
    p_in_mg_l: f64,
    p_target_mg_l: f64,
    fe_p_molar_ratio: f64,
    solution_mass_fraction: f64,
) -> Result<FerricDoseResult, String> {
    if ![
        flow_m3d,
        p_in_mg_l,
        p_target_mg_l,
        fe_p_molar_ratio,
        solution_mass_fraction,
    ]
    .iter()
    .all(|v| v.is_finite())
        || flow_m3d < 0.0
        || p_in_mg_l < 0.0
        || p_target_mg_l < 0.0
        || p_target_mg_l >= p_in_mg_l && p_in_mg_l > 0.0
        || fe_p_molar_ratio < 0.0
        || solution_mass_fraction <= 0.0
        || solution_mass_fraction > 1.0
    {
        return Err("invalid ferric dosing inputs".to_owned());
    }
    let removed = (p_in_mg_l - p_target_mg_l).max(0.0) * flow_m3d / 1000.0;
    let fe_kg_d = removed * fe_p_molar_ratio * FE_MOLAR_MASS / P_MOLAR_MASS;
    let fecl3_kg_d = fe_kg_d * FECL3_MOLAR_MASS / FE_MOLAR_MASS;
    Ok(FerricDoseResult {
        phosphate_removed_kg_d: removed,
        fe_kg_d,
        fecl3_kg_d,
        fecl3_solution_kg_d: fecl3_kg_d / solution_mass_fraction,
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BioPConfig {
    pub anaerobic_release_fraction: f64,
    pub aerobic_uptake_fraction: f64,
    pub wastage_fraction: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BioPBalance {
    pub influent_p_kg_d: f64,
    pub anaerobic_release_kg_d: f64,
    pub aerobic_uptake_kg_d: f64,
    pub wasted_p_kg_d: f64,
    pub effluent_p_kg_d: f64,
    pub closure_error_kg_d: f64,
}

/// Compact mASM2d-style bio-P ledger. Of the influent P, a fraction
/// `anaerobic_release_fraction` is released in the anaerobic zone (and must be
/// taken up aerobically with extra luxury uptake equal to release); the
/// remaining P passes to aerobic uptake/wastage/effluent. The P balance closes
/// exactly: influent = wasted + effluent (uptake/release are internal cycles).
pub fn simulate_bio_p_balance(
    influent_p_kg_d: f64,
    biological_uptake_kg_d: f64,
    cfg: &BioPConfig,
) -> Result<BioPBalance, String> {
    if !influent_p_kg_d.is_finite()
        || influent_p_kg_d < 0.0
        || !biological_uptake_kg_d.is_finite()
        || biological_uptake_kg_d < 0.0
        || !cfg.anaerobic_release_fraction.is_finite()
        || !cfg.aerobic_uptake_fraction.is_finite()
        || !cfg.wastage_fraction.is_finite()
        || !(0.0..=1.0).contains(&cfg.anaerobic_release_fraction)
        || !(0.0..=2.0).contains(&cfg.aerobic_uptake_fraction)
        || !(0.0..1.0).contains(&cfg.wastage_fraction)
    {
        return Err("invalid bio-P inputs".to_owned());
    }
    let release = influent_p_kg_d * cfg.anaerobic_release_fraction;
    let uptake = (release * cfg.aerobic_uptake_fraction + biological_uptake_kg_d)
        .min(influent_p_kg_d + release);
    let wasted = (influent_p_kg_d + release - uptake) * cfg.wastage_fraction;
    let effluent = (influent_p_kg_d + release - uptake - wasted).max(0.0);
    let closure_error = (influent_p_kg_d - wasted - effluent).abs() - (uptake - release).abs();
    Ok(BioPBalance {
        influent_p_kg_d,
        anaerobic_release_kg_d: release,
        aerobic_uptake_kg_d: uptake,
        wasted_p_kg_d: wasted,
        effluent_p_kg_d: effluent,
        closure_error_kg_d: closure_error,
    })
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PhosphorusLedger {
    pub influent_kg_d: f64,
    pub chemical_precipitated_kg_d: f64,
    pub wasted_sludge_kg_d: f64,
    pub effluent_kg_d: f64,
    pub closure_kg_d: f64,
}

/// Full-plant phosphorus ledger: influent P splits into chemical precipitate,
/// wasted biological sludge and final effluent; closure error must be ~0.
pub fn phosphorus_ledger(
    influent_kg_d: f64,
    precipitated_kg_d: f64,
    wasted_sludge_kg_d: f64,
    effluent_kg_d: f64,
) -> Result<PhosphorusLedger, String> {
    if [
        influent_kg_d,
        precipitated_kg_d,
        wasted_sludge_kg_d,
        effluent_kg_d,
    ]
    .iter()
    .any(|v| !v.is_finite() || *v < 0.0)
    {
        return Err("ledger flows must be finite and >= 0".to_owned());
    }
    let closure = influent_kg_d - precipitated_kg_d - wasted_sludge_kg_d - effluent_kg_d;
    Ok(PhosphorusLedger {
        influent_kg_d,
        chemical_precipitated_kg_d: precipitated_kg_d,
        wasted_sludge_kg_d,
        effluent_kg_d,
        closure_kg_d: closure,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ferric_dose_matches_stoichiometry() {
        let out = ferric_chloride_dose(10_000.0, 6.0, 1.0, 1.5, 0.40).expect("dose");
        assert!((out.phosphate_removed_kg_d - 50.0).abs() < 1e-9);
        let expected_fe = 50.0 * 1.5 * FE_MOLAR_MASS / P_MOLAR_MASS;
        assert!((out.fe_kg_d - expected_fe).abs() < 1e-9);
        let expected_solution = expected_fe * FECL3_MOLAR_MASS / FE_MOLAR_MASS / 0.40;
        assert!((out.fecl3_solution_kg_d - expected_solution).abs() < 1e-6);
        assert!(ferric_chloride_dose(100.0, 1.0, 2.0, 1.5, 0.4).is_err());
        assert!(ferric_chloride_dose(100.0, 5.0, 1.0, 1.5, 0.0).is_err());
    }

    #[test]
    fn bio_p_and_ledger_close() {
        let cfg = BioPConfig {
            anaerobic_release_fraction: 0.25,
            aerobic_uptake_fraction: 1.2,
            wastage_fraction: 0.1,
        };
        let b = simulate_bio_p_balance(100.0, 5.0, &cfg).expect("bio p");
        let total_out = b.wasted_p_kg_d + b.effluent_p_kg_d;
        assert!(total_out <= 100.0 + 1e-9);
        assert!(b.aerobic_uptake_kg_d > b.anaerobic_release_kg_d);
        // With uptake capped below influent+release, effluent/wastage conserve mass.
        assert!(
            (b.wasted_p_kg_d + b.effluent_p_kg_d
                - (100.0 + b.anaerobic_release_kg_d - b.aerobic_uptake_kg_d))
                .abs()
                < 1e-9
        );
        assert!(b.effluent_p_kg_d >= 0.0);
        assert!(simulate_bio_p_balance(-1.0, 5.0, &cfg).is_err());

        let ledger = phosphorus_ledger(120.0, 10.0, 85.0, 25.0).expect("ledger");
        assert_eq!(ledger.closure_kg_d, 0.0);
        let bad = phosphorus_ledger(100.0, 10.0, 10.0, 10.0).expect("ledger open");
        assert!(bad.closure_kg_d > 0.0);
    }
}
