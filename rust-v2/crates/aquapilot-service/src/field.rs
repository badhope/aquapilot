//! Guarded field execution (v0.2.0; manual-confirm persistence in v0.2.1).
//!
//! Translates a verified AI control candidate into whitelisted industrial
//! gateway setpoint writes. Every write goes through the existing two-phase
//! `IndustrialHub::write` audit chain; this module adds policy gating, point
//! whitelist, interlock/range/rate checks, simulated fault injection, rollback
//! and emergency-stop/safe-hold accounting. Real hardware is never contacted
//! unless explicitly configured; otherwise evidence says simulated gateway.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::industrial::IndustrialHub;
use crate::store::{FieldConfirmationRecord, Store};
use crate::study::StudyControls;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum FieldExecutionPolicy {
    /// v0.1.0 default: digital-twin execution only, never touches a gateway.
    #[default]
    Simulation,
    /// Inspect mapping/state only; never writes.
    ReadOnly,
    /// Run all field safety checks and write dry-run audit records; never writes.
    DryRun,
    /// Actual gateway writes through `IndustrialHub::write` under guardrails.
    AutoWithGuardrails,
    /// Prepare pending setpoint changes for a human operator; never writes.
    ManualConfirm,
}

impl FieldExecutionPolicy {
    pub const ALL: [FieldExecutionPolicy; 5] = [
        Self::Simulation,
        Self::ReadOnly,
        Self::DryRun,
        Self::AutoWithGuardrails,
        Self::ManualConfirm,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Simulation => "simulation",
            Self::ReadOnly => "read_only",
            Self::DryRun => "dry_run",
            Self::AutoWithGuardrails => "auto_with_guardrails",
            Self::ManualConfirm => "manual_confirm",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim() {
            "simulation" => Some(Self::Simulation),
            "read_only" => Some(Self::ReadOnly),
            "dry_run" => Some(Self::DryRun),
            "auto_with_guardrails" => Some(Self::AutoWithGuardrails),
            "manual_confirm" => Some(Self::ManualConfirm),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Simulation => "仿真内（不写现场）",
            Self::ReadOnly => "只读检查",
            Self::DryRun => "影子模式 dry-run",
            Self::AutoWithGuardrails => "安全包络内自动写",
            Self::ManualConfirm => "人工确认",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum FieldFaultMode {
    #[default]
    None,
    /// First write succeeds, second fails, rollback write succeeds.
    CommTimeoutOnce,
    /// All gateway writes fail; no partial setpoint is left behind.
    CommTimeoutPersistent,
    /// Device interlock is open; block and latch safe hold.
    InterlockOpen,
    /// Target point quality is bad; block and latch safe hold.
    PointQualityBad,
}

impl FieldFaultMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::CommTimeoutOnce => "comm_timeout_once",
            Self::CommTimeoutPersistent => "comm_timeout_persistent",
            Self::InterlockOpen => "interlock_open",
            Self::PointQualityBad => "point_quality_bad",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim() {
            "none" => Some(Self::None),
            "comm_timeout_once" => Some(Self::CommTimeoutOnce),
            "comm_timeout_persistent" => Some(Self::CommTimeoutPersistent),
            "interlock_open" => Some(Self::InterlockOpen),
            "point_quality_bad" => Some(Self::PointQualityBad),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct FieldMapping {
    pub control: &'static str,
    pub point_id: &'static str,
    pub scale: f64,
    /// Maximum gateway-point delta per cycle (engineering units).
    pub max_delta: f64,
    /// Safety interlock range in gateway-point engineering units.
    pub interlock_min: f64,
    pub interlock_max: f64,
}

pub const FIELD_MAPPINGS: [FieldMapping; 5] = [
    FieldMapping {
        control: "do_setpoint",
        point_id: "aerobic.do",
        scale: 1.0,
        max_delta: 1.0,
        interlock_min: 0.5,
        interlock_max: 5.0,
    },
    FieldMapping {
        control: "internal_recirc",
        point_id: "anoxic.recirc",
        scale: 1.0,
        max_delta: 1.0,
        interlock_min: 0.5,
        interlock_max: 5.0,
    },
    FieldMapping {
        control: "ras_ratio",
        point_id: "clarifier.ras",
        scale: 500.0,
        max_delta: 250.0,
        interlock_min: 100.0,
        interlock_max: 2000.0,
    },
    FieldMapping {
        control: "was_ratio",
        point_id: "clarifier.was",
        scale: 1000.0,
        max_delta: 50.0,
        interlock_min: 0.0,
        interlock_max: 200.0,
    },
    FieldMapping {
        control: "pac_dose",
        point_id: "pac.dose",
        scale: 1.0,
        max_delta: 40.0,
        interlock_min: 0.0,
        interlock_max: 150.0,
    },
];

fn control_value(controls: &StudyControls, name: &str) -> Option<f64> {
    match name {
        "do_setpoint" => controls.do_setpoint,
        "internal_recirc" => controls.internal_recirc,
        "ras_ratio" => controls.ras_ratio,
        "was_ratio" => controls.was_ratio,
        "pac_dose" => controls.pac_dose,
        _ => None,
    }
}

pub struct FieldExecutionInput<'a> {
    pub store: &'a Store,
    pub hub: Option<&'a IndustrialHub>,
    pub actor: &'a str,
    pub decision_cycle_id: &'a str,
    pub cycle_no: usize,
    pub policy: FieldExecutionPolicy,
    pub emergency_stop: bool,
    pub fault: FieldFaultMode,
    pub model: &'a str,
    pub strategy_id: Option<&'a str>,
    pub baseline_controls: &'a StudyControls,
    pub candidate_controls: &'a StudyControls,
    pub pre_sim_feasible: bool,
    pub pre_sim_cost_delta_pct: f64,
    pub guardrail_passed: bool,
    pub estimation_trusted: bool,
    /// Simulated runtime hours represented by this control cycle for linked
    /// assets (for example cycle_min / 60); zero disables runtime accounting.
    pub runtime_hours: f64,
}

#[derive(Debug, Clone)]
pub struct FieldExecutionOutput {
    pub result: Value,
    pub status: String,
    pub field_write: bool,
    pub blocked: bool,
    pub safe_hold_triggered: bool,
    pub writes_applied: usize,
    pub writes_skipped: usize,
    pub blocked_reason: Option<String>,
}

fn base_reason(input: &FieldExecutionInput<'_>) -> String {
    let strategy = input.strategy_id.unwrap_or("none");
    let mut reason = format!(
        "policy={} dc={} cycle={} model={} strategy={} evidence=feasible:{},guardrail:{},ekf:{},cost_delta:{:.2}%",
        input.policy.as_str(),
        input.decision_cycle_id,
        input.cycle_no,
        input.model,
        strategy,
        input.pre_sim_feasible,
        input.guardrail_passed,
        input.estimation_trusted,
        input.pre_sim_cost_delta_pct
    );
    if reason.chars().count() > 300 {
        reason = reason.chars().take(299).collect::<String>();
        reason.push('…');
    }
    reason
}

fn bounded_reason(text: &str) -> String {
    if text.chars().count() <= 500 {
        text.to_owned()
    } else {
        let mut out = text.chars().take(499).collect::<String>();
        out.push('…');
        out
    }
}

fn gateway_note(hub: Option<&IndustrialHub>) -> (bool, String) {
    match hub {
        Some(hub) if hub.real_configured() => (
            false,
            "真实网关配置已加载；写入仍受点白名单、联锁、限速、两阶段审计与回滚约束".to_owned(),
        ),
        Some(_) => (
            true,
            "模拟适配网关（未接现场）：只更新服务内点镜像并写审计链，不连接真实 PLC".to_owned(),
        ),
        None => (true, "未提供工业网关：现场写入失败关闭".to_owned()),
    }
}

fn audit(
    store: &Store,
    action: &str,
    actor: &str,
    target: &str,
    previous: Option<f64>,
    new_value: Option<f64>,
    reason: &str,
) -> Option<i64> {
    match store.append_audit(
        action,
        actor,
        target,
        previous,
        new_value,
        &bounded_reason(reason),
    ) {
        Ok(record) => Some(record.seq),
        Err(error) => {
            tracing::error!(action, target, error = %error, "field audit write failed");
            None
        }
    }
}

fn empty_result(
    input: &FieldExecutionInput<'_>,
    status: &str,
    field_write: bool,
    blocked: bool,
    safe_hold_triggered: bool,
    note: &str,
    extra: Value,
) -> FieldExecutionOutput {
    let (simulated, gateway) = gateway_note(input.hub);
    FieldExecutionOutput {
        result: json!({
            "policy": input.policy.as_str(),
            "status": status,
            "field_write": field_write,
            "blocked": blocked,
            "fault_injected": input.fault.as_str(),
            "emergency_stop": input.emergency_stop,
            "gateway": {"simulated": simulated, "note": gateway},
            "commands": [],
            "checks": [],
            "note": note,
            "extra": extra,
        }),
        status: status.to_owned(),
        field_write,
        blocked,
        safe_hold_triggered,
        writes_applied: 0,
        writes_skipped: 0,
        blocked_reason: if blocked { Some(note.to_owned()) } else { None },
    }
}

async fn execute_async(
    input: FieldExecutionInput<'_>,
    runtime_started: std::time::Instant,
) -> FieldExecutionOutput {
    let base = base_reason(&input);
    let (simulated, gateway) = gateway_note(input.hub);
    let gateway_json = json!({"simulated": simulated, "note": gateway});

    if input.policy == FieldExecutionPolicy::Simulation {
        return FieldExecutionOutput {
            result: json!({
                "policy": "simulation",
                "status": "simulation_only",
                "field_write": false,
                "blocked": false,
                "gateway": gateway_json,
                "note": "simulation 策略：只在数字孪生内执行，不触碰工业网关（v0.1.0 兼容默认）",
            }),
            status: "simulation_only".to_owned(),
            field_write: false,
            blocked: false,
            safe_hold_triggered: false,
            writes_applied: 0,
            writes_skipped: 0,
            blocked_reason: None,
        };
    }
    if input.policy == FieldExecutionPolicy::ReadOnly {
        return FieldExecutionOutput {
            result: json!({
                "policy": "read_only",
                "status": "read_only",
                "field_write": false,
                "blocked": false,
                "gateway": gateway_json,
                "note": "read_only 策略：只检查映射与点位，不写入任何设定点",
            }),
            status: "read_only".to_owned(),
            field_write: false,
            blocked: false,
            safe_hold_triggered: false,
            writes_applied: 0,
            writes_skipped: 0,
            blocked_reason: None,
        };
    }

    // Upstream AI safety gates always win, independent of field policy.
    if !input.guardrail_passed || !input.estimation_trusted || !input.pre_sim_feasible {
        let reason = format!(
            "{base}; blocked_by=ai_safety_gate guardrail={} estimation_trusted={} pre_sim_feasible={}",
            input.guardrail_passed, input.estimation_trusted, input.pre_sim_feasible
        );
        audit(
            input.store,
            "field.write.blocked",
            input.actor,
            &format!("{}:c{}", input.decision_cycle_id, input.cycle_no),
            None,
            None,
            &reason,
        );
        return empty_result(
            &input,
            "blocked_guardrail",
            false,
            true,
            false,
            "AI 护栏/EKF/前置仿真未通过，现场写入失败关闭",
            json!({"reason": reason}),
        );
    }

    let Some(hub) = input.hub else {
        let reason = format!("{base}; blocked_by=gateway_unavailable");
        audit(
            input.store,
            "field.write.blocked",
            input.actor,
            &format!("{}:c{}", input.decision_cycle_id, input.cycle_no),
            None,
            None,
            &reason,
        );
        return empty_result(
            &input,
            "blocked_gateway_unavailable",
            false,
            true,
            false,
            "未提供工业网关，现场写入失败关闭",
            json!({"reason": reason}),
        );
    };

    if input.emergency_stop {
        let reason = format!("{base}; blocked_by=emergency_stop");
        audit(
            input.store,
            "field.write.blocked",
            input.actor,
            &format!("{}:c{}", input.decision_cycle_id, input.cycle_no),
            None,
            None,
            &reason,
        );
        return empty_result(
            &input,
            "blocked_emergency_stop",
            false,
            true,
            true,
            "现场急停已触发：禁止自动写，保持最近安全设定",
            json!({"reason": reason}),
        );
    }

    let points = hub.points();
    let point_of = |id: &str| points.iter().find(|point| point.id == id).cloned();
    let mut checks: Vec<Value> = Vec::new();
    let mut blocked_reasons: Vec<String> = Vec::new();
    let mut saf_hold_from_fault = false;

    // Device interlock checks on the current gateway image.
    let interlock_open = input.fault == FieldFaultMode::InterlockOpen;
    let mut interlock_ok = !interlock_open;
    let mut interlock_detail = if interlock_open {
        "模拟故障注入：设备联锁打开（interlock_open）".to_owned()
    } else {
        "设备联锁正常".to_owned()
    };
    if interlock_ok {
        match point_of("reactor.temperature") {
            Some(point) if point.quality == "good" && (5.0..=40.0).contains(&point.value) => {}
            Some(point) => {
                interlock_ok = false;
                interlock_detail = format!(
                    "反应器温度联锁不满足：value={} quality={}",
                    point.value, point.quality
                );
            }
            None => {
                interlock_ok = false;
                interlock_detail = "缺少 reactor.temperature 点位，联锁无法确认".to_owned();
            }
        }
    }
    if interlock_ok {
        match point_of("aerobic.kla") {
            Some(point) if point.quality == "good" && point.value > 0.0 => {}
            Some(point) => {
                interlock_ok = false;
                interlock_detail = format!(
                    "曝气 KLa 联锁不满足：value={} quality={}",
                    point.value, point.quality
                );
            }
            None => {
                interlock_ok = false;
                interlock_detail = "缺少 aerobic.kla 点位，联锁无法确认".to_owned();
            }
        }
    }
    checks.push(json!({
        "name": "device_interlock",
        "passed": interlock_ok,
        "detail": interlock_detail,
    }));
    if !interlock_ok {
        blocked_reasons.push(interlock_detail.clone());
        saf_hold_from_fault = true;
    }

    let bad_quality_fault = input.fault == FieldFaultMode::PointQualityBad;
    let mut commands: Vec<Value> = Vec::new();
    let mut would_write: Vec<Value> = Vec::new();
    let mut whitelist_ok = true;
    let mut range_ok = true;
    let mut rate_ok = true;
    let mut quality_ok = true;
    let mut whitelist_detail = "全部控制量均在点表白名单内".to_owned();
    let mut range_detail = "目标值均在点位硬上下限与设备联锁范围内".to_owned();
    let mut rate_detail = "单周期变化均在字段限速内".to_owned();
    let mut quality_detail = "目标点位质量均为 good".to_owned();

    for mapping in FIELD_MAPPINGS {
        let Some(previous_control) = control_value(input.baseline_controls, mapping.control) else {
            continue;
        };
        let Some(target_control) = control_value(input.candidate_controls, mapping.control) else {
            continue;
        };
        if (target_control - previous_control).abs() < 1.0e-9 {
            continue;
        }
        let target_value = target_control * mapping.scale;
        if !target_control.is_finite() || !target_value.is_finite() {
            range_ok = false;
            range_detail = format!("{} 目标值非有限数", mapping.control);
            continue;
        }
        let point = match point_of(mapping.point_id) {
            Some(point) => point,
            None => {
                whitelist_ok = false;
                whitelist_detail = format!("点位 {} 不存在", mapping.point_id);
                continue;
            }
        };
        if !point.writable || point.kind != "setpoint" {
            whitelist_ok = false;
            whitelist_detail = format!("点位 {} 不是可写设定点", mapping.point_id);
            continue;
        }
        if bad_quality_fault {
            quality_ok = false;
            quality_detail = format!(
                "模拟故障注入：点位 {} 质量 bad（point_quality_bad）",
                mapping.point_id
            );
        } else if point.quality != "good" {
            quality_ok = false;
            quality_detail = format!("点位 {} 质量 {}，禁止写入", mapping.point_id, point.quality);
        }
        if target_value < point.min
            || target_value > point.max
            || target_value < mapping.interlock_min
            || target_value > mapping.interlock_max
        {
            range_ok = false;
            range_detail = format!(
                "{}={:.3} 超出点位/联锁范围 [{}, {}]",
                mapping.point_id,
                target_value,
                point.min.max(mapping.interlock_min),
                point.max.min(mapping.interlock_max)
            );
            continue;
        }
        let delta = (target_value - point.value).abs();
        if delta > mapping.max_delta + 1.0e-9 {
            rate_ok = false;
            rate_detail = format!(
                "{} 变化 {:.3} 超过单周期限速 {:.3}（当前 {:.3} → 目标 {:.3}）",
                mapping.point_id, delta, mapping.max_delta, point.value, target_value
            );
            continue;
        }
        if delta < 1.0e-9 {
            continue;
        }
        let command = json!({
            "control": mapping.control,
            "point_id": mapping.point_id,
            "scale": mapping.scale,
            "previous_control": previous_control,
            "target_control": target_control,
            "previous_point_value": point.value,
            "target_point_value": target_value,
            "adapter": point.adapter,
            "status": "planned",
        });
        would_write.push(command.clone());
        commands.push(command);
    }

    let command_points: Vec<String> = commands
        .iter()
        .filter_map(|command| command["point_id"].as_str().map(str::to_owned))
        .collect();
    let (asset_ok, asset_detail) = match input.store.blocking_assets_for_points(&command_points) {
        Ok(blocks) if blocks.is_empty() => (
            true,
            "无故障/检修/ESD 锁存的关联设备（资产与运维台账）".to_owned(),
        ),
        Ok(blocks) => (
            false,
            format!(
                "关联设备处于禁止写入状态：{}",
                crate::assets::blocking_assets_detail(&blocks)
            ),
        ),
        Err(error) => (false, format!("设备台账读取失败，按失败关闭处理：{error}")),
    };
    checks.push(json!({
        "name": "asset_operational_interlock",
        "passed": asset_ok,
        "detail": asset_detail,
    }));

    checks.push(
        json!({"name": "point_whitelist", "passed": whitelist_ok, "detail": whitelist_detail}),
    );
    checks
        .push(json!({"name": "hard_interlock_range", "passed": range_ok, "detail": range_detail}));
    checks.push(json!({"name": "per_cycle_rate_limit", "passed": rate_ok, "detail": rate_detail}));
    checks.push(json!({"name": "point_quality", "passed": quality_ok, "detail": quality_detail}));
    checks.push(json!({
        "name": "pre_simulation_verified",
        "passed": input.pre_sim_feasible && input.guardrail_passed,
        "detail": format!("前置 ASM2d 全厂仿真可行；成本变化 {:.2}%", input.pre_sim_cost_delta_pct),
    }));

    if !whitelist_ok {
        blocked_reasons.push(whitelist_detail);
    }
    if !asset_ok {
        blocked_reasons.push(asset_detail);
    }
    if !range_ok {
        blocked_reasons.push(range_detail);
    }
    if !rate_ok {
        blocked_reasons.push(rate_detail);
    }
    if !quality_ok {
        blocked_reasons.push(quality_detail);
        saf_hold_from_fault = true;
    }

    if !blocked_reasons.is_empty() {
        let reason = format!("{base}; blocked_by={}", blocked_reasons.join(" | "));
        audit(
            input.store,
            "field.write.blocked",
            input.actor,
            &format!("{}:c{}", input.decision_cycle_id, input.cycle_no),
            None,
            None,
            &reason,
        );
        if saf_hold_from_fault && input.policy == FieldExecutionPolicy::AutoWithGuardrails {
            let current = input.store.field_state().unwrap_or_default();
            let latch_reason = format!(
                "auto_latched_by_guardrail_block; dc={} cycle={}; {}",
                input.decision_cycle_id, input.cycle_no, reason
            );
            let _ =
                input
                    .store
                    .update_field_state(true, &current.policy, input.actor, &latch_reason);
            audit(
                input.store,
                "field.emergency_stop",
                input.actor,
                "field-safety",
                Some(if current.emergency_stop { 1.0 } else { 0.0 }),
                Some(1.0),
                &latch_reason,
            );
        }
        let mut out = empty_result(
            &input,
            "blocked_guardrail",
            false,
            true,
            saf_hold_from_fault,
            "现场执行前置检查未通过，未写入任何点位",
            json!({"reasons": blocked_reasons, "would_write": would_write, "fault_injected": input.fault.as_str()}),
        );
        out.result["checks"] = json!(checks);
        out.blocked_reason = Some(blocked_reasons.join("；"));
        return out;
    }

    if commands.is_empty() {
        return FieldExecutionOutput {
            result: json!({
                "policy": input.policy.as_str(),
                "status": "no_change",
                "field_write": false,
                "blocked": false,
                "gateway": gateway_json,
                "checks": checks,
                "commands": [],
                "note": "候选控制与现场点位当前值一致，无需写入",
            }),
            status: "no_change".to_owned(),
            field_write: false,
            blocked: false,
            safe_hold_triggered: false,
            writes_applied: 0,
            writes_skipped: 0,
            blocked_reason: None,
        };
    }

    if input.policy == FieldExecutionPolicy::DryRun {
        let reason = format!(
            "{base}; dry_run=true would_write={}",
            would_write
                .iter()
                .map(|item| item["point_id"].as_str().unwrap_or("?").to_owned())
                .collect::<Vec<_>>()
                .join(",")
        );
        let audit_seq = audit(
            input.store,
            "field.write.dry_run",
            input.actor,
            &format!("{}:c{}", input.decision_cycle_id, input.cycle_no),
            None,
            None,
            &reason,
        );
        return FieldExecutionOutput {
            result: json!({
                "policy": "dry_run",
                "status": "dry_run",
                "field_write": false,
                "blocked": false,
                "gateway": gateway_json,
                "fault_injected": input.fault.as_str(),
                "checks": checks,
                "would_write": would_write,
                "audit_seq": audit_seq,
                "note": "影子模式：通过全部现场检查但不写入任何点位；不改变现场设定值",
            }),
            status: "dry_run".to_owned(),
            field_write: false,
            blocked: false,
            safe_hold_triggered: false,
            writes_applied: 0,
            writes_skipped: would_write.len(),
            blocked_reason: None,
        };
    }

    if input.policy == FieldExecutionPolicy::ManualConfirm {
        let confirmation_id = format!("fc-{}-c{}", input.decision_cycle_id, input.cycle_no);
        let created_at = now_unix();
        let reason = format!(
            "{base}; manual_confirm=true pending={}",
            would_write
                .iter()
                .map(|item| item["point_id"].as_str().unwrap_or("?").to_owned())
                .collect::<Vec<_>>()
                .join(",")
        );
        let commands_json = serde_json::to_string(&would_write).unwrap_or_else(|_| "[]".to_owned());
        let record = FieldConfirmationRecord {
            id: confirmation_id.clone(),
            decision_cycle_id: input.decision_cycle_id.to_owned(),
            cycle_no: input.cycle_no as i64,
            status: "pending".to_owned(),
            created_by: input.actor.to_owned(),
            reason: reason.clone(),
            commands_json,
            result_json: None,
            decided_by: None,
            decided_at: None,
            created_at,
            updated_at: created_at,
        };
        if let Err(error) = input.store.upsert_field_confirmation(&record) {
            let blocked_reason =
                format!("{base}; blocked_by=manual_confirm_persistence_failed; error={error}");
            audit(
                input.store,
                "field.write.blocked",
                input.actor,
                &format!("{}:c{}", input.decision_cycle_id, input.cycle_no),
                None,
                None,
                &blocked_reason,
            );
            let mut out = empty_result(
                &input,
                "blocked_guardrail",
                false,
                true,
                false,
                "人工确认待确认清单持久化失败，未写现场（失败关闭）",
                json!({"reason": blocked_reason, "would_write": would_write}),
            );
            out.result["checks"] = json!(checks);
            out.blocked_reason = Some("manual_confirm_persistence_failed".to_owned());
            return out;
        }
        let audit_seq = audit(
            input.store,
            "field.write.pending_confirmation",
            input.actor,
            &confirmation_id,
            None,
            None,
            &reason,
        );
        return FieldExecutionOutput {
            result: json!({
                "policy": "manual_confirm",
                "status": "awaiting_confirmation",
                "field_write": false,
                "blocked": false,
                "gateway": gateway_json,
                "fault_injected": input.fault.as_str(),
                "checks": checks,
                "pending": would_write,
                "pending_confirmation_id": confirmation_id,
                "pending_confirmation_status": "pending",
                "audit_seq": audit_seq,
                "note": "人工确认策略：待确认清单已持久化（GET/POST /api/v1/automation/field-confirmations），未写现场；由 operator 确认或拒绝后执行",
            }),
            status: "awaiting_confirmation".to_owned(),
            field_write: false,
            blocked: false,
            safe_hold_triggered: false,
            writes_applied: 0,
            writes_skipped: would_write.len(),
            blocked_reason: None,
        };
    }

    // AutoWithGuardrails: execute commands through the existing two-phase
    // IndustrialHub::write, with rollback on any failure.
    let comm_persistent = input.fault == FieldFaultMode::CommTimeoutPersistent;
    let comm_once = input.fault == FieldFaultMode::CommTimeoutOnce;
    let mut applied: Vec<Value> = Vec::new();
    let mut failure: Option<String> = None;
    let mut simulated_failure_point: Option<String> = None;

    for (index, command) in commands.iter().enumerate() {
        let point_id = command["point_id"].as_str().unwrap_or_default().to_owned();
        let target_value = command["target_point_value"].as_f64().unwrap_or_default();
        let previous_value = command["previous_point_value"].as_f64().unwrap_or_default();
        let target_control = command["target_control"].as_f64().unwrap_or_default();
        let fails_now = comm_persistent || (comm_once && index == commands.len().saturating_sub(1));
        if fails_now {
            simulated_failure_point = Some(point_id.clone());
            let failure_reason = format!(
                "{base}; simulated_fault={} point={} previous={:.3} target={:.3}; not applied: GATEWAY_COMM_TIMEOUT",
                input.fault.as_str(),
                point_id,
                previous_value,
                target_value
            );
            let intent_seq = audit(
                input.store,
                "industrial.write.intent",
                input.actor,
                &point_id,
                Some(previous_value),
                Some(target_value),
                &failure_reason,
            );
            let failed_seq = audit(
                input.store,
                "industrial.write.failed",
                input.actor,
                &point_id,
                Some(previous_value),
                None,
                &failure_reason,
            );
            let mut failed_command = command.clone();
            failed_command["status"] = json!("failed_simulated_timeout");
            failed_command["audit_intent_seq"] = json!(intent_seq);
            failed_command["audit_seq"] = json!(failed_seq);
            failed_command["error"] = json!("GATEWAY_COMM_TIMEOUT (simulated fault injection)");
            failure = Some(format!("{point_id}: GATEWAY_COMM_TIMEOUT (simulated)"));
            // Record the failed command in commands evidence below via applied? Keep
            // it in a separate list for output; also include in commands output.
            failed_command["_failed"] = json!(true);
            applied.push(failed_command);
            break;
        }
        let client_id = format!("dc:{}:c{}", input.decision_cycle_id, input.cycle_no);
        let write_reason = format!(
            "{base}; control={} point={} prev={:.3} target={:.3} ({:.2}→{:.2})",
            command["control"].as_str().unwrap_or("?"),
            point_id,
            previous_value,
            target_value,
            command["previous_control"].as_f64().unwrap_or_default(),
            target_control
        );
        let request = crate::industrial::WriteRequest {
            point_id: point_id.clone(),
            value: target_value,
            client_id: client_id.clone(),
            reason: write_reason,
        };
        match hub.write(request, input.actor).await {
            Ok(response) => {
                let mut ok_command = command.clone();
                ok_command["status"] = json!("applied");
                ok_command["applied_value"] = response
                    .get("applied_value")
                    .and_then(Value::as_f64)
                    .map(Value::from)
                    .unwrap_or(Value::Null);
                ok_command["audit_intent_seq"] = response
                    .pointer("/audit_intent/seq")
                    .cloned()
                    .unwrap_or(Value::Null);
                ok_command["audit_seq"] = response
                    .pointer("/audit/seq")
                    .cloned()
                    .unwrap_or(Value::Null);
                ok_command["field_write"] =
                    response.get("field_write").cloned().unwrap_or(Value::Null);
                applied.push(ok_command);
            }
            Err(error) => {
                failure = Some(format!("{}: {} {}", point_id, error.code, error.detail));
                let mut failed_command = command.clone();
                failed_command["status"] = json!("failed_gateway");
                failed_command["error"] = json!(format!("{} {}", error.code, error.detail));
                applied.push(failed_command);
                break;
            }
        }
    }

    let applied_ok = applied
        .iter()
        .filter(|item| item["status"] == "applied")
        .cloned()
        .collect::<Vec<_>>();
    let applied_count = applied_ok.len();

    if failure.is_some() {
        // Roll back successfully applied points in reverse order.
        let mut rollbacks = Vec::new();
        let mut rollback_failed = false;
        for command in applied_ok.iter().rev() {
            let point_id = command["point_id"].as_str().unwrap_or_default().to_owned();
            let previous_value = command["previous_point_value"].as_f64().unwrap_or_default();
            let target_value = command["target_point_value"].as_f64().unwrap_or_default();
            let rollback_reason = format!(
                "{base}; rollback=true point={} previous={:.3} target={:.3} caused_by={}",
                point_id,
                previous_value,
                target_value,
                failure.as_deref().unwrap_or("unknown")
            );
            if comm_persistent {
                let intent_seq = audit(
                    input.store,
                    "industrial.write.intent",
                    input.actor,
                    &point_id,
                    Some(target_value),
                    Some(previous_value),
                    &rollback_reason,
                );
                let failed_seq = audit(
                    input.store,
                    "industrial.write.failed",
                    input.actor,
                    &point_id,
                    Some(target_value),
                    None,
                    &format!("{rollback_reason}; not applied: GATEWAY_COMM_TIMEOUT (simulated persistent)"),
                );
                rollback_failed = true;
                rollbacks.push(json!({
                    "point_id": point_id,
                    "target_point_value": previous_value,
                    "status": "rollback_failed",
                    "audit_intent_seq": intent_seq,
                    "audit_seq": failed_seq,
                    "error": "GATEWAY_COMM_TIMEOUT (simulated persistent)",
                }));
                continue;
            }
            let request = crate::industrial::WriteRequest {
                point_id: point_id.clone(),
                value: previous_value,
                client_id: format!("dc:{}:c{}:rb", input.decision_cycle_id, input.cycle_no),
                reason: rollback_reason,
            };
            match hub.write(request, input.actor).await {
                Ok(response) => rollbacks.push(json!({
                    "point_id": point_id,
                    "target_point_value": previous_value,
                    "status": "rolled_back",
                    "audit_intent_seq": response.pointer("/audit_intent/seq").cloned().unwrap_or(Value::Null),
                    "audit_seq": response.pointer("/audit/seq").cloned().unwrap_or(Value::Null),
                })),
                Err(error) => {
                    rollback_failed = true;
                    rollbacks.push(json!({
                        "point_id": point_id,
                        "target_point_value": previous_value,
                        "status": "rollback_failed",
                        "error": format!("{} {}", error.code, error.detail),
                    }));
                }
            }
        }
        let all_rolled_back = !rollback_failed && applied_count > 0;
        let status = if rollback_failed {
            "safe_hold"
        } else if applied_count > 0 {
            "rolled_back"
        } else {
            "failed_hold"
        };
        let safe_hold = true;
        let reason = format!(
            "{base}; failure={}; applied={} rolled_back={} rollback_failed={} safe_hold={}",
            failure.as_deref().unwrap_or("unknown"),
            applied_count,
            all_rolled_back,
            rollback_failed,
            safe_hold
        );
        audit(
            input.store,
            "field.write.safe_hold",
            input.actor,
            &format!("{}:c{}", input.decision_cycle_id, input.cycle_no),
            None,
            None,
            &reason,
        );
        if safe_hold {
            let current = input.store.field_state().unwrap_or_default();
            let latch_reason = format!(
                "auto_latched_by_safe_hold; dc={} cycle={}; {}",
                input.decision_cycle_id, input.cycle_no, reason
            );
            let _ =
                input
                    .store
                    .update_field_state(true, &current.policy, input.actor, &latch_reason);
            audit(
                input.store,
                "field.emergency_stop",
                input.actor,
                "field-safety",
                Some(if current.emergency_stop { 1.0 } else { 0.0 }),
                Some(1.0),
                &latch_reason,
            );
        }
        let note = if safe_hold {
            "现场写入通信异常/回滚失败：进入 dead-man 安全保持，后续周期不再自动写直到人工解除急停或恢复策略"
        } else if all_rolled_back {
            "现场写入失败：已回滚到最近安全设定，保持当前控制"
        } else {
            "现场写入失败且未产生已应用点位，保持最近安全设定"
        };
        // Keep only real applied records plus failed entry; mark failed record.
        let mut command_evidence = Vec::new();
        for item in &applied {
            let mut item = item.clone();
            if item.get("_failed").is_some() {
                item.as_object_mut().map(|map| map.remove("_failed"));
                item["status"] = json!("failed_simulated_timeout");
            } else if item["status"] == "applied" {
                item["status"] = json!(if rollback_failed {
                    "applied_rollback_failed"
                } else {
                    "applied_then_rolled_back"
                });
            }
            command_evidence.push(item);
        }
        return FieldExecutionOutput {
            result: json!({
                "policy": "auto_with_guardrails",
                "status": status,
                "field_write": applied_count > 0,
                "blocked": true,
                "safe_hold_triggered": safe_hold,
                "emergency_stop": false,
                "fault_injected": input.fault.as_str(),
                "gateway": gateway_json,
                "checks": checks,
                "commands": command_evidence,
                "rollback": rollbacks,
                "failure": failure.clone(),
                "simulated_failure_point": simulated_failure_point,
                "audit_safe_hold": true,
                "note": note,
            }),
            status: status.to_owned(),
            field_write: applied_count > 0,
            blocked: true,
            safe_hold_triggered: safe_hold,
            writes_applied: applied_count,
            writes_skipped: 0,
            blocked_reason: failure,
        };
    }

    // All writes applied successfully.
    let duration_ms = runtime_started.elapsed().as_millis() as u64;
    let applied_points: Vec<String> = applied
        .iter()
        .filter_map(|command| command["point_id"].as_str().map(str::to_owned))
        .collect();
    crate::assets::record_runtime_for_points(
        input.store,
        &applied_points,
        input.runtime_hours,
        input.actor,
    );
    FieldExecutionOutput {
        result: json!({
            "policy": "auto_with_guardrails",
            "status": "applied",
            "field_write": applied_count > 0,
            "blocked": false,
            "safe_hold_triggered": false,
            "emergency_stop": false,
            "fault_injected": input.fault.as_str(),
            "gateway": gateway_json,
            "checks": checks,
            "commands": applied,
            "runtime_hours_accounted": input.runtime_hours,
            "elapsed_ms": duration_ms,
            "note": format!("现场写入 {} 个设定点（{}）；两阶段写审计带 decision_cycle_id/model/strategy/evidence", applied_count, if simulated { "模拟网关，未接现场" } else { "真实网关配置" }),
        }),
        status: "applied".to_owned(),
        field_write: applied_count > 0,
        blocked: false,
        safe_hold_triggered: false,
        writes_applied: applied_count,
        writes_skipped: 0,
        blocked_reason: None,
    }
}

/// Result when a previous field write failure latched safe-hold for the rest
/// of the run. No gateway call is attempted.
pub fn latched_safe_hold_result(input: &FieldExecutionInput<'_>) -> FieldExecutionOutput {
    let reason = format!("{}; blocked_by=safe_hold_latched", base_reason(input));
    audit(
        input.store,
        "field.write.blocked",
        input.actor,
        &format!("{}:c{}", input.decision_cycle_id, input.cycle_no),
        None,
        None,
        &reason,
    );
    let mut out = empty_result(
        input,
        "safe_hold_latched",
        false,
        true,
        true,
        "现场写入安全保持锁存中：后续周期不自动写，需人工处理并解除急停/恢复策略",
        json!({"reason": reason}),
    );
    out.blocked_reason = Some("safe_hold_latched".to_owned());
    out
}

/// Execute one field step from a synchronous worker thread. Uses a small
/// current-thread Tokio runtime for the existing async IndustrialHub write path.
pub fn execute_field_step(input: FieldExecutionInput<'_>) -> Result<FieldExecutionOutput, String> {
    let started = std::time::Instant::now();
    let run = || -> Result<FieldExecutionOutput, String> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|error| format!("failed to build field execution runtime: {error}"))?;
        Ok(runtime.block_on(execute_async(input, started)))
    };
    // If called inside an existing Tokio runtime (e.g. an async test), moving
    // the blocking work to a scoped OS thread avoids nested-runtime panics.
    if tokio::runtime::Handle::try_current().is_ok() {
        std::thread::scope(|scope| {
            scope
                .spawn(run)
                .join()
                .map_err(|_| "field execution thread panicked".to_owned())?
        })
    } else {
        run()
    }
}

/// Small deterministic helper for tests/UI documentation: validate that the
/// default simulated gateway point image aligns with baseline AI controls.
pub fn mapping_summary() -> Value {
    json!(FIELD_MAPPINGS
        .iter()
        .map(|mapping| json!({
            "control": mapping.control,
            "point_id": mapping.point_id,
            "scale": mapping.scale,
            "max_delta": mapping.max_delta,
            "interlock_min": mapping.interlock_min,
            "interlock_max": mapping.interlock_max,
        }))
        .collect::<Vec<_>>())
}

/// Fail-closed result if the field executor itself cannot start (for example
/// runtime construction failure). No gateway write is attempted.
pub fn internal_failure_result(error: &str) -> FieldExecutionOutput {
    FieldExecutionOutput {
        result: json!({
            "policy": "auto_with_guardrails",
            "status": "safe_hold",
            "field_write": false,
            "blocked": true,
            "safe_hold_triggered": true,
            "gateway": {"simulated": true, "note": "现场执行器内部错误，未触碰网关"},
            "error": error,
            "note": "现场执行器启动失败：失败关闭并保持当前控制",
        }),
        status: "safe_hold".to_owned(),
        field_write: false,
        blocked: true,
        safe_hold_triggered: true,
        writes_applied: 0,
        writes_skipped: 0,
        blocked_reason: Some(error.to_owned()),
    }
}

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or_default()
}

