//! Full-plant BSM2 coupling: primary clarifier, five ASM1 reactors, ten-layer
//! Takacs clarifier, thickener, ADM1 anaerobic digester, dewatering and
//! recycle storage, with BSM2 energy accounting.
//!
//! The waterline uses the same `aquapilot-engine` ASM1 solver as the rest of
//! V2. The primary clarifier and sludge-line units reuse the public BSM2 unit
//! equations in `aquapilot-model::bsm2_units`. The ADM1 core reuses the
//! deterministic `aquapilot-model::adm1` reactor with the public BSM2
//! ASM1-to-ADM1 feed mapping and ADM1-to-ASM1 return mapping. This is a
//! benchmark implementation, not a site calibration.

use aquapilot_domain::{PlantTopology, ReactorInitial, UnitKind};
use aquapilot_engine::{simulate, SimulationConfig, Simulator};
use aquapilot_model::adm1::{
    simulate_adm1, Adm1Config, Adm1Gas, Adm1Params, Adm1State, S_AA, S_AC, S_AN, S_BU, S_CAT,
    S_CH4, S_FA, S_H2, S_I, S_IC, S_IN, S_PRO, S_SU, S_VA, X_AA, X_AC, X_C, X_C4, X_CH, X_FA, X_H2,
    X_I, X_LI, X_PR, X_PRO, X_SU,
};
use aquapilot_model::bsm2_units::{
    ideal_separator, Bsm2Stream, PrimaryClarifier, PrimaryClarifierConfig, PrimaryClarifierOutput,
    RecycleStorage, SeparatorConfig, Q, SALK, SI, SNH, SNO, SO, SS, TEMP, TSS, XBA, XBH, XI, XND,
    XP, XS,
};
use aquapilot_model::Asm1Params;

pub const BSM2_Q_IN: f64 = 20648.361;
pub const BSM2_Q_INTERNAL: f64 = 61944.0;
pub const BSM2_QR: f64 = 20648.361;
pub const BSM2_QW: f64 = 300.0;
pub const BSM2_PRIMARY_VOLUME: f64 = 900.0;
pub const BSM2_AD_VOLUME: f64 = 3400.0;
pub const BSM2_AD_GAS_VOLUME: f64 = 300.0;
pub const BSM2_STORAGE_VOLUME: f64 = 160.0;
pub const BSM2_DO_SETPOINT: f64 = 2.0;

/// BSM2 public constant influent row (21 stream components), read from the
/// bundled BSD-3-Clause `bsm2-python` reference fixture.
pub fn bsm2_constant_influent() -> Bsm2Stream {
    let row = include_str!("../../../fixtures/reference/bsm2-python/constinfluent_bsm2.csv")
        .lines()
        .next()
        .expect("constant BSM2 influent fixture must contain a row");
    let values: Vec<f64> = row
        .split(',')
        .map(|value| value.parse::<f64>().expect("numeric BSM2 influent"))
        .collect();
    let mut stream = [0.0_f64; 21];
    for (i, value) in values.iter().skip(1).take(21).enumerate() {
        stream[i] = *value;
    }
    stream
}

#[derive(Debug, Clone, Default)]
pub struct Bsm2Flows {
    pub primary_underflow_m3_d: f64,
    pub thickener_underflow_m3_d: f64,
    pub dewatering_cake_m3_d: f64,
    pub external_recycle_m3_d: f64,
    pub internal_recycle_m3_d: f64,
    pub ras_m3_d: f64,
    pub waste_m3_d: f64,
}

#[derive(Debug, Clone, Default)]
pub struct Bsm2Energy {
    pub aeration_kwh_d: f64,
    pub pumping_kwh_d: f64,
    pub mixing_kwh_d: f64,
    pub total_kwh_d: f64,
    pub sludge_cake_kg_d: f64,
    pub methane_m3_d: f64,
}

#[derive(Debug, Clone)]
pub struct Bsm2FullPlantResult {
    pub effluent: Bsm2Stream,
    pub primary_overflow: Bsm2Stream,
    pub primary_underflow: Bsm2Stream,
    pub thickener_underflow: Bsm2Stream,
    pub thickener_overflow: Bsm2Stream,
    pub adm_feed: Bsm2Stream,
    pub adm_effluent: Bsm2Stream,
    pub dewatering_cake: Bsm2Stream,
    pub dewatering_reject: Bsm2Stream,
    pub storage_overflow: Bsm2Stream,
    pub external_recycle: Bsm2Stream,
    pub flows: Bsm2Flows,
    pub energy: Bsm2Energy,
    pub digester_ph: f64,
    pub digester_biogas_m3_d: f64,
    pub digester_methane_m3_d: f64,
    pub digester_methane_fraction: f64,
    pub final_effluent_composition: [f64; 13],
    pub final_effluent_tss: f64,
    pub final_effluent_q_m3_d: f64,
    pub controller_do4_mg_l: Option<f64>,
    pub controller_kla4_d_inv: Option<f64>,
    pub outer_iterations: usize,
}

