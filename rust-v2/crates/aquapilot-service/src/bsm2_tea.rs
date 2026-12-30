//! BSM2 techno-economic assessment (TEA), following the capital-cost
//! correlations used by WaterTAP's BSM2 flowsheet (CSTR/aeration tank,
//! primary clarifier, circular secondary clarifier, gravity thickener,
//! centrifuge dewatering, anaerobic digester) and WaterTAPCosting's
//! TIC / maintenance / electricity / annualization conventions.
//!
//! Currency basis is USD 2020. WaterTAP converts each correlation's native
//! currency year through the CE/CPI index; this module applies the same
//! annual CPI-U ratios explicitly so the calculation is deterministic and
//! auditable without pulling a Python/Pyomo runtime into the product.

use crate::bsm2_plant::Bsm2FullPlantResult;
use aquapilot_model::bsm2_units::Q;

const CPI_2020: f64 = 258.811;
const CPI_1990: f64 = 130.700;
const CPI_2007: f64 = 207.342;
const CPI_2011: f64 = 224.939;
const CPI_2012: f64 = 229.594;
const CPI_2021: f64 = 270.970;

const M3_TO_GAL: f64 = 264.172052;
const M2_TO_FT2: f64 = 10.7639104;
const M_TO_FT: f64 = 3.28084;

/// WaterTAPCosting defaults used by the BSM2 flowsheet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bsm2TeaParams {
    pub tic: f64,
    pub total_investment_factor: f64,
    pub maintenance_labor_chemical_factor: f64,
    pub utilization_factor: f64,
    pub electricity_cost_usd_per_kwh: f64,
    pub plant_lifetime_years: f64,
    pub wacc: f64,
}

impl Default for Bsm2TeaParams {
    fn default() -> Self {
        Self {
            tic: 2.0,
            total_investment_factor: 1.0,
            maintenance_labor_chemical_factor: 0.03,
            utilization_factor: 0.9,
            electricity_cost_usd_per_kwh: 0.07,
            plant_lifetime_years: 30.0,
            wacc: 0.09307339771758532,
        }
    }
}

impl Bsm2TeaParams {
    pub fn capital_recovery_factor(&self) -> f64 {
        let n = self.plant_lifetime_years.max(1.0);
        self.wacc / (1.0 - (1.0 + self.wacc).powf(-n))
    }
}

/// Sizing and operating inputs for a BSM2 TEA calculation.
#[derive(Debug, Clone, PartialEq)]
pub struct Bsm2TeaInputs {
    pub flow_m3_d: f64,
    pub reactor_volumes_m3: Vec<f64>,
    pub secondary_clarifier_area_m2: f64,
    pub thickener_diameter_m: f64,
    pub dewatering_feed_m3_d: f64,
    pub digester_feed_m3_d: f64,
    pub electricity_kwh_d: f64,
    pub sludge_cake_kg_d: f64,
}

impl Bsm2TeaInputs {
    /// Extract default BSM2 geometry/operating values from a full-plant result.
    /// Reactor volumes are the public BSM2 1500/1500/3000/3000/3000 m3 train,
    /// the secondary clarifier area is 1500 m2 and thickener diameter 10 m
    /// (same fixed sizing used by WaterTAP's BSM2 flowsheet).
    pub fn from_result(result: &Bsm2FullPlantResult) -> Self {
        Self {
            flow_m3_d: result.effluent[Q],
            reactor_volumes_m3: vec![1500.0, 1500.0, 3000.0, 3000.0, 3000.0],
            secondary_clarifier_area_m2: 1500.0,
            thickener_diameter_m: 10.0,
            dewatering_feed_m3_d: result.adm_effluent[Q].max(1.0),
            digester_feed_m3_d: result.adm_feed[Q].max(1.0),
            electricity_kwh_d: result.energy.total_kwh_d,
            sludge_cake_kg_d: result.energy.sludge_cake_kg_d,
        }
    }
}

/// Capital cost breakdown (USD 2020).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Bsm2CapitalCosts {
    pub reactors_usd: f64,
    pub primary_clarifier_usd: f64,
    pub secondary_clarifier_usd: f64,
    pub thickener_usd: f64,
    pub dewatering_usd: f64,
    pub anaerobic_digester_usd: f64,
    pub aggregate_capital_cost_usd: f64,
    pub total_capital_cost_usd: f64,
}