#[derive(Debug, Clone)]
pub struct ConfirmationDecisionError {
    pub status: u16,
    pub code: &'static str,
    pub title: &'static str,
    pub detail: String,
}

impl ConfirmationDecisionError {
    fn new(
        status: u16,
        code: &'static str,
        title: &'static str,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            status,
            code,
            title,
            detail: detail.into(),
        }
    }
}

pub fn field_confirmation_view(record: &FieldConfirmationRecord) -> Value {
    let commands = serde_json::from_str::<Value>(&record.commands_json).unwrap_or(Value::Null);
    let result = record
        .result_json
        .as_deref()
        .map(|raw| serde_json::from_str::<Value>(raw).unwrap_or(Value::String(raw.to_owned())))
        .unwrap_or(Value::Null);
    json!({
        "id": record.id,
        "decision_cycle_id": record.decision_cycle_id,
        "cycle_no": record.cycle_no,
        "status": record.status,
        "created_by": record.created_by,
        "reason": record.reason,
        "commands": commands,
        "result": result,
        "decided_by": record.decided_by,
        "decided_at": record.decided_at,
        "created_at": record.created_at,
        "updated_at": record.updated_at,
    })
}

fn validate_pending_command(
    command: &Value,
    points: &[crate::industrial::Point],
) -> Result<(String, f64, f64, String, f64, f64), String> {
    let point_id = command["point_id"]
        .as_str()
        .ok_or_else(|| "pending command missing point_id".to_owned())?
        .to_owned();
    let target = command["target_point_value"]
        .as_f64()
        .filter(|value| value.is_finite())
        .ok_or_else(|| format!("{point_id} target_point_value must be finite"))?;
    let target_control = command["target_control"]
        .as_f64()
        .filter(|value| value.is_finite())
        .ok_or_else(|| format!("{point_id} target_control must be finite"))?;
    let control = command["control"].as_str().unwrap_or_default().to_owned();
    let mapping = FIELD_MAPPINGS
        .iter()
        .find(|mapping| mapping.point_id == point_id)
        .ok_or_else(|| format!("{point_id} 不在现场映射白名单内"))?;
    if mapping.control != control {
        return Err(format!(
            "{point_id} 控制量 {control} 与映射 {} 不一致",
            mapping.control
        ));
    }
    if (target - target_control * mapping.scale).abs() > 1.0e-6 {
        return Err(format!("{point_id} 目标工程值与控制量换算不一致"));
    }
    let point = points
        .iter()
        .find(|point| point.id == point_id)
        .ok_or_else(|| format!("点位 {point_id} 不存在"))?;
    if !point.writable || point.kind != "setpoint" {
        return Err(format!("点位 {point_id} 不是可写设定点"));
    }
    if point.quality != "good" {
        return Err(format!(
            "点位 {point_id} 质量 {}，禁止确认写入",
            point.quality
        ));
    }
    if target < point.min
        || target > point.max
        || target < mapping.interlock_min
        || target > mapping.interlock_max
    {
        return Err(format!(
            "{point_id}={target:.3} 超出点位/联锁范围 [{}, {}]",
            point.min.max(mapping.interlock_min),
            point.max.min(mapping.interlock_max)
        ));
    }
    let delta = (target - point.value).abs();
    if delta > mapping.max_delta + 1.0e-9 {
        return Err(format!(
            "{point_id} 当前 {:.3} → 目标 {:.3}，变化 {:.3} 超过确认时单周期限速 {:.3}",
            point.value, target, delta, mapping.max_delta
        ));
    }
    // Rollback must restore the value that is live at confirmation time, not
    // the proposal-time snapshot which can be stale if the point moved while
    // the confirmation was pending.
    Ok((
        point_id,
        target,
        point.value,
        control,
        target_control,
        delta,
    ))
}

