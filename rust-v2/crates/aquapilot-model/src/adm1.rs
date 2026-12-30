//! Anaerobic Digestion Model No. 1 (ADM1).
//!
//! Clean-room implementation from the published IWA model structure and the
//! public QSDsan default parameter set. Concentrations are kg/m3. Organic
//! components are measured as COD, `S_IC` as kg C/m3 and `S_IN` as kg N/m3.
//! The stoichiometric matrix is the default IWA/QSDsan matrix; its rows close
//! exactly on COD and nitrogen, which is asserted by unit tests.

use serde::{Deserialize, Serialize};

pub const ADM1_COMPONENTS: usize = 24;
pub const ADM1_PROCESSES: usize = 22;

/// Kinetic component indices. Two additional strong-ion states (`S_cat`,
/// `S_an`) are kept in `Adm1State` for the charge balance but do not react.
pub const S_SU: usize = 0;
pub const S_AA: usize = 1;
pub const S_FA: usize = 2;
pub const S_VA: usize = 3;
pub const S_BU: usize = 4;
pub const S_PRO: usize = 5;
pub const S_AC: usize = 6;
pub const S_H2: usize = 7;
pub const S_CH4: usize = 8;
pub const S_IC: usize = 9;
pub const S_IN: usize = 10;
pub const S_I: usize = 11;
pub const X_C: usize = 12;
pub const X_CH: usize = 13;
pub const X_PR: usize = 14;
pub const X_LI: usize = 15;
pub const X_SU: usize = 16;
pub const X_AA: usize = 17;
pub const X_FA: usize = 18;
pub const X_C4: usize = 19;
pub const X_PRO: usize = 20;
pub const X_AC: usize = 21;
pub const X_H2: usize = 22;
pub const X_I: usize = 23;
pub const S_CAT: usize = 24;
pub const S_AN: usize = 25;
pub const ADM1_STATE_COMPONENTS: usize = 26;

/// Default ADM1 stoichiometry (22 processes x 24 kinetic components).
/// Columns follow the `S_*`/`X_*` order above. Values are from the IWA ADM1
/// default parameter set as published by QSDsan (`_adm1.tsv`).
pub const ADM1_STOICH: [[f64; ADM1_COMPONENTS]; ADM1_PROCESSES] = [
    [
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        3.8843767e-05,
        -5.69544412e-18,
        0.1,
        -1.0,
        0.2,
        0.2,
        0.3,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.2,
    ],
    [
        1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0,
        0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
    ],
    [
        0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0,
        0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
    ],
    [
        0.05,
        0.0,
        0.95,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        -0.00278556946,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        -1.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
    ],
    [
        -1.0,
        0.0,
        0.0,
        0.0,
        0.117,
        0.243,
        0.369,
        0.171,
        0.0,
        0.0859725372,
        -0.008,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.1,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
    ],
    [
        0.0,
        -1.0,
        0.0,
        0.2116,
        0.2392,
        0.046,
        0.368,
        0.0552,
        0.0,
        0.0441024589,
        0.0916,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.08,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
    ],
    [
        0.0,
        0.0,
        -1.0,
        0.0,
        0.0,
        0.0,
        0.658,
        0.282,
        0.0,
        -0.00840331486,
        -0.0048,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.06,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
    ],
    [
        0.0,
        0.0,
        0.0,
        -1.0,
        0.0,
        0.5076,
        0.2914,
        0.141,
        0.0,
        -0.00649170986,
        -0.0048,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.06,
        0.0,
        0.0,
        0.0,
        0.0,
    ],
    [
        0.0,
        0.0,
        0.0,
        0.0,
        -1.0,
        0.0,
        0.752,
        0.188,
        0.0,
        -0.00451927437,
        -0.0048,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.06,
        0.0,
        0.0,
        0.0,
        0.0,
    ],
    [
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        -1.0,
        0.5472,
        0.4128,
        0.0,
        0.101312571,
        -0.0032,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.04,
        0.0,
        0.0,
        0.0,
    ],
    [
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        -1.0,
        0.0,
        0.95,
        0.178277937,
        -0.004,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.05,
        0.0,
        0.0,
    ],
    [
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        -1.0,
        0.94,
        -0.198949772,
        -0.0048,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.06,
        0.0,
    ],
    [
        0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.04128, 0.0424, 0.0, 1.0, 0.0, 0.0, 0.0,
        -1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
    ],
    [
        0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.04128, 0.0424, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0,
        -1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
    ],
    [
        0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.04128, 0.0424, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0,
        0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 0.0,
    ],
    [
        0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.04128, 0.0424, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0,
        0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0,
    ],
    [
        0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.04128, 0.0424, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0,
        0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0,
    ],
    [
        0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.04128, 0.0424, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0,
        0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0,
    ],
    [
        0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.04128, 0.0424, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0,
        0.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0,
    ],
    [
        0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
    ],
    [
        0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
    ],
    [
        0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
    ],
];

const COD_INDEX_EXCLUDED: [usize; 4] = [S_IC, S_IN, S_CAT, S_AN];

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Adm1State {
    pub values: [f64; ADM1_STATE_COMPONENTS],
}

impl Default for Adm1State {
    fn default() -> Self {
        Self {
            values: [0.0; ADM1_STATE_COMPONENTS],
        }
    }
}

impl Adm1State {
    pub fn new(values: [f64; ADM1_STATE_COMPONENTS]) -> Self {
        Self { values }
    }

    pub fn get(&self, index: usize) -> f64 {
        self.values[index]
    }

    pub fn set(&mut self, index: usize, value: f64) {
        self.values[index] = value.max(0.0);
    }

    /// Total organic COD, kg COD/m3. Strong ions and inorganic carbon /
    /// nitrogen are excluded.
    pub fn cod(&self) -> f64 {
        self.values
            .iter()
            .enumerate()
            .filter(|(i, _)| !COD_INDEX_EXCLUDED.contains(i))
            .map(|(_, v)| v)
            .sum()
    }

    /// Total nitrogen, kg N/m3.
    pub fn nitrogen(&self) -> f64 {
        let n_aa = 0.098;
        let n_i = 0.06;
        let n_xc = 0.0376;
        let n_pr = 0.098;
        let n_bio = 0.08;
        self.values[S_IN]
            + n_aa * self.values[S_AA]
            + n_i * self.values[S_I]
            + n_xc * self.values[X_C]
            + n_pr * self.values[X_PR]
            + n_i * self.values[X_I]
            + n_bio
                * (self.values[X_SU]
                    + self.values[X_AA]
                    + self.values[X_FA]
                    + self.values[X_C4]
                    + self.values[X_PRO]
                    + self.values[X_AC]
                    + self.values[X_H2])
    }

    /// Carbon mass, kg C/m3, including inorganic carbon.
    pub fn carbon(&self) -> f64 {
        let c_su = 0.375;
        let c_aa = 0.36;
        let c_fa = 0.77;
        let c_va = 0.64;
        let c_bu = 0.55;
        let c_pro = 0.49;
        let c_ac = 0.375;
        let c_ch4 = 0.75;
        let c_i = 0.36;
        let c_xc = 0.44;
        let c_ch = 0.44;
        let c_pr = 0.36;
        let c_li = 0.77;
        let c_bio = 0.375;
        self.values[S_IC]
            + c_su * self.values[S_SU]
            + c_aa * self.values[S_AA]
            + c_fa * self.values[S_FA]
            + c_va * self.values[S_VA]
            + c_bu * self.values[S_BU]
            + c_pro * self.values[S_PRO]
            + c_ac * self.values[S_AC]
            + c_ch4 * self.values[S_CH4]
            + c_i * self.values[S_I]
            + c_xc * self.values[X_C]
            + c_ch * self.values[X_CH]
            + c_pr * self.values[X_PR]
            + c_li * self.values[X_LI]
            + c_bio
                * (self.values[X_SU]
                    + self.values[X_AA]
                    + self.values[X_FA]
                    + self.values[X_C4]
                    + self.values[X_PRO]
                    + self.values[X_AC]
                    + self.values[X_H2]
                    + self.values[X_I])
    }

    /// Total suspended solids, kg/m3, using the ADM1 COD-to-TSS factors.
    pub fn suspended_solids(&self) -> f64 {
        let x_c = 0.7766;
        let x_ch = 0.868;
        let x_pr = 0.5556;
        let x_li = 0.348;
        let x_bio = 0.7766;
        let x_i = 0.5556;
        x_c * self.values[X_C]
            + x_ch * self.values[X_CH]
            + x_pr * self.values[X_PR]
            + x_li * self.values[X_LI]
            + x_bio
                * (self.values[X_SU]
                    + self.values[X_AA]
                    + self.values[X_FA]
                    + self.values[X_C4]
                    + self.values[X_PRO]
                    + self.values[X_AC]
                    + self.values[X_H2])
            + x_i * self.values[X_I]
    }