/// Operating and annualized cost summary (USD 2020).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Bsm2OperatingCosts {
    pub electricity_kwh_year: f64,
    pub electricity_cost_usd_year: f64,
    pub maintenance_labor_chemical_usd_year: f64,
    pub total_operating_cost_usd_year: f64,
    pub capital_recovery_factor: f64,
    pub annualized_capital_cost_usd_year: f64,
    pub total_annualized_cost_usd_year: f64,
    pub lcow_usd_per_m3: f64,
    pub specific_energy_kwh_per_m3: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Bsm2TeaResult {
    pub capital: Bsm2CapitalCosts,
    pub operating: Bsm2OperatingCosts,
    pub sludge_cake_kg_d: f64,
}

/// CSTR/aeration-tank capital cost: `TIC * 1246.1 * V^0.71` (USD_1990).
pub fn cstr_capital_cost_usd(volume_m3: f64, tic: f64) -> f64 {
    let v = volume_m3.max(0.0);
    tic * (1246.1 * v.powf(0.71)) * (CPI_2020 / CPI_1990)
}

/// Primary clarifier: `TIC * (120000/2776*12463) * (flow/(1e6 gpd))^0.7`
/// (USD_2021; Byun & Maravelias / WaterTAP `cost_primary_clarifier`).
pub fn primary_clarifier_capital_cost_usd(flow_m3_d: f64, tic: f64) -> f64 {
    let gpd = flow_m3_d.max(0.0) * M3_TO_GAL;
    tic * (120000.0 / 2776.0 * 12463.0) * (gpd / 1.0e6).max(0.0).powf(0.7) * (CPI_2020 / CPI_2021)
}

/// Circular secondary clarifier: `TIC * (-6e-4*A^2 + 98.952*A + 191806)`
/// with area in ft^2 (USD_2011; WaterTAP `cost_circular_clarifier`).
pub fn circular_clarifier_capital_cost_usd(area_m2: f64, tic: f64) -> f64 {
    let a = area_m2.max(0.0) * M2_TO_FT2;
    tic * (-6.0e-4 * a * a + 98.952 * a + 191806.0) * (CPI_2020 / CPI_2011)
}

/// Gravity sludge thickener: `TIC * (4729.8*D_ft + 37068)` (USD_2007;
/// WaterTAP `cost_thickener`).
pub fn thickener_capital_cost_usd(diameter_m: f64, tic: f64) -> f64 {
    let d_ft = diameter_m.max(0.0) * M_TO_FT;
    tic * (4729.8 * d_ft + 37068.0) * (CPI_2020 / CPI_2007)
}

/// Centrifuge dewatering: `TIC * (328.03*Q_gph + 751295)` (USD_2007;
/// WaterTAP `cost_centrifuge`).
pub fn centrifuge_capital_cost_usd(feed_m3_d: f64, tic: f64) -> f64 {
    let gph = feed_m3_d.max(0.0) * M3_TO_GAL / 24.0;
    tic * (328.03 * gph + 751295.0) * (CPI_2020 / CPI_2007)
}

/// Anaerobic digester: `TIC * 19.3552312e6 * (Q_m3h / 911.054)^0.6`
/// (USD_2012; WaterTAP `cost_anaerobic_digester`).
pub fn anaerobic_digester_capital_cost_usd(feed_m3_d: f64, tic: f64) -> f64 {
    let m3_h = feed_m3_d.max(0.0) / 24.0;
    tic * 19.3552312e6 * (m3_h / 911.054).max(0.0).powf(0.6) * (CPI_2020 / CPI_2012)
}

