//! Deterministic mission task plan for the AI decision loop (v0.2.12).
//!
//! The LLM may rank pre-verified candidates, but it never owns the plan's
//! targets, guardrails or state transitions. This module decomposes a goal
//! into six measurable milestones, a safety envelope, explicit replan rules
//! and post-run next actions. Every number comes from the request and the
//! deterministic EKF/simulation guard.

use serde_json::{json, Value};

use crate::automation::{AutomationMode, AutomationRequest, OutcomeMetrics, CONTROL_RULES};
use crate::estimation::EstimateGuard;
use crate::field::FieldExecutionPolicy;

pub const PLAN_SCHEMA: &str = "aquapilot.task-plan/1";

pub const MILESTONE_IDS: [&str; 6] = ["M1", "M2", "M3", "M4", "M5", "M6"];

const REPLAN_RULES: [(&str, &str, &str, &str, &str); 6] = [
    (
        "guard_untrusted",
        "EKF 守护检测到传感器故障、数据质量不足或不确定度越限",
        "阻断自动执行并保持当前控制（安全保持）；不基于坏数据写入任何动作",
        "P0",
        "critical",
    ),
    (
        "no_feasible_candidate",
        "没有任何候选同时满足全部出水/曝气/平衡硬约束",
        "不执行越界候选，记录告警并保持当前控制，等待下一周期重新评估",
        "P0",
        "warning",
    ),
    (
        "guardrail_blocked",
        "选中的候选未通过白名单、上下限、限速、联锁或目标护栏",
        "自动回退到下一个可行候选；没有可行回退时保持当前控制",
        "P0",
        "warning",
    ),
    (
        "llm_degraded",
        "远端 LLM 超时、未配置或返回非法选择",
        "自动回退本地确定性候选排序，闭环不中断",
        "P1",
        "info",
    ),
    (
        "objective_met",
        "最终出水指标与曝气负荷全部满足目标边界",
        "保持当前控制并进入持续监测；下一周期沿用同一目标滚动复评",
        "P1",
        "info",
    ),
    (
        "goal_violated",
        "运行结束时仍有硬约束越界或闭环被安全保持",
        "升级为人工复核事项；保留完整决策链与证据，不宣称达标",
        "P0",
        "warning",
    ),
];

fn effective_policy(request: &AutomationRequest, runtime_policy: &str) -> FieldExecutionPolicy {
    request.field_policy.unwrap_or_else(|| {
        FieldExecutionPolicy::parse(runtime_policy).unwrap_or(FieldExecutionPolicy::Simulation)
    })
}

#[allow(clippy::too_many_arguments)]
fn milestone(
    id: &str,
    title: &str,
    stage: &str,
    owner: &str,
    depends_on: &[&str],
    acceptance: &str,
    status: &str,
    detail: &str,
) -> Value {
    json!({
        "id": id,
        "title": title,
        "stage": stage,
        "owner": owner,
        "depends_on": depends_on,
        "acceptance": acceptance,
        "status": status,
        "detail": detail,
        "evidence": Value::Null,
    })
}

