use aquapilot_domain::{PlantTopology, ReactorKind, UnitId};
use aquapilot_model::settler::{
    step_clarifier, ClarifierOutput, ClarifierState, ClarifierStepInput,
};
use aquapilot_model::{reaction_rates, Asm1Params, Asm1State};
use serde::Serialize;

use crate::adaptive::{rk45_integrate, Rk45Options};
use crate::compile::{CompiledPlant, EffluentSource, InflowSource};
use crate::error::EngineError;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SimulationConfig {
    pub dt_min: f64,
    pub duration_min: f64,
}

impl Default for SimulationConfig {
    fn default() -> Self {
        Self {
            dt_min: 1.0,
            duration_min: 1440.0,
        }
    }
}

impl SimulationConfig {
    fn validate(&self) -> Result<(), EngineError> {
        if !self.dt_min.is_finite() || self.dt_min <= 0.0 || self.dt_min > 1.0 {
            return Err(EngineError::InvalidConfig(
                "dt_min must be finite and in (0, 1] min".to_owned(),
            ));
        }
        if !self.duration_min.is_finite() || self.duration_min <= 0.0 {
            return Err(EngineError::InvalidConfig(
                "duration_min must be finite and positive".to_owned(),
            ));
        }
        Ok(())
    }
}

/// Selectable ASM1 reactor integrator. `FixedStep` preserves the original
/// production path bit-for-bit; `AdaptiveRk45` runs embedded 5(4) error
/// control inside each outer step while clarifiers/controllers keep the
/// existing operator split.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SolverMode {
    #[default]
    FixedStep,
    AdaptiveRk45,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Diagnostic {
    pub code: String,
    pub unit: Option<UnitId>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReactorSnapshot {
    pub id: UnitId,
    pub name: String,
    pub kind: ReactorKind,
    pub volume_m3: f64,
    pub flow_in_m3_h: f64,
    pub hrt_h: f64,
    pub temperature_c: f64,
    pub kla_h: f64,
    pub do_setpoint: f64,
    pub cod: f64,
    pub s_s: f64,
    pub x_bh: f64,
    pub x_ba: f64,
    pub nh4_n: f64,
    pub no3_n: f64,
    pub tp: f64,
    pub ss: f64,
    #[serde(rename = "do")]
    pub dissolved_oxygen: f64,
    pub alkalinity: f64,
    pub mlss: f64,
    pub asm1: Asm1State,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ClarifierSnapshot {
    pub id: UnitId,
    pub name: String,
    pub feed_reactor: UnitId,
    pub area_m2: f64,
    pub depth_m: f64,
    pub layers: usize,
    pub feed_flow_m3_h: f64,
    pub overflow_flow_m3_h: f64,
    pub underflow_flow_m3_h: f64,
    pub ras_flow_m3_h: f64,
    pub was_flow_m3_h: f64,
    pub feed_tss: f64,
    pub overflow_tss: f64,
    pub underflow_tss: f64,
    pub layer_tss: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EffluentSnapshot {
    pub flow_m3_h: f64,
    pub cod: f64,
    pub s_s: f64,
    pub nh4_n: f64,
    pub no3_n: f64,
    pub tn: f64,
    pub tp: f64,
    pub ss: f64,
    /// BSM carbonaceous BOD5 proxy computed from effluent biodegradable
    /// fractions (`0.25 * (S_S + X_S + (1 - f_P) * (X_BH + X_BA))`), mg/L.
    /// Model-derived, nitrification inhibited; not a lab measurement.
    pub bod5_mg_l: f64,
    #[serde(rename = "do")]
    pub dissolved_oxygen: f64,
    pub alkalinity: f64,
    /// Explicit ASM1 state in canonical order:
    /// `[S_I, S_S, X_I, X_S, X_BH, X_BA, X_P, S_O, S_NO, S_NH, S_ND, X_ND, S_ALK]`.
    pub composition: [f64; 13],
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WasteSnapshot {
    pub flow_m3_h: f64,
    pub cod: f64,
    pub ss: f64,
    /// Explicit ASM1 state in canonical order:
    /// `[S_I, S_S, X_I, X_S, X_BH, X_BA, X_P, S_O, S_NO, S_NH, S_ND, X_ND, S_ALK]`.
    pub composition: [f64; 13],
}

fn asm1_composition(state: &aquapilot_model::Asm1State) -> [f64; 13] {
    [
        state.si, state.ss, state.xi, state.xs, state.xbh, state.xba, state.xp, state.so,
        state.sno, state.snh, state.snd, state.xnd, state.salk,
    ]
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MassBalance {
    pub inflow_cod_kg: f64,
    pub effluent_cod_kg: f64,
    pub waste_cod_kg: f64,
    pub inventory_change_kg: f64,
    pub unaccounted_cod_kg: f64,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Snapshot {
    pub plant_name: String,
    pub time_min: f64,
    pub step_count: u64,
    pub reactors: Vec<ReactorSnapshot>,
    pub clarifiers: Vec<ClarifierSnapshot>,
    pub effluent: EffluentSnapshot,
    pub waste: Option<WasteSnapshot>,
    pub mass_balance: MassBalance,
    pub diagnostics: Vec<Diagnostic>,
}

#[derive(Debug, Clone)]
struct ClarifierFlow {
    feed: Asm1State,
    overflow: Asm1State,
    underflow: Asm1State,
    output: ClarifierOutput,
}

#[derive(Debug, Clone)]
struct AerationController {
    setpoint: f64,
    max_kla: f64,
    integral: f64,
}

#[derive(Debug)]
pub struct Simulator {
    pub plant: CompiledPlant,
    pub config: SimulationConfig,
    pub params: Asm1Params,
    state: Vec<Asm1State>,
    clarifier_states: Vec<ClarifierState>,
    clarifier_flows: Vec<ClarifierFlow>,
    controllers: Vec<Option<AerationController>>,
    last_kla: Vec<f64>,
    time_min: f64,
    step_count: u64,
    initial_inventory_cod_kg: f64,
    inflow_cod_kg: f64,
    effluent_cod_kg: f64,
    waste_cod_kg: f64,
    last_diagnostics: Vec<Diagnostic>,
    solver_mode: SolverMode,
}

impl Simulator {
    pub fn new(
        topology: &PlantTopology,
        config: SimulationConfig,
        params: Asm1Params,
    ) -> Result<Self, EngineError> {
        config.validate()?;
        let plant = CompiledPlant::compile(topology)?;
        let state: Vec<Asm1State> = plant
            .reactors
            .iter()
            .map(|reactor| reactor.initial)
            .collect();

        let mut clarifier_states = Vec::with_capacity(plant.clarifiers.len());
        let mut clarifier_flows = Vec::with_capacity(plant.clarifiers.len());
        for clarifier in &plant.clarifiers {
            let feed = state[clarifier.feed_reactor];
            let feed_tss = feed.suspended_solids();
            let state = ClarifierState::new(clarifier.layers, clarifier.feed_layer, feed_tss)?;
            let mut underflow = feed;
            underflow.so = 0.0;
            clarifier_states.push(state);
            clarifier_flows.push(ClarifierFlow {
                feed,
                overflow: feed,
                underflow,
                output: ClarifierOutput {
                    overflow_tss: feed_tss,
                    underflow_tss: feed_tss,
                    overflow_flow_m3_h: clarifier.overflow_flow_m3_h,
                    underflow_flow_m3_h: clarifier.underflow_flow_m3_h,
                    overflow_mass_kg: 0.0,
                    underflow_mass_kg: 0.0,
                },
            });
        }

        let controllers = plant
            .reactors
            .iter()
            .map(|reactor| {
                if reactor.kind.is_aerobic() && reactor.kla_h > 0.0 && reactor.do_setpoint > 0.0 {
                    Some(AerationController {
                        setpoint: reactor.do_setpoint,
                        max_kla: reactor.kla_h,
                        integral: 0.0,
                    })
                } else {
                    None
                }
            })
            .collect();
        let last_kla = plant
            .reactors
            .iter()
            .map(|reactor| {
                if reactor.kind.is_aerobic() && reactor.do_setpoint > 0.0 {
                    0.2 * reactor.kla_h
                } else {
                    reactor.kla_h
                }
            })
            .collect();

        let mut simulator = Self {
            plant,
            config,
            params,
            state,
            clarifier_states,
            clarifier_flows,
            controllers,
            last_kla,
            time_min: 0.0,
            step_count: 0,
            initial_inventory_cod_kg: 0.0,
            inflow_cod_kg: 0.0,
            effluent_cod_kg: 0.0,
            waste_cod_kg: 0.0,
            last_diagnostics: Vec::new(),
            solver_mode: SolverMode::FixedStep,
        };
        simulator.initial_inventory_cod_kg = simulator.inventory_cod_kg();
        Ok(simulator)
    }

    pub fn new_default(topology: &PlantTopology) -> Result<Self, EngineError> {
        Self::new(topology, SimulationConfig::default(), Asm1Params::default())
    }

    pub fn time_min(&self) -> f64 {
        self.time_min
    }

    /// Dissolved oxygen in one compiled reactor, in the same order as the
    /// topology's reactor units. Used by plant-level controllers that span
    /// multiple reactors (for example the BSM2 KLa3 = KLa4, KLa5 = 0.5*KLa4
    /// default aeration scheme).
    pub fn reactor_so(&self, index: usize) -> Option<f64> {
        self.state.get(index).map(|state| state.so)
    }

    /// Override one reactor's fixed KLa for subsequent steps (1/h). This is
    /// ignored when that reactor has its own local DO controller.
    pub fn set_reactor_kla_h(&mut self, index: usize, kla_h: f64) {
        if let Some(reactor) = self.plant.reactors.get_mut(index) {
            reactor.kla_h = kla_h.max(0.0);
            reactor.do_setpoint = 0.0;
            self.controllers[index] = None;
            self.last_kla[index] = kla_h.max(0.0);
        }
    }

    /// Current ASM1 reactor integrator mode.
    pub fn solver_mode(&self) -> SolverMode {
        self.solver_mode
    }

    /// Switch the ASM1 reactor integrator for subsequent steps. Existing
    /// callers stay on `FixedStep` unless they opt in.
    pub fn set_solver_mode(&mut self, mode: SolverMode) {
        self.solver_mode = mode;
    }

    pub fn step(&mut self) -> Result<(), EngineError> {
        let dt_h = self.config.dt_min / 60.0;
        let previous = self.state.clone();
        self.last_diagnostics.clear();

        // Reactors first. Recycle streams use the previous step's clarifier
        // underflow and previous reactor states; this is an explicit operator
        // split, not a hidden simultaneous solve.
        for index in 0..self.plant.reactors.len() {
            let reactor = &self.plant.reactors[index];
            let mut mixed = Asm1State::zeros();
            let mut total_flow = 0.0;
            for incoming in &reactor.incoming {
                let source = match incoming.source {
                    InflowSource::Influent => &self.plant.influent_water,
                    InflowSource::Reactor(source_index) => &previous[source_index],
                    InflowSource::ClarifierUnderflow(clarifier_index) => {
                        &self.clarifier_flows[clarifier_index].underflow
                    }
                };
                mixed.add_weighted(source, incoming.flow_m3_h);
                total_flow += incoming.flow_m3_h;
            }
            if !total_flow.is_finite() || total_flow <= 0.0 {
                return Err(EngineError::Simulation {
                    time_min: self.time_min,
                    message: format!("reactor {} has no positive inflow", reactor.id),
                });
            }
            scale_state(&mut mixed, 1.0 / total_flow);

            let dilution_per_h = total_flow / reactor.volume_m3;
            let rates = reaction_rates(&previous[index], &self.params, reactor.temperature_c);

            // Industrial-grade oxygen integration: solve the CSTR oxygen balance
            // `dSO/dt = D*(SO_in - SO) + KLa*(SO_sat - SO) + R_O2` analytically
            // over the step instead of an operator-split explicit Euler update.
            // Explicit reaction-then-aeration at KLa*dt ~= 0.17 introduces an
            // O(1) steady-state DO bias (BSM1 official previously missed Table 6).
            let aeration = if reactor.kind.is_aerobic() && reactor.kla_h > 0.0 {
                let saturation = saturation_do(reactor.temperature_c, &self.params);
                let kla = if let Some(controller) = self.controllers[index].as_mut() {
                    let error = controller.setpoint - previous[index].so;
                    controller.integral += error * dt_h;
                    let raw = 0.2 * controller.max_kla + 8.0 * error + 0.5 * controller.integral;
                    raw.clamp(0.0, controller.max_kla)
                } else {
                    reactor.kla_h
                };
                self.last_kla[index] = kla;
                Some((kla, saturation))
            } else {
                None
            };

            let mut next = if self.solver_mode == SolverMode::AdaptiveRk45 {
                let y0 = previous[index].values().to_vec();
                let mixed_values = mixed.values();
                let params = &self.params;
                let temperature_c = reactor.temperature_c;
                let opts = Rk45Options {
                    rtol: 1.0e-5,
                    atol: 1.0e-6,
                    initial_dt: dt_h,
                    min_dt: 1.0e-10,
                    max_dt: dt_h,
                    max_steps: 20_000,
                };
                let outcome = rk45_integrate(
                    &y0,
                    0.0,
                    dt_h,
                    |_t, y| {
                        let state = Asm1State::from_values(y.try_into().expect("13 ASM1 values"));
                        let r = reaction_rates(&state, params, temperature_c).values();
                        let mut d = [0.0; 13];
                        for field in 0..13 {
                            d[field] = dilution_per_h * (mixed_values[field] - y[field]) + r[field];
                        }
                        if let Some((kla, saturation)) = aeration {
                            d[7] += kla * (saturation - y[7]);
                        }
                        d.to_vec()
                    },
                    &opts,
                )
                .map_err(|message| EngineError::Simulation {
                    time_min: self.time_min,
                    message: format!("adaptive RK45 failed in reactor {}: {message}", reactor.id),
                })?;
                let mut integrated = Asm1State::from_values(
                    outcome
                        .y
                        .as_slice()
                        .try_into()
                        .expect("RK45 returns 13 ASM1 values"),
                );
                if let Some((_, saturation)) = aeration {
                    integrated.so = integrated.so.clamp(0.0, saturation);
                }
                integrated
            } else {
                let mut next = previous[index];
                for (field, rate) in [
                    (0usize, rates.si),
                    (1, rates.ss),
                    (2, rates.xi),
                    (3, rates.xs),
                    (4, rates.xbh),
                    (5, rates.xba),
                    (6, rates.xp),
                    (7, rates.so),
                    (8, rates.sno),
                    (9, rates.snh),
                    (10, rates.snd),
                    (11, rates.xnd),
                    (12, rates.salk),
                ] {
                    let mixed_value = component(&mixed, field);
                    let previous_value = component(&previous[index], field);
                    let value = if field == 7 {
                        if let Some((kla, saturation)) = aeration {
                            let k = dilution_per_h + kla;
                            let forcing = dilution_per_h * mixed_value + kla * saturation + rate;
                            let steady = forcing / k;
                            let oxygen = steady + (previous_value - steady) * (-k * dt_h).exp();
                            oxygen.clamp(0.0, saturation)
                        } else {
                            previous_value
                                + dt_h * (dilution_per_h * (mixed_value - previous_value) + rate)
                        }
                    } else {
                        previous_value
                            + dt_h * (dilution_per_h * (mixed_value - previous_value) + rate)
                    };
                    set_component(&mut next, field, value);
                }
                next
            };
            let mut clamp_changed = false;

            clamp_changed |= next.clamp_non_negative();
            if clamp_changed {
                self.last_diagnostics.push(Diagnostic {
                    code: "ASM1_STATE_CLAMPED".to_owned(),
                    unit: Some(reactor.id.clone()),
                    message: "one or more ASM1 components were clamped to the physical lower bound"
                        .to_owned(),
                });
            }
            if !next.values().iter().all(|value| value.is_finite()) {
                return Err(EngineError::Simulation {
                    time_min: self.time_min,
                    message: format!("non-finite state in reactor {}", reactor.id),
                });
            }

            self.state[index] = next;
        }

        // Clarifiers receive the freshly updated reactor feed. Their outputs
        // become available to the next reactor step.
        for index in 0..self.plant.clarifiers.len() {
            let clarifier = &self.plant.clarifiers[index];
            let feed = self.state[clarifier.feed_reactor];
            let feed_tss = feed.suspended_solids();
            let input = ClarifierStepInput {
                feed_tss,
                feed_flow_m3_h: clarifier.feed_flow_m3_h,
                overflow_flow_m3_h: clarifier.overflow_flow_m3_h,
                underflow_flow_m3_h: clarifier.underflow_flow_m3_h,
                area_m2: clarifier.area_m2,
                depth_m: clarifier.depth_m,
                dt_h,
            };
            let output = step_clarifier(
                &mut self.clarifier_states[index],
                &input,
                &clarifier.settling,
            )?;
            let overflow = feed.with_particulate_tss(output.overflow_tss);
            let mut underflow = feed.with_particulate_tss(output.underflow_tss);
            // RAS is returned anoxic; the settler underflow is not aerated.
            underflow.so = 0.0;
            self.clarifier_flows[index] = ClarifierFlow {
                feed,
                overflow,
                underflow,
                output,
            };
        }

        self.time_min += self.config.dt_min;
        self.step_count += 1;

        self.inflow_cod_kg += mass_rate_kg_per_step(
            self.plant.influent_flow_m3_h,
            self.plant.influent_water.total_cod(),
            dt_h,
        );
        let effluent = self.effluent_state();
        self.effluent_cod_kg +=
            mass_rate_kg_per_step(self.plant.effluent_flow_m3_h, effluent.total_cod(), dt_h);
        for (clarifier, flow) in self.plant.clarifiers.iter().zip(&self.clarifier_flows) {
            self.waste_cod_kg +=
                mass_rate_kg_per_step(clarifier.was_flow_m3_h, flow.underflow.total_cod(), dt_h);
        }

        Ok(())
    }

    pub fn run(&mut self) -> Result<(), EngineError> {
        while self.time_min + 1e-9 < self.config.duration_min {
            self.step()?;
        }
        Ok(())
    }

    pub fn snapshot(&self) -> Snapshot {
        let reactors = self
            .plant
            .reactors
            .iter()
            .enumerate()
            .map(|(index, reactor)| {
                let state = self.state[index];
                let flow_in_m3_h: f64 = reactor.incoming.iter().map(|item| item.flow_m3_h).sum();
                ReactorSnapshot {
                    id: reactor.id.clone(),
                    name: reactor.name.clone(),
                    kind: reactor.kind,
                    volume_m3: reactor.volume_m3,
                    flow_in_m3_h,
                    hrt_h: reactor.volume_m3 / flow_in_m3_h,
                    temperature_c: reactor.temperature_c,
                    kla_h: self.last_kla[index],
                    do_setpoint: reactor.do_setpoint,
                    cod: state.total_cod(),
                    s_s: state.ss,
                    x_bh: state.xbh,
                    x_ba: state.xba,
                    nh4_n: state.snh,
                    no3_n: state.sno,
                    tp: 0.0,
                    ss: state.suspended_solids(),
                    dissolved_oxygen: state.so,
                    alkalinity: state.salk,
                    mlss: state.suspended_solids(),
                    asm1: state,
                }
            })
            .collect();

        let clarifiers = self
            .plant
            .clarifiers
            .iter()
            .enumerate()
            .map(|(index, clarifier)| {
                let flow = &self.clarifier_flows[index];
                ClarifierSnapshot {
                    id: clarifier.id.clone(),
                    name: clarifier.name.clone(),
                    feed_reactor: self.plant.reactors[clarifier.feed_reactor].id.clone(),
                    area_m2: clarifier.area_m2,
                    depth_m: clarifier.depth_m,
                    layers: clarifier.layers,
                    feed_flow_m3_h: clarifier.feed_flow_m3_h,
                    overflow_flow_m3_h: clarifier.overflow_flow_m3_h,
                    underflow_flow_m3_h: clarifier.underflow_flow_m3_h,
                    ras_flow_m3_h: clarifier.ras_flow_m3_h,
                    was_flow_m3_h: clarifier.was_flow_m3_h,
                    feed_tss: flow.feed.suspended_solids(),
                    overflow_tss: flow.output.overflow_tss,
                    underflow_tss: flow.output.underflow_tss,
                    layer_tss: self.clarifier_states[index].layers.clone(),
                }
            })
            .collect();

        let effluent = self.effluent_state();
        let waste = if self.plant.was_flow_m3_h > 0.0 {
            let state = self.waste_state();
            Some(WasteSnapshot {
                flow_m3_h: self.plant.was_flow_m3_h,
                cod: state.total_cod(),
                ss: state.suspended_solids(),
                composition: asm1_composition(&state),
            })
        } else {
            None
        };
        let inventory = self.inventory_cod_kg();
        Snapshot {
            plant_name: self.plant.name.clone(),
            time_min: self.time_min,
            step_count: self.step_count,
            reactors,
            clarifiers,
            effluent: EffluentSnapshot {
                flow_m3_h: self.plant.effluent_flow_m3_h,
                cod: effluent.total_cod(),
                s_s: effluent.ss,
                nh4_n: effluent.snh,
                no3_n: effluent.sno,
                tn: effluent.total_nitrogen(),
                tp: 0.0,
                ss: effluent.suspended_solids(),
                bod5_mg_l: effluent.bod5_mg_l(self.params.f_p),
                dissolved_oxygen: effluent.so,
                alkalinity: effluent.salk,
                composition: asm1_composition(&effluent),
            },
            waste,
            mass_balance: MassBalance {
                inflow_cod_kg: self.inflow_cod_kg,
                effluent_cod_kg: self.effluent_cod_kg,
                waste_cod_kg: self.waste_cod_kg,
                inventory_change_kg: inventory - self.initial_inventory_cod_kg,
                unaccounted_cod_kg: self.inflow_cod_kg
                    - self.effluent_cod_kg
                    - self.waste_cod_kg
                    - (inventory - self.initial_inventory_cod_kg),
                note: "V2-1 COD ledger: unaccounted includes oxidation and is not a closed plant ledger; V2-2 adds the oxidation row.".to_owned(),
            },
            diagnostics: self.last_diagnostics.clone(),
        }
    }

    fn effluent_state(&self) -> Asm1State {
        match self.plant.effluent_source {
            EffluentSource::Reactor { reactor, .. } => self.state[reactor],
            EffluentSource::Clarifier { clarifier, .. } => self.clarifier_flows[clarifier].overflow,
        }
    }

    fn waste_state(&self) -> Asm1State {
        let mut mixed = Asm1State::zeros();
        let mut flow = 0.0;
        for (clarifier, state) in self.plant.clarifiers.iter().zip(&self.clarifier_flows) {
            if clarifier.was_flow_m3_h > 0.0 {
                mixed.add_weighted(&state.underflow, clarifier.was_flow_m3_h);
                flow += clarifier.was_flow_m3_h;
            }
        }
        if flow > 0.0 {
            scale_state(&mut mixed, 1.0 / flow);
        }
        mixed
    }

    fn inventory_cod_kg(&self) -> f64 {
        let reactor_inventory: f64 = self
            .plant
            .reactors
            .iter()
            .zip(&self.state)
            .map(|(reactor, state)| reactor.volume_m3 * state.total_cod() / 1000.0)
            .sum();
        let clarifier_inventory: f64 = self
            .plant
            .clarifiers
            .iter()
            .enumerate()
            .map(|(index, clarifier)| {
                let volume_m3 = clarifier.area_m2 * clarifier.depth_m;
                let layer_volume_m3 = volume_m3 / clarifier.layers as f64;
                let solids_cod_kg = self.clarifier_states[index].layers.iter().sum::<f64>()
                    * layer_volume_m3
                    * 1.42
                    / 1000.0;
                let soluble_cod_kg = (self.clarifier_flows[index].feed.si
                    + self.clarifier_flows[index].feed.ss)
                    * volume_m3
                    / 1000.0;
                solids_cod_kg + soluble_cod_kg
            })
            .sum();
        reactor_inventory + clarifier_inventory
    }
}

/// Deterministic parallel batch runner for parameter / scenario sweeps.
/// Cases run on `workers` OS threads (std only, no extra runtime), and the
/// output keeps the exact input order regardless of completion order.
pub fn simulate_batch_ordered(
    topology: &PlantTopology,
    cases: &[(SimulationConfig, Asm1Params)],
    solver_mode: SolverMode,
    workers: usize,
) -> Vec<Result<Snapshot, String>> {
    if cases.is_empty() {
        return Vec::new();
    }
    let n_workers = workers.max(1).min(cases.len());
    let chunk_size = cases.len().div_ceil(n_workers);
    let mut collected: Vec<(usize, Result<Snapshot, String>)> = std::thread::scope(|scope| {
        let mut handles = Vec::new();
        for (chunk_index, chunk) in cases.chunks(chunk_size).enumerate() {
            let base = chunk_index * chunk_size;
            handles.push(scope.spawn(move || {
                let mut local = Vec::with_capacity(chunk.len());
                for (offset, (config, params)) in chunk.iter().enumerate() {
                    let result = Simulator::new(topology, config.clone(), *params)
                        .and_then(|mut simulator| {
                            simulator.set_solver_mode(solver_mode);
                            simulator.run()?;
                            Ok(simulator.snapshot())
                        })
                        .map_err(|error| error.to_string());
                    local.push((base + offset, result));
                }
                local
            }));
        }
        let mut all = Vec::with_capacity(cases.len());
        for handle in handles {
            if let Ok(mut local) = handle.join() {
                all.append(&mut local);
            }
        }
        all
    });
    collected.sort_by_key(|(index, _)| *index);
    collected.into_iter().map(|(_, result)| result).collect()
}

pub fn simulate(
    topology: &PlantTopology,
    config: SimulationConfig,
    params: Asm1Params,
) -> Result<Snapshot, EngineError> {
    let mut simulator = Simulator::new(topology, config, params)?;
    simulator.run()?;
    Ok(simulator.snapshot())
}

fn component(state: &Asm1State, index: usize) -> f64 {
    state.values()[index]
}

fn set_component(state: &mut Asm1State, index: usize, value: f64) {
    match index {
        0 => state.si = value,
        1 => state.ss = value,
        2 => state.xi = value,
        3 => state.xs = value,
        4 => state.xbh = value,
        5 => state.xba = value,
        6 => state.xp = value,
        7 => state.so = value,
        8 => state.sno = value,
        9 => state.snh = value,
        10 => state.snd = value,
        11 => state.xnd = value,
        12 => state.salk = value,
        _ => unreachable!("ASM1 has 13 components"),
    }
}

fn scale_state(state: &mut Asm1State, factor: f64) {
    for index in 0..13 {
        set_component(state, index, component(state, index) * factor);
    }
}

fn mass_rate_kg_per_step(flow_m3_h: f64, concentration_mg_l: f64, dt_h: f64) -> f64 {
    flow_m3_h * concentration_mg_l * dt_h / 1000.0
}

fn saturation_do(temperature_c: f64, params: &Asm1Params) -> f64 {
    if params.so_sat_mg_l > 0.0 {
        params.so_sat_mg_l
    } else {
        (9.1 - 0.2 * (temperature_c - 20.0)).clamp(6.0, 12.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aquapilot_domain::{
        Connection, ConnectionId, PlantTopology, RawWater, ReactorInitial, Unit, UnitKind,
    };

    fn water() -> RawWater {
        RawWater {
            cod: 400.0,
            nh4_n: 30.0,
            no3_n: 2.0,
            tp: 4.0,
            ss: 200.0,
            alkalinity: 200.0,
            dissolved_oxygen: 1.0,
            temperature_c: 20.0,
        }
    }

    fn initial() -> ReactorInitial {
        ReactorInitial {
            cod: 3500.0,
            nh4_n: 30.0,
            no3_n: 2.0,
            tp: 4.0,
            dissolved_oxygen: 2.0,
            alkalinity: 200.0,
            mlss: 2500.0,
            temperature_c: 20.0,
            composition: None,
        }
    }

    fn single_reactor_topology() -> PlantTopology {
        PlantTopology {
            name: "single-aerobic".to_owned(),
            units: vec![
                Unit {
                    id: "in".into(),
                    name: "influent".to_owned(),
                    kind: UnitKind::Influent {
                        flow_m3_h: 1000.0,
                        water: water(),
                        composition: None,
                    },
                },
                Unit {
                    id: "a".into(),
                    name: "aerobic".to_owned(),
                    kind: UnitKind::Aerobic {
                        volume_m3: 36_000.0,
                        initial: initial(),
                        kla_h: 100.0,
                        do_setpoint: 0.0,
                    },
                },
                Unit {
                    id: "out".into(),
                    name: "effluent".to_owned(),
                    kind: UnitKind::Effluent,
                },
            ],
            connections: vec![
                Connection {
                    id: ConnectionId::new("in-a"),
                    from: "in".into(),
                    to: "a".into(),
                    flow_m3_h: Some(1000.0),
                    stream: Default::default(),
                    recycle: Default::default(),
                },
                Connection {
                    id: ConnectionId::new("a-out"),
                    from: "a".into(),
                    to: "out".into(),
                    flow_m3_h: Some(1000.0),
                    stream: Default::default(),
                    recycle: Default::default(),
                },
            ],
            metadata: Default::default(),
        }
    }

    #[test]
    fn single_aerobic_reactor_nitrifies_for_24h() {
        let topology = single_reactor_topology();
        let snapshot = simulate(
            &topology,
            SimulationConfig {
                dt_min: 1.0,
                duration_min: 1440.0,
            },
            Asm1Params::default(),
        )
        .expect("simulation should run");
        assert_eq!(snapshot.step_count, 1440);
        assert!(snapshot.effluent.nh4_n < 30.0, "NH should decrease");
        assert!(
            snapshot.reactors[0].cod < 3500.0,
            "reactor COD should decrease from its initial inventory"
        );
        assert!(
            snapshot.effluent.cod < 3500.0,
            "effluent COD should be below the initial reactor inventory"
        );
        assert!(snapshot.effluent.dissolved_oxygen.is_finite());
        assert!(snapshot.effluent.dissolved_oxygen >= 0.0);
        assert!(snapshot
            .reactors
            .iter()
            .all(|reactor| reactor.cod.is_finite()));
    }

    #[test]
    fn adaptive_rk45_mode_beats_coarse_fixed_step_against_fine_reference() {
        let topology = single_reactor_topology();
        let params = Asm1Params::default();
        let fine = simulate(
            &topology,
            SimulationConfig {
                dt_min: 0.05,
                duration_min: 60.0,
            },
            params,
        )
        .expect("fine reference");
        let coarse_config = SimulationConfig {
            dt_min: 1.0,
            duration_min: 60.0,
        };
        let fixed = simulate(&topology, coarse_config.clone(), params).expect("coarse fixed");
        let mut adaptive_sim =
            Simulator::new(&topology, coarse_config, params).expect("adaptive simulator");
        assert_eq!(adaptive_sim.solver_mode(), SolverMode::FixedStep);
        adaptive_sim.set_solver_mode(SolverMode::AdaptiveRk45);
        adaptive_sim.run().expect("adaptive run");
        let adaptive = adaptive_sim.snapshot();
        let rel = |a: f64, b: f64| (a - b).abs() / b.abs().max(1.0);
        let fixed_err = rel(fixed.effluent.nh4_n, fine.effluent.nh4_n)
            .max(rel(fixed.effluent.cod, fine.effluent.cod));
        let adaptive_err = rel(adaptive.effluent.nh4_n, fine.effluent.nh4_n)
            .max(rel(adaptive.effluent.cod, fine.effluent.cod));
        eprintln!(
            "solver-mode coarse_dt=1min fine_dt=0.05min fixed_err={fixed_err:.3e} adaptive_err={adaptive_err:.3e}"
        );
        assert!(adaptive.effluent.nh4_n.is_finite() && adaptive.effluent.cod.is_finite());
        assert!(
            adaptive_err <= fixed_err * 1.1,
            "adaptive {adaptive_err} vs fixed {fixed_err}"
        );
        assert!(adaptive_err < 1.0e-3, "adaptive error {adaptive_err}");
    }

    #[test]
    fn three_stage_series_runs_and_keeps_order() {
        let topology: PlantTopology =
            serde_json::from_str(include_str!("../../../fixtures/three-stage.json"))
                .expect("fixture should parse");
        let snapshot = simulate(
            &topology,
            SimulationConfig {
                dt_min: 1.0,
                duration_min: 1440.0,
            },
            Asm1Params::default(),
        )
        .expect("three-stage series should run");
        assert_eq!(snapshot.reactors.len(), 3);
        assert_eq!(snapshot.reactors[0].kind, ReactorKind::Anaerobic);
        assert_eq!(snapshot.reactors[1].kind, ReactorKind::Anoxic);
        assert_eq!(snapshot.reactors[2].kind, ReactorKind::Aerobic);
        assert!(snapshot.effluent.nh4_n < 30.0);
        assert!(snapshot.effluent.cod.is_finite());
    }

    #[test]
    fn flow_imbalance_is_rejected() {
        let mut topology = single_reactor_topology();
        topology.connections[1].flow_m3_h = Some(900.0);
        let error = CompiledPlant::compile(&topology).expect_err("imbalance should fail");
        assert!(matches!(error, EngineError::FlowImbalance { .. }));
    }

    #[test]
    fn recycle_from_non_clarifier_is_rejected() {
        let mut topology = single_reactor_topology();
        topology.connections[0].recycle = aquapilot_domain::RecycleKind::Ras;
        let error = CompiledPlant::compile(&topology).expect_err("invalid RAS source");
        assert!(matches!(error, EngineError::InvalidRecycle(_)));
    }

    #[test]
    fn config_rejects_large_dt() {
        let topology = single_reactor_topology();
        let error = Simulator::new(
            &topology,
            SimulationConfig {
                dt_min: 2.0,
                duration_min: 60.0,
            },
            Asm1Params::default(),
        )
        .expect_err("dt > 1 should fail");
        assert!(matches!(error, EngineError::InvalidConfig(_)));
    }

    #[test]
    fn bsm1_official_plant_runs_for_thirty_days() {
        let topology: PlantTopology =
            serde_json::from_str(include_str!("../../../fixtures/bsm1-official.json"))
                .expect("official BSM1 fixture should parse");
        let snapshot = simulate(
            &topology,
            SimulationConfig {
                dt_min: 1.0,
                duration_min: 30.0 * 1440.0,
            },
            Asm1Params::bsm1_15c(),
        )
        .expect("official BSM1 plant should run");
        assert_eq!(snapshot.step_count, 43200);
        assert_eq!(snapshot.reactors.len(), 5);
        assert_eq!(snapshot.clarifiers.len(), 1);
        assert!(snapshot.effluent.cod.is_finite());
        assert!(snapshot.effluent.ss < 20.0, "official BSM1 SS gate");
        assert!(snapshot.effluent.nh4_n.is_finite());
        assert!(
            (5000.0..=7000.0).contains(&snapshot.clarifiers[0].underflow_tss),
            "official BSM1 underflow TSS gate"
        );
        assert!(snapshot.clarifiers[0].underflow_tss > snapshot.clarifiers[0].overflow_tss);
        assert!(
            snapshot
                .reactors
                .iter()
                .all(|reactor| (2500.0..=4000.0).contains(&reactor.mlss)),
            "official BSM1 MLSS gate"
        );
    }

    #[test]
    fn bsm1_official_plant_matches_table6_gates() {
        let topology: PlantTopology =
            serde_json::from_str(include_str!("../../../fixtures/bsm1-official.json"))
                .expect("official BSM1 fixture should parse");
        let snapshot = simulate(
            &topology,
            SimulationConfig {
                dt_min: 1.0,
                duration_min: 30.0 * 1440.0,
            },
            Asm1Params::bsm1_15c(),
        )
        .expect("official BSM1 plant should run");
        assert_eq!(snapshot.step_count, 43200);
        assert_eq!(snapshot.reactors.len(), 5);
        assert_eq!(snapshot.clarifiers.len(), 1);

        let within = |actual: f64, expected: f64, tolerance: f64| {
            (actual - expected).abs() <= expected.abs() * tolerance
        };
        let effluent = &snapshot.effluent;
        assert!(within(effluent.s_s, 0.889, 0.20), "effluent S_S");
        assert!(within(effluent.nh4_n, 1.733, 0.20), "effluent S_NH");
        assert!(within(effluent.no3_n, 10.415, 0.20), "effluent S_NO");
        assert!(
            within(effluent.dissolved_oxygen, 0.491, 0.20),
            "effluent S_O"
        );
        assert!(within(effluent.ss, 12.50, 0.20), "effluent TSS");
        assert!(within(snapshot.clarifiers[0].underflow_tss, 6394.0, 0.20));

        let table6_s_s = [2.81, 1.46, 1.15, 0.995, 0.889];
        let table6_s_no = [5.37, 3.66, 6.54, 9.30, 10.4];
        let table6_s_nh = [7.92, 8.34, 5.55, 2.97, 1.73];
        let table6_s_o = [0.00430, 0.0000631, 1.72, 2.43, 0.491];
        for (index, reactor) in snapshot.reactors.iter().enumerate() {
            assert!(
                within(reactor.s_s, table6_s_s[index], 0.20),
                "reactor {} S_S",
                reactor.id
            );
            assert!(
                within(reactor.no3_n, table6_s_no[index], 0.20),
                "reactor {} S_NO",
                reactor.id
            );
            assert!(
                within(reactor.nh4_n, table6_s_nh[index], 0.20),
                "reactor {} S_NH",
                reactor.id
            );
            if table6_s_o[index] > 0.1 {
                assert!(
                    within(reactor.dissolved_oxygen, table6_s_o[index], 0.20),
                    "reactor {} S_O",
                    reactor.id
                );
            }
            assert!((2500.0..=3600.0).contains(&reactor.mlss));
        }
    }

    #[test]
    fn bsm1_like_plant_runs_for_thirty_days() {
        let topology: PlantTopology =
            serde_json::from_str(include_str!("../../../fixtures/bsm1-like.json"))
                .expect("fixture should parse");
        let snapshot = simulate(
            &topology,
            SimulationConfig {
                dt_min: 1.0,
                duration_min: 30.0 * 1440.0,
            },
            Asm1Params::default(),
        )
        .expect("BSM1-like plant should run");
        assert_eq!(snapshot.step_count, 30 * 1440);
        assert_eq!(snapshot.reactors.len(), 5);
        assert_eq!(snapshot.clarifiers.len(), 1);
        assert!(
            snapshot.effluent.cod < 65.0,
            "effluent COD gate (20 C ASM1 reference run)"
        );
        assert!(snapshot.effluent.ss < 20.0, "effluent SS gate");
        assert!(snapshot.effluent.nh4_n < 5.0, "effluent NH4-N gate");
        assert!(snapshot.clarifiers[0].underflow_tss > snapshot.clarifiers[0].overflow_tss);
        assert!(snapshot
            .reactors
            .iter()
            .all(|reactor| (2000.0..=4000.0).contains(&reactor.mlss)));
    }

    #[test]
    fn parallel_batch_is_order_deterministic_and_matches_sequential() {
        let topology = single_reactor_topology();
        let params = Asm1Params::default();
        let cases: Vec<(SimulationConfig, Asm1Params)> = (0..6)
            .map(|i| {
                (
                    SimulationConfig {
                        dt_min: 1.0,
                        duration_min: 30.0 + i as f64 * 10.0,
                    },
                    params,
                )
            })
            .collect();
        let sequential = simulate_batch_ordered(&topology, &cases, SolverMode::FixedStep, 1);
        let parallel = simulate_batch_ordered(&topology, &cases, SolverMode::FixedStep, 4);
        let adaptive = simulate_batch_ordered(&topology, &cases, SolverMode::AdaptiveRk45, 3);
        assert_eq!(sequential.len(), cases.len());
        assert_eq!(parallel.len(), cases.len());
        assert_eq!(adaptive.len(), cases.len());
        for i in 0..cases.len() {
            let a = sequential[i].as_ref().expect("seq ok");
            let b = parallel[i].as_ref().expect("par ok");
            assert_eq!(a.step_count, b.step_count);
            assert_eq!(a.effluent.nh4_n, b.effluent.nh4_n);
            assert_eq!(a.effluent.cod, b.effluent.cod);
            let c = adaptive[i].as_ref().expect("adaptive ok");
            assert!(c.effluent.nh4_n.is_finite());
        }
    }
}