    /// pH from the ADM1 charge balance. Strong-ion states are interpreted as
    /// monovalent mass concentrations with apparent molar masses 23/35 kg/kmol.
    pub fn ph(&self, params: &Adm1Params, temperature_k: f64) -> f64 {
        let ka = params.ka(temperature_k);
        let h = solve_h_ion(self, &ka);
        -h.log10()
    }
}

fn solve_h_ion(state: &Adm1State, ka: &[f64; 7]) -> f64 {
    let kw = ka[0];
    let ka_nh = ka[1];
    let ka_co2 = ka[2];
    let ka_ac = ka[3];
    let ka_pro = ka[4];
    let ka_bu = ka[5];
    let ka_va = ka[6];

    // Exact QSDsan component unit conversions (kg[measured]/m3 to kmol/L):
    // S_IN, S_IC, S_ac, S_pro, S_bu, S_va respectively. Rounded divisors
    // 14/12/64/112/160/208 shifted pH by ~0.0013 at 35 C.
    const UC_S_IN: f64 = 0.07139440410660614;
    const UC_S_IC: f64 = 0.08325909397453937;
    const UC_S_AC: f64 = 0.01562558595947348;
    const UC_S_PRO: f64 = 0.008928906262556274;
    const UC_S_BU: f64 = 0.006250234383789393;
    const UC_S_VA: f64 = 0.004807872602914917;
    let s_in = state.values[S_IN] * UC_S_IN;
    let s_ic = state.values[S_IC] * UC_S_IC;
    let ac = state.values[S_AC] * UC_S_AC;
    let pro = state.values[S_PRO] * UC_S_PRO;
    let bu = state.values[S_BU] * UC_S_BU;
    let va = state.values[S_VA] * UC_S_VA;
    let cat = state.values[S_CAT];
    let an = state.values[S_AN];

    let charge = |h: f64| -> f64 {
        let nh3 = s_in * ka_nh / (ka_nh + h);
        let hco3 = s_ic * ka_co2 / (ka_co2 + h);
        let ac_ion = ac * ka_ac / (ka_ac + h);
        let pro_ion = pro * ka_pro / (ka_pro + h);
        let bu_ion = bu * ka_bu / (ka_bu + h);
        let va_ion = va * ka_va / (ka_va + h);
        cat + h + (s_in - nh3) - an - kw / h - hco3 - ac_ion - pro_ion - bu_ion - va_ion
    };

    let mut low = 1.0e-14_f64;
    let mut high = 1.0_f64;
    for _ in 0..80 {
        let mid = (low * high).sqrt();
        if charge(mid) > 0.0 {
            high = mid;
        } else {
            low = mid;
        }
    }
    (low * high).sqrt()
}

/// QSDsan/IWA ADM1 stoichiometric parameters (all tunable fractions and
/// yields). Defaults are identical to QSDsan `ADM1()`; `matrix()` derives
/// the full 22 x 24 stoichiometric matrix and solves the `?` carbon/nitrogen
/// entries from element conservation instead of hard-coding them.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Adm1StoichParams {
    pub f_ch_xc: f64,
    pub f_pr_xc: f64,
    pub f_li_xc: f64,
    pub f_xi_xc: f64,
    /// Remaining fraction to S_I is 1 - f_ch_xc - f_pr_xc - f_li_xc - f_xi_xc.
    pub f_fa_li: f64,
    pub f_bu_su: f64,
    pub f_pro_su: f64,
    pub f_ac_su: f64,
    pub f_va_aa: f64,
    pub f_bu_aa: f64,
    pub f_pro_aa: f64,
    pub f_ac_aa: f64,
    pub f_ac_fa: f64,
    pub f_pro_va: f64,
    pub f_ac_va: f64,
    pub f_ac_bu: f64,
    pub f_ac_pro: f64,
    pub y_su: f64,
    pub y_aa: f64,
    pub y_fa: f64,
    pub y_c4: f64,
    pub y_pro: f64,
    pub y_ac: f64,
    pub y_h2: f64,
    /// Element contents (kg element per kg COD / kg measured) matching QSDsan
    /// default ADM1 components.
    #[serde(default = "default_adm1_n_xc")]
    pub n_xc: f64,
    #[serde(default = "default_adm1_n_i")]
    pub n_i: f64,
    #[serde(default = "default_adm1_n_aa")]
    pub n_aa: f64,
    #[serde(default = "default_adm1_n_bm")]
    pub n_bm: f64,
    #[serde(default = "default_adm1_c_xc")]
    pub c_xc: f64,
    #[serde(default = "default_adm1_c_i")]
    pub c_i: f64,
    #[serde(default = "default_adm1_c_aa")]
    pub c_aa: f64,
    #[serde(default = "default_adm1_c_bm")]
    pub c_bm: f64,
}

fn default_adm1_n_xc() -> f64 {
    0.0376
}
fn default_adm1_n_i() -> f64 {
    0.06
}
fn default_adm1_n_aa() -> f64 {
    0.098
}
fn default_adm1_n_bm() -> f64 {
    0.08
}
fn default_adm1_c_xc() -> f64 {
    0.33432
}
fn default_adm1_c_i() -> f64 {
    0.36
}
fn default_adm1_c_aa() -> f64 {
    0.36
}
fn default_adm1_c_bm() -> f64 {
    0.3756
}

impl Default for Adm1StoichParams {
    fn default() -> Self {
        Self {
            f_ch_xc: 0.2,
            f_pr_xc: 0.2,
            f_li_xc: 0.3,
            f_xi_xc: 0.2,
            f_fa_li: 0.95,
            f_bu_su: 0.13,
            f_pro_su: 0.27,
            f_ac_su: 0.41,
            f_va_aa: 0.23,
            f_bu_aa: 0.26,
            f_pro_aa: 0.05,
            f_ac_aa: 0.4,
            f_ac_fa: 0.7,
            f_pro_va: 0.54,
            f_ac_va: 0.31,
            f_ac_bu: 0.8,
            f_ac_pro: 0.57,
            y_su: 0.1,
            y_aa: 0.08,
            y_fa: 0.06,
            y_c4: 0.06,
            y_pro: 0.04,
            y_ac: 0.05,
            y_h2: 0.06,
            n_xc: default_adm1_n_xc(),
            n_i: default_adm1_n_i(),
            n_aa: default_adm1_n_aa(),
            n_bm: default_adm1_n_bm(),
            c_xc: default_adm1_c_xc(),
            c_i: default_adm1_c_i(),
            c_aa: default_adm1_c_aa(),
            c_bm: default_adm1_c_bm(),
        }
    }
}

impl Adm1StoichParams {
    fn carbon_fractions(&self) -> [f64; ADM1_COMPONENTS] {
        let mut c = [0.0; ADM1_COMPONENTS];
        c[S_SU] = 0.3753484505668963;
        c[S_AA] = self.c_aa;
        c[S_FA] = 0.2611119656117539;
        c[S_VA] = 0.288729577359151;
        c[S_BU] = 0.30027876045351704;
        c[S_PRO] = 0.3217272433430539;
        c[S_AC] = 0.3753484505668963;
        c[S_CH4] = 0.18767422528344815;
        c[S_IC] = 1.0;
        c[S_I] = self.c_i;
        c[X_C] = self.c_xc;
        c[X_CH] = 0.3753484505668963;
        c[X_PR] = self.c_aa;
        c[X_LI] = 0.26403822039878216;
        for index in [X_SU, X_AA, X_FA, X_C4, X_PRO, X_AC, X_H2] {
            c[index] = self.c_bm;
        }
        c[X_I] = self.c_i;
        c
    }

    fn nitrogen_fractions(&self) -> [f64; ADM1_COMPONENTS] {
        let mut n = [0.0; ADM1_COMPONENTS];
        n[S_AA] = self.n_aa;
        n[S_IN] = 1.0;
        n[S_I] = self.n_i;
        n[X_C] = self.n_xc;
        n[X_PR] = self.n_aa;
        for index in [X_SU, X_AA, X_FA, X_C4, X_PRO, X_AC, X_H2] {
            n[index] = self.n_bm;
        }
        n[X_I] = self.n_i;
        n
    }