fn mix_streams(a: &Bsm2Stream, b: &Bsm2Stream) -> Bsm2Stream {
    let qa = a[Q].max(0.0);
    let qb = b[Q].max(0.0);
    let q = qa + qb;
    if q <= 1e-12 {
        return [0.0; 21];
    }
    let mut out = [0.0; 21];
    for i in 0..21 {
        if i == Q {
            out[i] = q;
        } else {
            out[i] = (a[i] * qa + b[i] * qb) / q;
        }
    }
    out
}

fn engine_composition(stream: &Bsm2Stream) -> [f64; 13] {
    // Engine alkalinity is mg/L as CaCO3; BSM2 uses mol HCO3-/m3 (1 mol/m3
    // = 50 mg/L as CaCO3).
    [
        stream[SI],
        stream[SS],
        stream[XI],
        stream[XS],
        stream[XBH],
        stream[XBA],
        stream[XP],
        stream[SO],
        stream[SNO],
        stream[SNH],
        stream[aquapilot_model::bsm2_units::SND],
        stream[XND],
        stream[SALK] * 50.0,
    ]
}

fn engine_effluent_stream(
    effluent: &aquapilot_engine::EffluentSnapshot,
    temp_c: f64,
) -> Bsm2Stream {
    let mut stream = [0.0; 21];
    stream[..13].copy_from_slice(&effluent.composition);
    stream[SALK] /= 50.0;
    stream[TSS] = effluent.ss;
    stream[Q] = effluent.flow_m3_h * 24.0;
    stream[TEMP] = temp_c;
    stream
}

fn engine_waste_stream(waste: &aquapilot_engine::sim::WasteSnapshot, temp_c: f64) -> Bsm2Stream {
    let mut stream = [0.0; 21];
    stream[..13].copy_from_slice(&waste.composition);
    stream[SALK] /= 50.0;
    stream[TSS] = waste.ss;
    stream[Q] = waste.flow_m3_h * 24.0;
    stream[TEMP] = temp_c;
    stream
}

/// Official BSM2 reactor initial states (asm1init_bsm2.py), ASM1 canonical
/// order plus alkalinity converted to engine mg/L as CaCO3.
const BSM2_REACTOR_INITIAL: [[f64; 13]; 5] = [
    [
        28.0643,
        3.0503,
        1532.3,
        63.0433,
        2245.1,
        166.6699,
        964.8992,
        0.0093,
        3.9350,
        6.8924,
        0.9580,
        3.8453,
        5.4213 * 50.0,
    ],
    [
        28.0643,
        1.3412,
        1532.3,
        58.8579,
        2245.4,
        166.5512,
        965.6805,
        0.00010907,
        2.2207,
        7.2028,
        0.6862,
        3.7424,
        5.5659 * 50.0,
    ],
    [
        28.0643,
        0.9553,
        1532.3,
        46.2983,
        2246.8,
        167.3077,
        967.2442,
        0.4663,
        5.5141,
        3.4247,
        0.6513,
        3.1405,
        5.0608 * 50.0,
    ],
    [
        28.0643,
        0.7806,
        1532.3,
        37.3881,
        2245.6,
        167.8339,
        968.8072,
        1.4284,
        8.4066,
        0.6922,
        0.6094,
        2.6815,
        4.6590 * 50.0,
    ],
    [
        28.0643,
        0.6734,
        1532.3,
        31.9144,
        2242.1,
        167.8482,
        970.3678,
        1.3748,
        9.1948,
        0.1585,
        0.5594,
        2.3926,
        4.5646 * 50.0,
    ],
];

fn reactor_initial(composition: [f64; 13]) -> ReactorInitial {
    let cod = composition[0..7].iter().sum();
    ReactorInitial {
        cod,
        nh4_n: composition[9],
        no3_n: composition[8],
        tp: 0.0,
        dissolved_oxygen: composition[7],
        alkalinity: composition[12],
        mlss: composition[0..7].iter().sum::<f64>() * 0.75,
        temperature_c: 14.8581,
        composition: Some(composition),
    }
}