/// Build the initial deterministic plan from a validated request + EKF guard.
/// The plan is read-only: it describes what the loop will do and what would
/// trigger a replan, and never performs an action.
pub fn build_task_plan(
    request: &AutomationRequest,
    guard: &EstimateGuard,
    runtime_policy: &str,
    accepted_strategy: Option<(&str, &str)>,
) -> Value {
    let limits = &request.goal.effluent_limits;
    let effective = effective_policy(request, runtime_policy);
    let horizon_min = request.cycle_min * request.cycles as f64;
    let guard_ok = guard.auto_execution_allowed;
    let control_rules: Vec<Value> = CONTROL_RULES
        .iter()
        .map(|(name, min, max, step, max_delta)| {
            json!({
                "control": name,
                "hard_min": min,
                "hard_max": max,
                "candidate_step": step,
                "max_per_cycle_delta": max_delta,
            })
        })
        .collect();
    let levers = json!([
        {
            "id": "mpc_24h",
            "label": "24 h 多变量 MPC 候选",
            "enabled": request.mpc_enabled,
            "engine": "deterministic-mpc",
            "note": if request.mpc_enabled { "规划阶段生成并做全厂/情景复核" } else { "本次关闭：仅单变量与策略候选" }
        },
        {
            "id": "accepted_strategy",
            "label": "自动实验已采纳策略候选",
            "enabled": accepted_strategy.is_some(),
            "engine": "autolab",
            "strategy_id": accepted_strategy.map(|(id, _)| id),
            "strategy_name": accepted_strategy.map(|(_, name)| name),
            "note": if accepted_strategy.is_some() { "作为独立候选重新仿真并参与排序" } else { "当前没有已采纳策略" }
        },
        {
            "id": "local_control",
            "label": "本地确定性单变量候选",
            "enabled": true,
            "engine": "deterministic-rules",
            "note": "始终可用；LLM 失败时作为回退排序"
        },
        {
            "id": "field_write",
            "label": "工业网关写入",
            "enabled": effective != FieldExecutionPolicy::Simulation
                && effective != FieldExecutionPolicy::ReadOnly,
            "engine": "field-executor",
            "policy": effective.as_str(),
            "note": match effective {
                FieldExecutionPolicy::Simulation => "仅仿真内执行，不写网关",
                FieldExecutionPolicy::ReadOnly => "只读检查，不执行也不写",
                FieldExecutionPolicy::DryRun => "影子 dry-run：写审计但不写点位",
                FieldExecutionPolicy::AutoWithGuardrails => "安全包络内自动写：白名单/联锁/限速/两阶段审计/回滚",
                FieldExecutionPolicy::ManualConfirm => "先写人工确认清单，确认后才允许写入",
            }
        }
    ]);
    let mut adaptations: Vec<Value> = Vec::new();
    if !guard_ok {
        adaptations.push(adaptation(
            0,
            "guard_untrusted",
            "critical",
            "阻断自动执行并保持当前控制（安全保持）",
            &format!(
                "预检：EKF 守护自动执行门槛未通过；数据质量 {:.1}，置信 {} ({:.3})，故障传感器：{}",
                guard.data_quality_score,
                guard.confidence_level,
                guard.confidence,
                if guard.faulty_sensors.is_empty() {
                    "无（置信度/不确定度越限）".to_owned()
                } else {
                    guard.faulty_sensors.join("、")
                }
            ),
        ));
    }
    let guard_evidence = json!({
        "method": "EKF-ASM1-CSTR",
        "data_quality_score": guard.data_quality_score,
        "confidence": guard.confidence,
        "confidence_level": guard.confidence_level,
        "uncertainty_pct": guard.uncertainty_pct,
        "auto_execution_allowed": guard_ok,
        "faulty_sensors": guard.faulty_sensors,
        "hidden_state_within_threshold": guard.hidden_state_within_threshold,
        "max_hidden_state_error_pct": guard.max_hidden_state_error_pct,
        "scope": guard.model_scope,
    });
    let plan_rules: Vec<Value> = REPLAN_RULES
        .iter()
        .map(|(trigger, condition, action, priority, severity)| {
            json!({
                "trigger": trigger,
                "condition": condition,
                "action": action,
                "priority": priority,
                "severity": severity,
            })
        })
        .collect();
    json!({
        "schema": PLAN_SCHEMA,
        "plan_version": 1,
        "title": format!("任务计划 · {}", request.goal.name),
        "status": if guard_ok { "planned" } else { "planned_degraded" },
        "phase": "preflight",
        "deterministic": true,
        "simulation_only": effective == FieldExecutionPolicy::Simulation,
        "goal_name": request.goal.name,
        "mode": request.mode.as_str(),
        "mode_label": match request.mode {
            AutomationMode::Explain => "只做解释",
            AutomationMode::Advise => "只给建议",
            AutomationMode::Auto => "自动执行",
        },
        "progress_pct": 0.0,
        "milestones_done": 0,
        "milestones_total": MILESTONE_IDS.len(),
        "current_milestone": "M1",
        "horizon": {
            "cycles": request.cycles,
            "cycle_min": request.cycle_min,
            "horizon_min": horizon_min,
            "warmup_min": request.warmup_min,
        },
        "objective": {
            "goal_name": request.goal.name,
            "effluent_limits": {
                "cod": limits.cod,
                "ss": limits.ss,
                "nh4_n": limits.nh4_n,
                "tn": limits.tn,
                "tp": limits.tp,
            },
            "aeration_cap": request.goal.aeration_cap,
            "max_balance_residual_pct": request.goal.max_balance_residual_pct,
            "acceptance": format!(
                "每个周期候选必须满足 COD≤{:.0} / SS≤{:.0} / NH4-N≤{:.1} / TN≤{:.1} / TP≤{:.2} mg/L{}",
                limits.cod,
                limits.ss,
                limits.nh4_n,
                limits.tn,
                limits.tp,
                request.goal.aeration_cap.map(|cap| format!("，且曝气负荷 Σ(V·KLa)≤{cap:.0}")).unwrap_or_default()
            )
        },
        "strategy_profile": {
            "scenario": request.scenario.as_str(),
            "disturbance_amplitude": request.disturbance_amplitude,
            "mpc_enabled": request.mpc_enabled,
            "accepted_strategy": accepted_strategy.map(|(id, name)| json!({"id": id, "name": name})),
            "field_policy": {
                "request_override": request.field_policy.map(|policy| policy.as_str()),
                "runtime_policy": runtime_policy,
                "effective_policy": effective.as_str(),
                "emergency_stop": false,
            }
        },
        "safety_envelope": {
            "control_rules": control_rules,
            "guard": guard_evidence,
            "rate_limit_note": "每个控制量每周期最多变化 max_per_cycle_delta；超出直接拦截",
            "hard_boundary_note": "硬上下限、白名单、设备联锁、前置仿真与目标可行性全部由确定性内核检查，LLM 不能放宽",
            "field_gate_note": "非 simulation 策略仍受字段白名单、联锁、限速、两阶段审计与回滚约束；模拟网关不冒充真实 PLC"
        },
        "levers": levers,
        "milestones": [
            milestone(
                "M1",
                "感知当前工况",
                "observe",
                "deterministic-simulator",
                &[],
                "用当前控制在数字孪生中跑出基线结果，记录进水流量扰动与基线达标状态",
                "pending",
                "启动后执行"
            ),
            milestone(
                "M2",
                "校验传感器与估计可信度",
                "estimate",
                "ekf-guard",
                &["M1"],
                "EKF-ASM1-CSTR 数据质量足够且自动执行门槛通过；否则进入安全保持并阻断执行",
                if guard_ok { "pending" } else { "blocked" },
                if guard_ok { "预检通过：EKF 守护允许自动执行" } else { "预检阻断：EKF 守护不允许基于当前数据自动执行" }
            ),
            milestone(
                "M3",
                "生成并比较候选策略",
                "plan",
                "ai-conductor",
                &["M2"],
                "至少生成 1 个满足全部硬约束的可行候选（MPC / 已采纳策略 / 本地控制），由确定性成本排序，LLM 只能从可行候选中选择",
                "pending",
                "等待前序里程碑"
            ),
            milestone(
                "M4",
                "硬约束护栏复核",
                "verify",
                "deterministic-guardrails",
                &["M3"],
                "白名单、硬上下限、单周期速率、配置形状、步数预算、目标可行性与 EKF 可信度全部通过；不通过则回退或保持",
                "pending",
                "等待前序里程碑"
            ),
            milestone(
                "M5",
                "安全执行与现场边界",
                "execute",
                "field-executor",
                &["M4"],
                "仅在 auto 模式执行通过护栏的候选，零越界；只读/建议模式跳过执行；现场策略默认 simulation",
                if request.mode == AutomationMode::Auto { "pending" } else { "skipped" },
                if request.mode == AutomationMode::Auto { "等待护栏通过" } else { "当前模式不执行控制" }
            ),
            milestone(
                "M6",
                "审计、复盘与下一周期交接",
                "review",
                "audit-chain",
                &["M5"],
                "哈希审计链落库，复盘终态指标、护栏拦截与降级原因，生成下一周期行动建议",
                "pending",
                "等待前序里程碑"
            ),
        ],
        "dependencies": [
            {"from": "M1", "to": "M2"},
            {"from": "M2", "to": "M3"},
            {"from": "M3", "to": "M4"},
            {"from": "M4", "to": "M5"},
            {"from": "M5", "to": "M6"},
        ],
        "replan_rules": plan_rules,
        "adaptations": adaptations,
        "adaptation_count": adaptations.len(),
        "next_actions": if guard_ok {
            json!(["等待启动：按当前表单发起 AI 闭环，或从最近闭环回放查看计划进度"])
        } else {
            json!(guard_next_actions(guard))
        },
        "owners": {
            "planning": "deterministic-kernel (planning.rs)",
            "candidate_selection": "AI Conductor；可由 LLM 在已通过护栏的候选中选择，失败时回退本地确定性排序",
            "numbers_and_guardrails": "deterministic simulation + EKF guard + guardrails",
            "field_write": "field executor policy gate; 默认 simulation 不写现场",
            "llm_limit": "LLM 不生成数值、不放宽约束、不直接写现场；只做候选选择与解释",
        },
        "note": "v0.2.12 任务计划：六里程碑 + 依赖 + 硬约束包络 + 重规划规则；所有状态由确定性循环证据更新，不冒充已完成。",
    })
}