    /// Build the full 22 x 24 stoichiometric matrix. Non-keyed entries are
    /// taken from the QSDsan/IWA process structure; S_IN and S_IC entries are
    /// solved from exact N and C conservation.
    pub fn matrix(&self) -> [[f64; ADM1_COMPONENTS]; ADM1_PROCESSES] {
        let mut m = [[0.0; ADM1_COMPONENTS]; ADM1_PROCESSES];
        let f_si_xc = 1.0 - self.f_ch_xc - self.f_pr_xc - self.f_li_xc - self.f_xi_xc;
        m[0][X_C] = -1.0;
        m[0][X_CH] = self.f_ch_xc;
        m[0][X_PR] = self.f_pr_xc;
        m[0][X_LI] = self.f_li_xc;
        m[0][X_I] = self.f_xi_xc;
        m[0][S_I] = f_si_xc;
        m[1][S_SU] = 1.0;
        m[1][X_CH] = -1.0;
        m[2][S_AA] = 1.0;
        m[2][X_PR] = -1.0;
        m[3][S_SU] = 1.0 - self.f_fa_li;
        m[3][S_FA] = self.f_fa_li;
        m[3][X_LI] = -1.0;

        let f_h2_su = 1.0 - self.f_bu_su - self.f_pro_su - self.f_ac_su;
        m[4][S_SU] = -1.0;
        m[4][S_BU] = (1.0 - self.y_su) * self.f_bu_su;
        m[4][S_PRO] = (1.0 - self.y_su) * self.f_pro_su;
        m[4][S_AC] = (1.0 - self.y_su) * self.f_ac_su;
        m[4][S_H2] = (1.0 - self.y_su) * f_h2_su;
        m[4][X_SU] = self.y_su;

        let f_h2_aa = 1.0 - self.f_va_aa - self.f_bu_aa - self.f_pro_aa - self.f_ac_aa;
        m[5][S_AA] = -1.0;
        m[5][S_VA] = (1.0 - self.y_aa) * self.f_va_aa;
        m[5][S_BU] = (1.0 - self.y_aa) * self.f_bu_aa;
        m[5][S_PRO] = (1.0 - self.y_aa) * self.f_pro_aa;
        m[5][S_AC] = (1.0 - self.y_aa) * self.f_ac_aa;
        m[5][S_H2] = (1.0 - self.y_aa) * f_h2_aa;
        m[5][X_AA] = self.y_aa;

        m[6][S_FA] = -1.0;
        m[6][S_AC] = (1.0 - self.y_fa) * self.f_ac_fa;
        m[6][S_H2] = (1.0 - self.y_fa) * (1.0 - self.f_ac_fa);
        m[6][X_FA] = self.y_fa;

        let f_h2_va = 1.0 - self.f_pro_va - self.f_ac_va;
        m[7][S_VA] = -1.0;
        m[7][S_PRO] = (1.0 - self.y_c4) * self.f_pro_va;
        m[7][S_AC] = (1.0 - self.y_c4) * self.f_ac_va;
        m[7][S_H2] = (1.0 - self.y_c4) * f_h2_va;
        m[7][X_C4] = self.y_c4;

        m[8][S_BU] = -1.0;
        m[8][S_AC] = (1.0 - self.y_c4) * self.f_ac_bu;
        m[8][S_H2] = (1.0 - self.y_c4) * (1.0 - self.f_ac_bu);
        m[8][X_C4] = self.y_c4;

        m[9][S_PRO] = -1.0;
        m[9][S_AC] = (1.0 - self.y_pro) * self.f_ac_pro;
        m[9][S_H2] = (1.0 - self.y_pro) * (1.0 - self.f_ac_pro);
        m[9][X_PRO] = self.y_pro;

        m[10][S_AC] = -1.0;
        m[10][S_CH4] = 1.0 - self.y_ac;
        m[10][X_AC] = self.y_ac;

        m[11][S_H2] = -1.0;
        m[11][S_CH4] = 1.0 - self.y_h2;
        m[11][X_H2] = self.y_h2;

        for (offset, biomass) in [X_SU, X_AA, X_FA, X_C4, X_PRO, X_AC, X_H2]
            .into_iter()
            .enumerate()
        {
            m[12 + offset][X_C] = 1.0;
            m[12 + offset][biomass] = -1.0;
        }
        m[19][S_H2] = -1.0;
        m[20][S_CH4] = -1.0;
        m[21][S_IC] = -1.0;

        let c = self.carbon_fractions();
        let n = self.nitrogen_fractions();
        for row in m.iter_mut().take(19) {
            row[S_IN] = 0.0;
            let n_other: f64 = (0..ADM1_COMPONENTS)
                .filter(|&i| i != S_IN && i != S_IC)
                .map(|i| n[i] * row[i])
                .sum();
            row[S_IN] = -n_other;
            let c_other: f64 = (0..ADM1_COMPONENTS)
                .filter(|&i| i != S_IC && i != S_IN)
                .map(|i| c[i] * row[i])
                .sum();
            row[S_IC] = -c_other;
        }
        m
    }
}

/// Kinetic and physico-chemical parameters. Defaults are the IWA ADM1 values.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Adm1Params {
    pub k_dis: f64,
    pub k_hyd_ch: f64,
    pub k_hyd_pr: f64,
    pub k_hyd_li: f64,
    pub k_m_su: f64,
    pub k_m_aa: f64,
    pub k_m_fa: f64,
    pub k_m_c4: f64,
    pub k_m_pro: f64,
    pub k_m_ac: f64,
    pub k_m_h2: f64,
    /// Per-biomass first-order decay constants (QSDsan b_su..b_h2).
    #[serde(default = "default_adm1_b_decay")]
    pub b_su: f64,
    #[serde(default = "default_adm1_b_decay")]
    pub b_aa: f64,
    #[serde(default = "default_adm1_b_decay")]
    pub b_fa: f64,
    #[serde(default = "default_adm1_b_decay")]
    pub b_c4: f64,
    #[serde(default = "default_adm1_b_decay")]
    pub b_pro: f64,
    #[serde(default = "default_adm1_b_decay")]
    pub b_ac: f64,
    #[serde(default = "default_adm1_b_decay")]
    pub b_h2: f64,
    #[serde(default)]
    pub stoich: Adm1StoichParams,
    pub k_s_su: f64,
    pub k_s_aa: f64,
    pub k_s_fa: f64,
    pub k_s_c4: f64,
    pub k_s_pro: f64,
    pub k_s_ac: f64,
    pub k_s_h2: f64,
    pub ki_h2_fa: f64,
    pub ki_h2_c4: f64,
    pub ki_h2_pro: f64,
    pub ki_nh3: f64,
    pub ks_in: f64,
    pub ph_ul_aa: f64,
    pub ph_ll_aa: f64,
    pub ph_ul_ac: f64,
    pub ph_ll_ac: f64,
    pub ph_ul_h2: f64,
    pub ph_ll_h2: f64,
    pub kla: f64,
    // Henry constants expressed in AquaPilot's state basis at T_base:
    // kg COD/m3/bar for H2 and CH4, kg C/m3/bar for S_IC/CO2.
    // QSDsan K_H_base=[7.8e-4, 1.4e-3, 3.5e-2] mol/L/bar, converted with
    // 16 kg COD/kmol H2, 64 kg COD/kmol CH4 and 12 kg C/kmol CO2.
    pub kh_h2: f64,
    pub kh_ch4: f64,
    pub kh_co2: f64,
    // Van't Hoff temperature dependence (QSDsan K_H_dH, J/mol).
    #[serde(default = "default_kh_h2_dh")]
    pub kh_h2_dh: f64,
    #[serde(default = "default_kh_ch4_dh")]
    pub kh_ch4_dh: f64,
    #[serde(default = "default_kh_co2_dh")]
    pub kh_co2_dh: f64,
    pub t_base: f64,
    pub pka_base: [f64; 7],
    pub d_h_base: [f64; 7],
}

fn default_adm1_b_decay() -> f64 {
    0.02
}

fn default_kh_h2_dh() -> f64 {
    -4180.0
}

fn default_kh_ch4_dh() -> f64 {
    -14240.0
}

fn default_kh_co2_dh() -> f64 {
    -19410.0
}

impl Default for Adm1Params {
    fn default() -> Self {
        Self {
            k_dis: 0.5,
            k_hyd_ch: 10.0,
            k_hyd_pr: 10.0,
            k_hyd_li: 10.0,
            k_m_su: 30.0,
            k_m_aa: 50.0,
            k_m_fa: 6.0,
            k_m_c4: 20.0,
            k_m_pro: 13.0,
            k_m_ac: 8.0,
            k_m_h2: 35.0,
            b_su: 0.02,
            b_aa: 0.02,
            b_fa: 0.02,
            b_c4: 0.02,
            b_pro: 0.02,
            b_ac: 0.02,
            b_h2: 0.02,
            stoich: Adm1StoichParams::default(),
            k_s_su: 0.5,
            k_s_aa: 0.3,
            k_s_fa: 0.4,
            k_s_c4: 0.2,
            k_s_pro: 0.1,
            k_s_ac: 0.15,
            k_s_h2: 7.0e-6,
            ki_h2_fa: 5.0e-6,
            ki_h2_c4: 1.0e-5,
            ki_h2_pro: 3.5e-6,
            ki_nh3: 1.8e-3,
            ks_in: 0.0014,
            ph_ul_aa: 5.5,
            ph_ll_aa: 4.0,
            ph_ul_ac: 7.0,
            ph_ll_ac: 6.0,
            ph_ul_h2: 6.0,
            ph_ll_h2: 5.0,
            kla: 200.0,
            // QSDsan ADM1 Henry constants converted from mol/L/bar to
            // AquaPilot's COD/C concentration basis at 298.15 K.
            kh_h2: 0.012479532,
            kh_ch4: 0.08959664,
            kh_co2: 0.4203745,
            kh_h2_dh: -4180.0,
            kh_ch4_dh: -14240.0,
            kh_co2_dh: -19410.0,
            t_base: 298.15,
            pka_base: [14.0, 9.25, 6.35, 4.76, 4.88, 4.82, 4.86],
            d_h_base: [55900.0, 51965.0, 7646.0, 0.0, 0.0, 0.0, 0.0],
        }
    }
}