type PlannedFieldWrite = (String, f64, f64, String);

fn confirmation_safety_reasons(
    commands: &[Value],
    points: &[crate::industrial::Point],
    skipped_noop: &mut usize,
) -> Result<Vec<PlannedFieldWrite>, Vec<String>> {
    let mut reasons = Vec::new();
    match points
        .iter()
        .find(|point| point.id == "reactor.temperature")
    {
        Some(point) if point.quality == "good" && (5.0..=40.0).contains(&point.value) => {}
        Some(point) => reasons.push(format!(
            "反应器温度联锁不满足：value={} quality={}",
            point.value, point.quality
        )),
        None => reasons.push("缺少 reactor.temperature 点位，联锁无法确认".to_owned()),
    }
    match points.iter().find(|point| point.id == "aerobic.kla") {
        Some(point) if point.quality == "good" && point.value > 0.0 => {}
        Some(point) => reasons.push(format!(
            "曝气 KLa 联锁不满足：value={} quality={}",
            point.value, point.quality
        )),
        None => reasons.push("缺少 aerobic.kla 点位，联锁无法确认".to_owned()),
    }
    let mut writes = Vec::new();
    let mut seen_points = std::collections::HashSet::new();
    for command in commands {
        match validate_pending_command(command, points) {
            Ok((point_id, target, previous_live, control, target_control, delta)) => {
                if !seen_points.insert(point_id.clone()) {
                    reasons.push(format!(
                        "点位 {point_id} 在一次确认中出现多次命令，拒绝按不确定顺序写入"
                    ));
                    continue;
                }
                if delta < 1.0e-9 {
                    *skipped_noop += 1;
                } else {
                    writes.push((point_id, target, previous_live, format!(
                        "control={control} target_control={target_control:.3} previous_live={previous_live:.3} target={target:.3}"
                    )));
                }
            }
            Err(reason) => reasons.push(reason),
        }
    }
    if reasons.is_empty() {
        Ok(writes)
    } else {
        Err(reasons)
    }
}

