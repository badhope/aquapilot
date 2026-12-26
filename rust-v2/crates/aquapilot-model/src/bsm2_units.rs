//! BSM2 unit-operation equations (primary clarification, thickening,
//! dewatering and recycle storage) on the 21-component BSM2 stream layout.
//!
//! The stream order follows the public BSM2 reference implementation
//! (`bsm2-python`, BSD-3-Clause, IWA BSM2 layout):
//! `[S_I, S_S, X_I, X_S, X_BH, X_BA, X_P, S_O, S_NO, S_NH, S_ND, X_ND, S_ALK,
//!   TSS, Q, TEMP, SD1, SD2, SD3, XD4, XD5]`.
//! These unit models are deterministic process units; they do not claim
//! site calibration or IWA certification.

pub const SI: usize = 0;
pub const SS: usize = 1;
pub const XI: usize = 2;
pub const XS: usize = 3;
pub const XBH: usize = 4;
pub const XBA: usize = 5;
pub const XP: usize = 6;
pub const SO: usize = 7;
pub const SNO: usize = 8;
pub const SNH: usize = 9;
pub const SND: usize = 10;
pub const XND: usize = 11;
pub const SALK: usize = 12;
pub const TSS: usize = 13;
pub const Q: usize = 14;
pub const TEMP: usize = 15;
pub const SD1: usize = 16;
pub const SD2: usize = 17;
pub const SD3: usize = 18;
pub const XD4: usize = 19;
pub const XD5: usize = 20;

pub type Bsm2Stream = [f64; 21];

/// Total suspended solids from the five particulate ASM1 fractions using
/// the BSM2 conversion factors `[X_I, X_S, X_BH, X_BA, X_P]`.
pub fn bsm2_tss(stream: &Bsm2Stream, factors: &[f64; 5]) -> f64 {
    factors[0] * stream[XI]
        + factors[1] * stream[XS]
        + factors[2] * stream[XBH]
        + factors[3] * stream[XBA]
        + factors[4] * stream[XP]
}

/// Settleable fraction used by the Otterpohl/Freund primary clarifier.
pub const BSM2_SETTLEABILITY: [f64; 21] = [
    0.0, 0.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
    1.0, 1.0,
];

/// TSS conversion factors for X_I, X_S, X_BH, X_BA, X_P.
pub const BSM2_TSS_FACTORS: [f64; 5] = [0.75; 5];

/// Otterpohl/Freund primary clarifier parameters from BSM2.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PrimaryClarifierConfig {
    pub volume_m3: f64,
    pub f_corr: f64,
    pub f_x: f64,
    pub t_m_days: f64,
    pub f_ps: f64,
    pub tss_factors: [f64; 5],
    pub settleability: [f64; 21],
    pub mix_temperature: bool,
}

impl Default for PrimaryClarifierConfig {
    fn default() -> Self {
        Self {
            volume_m3: 900.0,
            f_corr: 0.65,
            f_x: 0.85,
            t_m_days: 0.125,
            f_ps: 0.007,
            tss_factors: BSM2_TSS_FACTORS,
            settleability: BSM2_SETTLEABILITY,
            mix_temperature: false,
        }
    }
}

