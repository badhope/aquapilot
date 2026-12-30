//! Unified, Rust-native process-model trait abstracting the model families
//! this product needs (ASM1, ASM2d, ADM1). QSDsan's generic `ProcessModel`
//! hierarchy is Python/Pyomo-based; this module keeps only the common shape:
//! component identity + state->rate evaluation, with zero runtime coupling.

use crate::adm1::{reaction_rates as adm1_rates, Adm1Config, Adm1Gas, Adm1Rates, Adm1State};
use crate::asm2d::{reaction_rates as asm2d_rates, Asm2dParams, Asm2dRates, Asm2dState};
use crate::{reaction_rates as asm1_rates, Asm1Params, Asm1Rates, Asm1State};

/// Common process-model interface. Implementations are zero-allocation
/// wrappers around the existing pure rate functions.
pub trait ProcessModel {
    type State;
    type Rates;

    /// Stable model identifier in lowercase kebab-case.
    fn id(&self) -> &'static str;

    /// Component identifiers in canonical model order (including derived /
    /// explicit ledger components such as ASM1 `S_N2`).
    fn component_ids(&self) -> &'static [&'static str];

    /// Evaluate component net rates at the given state. Units follow each
    /// model (mg/L/h for ASM1/ASM2d, kg/m3/d for ADM1).
    fn rates(&self, state: &Self::State) -> Self::Rates;
}

pub const ASM1_COMPONENT_IDS: [&str; 14] = [
    "S_I", "S_S", "X_I", "X_S", "X_BH", "X_BA", "X_P", "S_O", "S_NO", "S_NH", "S_ND", "X_ND",
    "S_ALK", "S_N2",
];

pub const ASM2D_COMPONENT_IDS: [&str; 18] = [
    "S_O2", "S_N2", "S_NH4", "S_NO3", "S_PO4", "S_F", "S_A", "S_I", "S_ALK", "X_I", "X_S", "X_H",
    "X_PAO", "X_PP", "X_PHA", "X_AUT", "X_MeOH", "X_MeP",
];

pub const ADM1_COMPONENT_IDS: [&str; 24] = [
    "S_su", "S_aa", "S_fa", "S_va", "S_bu", "S_pro", "S_ac", "S_h2", "S_ch4", "S_IC", "S_IN",
    "S_I", "X_c", "X_ch", "X_pr", "X_li", "X_su", "X_aa", "X_fa", "X_c4", "X_pro", "X_ac", "X_h2",
    "X_I",
];

/// ASM1 / QSDsan ASM1 wrapper. `component_ids` exposes 14 components while
/// `rates` accepts the canonical 13-state vector; `S_N2` rate is included via
/// `Asm1Rates::s_n2`.
pub struct Asm1Process<'a> {
    pub params: &'a Asm1Params,
    pub temperature_c: f64,
}

impl<'a> Asm1Process<'a> {
    pub fn new(params: &'a Asm1Params, temperature_c: f64) -> Self {
        Self {
            params,
            temperature_c,
        }
    }
}

impl<'a> ProcessModel for Asm1Process<'a> {
    type State = Asm1State;
    type Rates = Asm1Rates;

    fn id(&self) -> &'static str {
        "asm1"
    }

    fn component_ids(&self) -> &'static [&'static str] {
        &ASM1_COMPONENT_IDS
    }

    fn rates(&self, state: &Self::State) -> Self::Rates {
        asm1_rates(state, self.params, self.temperature_c)
    }
}

/// ASM2d wrapper (bio-P and denitrifying PAO).
pub struct Asm2dProcess<'a> {
    pub params: &'a Asm2dParams,
    pub temperature_c: f64,
}

impl<'a> Asm2dProcess<'a> {
    pub fn new(params: &'a Asm2dParams, temperature_c: f64) -> Self {
        Self {
            params,
            temperature_c,
        }
    }
}

impl<'a> ProcessModel for Asm2dProcess<'a> {
    type State = Asm2dState;
    type Rates = Asm2dRates;

    fn id(&self) -> &'static str {
        "asm2d"
    }

    fn component_ids(&self) -> &'static [&'static str] {
        &ASM2D_COMPONENT_IDS
    }

    fn rates(&self, state: &Self::State) -> Self::Rates {
        asm2d_rates(state, self.params, self.temperature_c)
    }
}

/// ADM1 wrapper: state bundles liquid state and headspace gas because ADM1
/// kinetics include pH and gas-liquid transfer driven by the gas phase.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Adm1ProcessState {
    pub liquid: Adm1State,
    pub gas: Adm1Gas,
}

pub struct Adm1Process<'a> {
    pub config: &'a Adm1Config,
}

impl<'a> Adm1Process<'a> {
    pub fn new(config: &'a Adm1Config) -> Self {
        Self { config }
    }
}

impl<'a> ProcessModel for Adm1Process<'a> {
    type State = Adm1ProcessState;
    type Rates = Adm1Rates;

    fn id(&self) -> &'static str {
        "adm1"
    }

    fn component_ids(&self) -> &'static [&'static str] {
        &ADM1_COMPONENT_IDS
    }

    fn rates(&self, state: &Self::State) -> Self::Rates {
        adm1_rates(&state.liquid, &state.gas, self.config)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adm1::tutorial_config_for_tests;

    #[test]
    fn trait_ids_and_component_counts_match_models() {
        let p1 = Asm1Params::default();
        let m1 = Asm1Process::new(&p1, 20.0);
        assert_eq!(m1.id(), "asm1");
        assert_eq!(m1.component_ids().len(), 14);
        assert_eq!(*m1.component_ids().last().unwrap(), "S_N2");

        let p2 = Asm2dParams::default();
        let m2 = Asm2dProcess::new(&p2, 20.0);
        assert_eq!(m2.id(), "asm2d");
        assert_eq!(m2.component_ids().len(), 18);

        let config = tutorial_config_for_tests();
        let m3 = Adm1Process::new(&config);
        assert_eq!(m3.id(), "adm1");
        assert_eq!(m3.component_ids().len(), 24);
    }

    #[test]
    fn trait_calls_match_direct_rate_functions() {
        let p1 = Asm1Params::default();
        let state1 = Asm1State {
            ss: 80.0,
            xbh: 1200.0,
            sno: 8.0,
            snh: 15.0,
            salk: 200.0,
            ..Asm1State::zeros()
        };
        let via_trait = Asm1Process::new(&p1, 20.0).rates(&state1);
        let direct = asm1_rates(&state1, &p1, 20.0);
        assert_eq!(via_trait, direct);
        assert!(via_trait.s_n2 > 0.0);

        let p2 = Asm2dParams::default();
        let state2 = Asm2dState {
            so: 2.0,
            snh4: 20.0,
            sno3: 5.0,
            spo4: 3.0,
            sf: 60.0,
            sa: 20.0,
            salk: 200.0,
            xh: 1500.0,
            xpao: 300.0,
            xpp: 80.0,
            xpha: 40.0,
            xaut: 200.0,
            ..Asm2dState::zeros()
        };
        let via_trait = Asm2dProcess::new(&p2, 20.0).rates(&state2);
        let direct = asm2d_rates(&state2, &p2, 20.0);
        assert_eq!(via_trait, direct);

        let config = tutorial_config_for_tests();
        let state3 = Adm1ProcessState {
            liquid: config.initial,
            gas: config.initial_gas,
        };
        let via_trait = Adm1Process::new(&config).rates(&state3);
        let direct = adm1_rates(&config.initial, &config.initial_gas, &config);
        assert_eq!(via_trait.processes, direct.processes);
    }
}
