//! WaterTAP `electroNP_ZO` zero-order electrochemical nutrient removal unit:
//! phosphorus/nitrogen removal fractions, electricity and MgCl2 demand, and
//! WaterTAPCosting capital/operating cost conventions (USD_2020).
//!
//! Compatible with the public WaterTAP BSM2 electroNP flowsheet defaults:
//! P removal 0.98, N removal 0.3, 0.044 kWh/kg P, 0.388 kg MgCl2/kg P,
//! MgCl2 0.0786 USD/kg, phosphorus salt product credit 0.07 USD/kg,
//! reactor sizing 1000 USD/m3 at HRT 1.3333 h and TIC 2.0.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElectroNpParams {
    pub p_removal_fraction: f64,
    pub n_removal_fraction: f64,
    pub water_treated_fraction: f64,
    pub energy_kwh_per_kg_p: f64,
    pub mgcl2_kg_per_kg_p: f64,
    pub mgcl2_cost_usd_per_kg: f64,
    pub p_product_value_usd_per_kg: f64,
    /// ElectroNP reactor sizing cost USD/m3 (WaterTAP electroNP cost block).
    pub sizing_cost_usd_per_m3: f64,
    pub hrt_h: f64,
    pub tic: f64,
    pub electricity_cost_usd_per_kwh: f64,
    pub utilization_factor: f64,
    pub maintenance_factor: f64,
}