fn guard_next_actions(guard: &EstimateGuard) -> Vec<String> {
    let mut actions = vec![
        "先修复或复核 EKF 标记的传感器故障，待数据质量与置信度恢复后重新发起任务计划".to_owned(),
        "在修复前保持当前控制（安全保持），禁止基于坏数据自动执行".to_owned(),
    ];
    if guard.faulty_sensors.is_empty() {
        actions[0] = format!(
            "复核在线仪表噪声与采样质量（数据质量 {:.1} / 置信 {}），恢复后重新发起任务计划",
            guard.data_quality_score, guard.confidence_level
        );
    } else {
        actions.push(format!("本次故障通道：{}", guard.faulty_sensors.join("、")));
    }
    actions
}

/// Build one replan/adaptation event (deterministic evidence).
pub fn adaptation(
    cycle: usize,
    trigger: &str,
    severity: &str,
    action: &str,
    detail: &str,
) -> Value {
    let rule = REPLAN_RULES.iter().find(|(name, ..)| *name == trigger);
    json!({
        "cycle": cycle,
        "trigger": trigger,
        "severity": severity,
        "priority": rule.map(|(_, _, _, priority, _)| *priority).unwrap_or("P1"),
        "action": action,
        "detail": detail,
    })
}

/// Running progress snapshot placed in the stored progress summary so the UI
/// can render live plan progress while the loop is still running.
pub fn running_task_plan(
    base: &Value,
    cycles_completed: usize,
    cycles_requested: usize,
    adaptations: &[Value],
) -> Value {
    let mut plan = base.clone();
    let pct = if cycles_requested == 0 {
        0.0
    } else {
        (cycles_completed as f64 / cycles_requested as f64 * 100.0).min(100.0)
    };
    plan["status"] = json!("running");
    plan["phase"] = json!("running");
    plan["progress_pct"] = json!((pct * 10.0).round() / 10.0);
    plan["cycles_completed"] = json!(cycles_completed);
    plan["cycles_requested"] = json!(cycles_requested);
    plan["adaptations"] = json!(adaptations);
    plan["adaptation_count"] = json!(adaptations.len());
    plan["current_milestone"] = json!(if cycles_completed == 0 {
        "M1"
    } else if cycles_completed < cycles_requested {
        "M2–M6"
    } else {
        "M6"
    });
    if cycles_completed > 0 {
        mark_milestone_done(
            &mut plan,
            "M1",
            "感知已完成（运行中）",
            json!({"cycles_observed": cycles_completed}),
        );
    }
    plan
}