fn build_waterline_topology(
    base: &PlantTopology,
    primary_overflow: &Bsm2Stream,
    q_primary_overflow_m3_d: f64,
) -> PlantTopology {
    let mut topology = base.clone();
    let q_po_h = q_primary_overflow_m3_d / 24.0;
    let q_ras_h = BSM2_QR / 24.0;
    let q_int_h = BSM2_Q_INTERNAL / 24.0;
    let q_w_h = BSM2_QW / 24.0;
    let q_fwd_h = q_po_h + q_ras_h + q_int_h;
    let q_settler_h = q_po_h + q_ras_h;
    let q_clr_out_h = q_po_h - q_w_h;

    for unit in topology.units.iter_mut() {
        let id = unit.id.as_str();
        if id == "in" {
            if let UnitKind::Influent {
                flow_m3_h,
                water,
                composition,
            } = &mut unit.kind
            {
                *flow_m3_h = q_po_h;
                water.cod = primary_overflow[0..7].iter().sum();
                water.nh4_n = primary_overflow[SNH];
                water.no3_n = primary_overflow[SNO];
                water.tp = 0.0;
                water.ss = primary_overflow[TSS];
                water.alkalinity = primary_overflow[SALK] * 50.0;
                water.dissolved_oxygen = primary_overflow[SO];
                water.temperature_c = primary_overflow[TEMP];
                *composition = Some(engine_composition(primary_overflow));
            }
        } else if matches!(id, "anx1" | "anx2") {
            if let UnitKind::Anoxic { initial, .. } = &mut unit.kind {
                let idx = if id == "anx1" { 0 } else { 1 };
                *initial = reactor_initial(BSM2_REACTOR_INITIAL[idx]);
            }
        } else if matches!(id, "aer1" | "aer2" | "aer3") {
            if let UnitKind::Aerobic {
                initial,
                kla_h,
                do_setpoint,
                ..
            } = &mut unit.kind
            {
                let idx = match id {
                    "aer1" => 2,
                    "aer2" => 3,
                    _ => 4,
                };
                // v0.2.8: external plant controller below sets the actual KLa
                // every minute; local controller is disabled.
                let _ = idx;
                *initial = reactor_initial(BSM2_REACTOR_INITIAL[idx]);
                *do_setpoint = 0.0;
                *kla_h = match id {
                    "aer1" => 120.0 / 24.0,
                    "aer2" => 120.0 / 24.0,
                    _ => 60.0 / 24.0,
                };
            }
        } else if id == "clr" {
            // Keep the BSM2 Takacs parameterisation already embedded in the fixture.
            if let UnitKind::Clarifier {
                area_m2,
                depth_m,
                layers,
                feed_layer,
                ..
            } = &mut unit.kind
            {
                *area_m2 = 1500.0;
                *depth_m = 4.0;
                *layers = 10;
                *feed_layer = 5;
            }
        }
    }

    for conn in topology.connections.iter_mut() {
        let cid = conn.id.as_str();
        match cid {
            "in-anx1" => conn.flow_m3_h = Some(q_po_h),
            "ras" => conn.flow_m3_h = Some(q_ras_h),
            "internal" => conn.flow_m3_h = Some(q_int_h),
            "anx1-anx2" | "anx2-aer1" | "aer1-aer2" | "aer2-aer3" => conn.flow_m3_h = Some(q_fwd_h),
            "aer3-clr" => conn.flow_m3_h = Some(q_settler_h),
            "clr-out" => conn.flow_m3_h = Some(q_clr_out_h),
            "was" => conn.flow_m3_h = Some(q_w_h),
            _ => {}
        }
    }
    topology
}

struct Bsm2OxygenController {
    integral: f64,
    prev_signal: f64,
    prev_lim: f64,
    sensor: [f64; 2],
    actuator: f64,
    initialised: bool,
}

impl Bsm2OxygenController {
    fn new() -> Self {
        Self {
            // aerationcontrolinit.SO4INTSTATE + SO4AWSTATE
            integral: -321.7493546935257 + 379.05091041032915,
            prev_signal: 0.0,
            prev_lim: 0.0,
            sensor: [0.0, 0.0],
            actuator: 201.3015557168598,
            initialised: false,
        }
    }

    fn first_order(state: &mut f64, input: f64, dt_d: f64, tau_d: f64) {
        if tau_d <= 0.0 {
            *state = input;
        } else {
            *state = input + (*state - input) * (-dt_d / tau_d).exp();
        }
    }

    fn update(&mut self, do4: f64, dt_d: f64) -> f64 {
        let tau_so4 = (1.0 / 60.0 / 24.0) / 3.89;
        let mut x = do4;
        Self::first_order(&mut self.sensor[0], x, dt_d, tau_so4);
        x = self.sensor[0];
        Self::first_order(&mut self.sensor[1], x, dt_d, tau_so4);
        let measured = self.sensor[1].clamp(0.0, 10.0);

        let error = 25.0 * (BSM2_DO_SETPOINT - measured);
        let t_i = 0.002;
        let t_t = 0.001;
        self.integral += error / t_i * dt_d;
        self.integral += (self.prev_lim - self.prev_signal) / t_t * dt_d;
        let raw = error + self.integral + 120.0;
        self.prev_signal = raw;
        let saturated = raw.clamp(0.0, 360.0);
        self.prev_lim = saturated;

        let tau_kla = (4.0 / 60.0 / 24.0) / 3.89;
        if !self.initialised {
            self.initialised = true;
            self.actuator = saturated;
        } else {
            Self::first_order(&mut self.actuator, saturated, dt_d, tau_kla);
        }
        self.actuator.clamp(0.0, 360.0)
    }
}

struct WaterlineResult {
    effluent: Bsm2Stream,
    effluent_composition: [f64; 13],
    effluent_tss: f64,
    effluent_q_m3_d: f64,
    waste: Option<Bsm2Stream>,
    do4: Option<f64>,
    kla4: Option<f64>,
}