impl Adm1Params {
    fn ka(&self, temperature_k: f64) -> [f64; 7] {
        let mut ka = [0.0; 7];
        for i in 0..7 {
            let k_base = 10.0_f64.powf(-self.pka_base[i]);
            ka[i] = k_base * self.van_t_hoff(self.d_h_base[i], temperature_k);
        }
        ka
    }

    /// Van't Hoff temperature correction, matching QSDsan
    /// `T_correction_factor(T_base, T, delta_H)`.
    fn van_t_hoff(&self, delta_h_j_per_mol: f64, temperature_k: f64) -> f64 {
        if (self.t_base - temperature_k).abs() < 1e-12 {
            1.0
        } else {
            (delta_h_j_per_mol / 8.3145 * (1.0 / self.t_base - 1.0 / temperature_k)).exp()
        }
    }

    /// Henry constants at the operating temperature in AquaPilot's
    /// concentration basis (kg COD/m3/bar for H2/CH4, kg C/m3/bar for IC).
    pub fn henry_constants(&self, temperature_k: f64) -> [f64; 3] {
        [
            self.kh_h2 * self.van_t_hoff(self.kh_h2_dh, temperature_k),
            self.kh_ch4 * self.van_t_hoff(self.kh_ch4_dh, temperature_k),
            self.kh_co2 * self.van_t_hoff(self.kh_co2_dh, temperature_k),
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Adm1Gas {
    /// kmol per m3 liquid reactor volume.
    pub h2: f64,
    pub ch4: f64,
    pub ic: f64,
}

impl Default for Adm1Gas {
    fn default() -> Self {
        Self {
            h2: 0.0,
            ch4: 0.0,
            ic: 0.0,
        }
    }
}

impl Adm1Gas {
    pub fn total(&self) -> f64 {
        self.h2 + self.ch4 + self.ic
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Adm1Rates {
    pub processes: [f64; ADM1_PROCESSES],
    pub ph: f64,
}

impl Default for Adm1Rates {
    fn default() -> Self {
        Self {
            processes: [0.0; ADM1_PROCESSES],
            ph: 7.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Adm1MassBalance {
    pub input_kg: f64,
    pub output_kg: f64,
    pub gas_kg: f64,
    pub inventory_kg: f64,
    pub residual: f64,
    pub closed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Adm1Snapshot {
    pub days: f64,
    pub steps: usize,
    pub effluent: Adm1State,
    pub gas: Adm1Gas,
    pub ph: f64,
    pub biogas_m3_per_d: f64,
    pub methane_m3_per_d: f64,
    pub methane_fraction: f64,
    pub co2_fraction: f64,
    pub h2_fraction: f64,
    pub cod_balance: Adm1MassBalance,
    pub nitrogen_balance: Adm1MassBalance,
    pub gas_ch4_kmol: f64,
    pub gas_h2_kmol: f64,
    pub gas_ic_kmol: f64,
    pub rates: Adm1Rates,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Adm1Config {
    pub volume_m3: f64,
    pub flow_m3_per_d: f64,
    pub temperature_k: f64,
    pub gas_volume_ratio: f64,
    /// Biogas extraction pipe resistance, m3/d/bar (QSDsan AnaerobicCSTR
    /// default 5.0e4). Headspace pressure above the external pressure is
    /// relieved at q_gas = pipe_resistance * (P_total - external_pressure).
    #[serde(default = "default_pipe_resistance")]
    pub pipe_resistance_m3_per_d_bar: f64,
    /// External/atmospheric pressure in bar (QSDsan default 1.013).
    #[serde(default = "default_external_pressure_bar")]
    pub external_pressure_bar: f64,
    /// Reproduce the pre-QSDsan operator-split gas venting used by the
    /// bundled BSM2 steady-state reference fixture. Leave false for the
    /// corrected Henry/Van't Hoff implicit liquid-gas transfer.
    #[serde(default)]
    pub legacy_gas_transfer: bool,
    /// QSDsan `AnaerobicCSTR.fixed_headspace_P`: hold total headspace pressure
    /// at `headspace_pressure_bar` and compute q_gas from gas production via
    /// the ideal gas law instead of the pipe-resistance overflow law.
    #[serde(default)]
    pub fixed_headspace_pressure: bool,
    /// Fixed headspace total pressure (bar), used when
    /// `fixed_headspace_pressure` is true. Defaults to external pressure 1.013.
    #[serde(default = "default_external_pressure_bar")]
    pub headspace_pressure_bar: f64,
    /// QSDsan `p_vapor`: include saturated water-vapour partial pressure in
    /// the headspace pressure balance (dry-gas pressure = total - p_vapor).
    #[serde(default)]
    pub include_water_vapor: bool,
    /// QSDsan `AnaerobicCSTR.ph_ctrl`: when set, hold pH constant in kinetic
    /// and gas-transfer calculations instead of solving the charge balance.
    #[serde(default)]
    pub ph_ctrl: Option<f64>,
    /// QSDsan `AnaerobicCSTR.algebraic_h2`: solve S_h2 by setting its
    /// biological + flow derivative to zero at every step, then exclude S_h2
    /// from the explicit biological integrator (gas transfer still acts).
    #[serde(default)]
    pub algebraic_h2: bool,
    /// QSDsan `fraction_retain` (default 0.95 in QSDsan). Only components in
    /// `retained_components` are retained; outflow is multiplied by
    /// `1 - retained_fraction` (QSDsan `(Q*S*(1-f_rtn))`).
    #[serde(default)]
    pub retained_fraction: f64,
    /// Component indices (0..24, ADM1 order) retained in the reactor, e.g.
    /// biomass X_SU..X_H2 indices 12..=18.
    #[serde(default)]
    pub retained_components: Vec<usize>,
    pub feed: Adm1State,
    pub initial: Adm1State,
    pub initial_gas: Adm1Gas,
    pub params: Adm1Params,
}

fn default_pipe_resistance() -> f64 {
    5.0e4
}

fn default_external_pressure_bar() -> f64 {
    1.013
}

#[derive(Debug, thiserror::Error)]
pub enum Adm1Error {
    #[error("volume and flow must be positive")]
    InvalidConfig,
    #[error("simulation cancelled")]
    Cancelled,
}

/// Solve QSDsan `algebraic_h2` steady condition: flow + biological
/// derivative of S_h2 equals zero, with gas transfer handled separately.
fn solve_algebraic_h2(state: &Adm1State, gas: &Adm1Gas, config: &Adm1Config) -> f64 {
    let stoich = config.params.stoich.matrix();
    let dilution = config.flow_m3_per_d / config.volume_m3;
    let retained = retention_fraction(config, S_H2);
    let residual = |h2: f64| -> f64 {
        let mut trial = *state;
        trial.values[S_H2] = h2.max(0.0);
        let rates = reaction_rates(&trial, gas, config);
        let mut d = dilution * (config.feed.values[S_H2] - h2 * (1.0 - retained));
        for (process, row) in stoich.iter().take(19).enumerate() {
            d += row[S_H2] * rates.processes[process];
        }
        d
    };
    let mut lo = 0.0_f64;
    let mut hi = 1.0_f64;
    let mut f_hi = residual(hi);
    for _ in 0..8 {
        if f_hi <= 0.0 {
            break;
        }
        hi *= 4.0;
        f_hi = residual(hi);
    }
    if f_hi > 0.0 {
        return hi;
    }
    let f_lo = residual(lo);
    if f_lo <= 0.0 {
        return lo;
    }
    for _ in 0..80 {
        let mid = 0.5 * (lo + hi);
        if residual(mid) > 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

pub fn simulate_adm1(
    config: &Adm1Config,
    days: f64,
    dt_days: f64,
) -> Result<Adm1Snapshot, Adm1Error> {
    simulate_adm1_with_cancel(config, days, dt_days, &|| false)
}

/// Stepwise ADM1 integration with a cancellation callback. The callback is
/// checked at every outer integration step, not only after the full run.
pub fn simulate_adm1_with_cancel(
    config: &Adm1Config,
    days: f64,
    dt_days: f64,
    cancel: &dyn Fn() -> bool,
) -> Result<Adm1Snapshot, Adm1Error> {
    if config.volume_m3 <= 0.0
        || config.flow_m3_per_d <= 0.0
        || !days.is_finite()
        || days <= 0.0
        || !dt_days.is_finite()
        || dt_days <= 0.0
    {
        return Err(Adm1Error::InvalidConfig);
    }
    let mut state = config.initial;
    let mut gas = config.initial_gas;
    let mut time = 0.0;
    let mut steps = 0usize;
    let initial_cod = state.cod();
    let initial_n = state.nitrogen();
    let mut gas_ch4_kmol = 0.0;
    let mut gas_h2_kmol = 0.0;
    let mut gas_ic_kmol = 0.0;
    let mut last_rates = Adm1Rates::default();
    let mut cod_out_kg = 0.0;
    let mut n_out_kg = 0.0;

    let stoich = config.params.stoich.matrix();
    while time < days - 1e-12 {
        if cancel() {
            return Err(Adm1Error::Cancelled);
        }
        let remaining = days - time;
        let mut step = dt_days.min(remaining);
        loop {
            if config.algebraic_h2 {
                state.values[S_H2] = solve_algebraic_h2(&state, &gas, config);
            }
            let rates = reaction_rates(&state, &gas, config);
            if config.legacy_gas_transfer {
                let derivatives =
                    derivatives_all_processes(&state, &config.feed, &rates, config, &stoich);
                let new_state = integrate_state(&state, &derivatives, step);
                if new_state
                    .values
                    .iter()
                    .any(|v| !v.is_finite() || *v < -1e-9)
                    && step > 1e-6
                {
                    step *= 0.5;
                    continue;
                }
                let new_gas = legacy_integrate_gas(&gas, &rates, step);
                if (!new_gas.h2.is_finite() || !new_gas.ch4.is_finite() || !new_gas.ic.is_finite())
                    && step > 1e-6
                {
                    step *= 0.5;
                    continue;
                }
                state = clamp_state(new_state);
                gas = clamp_gas(new_gas);
                cod_out_kg += state.cod() * config.flow_m3_per_d * step;
                n_out_kg += state.nitrogen() * config.flow_m3_per_d * step;
                let h2_mol = rates.processes[19] / 16.0;
                let ch4_mol = rates.processes[20] / 64.0;
                let ic_mol = rates.processes[21] / 12.0;
                gas_h2_kmol += h2_mol * step * config.volume_m3;
                gas_ch4_kmol += ch4_mol * step * config.volume_m3;
                gas_ic_kmol += ic_mol * step * config.volume_m3;
                time += step;
                steps += 1;
                last_rates = rates;
                break;
            }
            let derivatives =
                derivatives_without_gas_transfer(&state, &config.feed, &rates, config, &stoich);
            let bio_state = integrate_state(&state, &derivatives, step);
            if bio_state
                .values
                .iter()
                .any(|v| !v.is_finite() || *v < -1e-9)
                && step > 1e-6
            {
                step *= 0.5;
                continue;
            }
            let (new_state, new_gas, net_kmol) =
                apply_gas_transfer(&bio_state, &gas, config, step, &rates);
            if (new_state
                .values
                .iter()
                .any(|v| !v.is_finite() || *v < -1e-9)
                || !new_gas.h2.is_finite()
                || !new_gas.ch4.is_finite()
                || !new_gas.ic.is_finite()
                || new_gas.h2 < -1e-9
                || new_gas.ch4 < -1e-9
                || new_gas.ic < -1e-9)
                && step > 1e-6
            {
                step *= 0.5;
                continue;
            }
            state = clamp_state(new_state);
            gas = clamp_gas(new_gas);
            cod_out_kg += state.cod() * config.flow_m3_per_d * step;
            n_out_kg += state.nitrogen() * config.flow_m3_per_d * step;
            gas_h2_kmol += net_kmol[0] * config.volume_m3;
            gas_ch4_kmol += net_kmol[1] * config.volume_m3;
            gas_ic_kmol += net_kmol[2] * config.volume_m3;
            time += step;
            steps += 1;
            last_rates = reaction_rates(&state, &gas, config);
            break;
        }
    }

    let effluent = state;
    let ph = config
        .ph_ctrl
        .unwrap_or_else(|| effluent.ph(&config.params, config.temperature_k));
    let final_cod = effluent.cod();
    let final_n = effluent.nitrogen();
    let cod_input = config.feed.cod() * config.flow_m3_per_d * days;
    let cod_output = cod_out_kg;
    let cod_gas = gas_ch4_kmol * 64.0 + gas_h2_kmol * 16.0;
    let cod_inventory = (final_cod - initial_cod) * config.volume_m3;
    let cod_residual = relative_residual(cod_input, cod_output + cod_gas + cod_inventory);
    let n_input = config.feed.nitrogen() * config.flow_m3_per_d * days;
    let n_output = n_out_kg;
    let n_inventory = (final_n - initial_n) * config.volume_m3;
    let n_residual = relative_residual(n_input, n_output + n_inventory);

    let total_gas_kmol = gas_ch4_kmol + gas_h2_kmol + gas_ic_kmol;
    let methane_fraction = if total_gas_kmol > 0.0 {
        gas_ch4_kmol / total_gas_kmol
    } else {
        0.0
    };
    let co2_fraction = if total_gas_kmol > 0.0 {
        gas_ic_kmol / total_gas_kmol
    } else {
        0.0
    };
    let h2_fraction = if total_gas_kmol > 0.0 {
        gas_h2_kmol / total_gas_kmol
    } else {
        0.0
    };
    let gas_m3_per_d = total_gas_kmol * 22.414 / days;
    let methane_m3_per_d = gas_ch4_kmol * 22.414 / days;

    Ok(Adm1Snapshot {
        days,
        steps,
        effluent,
        gas,
        ph,
        biogas_m3_per_d: gas_m3_per_d,
        methane_m3_per_d,
        methane_fraction,
        co2_fraction,
        h2_fraction,
        cod_balance: Adm1MassBalance {
            input_kg: cod_input,
            output_kg: cod_output,
            gas_kg: cod_gas,
            inventory_kg: cod_inventory,
            residual: cod_residual,
            closed: cod_residual.abs() <= 0.02,
        },
        nitrogen_balance: Adm1MassBalance {
            input_kg: n_input,
            output_kg: n_output,
            gas_kg: 0.0,
            inventory_kg: n_inventory,
            residual: n_residual,
            closed: n_residual.abs() <= 0.02,
        },
        gas_ch4_kmol,
        gas_h2_kmol,
        gas_ic_kmol,
        rates: last_rates,
    })
}

fn relative_residual(input: f64, accounted: f64) -> f64 {
    if input.abs() > 1e-12 {
        (input - accounted) / input
    } else {
        accounted.abs()
    }
}

fn integrate_state(
    state: &Adm1State,
    derivatives: &[f64; ADM1_STATE_COMPONENTS],
    step: f64,
) -> Adm1State {
    let mut values = [0.0; ADM1_STATE_COMPONENTS];
    for i in 0..ADM1_STATE_COMPONENTS {
        values[i] = state.values[i] + derivatives[i] * step;
    }
    Adm1State { values }
}

fn clamp_state(mut state: Adm1State) -> Adm1State {
    for value in &mut state.values {
        if *value < 0.0 {
            *value = 0.0;
        }
    }
    state
}

/// Operator-split, implicit liquid-gas transfer for H2/CH4/IC.
///
/// QSDsan solves the coupled CSTR + headspace ODE with a stiff integrator.
/// AquaPilot's ADM1 loop is explicit for biology, so the fast kLa/Henry
/// exchange is solved implicitly over the same step:
///   rho = kLa * (beta * L - KH * R*T / ratio * G)
///   L1 = L_bio - h*rho
///   G1 = (G0 + h*kLa/conv*rho) / (1 + h*k_out)
/// Returns the updated liquid state, gas state, and net kmol/m3_liq moved
/// from liquid to gas for H2, CH4 and IC respectively.
/// Saturated water-vapour pressure (bar) from Antoine equation, matching
/// QSDsan `components.H2O.Psat(T)` used by `AnaerobicCSTR.p_vapor`.
pub fn water_vapor_pressure_bar(temperature_k: f64) -> f64 {
    let tc = (temperature_k - 273.15).clamp(-50.0, 100.0);
    let mmhg = 10.0_f64.powf(8.07131 - 1730.63 / (233.426 + tc));
    mmhg / 750.061683
}

fn retention_fraction(config: &Adm1Config, index: usize) -> f64 {
    if config.retained_components.contains(&index) {
        config.retained_fraction.clamp(0.0, 0.999_999)
    } else {
        0.0
    }
}

fn apply_gas_transfer(
    state: &Adm1State,
    gas: &Adm1Gas,
    config: &Adm1Config,
    step: f64,
    rates: &Adm1Rates,
) -> (Adm1State, Adm1Gas, [f64; 3]) {
    let p = &config.params;
    let ratio = config.gas_volume_ratio.max(1e-9);
    let rt = 0.083145 * config.temperature_k;
    let [kh_h2, kh_ch4, kh_co2] = p.henry_constants(config.temperature_k);
    let v_gas = ratio * config.volume_m3;
    let p_vapor = if config.include_water_vapor {
        water_vapor_pressure_bar(config.temperature_k)
    } else {
        0.0
    };
    let pressure_bar = gas.total().max(0.0) / ratio * rt + p_vapor;
    let q_gas = if config.fixed_headspace_pressure {
        let p_dry = (config.headspace_pressure_bar - p_vapor).max(0.0);
        let gas_production_kmol_m3_d =
            (rates.processes[19] / 16.0 + rates.processes[20] / 64.0 + rates.processes[21] / 12.0)
                .max(0.0);
        if p_dry > 1.0e-12 {
            rt / p_dry * config.volume_m3 * gas_production_kmol_m3_d
        } else {
            0.0
        }
    } else {
        (config.pipe_resistance_m3_per_d_bar * (pressure_bar - config.external_pressure_bar))
            .max(0.0)
    };
    let k_out = if v_gas > 1e-12 { q_gas / v_gas } else { 0.0 };

    let ph = config
        .ph_ctrl
        .unwrap_or_else(|| state.ph(p, config.temperature_k));
    let h_ion = 10.0_f64.powf(-ph);
    let ka_co2 = p.ka(config.temperature_k)[2];
    let beta_ic = h_ion / (ka_co2 + h_ion);

    let mut next_state = *state;
    let mut next_gas = *gas;
    let mut net_kmol = [0.0; 3];
    let kla = p.kla;

    // (liquid state index, gas index, conversion kg/kmol, Henry, beta, G0)
    let species: [(usize, usize, f64, f64, f64, f64); 3] = [
        (S_H2, 0, 16.0, kh_h2, 1.0, gas.h2),
        (S_CH4, 1, 64.0, kh_ch4, 1.0, gas.ch4),
        (S_IC, 2, 12.0, kh_co2, beta_ic, gas.ic),
    ];
    let mut new_gas_values = [gas.h2, gas.ch4, gas.ic];
    for (liquid_index, gas_index, conv, kh, beta, g0) in species {
        let l_bio = state.values[liquid_index];
        let alpha = kh * rt / ratio;
        let denom_g = 1.0 + step * k_out;
        // Solve x = beta*L1 - alpha*G1 from the implicit Euler equations.
        let numerator = beta * l_bio - alpha * g0 / denom_g;
        let denominator = 1.0 + step * kla * beta + alpha * step * kla / (conv * denom_g);
        let x = if denominator.abs() > 1e-15 {
            numerator / denominator
        } else {
            0.0
        };
        let l1 = l_bio - step * kla * x;
        let g1 = (g0 + step * kla * x / conv) / denom_g;
        next_state.values[liquid_index] = l1.max(0.0);
        new_gas_values[gas_index] = g1.max(0.0);
        net_kmol[gas_index] = step * kla * x / conv;
    }
    next_gas.h2 = new_gas_values[0];
    next_gas.ch4 = new_gas_values[1];
    next_gas.ic = new_gas_values[2];
    (next_state, next_gas, net_kmol)
}

fn clamp_gas(mut gas: Adm1Gas) -> Adm1Gas {
    gas.h2 = gas.h2.max(0.0);
    gas.ch4 = gas.ch4.max(0.0);
    gas.ic = gas.ic.max(0.0);
    gas
}

/// Compute all 22 process rates. Gas transfer rates are returned in kg COD
/// (H2, CH4) or kg C (IC) per m3 per day.
pub fn reaction_rates(state: &Adm1State, gas: &Adm1Gas, config: &Adm1Config) -> Adm1Rates {
    let p = &config.params;
    let ph = config
        .ph_ctrl
        .unwrap_or_else(|| state.ph(p, config.temperature_k));
    let h = 10.0_f64.powf(-ph);
    let ka = p.ka(config.temperature_k);

    let i_ph_aa = ph_inhibit(ph, p.ph_ul_aa, p.ph_ll_aa);
    let i_ph_ac = ph_inhibit(ph, p.ph_ul_ac, p.ph_ll_ac);
    let i_ph_h2 = ph_inhibit(ph, p.ph_ul_h2, p.ph_ll_h2);

    let s_in = state.values[S_IN] * 0.07139440410660614;
    let nh3 = s_in * ka[1] / (ka[1] + h);
    let i_in = monod(state.values[S_IN], p.ks_in);
    let i_nh3 = p.ki_nh3 / (p.ki_nh3 + nh3);
    let i_h2_fa = p.ki_h2_fa / (p.ki_h2_fa + state.values[S_H2]);
    let i_h2_c4 = p.ki_h2_c4 / (p.ki_h2_c4 + state.values[S_H2]);
    let i_h2_pro = p.ki_h2_pro / (p.ki_h2_pro + state.values[S_H2]);

    let mut r = [0.0; ADM1_PROCESSES];
    r[0] = p.k_dis * state.values[X_C];
    r[1] = p.k_hyd_ch * state.values[X_CH];
    r[2] = p.k_hyd_pr * state.values[X_PR];
    r[3] = p.k_hyd_li * state.values[X_LI];
    r[4] = p.k_m_su * monod(state.values[S_SU], p.k_s_su) * state.values[X_SU] * i_ph_aa * i_in;
    r[5] = p.k_m_aa * monod(state.values[S_AA], p.k_s_aa) * state.values[X_AA] * i_ph_aa * i_in;
    r[6] = p.k_m_fa
        * monod(state.values[S_FA], p.k_s_fa)
        * state.values[X_FA]
        * i_ph_aa
        * i_in
        * i_h2_fa;
    let va_share = if state.values[S_VA] + state.values[S_BU] > 0.0 {
        state.values[S_VA] / (state.values[S_VA] + state.values[S_BU])
    } else {
        0.0
    };
    let bu_share = if state.values[S_VA] + state.values[S_BU] > 0.0 {
        state.values[S_BU] / (state.values[S_VA] + state.values[S_BU])
    } else {
        0.0
    };
    r[7] = p.k_m_c4
        * monod(state.values[S_VA], p.k_s_c4)
        * state.values[X_C4]
        * va_share
        * i_ph_aa
        * i_in
        * i_h2_c4;
    r[8] = p.k_m_c4
        * monod(state.values[S_BU], p.k_s_c4)
        * state.values[X_C4]
        * bu_share
        * i_ph_aa
        * i_in
        * i_h2_c4;
    r[9] = p.k_m_pro
        * monod(state.values[S_PRO], p.k_s_pro)
        * state.values[X_PRO]
        * i_ph_aa
        * i_in
        * i_h2_pro;
    r[10] = p.k_m_ac
        * monod(state.values[S_AC], p.k_s_ac)
        * state.values[X_AC]
        * i_ph_ac
        * i_in
        * i_nh3;
    r[11] = p.k_m_h2 * monod(state.values[S_H2], p.k_s_h2) * state.values[X_H2] * i_ph_h2 * i_in;
    let decay_rates = [
        (X_SU, p.b_su),
        (X_AA, p.b_aa),
        (X_FA, p.b_fa),
        (X_C4, p.b_c4),
        (X_PRO, p.b_pro),
        (X_AC, p.b_ac),
        (X_H2, p.b_h2),
    ];
    for (offset, (index, b)) in decay_rates.into_iter().enumerate() {
        r[12 + offset] = b * state.values[index];
    }

    let rt = 0.083145 * config.temperature_k;
    let p_h2 = gas.h2 / config.gas_volume_ratio * rt;
    let p_ch4 = gas.ch4 / config.gas_volume_ratio * rt;
    let p_co2 = gas.ic / config.gas_volume_ratio * rt;
    let co2 = state.values[S_IC] * h / (ka[2] + h);
    let [kh_h2, kh_ch4, kh_co2] = p.henry_constants(config.temperature_k);
    r[19] = p.kla * (state.values[S_H2] - kh_h2 * p_h2);
    r[20] = p.kla * (state.values[S_CH4] - kh_ch4 * p_ch4);
    r[21] = p.kla * (co2 - kh_co2 * p_co2);

    Adm1Rates { processes: r, ph }
}

fn monod(substrate: f64, half_saturation: f64) -> f64 {
    if substrate <= 0.0 {
        0.0
    } else {
        substrate / (half_saturation + substrate)
    }
}

fn ph_inhibit(ph: f64, upper: f64, lower: f64) -> f64 {
    // QSDsan `Hill_inhibit(H_ion, ul, ll)`: smooth Hill inhibition in H+
    // concentration, n = 3/(ul-ll), K = 10^(-(ul+ll)/2). The older Gaussian
    // lower-only curve differed around the thresholds and at low pH.
    let h = 10.0_f64.powf(-ph);
    let n = 3.0 / (upper - lower);
    let k = 10.0_f64.powf(-(upper + lower) / 2.0);
    1.0 / (1.0 + (h / k).powf(n))
}

fn derivatives_all_processes(
    state: &Adm1State,
    feed: &Adm1State,
    rates: &Adm1Rates,
    config: &Adm1Config,
    stoich: &[[f64; ADM1_COMPONENTS]; ADM1_PROCESSES],
) -> [f64; ADM1_STATE_COMPONENTS] {
    let dilution = config.flow_m3_per_d / config.volume_m3;
    let mut d = [0.0; ADM1_STATE_COMPONENTS];
    for i in 0..ADM1_STATE_COMPONENTS {
        let retained = retention_fraction(config, i);
        d[i] = dilution * (feed.values[i] - state.values[i] * (1.0 - retained));
    }
    for process in 0..ADM1_PROCESSES {
        let rho = rates.processes[process];
        for component in 0..ADM1_COMPONENTS {
            d[component] += stoich[process][component] * rho;
        }
    }
    if config.algebraic_h2 {
        d[S_H2] = 0.0;
    }
    d
}

fn legacy_integrate_gas(gas: &Adm1Gas, rates: &Adm1Rates, step: f64) -> Adm1Gas {
    let h2_mol = rates.processes[19] / 16.0;
    let ch4_mol = rates.processes[20] / 64.0;
    let ic_mol = rates.processes[21] / 12.0;
    let production = (h2_mol + ch4_mol + ic_mol).max(0.0);
    let total = gas.total();
    let mut new_gas = *gas;
    if total > 1e-15 {
        new_gas.h2 += (h2_mol - production * gas.h2 / total) * step;
        new_gas.ch4 += (ch4_mol - production * gas.ch4 / total) * step;
        new_gas.ic += (ic_mol - production * gas.ic / total) * step;
    } else {
        new_gas.h2 += h2_mol * step;
        new_gas.ch4 += ch4_mol * step;
        new_gas.ic += ic_mol * step;
    }
    new_gas
}

fn derivatives_without_gas_transfer(
    state: &Adm1State,
    feed: &Adm1State,
    rates: &Adm1Rates,
    config: &Adm1Config,
    stoich: &[[f64; ADM1_COMPONENTS]; ADM1_PROCESSES],
) -> [f64; ADM1_STATE_COMPONENTS] {
    let dilution = config.flow_m3_per_d / config.volume_m3;
    let mut d = [0.0; ADM1_STATE_COMPONENTS];
    for i in 0..ADM1_STATE_COMPONENTS {
        let retained = retention_fraction(config, i);
        d[i] = dilution * (feed.values[i] - state.values[i] * (1.0 - retained));
    }
    for process in 0..19 {
        let rho = rates.processes[process];
        for component in 0..ADM1_COMPONENTS {
            d[component] += stoich[process][component] * rho;
        }
    }
    if config.algebraic_h2 {
        d[S_H2] = 0.0;
    }
    d
}

#[cfg(test)]
pub(crate) fn tutorial_config_for_tests() -> Adm1Config {
    tests::tutorial_config()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn default_stoichiometry_closes_cod_and_nitrogen() {
        let n_factors = [
            0.0, 0.098, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.06, 0.0376, 0.0, 0.098, 0.0,
            0.08, 0.08, 0.08, 0.08, 0.08, 0.08, 0.08, 0.06, 0.0, 0.0,
        ];
        for (row_index, row) in ADM1_STOICH.iter().enumerate() {
            if row_index >= 19 {
                continue;
            }
            let cod_sum: f64 = row
                .iter()
                .enumerate()
                .filter(|(i, _)| ![S_IC, S_IN].contains(i))
                .map(|(_, v)| *v)
                .sum();
            let n_sum: f64 = row.iter().enumerate().map(|(i, v)| n_factors[i] * v).sum();
            assert!(cod_sum.abs() < 1.0e-12, "COD row {row_index} sum {cod_sum}");
            assert!(n_sum.abs() < 1.0e-12, "N row {row_index} sum {n_sum}");
        }
    }

    #[test]
    fn parameterized_stoichiometry_matches_qsdsan_default_and_modified_sets() {
        let default = Adm1StoichParams::default().matrix();
        for row in 0..ADM1_PROCESSES {
            for col in 0..ADM1_COMPONENTS {
                assert!(
                    (default[row][col] - ADM1_STOICH[row][col]).abs() < 1.0e-9,
                    "default stoich ({row},{col}) {} vs {}",
                    default[row][col],
                    ADM1_STOICH[row][col]
                );
            }
        }
        // Non-default QSDsan 1.5.5 oracle: same partial-fraction changes as
        // `tests` in docs/reference/qsdsan.md; ? entries re-solved by QSDsan.
        let modified = Adm1StoichParams {
            f_ch_xc: 0.25,
            f_pr_xc: 0.15,
            f_li_xc: 0.25,
            f_xi_xc: 0.2,
            f_fa_li: 0.9,
            f_bu_su: 0.10,
            f_pro_su: 0.25,
            f_ac_su: 0.5,
            f_va_aa: 0.2,
            f_bu_aa: 0.25,
            f_pro_aa: 0.05,
            f_ac_aa: 0.42,
            f_ac_fa: 0.65,
            f_pro_va: 0.5,
            f_ac_va: 0.35,
            f_ac_bu: 0.75,
            f_ac_pro: 0.6,
            y_su: 0.12,
            y_aa: 0.09,
            y_fa: 0.07,
            y_c4: 0.07,
            y_pro: 0.05,
            y_ac: 0.06,
            y_h2: 0.07,
            ..Adm1StoichParams::default()
        }
        .matrix();
        for (row, col, expected) in [
            (0, S_IC, -0.0055266677),
            (0, S_IN, 0.0019),
            (3, S_IC, -0.0084973937),
            (4, S_IC, 0.0679186079),
            (4, S_IN, -0.0096),
            (5, S_IC, 0.0472370315),
            (5, S_IN, 0.0908),
            (6, S_IC, 0.0079218272),
            (6, S_IN, -0.0056),
            (10, S_IC, 0.1763986788),
            (11, S_IC, -0.2008290295),
        ] {
            assert!(
                (modified[row][col] - expected).abs() < 1.0e-9,
                "modified ({row},{col}) {} vs QSDsan {expected}",
                modified[row][col]
            );
        }
        for (row_index, row) in modified.iter().enumerate().take(19) {
            let cod_sum: f64 = row
                .iter()
                .enumerate()
                .filter(|(i, _)| ![S_IC, S_IN].contains(i))
                .map(|(_, v)| *v)
                .sum();
            assert!(
                cod_sum.abs() < 1.0e-12,
                "modified COD row {row_index}: {cod_sum}"
            );
        }
    }

    #[test]
    fn per_biomass_decay_constants_are_independent() {
        let params = Adm1Params {
            b_su: 0.01,
            b_aa: 0.015,
            b_fa: 0.02,
            b_c4: 0.025,
            b_pro: 0.03,
            b_ac: 0.04,
            b_h2: 0.05,
            ..Adm1Params::default()
        };
        let mut config = tutorial_config();
        config.params = params;
        let rates = reaction_rates(&config.initial, &config.initial_gas, &config);
        for (offset, (index, b)) in [
            (X_SU, 0.01),
            (X_AA, 0.015),
            (X_FA, 0.02),
            (X_C4, 0.025),
            (X_PRO, 0.03),
            (X_AC, 0.04),
            (X_H2, 0.05),
        ]
        .into_iter()
        .enumerate()
        {
            let expected = b * config.initial.values[index];
            assert!(
                (rates.processes[12 + offset] - expected).abs() < 1.0e-15,
                "decay process {} = {} vs {expected}",
                12 + offset,
                rates.processes[12 + offset]
            );
        }
    }

    pub(crate) fn tutorial_config() -> Adm1Config {
        let mut feed = Adm1State::default();
        for (i, value) in [
            0.01, 0.001, 0.001, 0.001, 0.001, 0.001, 0.001, 1.0e-8, 1.0e-5, 0.48, 0.14, 0.02, 2.0,
            5.0, 20.0, 5.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 25.0,
        ]
        .iter()
        .enumerate()
        {
            feed.values[i] = *value;
        }
        feed.values[S_CAT] = 0.04;
        feed.values[S_AN] = 0.02;

        let mut initial = Adm1State::default();
        for (i, value) in [
            0.0124, 0.0055, 0.1074, 0.0123, 0.0140, 0.0176, 0.0893, 2.5055e-7, 0.0555, 1.1412,
            1.323, 0.1309, 0.0, 0.0205, 0.0842, 0.0436, 0.3122, 0.9317, 0.3384, 0.3258, 0.1011,
            0.6772, 0.2848, 17.2162,
        ]
        .iter()
        .enumerate()
        {
            initial.values[i] = *value;
        }
        initial.values[S_CAT] = 0.04;
        initial.values[S_AN] = 0.02;

        Adm1Config {
            volume_m3: 850.0,
            flow_m3_per_d: 170.0,
            temperature_k: 308.15,
            gas_volume_ratio: 0.1,
            pipe_resistance_m3_per_d_bar: 5.0e4,
            external_pressure_bar: 1.013,
            legacy_gas_transfer: false,
            fixed_headspace_pressure: false,
            headspace_pressure_bar: 1.013,
            include_water_vapor: false,
            ph_ctrl: None,
            algebraic_h2: false,
            retained_fraction: 0.0,
            retained_components: Vec::new(),
            feed,
            initial,
            initial_gas: Adm1Gas {
                h2: 3.9e-9,
                ch4: 0.00254,
                ic: 0.00137,
            },
            params: Adm1Params::default(),
        }
    }

    #[test]
    fn hill_ph_inhibition_matches_qsdsan_formula() {
        // At pH = (ul + ll) / 2, H+ = K so Hill inhibition is 0.5.
        let value = ph_inhibit(6.5, 7.0, 6.0);
        assert!((value - 0.5).abs() < 1e-12, "midpoint {value}");
        // At high pH (H+ << K), inhibition approaches 1.
        assert!(ph_inhibit(8.0, 7.0, 6.0) > 0.99);
        // At low pH, the Hill curve must match the QSDsan expression exactly.
        let ph = 5.8_f64;
        let h = 10.0_f64.powf(-ph);
        let n = 3.0 / (7.0 - 6.0);
        let k = 10.0_f64.powf(-(7.0 + 6.0) / 2.0);
        let expected = 1.0 / (1.0 + (h / k).powf(n));
        assert!((ph_inhibit(ph, 7.0, 6.0) - expected).abs() < 1e-12);
    }

    #[test]
    fn henry_constants_match_qsdsan_basis_and_temperature_correction() {
        let params = Adm1Params::default();
        let at_base = params.henry_constants(298.15);
        assert!((at_base[0] - 0.012479532).abs() < 1e-12);
        assert!((at_base[1] - 0.08959664).abs() < 1e-12);
        assert!((at_base[2] - 0.4203745).abs() < 1e-12);

        // Negative enthalpy of dissolution: higher temperature -> lower
        // solubility/Henry coefficient. Check exact Van't Hoff relation.
        let t = 308.15_f64;
        let hot = params.henry_constants(t);
        let factor_ch4 = (-14240.0_f64 / 8.3145 * (1.0 / 298.15 - 1.0 / t)).exp();
        assert!((hot[1] - 0.08959664 * factor_ch4).abs() < 1e-12);
        assert!(hot[1] < at_base[1]);
    }

    #[test]
    fn reaction_rates_match_qsdsan_adm1_oracle_at_initial_state() {
        // Oracle: QSDsan 1.5.5 ADM1() at the tutorial initial state
        // (T=308.15 K, Q=170 m3/d, V=850 m3, gas headspace ratio=0.1).
        // pH differs by ~4e-6 because QSDsan brentq uses xtol=1e-12.
        let config = tutorial_config();
        let rates = reaction_rates(&config.initial, &config.initial_gas, &config);
        assert!(
            (rates.ph - 8.344083437627047).abs() < 1e-4,
            "pH {}",
            rates.ph
        );
        let oracle: [f64; 22] = [
            0.0,
            0.20500000000000002,
            0.842,
            0.436,
            0.22641612922135945,
            0.8377958768626567,
            0.40882860309998137,
            0.17205964853485958,
            0.2211368407167004,
            0.18336379242741438,
            0.1781991935466582,
            0.34409008252545725,
            0.0062439999999999996,
            0.018634,
            0.006768,
            0.006516,
            0.002022,
            0.013544,
            0.005696,
            4.77488326038231e-5,
            1.4217801537500254,
            -20.815074700263285,
        ];
        for (i, expected) in oracle.into_iter().enumerate() {
            let tol = 1e-4 * expected.abs().max(1.0);
            assert!(
                (rates.processes[i] - expected).abs() <= tol,
                "process {i}: ours={} oracle={expected}",
                rates.processes[i]
            );
        }
        let henry = config.params.henry_constants(config.temperature_k);
        assert!((henry[0] - 0.011815003790401528).abs() < 1e-12);
        assert!((henry[1] - 0.07435898638853383).abs() < 1e-12);
        assert!((henry[2] - 0.3260507844149354).abs() < 1e-11);
    }

    #[test]
    fn rejects_zero_or_negative_time_step() {
        let config = tutorial_config();
        assert!(simulate_adm1(&config, 10.0, 0.0).is_err());
        assert!(simulate_adm1(&config, 10.0, -0.002).is_err());
        assert!(simulate_adm1(&config, f64::NAN, 0.002).is_err());
    }

    #[test]
    fn cancellation_stops_before_the_whole_run_finishes() {
        let config = tutorial_config();
        let error =
            simulate_adm1_with_cancel(&config, 10.0, 0.002, &|| true).expect_err("cancelled");
        assert!(matches!(error, Adm1Error::Cancelled));
    }

    #[test]
    fn tutorial_cstr_closes_cod_and_nitrogen() {
        let config = tutorial_config();
        let snapshot = simulate_adm1(&config, 10.0, 0.002).expect("simulation");
        assert!(snapshot.ph > 6.8 && snapshot.ph < 7.8, "pH {}", snapshot.ph);
        assert!(snapshot.gas_ch4_kmol > 0.0);
        assert!(
            snapshot.cod_balance.residual.abs() < 0.05,
            "COD residual {}",
            snapshot.cod_balance.residual
        );
        assert!(
            snapshot.nitrogen_balance.residual.abs() < 0.05,
            "N residual {}",
            snapshot.nitrogen_balance.residual
        );
        assert!(snapshot.effluent.cod() > 0.0);
        assert!(
            snapshot.effluent.values[S_AC] > 3.0 && snapshot.effluent.values[S_AC] < 10.0,
            "acetate {}",
            snapshot.effluent.values[S_AC]
        );
        assert!(
            snapshot.effluent.values[S_IN] > 1.0 && snapshot.effluent.values[S_IN] < 2.5,
            "S_IN {}",
            snapshot.effluent.values[S_IN]
        );
        assert!(
            snapshot.methane_fraction > 0.40 && snapshot.methane_fraction < 0.65,
            "CH4 fraction {}",
            snapshot.methane_fraction
        );
        assert!(
            snapshot.co2_fraction > 0.25 && snapshot.co2_fraction < 0.60,
            "CO2 fraction {}",
            snapshot.co2_fraction
        );
    }

    #[test]
    fn water_vapor_pressure_matches_saturation_at_35c() {
        let p = water_vapor_pressure_bar(35.0 + 273.15);
        assert!(p > 0.055 && p < 0.058, "p_vapor at 35C = {p} bar");
        let cold = water_vapor_pressure_bar(25.0 + 273.15);
        assert!(cold > 0.030 && cold < 0.034, "p_vapor at 25C = {cold} bar");
    }

    #[test]
    fn anaerobic_cstr_fixed_headspace_and_vapor_variants_are_finite() {
        let base = tutorial_config();
        let mut fixed = base.clone();
        fixed.fixed_headspace_pressure = true;
        fixed.headspace_pressure_bar = 1.013;
        fixed.include_water_vapor = true;
        let snapshot = simulate_adm1(&fixed, 2.0, 0.002).expect("fixed headspace");
        assert!(snapshot.biogas_m3_per_d.is_finite() && snapshot.biogas_m3_per_d >= 0.0);
        assert!(snapshot.effluent.values.iter().all(|v| v.is_finite()));
        // Fixed-headspace gas outflow follows ideal-gas production; it must
        // differ from the pipe-resistance baseline while remaining bounded.
        let baseline = simulate_adm1(&base, 2.0, 0.002).expect("baseline");
        assert!(
            (snapshot.biogas_m3_per_d - baseline.biogas_m3_per_d).abs() > 1.0e-6,
            "fixed headspace q_gas {} vs baseline {}",
            snapshot.biogas_m3_per_d,
            baseline.biogas_m3_per_d
        );
    }

    #[test]
    fn anaerobic_cstr_ph_control_and_retention_variants_take_effect() {
        let mut controlled = tutorial_config();
        controlled.ph_ctrl = Some(7.2);
        let snapshot = simulate_adm1(&controlled, 1.0, 0.002).expect("pH ctrl");
        assert!((snapshot.ph - 7.2).abs() < 1.0e-12);
        let free = simulate_adm1(&tutorial_config(), 1.0, 0.002).expect("free pH");
        assert!((snapshot.ph - free.ph).abs() > 1.0e-6);

        let mut retained = tutorial_config();
        retained.retained_components = (X_SU..=X_H2).collect();
        retained.retained_fraction = 0.95;
        let kept = simulate_adm1(&retained, 2.0, 0.002).expect("retained biomass");
        let control = simulate_adm1(&tutorial_config(), 2.0, 0.002).expect("control");
        let biomass = |s: &Adm1State| -> f64 { s.values[X_SU..=X_H2].iter().sum() };
        assert!(
            biomass(&kept.effluent) > biomass(&control.effluent),
            "retained biomass {} vs control {}",
            biomass(&kept.effluent),
            biomass(&control.effluent)
        );
    }

    #[test]
    fn anaerobic_cstr_algebraic_h2_variant_is_finite_and_positive() {
        let mut config = tutorial_config();
        config.algebraic_h2 = true;
        let snapshot = simulate_adm1(&config, 2.0, 0.002).expect("algebraic h2");
        assert!(snapshot.effluent.values.iter().all(|v| v.is_finite()));
        assert!(snapshot.effluent.values[S_H2] >= 0.0);
        assert!(snapshot.gas_ch4_kmol > 0.0);
        let baseline = simulate_adm1(&tutorial_config(), 2.0, 0.002).expect("baseline");
        assert!((snapshot.effluent.values[S_H2] - baseline.effluent.values[S_H2]).abs() > 1.0e-10);
    }
}