/// Aggregated evidence from the deterministic loop, used to turn the planned
/// milestones into measured statuses. No LLM output is accepted here.
pub struct TaskPlanRunStats<'a> {
    pub cycles_completed: usize,
    pub cycles_requested: usize,
    pub executed_actions: usize,
    pub control_changes: usize,
    pub guardrail_blocks: usize,
    pub guardrail_fallbacks: usize,
    pub llm_fallback_cycles: usize,
    pub feasible_cycles: usize,
    pub verified_cycles: usize,
    pub auto_blocked: bool,
    pub adaptations: Vec<Value>,
    pub final_outcome: Option<&'a OutcomeMetrics>,
}

fn mark_milestone(plan: &mut Value, id: &str, status: &str, detail: &str, evidence: Value) {
    if let Some(items) = plan.get_mut("milestones").and_then(Value::as_array_mut) {
        if let Some(item) = items
            .iter_mut()
            .find(|item| item.get("id").and_then(Value::as_str) == Some(id))
        {
            item["status"] = json!(status);
            item["detail"] = json!(detail);
            item["evidence"] = evidence;
        }
    }
}

fn mark_milestone_done(plan: &mut Value, id: &str, detail: &str, evidence: Value) {
    mark_milestone(plan, id, "done", detail, evidence);
}