fn run_waterline(
    base: &PlantTopology,
    primary_overflow: &Bsm2Stream,
    duration_days: f64,
    closed_loop: bool,
) -> WaterlineResult {
    let q_po_d = primary_overflow[Q];
    let topology = build_waterline_topology(base, primary_overflow, q_po_d);
    let temp_c = primary_overflow[TEMP];
    let params = Asm1Params::bsm1_15c();
    let config = SimulationConfig {
        dt_min: 1.0,
        duration_min: duration_days * 1440.0,
    };

    if !closed_loop {
        let snapshot = simulate(&topology, config, params).expect("BSM2 waterline simulation");
        let waste = snapshot
            .waste
            .as_ref()
            .map(|waste| engine_waste_stream(waste, temp_c));
        return WaterlineResult {
            effluent: engine_effluent_stream(&snapshot.effluent, temp_c),
            effluent_composition: snapshot.effluent.composition,
            effluent_tss: snapshot.effluent.ss,
            effluent_q_m3_d: snapshot.effluent.flow_m3_h * 24.0,
            waste,
            do4: snapshot
                .reactors
                .get(3)
                .map(|reactor| reactor.dissolved_oxygen),
            kla4: None,
        };
    }

    let mut simulator = Simulator::new(&topology, config, params).expect("BSM2 simulator");
    let mut controller = Bsm2OxygenController::new();
    let dt_d = 1.0 / 1440.0;
    let steps = (duration_days * 1440.0).round() as usize;
    for _ in 0..steps {
        let do4 = simulator.reactor_so(3).unwrap_or(0.0);
        let kla4_d = controller.update(do4, dt_d);
        let kla4_h = kla4_d / 24.0;
        simulator.set_reactor_kla_h(2, kla4_h);
        simulator.set_reactor_kla_h(3, kla4_h);
        simulator.set_reactor_kla_h(4, 0.5 * kla4_h);
        simulator.step().expect("step BSM2 closed-loop simulation");
    }
    let snapshot = simulator.snapshot();
    let waste = snapshot
        .waste
        .as_ref()
        .map(|waste| engine_waste_stream(waste, temp_c));
    WaterlineResult {
        effluent: engine_effluent_stream(&snapshot.effluent, temp_c),
        effluent_composition: snapshot.effluent.composition,
        effluent_tss: snapshot.effluent.ss,
        effluent_q_m3_d: snapshot.effluent.flow_m3_h * 24.0,
        waste,
        do4: snapshot
            .reactors
            .get(3)
            .map(|reactor| reactor.dissolved_oxygen),
        kla4: Some(controller.actuator),
    }
}

fn primary_clarifier_steady(inlet: &Bsm2Stream, days: f64) -> PrimaryClarifierOutput {
    let initial: Bsm2Stream = [
        28.0670, 59.0473, 94.3557, 356.8434, 50.8946, 0.0946, 0.6531, 0.0175, 0.1174, 34.9215,
        5.5457, 15.8132, 7.6965, 377.1311, 2.1086e4, 14.8581, 0.0, 0.0, 0.0, 0.0, 0.0,
    ];
    let mut clarifier = PrimaryClarifier::new(PrimaryClarifierConfig::default(), initial);
    let mut out = clarifier.step(15.0 / 1440.0, inlet);
    let steps = (days * 96.0).round() as usize;
    for _ in 0..steps {
        out = clarifier.step(15.0 / 1440.0, inlet);
    }
    out
}

fn bsm2_digester_initial() -> Adm1State {
    let mut values = [0.0; 26];
    let init = [
        S_SU, S_AA, S_FA, S_VA, S_BU, S_PRO, S_AC, S_H2, S_CH4, S_IC, S_IN, S_I, X_C, X_CH, X_PR,
        X_LI, X_SU, X_AA, X_FA, X_C4, X_PRO, X_AC, X_H2, X_I,
    ];
    let init_values = [
        0.0124,
        0.0055,
        0.1074,
        0.0123,
        0.0140,
        0.0176,
        0.0893,
        2.5055e-7,
        0.0555,
        0.0951 * 12.0, // kmol C/m3 -> kg C/m3 for the ADM1 core
        0.0945 * 14.0, // kmol N/m3 -> kg N/m3 for the ADM1 core
        0.1309,
        0.1079,
        0.0205,
        0.0842,
        0.0436,
        0.3122,
        0.9317,
        0.3384,
        0.3258,
        0.1011,
        0.6772,
        0.2848,
        17.2162,
    ];
    for (idx, value) in init.iter().zip(init_values.iter()) {
        values[*idx] = *value;
    }
    values[S_CAT] = 0.04;
    values[S_AN] = 0.02;
    Adm1State::new(values)
}

