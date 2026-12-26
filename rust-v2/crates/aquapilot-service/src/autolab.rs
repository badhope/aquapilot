//! Automated experiment planner, evidence-backed knowledge entries and
//! strategy-candidate regression gate (v0.1.0, formerly 0.0.48).
//!
//! This module deliberately reuses the existing deterministic ASM2d runner,
//! `apply_controls`, the automation outcome scoring and the SQLite store. A
//! request deterministically derives a small set of hypotheses/variants around
//! the current controls, simulates them with the same full-plant model, ranks
//! them, computes a Pareto frontier, writes hypothesis/experiment/strategy
//! knowledge entries, and evaluates the best feasible recipe against a fixed
//! scenario regression set. Only an accepted strategy candidate is eligible
//! for the subsequent AI decision cycle; no field write is performed here.

use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::automation::{derive_controls, outcome_from_snapshot, AutomationGoal, OutcomeMetrics};
use crate::error::FieldError;
use crate::mpc::{apply_scenario_config, MpcScenarioKind};
use crate::runner::{run as run_experiment, ExperimentRequest, ModelKind};
use crate::store::{AutoLabRunRecord, KnowledgeEntryRecord, Store, StrategyCandidateRecord};
use crate::study::{apply_controls, StudyControls};

const DEFAULT_CONFIG: &str = include_str!("../../../fixtures/a2o-asm2d-pac-tertiary.json");
const REGRESSION_SCENARIOS: [MpcScenarioKind; 5] = [
    MpcScenarioKind::Normal,
    MpcScenarioKind::Storm,
    MpcScenarioKind::LowTemp,
    MpcScenarioKind::ShockLoad,
    MpcScenarioKind::FanFault,
];

fn default_name() -> String {
    "AI 自动实验".to_owned()
}

fn default_model() -> ModelKind {
    ModelKind::Asm2d
}

