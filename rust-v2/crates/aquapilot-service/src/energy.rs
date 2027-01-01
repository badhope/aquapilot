//! B1-P2: energy management primitives for BSM2 plants — CHP dispatch from
//! biogas, biogas storage balance, compressor and aeration blower power, and
//! deterministic aeration option selection that never relaxes oxygen demand.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChpSpec {
    pub electrical_efficiency: f64,
    pub thermal_efficiency: f64,
    pub rated_electric_kw: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ChpOutput {
    pub fuel_mw: f64,
    pub electric_kw: f64,
    pub heat_kw: f64,
    pub biogas_used_m3h: f64,
    pub biogas_curtailed_m3h: f64,
}

/// Dispatch biogas to a CHP. `biogas_m3h` is biogas flow (any methane
/// fraction), `methane_fraction` in [0,1], methane LHV 35.8 MJ/Nm3.
/// Electricity output is capped at rated capacity; unused gas is curtailed.
pub fn chp_dispatch(
    biogas_m3h: f64,
    methane_fraction: f64,
    spec: &ChpSpec,
) -> Result<ChpOutput, String> {
    if !biogas_m3h.is_finite() || biogas_m3h < 0.0 {
        return Err("biogas flow must be finite and >= 0".to_owned());
    }
    if !methane_fraction.is_finite() || !(0.0..=1.0).contains(&methane_fraction) {
        return Err("methane fraction must be within [0, 1]".to_owned());
    }
    if !spec.electrical_efficiency.is_finite()
        || !spec.thermal_efficiency.is_finite()
        || spec.electrical_efficiency <= 0.0
        || spec.thermal_efficiency < 0.0
        || spec.electrical_efficiency + spec.thermal_efficiency > 1.05
    {
        return Err("invalid CHP efficiencies".to_owned());
    }
    if !spec.rated_electric_kw.is_finite() || spec.rated_electric_kw <= 0.0 {
        return Err("rated electric power must be > 0".to_owned());
    }
    let fuel_mw = biogas_m3h * methane_fraction * 35.8 / 3600.0; // MJ/h -> MW
    let raw_electric_kw = fuel_mw * 1000.0 * spec.electrical_efficiency;
    let electric_kw = raw_electric_kw.min(spec.rated_electric_kw);
    let used_fraction = if raw_electric_kw > 0.0 {
        electric_kw / raw_electric_kw
    } else {
        0.0
    };
    let biogas_used = biogas_m3h * used_fraction;
    let heat_kw = fuel_mw * 1000.0 * used_fraction * spec.thermal_efficiency;
    Ok(ChpOutput {
        fuel_mw: fuel_mw * used_fraction,
        electric_kw,
        heat_kw,
        biogas_used_m3h: biogas_used,
        biogas_curtailed_m3h: (biogas_m3h - biogas_used).max(0.0),
    })
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StorageStep {
    pub level_m3: f64,
    pub stored_m3: f64,
    pub supplied_m3: f64,
    pub flared_m3: f64,
    pub shortfall_m3: f64,
}

/// One time step of a biogas holder. Inflow fills the storage first; demand is
/// met from storage + direct inflow; excess is flared, unmet demand reported.
pub fn biogas_storage_step(
    level_m3: f64,
    capacity_m3: f64,
    inflow_m3h: f64,
    demand_m3h: f64,
    dt_h: f64,
) -> Result<StorageStep, String> {
    if ![level_m3, capacity_m3, inflow_m3h, demand_m3h, dt_h]
        .iter()
        .all(|v| v.is_finite())
        || capacity_m3 <= 0.0
        || dt_h <= 0.0
        || level_m3 < 0.0
        || level_m3 > capacity_m3 + 1e-9
        || inflow_m3h < 0.0
        || demand_m3h < 0.0
    {
        return Err("invalid biogas storage inputs".to_owned());
    }
    let available = level_m3 + inflow_m3h * dt_h;
    let wanted = demand_m3h * dt_h;
    let supplied = wanted.min(available);
    let after = available - supplied;
    let level = after.min(capacity_m3);
    Ok(StorageStep {
        level_m3: level,
        stored_m3: level - level_m3,
        supplied_m3: supplied,
        flared_m3: (after - level).max(0.0),
        shortfall_m3: (wanted - supplied).max(0.0),
    })
}

/// Polytropic compressor shaft power for a volumetric flow (m3/h at inlet).
pub fn compressor_power_kw(
    flow_m3h: f64,
    inlet_kpa: f64,
    outlet_kpa: f64,
    efficiency: f64,
) -> Result<f64, String> {
    if !flow_m3h.is_finite()
        || flow_m3h < 0.0
        || !inlet_kpa.is_finite()
        || !outlet_kpa.is_finite()
        || inlet_kpa <= 0.0
        || outlet_kpa < inlet_kpa
        || !efficiency.is_finite()
        || efficiency <= 0.0
        || efficiency > 1.0
    {
        return Err("invalid compressor inputs".to_owned());
    }
    if outlet_kpa == inlet_kpa || flow_m3h == 0.0 {
        return Ok(0.0);
    }
    let q = flow_m3h / 3600.0;
    let ratio = outlet_kpa / inlet_kpa;
    let k = 1.4_f64;
    let work_kj_per_m3 = k / (k - 1.0) * inlet_kpa * (ratio.powf((k - 1.0) / k) - 1.0);
    Ok(q * work_kj_per_m3 / efficiency)
}

/// Blower power from air flow and delta pressure (ideal gas, 100 kPa ambient).
pub fn blower_power_kw(air_m3h: f64, delta_kpa: f64, efficiency: f64) -> Result<f64, String> {
    if !air_m3h.is_finite()
        || air_m3h < 0.0
        || !delta_kpa.is_finite()
        || delta_kpa < 0.0
        || !efficiency.is_finite()
        || efficiency <= 0.0
        || efficiency > 1.0
    {
        return Err("invalid blower inputs".to_owned());
    }
    Ok(air_m3h / 3600.0 * delta_kpa / efficiency)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AerationOption {
    pub name: String,
    pub sote: f64,
    pub delta_kpa: f64,
    pub efficiency: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AerationChoice {
    pub name: String,
    pub air_m3h: f64,
    pub power_kw: f64,
}

/// Choose the lowest-power diffuser option that meets the required oxygen
/// transfer (`o2_kg_h`) without relaxing demand. Air density 1.204 kg/m3 at
/// 20 C, oxygen mass fraction 0.232.
pub fn select_aeration_option(
    o2_kg_h: f64,
    options: &[AerationOption],
) -> Result<AerationChoice, String> {
    if !o2_kg_h.is_finite() || o2_kg_h < 0.0 {
        return Err("oxygen demand must be finite and >= 0".to_owned());
    }
    if options.is_empty() {
        return Err("at least one aeration option is required".to_owned());
    }
    let mut best: Option<AerationChoice> = None;
    for opt in options {
        if !opt.sote.is_finite()
            || opt.sote <= 0.0
            || opt.sote > 0.5
            || !opt.delta_kpa.is_finite()
            || opt.delta_kpa < 0.0
            || !opt.efficiency.is_finite()
            || opt.efficiency <= 0.0
            || opt.efficiency > 1.0
        {
            return Err(format!("invalid aeration option {}", opt.name));
        }
        let air_m3h = o2_kg_h / (0.232 * 1.204 * opt.sote);
        let power_kw = blower_power_kw(air_m3h, opt.delta_kpa, opt.efficiency)?;
        let better = best
            .as_ref()
            .map_or(true, |b| power_kw < b.power_kw - 1e-12);
        if better {
            best = Some(AerationChoice {
                name: opt.name.clone(),
                air_m3h,
                power_kw,
            });
        }
    }
    best.ok_or_else(|| "no feasible aeration option".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chp_respects_capacity_and_energy_balance() {
        let spec = ChpSpec {
            electrical_efficiency: 0.38,
            thermal_efficiency: 0.45,
            rated_electric_kw: 100.0,
        };
        let out = chp_dispatch(600.0, 0.65, &spec).expect("chp");
        assert!(out.electric_kw <= 100.0 + 1e-9);
        assert!(out.heat_kw >= 0.0);
        assert!((out.biogas_used_m3h + out.biogas_curtailed_m3h - 600.0).abs() < 1e-6);
        let small = chp_dispatch(10.0, 0.65, &spec).expect("chp small");
        assert!(small.electric_kw < spec.rated_electric_kw);
        let expected = 10.0 * 0.65 * 35.8 / 3.6 * 0.38;
        assert!((small.electric_kw - expected).abs() < 1e-6);
        assert!(chp_dispatch(-1.0, 0.6, &spec).is_err());
        assert!(chp_dispatch(10.0, 1.2, &spec).is_err());
    }

    #[test]
    fn storage_and_power_helpers_are_conservative() {
        let fill = biogas_storage_step(10.0, 50.0, 30.0, 5.0, 1.0).expect("storage");
        assert!((fill.level_m3 - 35.0).abs() < 1e-9);
        assert!((fill.shortfall_m3).abs() < 1e-9);
        let overflow = biogas_storage_step(45.0, 50.0, 20.0, 0.0, 1.0).expect("overflow");
        assert!((overflow.level_m3 - 50.0).abs() < 1e-9);
        assert!((overflow.flared_m3 - 15.0).abs() < 1e-9);
        let short = biogas_storage_step(0.0, 50.0, 0.0, 10.0, 1.0).expect("short");
        assert!((short.shortfall_m3 - 10.0).abs() < 1e-9);
        assert!(compressor_power_kw(100.0, 101.3, 101.3, 0.7).expect("comp") == 0.0);
        assert!(compressor_power_kw(100.0, 200.0, 100.0, 0.7).is_err());
        assert!((blower_power_kw(3600.0, 20.0, 0.8).expect("blower") - 25.0).abs() < 1e-9);
    }

    #[test]
    fn aeration_picks_lowest_power_without_relaxing_demand() {
        let options = vec![
            AerationOption {
                name: "fine".to_owned(),
                sote: 0.30,
                delta_kpa: 45.0,
                efficiency: 0.75,
            },
            AerationOption {
                name: "coarse".to_owned(),
                sote: 0.15,
                delta_kpa: 35.0,
                efficiency: 0.80,
            },
        ];
        let choice = select_aeration_option(500.0, &options).expect("aeration");
        assert_eq!(choice.name, "fine");
        assert!(choice.air_m3h > 0.0 && choice.power_kw > 0.0);
        assert!(select_aeration_option(-1.0, &options).is_err());
        assert!(select_aeration_option(1.0, &[]).is_err());
    }
}