/// Map an ASM1 stream (mg/L plus TSS/Q/T) to the 26-component ADM1 state used
/// by the existing IWA ADM1 core. This follows the public BSM2 interface
/// stoichiometry (COD demand removal, N-limited proteins, 0.68 degradable
/// biomass split, inert XI/XP passthrough) without depending on Python.
fn asm_to_adm_feed(stream: &Bsm2Stream) -> Adm1State {
    let mut y = [0.0_f64; 13];
    for i in 0..13 {
        y[i] = stream[i].max(0.0);
    }
    let codequiv = 40.0 / 14.0;
    let fnaa = 0.007 * 14.0;
    let fnbac = 0.08 / 14.0 * 14.0;
    let fxni = 0.06 / 14.0 * 14.0;
    let frlixs = 0.7;
    let frlibac = 0.4;
    let frxs_adm = 0.68;

    // 1. Remove COD demand of oxygen/nitrate from SS -> XS -> XBH -> XBA.
    let mut demand = y[SO] + codequiv * y[SNO];
    if demand > 0.0 {
        let take = demand.min(y[SS]);
        y[SS] -= take;
        demand -= take;
    }
    if demand > 0.0 {
        let take = demand.min(y[XS]);
        y[XS] -= take;
        demand -= take;
    }
    if demand > 0.0 {
        let take = demand.min(y[XBH]);
        y[XBH] -= take;
        y[SNH] += take * fnbac;
        demand -= take;
    }
    if demand > 0.0 {
        let take = demand.min(y[XBA]);
        y[XBA] -= take;
        y[SNH] += take * fnbac;
    }

    // 2. SS -> S_aa while SND is available; remainder becomes S_su.
    let sorgn = y[10] / fnaa;
    let (saa, ssu) = if sorgn >= y[SS] {
        let saa = y[SS];
        y[10] -= y[SS] * fnaa;
        y[SS] = 0.0;
        (saa, 0.0)
    } else {
        let saa = sorgn;
        let ssu = (y[SS] - sorgn).max(0.0);
        y[SS] -= sorgn;
        y[10] = 0.0;
        (saa, ssu)
    };
    let _ = ssu;

    // 3. XS -> X_pr while XND is available; remainder splits into X_ch / X_li.
    let xorgn = y[11] / fnaa;
    let mut xch = 0.0;
    let mut xli = 0.0;
    let xpr = if xorgn >= y[XS] {
        let xpr = y[XS];
        y[11] -= y[XS] * fnaa;
        y[XS] = 0.0;
        xpr
    } else {
        let xpr = xorgn;
        let remainder = y[XS] - xorgn;
        xli = frlixs * remainder;
        xch = (1.0 - frlixs) * remainder;
        y[11] = 0.0;
        y[XS] = 0.0;
        xpr
    };

    // 4. Biomass -> X_pr + X_i, remaining COD -> X_ch/X_li.
    let biomass = y[XBH] + y[XBA];
    let biomass_nobio = biomass * (1.0 - frxs_adm);
    let biomass_bion = (biomass * fnbac - biomass_nobio * fxni).max(0.0);
    let mut xpr2 = 0.0;
    let mut xch2 = 0.0;
    let mut xli2 = 0.0;
    if biomass > 0.0 {
        let bion_protein = (biomass_bion / fnaa).min(biomass - biomass_nobio);
        xpr2 = bion_protein;
        let mut remainder = biomass - biomass_nobio - bion_protein;
        if remainder > 0.0 {
            let extra_n = (y[11] / fnaa).min(remainder);
            xpr2 += extra_n;
            y[11] -= extra_n * fnaa;
            remainder -= extra_n;
            xch2 = (1.0 - frlibac) * remainder;
            xli2 = frlibac * remainder;
        }
        // If XND was more than needed, leave the excess as XND in the feed.
    }

    // 5. Inerts and SI pass through; N pools are converted to kmol N/m3.
    let inert_x = y[XI] + y[XP];
    let si = y[SI] + 0.0;
    let xnd_feed = y[11].max(0.0);
    let snd_feed = y[10].max(0.0);
    let snh_feed = y[SNH].max(0.0);
    let sin_kg = (snh_feed + snd_feed + xnd_feed) / 1000.0;

    let mut values = [0.0; 26];
    values[S_SU] = ssu / 1000.0;
    values[S_AA] = saa / 1000.0;
    values[S_I] = si.max(0.0) / 1000.0;
    values[S_IN] = sin_kg.max(0.0);
    values[X_CH] = (xch + xch2) / 1000.0;
    values[X_PR] = (xpr + xpr2) / 1000.0;
    values[X_LI] = (xli + xli2) / 1000.0;
    values[X_I] = biomass_nobio / 1000.0 + inert_x / 1000.0;
    values[X_C] = 0.0;
    let ic_kmol = (stream[SALK] / 1000.0).max(0.005);
    values[S_IC] = ic_kmol * 12.0;
    values[S_CAT] = ic_kmol + 0.01;
    values[S_AN] = 0.01;
    values[S_VA] = 0.0;
    values[S_BU] = 0.0;
    values[S_PRO] = 0.0;
    values[S_AC] = 0.0;
    values[S_FA] = 0.0;
    values[S_H2] = 0.0;
    values[S_CH4] = 0.0;
    values[X_SU] = 0.0;
    values[X_AA] = 0.0;
    values[X_FA] = 0.0;
    values[X_C4] = 0.0;
    values[X_PRO] = 0.0;
    values[X_AC] = 0.0;
    values[X_H2] = 0.0;
    Adm1State::new(values)
}