impl PrimaryClarifierConfig {
    pub fn tss(&self, stream: &Bsm2Stream) -> f64 {
        bsm2_tss(stream, &self.tss_factors)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PrimaryClarifierOutput {
    pub underflow: Bsm2Stream,
    pub overflow: Bsm2Stream,
    pub internal: Bsm2Stream,
}

/// Dynamic Otterpohl/Freund primary clarifier.
#[derive(Debug, Clone)]
pub struct PrimaryClarifier {
    pub config: PrimaryClarifierConfig,
    pub state: Bsm2Stream,
}

impl PrimaryClarifier {
    pub fn new(config: PrimaryClarifierConfig, initial: Bsm2Stream) -> Self {
        Self {
            config,
            state: initial,
        }
    }

    /// Advance the completely mixed liquid volume analytically for a constant
    /// influent over `timestep_days` (the BSM2 reference integrates the same
    /// linear ODE with `odeint`), then apply the Otterpohl/Freund split.
    pub fn step(&mut self, timestep_days: f64, inlet: &Bsm2Stream) -> PrimaryClarifierOutput {
        let dt = timestep_days.max(0.0);
        if !self.config.mix_temperature {
            self.state[TEMP] = inlet[TEMP];
        }
        let flow = inlet[Q].max(0.0);
        let k = flow / self.config.volume_m3.max(1e-12);
        let mix_decay = (-k * dt).exp();
        for i in 0..21 {
            if i == TSS || i == Q || i == TEMP {
                continue;
            }
            self.state[i] = inlet[i] + (self.state[i] - inlet[i]) * mix_decay;
        }
        let flow_decay = (-dt / self.config.t_m_days.max(1e-12)).exp();
        self.state[Q] = inlet[Q] + (self.state[Q] - inlet[Q]) * flow_decay;
        if self.config.mix_temperature {
            self.state[TEMP] = inlet[TEMP] + (self.state[TEMP] - inlet[TEMP]) * mix_decay;
        }
        self.state[TSS] = self.config.tss(&self.state).max(0.0);

        let qu = self.config.f_ps * inlet[Q];
        let e = if qu > 0.0 { inlet[Q] / qu } else { 0.0 };
        let tt = self.config.volume_m3 / (self.state[Q] + 0.001);
        let ncod = self.config.f_corr
            * (2.88 * self.config.f_x - 0.118)
            * (1.45 + 6.15 * (tt * 24.0 * 60.0).max(1e-12).ln());
        let nx = if qu > 0.0 && self.config.f_x > 0.0 {
            (ncod / self.config.f_x).clamp(0.0, 100.0)
        } else {
            0.0
        };

        let mut underflow = [0.0; 21];
        let mut overflow = [0.0; 21];
        let mut internal = [0.0; 21];
        for i in 0..13 {
            let ff = 1.0 - self.config.settleability[i] * nx / 100.0;
            overflow[i] = (ff * self.state[i]).max(0.0);
            underflow[i] = (((1.0 - ff) * e + ff) * self.state[i]).max(0.0);
            internal[i] = self.state[i].max(0.0);
        }
        for i in SD1..=XD5 {
            let ff = 1.0 - self.config.settleability[i] * nx / 100.0;
            overflow[i] = (ff * self.state[i]).max(0.0);
            underflow[i] = (((1.0 - ff) * e + ff) * self.state[i]).max(0.0);
            internal[i] = self.state[i].max(0.0);
        }
        overflow[TSS] = self.config.tss(&overflow).max(0.0);
        underflow[TSS] = self.config.tss(&underflow).max(0.0);
        internal[TSS] = self.config.tss(&internal).max(0.0);
        overflow[Q] = inlet[Q] - qu;
        underflow[Q] = qu;
        internal[Q] = inlet[Q];
        overflow[TEMP] = if self.config.mix_temperature {
            self.state[TEMP]
        } else {
            inlet[TEMP]
        };
        underflow[TEMP] = overflow[TEMP];
        internal[TEMP] = overflow[TEMP];

        PrimaryClarifierOutput {
            underflow,
            overflow,
            internal,
        }
    }
}

/// Ideal separator parameters for thickener or dewatering (BSM2).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeparatorConfig {
    /// Target TSS concentration in the underflow [%].
    pub underflow_percent: f64,
    /// TSS removal from the overflow [%].
    pub tss_removal_percent: f64,
    pub tss_factors: [f64; 5],
}

impl SeparatorConfig {
    pub fn thickener() -> Self {
        Self {
            underflow_percent: 7.0,
            tss_removal_percent: 98.0,
            tss_factors: BSM2_TSS_FACTORS,
        }
    }
    pub fn dewatering() -> Self {
        Self {
            underflow_percent: 28.0,
            tss_removal_percent: 98.0,
            tss_factors: BSM2_TSS_FACTORS,
        }
    }
    pub fn tss(&self, stream: &Bsm2Stream) -> f64 {
        bsm2_tss(stream, &self.tss_factors)
    }
}

/// Ideal BSM2 thickener or dewatering split.
///
/// Returns `(underflow, overflow)`. When the target underflow concentration
/// is not reachable (`factor <= 1`) all solids leave in the underflow and the
/// overflow is zero, matching the public BSM2 module.
pub fn ideal_separator(inlet: &Bsm2Stream, config: &SeparatorConfig) -> (Bsm2Stream, Bsm2Stream) {
    let tssin = config.tss(inlet).max(0.0);
    let factor = if tssin > 0.0 {
        config.underflow_percent * 10000.0 / tssin
    } else {
        0.0
    };
    let mut underflow;
    let mut overflow = [0.0; 21];
    if factor > 1.0 {
        let qu_factor = config.tss_removal_percent / (100.0 * factor);
        let thinning = (1.0 - config.tss_removal_percent / 100.0) / (1.0 - qu_factor);
        underflow = *inlet;
        overflow = *inlet;
        for i in [XI, XS, XBH, XBA, XP, XND, XD4, XD5] {
            underflow[i] = inlet[i] * factor;
            overflow[i] = inlet[i] * thinning;
        }
        underflow[TSS] = tssin * factor;
        overflow[TSS] = tssin * thinning;
        underflow[Q] = inlet[Q] * qu_factor;
        overflow[Q] = inlet[Q] * (1.0 - qu_factor);
    } else {
        underflow = *inlet;
        underflow[TSS] = tssin;
    }
    (underflow, overflow)
}

/// BSM2 return-sludge / reject-water storage tank.
pub struct RecycleStorage {
    pub max_volume_m3: f64,
    pub state: Bsm2Stream,
    pub volume_m3: f64,
    pub temperature_mixing: bool,
}

impl RecycleStorage {
    pub fn new(max_volume_m3: f64, initial: Bsm2Stream, initial_volume_m3: f64) -> Self {
        Self {
            max_volume_m3,
            state: initial,
            volume_m3: initial_volume_m3,
            temperature_mixing: false,
        }
    }