/// Evaluate BSM2 TEA using WaterTAP-correlated capital costs and
/// WaterTAPCosting operating-cost conventions.
pub fn evaluate_bsm2_tea(inputs: &Bsm2TeaInputs, params: &Bsm2TeaParams) -> Bsm2TeaResult {
    let reactors_usd: f64 = inputs
        .reactor_volumes_m3
        .iter()
        .map(|v| cstr_capital_cost_usd(*v, params.tic))
        .sum();
    let primary_clarifier_usd = primary_clarifier_capital_cost_usd(inputs.flow_m3_d, params.tic);
    let secondary_clarifier_usd =
        circular_clarifier_capital_cost_usd(inputs.secondary_clarifier_area_m2, params.tic);
    let thickener_usd = thickener_capital_cost_usd(inputs.thickener_diameter_m, params.tic);
    let dewatering_usd = centrifuge_capital_cost_usd(inputs.dewatering_feed_m3_d, params.tic);
    let anaerobic_digester_usd =
        anaerobic_digester_capital_cost_usd(inputs.digester_feed_m3_d, params.tic);
    let aggregate_capital_cost_usd = reactors_usd
        + primary_clarifier_usd
        + secondary_clarifier_usd
        + thickener_usd
        + dewatering_usd
        + anaerobic_digester_usd;
    let total_capital_cost_usd = aggregate_capital_cost_usd * params.total_investment_factor;

    let electricity_kwh_year = inputs.electricity_kwh_d * 365.0 * params.utilization_factor;
    let electricity_cost_usd_year = electricity_kwh_year * params.electricity_cost_usd_per_kwh;
    let maintenance_labor_chemical_usd_year =
        params.maintenance_labor_chemical_factor * aggregate_capital_cost_usd;
    let total_operating_cost_usd_year =
        electricity_cost_usd_year + maintenance_labor_chemical_usd_year;
    let capital_recovery_factor = params.capital_recovery_factor();
    let annualized_capital_cost_usd_year = total_capital_cost_usd * capital_recovery_factor;
    let total_annualized_cost_usd_year =
        annualized_capital_cost_usd_year + total_operating_cost_usd_year;
    let water_m3_year = inputs.flow_m3_d.max(1.0e-12) * 365.0 * params.utilization_factor;
    let lcow_usd_per_m3 = total_annualized_cost_usd_year / water_m3_year;
    let specific_energy_kwh_per_m3 = electricity_kwh_year / water_m3_year;
    Bsm2TeaResult {
        capital: Bsm2CapitalCosts {
            reactors_usd,
            primary_clarifier_usd,
            secondary_clarifier_usd,
            thickener_usd,
            dewatering_usd,
            anaerobic_digester_usd,
            aggregate_capital_cost_usd,
            total_capital_cost_usd,
        },
        operating: Bsm2OperatingCosts {
            electricity_kwh_year,
            electricity_cost_usd_year,
            maintenance_labor_chemical_usd_year,
            total_operating_cost_usd_year,
            capital_recovery_factor,
            annualized_capital_cost_usd_year,
            total_annualized_cost_usd_year,
            lcow_usd_per_m3,
            specific_energy_kwh_per_m3,
        },
        sludge_cake_kg_d: inputs.sludge_cake_kg_d,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture_inputs() -> Bsm2TeaInputs {
        Bsm2TeaInputs {
            flow_m3_d: 20648.361,
            reactor_volumes_m3: vec![1500.0, 1500.0, 3000.0, 3000.0, 3000.0],
            secondary_clarifier_area_m2: 1500.0,
            thickener_diameter_m: 10.0,
            dewatering_feed_m3_d: 2000.0,
            digester_feed_m3_d: 1000.0,
            electricity_kwh_d: 4472.849339,
            sludge_cake_kg_d: 2362.44,
        }
    }

    #[test]
    fn capital_correlations_match_watertap_formula_oracle() {
        let p = Bsm2TeaParams::default();
        let i = fixture_inputs();
        let r = evaluate_bsm2_tea(&i, &p).capital;
        // Independent Python/evaluated WaterTAP formula oracle (USD_2020).
        assert!(
            (r.reactors_usd - 6_132_396.281961247).abs() < 1e-3,
            "{}",
            r.reactors_usd
        );
        assert!(
            (r.primary_clarifier_usd - 3_374_555.7882620427).abs() < 1e-3,
            "{}",
            r.primary_clarifier_usd
        );
        assert!(
            (r.secondary_clarifier_usd - 3_757_938.4060758).abs() < 1e-3,
            "{}",
            r.secondary_clarifier_usd
        );
        assert!(
            (r.thickener_usd - 479_933.29644442047).abs() < 1e-3,
            "{}",
            r.thickener_usd
        );
        assert!(
            (r.dewatering_usd - 19_903_460.34537537).abs() < 1e-3,
            "{}",
            r.dewatering_usd
        );
        assert!(
            (r.anaerobic_digester_usd - 6_854_840.261106542).abs() < 1e-3,
            "{}",
            r.anaerobic_digester_usd
        );
        assert!((r.aggregate_capital_cost_usd - 40_503_124.379225425).abs() < 1e-3);
        assert!((r.total_capital_cost_usd - 40_503_124.379225425).abs() < 1e-3);
    }

    #[test]
    fn operating_and_levelized_cost_match_watertap_conventions() {
        let p = Bsm2TeaParams::default();
        let r = evaluate_bsm2_tea(&fixture_inputs(), &p);
        let o = r.operating;
        assert!(
            (o.electricity_kwh_year - 1_469_331.0078615).abs() < 1e-3,
            "{}",
            o.electricity_kwh_year
        );
        assert!((o.electricity_cost_usd_year - 102_853.17055030502).abs() < 1e-3);
        assert!((o.maintenance_labor_chemical_usd_year - 1_215_093.7313767627).abs() < 1e-3);
        assert!((o.total_operating_cost_usd_year - 1_317_946.9019270677).abs() < 1e-3);
        assert!((o.capital_recovery_factor - 0.1).abs() < 1e-9);
        assert!((o.annualized_capital_cost_usd_year - 4_050_312.437922542).abs() < 1e-2);
        assert!((o.total_annualized_cost_usd_year - 5_368_259.339849611).abs() < 1e-2);
        assert!((o.lcow_usd_per_m3 - 0.7914300389375759).abs() < 1e-6);
        assert!((o.specific_energy_kwh_per_m3 - 0.21662006679367918).abs() < 1e-9);
    }

    #[test]
    fn zero_flow_is_finite_and_non_negative() {
        let p = Bsm2TeaParams::default();
        let i = Bsm2TeaInputs {
            flow_m3_d: 0.0,
            reactor_volumes_m3: vec![0.0; 5],
            secondary_clarifier_area_m2: 0.0,
            thickener_diameter_m: 0.0,
            dewatering_feed_m3_d: 0.0,
            digester_feed_m3_d: 0.0,
            electricity_kwh_d: 0.0,
            sludge_cake_kg_d: 0.0,
        };
        let r = evaluate_bsm2_tea(&i, &p);
        assert!(r.capital.total_capital_cost_usd.is_finite());
        assert!(r.capital.total_capital_cost_usd >= 0.0);
        assert!(r.operating.total_operating_cost_usd_year.is_finite());
        assert!(r.operating.lcow_usd_per_m3.is_finite());
    }

    #[test]
    fn result_inputs_use_actual_plant_flows_and_energy() {
        let result = crate::bsm2_plant::Bsm2FullPlantResult {
            effluent: [0.0; 21],
            primary_overflow: [0.0; 21],
            primary_underflow: [0.0; 21],
            thickener_underflow: [0.0; 21],
            thickener_overflow: [0.0; 21],
            adm_feed: [0.0; 21],
            adm_effluent: [0.0; 21],
            dewatering_cake: [0.0; 21],
            dewatering_reject: [0.0; 21],
            storage_overflow: [0.0; 21],
            external_recycle: [0.0; 21],
            flows: crate::bsm2_plant::Bsm2Flows::default(),
            energy: crate::bsm2_plant::Bsm2Energy {
                aeration_kwh_d: 1.0,
                pumping_kwh_d: 2.0,
                mixing_kwh_d: 3.0,
                total_kwh_d: 6.0,
                sludge_cake_kg_d: 100.0,
                methane_m3_d: 500.0,
            },
            digester_ph: 7.0,
            digester_biogas_m3_d: 800.0,
            digester_methane_m3_d: 500.0,
            digester_methane_fraction: 0.625,
            final_effluent_composition: [0.0; 13],
            final_effluent_tss: 0.0,
            final_effluent_q_m3_d: 20648.361,
            controller_do4_mg_l: None,
            controller_kla4_d_inv: None,
            outer_iterations: 1,
        };
        let inputs = Bsm2TeaInputs::from_result(&result);
        assert_eq!(inputs.electricity_kwh_d, 6.0);
        assert_eq!(inputs.sludge_cake_kg_d, 100.0);
        assert_eq!(inputs.reactor_volumes_m3.len(), 5);
    }
}