/// Turn the initial plan into the final measured plan. Every milestone status
/// is derived from deterministic counters and the final simulated outcome.
pub fn finalize_task_plan(mut plan: Value, stats: &TaskPlanRunStats<'_>) -> Value {
    let limits = plan
        .pointer("/objective/effluent_limits")
        .cloned()
        .unwrap_or_else(|| json!({}));
    let aeration_cap = plan
        .pointer("/objective/aeration_cap")
        .and_then(Value::as_f64);
    let final_outcome = stats.final_outcome;
    let final_feasible = final_outcome.is_some_and(|outcome| outcome.feasible);
    let completed = stats.cycles_completed.min(stats.cycles_requested);
    let all_cycles_done = completed == stats.cycles_requested && stats.cycles_requested > 0;
    let mode = plan
        .get("mode")
        .and_then(Value::as_str)
        .unwrap_or("auto")
        .to_owned();
    let guard_evidence = plan
        .pointer("/safety_envelope/guard")
        .cloned()
        .unwrap_or_else(|| json!({}));
    let guard_faulty = guard_evidence
        .get("faulty_sensors")
        .cloned()
        .unwrap_or_else(|| json!([]));
    let guard_quality = guard_evidence
        .get("data_quality_score")
        .cloned()
        .unwrap_or(Value::Null);
    let guard_confidence = guard_evidence
        .get("confidence")
        .cloned()
        .unwrap_or(Value::Null);
    // Keep preflight adaptations from the base plan and merge runtime events,
    // de-duplicating identical (trigger, cycle) pairs.
    let mut adaptations: Vec<Value> = plan
        .get("adaptations")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    for item in &stats.adaptations {
        let duplicate = adaptations.iter().any(|existing| {
            existing.get("trigger") == item.get("trigger")
                && existing.get("cycle") == item.get("cycle")
        });
        if !duplicate {
            adaptations.push(item.clone());
        }
    }

    // M1: observation
    mark_milestone_done(
        &mut plan,
        "M1",
        &format!("已观测 {completed}/{} 个周期", stats.cycles_requested),
        json!({"cycles_observed": completed}),
    );

    // M2: estimation guard
    if stats.auto_blocked {
        mark_milestone(
            &mut plan,
            "M2",
            "blocked",
            "EKF 守护判定数据不可信：自动执行已阻断并保持当前控制",
            json!({
                "auto_execution_allowed": false,
                "faulty_sensors": guard_faulty.clone(),
                "data_quality_score": guard_quality.clone(),
                "confidence": guard_confidence.clone(),
            }),
        );
    } else {
        mark_milestone_done(
            &mut plan,
            "M2",
            "EKF 守护通过：数据质量与置信度满足自动执行门槛",
            json!({
                "auto_execution_allowed": true,
                "data_quality_score": guard_quality.clone(),
                "confidence": guard_confidence.clone(),
                "faulty_sensors": guard_faulty.clone(),
            }),
        );
    }

    // M3: candidate generation
    if stats.feasible_cycles > 0 {
        mark_milestone_done(
            &mut plan,
            "M3",
            &format!(
                "{} 个周期生成了可行候选（共 {} 个周期）",
                stats.feasible_cycles, stats.cycles_requested
            ),
            json!({"feasible_cycles": stats.feasible_cycles, "total_cycles": stats.cycles_requested}),
        );
    } else {
        mark_milestone(
            &mut plan,
            "M3",
            "blocked",
            "没有周期生成同时满足全部硬约束的候选，保持当前控制",
            json!({"feasible_cycles": 0, "total_cycles": stats.cycles_requested}),
        );
    }

    // M4: guardrail verification
    if stats.verified_cycles > 0 {
        mark_milestone_done(
            &mut plan,
            "M4",
            &format!(
                "{} 个周期通过全部硬约束护栏；拦截 {} 次、回退 {} 次",
                stats.verified_cycles, stats.guardrail_blocks, stats.guardrail_fallbacks
            ),
            json!({
                "verified_cycles": stats.verified_cycles,
                "guardrail_blocks": stats.guardrail_blocks,
                "guardrail_fallbacks": stats.guardrail_fallbacks,
                "auto_blocked": stats.auto_blocked,
            }),
        );
    } else {
        mark_milestone(
            &mut plan,
            "M4",
            "blocked",
            "没有候选通过全部硬约束护栏，闭环未执行任何越界动作",
            json!({
                "verified_cycles": 0,
                "guardrail_blocks": stats.guardrail_blocks,
                "guardrail_fallbacks": stats.guardrail_fallbacks,
                "auto_blocked": stats.auto_blocked,
            }),
        );
    }

    // M5: safe execution (or skipped for non-auto modes)
    if mode != "auto" {
        mark_milestone(
            &mut plan,
            "M5",
            "skipped",
            "当前为 explain/advise 只读模式：不执行控制，仅输出计划与仿真证据",
            json!({"executed_actions": 0, "mode": mode}),
        );
    } else if stats.auto_blocked {
        mark_milestone(
            &mut plan,
            "M5",
            "blocked",
            "状态估计降级：已阻断自动执行并保持当前控制（零越界）",
            json!({"executed_actions": 0, "estimation_blocks": stats.cycles_requested}),
        );
    } else if stats.executed_actions > 0 {
        mark_milestone_done(
            &mut plan,
            "M5",
            &format!(
                "自动执行 {} 次、控制变更 {} 次，零越界",
                stats.executed_actions, stats.control_changes
            ),
            json!({
                "executed_actions": stats.executed_actions,
                "control_changes": stats.control_changes,
                "zero_violation_execution": true,
            }),
        );
    } else {
        mark_milestone(
            &mut plan,
            "M5",
            "blocked",
            "没有动作同时通过护栏与可行性检查：保持当前控制",
            json!({
                "executed_actions": 0,
                "control_changes": stats.control_changes,
                "guardrail_blocks": stats.guardrail_blocks,
            }),
        );
    }

    // M6: audit + review (a safe hold can never claim the mission achieved)
    if all_cycles_done && final_feasible && !stats.auto_blocked {
        mark_milestone_done(
            &mut plan,
            "M6",
            "闭环完成，审计链与复盘已落库，最终出水与曝气负荷满足目标",
            final_outcome_json(final_outcome),
        );
    } else if all_cycles_done {
        mark_milestone(
            &mut plan,
            "M6",
            "warning",
            "闭环已走完全部周期，但最终状态仍有约束未满足或被安全保持，需人工复核",
            final_outcome_json(final_outcome),
        );
    } else {
        mark_milestone(
            &mut plan,
            "M6",
            "pending",
            "闭环尚未走完全部周期",
            final_outcome_json(final_outcome),
        );
    }

    // Objective checklist against the deterministic final outcome.
    let mut checklist = Vec::new();
    let metrics: [(&str, &str, f64, Option<f64>); 5] = [
        ("COD", "cod", 1.0, limits.get("cod").and_then(Value::as_f64)),
        ("SS", "ss", 1.0, limits.get("ss").and_then(Value::as_f64)),
        (
            "NH4-N",
            "nh4_n",
            1.0,
            limits.get("nh4_n").and_then(Value::as_f64),
        ),
        ("TN", "tn", 1.0, limits.get("tn").and_then(Value::as_f64)),
        ("TP", "tp", 1.0, limits.get("tp").and_then(Value::as_f64)),
    ];
    for (label, field, _unit_scale, target) in metrics {
        let actual = final_outcome.map(|item| match field {
            "cod" => item.cod,
            "ss" => item.ss,
            "nh4_n" => item.nh4_n,
            "tn" => item.tn,
            _ => item.tp,
        });
        let passed = match (actual, target) {
            (Some(value), Some(limit)) => value <= limit,
            _ => false,
        };
        checklist.push(json!({
            "metric": label,
            "target": target,
            "actual": actual,
            "passed": passed,
        }));
    }
    let aeration_actual = final_outcome.map(|item| item.aeration_load);
    checklist.push(json!({
        "metric": "曝气负荷 Σ(V·KLa)",
        "target": aeration_cap,
        "actual": aeration_actual,
        "passed": match (aeration_actual, aeration_cap) { (Some(value), Some(cap)) => value <= cap, _ => false },
    }));

    // Final status and measured progress.
    let status = if stats.auto_blocked {
        "degraded_safe_hold"
    } else if all_cycles_done && final_feasible {
        "completed"
    } else {
        "partial"
    };
    let milestones = plan
        .get("milestones")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let done = milestones
        .iter()
        .filter(|item| item.get("status").and_then(Value::as_str) == Some("done"))
        .count();
    let skipped = milestones
        .iter()
        .filter(|item| item.get("status").and_then(Value::as_str) == Some("skipped"))
        .count();
    // Final plan progress counts completed (or intentionally skipped)
    // milestones, not merely elapsed cycles — a safe hold must not display
    // 100% progress while core milestones are blocked.
    let total_milestones = milestones.len().max(1);
    let handled_milestones = done + skipped;
    let progress = ((handled_milestones as f64 / total_milestones as f64) * 1000.0).round() / 10.0;
    let current_milestone = milestones
        .iter()
        .find(|item| {
            !matches!(
                item.get("status").and_then(Value::as_str),
                Some("done" | "skipped")
            )
        })
        .and_then(|item| item.get("id").and_then(Value::as_str))
        .unwrap_or("M6");

    // Final replan events: objective achieved or violated.
    if final_feasible && !has_trigger(&adaptations, "objective_met") {
        adaptations.push(adaptation(
            completed,
            "objective_met",
            "info",
            "保持当前控制并进入持续监测；下一周期沿用同一目标滚动复评",
            &format!(
                "最终 COD {:.2} / SS {:.2} / NH4-N {:.2} / TN {:.2} / TP {:.3} mg/L，均在目标边界内",
                final_outcome.map(|item| item.cod).unwrap_or(f64::NAN),
                final_outcome.map(|item| item.ss).unwrap_or(f64::NAN),
                final_outcome.map(|item| item.nh4_n).unwrap_or(f64::NAN),
                final_outcome.map(|item| item.tn).unwrap_or(f64::NAN),
                final_outcome.map(|item| item.tp).unwrap_or(f64::NAN),
            ),
        ));
    }
    if (!final_feasible || stats.auto_blocked) && !has_trigger(&adaptations, "goal_violated") {
        let detail = if stats.auto_blocked {
            "EKF 守护阻断自动执行：保持当前控制，未宣称目标达成".to_owned()
        } else if let Some(outcome) = final_outcome {
            format!(
                "最终仍越界：{}（越界幅度 {:.4}）",
                if outcome.violations.is_empty() {
                    "目标未全部满足".to_owned()
                } else {
                    outcome.violations.join("；")
                },
                outcome.violation_magnitude
            )
        } else {
            "没有最终仿真结果，无法确认目标达成".to_owned()
        };
        adaptations.push(adaptation(
            completed,
            "goal_violated",
            "warning",
            "升级为人工复核事项；保留完整决策链与证据，不宣称达标",
            &detail,
        ));
    }

    // Next actions are derived from status, never from free-form LLM text.
    let mut next_actions: Vec<String> = Vec::new();
    if stats.auto_blocked {
        next_actions.push(
            "先修复/复核 EKF 标记的传感器故障，待数据质量与置信度恢复后重新运行任务计划".to_owned(),
        );
        next_actions.push("修复前保持当前控制（安全保持），禁止基于坏数据自动执行".to_owned());
    } else if !all_cycles_done && final_feasible {
        next_actions.push("闭环尚未结束：继续执行剩余周期并持续更新计划进度".to_owned());
    } else if final_feasible {
        next_actions.push("保持当前控制并持续监测；下一周期沿用同一目标与边界滚动复评".to_owned());
    } else if let Some(outcome) = final_outcome {
        let violations = if outcome.violations.is_empty() {
            "目标约束未全部满足".to_owned()
        } else {
            outcome.violations.join("；")
        };
        next_actions.push(format!(
            "最终越界项：{violations}；请调整边界或延长周期后重新规划，勿把未达标写成达标"
        ));
    } else {
        next_actions.push("缺少最终仿真结果：请重新运行并保留完整证据".to_owned());
    }
    if mode != "auto" {
        next_actions.push("当前为 explain/advise 只读模式；如需自动执行请切换 auto".to_owned());
    }
    if stats.guardrail_blocks > 0 && !stats.auto_blocked {
        next_actions.push(format!(
            "复核 {} 次护栏拦截与 {} 次自动回退证据，确认回退候选仍在硬边界内",
            stats.guardrail_blocks, stats.guardrail_fallbacks
        ));
    }
    if stats.llm_fallback_cycles > 0 {
        next_actions.push(format!(
            "有 {} 个周期 LLM 选择发生降级回退：本地确定性策略已接管；如持续发生请检查远端模型连通性",
            stats.llm_fallback_cycles
        ));
    }

    plan["status"] = json!(status);
    plan["phase"] = json!("completed");
    plan["progress_pct"] = json!(progress);
    plan["cycles_completed"] = json!(completed);
    plan["cycles_requested"] = json!(stats.cycles_requested);
    plan["milestones_done"] = json!(done);
    plan["milestones_total"] = json!(milestones.len());
    plan["milestones_skipped"] = json!(skipped);
    plan["current_milestone"] = json!(current_milestone);
    plan["adaptations"] = json!(adaptations);
    plan["adaptation_count"] = json!(adaptations.len());
    plan["replan_count"] = json!(adaptations.len());
    plan["objective_checklist"] = json!(checklist);
    plan["final_outcome"] = final_outcome_json(final_outcome);
    plan["stats"] = json!({
        "executed_actions": stats.executed_actions,
        "control_changes": stats.control_changes,
        "guardrail_blocks": stats.guardrail_blocks,
        "guardrail_fallbacks": stats.guardrail_fallbacks,
        "llm_fallback_cycles": stats.llm_fallback_cycles,
        "feasible_cycles": stats.feasible_cycles,
        "verified_cycles": stats.verified_cycles,
        "estimation_blocked": stats.auto_blocked,
    });
    plan["next_actions"] = json!(next_actions);
    plan["note"] = json!(
        "v0.2.12 任务计划：六里程碑状态由确定性循环证据更新；adaptations 记录运行期间触发的重规划/安全保持事件；LLM 只做候选选择与解释，不改变目标、边界或状态。"
    );
    plan
}