/// Map the 26-component ADM1 effluent back to an ASM1 return stream.
fn adm_to_asm_effluent(
    effluent: &Adm1State,
    flow_m3_d: f64,
    temp_c: f64,
    ph: f64,
    digester_temp_k: f64,
) -> Bsm2Stream {
    let v = &effluent.values;
    let fnbac = 0.08;
    let fxni = 0.06;
    let fnxc: f64 = 0.0376;
    let fnaa: f64 = 0.098;
    let frxs_as = 0.79;

    let biomass = 1000.0 * (v[X_SU] + v[X_AA] + v[X_FA] + v[X_C4] + v[X_PRO] + v[X_AC] + v[X_H2]);
    let biomass_nobio = biomass * (1.0 - frxs_as);
    let biomass_bion = (biomass * fnbac - biomass_nobio * fxni).max(0.0);
    let xp = biomass_nobio.max(0.0);
    let xstemp: f64 = biomass_bion / fnxc.max(1e-9);
    let xs = (v[X_C] + v[X_CH] + v[X_PR] + v[X_LI]) * 1000.0
        + biomass.min(1000.0 * (v[X_C] + v[X_CH] + v[X_PR] + v[X_LI]))
        + (biomass - biomass_nobio - xstemp).max(0.0);
    let xi = v[X_I] * 1000.0;
    let si = v[S_I] * 1000.0;
    let ss = (v[S_SU] + v[S_AA] + v[S_FA] + v[S_VA] + v[S_BU] + v[S_PRO] + v[S_AC]) * 1000.0;
    let snh = (v[S_IN] * 1000.0).max(0.0);
    let snd = fnaa * v[S_AA] * 1000.0;
    let xnd = fnxc * (v[X_C] + v[X_PR]) * 1000.0 + fnaa * v[S_AA] * 1000.0;
    let tss = 0.75 * (xi + xs + xp);

    let mut stream = [0.0; 21];
    stream[SI] = si;
    stream[SS] = ss;
    stream[XI] = xi;
    stream[XS] = xs;
    stream[XBH] = 0.0;
    stream[XBA] = 0.0;
    stream[XP] = xp;
    stream[SO] = 0.0;
    stream[SNO] = 0.0;
    stream[SNH] = snh;
    stream[aquapilot_model::bsm2_units::SND] = snd;
    stream[XND] = xnd;
    // ADM2ASM charge balance (bsm2-python adm2asm): output S_ALK in mol
    // HCO3-/m3 from the acid-base speciation of VFAs, IC, ammonia and nitrate.
    let t_base_k = 298.15_f64;
    let r_bar_l_per_mol_k = 0.083145_f64;
    let factor = (1.0 / t_base_k - 1.0 / digester_temp_k) / (100.0 * r_bar_l_per_mol_k);
    let pk_a_va = 4.86_f64 - (208.0_f64 * factor).exp().log10();
    let pk_a_bu = 4.82_f64 - (160.0_f64 * factor).exp().log10();
    let pk_a_pro = 4.88_f64 - (112.0_f64 * factor).exp().log10();
    let pk_a_ac = 4.76_f64 - (64.0_f64 * factor).exp().log10();
    let pk_a_co2 = 6.35_f64 - (7646.0_f64 * factor).exp().log10();
    let pk_a_in = 9.25_f64 - (51965.0_f64 * factor).exp().log10();
    let alfa_va = -1.0 / 208.0 / (1.0 + 10.0_f64.powf(pk_a_va - ph));
    let alfa_bu = -1.0 / 160.0 / (1.0 + 10.0_f64.powf(pk_a_bu - ph));
    let alfa_pro = -1.0 / 112.0 / (1.0 + 10.0_f64.powf(pk_a_pro - ph));
    let alfa_ac = -1.0 / 64.0 / (1.0 + 10.0_f64.powf(pk_a_ac - ph));
    let alfa_co2 = -1.0 / (1.0 + 10.0_f64.powf(pk_a_co2 - ph));
    let alfa_in = 10.0_f64.powf(pk_a_in - ph) / (1.0 + 10.0_f64.powf(pk_a_in - ph));
    let alfa_nh = 1.0 / 14000.0;
    let alfa_no = -1.0 / 14000.0;
    let alfa_alk = -0.001;
    let charge_numerator = v[S_VA] * alfa_va
        + v[S_BU] * alfa_bu
        + v[S_PRO] * alfa_pro
        + v[S_AC] * alfa_ac
        + (v[S_IC] / 12.0) * alfa_co2
        + (v[S_IN] / 14.0) * alfa_in
        - stream[SNO] * alfa_no
        - stream[SNH] * alfa_nh;
    stream[SALK] = (charge_numerator / alfa_alk).clamp(0.0, 50.0);
    stream[TSS] = tss;
    stream[Q] = flow_m3_d;
    stream[TEMP] = temp_c;
    stream
}