    /// Advance the storage tank one timestep using the BSM2 10%/90% capacity
    /// and bypass rules. Returns `(outlet, bypass)`; the caller combines both
    /// streams, so total mass is conserved even when the tank is full.
    pub fn step(
        &mut self,
        timestep_days: f64,
        inlet: &Bsm2Stream,
        requested_outflow_m3_per_day: f64,
    ) -> (Bsm2Stream, Bsm2Stream) {
        let dt = timestep_days.max(1e-12);
        let low = 0.1 * self.max_volume_m3;
        let high = 0.9 * self.max_volume_m3;
        let mut q_out = requested_outflow_m3_per_day.max(0.0);
        if self.volume_m3 <= low {
            q_out = 0.0;
        }
        if self.volume_m3 >= high && inlet[Q] > q_out {
            // Tank is full: route the current inflow to bypass and hold the
            // stored inventory until downstream demand can drain it.
            return ([0.0; 21], *inlet);
        }
        let inflow_q = inlet[Q].max(0.0);
        if self.volume_m3 > 0.0 {
            let k = inflow_q / self.volume_m3;
            let decay = (-k * dt).exp();
            for i in 0..21 {
                if i == Q || i == TEMP {
                    continue;
                }
                // BSM2 mixes all 14 aqueous components including TSS; Q is
                // held at zero inside the tank and assigned on the outlet.
                self.state[i] = inlet[i] + (self.state[i] - inlet[i]) * decay;
            }
            if self.temperature_mixing {
                self.state[TEMP] = inlet[TEMP] + (self.state[TEMP] - inlet[TEMP]) * decay;
            } else {
                self.state[TEMP] = inlet[TEMP];
            }
        } else if inflow_q > 0.0 {
            self.state = *inlet;
            self.state[Q] = 0.0;
        }
        let next_volume = (self.volume_m3 + (inflow_q - q_out) * dt).clamp(0.0, self.max_volume_m3);
        self.volume_m3 = next_volume;
        let mut outlet = self.state;
        outlet[Q] = if next_volume > 0.0 { q_out } else { 0.0 };
        outlet[TEMP] = if self.temperature_mixing {
            self.state[TEMP]
        } else {
            inlet[TEMP]
        };
        (outlet, [0.0; 21])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_close(actual: &Bsm2Stream, expected: &[f64; 21]) {
        for (i, (a, e)) in actual.iter().zip(expected.iter()).enumerate() {
            assert!(
                (a - e).abs() <= 1e-5 + 1e-5 * e.abs(),
                "component {i}: actual {a} expected {e}"
            );
        }
    }

    #[test]
    fn primary_clarifier_matches_bsm2_matlab_reference() {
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
        let out = clarifier.step(15.0 / (60.0 * 24.0), &inlet);
        let expected_overflow = [
            30.0,
            69.5,
            26.0206415019475,
            102.822191185039,
            14.3164349826144,
            0.0,
            0.0,
            0.0,
            0.0,
            31.56,
            6.95,
            5.38200377940671,
            7.0,
            107.369450752201,
            18316.878,
            15.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
        ];
        let expected_underflow = [
            30.0,
            69.5,
            3623.07185550945,
            14316.7948790366,
            1993.39715175198,
            0.0,
            0.0,
            0.0,
            0.0,
            31.56,
            6.95,
            749.381463864162,
            7.0,
            14949.9479147235,
            129.122,
            15.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
        ];
        assert_close(&out.overflow, &expected_overflow);
        assert_close(&out.underflow, &expected_underflow);
        assert!((out.internal[Q] - inlet[Q]).abs() < 1e-9);
    }

    #[test]
    fn thickener_matches_bsm2_reference() {
        let inlet: Bsm2Stream = [
            30.0, 69.5, 51.2, 202.32, 28.17, 0.0, 0.0, 0.0, 0.0, 31.56, 6.95, 10.59, 7.0, 211.2675,
            18446.0, 15.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        ];
        let (uf, of) = ideal_separator(&inlet, &SeparatorConfig::thickener());
        let expected_uf = [
            30.0,
            69.5,
            16964.2751488042,
            67035.3935176968,
            9333.66466683233,
            0.0,
            0.0,
            0.0,
            0.0,
            31.56,
            6.95,
            3508.82175441088,
            7.0,
            70000.0,
            54.55856427,
            15.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
        ];
        let expected_of = [
            30.0,
            69.5,
            1.02703771566833,
            4.05840372332064,
            0.565071336921423,
            0.0,
            0.0,
            0.0,
            0.0,
            31.56,
            6.95,
            0.212428308768118,
            7.0,
            4.23788458193279,
            18391.44143573,
            15.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
        ];
        assert_close(&uf, &expected_uf);
        assert_close(&of, &expected_of);
    }

    #[test]
    fn dewatering_matches_bsm2_reference() {
        let inlet: Bsm2Stream = [
            30.0, 69.5, 51.2, 202.32, 28.17, 0.0, 0.0, 0.0, 0.0, 31.56, 6.95, 10.59, 7.0, 211.2675,
            18446.0, 15.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        ];
        let (uf, of) = ideal_separator(&inlet, &SeparatorConfig::dewatering());
        let expected_uf = [
            30.0,
            69.5,
            67857.100595217,
            268141.574070787,
            37334.6586673293,
            0.0,
            0.0,
            0.0,
            0.0,
            31.56,
            6.95,
            14035.2870176435,
            7.0,
            280000.0,
            13.6396410675,
            15.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
        ];
        let expected_of = [
            30.0,
            69.5,
            1.02475774302266,
            4.04939426891298,
            0.563816906659147,
            0.0,
            0.0,
            0.0,
            0.0,
            31.56,
            6.95,
            0.211956728488476,
            7.0,
            4.22847668894609,
            18432.3603589325,
            15.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
        ];
        assert_close(&uf, &expected_uf);
        assert_close(&of, &expected_of);
    }
    #[test]
    fn recycle_storage_mixes_tss_and_obeys_capacity_rules() {
        let mut initial = [0.0; 21];
        initial[SI] = 140.0;
        initial[SS] = 260.0;
        initial[XI] = 360.0;
        initial[TEMP] = 15.0;
        initial[TSS] = 200.0;
        let mut inlet = initial;
        inlet[SI] = 100.0;
        inlet[SS] = 100.0;
        inlet[XI] = 300.0;
        inlet[TEMP] = 20.0;
        inlet[Q] = 100.0;
        inlet[TSS] = 225.0;
        let mut tank = RecycleStorage::new(160.0, initial, 80.0);
        tank.temperature_mixing = true;
        let before_volume = tank.volume_m3;
        let (outlet, bypass) = tank.step(0.01, &inlet, 100.0);
        assert!((tank.volume_m3 - before_volume).abs() < 1e-9);
        assert!(bypass.iter().all(|v| *v == 0.0));
        assert!((outlet[Q] - 100.0).abs() < 1e-9);
        // TSS is mixed in the tank (not left stale) and temperature follows
        // the configured mixing mode rather than being overwritten by inlet.
        assert!(tank.state[TSS] > 200.0 && tank.state[TSS] < 225.0);
        assert!(outlet[TEMP] > 15.0 && outlet[TEMP] < 20.0);
        assert!((outlet[SI] - tank.state[SI]).abs() < 1e-12);

        // Full tank with more inflow than outflow bypasses the excess inflow
        // unchanged and holds stored inventory constant.
        tank.volume_m3 = tank.max_volume_m3;
        let snapshot = tank.state;
        let (outlet, bypass) = tank.step(0.01, &inlet, 50.0);
        assert!(outlet.iter().all(|v| *v == 0.0));
        assert_eq!(bypass, inlet);
        assert_eq!(tank.state, snapshot);

        // At/below 10% volume the outlet is shut, so stored volume rises.
        tank.volume_m3 = 16.0;
        let (outlet, bypass) = tank.step(0.01, &inlet, 100.0);
        assert_eq!(outlet[Q], 0.0);
        assert!(bypass.iter().all(|v| *v == 0.0));
        assert!((tank.volume_m3 - 17.0).abs() < 1e-9);
    }
}