impl Default for ElectroNpParams {
    fn default() -> Self {
        Self {
            p_removal_fraction: 0.98,
            n_removal_fraction: 0.30,
            water_treated_fraction: 0.99,
            energy_kwh_per_kg_p: 0.044,
            mgcl2_kg_per_kg_p: 0.388,
            mgcl2_cost_usd_per_kg: 0.0786,
            p_product_value_usd_per_kg: 0.07,
            sizing_cost_usd_per_m3: 1000.0,
            hrt_h: 1.3333,
            tic: 2.0,
            electricity_cost_usd_per_kwh: 0.07,
            utilization_factor: 0.9,
            maintenance_factor: 0.03,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElectroNpInput {
    pub flow_m3_d: f64,
    pub p_in_mg_l: f64,
    pub n_in_mg_l: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct ElectroNpResult {
    pub treated_flow_m3_d: f64,
    pub byproduct_flow_m3_d: f64,
    pub p_in_kg_d: f64,
    pub p_recovered_kg_d: f64,
    pub p_treated_kg_d: f64,
    pub p_treated_mg_l: f64,
    pub n_recovered_kg_d: f64,
    pub n_treated_mg_l: f64,
    pub mgcl2_kg_d: f64,
    pub electricity_kwh_d: f64,
    pub electricity_kw: f64,
    pub capital_cost_usd: f64,
    pub electricity_cost_usd_yr: f64,
    pub mgcl2_cost_usd_yr: f64,
    pub maintenance_cost_usd_yr: f64,
    pub product_credit_usd_yr: f64,
    pub net_operating_cost_usd_yr: f64,
    pub total_annualized_cost_usd_yr: f64,
}

/// Evaluate the electroNP zero-order unit and its WaterTAP-costed
/// capital/operating costs. All flows/concentrations are daily basis;
/// `p_in_mg_l`/`n_in_mg_l` are soluble PO4-P / NH4-N in mg/L.
pub fn evaluate_electro_np(input: &ElectroNpInput, params: &ElectroNpParams) -> ElectroNpResult {
    let flow = input.flow_m3_d.max(0.0);
    let q_tr = flow * params.water_treated_fraction.clamp(0.0, 1.0);
    let q_bp = flow - q_tr;
    let p_in_kg_d = flow * input.p_in_mg_l.max(0.0) / 1000.0;
    let n_in_kg_d = flow * input.n_in_mg_l.max(0.0) / 1000.0;
    let p_rem = params.p_removal_fraction.clamp(0.0, 1.0);
    let n_rem = params.n_removal_fraction.clamp(0.0, 1.0);
    let p_recovered_kg_d = p_in_kg_d * p_rem;
    let p_treated_kg_d = p_in_kg_d - p_recovered_kg_d;
    let n_recovered_kg_d = n_in_kg_d * n_rem;
    let n_treated_kg_d = n_in_kg_d - n_recovered_kg_d;
    let p_treated_mg_l = if q_tr > 1.0e-12 {
        p_treated_kg_d / q_tr * 1000.0
    } else {
        0.0
    };
    let n_treated_mg_l = if q_tr > 1.0e-12 {
        n_treated_kg_d / q_tr * 1000.0
    } else {
        0.0
    };
    let mgcl2_kg_d = p_recovered_kg_d * params.mgcl2_kg_per_kg_p;
    let electricity_kwh_d = p_recovered_kg_d * params.energy_kwh_per_kg_p;
    let electricity_kw = electricity_kwh_d / 24.0;
    let flow_m3_h = flow / 24.0;
    let capital_cost_usd = params.tic * params.hrt_h * flow_m3_h * params.sizing_cost_usd_per_m3;
    let annual_factor = 365.0 * params.utilization_factor;
    let electricity_cost_usd_yr =
        electricity_kwh_d * annual_factor * params.electricity_cost_usd_per_kwh;
    let mgcl2_cost_usd_yr = mgcl2_kg_d * annual_factor * params.mgcl2_cost_usd_per_kg;
    let maintenance_cost_usd_yr = params.maintenance_factor * capital_cost_usd;
    let product_credit_usd_yr =
        p_recovered_kg_d * annual_factor * params.p_product_value_usd_per_kg;
    let net_operating_cost_usd_yr =
        electricity_cost_usd_yr + mgcl2_cost_usd_yr + maintenance_cost_usd_yr
            - product_credit_usd_yr;
    // TIC=2 implies a 10%/yr capital recovery factor by WaterTAP convention.
    let total_annualized_cost_usd_yr = capital_cost_usd * 0.1 + net_operating_cost_usd_yr;
    ElectroNpResult {
        treated_flow_m3_d: q_tr,
        byproduct_flow_m3_d: q_bp,
        p_in_kg_d,
        p_recovered_kg_d,
        p_treated_kg_d,
        p_treated_mg_l,
        n_recovered_kg_d,
        n_treated_mg_l,
        mgcl2_kg_d,
        electricity_kwh_d,
        electricity_kw,
        capital_cost_usd,
        electricity_cost_usd_yr,
        mgcl2_cost_usd_yr,
        maintenance_cost_usd_yr,
        product_credit_usd_yr,
        net_operating_cost_usd_yr,
        total_annualized_cost_usd_yr,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn watertap_bsm2_electropnp_reference_case() {
        // Reconstructed feed that reproduces WaterTAP's public BSM2 electroNP
        // test outputs: treated flow 0.002679481 m3/s and PO4 0.1386836 mg/L.
        let treated_flow_s = 0.002679481;
        let treated_flow_d = treated_flow_s * 86400.0;
        let feed_flow = treated_flow_d / 0.99;
        let p_in = 0.1386836 * 0.99 / 0.02;
        let r = evaluate_electro_np(
            &ElectroNpInput {
                flow_m3_d: feed_flow,
                p_in_mg_l: p_in,
                n_in_mg_l: 25.0,
            },
            &ElectroNpParams::default(),
        );
        assert!((r.treated_flow_m3_d - treated_flow_d).abs() < 1e-6);
        assert!(
            (r.p_treated_mg_l - 0.1386836).abs() < 1e-7,
            "{}",
            r.p_treated_mg_l
        );
        assert!((r.p_recovered_kg_d - 1.57320606148).abs() < 1e-6);
        assert!((r.mgcl2_kg_d - 0.61040395185).abs() < 1e-6);
        assert!((r.electricity_kwh_d - 0.0692210667).abs() < 1e-8);
        assert!((r.capital_cost_usd - 25982.19649).abs() < 1e-2);
        assert!(
            r.net_operating_cost_usd_yr
                < r.electricity_cost_usd_yr + r.mgcl2_cost_usd_yr + r.maintenance_cost_usd_yr
        );
    }

    #[test]
    fn zero_flow_is_finite_and_mass_balance_closes() {
        let r = evaluate_electro_np(
            &ElectroNpInput {
                flow_m3_d: 0.0,
                p_in_mg_l: 10.0,
                n_in_mg_l: 20.0,
            },
            &ElectroNpParams::default(),
        );
        assert_eq!(r.treated_flow_m3_d, 0.0);
        assert_eq!(r.p_treated_mg_l, 0.0);
        assert!(r.capital_cost_usd.is_finite());
        let input = ElectroNpInput {
            flow_m3_d: 1000.0,
            p_in_mg_l: 10.0,
            n_in_mg_l: 20.0,
        };
        let r = evaluate_electro_np(&input, &ElectroNpParams::default());
        assert!((r.p_recovered_kg_d + r.p_treated_kg_d - r.p_in_kg_d).abs() < 1e-12);
        assert!((r.treated_flow_m3_d + r.byproduct_flow_m3_d - input.flow_m3_d).abs() < 1e-12);
        assert!((r.n_recovered_kg_d / r.p_in_kg_d - 0.3 * 20.0 / 10.0).abs() < 1e-12);
    }

    #[test]
    fn removal_fractions_bound_inputs() {
        let params = ElectroNpParams {
            p_removal_fraction: 1.5,
            n_removal_fraction: -1.0,
            ..ElectroNpParams::default()
        };
        let r = evaluate_electro_np(
            &ElectroNpInput {
                flow_m3_d: 10.0,
                p_in_mg_l: 10.0,
                n_in_mg_l: 10.0,
            },
            &params,
        );
        assert_eq!(r.p_treated_kg_d, 0.0);
        assert_eq!(r.n_recovered_kg_d, 0.0);
    }
}