/// Run the coupled BSM2 full plant at constant public influent. `outer_iterations`
/// closes the external recycle (thickener overflow + storage bypass) around the
/// primary clarifier and waterline.
pub fn simulate_bsm2_full_plant(
    base: &PlantTopology,
    duration_days: f64,
    outer_iterations: usize,
) -> Bsm2FullPlantResult {
    let raw = bsm2_constant_influent();
    let temp_c = raw[TEMP];
    let mut recycle = [0.0; 21];
    let mut primary_overflow = [0.0; 21];
    let mut primary_underflow = [0.0; 21];
    let mut final_water = None;
    let mut final_thickener = ([0.0; 21], [0.0; 21]);
    let mut final_adm_feed = [0.0; 21];
    let mut final_adm_eff = [0.0; 21];
    let mut final_cake = [0.0; 21];
    let mut final_reject = [0.0; 21];
    let mut final_storage = [0.0; 21];
    let mut final_external = [0.0; 21];
    let mut final_ph = 7.0;
    let mut final_biogas = 0.0;
    let mut final_methane = 0.0;
    let mut final_methane_fraction = 0.0;

    let iterations = outer_iterations.max(1);
    for _ in 0..iterations {
        let inlet = mix_streams(&raw, &recycle);
        let primary = primary_clarifier_steady(&inlet, 60.0);
        primary_overflow = primary.overflow;
        primary_underflow = primary.underflow;
        let water = run_waterline(base, &primary_overflow, duration_days, false);
        let waste = water.waste.expect("BSM2 waterline must produce WAS");

        // Sludge line + recycle.
        let (th_uf, th_of) = ideal_separator(&waste, &SeparatorConfig::thickener());
        let adm_feed_stream = mix_streams(&primary_underflow, &th_uf);
        let feed_state = asm_to_adm_feed(&adm_feed_stream);
        let flow = adm_feed_stream[Q].max(1.0);
        // BSM2 steady-state fixture compatibility: the bundled reference
        // row was generated with the pre-QSDsan gas-transfer constants.
        // AquaPilot's default ADM1 path uses the corrected Henry/Van't Hoff
        // and implicit transfer; only this fixture opts into the legacy path.
        let adm_params = Adm1Params {
            kh_h2: 0.001,
            kh_ch4: 0.001,
            kh_co2: 0.035,
            kh_h2_dh: 0.0,
            kh_ch4_dh: 0.0,
            kh_co2_dh: 0.0,
            ..Adm1Params::default()
        };
        let config = Adm1Config {
            volume_m3: BSM2_AD_VOLUME,
            flow_m3_per_d: flow,
            temperature_k: 35.0 + 273.15,
            gas_volume_ratio: BSM2_AD_GAS_VOLUME / BSM2_AD_VOLUME,
            pipe_resistance_m3_per_d_bar: 5.0e4,
            external_pressure_bar: 1.013,
            legacy_gas_transfer: true,
            fixed_headspace_pressure: false,
            headspace_pressure_bar: 1.013,
            include_water_vapor: false,
            ph_ctrl: None,
            algebraic_h2: false,
            retained_fraction: 0.0,
            retained_components: Vec::new(),
            feed: feed_state,
            initial: bsm2_digester_initial(),
            initial_gas: Adm1Gas {
                h2: 3.9e-9,
                ch4: 0.00254,
                ic: 0.00137,
            },
            params: adm_params,
        };
        let snapshot = simulate_adm1(&config, 80.0, 0.01).expect("BSM2 ADM1 simulation");
        let adm_eff =
            adm_to_asm_effluent(&snapshot.effluent, flow, temp_c, snapshot.ph, 35.0 + 273.15);
        let (cake, reject) = ideal_separator(&adm_eff, &SeparatorConfig::dewatering());

        let storage_initial: Bsm2Stream = [
            140.1528, 260.0720, 363.7842, 57.1637, 0.0, 0.0, 13.7743, 0.0, 0.0, 1568.5, 0.4786,
            2.2039, 106.8816, 326.0416, 0.0, 14.8581, 0.0, 0.0, 0.0, 0.0, 0.0,
        ];
        let mut storage = RecycleStorage::new(BSM2_STORAGE_VOLUME, storage_initial, 80.0);
        let mut storage_bypass = [0.0; 21];
        for _ in 0..(60 * 96) {
            let (_outlet, bypass) = storage.step(15.0 / 1440.0, &reject, 0.0);
            storage_bypass = bypass;
        }
        let storage_overflow = storage_bypass;
        recycle = mix_streams(&th_of, &storage_overflow);

        final_water = Some(water);
        final_thickener = (th_uf, th_of);
        final_adm_feed = adm_feed_stream;
        final_adm_eff = adm_eff;
        final_cake = cake;
        final_reject = reject;
        final_storage = storage_overflow;
        final_external = recycle;
        final_ph = snapshot.ph;
        final_biogas = snapshot.biogas_m3_per_d;
        final_methane = snapshot.methane_m3_per_d;
        final_methane_fraction = snapshot.methane_fraction;
    }

    let water = final_water.expect("at least one outer iteration");
    let flows = Bsm2Flows {
        primary_underflow_m3_d: primary_underflow[Q],
        thickener_underflow_m3_d: final_thickener.0[Q],
        dewatering_cake_m3_d: final_cake[Q],
        external_recycle_m3_d: final_external[Q],
        internal_recycle_m3_d: BSM2_Q_INTERNAL,
        ras_m3_d: BSM2_QR,
        waste_m3_d: BSM2_QW,
    };

    let kla_d: [f64; 5] = [0.0, 0.0, 120.0, 120.0, 60.0];
    let volumes = [1500.0, 1500.0, 3000.0, 3000.0, 3000.0];
    let aeration_kwh_d = 8.0 / (1.8 * 1000.0) * (0..5).map(|i| volumes[i] * kla_d[i]).sum::<f64>();
    let pumping_kwh_d = 0.004 * BSM2_Q_INTERNAL
        + 0.008 * BSM2_QR
        + 0.05 * BSM2_QW
        + 0.075 * flows.primary_underflow_m3_d
        + 0.060 * flows.thickener_underflow_m3_d
        + 0.004 * flows.dewatering_cake_m3_d;
    let mixing_kwh_d = 0.005
        * ((0..5)
            .filter(|&i| kla_d[i] < 20.0)
            .map(|i| volumes[i])
            .sum::<f64>()
            + BSM2_AD_VOLUME);
    let sludge_cake_kg_d = 0.75
        * (final_cake[XI] + final_cake[XS] + final_cake[XBH] + final_cake[XBA] + final_cake[XP])
        * final_cake[Q]
        / 1000.0;

    Bsm2FullPlantResult {
        effluent: water.effluent,
        primary_overflow,
        primary_underflow,
        thickener_underflow: final_thickener.0,
        thickener_overflow: final_thickener.1,
        adm_feed: final_adm_feed,
        adm_effluent: final_adm_eff,
        dewatering_cake: final_cake,
        dewatering_reject: final_reject,
        storage_overflow: final_storage,
        external_recycle: final_external,
        flows,
        energy: Bsm2Energy {
            aeration_kwh_d,
            pumping_kwh_d,
            mixing_kwh_d,
            total_kwh_d: aeration_kwh_d + pumping_kwh_d + mixing_kwh_d,
            sludge_cake_kg_d,
            methane_m3_d: final_methane,
        },
        digester_ph: final_ph,
        digester_biogas_m3_d: final_biogas,
        digester_methane_m3_d: final_methane,
        digester_methane_fraction: final_methane_fraction,
        final_effluent_composition: water.effluent_composition,
        final_effluent_tss: water.effluent_tss,
        final_effluent_q_m3_d: water.effluent_q_m3_d,
        controller_do4_mg_l: water.do4,
        controller_kla4_d_inv: water.kla4,
        outer_iterations: iterations,
    }
}