fn has_trigger(adaptations: &[Value], trigger: &str) -> bool {
    adaptations
        .iter()
        .any(|item| item.get("trigger").and_then(Value::as_str) == Some(trigger))
}

fn final_outcome_json(outcome: Option<&OutcomeMetrics>) -> Value {
    match outcome {
        Some(item) => json!({
            "feasible": item.feasible,
            "cod": item.cod,
            "bod5": item.bod,
            "ss": item.ss,
            "nh4_n": item.nh4_n,
            "tn": item.tn,
            "tp": item.tp,
            "aeration_load": item.aeration_load,
            "balance_residual_pct": item.balance_residual_pct,
            "violations": item.violations,
            "violation_magnitude": item.violation_magnitude,
            "cost": item.cost,
        }),
        None => Value::Null,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::estimation::estimation_guard;
    use serde_json::json;

    fn request() -> AutomationRequest {
        serde_json::from_value(json!({
            "name": "task-plan-test",
            "model": "asm2d",
            "cycles": 6,
            "cycle_min": 60,
            "mode": "auto",
            "mpc_enabled": true
        }))
        .expect("request")
    }

    fn outcome(feasible: bool, violations: Vec<&str>) -> OutcomeMetrics {
        OutcomeMetrics {
            cod: 16.2,
            bod: 1.2,
            ss: 2.4,
            nh4_n: 2.7,
            tn: 12.6,
            tp: 0.14,
            aeration_load: 24000.0,
            balance_residual_pct: 0.01,
            feasible,
            violations: violations.into_iter().map(str::to_owned).collect(),
            violation_magnitude: if feasible { 0.0 } else { 1.5 },
            cost: 0.9,
        }
    }

    #[test]
    fn plan_is_deterministic_and_has_six_milestones_with_rules() {
        let request = request();
        let guard = estimation_guard(&[]).expect("guard");
        let first = build_task_plan(&request, &guard, "simulation", Some(("s-1", "策略 A")));
        let second = build_task_plan(&request, &guard, "simulation", Some(("s-1", "策略 A")));
        assert_eq!(first, second);
        assert_eq!(first["schema"], PLAN_SCHEMA);
        assert_eq!(first["status"], "planned");
        assert_eq!(first["milestones"].as_array().expect("milestones").len(), 6);
        assert_eq!(first["dependencies"].as_array().expect("deps").len(), 5);
        assert_eq!(first["replan_rules"].as_array().expect("rules").len(), 6);
        assert_eq!(first["objective"]["effluent_limits"]["tn"], 15.0);
        assert_eq!(first["levers"][0]["enabled"], true);
        assert_eq!(first["levers"][1]["strategy_name"], "策略 A");
        assert_eq!(
            first["safety_envelope"]["control_rules"][0]["control"],
            "do_setpoint"
        );
        assert_eq!(first["adaptation_count"], 0);
        assert_eq!(first["progress_pct"], 0.0);
    }

    #[test]
    fn untrusted_guard_blocks_m2_and_offers_safe_hold_actions() {
        let request = request();
        let faults: Vec<crate::estimation::SensorFaultSpec> =
            serde_json::from_value(json!([{"sensor": "do", "kind": "stuck", "start_min": 240}]))
                .expect("fault spec");
        let guard = estimation_guard(&faults).expect("guard");
        let plan = build_task_plan(&request, &guard, "simulation", None);
        assert_eq!(plan["status"], "planned_degraded");
        assert_eq!(plan["milestones"][1]["status"], "blocked");
        assert_eq!(plan["adaptations"][0]["trigger"], "guard_untrusted");
        assert!(plan["next_actions"][0]
            .as_str()
            .expect("action")
            .contains("传感器故障"));
    }

    #[test]
    fn finalize_completed_plan_has_all_milestones_done_and_checklist() {
        let request = request();
        let guard = estimation_guard(&[]).expect("guard");
        let plan = build_task_plan(&request, &guard, "simulation", None);
        let outcome = outcome(true, vec![]);
        let stats = TaskPlanRunStats {
            cycles_completed: 6,
            cycles_requested: 6,
            executed_actions: 6,
            control_changes: 4,
            guardrail_blocks: 0,
            guardrail_fallbacks: 0,
            llm_fallback_cycles: 0,
            feasible_cycles: 6,
            verified_cycles: 6,
            auto_blocked: false,
            adaptations: Vec::new(),
            final_outcome: Some(&outcome),
        };
        let final_plan = finalize_task_plan(plan, &stats);
        assert_eq!(final_plan["status"], "completed");
        assert_eq!(final_plan["progress_pct"], 100.0);
        assert_eq!(final_plan["milestones_done"], 6);
        for item in final_plan["milestones"].as_array().expect("milestones") {
            assert_eq!(item["status"], "done", "milestone {item:?} should be done");
        }
        assert_eq!(
            final_plan["objective_checklist"]
                .as_array()
                .expect("checklist")
                .len(),
            6
        );
        assert!(final_plan["objective_checklist"]
            .as_array()
            .expect("checklist")
            .iter()
            .all(|item| item["passed"] == true));
        assert_eq!(final_plan["adaptations"][0]["trigger"], "objective_met");
    }

    #[test]
    fn finalize_safe_hold_is_degraded_and_never_claims_achievement() {
        let request = request();
        let faults: Vec<crate::estimation::SensorFaultSpec> =
            serde_json::from_value(json!([{"sensor": "do", "kind": "stuck", "start_min": 240}]))
                .expect("fault spec");
        let guard = estimation_guard(&faults).expect("guard");
        let plan = build_task_plan(&request, &guard, "simulation", None);
        let outcome = outcome(true, vec![]);
        let stats = TaskPlanRunStats {
            cycles_completed: 6,
            cycles_requested: 6,
            executed_actions: 0,
            control_changes: 0,
            guardrail_blocks: 6,
            guardrail_fallbacks: 0,
            llm_fallback_cycles: 0,
            feasible_cycles: 6,
            verified_cycles: 0,
            auto_blocked: true,
            adaptations: Vec::new(),
            final_outcome: Some(&outcome),
        };
        let final_plan = finalize_task_plan(plan, &stats);
        assert_eq!(final_plan["status"], "degraded_safe_hold");
        assert_eq!(final_plan["milestones"][1]["status"], "blocked");
        assert_eq!(final_plan["milestones"][4]["status"], "blocked");
        assert_eq!(final_plan["milestones"][5]["status"], "warning");
        let triggers: Vec<&str> = final_plan["adaptations"]
            .as_array()
            .expect("adaptations")
            .iter()
            .filter_map(|item| item["trigger"].as_str())
            .collect();
        assert!(triggers.contains(&"guard_untrusted"));
        assert!(triggers.contains(&"goal_violated"));
        assert_eq!(final_plan["stats"]["estimation_blocked"], true);
    }

    #[test]
    fn finalize_partial_plan_names_violations_and_skips_execution_in_advise() {
        let mut request = request();
        request.mode = AutomationMode::Advise;
        let guard = estimation_guard(&[]).expect("guard");
        let plan = build_task_plan(&request, &guard, "simulation", None);
        assert_eq!(plan["milestones"][4]["status"], "skipped");
        let outcome = outcome(false, vec!["COD 54.2 > 50"]);
        let stats = TaskPlanRunStats {
            cycles_completed: 6,
            cycles_requested: 6,
            executed_actions: 0,
            control_changes: 0,
            guardrail_blocks: 1,
            guardrail_fallbacks: 1,
            llm_fallback_cycles: 2,
            feasible_cycles: 4,
            verified_cycles: 4,
            auto_blocked: false,
            adaptations: Vec::new(),
            final_outcome: Some(&outcome),
        };
        let final_plan = finalize_task_plan(plan, &stats);
        assert_eq!(final_plan["status"], "partial");
        assert_eq!(final_plan["milestones"][4]["status"], "skipped");
        assert_eq!(final_plan["milestones"][5]["status"], "warning");
        let actions: Vec<String> = final_plan["next_actions"]
            .as_array()
            .expect("actions")
            .iter()
            .map(|item| item.as_str().unwrap_or("").to_owned())
            .collect();
        assert!(actions.iter().any(|text| text.contains("COD 54.2 > 50")));
        assert!(actions.iter().any(|text| text.contains("explain/advise")));
        assert!(actions.iter().any(|text| text.contains("LLM")));
    }

    #[test]
    fn running_snapshot_tracks_cycles_and_adaptations() {
        let request = request();
        let guard = estimation_guard(&[]).expect("guard");
        let plan = build_task_plan(&request, &guard, "simulation", None);
        let events = vec![adaptation(2, "llm_degraded", "info", "回退", "详情")];
        let running = running_task_plan(&plan, 3, 6, &events);
        assert_eq!(running["status"], "running");
        assert_eq!(running["progress_pct"], 50.0);
        assert_eq!(running["adaptation_count"], 1);
        assert_eq!(running["milestones"][0]["status"], "done");
        assert_eq!(running["adaptations"][0]["trigger"], "llm_degraded");
    }
}