/// Confirm or reject a persisted manual-confirm pending set. Confirmation
/// revalidates the whitelist, point quality, hard/interlock ranges, current
/// rate limit and device interlocks against the live gateway image, then
/// writes through `IndustrialHub::write`. Any failed write rolls back applied
/// points and latches emergency stop (fail-closed).
pub async fn decide_field_confirmation(
    store: &Store,
    hub: &IndustrialHub,
    id: &str,
    actor: &str,
    confirm: bool,
    note: &str,
) -> Result<Value, ConfirmationDecisionError> {
    let Some(record) = store.get_field_confirmation(id).map_err(|error| {
        ConfirmationDecisionError::new(
            500,
            "FIELD_CONFIRMATION_STORE_ERROR",
            "Internal error",
            error.to_string(),
        )
    })?
    else {
        return Err(ConfirmationDecisionError::new(
            404,
            "FIELD_CONFIRMATION_NOT_FOUND",
            "Not found",
            format!("field confirmation {id} does not exist"),
        ));
    };
    if record.status != "pending" {
        return Err(ConfirmationDecisionError::new(
            409,
            "FIELD_CONFIRMATION_NOT_PENDING",
            "Conflict",
            format!("field confirmation {id} is already {}", record.status),
        ));
    }
    let now = now_unix();
    let note_text = note.trim();
    let (simulated, gateway) = gateway_note(Some(hub));

    if !confirm {
        let result = json!({"status": "rejected", "note": note_text, "applied_count": 0});
        let decided = store
            .decide_field_confirmation(
                id,
                "rejected",
                actor,
                now,
                &serde_json::to_string(&result).unwrap_or_else(|_| "{}".to_owned()),
            )
            .map_err(|error| {
                ConfirmationDecisionError::new(
                    500,
                    "FIELD_CONFIRMATION_STORE_ERROR",
                    "Internal error",
                    error.to_string(),
                )
            })?
            .ok_or_else(|| {
                ConfirmationDecisionError::new(
                    409,
                    "FIELD_CONFIRMATION_NOT_PENDING",
                    "Conflict",
                    "field confirmation is no longer pending",
                )
            })?;
        let audit_seq = audit(
            store,
            "field.confirm.rejected",
            actor,
            id,
            None,
            None,
            &format!(
                "confirmation={id} dc={} cycle={} status=rejected applied=0 note={}",
                record.decision_cycle_id, record.cycle_no, note_text
            ),
        );
        return Ok(json!({
            "confirmation": field_confirmation_view(&decided),
            "audit_seq": audit_seq,
            "audit_action": "field.confirm.rejected",
            "applied_count": 0,
            "field_write": false,
        }));
    }

    let state = store.field_state().map_err(|error| {
        ConfirmationDecisionError::new(
            500,
            "FIELD_CONFIRMATION_STORE_ERROR",
            "Internal error",
            error.to_string(),
        )
    })?;
    if state.emergency_stop {
        audit(
            store,
            "field.confirm.blocked",
            actor,
            id,
            None,
            None,
            &format!("confirmation={id} blocked_by=emergency_stop"),
        );
        return Err(ConfirmationDecisionError::new(
            409,
            "FIELD_EMERGENCY_STOP",
            "Conflict",
            "field emergency stop is active; clear it before confirming pending writes",
        ));
    }
    let commands = serde_json::from_str::<Vec<Value>>(&record.commands_json).map_err(|error| {
        ConfirmationDecisionError::new(
            409,
            "FIELD_CONFIRMATION_INVALID",
            "Conflict",
            format!("pending commands JSON invalid: {error}"),
        )
    })?;
    if commands.is_empty() || commands.len() > FIELD_MAPPINGS.len() {
        return Err(ConfirmationDecisionError::new(
            409,
            "FIELD_CONFIRMATION_INVALID",
            "Conflict",
            "pending confirmation must contain 1 to 5 whitelisted commands",
        ));
    }
    let command_points: Vec<String> = commands
        .iter()
        .filter_map(|command| {
            command
                .get("point_id")
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .collect();
    match store.blocking_assets_for_points(&command_points) {
        Ok(blocking) if !blocking.is_empty() => {
            let detail = crate::assets::blocking_assets_detail(&blocking);
            audit(
                store,
                "field.confirm.blocked",
                actor,
                id,
                None,
                None,
                &format!("confirmation={id} blocked_by=asset_interlock {detail}"),
            );
            return Err(ConfirmationDecisionError::new(
                409,
                "FIELD_ASSET_INTERLOCK",
                "Conflict",
                format!("mapped asset is in a blocking state: {detail}"),
            ));
        }
        Ok(_) => {}
        Err(error) => {
            return Err(ConfirmationDecisionError::new(
                500,
                "FIELD_CONFIRMATION_STORE_ERROR",
                "Internal error",
                format!("asset interlock check failed closed: {error}"),
            ));
        }
    }
    let points = hub.points();
    let mut skipped_noop = 0_usize;
    let writes = match confirmation_safety_reasons(&commands, &points, &mut skipped_noop) {
        Ok(writes) => writes,
        Err(reasons) => {
            let reason_text = reasons.join(" | ");
            audit(
                store,
                "field.confirm.blocked",
                actor,
                id,
                None,
                None,
                &format!(
                    "confirmation={id} dc={} cycle={} blocked_by=revalidation_failed; {reason_text}",
                    record.decision_cycle_id, record.cycle_no
                ),
            );
            return Err(ConfirmationDecisionError::new(
                409,
                "FIELD_CONFIRM_REVALIDATION_FAILED",
                "Conflict",
                format!("现场复核未通过，未写入任何点位：{reason_text}"),
            ));
        }
    };

    let base_write_reason = format!(
        "manual_confirm=true confirmation={id} dc={} cycle={} approved_by={actor} policy=manual_confirm",
        record.decision_cycle_id, record.cycle_no
    );
    let mut applied: Vec<Value> = Vec::new();
    let mut failure: Option<String> = None;
    for (index, (point_id, target, previous_live, detail)) in writes.iter().enumerate() {
        let request = crate::industrial::WriteRequest {
            point_id: point_id.clone(),
            value: *target,
            client_id: format!("fc:{id}:{index}"),
            reason: bounded_reason(&format!("{base_write_reason}; {detail}")),
        };
        match hub.write(request, actor).await {
            Ok(response) => {
                applied.push(json!({
                    "point_id": point_id,
                    "target_point_value": target,
                    "previous_point_value": previous_live,
                    "status": "applied",
                    "applied_value": response.get("applied_value"),
                    "audit_intent_seq": response.pointer("/audit_intent/seq"),
                    "audit_seq": response.pointer("/audit/seq"),
                    "field_write": response.get("field_write"),
                }));
            }
            Err(error) => {
                failure = Some(format!("{point_id}: {} {}", error.code, error.detail));
                break;
            }
        }
    }
    if let Some(failure_text) = failure {
        let mut rollbacks = Vec::new();
        let mut rollback_failed = false;
        for (index, item) in applied.iter().enumerate().rev() {
            let point_id = item["point_id"].as_str().unwrap_or_default().to_owned();
            let target = item["target_point_value"].as_f64().unwrap_or_default();
            let previous = item["previous_point_value"].as_f64().unwrap_or(target);
            let request = crate::industrial::WriteRequest {
                point_id: point_id.clone(),
                value: previous,
                client_id: format!("fc:{id}:{index}:rb"),
                reason: bounded_reason(&format!(
                    "{base_write_reason}; rollback=true caused_by={failure_text}"
                )),
            };
            match hub.write(request, actor).await {
                Ok(response) => rollbacks.push(json!({
                    "point_id": point_id,
                    "target_point_value": previous,
                    "status": "rolled_back",
                    "audit_intent_seq": response.pointer("/audit_intent/seq"),
                    "audit_seq": response.pointer("/audit/seq"),
                })),
                Err(error) => {
                    rollback_failed = true;
                    rollbacks.push(json!({
                        "point_id": point_id,
                        "target_point_value": previous,
                        "status": "rollback_failed",
                        "error": format!("{} {}", error.code, error.detail),
                    }));
                }
            }
        }
        let latch_reason = format!(
            "manual_confirm_failed; confirmation={id} dc={} cycle={} failure={failure_text} rollback_failed={rollback_failed}",
            record.decision_cycle_id, record.cycle_no
        );
        let current = store.field_state().unwrap_or_default();
        let _ = store.update_field_state(true, &current.policy, actor, &latch_reason);
        audit(
            store,
            "field.write.safe_hold",
            actor,
            id,
            None,
            None,
            &latch_reason,
        );
        audit(
            store,
            "field.emergency_stop",
            actor,
            "field-safety",
            Some(if current.emergency_stop { 1.0 } else { 0.0 }),
            Some(1.0),
            &latch_reason,
        );
        let result = json!({
            "status": "failed",
            "failure": failure_text,
            "rollback_failed": rollback_failed,
            "applied": applied,
            "rollback": rollbacks,
            "note": note_text,
            "safe_hold_latched": true,
        });
        let result_text = serde_json::to_string(&result).unwrap_or_else(|_| "{}".to_owned());
        let _ = store.decide_field_confirmation(id, "failed", actor, now, &result_text);
        audit(
            store,
            "field.confirm.failed",
            actor,
            id,
            None,
            None,
            &format!("confirmation={id} failure={failure_text} rollback_failed={rollback_failed} safe_hold_latched=true"),
        );
        return Err(ConfirmationDecisionError::new(
            502,
            "FIELD_CONFIRM_WRITE_FAILED",
            "Bad gateway",
            format!("确认写入失败并已触发安全保持：{failure_text}；回滚失败={rollback_failed}；请排查并解除急停"),
        ));
    }

    let applied_count = applied.len();
    let result = json!({
        "status": "confirmed",
        "applied_count": applied_count,
        "skipped_noop": skipped_noop,
        "commands": applied,
        "note": note_text,
        "gateway": {"simulated": simulated, "note": gateway},
    });
    let result_text = serde_json::to_string(&result).unwrap_or_else(|_| "{}".to_owned());
    let decided = store
        .decide_field_confirmation(id, "confirmed", actor, now, &result_text)
        .map_err(|error| {
            ConfirmationDecisionError::new(
                500,
                "FIELD_CONFIRMATION_STORE_ERROR",
                "Internal error",
                error.to_string(),
            )
        })?
        .ok_or_else(|| {
            ConfirmationDecisionError::new(
                409,
                "FIELD_CONFIRMATION_NOT_PENDING",
                "Conflict",
                "field confirmation is no longer pending",
            )
        })?;
    let audit_seq = audit(
        store,
        "field.confirm.applied",
        actor,
        id,
        None,
        None,
        &format!(
            "confirmation={id} dc={} cycle={} applied={} skipped_noop={} gateway_simulated={simulated} note={note_text}",
            record.decision_cycle_id, record.cycle_no, applied_count, skipped_noop
        ),
    );
    Ok(json!({
        "confirmation": field_confirmation_view(&decided),
        "audit_seq": audit_seq,
        "audit_action": "field.confirm.applied",
        "applied_count": applied_count,
        "skipped_noop": skipped_noop,
        "commands": applied,
        "field_write": applied_count > 0,
        "gateway": {"simulated": simulated, "note": gateway},
    }))
}

/// Wait helper used only to keep the timeout constant visible in evidence.
pub fn default_deadman_timeout() -> Duration {
    Duration::from_secs(600)
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Store;
    use serde_json::Value;

    fn controls(do_s: f64, rec: f64, ras: f64, was: f64, pac: f64) -> StudyControls {
        StudyControls {
            do_setpoint: Some(do_s),
            internal_recirc: Some(rec),
            ras_ratio: Some(ras),
            was_ratio: Some(was),
            pac_dose: Some(pac),
        }
    }

    fn baseline() -> StudyControls {
        controls(2.0, 2.0, 1.0, 0.02, 20.0)
    }

    fn candidate() -> StudyControls {
        controls(1.5, 2.5, 1.0, 0.02, 20.0)
    }

    fn point_value(hub: &IndustrialHub, id: &str) -> f64 {
        hub.points()
            .iter()
            .find(|point| point.id == id)
            .map(|point| point.value)
            .unwrap_or(f64::NAN)
    }

    fn run(
        store: &Store,
        hub: &IndustrialHub,
        policy: FieldExecutionPolicy,
        fault: FieldFaultMode,
        baseline_controls: &StudyControls,
        candidate_controls: &StudyControls,
    ) -> FieldExecutionOutput {
        execute_field_step(FieldExecutionInput {
            store,
            hub: Some(hub),
            actor: "test-actor",
            decision_cycle_id: "dc-field-test",
            cycle_no: 1,
            policy,
            emergency_stop: false,
            fault,
            model: "asm2d",
            strategy_id: Some("strategy-test"),
            baseline_controls,
            candidate_controls,
            pre_sim_feasible: true,
            pre_sim_cost_delta_pct: -5.0,
            guardrail_passed: true,
            estimation_trusted: true,
            runtime_hours: 0.0,
        })
        .expect("field execution")
    }

    #[test]
    fn mapping_matches_default_gateway_image() {
        let store = Store::in_memory(4).expect("store");
        let hub = IndustrialHub::simulated(store);
        let status = hub.points();
        assert_eq!(mapping_summary().as_array().expect("mappings").len(), 5);
        for mapping in FIELD_MAPPINGS {
            let point = status
                .iter()
                .find(|point| point.id == mapping.point_id)
                .unwrap_or_else(|| panic!("missing point {}", mapping.point_id));
            assert!(point.writable);
            assert_eq!(point.quality, "good");
        }
        assert!((point_value(&hub, "aerobic.do") - 2.0).abs() < 1e-9);
        assert!((point_value(&hub, "anoxic.recirc") - 2.0).abs() < 1e-9);
        assert!((point_value(&hub, "clarifier.ras") - 500.0).abs() < 1e-9);
        assert!((point_value(&hub, "clarifier.was") - 20.0).abs() < 1e-9);
        assert!((point_value(&hub, "pac.dose") - 20.0).abs() < 1e-9);
    }

    #[test]
    fn dry_run_and_manual_confirm_never_write_but_audit() {
        let store = Store::in_memory(4).expect("store");
        let hub = IndustrialHub::simulated(store.clone());
        let dry = run(
            &store,
            &hub,
            FieldExecutionPolicy::DryRun,
            FieldFaultMode::None,
            &baseline(),
            &candidate(),
        );
        assert_eq!(dry.status, "dry_run");
        assert!(!dry.field_write);
        assert!(!dry.blocked);
        assert_eq!(
            dry.result["would_write"]
                .as_array()
                .expect("would_write")
                .len(),
            2
        );
        assert!((point_value(&hub, "aerobic.do") - 2.0).abs() < 1e-9);
        assert!((point_value(&hub, "anoxic.recirc") - 2.0).abs() < 1e-9);

        let manual = run(
            &store,
            &hub,
            FieldExecutionPolicy::ManualConfirm,
            FieldFaultMode::None,
            &baseline(),
            &candidate(),
        );
        assert_eq!(manual.status, "awaiting_confirmation");
        assert!(!manual.field_write);
        assert!(!manual.blocked);
        assert_eq!(
            manual.result["pending"].as_array().expect("pending").len(),
            2
        );
        assert!((point_value(&hub, "aerobic.do") - 2.0).abs() < 1e-9);

        let actions = store
            .list_audit(10)
            .expect("audit")
            .into_iter()
            .map(|record| record.action)
            .collect::<Vec<_>>();
        assert!(actions.contains(&"field.write.dry_run".to_owned()));
        assert!(actions.contains(&"field.write.pending_confirmation".to_owned()));
        assert!(!actions.contains(&"industrial.write".to_owned()));
    }

    #[test]
    fn auto_with_guardrails_writes_points_with_traceable_audit() {
        let store = Store::in_memory(8).expect("store");
        let hub = IndustrialHub::simulated(store.clone());
        let output = run(
            &store,
            &hub,
            FieldExecutionPolicy::AutoWithGuardrails,
            FieldFaultMode::None,
            &baseline(),
            &candidate(),
        );
        assert_eq!(output.status, "applied", "{}", output.result);
        assert!(output.field_write);
        assert!(!output.blocked);
        assert_eq!(output.writes_applied, 2);
        assert!((point_value(&hub, "aerobic.do") - 1.5).abs() < 1e-9);
        assert!((point_value(&hub, "anoxic.recirc") - 2.5).abs() < 1e-9);
        assert_eq!(output.result["gateway"]["simulated"], true);

        let audits = store.list_audit(20).expect("audit");
        let writes = audits
            .iter()
            .filter(|record| record.action == "industrial.write")
            .collect::<Vec<_>>();
        assert_eq!(writes.len(), 2);
        for record in &writes {
            assert!(
                record.reason.contains("policy=auto_with_guardrails"),
                "{}",
                record.reason
            );
            assert!(
                record.reason.contains("dc=dc-field-test"),
                "{}",
                record.reason
            );
            assert!(record.reason.contains("model=asm2d"), "{}", record.reason);
            assert!(
                record.reason.contains("strategy=strategy-test"),
                "{}",
                record.reason
            );
        }
        let intents = audits
            .iter()
            .filter(|record| record.action == "industrial.write.intent")
            .collect::<Vec<_>>();
        assert_eq!(intents.len(), 2);
        assert!(intents
            .iter()
            .all(|record| record.reason.contains("evidence=feasible:true")));
    }

    #[test]
    fn rate_limit_and_interlock_block_all_field_writes() {
        let store = Store::in_memory(8).expect("store");
        let hub = IndustrialHub::simulated(store.clone());
        // DO delta = 2.0 exceeds the field per-cycle limit of 1.0.
        let too_fast = controls(4.0, 2.0, 1.0, 0.02, 20.0);
        let rate = run(
            &store,
            &hub,
            FieldExecutionPolicy::AutoWithGuardrails,
            FieldFaultMode::None,
            &baseline(),
            &too_fast,
        );
        assert!(rate.blocked);
        assert!(!rate.field_write);
        assert!(!rate.safe_hold_triggered);
        assert_eq!(rate.result["gateway"]["simulated"], true);
        assert!((point_value(&hub, "aerobic.do") - 2.0).abs() < 1e-9);
        let audits = store.list_audit(20).expect("audit");
        assert!(
            audits
                .iter()
                .any(|record| record.action == "field.write.blocked"
                    && record.reason.contains("限速"))
        );

        let interlock = run(
            &store,
            &hub,
            FieldExecutionPolicy::AutoWithGuardrails,
            FieldFaultMode::InterlockOpen,
            &baseline(),
            &candidate(),
        );
        assert!(interlock.blocked);
        assert!(interlock.safe_hold_triggered);
        assert!(!interlock.field_write);
        assert!((point_value(&hub, "aerobic.do") - 2.0).abs() < 1e-9);
        assert!(store.field_state().expect("state").emergency_stop);

        let bad_quality = run(
            &store,
            &hub,
            FieldExecutionPolicy::AutoWithGuardrails,
            FieldFaultMode::PointQualityBad,
            &baseline(),
            &candidate(),
        );
        assert!(bad_quality.blocked);
        assert!(bad_quality.safe_hold_triggered);
        assert!(!bad_quality.field_write);
    }

    #[test]
    fn comm_timeout_once_rolls_back_and_latches_deadman() {
        let store = Store::in_memory(8).expect("store");
        let hub = IndustrialHub::simulated(store.clone());
        let output = run(
            &store,
            &hub,
            FieldExecutionPolicy::AutoWithGuardrails,
            FieldFaultMode::CommTimeoutOnce,
            &baseline(),
            &candidate(),
        );
        assert_eq!(output.status, "rolled_back", "{}", output.result);
        assert!(output.blocked);
        assert!(output.field_write);
        assert!(output.safe_hold_triggered);
        assert_eq!(output.writes_applied, 1);
        // First point was written, second timed out, first was rolled back.
        assert!((point_value(&hub, "aerobic.do") - 2.0).abs() < 1e-9);
        assert!((point_value(&hub, "anoxic.recirc") - 2.0).abs() < 1e-9);
        assert_eq!(
            output.result["rollback"]
                .as_array()
                .expect("rollback")
                .len(),
            1
        );
        assert_eq!(output.result["rollback"][0]["status"], "rolled_back");
        assert!(store.field_state().expect("state").emergency_stop);

        let audits = store.list_audit(30).expect("audit");
        assert!(audits
            .iter()
            .any(|record| record.action == "industrial.write"
                && record.reason.contains("rollback=true")));
        assert!(audits
            .iter()
            .any(|record| record.action == "industrial.write.failed"));
        assert!(audits
            .iter()
            .any(|record| record.action == "field.write.safe_hold"));
        assert!(audits
            .iter()
            .any(|record| record.action == "field.emergency_stop"));
    }

    #[test]
    fn comm_timeout_persistent_fails_closed_without_partial_write() {
        let store = Store::in_memory(8).expect("store");
        let hub = IndustrialHub::simulated(store.clone());
        let output = run(
            &store,
            &hub,
            FieldExecutionPolicy::AutoWithGuardrails,
            FieldFaultMode::CommTimeoutPersistent,
            &baseline(),
            &candidate(),
        );
        assert!(output.blocked);
        assert!(output.safe_hold_triggered);
        assert!(!output.field_write);
        assert_eq!(output.writes_applied, 0);
        assert_eq!(output.status, "failed_hold");
        assert!((point_value(&hub, "aerobic.do") - 2.0).abs() < 1e-9);
        assert!((point_value(&hub, "anoxic.recirc") - 2.0).abs() < 1e-9);
        assert!(store.field_state().expect("state").emergency_stop);
    }

    #[test]
    fn emergency_stop_and_latched_hold_block_writes() {
        let store = Store::in_memory(8).expect("store");
        let hub = IndustrialHub::simulated(store.clone());
        store
            .update_field_state(true, "auto_with_guardrails", "test-actor", "estop")
            .expect("estop state");
        let output = execute_field_step(FieldExecutionInput {
            store: &store,
            hub: Some(&hub),
            actor: "test-actor",
            decision_cycle_id: "dc-estop",
            cycle_no: 1,
            policy: FieldExecutionPolicy::AutoWithGuardrails,
            emergency_stop: true,
            fault: FieldFaultMode::None,
            model: "asm2d",
            strategy_id: None,
            baseline_controls: &baseline(),
            candidate_controls: &candidate(),
            pre_sim_feasible: true,
            pre_sim_cost_delta_pct: -5.0,
            guardrail_passed: true,
            estimation_trusted: true,
            runtime_hours: 0.0,
        })
        .expect("field execution");
        assert_eq!(output.status, "blocked_emergency_stop");
        assert!(output.blocked);
        assert!(!output.field_write);
        assert!((point_value(&hub, "aerobic.do") - 2.0).abs() < 1e-9);

        let latched = latched_safe_hold_result(&FieldExecutionInput {
            store: &store,
            hub: Some(&hub),
            actor: "test-actor",
            decision_cycle_id: "dc-estop",
            cycle_no: 2,
            policy: FieldExecutionPolicy::AutoWithGuardrails,
            emergency_stop: true,
            fault: FieldFaultMode::None,
            model: "asm2d",
            strategy_id: None,
            baseline_controls: &baseline(),
            candidate_controls: &candidate(),
            pre_sim_feasible: true,
            pre_sim_cost_delta_pct: -5.0,
            guardrail_passed: true,
            estimation_trusted: true,
            runtime_hours: 0.0,
        });
        assert_eq!(latched.status, "safe_hold_latched");
        assert!(latched.blocked);
        assert!(!latched.field_write);
        let _: Value = latched.result;
    }

    #[test]
    fn confirmation_revalidation_uses_live_previous_value_and_rejects_duplicate_targets() {
        let store = Store::in_memory(2).expect("store");
        let hub = IndustrialHub::simulated(store);
        let points = hub.points();
        let live = points
            .iter()
            .find(|point| point.id == "aerobic.do")
            .expect("aerobic.do")
            .value;
        let target = live - 0.5;
        let command = json!({
            "control": "do_setpoint",
            "point_id": "aerobic.do",
            "scale": 1.0,
            "previous_control": live,
            "target_control": target,
            "previous_point_value": 99.0,
            "target_point_value": target,
            "status": "planned",
        });
        let mut skipped_noop = 0;
        let writes =
            confirmation_safety_reasons(std::slice::from_ref(&command), &points, &mut skipped_noop)
                .expect("valid command");
        assert_eq!(writes.len(), 1);
        assert_eq!(writes[0].0, "aerobic.do");
        assert_eq!(writes[0].1, target);
        assert_eq!(
            writes[0].2, live,
            "rollback value must be the live value at confirmation time, not stale proposed previous"
        );
        let duplicate =
            confirmation_safety_reasons(&[command.clone(), command], &points, &mut skipped_noop)
                .expect_err("duplicate point target must fail closed");
        assert!(duplicate.iter().any(|reason| reason.contains("出现多次")));
    }

    #[tokio::test]
    async fn manual_confirm_persists_confirms_with_revalidation_and_rejects() {
        let store = Store::in_memory(12).expect("store");
        let hub = IndustrialHub::simulated(store.clone());
        let manual = run(
            &store,
            &hub,
            FieldExecutionPolicy::ManualConfirm,
            FieldFaultMode::None,
            &baseline(),
            &candidate(),
        );
        assert_eq!(manual.status, "awaiting_confirmation", "{}", manual.result);
        let confirmation_id = manual.result["pending_confirmation_id"]
            .as_str()
            .expect("pending id")
            .to_owned();
        assert_eq!(confirmation_id, "fc-dc-field-test-c1");
        let pending = store
            .list_field_confirmations(Some("pending"), 10)
            .expect("pending list");
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].id, confirmation_id);
        assert!((point_value(&hub, "aerobic.do") - 2.0).abs() < 1e-9);
        assert!((point_value(&hub, "anoxic.recirc") - 2.0).abs() < 1e-9);

        let confirmed =
            decide_field_confirmation(&store, &hub, &confirmation_id, "ops", true, "ok")
                .await
                .expect("confirm pending");
        assert_eq!(confirmed["applied_count"], 2, "{confirmed}");
        assert_eq!(confirmed["confirmation"]["status"], "confirmed");
        assert_eq!(confirmed["audit_action"], "field.confirm.applied");
        assert!((point_value(&hub, "aerobic.do") - 1.5).abs() < 1e-9);
        assert!((point_value(&hub, "anoxic.recirc") - 2.5).abs() < 1e-9);
        assert!(store
            .list_field_confirmations(Some("pending"), 10)
            .expect("pending list")
            .is_empty());
        let audits = store.list_audit(40).expect("audit");
        assert!(audits
            .iter()
            .any(|record| record.action == "field.confirm.applied"));
        let manual_writes = audits
            .iter()
            .filter(|record| {
                record.action == "industrial.write" && record.reason.contains("manual_confirm=true")
            })
            .collect::<Vec<_>>();
        assert_eq!(manual_writes.len(), 2);
        assert!(manual_writes
            .iter()
            .all(|record| record.reason.contains(&confirmation_id)));
        // Second confirmation attempt must conflict.
        let again = decide_field_confirmation(&store, &hub, &confirmation_id, "ops", true, "again")
            .await
            .expect_err("already confirmed");
        assert_eq!(again.status, 409);
        assert_eq!(again.code, "FIELD_CONFIRMATION_NOT_PENDING");

        // New pending set with RAS 1.0 -> 0.8; reject leaves gateway untouched.
        let ras_candidate = controls(1.5, 2.5, 0.8, 0.02, 20.0);
        let manual2 = execute_field_step(FieldExecutionInput {
            store: &store,
            hub: Some(&hub),
            actor: "test-actor",
            decision_cycle_id: "dc-field-reject",
            cycle_no: 1,
            policy: FieldExecutionPolicy::ManualConfirm,
            emergency_stop: false,
            fault: FieldFaultMode::None,
            model: "asm2d",
            strategy_id: None,
            baseline_controls: &controls(1.5, 2.5, 1.0, 0.02, 20.0),
            candidate_controls: &ras_candidate,
            pre_sim_feasible: true,
            pre_sim_cost_delta_pct: -3.0,
            guardrail_passed: true,
            estimation_trusted: true,
            runtime_hours: 0.0,
        })
        .expect("manual2");
        assert_eq!(
            manual2.status, "awaiting_confirmation",
            "{}",
            manual2.result
        );
        let reject_id = manual2.result["pending_confirmation_id"]
            .as_str()
            .expect("reject id")
            .to_owned();
        let rejected = decide_field_confirmation(&store, &hub, &reject_id, "ops", false, "no")
            .await
            .expect("reject");
        assert_eq!(rejected["confirmation"]["status"], "rejected");
        assert_eq!(rejected["applied_count"], 0);
        assert!((point_value(&hub, "clarifier.ras") - 500.0).abs() < 1e-9);
        assert!(store
            .list_audit(60)
            .expect("audit")
            .iter()
            .any(|record| record.action == "field.confirm.rejected"));

        // Third pending set: another point moved beyond the current rate limit
        // must fail closed at confirm time and keep the pending row.
        let manual3 = execute_field_step(FieldExecutionInput {
            store: &store,
            hub: Some(&hub),
            actor: "test-actor",
            decision_cycle_id: "dc-field-revalidate",
            cycle_no: 1,
            policy: FieldExecutionPolicy::ManualConfirm,
            emergency_stop: false,
            fault: FieldFaultMode::None,
            model: "asm2d",
            strategy_id: None,
            baseline_controls: &controls(1.5, 2.5, 1.0, 0.02, 20.0),
            candidate_controls: &ras_candidate,
            pre_sim_feasible: true,
            pre_sim_cost_delta_pct: -3.0,
            guardrail_passed: true,
            estimation_trusted: true,
            runtime_hours: 0.0,
        })
        .expect("manual3");
        let blocked_id = manual3.result["pending_confirmation_id"]
            .as_str()
            .expect("blocked id")
            .to_owned();
        hub.write(
            crate::industrial::WriteRequest {
                point_id: "clarifier.ras".to_owned(),
                value: 100.0,
                client_id: "test-operator".to_owned(),
                reason: "test move gateway point outside pending rate window".to_owned(),
            },
            "ops",
        )
        .await
        .expect("move ras");
        let blocked = decide_field_confirmation(&store, &hub, &blocked_id, "ops", true, "go")
            .await
            .expect_err("revalidation must fail");
        assert_eq!(blocked.status, 409);
        assert_eq!(blocked.code, "FIELD_CONFIRM_REVALIDATION_FAILED");
        assert!(blocked.detail.contains("限速"));
        assert!(store
            .get_field_confirmation(&blocked_id)
            .expect("confirmation")
            .expect("row")
            .status
            .eq("pending"));
        assert_eq!(
            store
                .list_field_confirmations(Some("pending"), 10)
                .expect("pending")
                .len(),
            1
        );
    }

    #[tokio::test]
    async fn asset_fault_interlock_blocks_auto_and_manual_confirm_writes() {
        let store = Store::in_memory(4).expect("store");
        let hub = IndustrialHub::simulated(store.clone());
        let manual = run(
            &store,
            &hub,
            FieldExecutionPolicy::ManualConfirm,
            FieldFaultMode::None,
            &baseline(),
            &candidate(),
        );
        assert_eq!(manual.status, "awaiting_confirmation");
        let pending_id = manual.result["pending_confirmation_id"]
            .as_str()
            .expect("pending id")
            .to_owned();
        assert_eq!(manual.writes_applied, 0);

        crate::assets::transition_asset(
            &store,
            "blower-aerobic",
            crate::assets::AssetTransitionRequest {
                action: "report_fault".to_owned(),
                reason: "test fault".to_owned(),
                fault_code: Some("BEARING_OVERHEAT".to_owned()),
                title: None,
                notes: None,
            },
            "ops",
        )
        .expect("report fault");
        let before = point_value(&hub, "aerobic.do");

        let blocked = execute_field_step(FieldExecutionInput {
            store: &store,
            hub: Some(&hub),
            actor: "test-actor",
            decision_cycle_id: "dc-asset-interlock",
            cycle_no: 1,
            policy: FieldExecutionPolicy::AutoWithGuardrails,
            emergency_stop: false,
            fault: FieldFaultMode::None,
            model: "asm2d",
            strategy_id: None,
            baseline_controls: &baseline(),
            candidate_controls: &candidate(),
            pre_sim_feasible: true,
            pre_sim_cost_delta_pct: -5.0,
            guardrail_passed: true,
            estimation_trusted: true,
            runtime_hours: 0.5,
        })
        .expect("blocked field execution");
        assert_eq!(blocked.status, "blocked_guardrail");
        assert!(blocked.blocked);
        assert!(!blocked.field_write);
        assert_eq!(blocked.writes_applied, 0);
        assert!(blocked
            .blocked_reason
            .as_deref()
            .unwrap_or("")
            .contains("blower-aerobic"));
        assert!((point_value(&hub, "aerobic.do") - before).abs() < 1e-9);
        assert_eq!(
            store
                .get_asset("blower-aerobic")
                .expect("asset")
                .expect("row")
                .runtime_hours,
            0.0
        );

        let manual_blocked =
            decide_field_confirmation(&store, &hub, &pending_id, "ops", true, "go")
                .await
                .expect_err("manual confirmation must be blocked");
        assert_eq!(manual_blocked.status, 409);
        assert_eq!(manual_blocked.code, "FIELD_ASSET_INTERLOCK");
        assert_eq!(
            store
                .get_field_confirmation(&pending_id)
                .expect("confirmation")
                .expect("row")
                .status,
            "pending"
        );
        assert!((point_value(&hub, "aerobic.do") - before).abs() < 1e-9);
    }

    #[test]
    fn successful_auto_write_accrues_runtime_for_the_linked_asset_only() {
        let store = Store::in_memory(4).expect("store");
        let hub = IndustrialHub::simulated(store.clone());
        let output = execute_field_step(FieldExecutionInput {
            store: &store,
            hub: Some(&hub),
            actor: "test-actor",
            decision_cycle_id: "dc-runtime",
            cycle_no: 1,
            policy: FieldExecutionPolicy::AutoWithGuardrails,
            emergency_stop: false,
            fault: FieldFaultMode::None,
            model: "asm2d",
            strategy_id: None,
            baseline_controls: &baseline(),
            candidate_controls: &candidate(),
            pre_sim_feasible: true,
            pre_sim_cost_delta_pct: -5.0,
            guardrail_passed: true,
            estimation_trusted: true,
            runtime_hours: 0.5,
        })
        .expect("field execution");
        assert_eq!(output.status, "applied");
        assert!(output.field_write);
        assert_eq!(output.result["runtime_hours_accounted"], 0.5);
        let blower = store
            .get_asset("blower-aerobic")
            .expect("asset")
            .expect("row");
        let recirc = store
            .get_asset("pump-internal-recirc")
            .expect("asset")
            .expect("row");
        let ras = store.get_asset("pump-ras").expect("asset").expect("row");
        assert_eq!(blower.runtime_hours, 0.5);
        assert_eq!(recirc.runtime_hours, 0.5);
        assert_eq!(ras.runtime_hours, 0.0);
    }

    #[tokio::test]
    async fn standby_backup_coverage_allows_auto_write_and_accrues_backup_runtime() {
        let store = Store::in_memory(8).expect("store");
        let hub = IndustrialHub::simulated(store.clone());
        let points: Vec<String> = hub.points().into_iter().map(|point| point.id).collect();
        crate::assets::register_asset(
            &store,
            crate::assets::RegisterAssetRequest {
                id: Some("blower-aerobic-backup".to_owned()),
                name: "备用好氧曝气风机".to_owned(),
                kind: "blower".to_owned(),
                point_id: None,
                control: None,
                maintenance_due_hours: Some(800.0),
                critical: None,
                design_life_hours: None,
                calendar_due_days: None,
                backup_for: Some("blower-aerobic".to_owned()),
            },
            "ops",
            &points,
        )
        .expect("register backup");
        let fault = crate::assets::transition_asset(
            &store,
            "blower-aerobic",
            crate::assets::AssetTransitionRequest {
                action: "report_fault".to_owned(),
                reason: "bearing".to_owned(),
                fault_code: Some("BEARING_OVERHEAT".to_owned()),
                title: None,
                notes: None,
            },
            "ops",
        )
        .expect("fault primary");
        assert_eq!(
            fault["failover"]["activated"]
                .as_array()
                .expect("activated")
                .len(),
            1
        );
        assert!(store
            .blocking_assets_for_points(&["aerobic.do".to_owned()])
            .expect("blocks")
            .is_empty());

        let output = execute_field_step(FieldExecutionInput {
            store: &store,
            hub: Some(&hub),
            actor: "test-actor",
            decision_cycle_id: "dc-backup-coverage",
            cycle_no: 1,
            policy: FieldExecutionPolicy::AutoWithGuardrails,
            emergency_stop: false,
            fault: FieldFaultMode::None,
            model: "asm2d",
            strategy_id: None,
            baseline_controls: &baseline(),
            candidate_controls: &candidate(),
            pre_sim_feasible: true,
            pre_sim_cost_delta_pct: -5.0,
            guardrail_passed: true,
            estimation_trusted: true,
            runtime_hours: 0.5,
        })
        .expect("field execution");
        assert_eq!(output.status, "applied");
        assert!(output.field_write);
        let backup = store
            .get_asset("blower-aerobic-backup")
            .expect("asset")
            .expect("row");
        let primary = store
            .get_asset("blower-aerobic")
            .expect("asset")
            .expect("row");
        assert_eq!(backup.runtime_hours, 0.5);
        assert_eq!(primary.runtime_hours, 0.0);
    }
}