/// Closed-loop BSM2 waterline trajectory sampled for time-series evaluation
/// (95th percentiles, violation days/occasions, flow-weighted averages).
#[derive(Debug, Clone)]
pub struct Bsm2ClosedLoopSeries {
    pub streams: Vec<Bsm2Stream>,
    pub risk_inputs: Vec<crate::bsm2_risk::Bsm2RiskInputs>,
    pub final_do4: f64,
    pub final_kla4_d_inv: f64,
}

/// Run the default PI DO controller on the BSM2 waterline and collect
/// effluent streams every `sample_interval_days`.
pub fn simulate_bsm2_closed_loop_series(
    base: &PlantTopology,
    days: f64,
    sample_interval_days: f64,
) -> Bsm2ClosedLoopSeries {
    let raw = bsm2_constant_influent();
    let temp_c = raw[TEMP];
    let primary = primary_clarifier_steady(&raw, 60.0);
    let q_po_d = primary.overflow[Q];
    let topology = build_waterline_topology(base, &primary.overflow, q_po_d);
    let config = SimulationConfig {
        dt_min: 1.0,
        duration_min: days * 1440.0,
    };
    let params = Asm1Params::bsm1_15c();
    let mut simulator = Simulator::new(&topology, config, params).expect("BSM2 simulator");
    let mut controller = Bsm2OxygenController::new();
    let dt_d = 1.0 / 1440.0;
    let steps = (days * 1440.0).round() as usize;
    let sample_steps = ((sample_interval_days * 1440.0).round() as usize).max(1);
    let mut streams = Vec::new();
    let mut risk_inputs = Vec::new();
    for step in 0..steps {
        let do4 = simulator.reactor_so(3).unwrap_or(0.0);
        let kla4_d = controller.update(do4, dt_d);
        let kla4_h = kla4_d / 24.0;
        simulator.set_reactor_kla_h(2, kla4_h);
        simulator.set_reactor_kla_h(3, kla4_h);
        simulator.set_reactor_kla_h(4, 0.5 * kla4_h);
        simulator.step().expect("step BSM2 closed-loop simulation");
        if (step + 1).is_multiple_of(sample_steps) {
            let snapshot = simulator.snapshot();
            streams.push(engine_effluent_stream(&snapshot.effluent, temp_c));
            risk_inputs.push(crate::bsm2_risk::Bsm2RiskInputs::from_snapshot(
                &snapshot, &raw,
            ));
        }
    }
    let snapshot = simulator.snapshot();
    if streams.is_empty() || !steps.is_multiple_of(sample_steps) {
        streams.push(engine_effluent_stream(&snapshot.effluent, temp_c));
        risk_inputs.push(crate::bsm2_risk::Bsm2RiskInputs::from_snapshot(
            &snapshot, &raw,
        ));
    }
    Bsm2ClosedLoopSeries {
        streams,
        risk_inputs,
        final_do4: snapshot
            .reactors
            .get(3)
            .map(|reactor| reactor.dissolved_oxygen)
            .unwrap_or(0.0),
        final_kla4_d_inv: controller.actuator,
    }
}

/// Closed-loop default DO controller check on the BSM2 waterline using the
/// public BSM2 PI constants and 1-minute sensor/actuator time constants.
pub fn simulate_bsm2_closed_loop_controller(
    base: &PlantTopology,
    days: f64,
) -> (Bsm2Stream, f64, f64) {
    let raw = bsm2_constant_influent();
    let primary = primary_clarifier_steady(&raw, 60.0);
    let result = run_waterline(base, &primary.overflow, days, true);
    (
        result.effluent,
        result.do4.unwrap_or(0.0),
        result.kla4.unwrap_or(0.0),
    )
}