fn default_duration_min() -> f64 {
    1440.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AutoLabRequest {
    #[serde(default = "default_name")]
    pub name: String,
    #[serde(default = "default_model")]
    pub model: ModelKind,
    #[serde(default)]
    pub config: Option<Value>,
    #[serde(default)]
    pub goal: AutomationGoal,
    #[serde(default = "default_duration_min")]
    pub duration_min: f64,
}

impl AutoLabRequest {
    pub fn validate(&self) -> Result<(), Vec<FieldError>> {
        let mut errors = Vec::new();
        let name = self.name.trim();
        if name.is_empty() || name.chars().count() > 128 || name.chars().any(char::is_control) {
            errors.push(field(
                "name",
                "LENGTH",
                "name must contain 1 to 128 characters without control characters",
            ));
        }
        if self.model != ModelKind::Asm2d {
            errors.push(field(
                "model",
                "UNSUPPORTED",
                "auto-lab v0.1.0 supports the coupled ASM2d plant (model=asm2d)",
            ));
        }
        if !self.duration_min.is_finite() || !(60.0..=1440.0).contains(&self.duration_min) {
            errors.push(field(
                "duration_min",
                "RANGE",
                "duration_min must be between 60 and 1440 minutes",
            ));
        }
        if let Some(config) = &self.config {
            if !config.is_object() {
                errors.push(field("config", "TYPE", "config must be a JSON object"));
            }
        }
        let goal = &self.goal;
        if goal.name.trim().is_empty() || goal.name.chars().count() > 128 {
            errors.push(field(
                "goal.name",
                "LENGTH",
                "goal.name must contain 1 to 128 characters",
            ));
        }
        for (key, value) in [
            ("goal.effluent_limits.cod", goal.effluent_limits.cod),
            ("goal.effluent_limits.ss", goal.effluent_limits.ss),
            ("goal.effluent_limits.nh4_n", goal.effluent_limits.nh4_n),
            ("goal.effluent_limits.tn", goal.effluent_limits.tn),
            ("goal.effluent_limits.tp", goal.effluent_limits.tp),
        ] {
            if !value.is_finite() || value <= 0.0 {
                errors.push(field(
                    key,
                    "RANGE",
                    format!("{key} must be finite and positive"),
                ));
            }
        }
        if let Some(cap) = goal.aeration_cap {
            if !cap.is_finite() || cap <= 0.0 {
                errors.push(field(
                    "goal.aeration_cap",
                    "RANGE",
                    "goal.aeration_cap must be finite and positive, or null",
                ));
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}

fn field(name: &str, code: &str, detail: impl Into<String>) -> FieldError {
    FieldError {
        field: name.to_owned(),
        code: code.to_owned(),
        detail: detail.into(),
    }
}

fn now_seconds() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}

#[derive(Debug, Clone, Serialize)]
pub struct AutoLabHypothesis {
    pub id: String,
    pub statement: String,
    pub rationale: String,
    pub variant: String,
    pub metric: String,
    pub direction: String,
    pub modified_control: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AutoLabPoint {
    pub label: String,
    pub controls: StudyControls,
    pub outcome: OutcomeMetrics,
}

#[derive(Debug, Clone, Serialize)]
pub struct AutoLabVariant {
    pub name: String,
    pub hypothesis_id: Option<String>,
    pub controls: StudyControls,
    pub outcome: OutcomeMetrics,
    pub delta_cost_pct: f64,
    pub delta_tn: f64,
    pub delta_tp: f64,
    pub delta_aeration: f64,
    pub rank: Option<usize>,
    pub pareto_optimal: bool,
    pub outcome_summary: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AutoLabCheck {
    pub name: String,
    pub passed: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AutoLabStrategy {
    pub id: String,
    pub name: String,
    pub status: String,
    pub change: StudyControls,
    pub benchmark: Vec<Value>,
    pub regression: Value,
    pub checks: Vec<AutoLabCheck>,
    pub reasons: Vec<String>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct AutoLabResult {
    pub id: String,
    pub name: String,
    pub status: String,
    pub created_at: i64,
    pub model: &'static str,
    pub simulation_only: bool,
    pub field_write: bool,
    pub goal: AutomationGoal,
    pub duration_min: f64,
    pub baseline: AutoLabPoint,
    pub hypotheses: Vec<AutoLabHypothesis>,
    pub variants: Vec<AutoLabVariant>,
    pub ranking: Vec<String>,
    pub pareto_front: Vec<String>,
    pub best_variant: Option<String>,
    pub strategy_candidate: AutoLabStrategy,
    pub knowledge_ids: Vec<String>,
    /// Historical knowledge context (backfilled experiment/decision history)
    /// that was re-simulated as a computed variant, not copied as a conclusion.
    pub history_context: Value,
    pub notes: Vec<String>,
    pub evidence_note: &'static str,
}

/// Run a synchronous auto-lab: hypotheses -> full-plant experiments -> ranking
/// and Pareto -> knowledge entries -> strategy candidate scenario gate.
pub fn run_autolab(store: &Store, request: &AutoLabRequest, actor: &str) -> Result<Value, String> {
    request.validate().map_err(format_issues)?;
    let config: Value = match &request.config {
        Some(config) => config.clone(),
        None => serde_json::from_str(DEFAULT_CONFIG).map_err(|error| error.to_string())?,
    };
    let baseline_controls = derive_controls(&config, ModelKind::Asm2d);
    let baseline_outcome = simulate_controls(
        &config,
        &baseline_controls,
        &request.goal,
        request.duration_min,
    )?;
    let run_id = Uuid::new_v4().to_string();
    let created_at = now_seconds();
    let (mut history_context, history_replay) = load_history_context(store, &baseline_controls)?;

    let mut hypotheses = Vec::new();
    let mut variant_controls: Vec<(String, Option<String>, StudyControls)> = Vec::new();
    let mut next_id = 1usize;
    let mut next_hypothesis = |statement: &str,
                               rationale: &str,
                               variant: &str,
                               metric: &str,
                               modified_control: &str|
     -> String {
        let id = format!("H{next_id}");
        next_id += 1;
        hypotheses.push(AutoLabHypothesis {
            id: id.clone(),
            statement: statement.to_owned(),
            rationale: rationale.to_owned(),
            variant: variant.to_owned(),
            metric: metric.to_owned(),
            direction: "min".to_owned(),
            modified_control: modified_control.to_owned(),
        });
        id
    };

    // Deterministic hypothesis generator over the existing safe control
    // envelope. Every variant is a real control patch applied to the same
    // base plant; no free-form scripts.
    let mut do_controls = baseline_controls.clone();
    let mut do_variant: Option<(String, String)> = None;
    if let Some(value) = baseline_controls.do_setpoint {
        let target = (value - 0.5).max(1.0);
        if (target - value).abs() > 1.0e-9 {
            set_control(&mut do_controls, "do_setpoint", target);
            let id = next_hypothesis(
                "降低好氧区 DO 设定可降低曝气负荷代理",
                "DO 设定直接改变好氧池 KLa 控制目标；在出水达标与曝气上限内降低 DO 通常减少曝气能耗。",
                "do_minus_0.5",
                "cost",
                "do_setpoint",
            );
            variant_controls.push((
                "do_minus_0.5".to_owned(),
                Some(id.clone()),
                do_controls.clone(),
            ));
            do_variant = Some(("do_minus_0.5".to_owned(), id));
        }
    }

    let mut recirc_controls = baseline_controls.clone();
    let mut recirc_variant: Option<(String, String)> = None;
    if let Some(value) = baseline_controls.internal_recirc {
        let target = (value + 0.5).min(4.0);
        if (target - value).abs() > 1.0e-9 {
            set_control(&mut recirc_controls, "internal_recirc", target);
            let id = next_hypothesis(
                "提高内回流比可强化反硝化、降低 TN",
                "内回流把好氧区硝酸盐带回缺氧区；提高回流比通常改善 TN，但受碳源和内回流能耗边界约束。",
                "recirc_plus_0.5",
                "tn",
                "internal_recirc",
            );
            variant_controls.push((
                "recirc_plus_0.5".to_owned(),
                Some(id.clone()),
                recirc_controls.clone(),
            ));
            recirc_variant = Some(("recirc_plus_0.5".to_owned(), id));
        }
    }

    let mut pac_controls = baseline_controls.clone();
    if let Some(value) = baseline_controls.pac_dose {
        let target = (value - 10.0).max(0.0);
        if (target - value).abs() > 1.0e-9 {
            set_control(&mut pac_controls, "pac_dose", target);
            let id = next_hypothesis(
                "降低 PAC 投加可减少药耗并保持 TP 达标",
                "PAC 是化学除磷药剂；在 TP 仍达标的前提下降低投加可减少药耗，但过降可能让 TP 越界。",
                "pac_minus_10",
                "cost",
                "pac_dose",
            );
            variant_controls.push(("pac_minus_10".to_owned(), Some(id), pac_controls.clone()));
        }
    }

    if let (Some((_, _)), Some((_, _))) = (&do_variant, &recirc_variant) {
        let mut combo = baseline_controls.clone();
        if let Some(value) = baseline_controls.do_setpoint {
            set_control(&mut combo, "do_setpoint", (value - 0.5).max(1.0));
        }
        if let Some(value) = baseline_controls.internal_recirc {
            set_control(&mut combo, "internal_recirc", (value + 0.5).min(4.0));
        }
        let id = next_hypothesis(
            "组合低 DO 与高内回流可兼顾能耗与 TN",
            "将两个单变量假设组合，检验是否存在协同收益或互相抵消。",
            "combo_low_do_high_recirc",
            "cost",
            "do_setpoint+internal_recirc",
        );
        variant_controls.push(("combo_low_do_high_recirc".to_owned(), Some(id), combo));
    }

    if let Some(replay) = &history_replay {
        if replay.controls != baseline_controls {
            let id = next_hypothesis(
                "历史闭环最优控制可作为可复算的候选基线",
                &format!(
                    "来源知识条目 {}（历史记录成本 {}）；在相同 ASM2d 全厂拓扑与当前目标下重新仿真，不直接采信历史记录，不写现场。",
                    replay.entry_id,
                    replay
                        .recorded_cost
                        .map(|cost| format!("{cost:.5}"))
                        .unwrap_or_else(|| "—".to_owned())
                ),
                "history_best_replay",
                "cost",
                "history_controls",
            );
            variant_controls.push((
                "history_best_replay".to_owned(),
                Some(id),
                replay.controls.clone(),
            ));
            history_context["replay_variant"] = json!("history_best_replay");
            history_context["replay_source_entry"] = json!(replay.entry_id);
            history_context["replay_source_id"] = json!(replay.source_id);
            history_context["replay_recorded_cost"] = json!(replay.recorded_cost);
        } else {
            history_context["replay_skipped_reason"] =
                json!("historical best controls equal the current baseline");
        }
    } else if history_context["sampled_entries"].as_u64().unwrap_or(0) > 0 {
        history_context["replay_skipped_reason"] =
            json!("no valid replayable historical controls within the safe control bounds");
    }

    if variant_controls.is_empty() {
        return Err(
            "no auto-lab variant could be generated at the current control bounds".to_owned(),
        );
    }

    let mut variants = Vec::new();
    for (index, (name, hypothesis_id, controls)) in variant_controls.iter().enumerate() {
        let outcome = simulate_controls(&config, controls, &request.goal, request.duration_min)?;
        let delta_cost_pct = if baseline_outcome.cost.abs() > 1.0e-12 {
            (outcome.cost - baseline_outcome.cost) / baseline_outcome.cost.abs() * 100.0
        } else {
            0.0
        };
        let outcome_summary = format!(
            "COD {:.2} / BOD5 {:.2} / SS {:.2} / NH4-N {:.2} / TN {:.2} / TP {:.3}，曝气 {:.0}，成本 {:.5}，{}",
            outcome.cod,
            outcome.bod,
            outcome.ss,
            outcome.nh4_n,
            outcome.tn,
            outcome.tp,
            outcome.aeration_load,
            outcome.cost,
            if outcome.feasible { "达标" } else { "越界" }
        );
        variants.push(AutoLabVariant {
            name: name.clone(),
            hypothesis_id: hypothesis_id.clone(),
            controls: controls.clone(),
            outcome,
            delta_cost_pct,
            delta_tn: 0.0,
            delta_tp: 0.0,
            delta_aeration: 0.0,
            rank: None,
            pareto_optimal: false,
            outcome_summary,
        });
        let _ = index;
    }
    for variant in &mut variants {
        variant.delta_tn = variant.outcome.tn - baseline_outcome.tn;
        variant.delta_tp = variant.outcome.tp - baseline_outcome.tp;
        variant.delta_aeration = variant.outcome.aeration_load - baseline_outcome.aeration_load;
    }

    // Rank variants by (violation magnitude, cost, original order).
    let mut ranked_indices: Vec<usize> = (0..variants.len()).collect();
    ranked_indices.sort_by(|&a, &b| {
        variants[a]
            .outcome
            .violation_magnitude
            .total_cmp(&variants[b].outcome.violation_magnitude)
            .then_with(|| {
                variants[a]
                    .outcome
                    .cost
                    .total_cmp(&variants[b].outcome.cost)
            })
            .then_with(|| a.cmp(&b))
    });
    let ranking: Vec<String> = ranked_indices
        .iter()
        .map(|&index| variants[index].name.clone())
        .collect();
    for (position, &index) in ranked_indices.iter().enumerate() {
        variants[index].rank = Some(position + 1);
    }

    // Pareto frontier over (cost, TN, TP), lower is better. Include baseline
    // as a reference point; only variants are eligible as strategy candidate.
    let mut points: Vec<(String, f64, f64, f64, Option<usize>)> = vec![(
        "baseline".to_owned(),
        baseline_outcome.cost,
        baseline_outcome.tn,
        baseline_outcome.tp,
        None,
    )];
    for (index, variant) in variants.iter().enumerate() {
        points.push((
            variant.name.clone(),
            variant.outcome.cost,
            variant.outcome.tn,
            variant.outcome.tp,
            Some(index),
        ));
    }
    let mut pareto_front = Vec::new();
    for (i, point) in points.iter().enumerate() {
        let dominated = points.iter().enumerate().any(|(j, other)| {
            if i == j {
                return false;
            }
            let eps = |value: f64| 1.0e-4 * value.abs().max(1.0);
            let no_worse = other.1 <= point.1 + eps(point.1)
                && other.2 <= point.2 + eps(point.2)
                && other.3 <= point.3 + eps(point.3);
            let better = other.1 < point.1 - eps(point.1)
                || other.2 < point.2 - eps(point.2)
                || other.3 < point.3 - eps(point.3);
            no_worse && better
        });
        if !dominated {
            pareto_front.push(point.0.clone());
            if let Some(variant_index) = point.4 {
                variants[variant_index].pareto_optimal = true;
            }
        }
    }

    // Best feasible variant that improves either cost or violation magnitude
    // over the baseline; it becomes the strategy candidate for the gate.
    let best_index = ranked_indices.iter().copied().find(|&index| {
        let variant = &variants[index];
        variant.outcome.feasible
            && variant.outcome.violation_magnitude <= baseline_outcome.violation_magnitude + 1.0e-6
            && variant.outcome.cost < baseline_outcome.cost * 0.999
    });
    let best_variant = best_index.map(|index| variants[index].name.clone());
    let candidate_controls = best_index
        .map(|index| variants[index].controls.clone())
        .unwrap_or_else(|| baseline_controls.clone());
    let candidate_name = best_variant
        .as_deref()
        .map(|name| format!("自动实验策略：{name}"))
        .unwrap_or_else(|| "自动实验策略：无改进".to_owned());

    // Scenario regression gate for the candidate recipe.
    let strategy_id = Uuid::new_v4().to_string();
    let mut checks = Vec::new();
    let mut benchmark = Vec::new();
    let mut reasons = Vec::new();
    if best_index.is_none() {
        reasons
            .push("no feasible variant improved the baseline cost; candidate rejected".to_owned());
        checks.push(AutoLabCheck {
            name: "variant_improved_baseline".to_owned(),
            passed: false,
            detail: "no variant was feasible with cost below 0.999 × baseline".to_owned(),
        });
    } else {
        checks.push(AutoLabCheck {
            name: "variant_improved_baseline".to_owned(),
            passed: true,
            detail: format!(
                "best variant {} improved nominal cost {:.5} → {:.5}",
                best_variant.as_deref().unwrap_or("—"),
                baseline_outcome.cost,
                variants[best_index.unwrap_or(0)].outcome.cost
            ),
        });
    }
    let mut all_scenarios_ok = true;
    let mut all_guardrails_ok = true;
    let mut cost_degradation_within_limit = true;
    let mut scenarios_completed = 0usize;
    if best_index.is_some() {
        for scenario in REGRESSION_SCENARIOS {
            let scoped = match apply_scenario_config(&config, scenario) {
                Ok(scoped) => scoped,
                Err(error) => {
                    all_scenarios_ok = false;
                    reasons.push(format!(
                        "scenario {} config error: {error}",
                        scenario.as_str()
                    ));
                    continue;
                }
            };
            let baseline = match simulate_controls(
                &scoped,
                &baseline_controls,
                &request.goal,
                request.duration_min,
            ) {
                Ok(outcome) => outcome,
                Err(error) => {
                    all_scenarios_ok = false;
                    reasons.push(format!(
                        "scenario {} baseline failed: {error}",
                        scenario.as_str()
                    ));
                    continue;
                }
            };
            let candidate = match simulate_controls(
                &scoped,
                &candidate_controls,
                &request.goal,
                request.duration_min,
            ) {
                Ok(outcome) => outcome,
                Err(error) => {
                    all_scenarios_ok = false;
                    reasons.push(format!(
                        "scenario {} candidate failed: {error}",
                        scenario.as_str()
                    ));
                    continue;
                }
            };
            scenarios_completed += 1;
            let candidate_guardrail_ok = candidate.violation_magnitude
                <= baseline.violation_magnitude + 1.0e-6
                && (candidate.feasible || !baseline.feasible);
            if !candidate_guardrail_ok {
                all_guardrails_ok = false;
            }
            let degradation_pct = if baseline.cost.abs() > 1.0e-12 {
                (candidate.cost - baseline.cost) / baseline.cost.abs() * 100.0
            } else {
                0.0
            };
            if degradation_pct > 2.0 {
                cost_degradation_within_limit = false;
            }
            benchmark.push(json!({
                "scenario": scenario.as_str(),
                "baseline": { "outcome": baseline, "feasible": baseline.feasible, "cost": baseline.cost },
                "candidate": { "outcome": candidate, "feasible": candidate.feasible, "cost": candidate.cost },
                "cost_delta_pct": degradation_pct,
                "guardrail_ok": candidate_guardrail_ok,
            }));
        }
        checks.push(AutoLabCheck {
            name: "scenario_matrix_complete".to_owned(),
            passed: scenarios_completed == REGRESSION_SCENARIOS.len(),
            detail: format!(
                "{scenarios_completed}/{} regression scenarios simulated",
                REGRESSION_SCENARIOS.len()
            ),
        });
        checks.push(AutoLabCheck {
            name: "candidate_guardrails_in_all_scenarios".to_owned(),
            passed: all_guardrails_ok,
            detail: if all_guardrails_ok {
                "candidate did not add feasibility violations and never worsened baseline violation magnitude in any scenario"
                    .to_owned()
            } else {
                "candidate became infeasible against a feasible baseline or worsened violation magnitude in at least one scenario"
                    .to_owned()
            },
        });
        checks.push(AutoLabCheck {
            name: "worst_cost_degradation_within_2pct".to_owned(),
            passed: cost_degradation_within_limit,
            detail: "each scenario candidate cost must be within +2% of baseline".to_owned(),
        });
        let baseline_mean = benchmark
            .iter()
            .filter_map(|row| row["baseline"]["cost"].as_f64())
            .sum::<f64>()
            / benchmark.len().max(1) as f64;
        let candidate_mean = benchmark
            .iter()
            .filter_map(|row| row["candidate"]["cost"].as_f64())
            .sum::<f64>()
            / benchmark.len().max(1) as f64;
        let mean_improved = candidate_mean < baseline_mean * 0.999;
        checks.push(AutoLabCheck {
            name: "mean_cost_improved_over_scenarios".to_owned(),
            passed: mean_improved,
            detail: format!(
                "mean cost {:.5} → {:.5} (delta {:.2}%)",
                baseline_mean,
                candidate_mean,
                if baseline_mean.abs() > 1.0e-12 {
                    (candidate_mean - baseline_mean) / baseline_mean.abs() * 100.0
                } else {
                    0.0
                }
            ),
        });
        if !all_scenarios_ok
            || !all_guardrails_ok
            || !mean_improved
            || !cost_degradation_within_limit
        {
            reasons.push(
                "scenario regression gate failed; strategy candidate rejected and not eligible for AI cycles"
                    .to_owned(),
            );
        }
    }
    if history_context["replay_variant"].as_str() == Some("history_best_replay") {
        checks.push(AutoLabCheck {
            name: "historical_replay_evaluated".to_owned(),
            passed: true,
            detail: format!(
                "historical knowledge entry {} controls re-simulated by the current ASM2d full plant and ranked with the deterministic variants",
                history_context["replay_source_entry"]
                    .as_str()
                    .unwrap_or("unknown")
            ),
        });
    }
    let regression_passed = checks.iter().all(|check| check.passed)
        && checks
            .iter()
            .any(|check| check.name == "variant_improved_baseline" && check.passed);
    let strategy_status = if regression_passed {
        "accepted".to_owned()
    } else {
        "rejected".to_owned()
    };
    if regression_passed {
        reasons.clear();
    }
    let strategy = AutoLabStrategy {
        id: strategy_id.clone(),
        name: candidate_name,
        status: strategy_status.clone(),
        change: candidate_controls.clone(),
        benchmark,
        regression: json!({
            "passed": regression_passed,
            "scenario_count": scenarios_completed,
            "checks": checks,
        }),
        checks,
        reasons,
        created_at,
    };

    // Knowledge entries: one per hypothesis, plus one experiment summary and
    // one strategy entry. Every summary is derived from measured simulation
    // outcomes; no unsupported claim is written.
    let mut knowledge_ids = Vec::new();
    let mut knowledge_entries = Vec::new();
    for hypothesis in &hypotheses {
        let variant = variants
            .iter()
            .find(|variant| variant.name == hypothesis.variant);
        let (supported, summary, evidence) = match variant {
            Some(variant) => {
                let supported = if hypothesis.metric == "tn" {
                    variant.outcome.feasible && variant.outcome.tn < baseline_outcome.tn - 1.0e-6
                } else {
                    variant.outcome.feasible
                        && variant.outcome.cost < baseline_outcome.cost - 1.0e-9
                };
                let summary = format!(
                    "{}：基线成本 {:.5} / TN {:.2} / TP {:.3}；{} 成本 {:.5}（{:+.2}%） / TN {:.2}（{:+.2}） / TP {:.3}（{:+.3}），{}；假设{}。",
                    hypothesis.id,
                    baseline_outcome.cost,
                    baseline_outcome.tn,
                    baseline_outcome.tp,
                    hypothesis.variant,
                    variant.outcome.cost,
                    variant.delta_cost_pct,
                    variant.outcome.tn,
                    variant.delta_tn,
                    variant.outcome.tp,
                    variant.delta_tp,
                    if variant.outcome.feasible { "达标" } else { "越界" },
                    if supported { "得到本次仿真支持" } else { "未得到本次仿真支持" }
                );
                let evidence = json!({
                    "hypothesis": hypothesis,
                    "baseline": baseline_outcome,
                    "variant": variant,
                    "supported": supported,
                    "criterion": format!("feasible and {} improves baseline", hypothesis.metric),
                });
                (supported, summary, evidence)
            }
            None => (
                false,
                format!("{}：对应变体未执行，不能判定假设支持。", hypothesis.id),
                json!({"hypothesis": hypothesis, "supported": false}),
            ),
        };
        let _ = supported;
        let entry_id = Uuid::new_v4().to_string();
        knowledge_ids.push(entry_id.clone());
        knowledge_entries.push(KnowledgeEntryRecord {
            id: entry_id,
            kind: "hypothesis".to_owned(),
            title: format!("假设 {}：{}", hypothesis.id, hypothesis.statement),
            summary,
            evidence_json: evidence.to_string(),
            tags_json: json!(["autolab", "hypothesis", hypothesis.metric]).to_string(),
            source_id: Some(run_id.clone()),
            created_at,
        });
    }
    let experiment_id = Uuid::new_v4().to_string();
    knowledge_ids.push(experiment_id.clone());
    let experiment_summary = format!(
        "自动实验 {}：基线成本 {:.5}；{} 个变体；排名 {}；Pareto 前沿 {}；最佳可行改进 {}。",
        request.name.trim(),
        baseline_outcome.cost,
        variants.len(),
        ranking.join(" > "),
        pareto_front.join(", "),
        best_variant.as_deref().unwrap_or("无")
    );
    knowledge_entries.push(KnowledgeEntryRecord {
        id: experiment_id,
        kind: "experiment".to_owned(),
        title: format!("自动实验：{}", request.name.trim()),
        summary: experiment_summary.clone(),
        evidence_json: json!({
            "run_id": run_id,
            "goal": request.goal,
            "duration_min": request.duration_min,
            "baseline": baseline_outcome,
            "variants": variants,
            "ranking": ranking,
            "pareto_front": pareto_front,
            "best_variant": best_variant,
            "history_context": history_context,
        })
        .to_string(),
        tags_json: json!(["autolab", "experiment"]).to_string(),
        source_id: Some(run_id.clone()),
        created_at,
    });
    let strategy_knowledge_id = Uuid::new_v4().to_string();
    knowledge_ids.push(strategy_knowledge_id.clone());
    knowledge_entries.push(KnowledgeEntryRecord {
        id: strategy_knowledge_id,
        kind: "strategy".to_owned(),
        title: format!("策略候选：{}", strategy.name),
        summary: format!(
            "策略候选 {}：状态 {}；回归门 {}；基准情景 {} 个；原因：{}",
            strategy.id,
            strategy.status,
            if regression_passed {
                "通过"
            } else {
                "未通过"
            },
            strategy.benchmark.len(),
            if strategy.reasons.is_empty() {
                "全部检查通过".to_owned()
            } else {
                strategy.reasons.join("；")
            }
        ),
        evidence_json: json!({
            "strategy": strategy,
            "baseline_controls": baseline_controls,
            "candidate_controls": candidate_controls,
            "source_run_id": run_id,
        })
        .to_string(),
        tags_json: json!(["autolab", "strategy", strategy.status]).to_string(),
        source_id: Some(run_id.clone()),
        created_at,
    });

    let strategy_record = StrategyCandidateRecord {
        id: strategy.id.clone(),
        name: strategy.name.clone(),
        status: strategy.status.clone(),
        change_json: serde_json::to_string(&strategy.change).map_err(|error| error.to_string())?,
        benchmark_json: serde_json::to_string(&strategy.benchmark)
            .map_err(|error| error.to_string())?,
        regression_json: serde_json::to_string(&strategy.regression)
            .map_err(|error| error.to_string())?,
        source_run_id: Some(run_id.clone()),
        created_at,
    };
    store
        .insert_strategy_candidate(&strategy_record)
        .map_err(|error| error.to_string())?;

    let result = AutoLabResult {
        id: run_id.clone(),
        name: request.name.trim().to_owned(),
        status: "completed".to_owned(),
        created_at,
        model: "asm2d",
        simulation_only: true,
        field_write: false,
        goal: request.goal.clone(),
        duration_min: request.duration_min,
        baseline: AutoLabPoint {
            label: "baseline".to_owned(),
            controls: baseline_controls.clone(),
            outcome: baseline_outcome,
        },
        hypotheses,
        variants,
        ranking,
        pareto_front,
        best_variant,
        strategy_candidate: strategy.clone(),
        knowledge_ids,
        history_context: history_context.clone(),
        notes: vec![
            "假设由确定性策略从当前控制量与安全边界生成，不代表现场因果证明。".to_owned(),
            "成本为 0.0.41 曝气负荷代理 + 0.02×归一化出水；不是电表或药剂账单。".to_owned(),
            "只有 accepted 策略候选有资格进入后续 AI 闭环候选；field_write 永远为 false。"
                .to_owned(),
        ],
        evidence_note: "全部数值来自本机 ASM2d 全厂仿真，不是现场实测；auto-lab 仅仿真内实验。",
    };
    let result_json = serde_json::to_string(&result).map_err(|error| error.to_string())?;
    for entry in &knowledge_entries {
        store
            .insert_knowledge_entry(entry)
            .map_err(|error| error.to_string())?;
    }
    store
        .insert_autolab_run(&AutoLabRunRecord {
            id: run_id.clone(),
            name: result.name.clone(),
            status: result.status.clone(),
            request_json: serde_json::to_string(request).map_err(|error| error.to_string())?,
            result_json: Some(result_json.clone()),
            created_at,
            updated_at: created_at,
        })
        .map_err(|error| error.to_string())?;
    store
        .append_audit(
            "autolab.completed",
            actor,
            &run_id,
            None,
            None,
            &format!(
                "variants={} best_variant={} strategy_id={} strategy_status={} regression_passed={} history_entries={} history_samples={} history_replay={} simulation_only=true field_write=false",
                result.variants.len(),
                result.best_variant.as_deref().unwrap_or("none"),
                strategy.id,
                strategy.status,
                regression_passed,
                result.history_context["backfilled_entries"].as_u64().unwrap_or(0),
                result.history_context["sampled_entries"].as_u64().unwrap_or(0),
                result.history_context["replay_variant"].as_str().unwrap_or("none")
            ),
        )
        .map_err(|error| error.to_string())?;
    store
        .append_audit(
            "strategy.evaluated",
            actor,
            &strategy.id,
            None,
            None,
            &format!(
                "status={} regression_passed={} scenarios={} reasons={}",
                strategy.status,
                regression_passed,
                strategy.benchmark.len(),
                if strategy.reasons.is_empty() {
                    "none".to_owned()
                } else {
                    strategy.reasons.join("; ")
                }
            ),
        )
        .map_err(|error| error.to_string())?;

    serde_json::to_value(result).map_err(|error| error.to_string())
}

pub fn autolab_run_view(record: &AutoLabRunRecord) -> Value {
    let request = serde_json::from_str::<Value>(&record.request_json).unwrap_or(Value::Null);
    let result = record
        .result_json
        .as_deref()
        .and_then(|raw| serde_json::from_str::<Value>(raw).ok());
    json!({
        "id": record.id,
        "name": record.name,
        "status": record.status,
        "request": request,
        "result": result,
        "created_at": record.created_at,
        "updated_at": record.updated_at,
    })
}

pub fn knowledge_entry_view(record: &KnowledgeEntryRecord) -> Value {
    let evidence = serde_json::from_str::<Value>(&record.evidence_json).unwrap_or(Value::Null);
    let tags = serde_json::from_str::<Value>(&record.tags_json).unwrap_or(Value::Null);
    json!({
        "id": record.id,
        "kind": record.kind,
        "title": record.title,
        "summary": record.summary,
        "evidence": evidence,
        "tags": tags,
        "source_id": record.source_id,
        "created_at": record.created_at,
    })
}

pub fn strategy_candidate_view(record: &StrategyCandidateRecord) -> Value {
    let change = serde_json::from_str::<Value>(&record.change_json).unwrap_or(Value::Null);
    let benchmark = serde_json::from_str::<Value>(&record.benchmark_json).unwrap_or(Value::Null);
    let regression = serde_json::from_str::<Value>(&record.regression_json).unwrap_or(Value::Null);
    json!({
        "id": record.id,
        "name": record.name,
        "status": record.status,
        "change": change,
        "benchmark": benchmark,
        "regression": regression,
        "source_run_id": record.source_run_id,
        "created_at": record.created_at,
        "simulation_only": true,
        "field_write": false,
    })
}

fn format_issues(errors: Vec<FieldError>) -> String {
    errors
        .into_iter()
        .map(|error| format!("{}: {}", error.field, error.detail))
        .collect::<Vec<_>>()
        .join("; ")
}

fn simulate_controls(
    config: &Value,
    controls: &StudyControls,
    goal: &AutomationGoal,
    duration_min: f64,
) -> Result<OutcomeMetrics, String> {
    let mut patched = config.clone();
    if !apply_controls(&mut patched, controls) {
        return Err("control patch could not be applied to the ASM2d config".to_owned());
    }
    let request = ExperimentRequest {
        name: "autolab".to_owned(),
        model: ModelKind::Asm2d,
        config: patched,
        duration_min,
        dt_min: 1.0,
        sample_every_min: duration_min,
        sludge_days: 30.0,
        sludge_dt_days: 0.002,
        max_iterations: 0,
        relaxation: 0.0,
    };
    request.validate().map_err(|issues| {
        issues
            .iter()
            .map(|issue| format!("{}: {}", issue.field, issue.detail))
            .collect::<Vec<_>>()
            .join("; ")
    })?;
    let result = run_experiment(&request, &|| false, &|_| {}).map_err(|error| error.to_string())?;
    outcome_from_snapshot(&result.snapshot, ModelKind::Asm2d, goal)
}

fn set_control(controls: &mut StudyControls, name: &str, value: f64) {
    match name {
        "do_setpoint" => controls.do_setpoint = Some(value),
        "internal_recirc" => controls.internal_recirc = Some(value),
        "ras_ratio" => controls.ras_ratio = Some(value),
        "was_ratio" => controls.was_ratio = Some(value),
        "pac_dose" => controls.pac_dose = Some(value),
        _ => {}
    }
}

#[derive(Debug, Clone)]
struct HistoryReplay {
    entry_id: String,
    source_id: String,
    recorded_cost: Option<f64>,
    controls: StudyControls,
}

/// Read backfilled historical knowledge and turn the best replayable decision
/// controls into a computed auto-lab variant. History is never trusted as a
/// conclusion: the controls are validated against the same field interlock
/// bounds and re-simulated by the current ASM2d plant in the normal variant
/// loop. This bridges backfill -> autolab regression sample without writing
/// any field point.
fn load_history_context(
    store: &Store,
    baseline: &StudyControls,
) -> Result<(Value, Option<HistoryReplay>), String> {
    let entries = store
        .list_knowledge_entries(200, None, None)
        .map_err(|error| error.to_string())?;
    let mut decision_histories = 0usize;
    let mut experiment_histories = 0usize;
    let mut samples = Vec::new();
    let mut replay: Option<HistoryReplay> = None;
    for entry in entries.iter() {
        if entry.kind == "experiment_history" {
            experiment_histories += 1;
            continue;
        }
        if entry.kind != "decision_history" {
            continue;
        }
        decision_histories += 1;
        let evidence = serde_json::from_str::<Value>(&entry.evidence_json).unwrap_or(Value::Null);
        let outcome = evidence
            .get("final_outcome")
            .cloned()
            .unwrap_or(Value::Null);
        let recorded_cost = outcome
            .get("cost")
            .and_then(Value::as_f64)
            .filter(|value| value.is_finite());
        let recorded_feasible = outcome.get("feasible").and_then(Value::as_bool);
        let controls_value = evidence
            .get("final_controls")
            .cloned()
            .unwrap_or(Value::Null);
        let parsed_controls = serde_json::from_value::<StudyControls>(controls_value.clone()).ok();
        let merged_controls = parsed_controls
            .as_ref()
            .map(|controls| merge_controls(baseline, controls));
        let validation = merged_controls
            .as_ref()
            .map(validate_history_controls)
            .unwrap_or_else(|| Err("final_controls missing or invalid".to_owned()));
        let valid = validation.is_ok();
        if samples.len() < 5 {
            samples.push(json!({
                "entry_id": entry.id,
                "source_id": entry.source_id,
                "title": entry.title,
                "recorded_cost": recorded_cost,
                "recorded_feasible": recorded_feasible,
                "controls_valid": valid,
                "invalid_reason": validation.as_ref().err(),
                "final_controls": controls_value,
            }));
        }
        if !valid || recorded_feasible == Some(false) {
            continue;
        }
        let controls = merged_controls.expect("validated controls exist");
        let candidate = HistoryReplay {
            entry_id: entry.id.clone(),
            source_id: entry.source_id.clone().unwrap_or_default(),
            recorded_cost,
            controls,
        };
        let replace = match &replay {
            None => true,
            Some(current) => {
                let current_key = current.recorded_cost.unwrap_or(f64::INFINITY);
                let candidate_key = candidate.recorded_cost.unwrap_or(f64::INFINITY);
                candidate_key.total_cmp(&current_key).is_lt()
            }
        };
        if replace {
            replay = Some(candidate);
        }
    }
    let total_history = decision_histories + experiment_histories;
    let sampled_entries = samples.len();
    let context = json!({
        "backfilled_entries": total_history,
        "decision_histories": decision_histories,
        "experiment_histories": experiment_histories,
        "sampled_entries": sampled_entries,
        "samples": samples,
        "replay_variant": null,
        "replay_source_entry": null,
        "replay_source_id": null,
        "replay_recorded_cost": null,
        "note": "读取知识库已归集的 history 条目；仅把合法且历史可行的 final_controls 作为待重算变体，重新用当前 ASM2d 全厂仿真，不直接采信历史结论，不写现场",
    });
    Ok((context, replay))
}

fn merge_controls(baseline: &StudyControls, historical: &StudyControls) -> StudyControls {
    StudyControls {
        do_setpoint: historical.do_setpoint.or(baseline.do_setpoint),
        internal_recirc: historical.internal_recirc.or(baseline.internal_recirc),
        ras_ratio: historical.ras_ratio.or(baseline.ras_ratio),
        was_ratio: historical.was_ratio.or(baseline.was_ratio),
        pac_dose: historical.pac_dose.or(baseline.pac_dose),
    }
}

fn validate_history_controls(controls: &StudyControls) -> Result<(), String> {
    let values = [
        ("do_setpoint", controls.do_setpoint, "aerobic.do", 1.0),
        (
            "internal_recirc",
            controls.internal_recirc,
            "anoxic.recirc",
            1.0,
        ),
        ("ras_ratio", controls.ras_ratio, "clarifier.ras", 500.0),
        ("was_ratio", controls.was_ratio, "clarifier.was", 1000.0),
        ("pac_dose", controls.pac_dose, "pac.dose", 1.0),
    ];
    for (control, value, point_id, scale) in values {
        let Some(value) = value.filter(|value| value.is_finite()) else {
            return Err(format!("{control} is missing or not finite"));
        };
        let mapping = crate::field::FIELD_MAPPINGS
            .iter()
            .find(|mapping| mapping.point_id == point_id)
            .ok_or_else(|| format!("{control} has no field mapping"))?;
        let engineering = value * scale;
        if engineering < mapping.interlock_min - 1.0e-9
            || engineering > mapping.interlock_max + 1.0e-9
        {
            return Err(format!(
                "{control}={value} (engineering {engineering}) outside safe range [{}, {}] for {point_id}",
                mapping.interlock_min, mapping.interlock_max
            ));
        }
    }
    Ok(())
}

fn backfill_now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or_default()
}

fn compact_json(value: &Value) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "{}".to_owned())
}

/// Backfill historical experiment and AI decision-cycle records into the
/// evidence-backed knowledge base. Deterministic ids (`kn-hist-exp-<id>`,
/// `kn-hist-dc-<id>`) make repeated calls idempotent; existing entries are
/// counted as skipped and never overwritten.
pub fn backfill_historical_knowledge(
    store: &Store,
    limit: usize,
    actor: &str,
) -> Result<Value, String> {
    let limit = limit.clamp(1, 200);
    let now = backfill_now_unix();
    let mut scanned_experiments = 0_usize;
    let mut inserted_experiments = 0_usize;
    let mut skipped_experiments = 0_usize;
    let mut scanned_decision_cycles = 0_usize;
    let mut inserted_decision_cycles = 0_usize;
    let mut skipped_decision_cycles = 0_usize;
    let mut entry_ids: Vec<String> = Vec::new();

    // Experiments: scan newest first across all statuses, index succeeded runs.
    let mut offset = 0_usize;
    while scanned_experiments < limit {
        let page_size = (limit - scanned_experiments).min(100);
        let (records, next) = store
            .list(None, page_size, offset)
            .map_err(|error| error.to_string())?;
        if records.is_empty() {
            break;
        }
        for record in &records {
            if scanned_experiments >= limit {
                break;
            }
            scanned_experiments += 1;
            if record.status != "succeeded" {
                continue;
            }
            let request =
                serde_json::from_str::<Value>(&record.request_json).unwrap_or(Value::Null);
            let result = record
                .result_json
                .as_deref()
                .and_then(|raw| serde_json::from_str::<Value>(raw).ok())
                .unwrap_or(Value::Null);
            let effluent = result.get("effluent").cloned().unwrap_or(Value::Null);
            let id = format!("kn-hist-exp-{}", record.id);
            let evidence = json!({
                "source": "historical_backfill",
                "experiment_id": record.id,
                "name": record.name,
                "model": record.model,
                "status": record.status,
                "duration_min": request.get("duration_min"),
                "dt_min": request.get("dt_min"),
                "effluent": effluent,
                "result_keys": result.as_object().map(|map| map.keys().cloned().collect::<Vec<_>>()).unwrap_or_default(),
                "note": "归档自历史实验记录；数值来自当时仿真，不是现场实测；详细结果见 GET /api/v1/experiments/<id>",
            });
            let entry = KnowledgeEntryRecord {
                id: id.clone(),
                kind: "experiment_history".to_owned(),
                title: format!("历史实验复盘 · {} · {}", record.name, record.model),
                summary: format!(
                    "model={} status={} duration_min={} · 入口 /api/v1/experiments/{}",
                    record.model,
                    record.status,
                    request
                        .get("duration_min")
                        .map(|v| v.to_string())
                        .unwrap_or_else(|| "—".to_owned()),
                    record.id
                ),
                evidence_json: compact_json(&evidence),
                tags_json: compact_json(&json!([
                    "history",
                    "experiment",
                    record.model,
                    record.status
                ])),
                source_id: Some(record.id.clone()),
                created_at: now,
            };
            match store.insert_knowledge_entry_if_absent(&entry) {
                Ok(true) => {
                    inserted_experiments += 1;
                    entry_ids.push(id);
                }
                Ok(false) => skipped_experiments += 1,
                Err(error) => return Err(error.to_string()),
            }
        }
        if records.len() < page_size || next.is_none() {
            break;
        }
        offset += records.len();
    }

    // Decision cycles: index completed/failed runs, keep compact evidence.
    let cycles = store
        .list_decision_cycles(limit)
        .map_err(|error| error.to_string())?;
    for cycle in &cycles {
        if cycle.status == "running" {
            continue;
        }
        scanned_decision_cycles += 1;
        let summary = cycle
            .summary_json
            .as_deref()
            .and_then(|raw| serde_json::from_str::<Value>(raw).ok())
            .unwrap_or(Value::Null);
        let id = format!("kn-hist-dc-{}", cycle.id);
        let evidence = json!({
            "source": "historical_backfill",
            "decision_cycle_id": cycle.id,
            "name": cycle.name,
            "mode": cycle.mode,
            "status": cycle.status,
            "provider": cycle.provider,
            "model": cycle.model,
            "degraded": cycle.degraded,
            "cycles_completed": cycle.cycles_completed,
            "cycles_requested": cycle.cycles_requested,
            "goal": summary.get("goal"),
            "executed_actions": summary.get("executed_actions"),
            "guardrail_blocks": summary.get("guardrail_blocks"),
            "estimation_blocks": summary.get("estimation_blocks"),
            "mpc_candidates_generated": summary.get("mpc_candidates_generated"),
            "mpc_executed": summary.get("mpc_executed"),
            "strategy_adopted": summary.get("strategy_adopted"),
            "field_execution": summary.get("field_execution"),
            "initial_controls": summary.get("initial_controls"),
            "final_controls": summary.get("final_controls"),
            "final_outcome": summary.get("final_outcome"),
            "error": cycle.error,
            "note": "归档自历史 AI 决策链；详细步骤见 GET /api/v1/ai/cycles/<id>",
        });
        let entry = KnowledgeEntryRecord {
            id: id.clone(),
            kind: "decision_history".to_owned(),
            title: format!("历史 AI 闭环复盘 · {}", cycle.name),
            summary: format!(
                "status={} cycles={}/{} executed={} guardrail_blocks={} degraded={} model={} · 入口 /api/v1/ai/cycles/{}",
                cycle.status,
                cycle.cycles_completed,
                cycle.cycles_requested,
                summary.get("executed_actions").map(|v| v.to_string()).unwrap_or_else(|| "—".to_owned()),
                summary.get("guardrail_blocks").map(|v| v.to_string()).unwrap_or_else(|| "—".to_owned()),
                cycle.degraded,
                cycle.model,
                cycle.id
            ),
            evidence_json: compact_json(&evidence),
            tags_json: compact_json(&json!(["history", "decision_cycle", cycle.status, cycle.model])),
            source_id: Some(cycle.id.clone()),
            created_at: now,
        };
        match store.insert_knowledge_entry_if_absent(&entry) {
            Ok(true) => {
                inserted_decision_cycles += 1;
                entry_ids.push(id);
            }
            Ok(false) => skipped_decision_cycles += 1,
            Err(error) => return Err(error.to_string()),
        }
    }

    let inserted_total = inserted_experiments + inserted_decision_cycles;
    let skipped_total = skipped_experiments + skipped_decision_cycles;
    let audit = store
        .append_audit(
            "knowledge.backfill",
            actor,
            "knowledge",
            None,
            None,
            &format!(
                "scanned_experiments={scanned_experiments} scanned_decision_cycles={scanned_decision_cycles} inserted={inserted_total} skipped_existing={skipped_total} limit={limit} source=historical_records"
            ),
        )
        .map_err(|error| error.to_string())?;
    Ok(json!({
        "scanned_experiments": scanned_experiments,
        "scanned_decision_cycles": scanned_decision_cycles,
        "inserted": inserted_total,
        "inserted_experiments": inserted_experiments,
        "inserted_decision_cycles": inserted_decision_cycles,
        "skipped_existing": skipped_total,
        "skipped_experiments": skipped_experiments,
        "skipped_decision_cycles": skipped_decision_cycles,
        "entry_ids": entry_ids,
        "audit_seq": audit.seq,
        "note": "历史归档只读复盘，不改写历史决策、不触发执行、不写现场",
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request() -> AutoLabRequest {
        AutoLabRequest {
            name: "autolab-test".to_owned(),
            model: ModelKind::Asm2d,
            config: None,
            goal: AutomationGoal::default(),
            duration_min: 1440.0,
        }
    }

    #[test]
    fn auto_lab_runs_experiments_writes_knowledge_and_gates_strategy() {
        let store = Store::in_memory(4).expect("store");
        let result = run_autolab(&store, &request(), "test-actor").expect("autolab run");
        assert_eq!(result["status"], "completed");
        assert_eq!(result["simulation_only"], true);
        assert_eq!(result["field_write"], false);
        assert!(result["variants"].as_array().unwrap().len() >= 3);
        assert!(result["ranking"]
            .as_array()
            .is_some_and(|items| !items.is_empty()));
        assert!(result["pareto_front"]
            .as_array()
            .is_some_and(|items| !items.is_empty()));
        let strategy = &result["strategy_candidate"];
        let status = strategy["status"].as_str().expect("strategy status");
        assert_eq!(
            status, "accepted",
            "fixture combo variant should pass the gate"
        );
        assert_eq!(strategy["regression"]["passed"], true);
        assert!(strategy["benchmark"]
            .as_array()
            .is_some_and(|rows| rows.len() == 5));
        assert!(store
            .latest_accepted_strategy()
            .expect("latest strategy")
            .is_some());
        let knowledge = store
            .list_knowledge_entries(50, None, None)
            .expect("knowledge list");
        assert!(knowledge.iter().any(|entry| entry.kind == "hypothesis"));
        assert!(knowledge.iter().any(|entry| entry.kind == "experiment"));
        assert!(knowledge.iter().any(|entry| entry.kind == "strategy"));
        let filtered = store
            .list_knowledge_entries(50, Some("strategy"), Some("策略"))
            .expect("filtered knowledge");
        assert!(filtered.iter().all(|entry| entry.kind == "strategy"));
        let runs = store.list_autolab_runs(10).expect("autolab runs");
        assert_eq!(runs.len(), 1);
    }

    fn history_entry(id: &str, kind: &str, evidence: Value) -> KnowledgeEntryRecord {
        KnowledgeEntryRecord {
            id: id.to_owned(),
            kind: kind.to_owned(),
            title: format!("history {id}"),
            summary: "historical test entry".to_owned(),
            evidence_json: evidence.to_string(),
            tags_json: json!(["history"]).to_string(),
            source_id: Some(id.to_owned()),
            created_at: 1_790_000_000,
        }
    }

    #[test]
    fn auto_lab_replays_best_backfilled_history_controls_as_computed_variant() {
        let store = Store::in_memory(4).expect("store");
        store
            .insert_knowledge_entry(&history_entry(
                "kn-hist-dc-old",
                "decision_history",
                json!({
                    "source": "historical_backfill",
                    "decision_cycle_id": "dc-old",
                    "final_controls": {
                        "do_setpoint": 1.35,
                        "internal_recirc": 2.4,
                        "ras_ratio": 1.0,
                        "was_ratio": 0.02,
                        "pac_dose": 20.0
                    },
                    "final_outcome": {"cost": 0.70, "feasible": true}
                }),
            ))
            .expect("insert better history");
        store
            .insert_knowledge_entry(&history_entry(
                "kn-hist-dc-newer-worse",
                "decision_history",
                json!({
                    "source": "historical_backfill",
                    "decision_cycle_id": "dc-newer",
                    "final_controls": {
                        "do_setpoint": 1.6,
                        "internal_recirc": 2.2,
                        "ras_ratio": 1.0,
                        "was_ratio": 0.02,
                        "pac_dose": 20.0
                    },
                    "final_outcome": {"cost": 0.90, "feasible": true}
                }),
            ))
            .expect("insert worse history");
        store
            .insert_knowledge_entry(&history_entry(
                "kn-hist-exp-1",
                "experiment_history",
                json!({"experiment_id": "exp-1"}),
            ))
            .expect("insert experiment history");

        let result = run_autolab(&store, &request(), "test-actor").expect("autolab run");
        let history = &result["history_context"];
        assert_eq!(history["backfilled_entries"], 3);
        assert_eq!(history["decision_histories"], 2);
        assert_eq!(history["experiment_histories"], 1);
        assert_eq!(history["replay_variant"], "history_best_replay");
        assert_eq!(history["replay_source_entry"], "kn-hist-dc-old");
        assert_eq!(history["replay_recorded_cost"], 0.70);
        let variants = result["variants"].as_array().expect("variants");
        let replay = variants
            .iter()
            .find(|variant| variant["name"] == "history_best_replay")
            .expect("history replay variant must be simulated");
        assert_eq!(replay["controls"]["do_setpoint"], 1.35);
        assert!(
            result["strategy_candidate"]["checks"]
                .as_array()
                .expect("checks")
                .iter()
                .any(|check| check["name"] == "historical_replay_evaluated"
                    && check["passed"] == true)
        );
        assert_eq!(result["simulation_only"], true);
        assert_eq!(result["field_write"], false);
        let experiment = store
            .list_knowledge_entries(50, Some("experiment"), None)
            .expect("experiment knowledge");
        assert!(experiment.iter().any(|entry| {
            entry.evidence_json.contains("history_context")
                && entry.evidence_json.contains("history_best_replay")
        }));
        let audits = store.list_audit(50).expect("audit");
        assert!(audits
            .iter()
            .any(|audit| audit.action == "autolab.completed"
                && audit.reason.contains("history_entries=3")
                && audit.reason.contains("history_samples=2")
                && audit.reason.contains("history_replay=history_best_replay")));
    }

    #[test]
    fn auto_lab_rejects_out_of_bounds_history_controls() {
        let store = Store::in_memory(4).expect("store");
        store
            .insert_knowledge_entry(&history_entry(
                "kn-hist-dc-bad",
                "decision_history",
                json!({
                    "decision_cycle_id": "dc-bad",
                    "final_controls": {
                        "do_setpoint": 99.0,
                        "internal_recirc": 2.0,
                        "ras_ratio": 1.0,
                        "was_ratio": 0.02,
                        "pac_dose": 20.0
                    },
                    "final_outcome": {"cost": 0.5, "feasible": true}
                }),
            ))
            .expect("insert bad history");
        let result = run_autolab(&store, &request(), "test-actor").expect("autolab run");
        let history = &result["history_context"];
        assert_eq!(history["backfilled_entries"], 1);
        assert!(history["replay_variant"].is_null());
        assert!(history["replay_skipped_reason"]
            .as_str()
            .unwrap_or_default()
            .contains("no valid replayable"));
        assert!(result["variants"]
            .as_array()
            .expect("variants")
            .iter()
            .all(|variant| variant["name"] != "history_best_replay"));
        assert_eq!(result["field_write"], false);
    }

    #[test]
    fn auto_lab_validates_model_and_duration() {
        let mut bad = request();
        bad.model = ModelKind::Asm1;
        bad.duration_min = 1.0;
        let errors = bad.validate().expect_err("bad autolab request");
        assert!(errors.iter().any(|error| error.field == "model"));
        assert!(errors.iter().any(|error| error.field == "duration_min"));
    }

    #[test]
    fn historical_knowledge_backfill_is_idempotent_and_audits() {
        let store = Store::in_memory(4).expect("store");
        let now = 1_790_000_000_i64;
        let cycle = crate::store::DecisionCycleRecord {
            id: "dc-hist-1".to_owned(),
            name: "历史闭环".to_owned(),
            mode: "auto".to_owned(),
            status: "succeeded".to_owned(),
            provider: "local-evidence".to_owned(),
            model: "deterministic-v1".to_owned(),
            degraded: false,
            cycles_requested: 2,
            cycles_completed: 2,
            request_json: "{}".to_owned(),
            summary_json: Some(
                json!({
                    "cycles_completed": 2,
                    "executed_actions": 2,
                    "guardrail_blocks": 0,
                    "final_controls": {"do_setpoint": 1.5},
                    "final_outcome": {"cod": 31.2}
                })
                .to_string(),
            ),
            error: None,
            created_at: now,
            updated_at: now,
        };
        store.create_decision_cycle(&cycle).expect("cycle");
        let first = backfill_historical_knowledge(&store, 20, "ops").expect("first backfill");
        assert_eq!(first["inserted_decision_cycles"], 1);
        assert_eq!(first["entry_ids"][0], "kn-hist-dc-dc-hist-1");
        assert!(first["audit_seq"].as_i64().unwrap_or(0) > 0);
        let second = backfill_historical_knowledge(&store, 20, "ops").expect("second backfill");
        assert_eq!(second["inserted"], 0);
        assert_eq!(second["skipped_existing"], 1);
        let entries = store
            .list_knowledge_entries(20, Some("decision_history"), Some("历史"))
            .expect("knowledge");
        assert_eq!(entries.len(), 1);
        assert!(entries[0].evidence_json.contains("dc-hist-1"));
        let audits = store.list_audit(20).expect("audit");
        assert!(audits
            .iter()
            .any(|record| record.action == "knowledge.backfill"));
    }
}
