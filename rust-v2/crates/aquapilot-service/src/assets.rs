//! Asset registry, operations state machine and maintenance work orders.
//!
//! Assets are the operational layer above industrial gateway points: an asset
//! can be running / standby / fault / maintenance / esd_tripped, carries
//! runtime hours and health, owns maintenance orders, and can block field
//! writes to its mapped point while faulted, under maintenance, or ESD-tripped.
//!
//! The registry is seeded with the five control loops that map to the default
//! ASM2d field setpoints. Site operators can register additional equipment via
//! `POST /api/v1/assets`; all mutations are persisted in SQLite and recorded in
//! both the asset event timeline and the hash-chained audit log.

use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::error::{ApiError, FieldError};
use crate::field::FIELD_MAPPINGS;
use crate::store::{
    to_api_error, AssetEventRecord, AssetRecord, BlockingAssetRecord, MaintenanceOrderRecord,
    SpareMovementRecord, SparePartRecord, Store,
};

pub const ASSET_STATUSES: [&str; 5] = ["running", "standby", "fault", "maintenance", "esd_tripped"];
pub const BLOCKING_STATUSES: [&str; 3] = ["fault", "maintenance", "esd_tripped"];
pub const ASSET_KINDS: [&str; 7] = [
    "blower",
    "pump",
    "mixer",
    "dosing_pump",
    "scraper",
    "sensor",
    "other",
];
pub const ORDER_STATUSES: [&str; 4] = ["open", "in_progress", "completed", "cancelled"];
pub const ORDER_PRIORITIES: [&str; 4] = ["low", "normal", "high", "urgent"];

/// Known fault codes with a human label and a health penalty (percentage points).
pub const FAULT_CODES: [(&str, &str, f64); 6] = [
    ("BEARING_OVERHEAT", "轴承过热", 8.0),
    ("SEAL_LEAK", "密封泄漏", 15.0),
    ("MOTOR_OVERLOAD", "电机过载", 12.0),
    ("VIBRATION_HIGH", "振动过高", 20.0),
    ("CONTROL_FAULT", "控制回路故障", 10.0),
    ("OPERATOR_REPORTED", "人工上报故障", 10.0),
];

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegisterAssetRequest {
    #[serde(default)]
    pub id: Option<String>,
    pub name: String,
    pub kind: String,
    #[serde(default)]
    pub point_id: Option<String>,
    #[serde(default)]
    pub control: Option<String>,
    #[serde(default)]
    pub maintenance_due_hours: Option<f64>,
    #[serde(default)]
    pub critical: Option<bool>,
    #[serde(default)]
    pub backup_for: Option<String>,
    #[serde(default)]
    pub design_life_hours: Option<f64>,
    #[serde(default)]
    pub calendar_due_days: Option<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegisterSparePartRequest {
    #[serde(default)]
    pub id: Option<String>,
    pub name: String,
    #[serde(default)]
    pub sku: String,
    #[serde(default)]
    pub unit: Option<String>,
    #[serde(default)]
    pub on_hand: f64,
    #[serde(default)]
    pub min_quantity: f64,
    #[serde(default)]
    pub location: String,
    #[serde(default)]
    pub asset_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdjustSparePartRequest {
    pub delta: f64,
    #[serde(default)]
    pub reason: String,
    #[serde(default)]
    pub order_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrderPartUse {
    pub part_id: String,
    pub quantity: f64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssetTransitionRequest {
    pub action: String,
    #[serde(default)]
    pub reason: String,
    #[serde(default)]
    pub fault_code: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssetRuntimeRequest {
    pub hours: f64,
    #[serde(default)]
    pub reason: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MaintenanceOrderRequest {
    pub title: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub priority: Option<String>,
    #[serde(default)]
    pub assignee: Option<String>,
    #[serde(default)]
    pub planned_hours: Option<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StartOrderRequest {
    #[serde(default)]
    pub assignee: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CancelOrderRequest {
    #[serde(default)]
    pub reason: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlantEsdRequest {
    pub action: String,
    #[serde(default)]
    pub reason: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompleteOrderRequest {
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub parts: Vec<OrderPartUse>,
}

pub fn status_label(status: &str) -> &'static str {
    match status {
        "running" => "运行中",
        "standby" => "备机待命",
        "fault" => "故障锁存",
        "maintenance" => "检修中",
        "esd_tripped" => "ESD 安全位",
        _ => "未知",
    }
}

fn kind_label(kind: &str) -> &'static str {
    match kind {
        "blower" => "鼓风机",
        "pump" => "泵",
        "mixer" => "搅拌器",
        "dosing_pump" => "加药泵",
        "scraper" => "刮泥机",
        "sensor" => "仪表",
        "other" => "其他",
        _ => "其他",
    }
}

fn order_status_label(status: &str) -> &'static str {
    match status {
        "open" => "待处理",
        "in_progress" => "处理中",
        "completed" => "已完成",
        "cancelled" => "已取消",
        _ => "未知",
    }
}

fn trigger_label(trigger: &str) -> &'static str {
    match trigger {
        "manual" => "人工创建",
        "runtime" => "运行小时触发",
        "calendar" => "日历到期触发",
        "both" => "运行小时与日历双触发",
        _ => "其他",
    }
}

fn priority_label(priority: &str) -> &'static str {
    match priority {
        "low" => "低",
        "normal" => "普通",
        "high" => "高",
        "urgent" => "紧急",
        _ => "普通",
    }
}

fn validate_priority(raw: Option<&str>) -> Result<String, ApiError> {
    let value = raw.unwrap_or("normal").trim().to_ascii_lowercase();
    if !ORDER_PRIORITIES.contains(&value.as_str()) {
        return Err(invalid(
            "priority",
            "UNSUPPORTED",
            format!("priority must be one of {}", ORDER_PRIORITIES.join(", ")),
        ));
    }
    Ok(value)
}

fn validate_assignee(raw: Option<&str>) -> Result<String, ApiError> {
    let value = raw.unwrap_or("").trim();
    if value.chars().count() > 60 || value.chars().any(char::is_control) {
        return Err(invalid(
            "assignee",
            "INVALID",
            "assignee must be at most 60 characters without control characters",
        ));
    }
    Ok(value.to_owned())
}

fn validate_planned_hours(raw: Option<f64>) -> Result<f64, ApiError> {
    let value = raw.unwrap_or(24.0);
    if !value.is_finite() || !(1.0..=8760.0).contains(&value) {
        return Err(invalid(
            "planned_hours",
            "OUT_OF_RANGE",
            "planned_hours must be finite and within 1..=8760",
        ));
    }
    Ok(round3(value))
}

fn calendar_due_at(asset: &AssetRecord) -> Option<i64> {
    if asset.calendar_due_days > 0.0 && asset.last_service_at > 0 {
        Some(asset.last_service_at + (asset.calendar_due_days * 86_400.0).round() as i64)
    } else {
        None
    }
}

/// Returns (runtime_due, calendar_due, due_reason, calendar_due_at).
fn maintenance_due_flags(asset: &AssetRecord, now: i64) -> (bool, bool, &'static str, Option<i64>) {
    let hours_since_service = (asset.runtime_hours - asset.last_service_runtime_hours).max(0.0);
    let runtime_due =
        asset.maintenance_due_hours > 0.0 && hours_since_service >= asset.maintenance_due_hours;
    let due_at = calendar_due_at(asset);
    let calendar_due = due_at.map(|at| now >= at).unwrap_or(false);
    let reason = match (runtime_due, calendar_due) {
        (true, true) => "both",
        (true, false) => "runtime",
        (false, true) => "calendar",
        (false, false) => "",
    };
    (runtime_due, calendar_due, reason, due_at)
}

fn apply_runtime_wear(asset: &mut AssetRecord, hours: f64) {
    if asset.status == "running" && asset.design_life_hours > 0.0 && hours > 0.0 {
        let wear = hours / asset.design_life_hours * 100.0;
        asset.health_pct = round3((asset.health_pct - wear).clamp(0.0, 100.0));
    }
}

fn health_state(health_pct: f64) -> &'static str {
    if health_pct >= 80.0 {
        "good"
    } else if health_pct >= 50.0 {
        "watch"
    } else if health_pct > 0.0 {
        "poor"
    } else {
        "critical"
    }
}

fn fault_label(code: Option<&str>) -> Option<String> {
    code.map(|code| {
        FAULT_CODES
            .iter()
            .find(|(known, _, _)| *known == code)
            .map(|(_, label, _)| (*label).to_owned())
            .unwrap_or_else(|| code.to_owned())
    })
}

fn round3(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}

fn invalid(field: &str, code: &str, detail: impl Into<String>) -> ApiError {
    ApiError::invalid_request(vec![FieldError {
        field: field.to_owned(),
        code: code.to_owned(),
        detail: detail.into(),
    }])
}

fn conflict(code: &'static str, detail: impl Into<String>) -> ApiError {
    ApiError::new(StatusCode::CONFLICT, code, "Conflict", detail.into())
}

fn not_found(code: &'static str, detail: impl Into<String>) -> ApiError {
    ApiError::not_found_with_code(code, detail)
}

fn valid_text(value: &str, max_chars: usize) -> bool {
    value.chars().count() <= max_chars && !value.chars().any(char::is_control)
}

fn validate_reason(value: &str) -> Result<String, ApiError> {
    let value = value.trim();
    if !valid_text(value, 200) {
        return Err(invalid(
            "reason",
            "INVALID",
            "reason must be at most 200 characters without control characters",
        ));
    }
    Ok(value.to_owned())
}

fn validate_notes(value: &str) -> Result<String, ApiError> {
    let value = value.trim();
    if !valid_text(value, 500) {
        return Err(invalid(
            "notes",
            "INVALID",
            "notes must be at most 500 characters without control characters",
        ));
    }
    Ok(value.to_owned())
}

fn allowed_actions(asset: &AssetRecord, has_open_order: bool) -> Vec<&'static str> {
    match asset.status.as_str() {
        "running" => vec![
            "report_fault",
            "start_maintenance",
            "trip_esd",
            "set_standby",
        ],
        "standby" => vec![
            "report_fault",
            "start_maintenance",
            "trip_esd",
            "start_running",
        ],
        "fault" => {
            if has_open_order {
                vec!["start_maintenance", "trip_esd"]
            } else {
                vec!["reset_fault", "start_maintenance", "trip_esd"]
            }
        }
        "maintenance" => vec!["complete_maintenance", "trip_esd"],
        "esd_tripped" => vec!["reset_esd"],
        _ => vec![],
    }
}

fn restore_pre_esd_status(asset: &mut AssetRecord) -> String {
    let prior = asset.pre_esd_status.trim().to_ascii_lowercase();
    let target = match prior.as_str() {
        "running" | "standby" | "maintenance" | "fault" => prior.clone(),
        _ => {
            if asset.fault_latched {
                "fault".to_owned()
            } else {
                "running".to_owned()
            }
        }
    };
    let resume_failover = asset.pre_esd_failover_active && target == "running";
    asset.pre_esd_status.clear();
    asset.pre_esd_failover_active = false;
    asset.failover_active = resume_failover;
    asset.status = target.clone();
    target
}

/// Operational availability and reliability metrics derived from the immutable
/// asset event timeline: availability % since registration, open/current downtime,
/// completed repair durations (MTTR) and mean time between recorded faults (MTBF).
pub fn reliability_metrics(store: &Store, asset: &AssetRecord, now: i64) -> Value {
    let events = store
        .list_asset_events_ascending(&asset.id)
        .unwrap_or_default();
    let start = asset.created_at.min(now);
    let mut blocked = false;
    let mut last_at = start;
    let mut blocked_seconds = 0.0_f64;
    let mut downtime_start: Option<i64> = None;
    let mut completed_downtimes: Vec<f64> = Vec::new();
    let mut fault_count = 0_i64;
    let mut maintenance_count = 0_i64;
    let mut last_fault_at: Option<i64> = None;
    for event in &events {
        let at = event.at.clamp(start, now);
        if blocked {
            blocked_seconds += (at - last_at).max(0) as f64;
        }
        let next_blocked = event
            .to_status
            .as_deref()
            .map(|status| BLOCKING_STATUSES.contains(&status))
            .unwrap_or(blocked);
        if next_blocked && !blocked {
            downtime_start = Some(at);
        }
        if !next_blocked && blocked {
            if let Some(started) = downtime_start.take() {
                completed_downtimes.push((at - started).max(0) as f64);
            }
        }
        blocked = next_blocked;
        last_at = at;
        if event.kind == "fault" {
            fault_count += 1;
            last_fault_at = Some(event.at);
        }
        if event.kind == "maintenance_started" {
            maintenance_count += 1;
        }
    }
    if blocked {
        blocked_seconds += (now - last_at).max(0) as f64;
    }
    let span = (now - start).max(0) as f64;
    let availability_pct = if span > 0.0 {
        (((span - blocked_seconds).max(0.0) / span) * 100.0).clamp(0.0, 100.0)
    } else if blocked {
        0.0
    } else {
        100.0
    };
    let uptime_seconds = (span - blocked_seconds).max(0.0);
    let mttr_hours = if completed_downtimes.is_empty() {
        None
    } else {
        Some(round3(
            completed_downtimes.iter().sum::<f64>() / completed_downtimes.len() as f64 / 3600.0,
        ))
    };
    let mtbf_hours = if fault_count > 0 {
        Some(round3(uptime_seconds / fault_count as f64 / 3600.0))
    } else {
        None
    };
    let current_downtime_seconds = if blocked {
        (now - last_at).max(0) as f64
    } else {
        0.0
    };
    json!({
        "availability_pct": round3(availability_pct),
        "blocked_seconds": round3(blocked_seconds),
        "current_downtime_seconds": round3(current_downtime_seconds),
        "fault_count": fault_count,
        "maintenance_count": maintenance_count,
        "completed_repairs": completed_downtimes.len(),
        "mttr_hours": mttr_hours,
        "mtbf_hours": mtbf_hours,
        "last_fault_at": last_fault_at,
        "window_start": asset.created_at,
        "window_end": now,
    })
}

pub fn asset_view(store: &Store, asset: &AssetRecord) -> Value {
    let open_orders = store.open_asset_orders(&asset.id).unwrap_or_default();
    let now = now_unix();
    let hours_since_service = (asset.runtime_hours - asset.last_service_runtime_hours).max(0.0);
    let (runtime_due_raw, calendar_due_raw, due_reason, calendar_due_at_value) =
        maintenance_due_flags(asset, now);
    let maintenance_due = asset.status != "maintenance" && (runtime_due_raw || calendar_due_raw);
    let runtime_remaining_hours = if asset.maintenance_due_hours > 0.0 {
        Some(round3(
            (asset.maintenance_due_hours - hours_since_service).max(0.0),
        ))
    } else {
        None
    };
    let calendar_due_in_days =
        calendar_due_at_value.map(|at| round3(((at - now).max(0)) as f64 / 86_400.0));
    let blocked = BLOCKING_STATUSES.contains(&asset.status.as_str());
    let backup_name = if asset.backup_for.is_empty() {
        None
    } else {
        store
            .get_asset(&asset.backup_for)
            .ok()
            .flatten()
            .map(|primary| primary.name)
    };
    let reliability = reliability_metrics(store, asset, now_unix());
    json!({
        "id": asset.id,
        "name": asset.name,
        "kind": asset.kind,
        "kind_label": kind_label(&asset.kind),
        "point_id": asset.point_id,
        "control": asset.control,
        "status": asset.status,
        "status_label": status_label(&asset.status),
        "blocked": blocked,
        "health_pct": round3(asset.health_pct),
        "runtime_hours": round3(asset.runtime_hours),
        "maintenance_due_hours": round3(asset.maintenance_due_hours),
        "last_service_runtime_hours": round3(asset.last_service_runtime_hours),
        "hours_since_service": round3(hours_since_service),
        "maintenance_due": maintenance_due,
        "maintenance_due_reason": due_reason,
        "runtime_due": runtime_due_raw,
        "calendar_due": calendar_due_raw,
        "runtime_remaining_hours": runtime_remaining_hours,
        "calendar_due_days": round3(asset.calendar_due_days),
        "calendar_due_at": calendar_due_at_value,
        "calendar_due_in_days": calendar_due_in_days,
        "last_service_at": asset.last_service_at,
        "design_life_hours": round3(asset.design_life_hours),
        "health_state": health_state(asset.health_pct),
        "pre_esd_status": asset.pre_esd_status,
        "fault_code": asset.fault_code,
        "fault_label": fault_label(asset.fault_code.as_deref()),
        "fault_latched": asset.fault_latched,
        "critical": asset.critical,
        "backup_for": asset.backup_for,
        "backup_name": backup_name,
        "failover_active": asset.failover_active,
        "reliability": reliability,
        "open_orders": open_orders.iter().map(order_view).collect::<Vec<_>>(),
        "open_order_count": open_orders.len(),
        "actions_allowed": allowed_actions(asset, !open_orders.is_empty()),
        "created_at": asset.created_at,
        "updated_at": asset.updated_at,
    })
}

pub fn order_view(order: &MaintenanceOrderRecord) -> Value {
    let now = now_unix();
    let active = order.status == "open" || order.status == "in_progress";
    let due_at = if order.planned_hours > 0.0 {
        Some(order.created_at + (order.planned_hours * 3600.0).round() as i64)
    } else {
        None
    };
    let overdue = active && due_at.map(|at| now > at).unwrap_or(false);
    json!({
        "id": order.id,
        "asset_id": order.asset_id,
        "title": order.title,
        "status": order.status,
        "status_label": order_status_label(&order.status),
        "trigger": order.trigger_kind,
        "trigger_label": trigger_label(&order.trigger_kind),
        "due_runtime_hours": order.due_runtime_hours,
        "notes": order.notes,
        "created_by": order.created_by,
        "completed_by": order.completed_by,
        "priority": order.priority,
        "priority_label": priority_label(&order.priority),
        "assignee": order.assignee,
        "planned_hours": round3(order.planned_hours),
        "due_at": due_at,
        "overdue": overdue,
        "started_at": order.started_at,
        "completed_at": order.completed_at,
        "cancelled_at": order.cancelled_at,
        "cancel_reason": order.cancel_reason,
        "created_at": order.created_at,
        "updated_at": order.updated_at,
    })
}

fn event_view(event: &AssetEventRecord) -> Value {
    json!({
        "id": event.id,
        "asset_id": event.asset_id,
        "at": event.at,
        "kind": event.kind,
        "from_status": event.from_status,
        "to_status": event.to_status,
        "detail": event.detail,
        "actor": event.actor,
    })
}

fn asset_or_404(store: &Store, id: &str) -> Result<AssetRecord, ApiError> {
    store
        .get_asset(id)
        .map_err(to_api_error)?
        .ok_or_else(|| not_found("ASSET_NOT_FOUND", format!("asset {id} does not exist")))
}

pub fn list_assets_payload(store: &Store) -> Result<Value, ApiError> {
    let assets = store.list_assets().map_err(to_api_error)?;
    let orders = store
        .list_asset_orders(None, None, 100)
        .map_err(to_api_error)?;
    let parts = store.list_spare_parts().map_err(to_api_error)?;
    let open_orders = orders
        .iter()
        .filter(|order| order.status == "open" || order.status == "in_progress")
        .count();
    let views = assets
        .iter()
        .map(|asset| asset_view(store, asset))
        .collect::<Vec<_>>();
    let count = |status: &str| assets.iter().filter(|asset| asset.status == status).count();
    let blocked = assets
        .iter()
        .filter(|asset| BLOCKING_STATUSES.contains(&asset.status.as_str()))
        .count();
    let maintenance_due = views
        .iter()
        .filter(|view| view["maintenance_due"] == json!(true))
        .count();
    let standby_backups = assets
        .iter()
        .filter(|asset| !asset.backup_for.is_empty())
        .count();
    let failover_active = assets.iter().filter(|asset| asset.failover_active).count();
    let availability_avg_pct = if views.is_empty() {
        100.0
    } else {
        round3(
            views
                .iter()
                .map(|view| {
                    view["reliability"]["availability_pct"]
                        .as_f64()
                        .unwrap_or(100.0)
                })
                .sum::<f64>()
                / views.len() as f64,
        )
    };
    let low_stock = parts
        .iter()
        .filter(|part| part.on_hand <= part.min_quantity)
        .count();
    let now = now_unix();
    let overdue_orders = orders
        .iter()
        .filter(|order| {
            let active = order.status == "open" || order.status == "in_progress";
            active
                && order.planned_hours > 0.0
                && now > order.created_at + (order.planned_hours * 3600.0).round() as i64
        })
        .count();
    let in_progress_orders = orders
        .iter()
        .filter(|order| order.status == "in_progress")
        .count();
    Ok(json!({
        "items": views,
        "summary": {
            "total": assets.len(),
            "running": count("running"),
            "standby": count("standby"),
            "fault": count("fault"),
            "maintenance": count("maintenance"),
            "esd_tripped": count("esd_tripped"),
            "blocked": blocked,
            "maintenance_due": maintenance_due,
            "open_orders": open_orders,
            "in_progress_orders": in_progress_orders,
            "overdue_orders": overdue_orders,
            "standby_backups": standby_backups,
            "failover_active": failover_active,
            "availability_avg_pct": availability_avg_pct,
            "spare_parts_total": parts.len(),
            "spare_low_stock": low_stock,
        },
        "field_integration": {
            "blocking_statuses": BLOCKING_STATUSES,
            "note": "故障/检修/ESD 锁存会阻断关联现场点位的自动写与人工确认写入；同点位若存在健康 running 备机可自动接管并解除阻断，ESD 始终阻断；运行中的联动资产在自动写成功后累计运行小时并按设计寿命磨损健康度；达到保养小时或日历天数会生成预防性维护工单；维修工单完成时可扣减备件库存；ESD 复归会恢复触发前状态",
        },
    }))
}

pub fn asset_detail_payload(store: &Store, id: &str) -> Result<Value, ApiError> {
    let asset = asset_or_404(store, id)?;
    let orders = store
        .list_asset_orders(Some(id), None, 50)
        .map_err(to_api_error)?;
    let events = store.list_asset_events(id, 50).map_err(to_api_error)?;
    let backup_assets = store
        .list_assets()
        .map_err(to_api_error)?
        .into_iter()
        .filter(|candidate| candidate.backup_for == id)
        .collect::<Vec<_>>();
    let orders = orders
        .iter()
        .map(|order| {
            let mut view = order_view(order);
            view["asset_status"] = json!(asset.status);
            view["cancel_allowed"] = json!(order.status == "open" && asset.status != "maintenance");
            view
        })
        .collect::<Vec<_>>();
    Ok(json!({
        "asset": asset_view(store, &asset),
        "orders": orders,
        "events": events.iter().map(event_view).collect::<Vec<_>>(),
        "backup_assets": backup_assets.iter().map(|item| asset_view(store, item)).collect::<Vec<_>>(),
    }))
}

pub fn spare_part_view(store: &Store, part: &SparePartRecord) -> Value {
    let asset_name = if part.asset_id.is_empty() {
        None
    } else {
        store
            .get_asset(&part.asset_id)
            .ok()
            .flatten()
            .map(|asset| asset.name)
    };
    let low_stock = part.on_hand <= part.min_quantity;
    json!({
        "id": part.id,
        "name": part.name,
        "sku": part.sku,
        "unit": part.unit,
        "on_hand": round3(part.on_hand),
        "min_quantity": round3(part.min_quantity),
        "shortage": round3((part.min_quantity - part.on_hand).max(0.0)),
        "low_stock": low_stock,
        "location": part.location,
        "asset_id": part.asset_id,
        "asset_name": asset_name,
        "created_at": part.created_at,
        "updated_at": part.updated_at,
    })
}

pub fn spare_movement_view(movement: &SpareMovementRecord) -> Value {
    json!({
        "id": movement.id,
        "part_id": movement.part_id,
        "at": movement.at,
        "delta": round3(movement.delta),
        "balance_after": round3(movement.balance_after),
        "reason": movement.reason,
        "order_id": movement.order_id,
        "actor": movement.actor,
    })
}

pub fn list_spare_parts_payload(store: &Store) -> Result<Value, ApiError> {
    let parts = store.list_spare_parts().map_err(to_api_error)?;
    let items = parts
        .iter()
        .map(|part| spare_part_view(store, part))
        .collect::<Vec<_>>();
    let low_stock = parts
        .iter()
        .filter(|part| part.on_hand <= part.min_quantity)
        .count();
    let on_hand_total = round3(parts.iter().map(|part| part.on_hand).sum::<f64>());
    Ok(json!({
        "items": items,
        "count": items.len(),
        "summary": {
            "total": parts.len(),
            "low_stock": low_stock,
            "on_hand_total": on_hand_total,
            "note": "低库存阈值：现有库存 <= 最低库存；维修工单完成时可在 parts 中填写领用备件并原子扣减库存",
        },
    }))
}

pub fn spare_part_detail_payload(store: &Store, id: &str) -> Result<Value, ApiError> {
    let part = store
        .get_spare_part(id)
        .map_err(to_api_error)?
        .ok_or_else(|| {
            not_found(
                "SPARE_PART_NOT_FOUND",
                format!("spare part {id} does not exist"),
            )
        })?;
    let movements = store.list_spare_movements(id, 30).map_err(to_api_error)?;
    Ok(json!({
        "part": spare_part_view(store, &part),
        "movements": movements.iter().map(spare_movement_view).collect::<Vec<_>>(),
    }))
}

pub fn register_spare_part(
    store: &Store,
    request: RegisterSparePartRequest,
    actor: &str,
) -> Result<Value, ApiError> {
    let name = request.name.trim();
    if name.is_empty() || !valid_text(name, 80) {
        return Err(invalid(
            "name",
            "INVALID",
            "name must be 1..=80 characters without control characters",
        ));
    }
    let sku = request.sku.trim();
    if !valid_text(sku, 64) {
        return Err(invalid(
            "sku",
            "INVALID",
            "sku must be at most 64 characters without control characters",
        ));
    }
    let unit = request
        .unit
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("件");
    if !valid_text(unit, 16) {
        return Err(invalid(
            "unit",
            "INVALID",
            "unit must be at most 16 characters without control characters",
        ));
    }
    if !request.on_hand.is_finite() || !(0.0..=1_000_000.0).contains(&request.on_hand) {
        return Err(invalid(
            "on_hand",
            "OUT_OF_RANGE",
            "on_hand must be finite and within 0..=1000000",
        ));
    }
    if !request.min_quantity.is_finite() || !(0.0..=1_000_000.0).contains(&request.min_quantity) {
        return Err(invalid(
            "min_quantity",
            "OUT_OF_RANGE",
            "min_quantity must be finite and within 0..=1000000",
        ));
    }
    let location = request.location.trim();
    if !valid_text(location, 80) {
        return Err(invalid(
            "location",
            "INVALID",
            "location must be at most 80 characters without control characters",
        ));
    }
    let asset_id = request
        .asset_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("")
        .to_owned();
    if !asset_id.is_empty() {
        asset_or_404(store, &asset_id)?;
    }
    let id = match request
        .id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(id) => {
            let valid = id.len() <= 64
                && id
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_');
            if !valid {
                return Err(invalid(
                    "id",
                    "INVALID",
                    "id must be 1..=64 ASCII letters/digits/-/_",
                ));
            }
            id.to_owned()
        }
        None => format!("sp-{}", &uuid::Uuid::new_v4().simple().to_string()[..12]),
    };
    let now = now_unix();
    let record = SparePartRecord {
        id: id.clone(),
        name: name.to_owned(),
        sku: sku.to_owned(),
        unit: unit.to_owned(),
        on_hand: 0.0,
        min_quantity: request.min_quantity,
        location: location.to_owned(),
        asset_id: asset_id.clone(),
        created_at: now,
        updated_at: now,
    };
    let inserted = store.insert_spare_part(&record).map_err(to_api_error)?;
    if !inserted {
        return Err(conflict(
            "SPARE_PART_EXISTS",
            format!("spare part {id} already exists"),
        ));
    }
    let mut movement: Option<SpareMovementRecord> = None;
    if request.on_hand > 0.0 {
        let (_, moved) = store
            .adjust_spare_part(&id, request.on_hand, "初始入库", None, actor, now)
            .map_err(to_api_error)?;
        movement = Some(moved);
    }
    let part = store
        .get_spare_part(&id)
        .map_err(to_api_error)?
        .ok_or_else(|| ApiError::internal("SPARE_PART_MISSING", "spare part disappeared"))?;
    let audit = store
        .append_audit(
            "spare.registered",
            actor,
            &format!("spare:{id}"),
            None,
            Some(part.on_hand),
            &format!(
                "name={} sku={} unit={} min={} location={} asset={}",
                part.name,
                part.sku,
                part.unit,
                part.min_quantity,
                part.location,
                if part.asset_id.is_empty() {
                    "-"
                } else {
                    &part.asset_id
                }
            ),
        )
        .map_err(to_api_error)?;
    Ok(json!({
        "part": spare_part_view(store, &part),
        "initial_movement": movement.as_ref().map(spare_movement_view),
        "audit_seq": audit.seq,
        "audit_action": audit.action,
    }))
}

pub fn adjust_spare_part(
    store: &Store,
    id: &str,
    request: AdjustSparePartRequest,
    actor: &str,
) -> Result<Value, ApiError> {
    if !request.delta.is_finite() || request.delta == 0.0 || request.delta.abs() > 1_000_000.0 {
        return Err(invalid(
            "delta",
            "OUT_OF_RANGE",
            "delta must be finite, non-zero and within -1000000..=1000000",
        ));
    }
    let reason = validate_reason(&request.reason)?;
    let order_id = request
        .order_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    if let Some(order_id) = order_id {
        let order = store
            .get_maintenance_order(order_id)
            .map_err(to_api_error)?
            .ok_or_else(|| {
                not_found(
                    "MAINTENANCE_ORDER_NOT_FOUND",
                    format!("maintenance order {order_id} does not exist"),
                )
            })?;
        if order.status != "open" && order.status != "in_progress" {
            return Err(conflict(
                "MAINTENANCE_ORDER_TERMINAL",
                format!("maintenance order {order_id} is already {}", order.status),
            ));
        }
    }
    let before = store
        .get_spare_part(id)
        .map_err(to_api_error)?
        .ok_or_else(|| {
            not_found(
                "SPARE_PART_NOT_FOUND",
                format!("spare part {id} does not exist"),
            )
        })?;
    let now = now_unix();
    let (part, movement) = store
        .adjust_spare_part(id, request.delta, &reason, order_id, actor, now)
        .map_err(to_api_error)?;
    let action = if request.delta > 0.0 {
        "spare.received"
    } else {
        "spare.issued"
    };
    let audit = store
        .append_audit(
            action,
            actor,
            &format!("spare:{id}"),
            Some(before.on_hand),
            Some(part.on_hand),
            &format!(
                "delta={:+.3}; balance={:.3}; reason={}{}",
                request.delta,
                part.on_hand,
                reason,
                order_id
                    .map(|value| format!("; order_id={value}"))
                    .unwrap_or_default()
            ),
        )
        .map_err(to_api_error)?;
    Ok(json!({
        "part": spare_part_view(store, &part),
        "movement": spare_movement_view(&movement),
        "low_stock": part.on_hand <= part.min_quantity,
        "audit_seq": audit.seq,
        "audit_action": audit.action,
    }))
}

pub fn register_asset(
    store: &Store,
    request: RegisterAssetRequest,
    actor: &str,
    known_points: &[String],
) -> Result<Value, ApiError> {
    let name = request.name.trim();
    if name.is_empty() || !valid_text(name, 80) {
        return Err(invalid(
            "name",
            "INVALID",
            "name must be 1..=80 characters without control characters",
        ));
    }
    let kind = request.kind.trim().to_ascii_lowercase();
    if !ASSET_KINDS.contains(&kind.as_str()) {
        return Err(invalid(
            "kind",
            "UNSUPPORTED",
            format!("kind must be one of {}", ASSET_KINDS.join(", ")),
        ));
    }
    let assets = store.list_assets().map_err(to_api_error)?;
    let backup_for = request
        .backup_for
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned);
    let primary = match backup_for.as_deref() {
        Some(primary_id) => {
            let primary = assets
                .iter()
                .find(|asset| asset.id == primary_id)
                .cloned()
                .ok_or_else(|| {
                    invalid(
                        "backup_for",
                        "UNKNOWN_ASSET",
                        format!("backup_for asset {primary_id} does not exist"),
                    )
                })?;
            if !primary.backup_for.is_empty() {
                return Err(invalid(
                    "backup_for",
                    "UNSUPPORTED",
                    "a backup asset cannot itself declare backup_for",
                ));
            }
            if let Some(id) = request
                .id
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
            {
                if id == primary.id {
                    return Err(invalid(
                        "backup_for",
                        "SELF_REFERENCE",
                        "an asset cannot be its own backup",
                    ));
                }
            }
            if assets.iter().any(|asset| asset.backup_for == primary.id) {
                return Err(conflict(
                    "ASSET_BACKUP_EXISTS",
                    format!("asset {} already has a registered backup", primary.id),
                ));
            }
            if primary.kind != kind {
                return Err(invalid(
                    "kind",
                    "KIND_MISMATCH",
                    format!(
                        "backup asset kind must match primary asset kind {}",
                        primary.kind
                    ),
                ));
            }
            Some(primary)
        }
        None => None,
    };
    let control = request
        .control
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .or_else(|| {
            primary
                .as_ref()
                .map(|asset| asset.control.clone())
                .filter(|value| !value.is_empty())
        });
    let mut point_id = request
        .point_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .or_else(|| {
            primary
                .as_ref()
                .map(|asset| asset.point_id.clone())
                .filter(|value| !value.is_empty())
        });
    if let Some(control) = control.as_deref() {
        let mapping = FIELD_MAPPINGS
            .iter()
            .find(|mapping| mapping.control == control)
            .ok_or_else(|| {
                invalid(
                    "control",
                    "UNSUPPORTED",
                    format!(
                        "control must be one of {}",
                        FIELD_MAPPINGS
                            .iter()
                            .map(|mapping| mapping.control)
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                )
            })?;
        if let Some(given) = point_id.as_deref() {
            if given != mapping.point_id {
                return Err(invalid(
                    "point_id",
                    "MISMATCH",
                    format!(
                        "point_id {given} does not match field mapping for {} ({})",
                        control, mapping.point_id
                    ),
                ));
            }
        } else {
            point_id = Some(mapping.point_id.to_owned());
        }
    }
    if point_id.as_deref().is_some_and(|value| value.len() > 80) {
        return Err(invalid("point_id", "INVALID", "point_id is too long"));
    }
    if let Some(point_id) = point_id.as_deref() {
        if !known_points.iter().any(|known| known == point_id) {
            return Err(invalid(
                "point_id",
                "UNKNOWN_POINT",
                format!("point_id {point_id} is not present in the current industrial gateway"),
            ));
        }
    }
    if let Some(primary) = primary.as_ref() {
        if control.as_deref().unwrap_or("") != primary.control
            || point_id.as_deref().unwrap_or("") != primary.point_id
        {
            return Err(invalid(
                "backup_for",
                "MISMATCH",
                "backup asset must map the same point_id and control as its primary asset",
            ));
        }
    }
    let due_hours = request.maintenance_due_hours.unwrap_or(500.0);
    if !due_hours.is_finite() || !(1.0..=100_000.0).contains(&due_hours) {
        return Err(invalid(
            "maintenance_due_hours",
            "OUT_OF_RANGE",
            "maintenance_due_hours must be finite and within 1..=100000",
        ));
    }
    let design_life_hours = request.design_life_hours.unwrap_or(40_000.0);
    if !design_life_hours.is_finite() || !(100.0..=1_000_000.0).contains(&design_life_hours) {
        return Err(invalid(
            "design_life_hours",
            "OUT_OF_RANGE",
            "design_life_hours must be finite and within 100..=1000000",
        ));
    }
    let calendar_due_days = request.calendar_due_days.unwrap_or(90.0);
    if !calendar_due_days.is_finite() || !(0.0..=3650.0).contains(&calendar_due_days) {
        return Err(invalid(
            "calendar_due_days",
            "OUT_OF_RANGE",
            "calendar_due_days must be finite and within 0..=3650 (0 disables the calendar trigger)",
        ));
    }
    let id = match request
        .id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(id) => {
            let valid = id.len() <= 64
                && id
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_');
            if !valid {
                return Err(invalid(
                    "id",
                    "INVALID",
                    "id must be 1..=64 ASCII letters/digits/-/_",
                ));
            }
            id.to_owned()
        }
        None => format!("asset-{}", &uuid::Uuid::new_v4().simple().to_string()[..12]),
    };
    let now = now_unix();
    let is_backup = primary.is_some();
    let record = AssetRecord {
        id: id.clone(),
        name: name.to_owned(),
        kind,
        point_id: point_id.unwrap_or_default(),
        control: control.unwrap_or_default(),
        status: if is_backup { "standby" } else { "running" }.to_owned(),
        health_pct: 100.0,
        runtime_hours: 0.0,
        fault_code: None,
        fault_latched: false,
        maintenance_due_hours: due_hours,
        last_service_runtime_hours: 0.0,
        critical: request.critical.unwrap_or(true),
        backup_for: backup_for.clone().unwrap_or_default(),
        failover_active: false,
        design_life_hours,
        calendar_due_days,
        last_service_at: now,
        pre_esd_status: String::new(),
        pre_esd_failover_active: false,
        created_at: now,
        updated_at: now,
    };
    let inserted = store.insert_asset(&record).map_err(to_api_error)?;
    if !inserted {
        return Err(conflict(
            "ASSET_EXISTS",
            format!("asset {id} already exists"),
        ));
    }
    store
        .append_asset_event(
            &id,
            now,
            if is_backup {
                "registered_backup"
            } else {
                "registered"
            },
            None,
            Some(&record.status),
            &format!(
                "kind={} point_id={} control={} due_hours={}{}",
                record.kind,
                if record.point_id.is_empty() {
                    "-"
                } else {
                    &record.point_id
                },
                if record.control.is_empty() {
                    "-"
                } else {
                    &record.control
                },
                due_hours,
                if record.backup_for.is_empty() {
                    String::new()
                } else {
                    format!(" backup_for={}", record.backup_for)
                }
            ),
            actor,
        )
        .map_err(to_api_error)?;
    let audit = store
        .append_audit(
            if is_backup {
                "asset.backup_registered"
            } else {
                "asset.registered"
            },
            actor,
            &format!("asset:{id}"),
            None,
            None,
            &format!(
                "name={} kind={} point_id={} control={}{}",
                name,
                record.kind,
                if record.point_id.is_empty() {
                    "-"
                } else {
                    &record.point_id
                },
                if record.control.is_empty() {
                    "-"
                } else {
                    &record.control
                },
                if record.backup_for.is_empty() {
                    String::new()
                } else {
                    format!(" backup_for={}", record.backup_for)
                }
            ),
        )
        .map_err(to_api_error)?;
    Ok(json!({
        "asset": asset_view(store, &record),
        "is_backup": is_backup,
        "audit_seq": audit.seq,
        "audit_action": audit.action,
    }))
}

#[allow(clippy::too_many_arguments)]
fn create_order_record(
    store: &Store,
    asset: &AssetRecord,
    title: &str,
    notes: &str,
    trigger_kind: &str,
    due_runtime_hours: Option<f64>,
    actor: &str,
    now: i64,
) -> Result<MaintenanceOrderRecord, ApiError> {
    create_order_record_full(
        store,
        asset,
        title,
        notes,
        trigger_kind,
        due_runtime_hours,
        "normal",
        "",
        24.0,
        actor,
        now,
    )
}

#[allow(clippy::too_many_arguments)]
fn create_order_record_full(
    store: &Store,
    asset: &AssetRecord,
    title: &str,
    notes: &str,
    trigger_kind: &str,
    due_runtime_hours: Option<f64>,
    priority: &str,
    assignee: &str,
    planned_hours: f64,
    actor: &str,
    now: i64,
) -> Result<MaintenanceOrderRecord, ApiError> {
    let order = MaintenanceOrderRecord {
        id: format!("mo-{}", uuid::Uuid::new_v4().simple()),
        asset_id: asset.id.clone(),
        title: title.to_owned(),
        status: "open".to_owned(),
        trigger_kind: trigger_kind.to_owned(),
        due_runtime_hours,
        notes: notes.to_owned(),
        created_by: actor.to_owned(),
        completed_by: None,
        priority: priority.to_owned(),
        assignee: assignee.to_owned(),
        planned_hours,
        started_at: None,
        completed_at: None,
        cancelled_at: None,
        cancel_reason: String::new(),
        created_at: now,
        updated_at: now,
    };
    store
        .insert_maintenance_order(&order)
        .map_err(to_api_error)?;
    store
        .append_asset_event(
            &asset.id,
            now,
            "order_created",
            Some(&asset.status),
            Some(&asset.status),
            &format!(
                "order_id={} trigger={} priority={} planned_hours={:.1} title={}",
                order.id, trigger_kind, priority, planned_hours, title
            ),
            actor,
        )
        .map_err(to_api_error)?;
    Ok(order)
}

fn maybe_create_due_order(
    store: &Store,
    asset: &AssetRecord,
    actor: &str,
    now: i64,
) -> Result<Option<MaintenanceOrderRecord>, ApiError> {
    let (runtime_due, calendar_due, due_reason, calendar_due_at_value) =
        maintenance_due_flags(asset, now);
    if !runtime_due && !calendar_due {
        return Ok(None);
    }
    let open = store.open_asset_orders(&asset.id).map_err(to_api_error)?;
    if !open.is_empty() {
        return Ok(None);
    }
    let hours_since_service = (asset.runtime_hours - asset.last_service_runtime_hours).max(0.0);
    let due_at = asset.last_service_runtime_hours + asset.maintenance_due_hours;
    let title = match due_reason {
        "both" => "运行小时与日历到期预防性维护",
        "calendar" => "日历到期预防性维护",
        _ => "运行小时到期预防性维护",
    };
    let days_since_service = ((now - asset.last_service_at).max(0)) as f64 / 86_400.0;
    let notes = format!(
        "trigger={due_reason}; runtime={:.1}h since_service={:.1}h due={:.1}h; calendar_since_service={:.1}d due_days={:.1}; next_service_due_at={}",
        asset.runtime_hours,
        hours_since_service,
        due_at,
        days_since_service,
        asset.calendar_due_days,
        calendar_due_at_value
            .map(|value| value.to_string())
            .unwrap_or_else(|| "-".to_owned())
    );
    let order = create_order_record(
        store,
        asset,
        title,
        &notes,
        due_reason,
        runtime_due.then_some(round3(due_at)),
        actor,
        now,
    )?;
    store
        .append_audit(
            "asset.maintenance_due",
            actor,
            &format!("asset:{}", asset.id),
            Some(asset.runtime_hours),
            Some(round3(due_at)),
            &format!("order_id={} {notes}", order.id),
        )
        .map_err(to_api_error)?;
    Ok(Some(order))
}

fn activate_standby_backup(
    store: &Store,
    primary: &AssetRecord,
    actor: &str,
    now: i64,
) -> Result<Vec<Value>, ApiError> {
    let assets = store.list_assets().map_err(to_api_error)?;
    if assets
        .iter()
        .any(|asset| asset.backup_for == primary.id && asset.status == "running")
    {
        return Ok(Vec::new());
    }
    let mut candidates: Vec<&AssetRecord> = assets
        .iter()
        .filter(|asset| {
            asset.backup_for == primary.id
                && asset.status == "standby"
                && !asset.fault_latched
                && asset.health_pct >= 50.0
        })
        .collect();
    candidates.sort_by(|left, right| {
        right
            .health_pct
            .partial_cmp(&left.health_pct)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| left.id.cmp(&right.id))
    });
    let Some(backup) = candidates.first().copied() else {
        return Ok(Vec::new());
    };
    let mut next = backup.clone();
    next.status = "running".to_owned();
    next.failover_active = true;
    next.updated_at = now;
    store.update_asset(&next).map_err(to_api_error)?;
    let detail = format!(
        "backup_for={}; trigger=primary:{}; auto failover activated",
        primary.id, primary.status
    );
    store
        .append_asset_event(
            &next.id,
            now,
            "failover_activated",
            Some("standby"),
            Some("running"),
            &detail,
            actor,
        )
        .map_err(to_api_error)?;
    store
        .append_audit(
            "asset.failover_activated",
            actor,
            &format!("asset:{}", next.id),
            Some(backup.health_pct),
            Some(next.health_pct),
            &detail,
        )
        .map_err(to_api_error)?;
    Ok(vec![asset_view(store, &next)])
}

fn release_failover_backups(
    store: &Store,
    primary_id: &str,
    actor: &str,
    now: i64,
) -> Result<Vec<Value>, ApiError> {
    let assets = store.list_assets().map_err(to_api_error)?;
    let mut released = Vec::new();
    for backup in assets.into_iter().filter(|asset| {
        asset.backup_for == primary_id && asset.failover_active && asset.status == "running"
    }) {
        let mut next = backup.clone();
        next.status = "standby".to_owned();
        next.failover_active = false;
        next.updated_at = now;
        store.update_asset(&next).map_err(to_api_error)?;
        let detail =
            format!("backup_for={primary_id}; primary returned running; auto failover released");
        store
            .append_asset_event(
                &next.id,
                now,
                "failover_released",
                Some("running"),
                Some("standby"),
                &detail,
                actor,
            )
            .map_err(to_api_error)?;
        store
            .append_audit(
                "asset.failover_released",
                actor,
                &format!("asset:{}", next.id),
                Some(backup.health_pct),
                Some(next.health_pct),
                &detail,
            )
            .map_err(to_api_error)?;
        released.push(asset_view(store, &next));
    }
    Ok(released)
}

pub fn transition_asset(
    store: &Store,
    id: &str,
    request: AssetTransitionRequest,
    actor: &str,
) -> Result<Value, ApiError> {
    let action = request.action.trim().to_ascii_lowercase();
    let allowed_actions = [
        "report_fault",
        "reset_fault",
        "start_maintenance",
        "complete_maintenance",
        "trip_esd",
        "reset_esd",
        "set_standby",
        "start_running",
    ];
    if !allowed_actions.contains(&action.as_str()) {
        return Err(invalid(
            "action",
            "UNSUPPORTED",
            format!("action must be one of {}", allowed_actions.join(", ")),
        ));
    }
    let reason = validate_reason(&request.reason)?;
    let notes = validate_notes(request.notes.as_deref().unwrap_or(""))?;
    let title = request
        .title
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned);
    if let Some(title) = title.as_deref() {
        if !valid_text(title, 120) {
            return Err(invalid(
                "title",
                "INVALID",
                "title must be at most 120 characters without control characters",
            ));
        }
    }
    let fault_code = match request.fault_code.as_deref().map(str::trim) {
        Some(raw) if !raw.is_empty() => {
            let code = raw.to_ascii_uppercase();
            if code.len() > 40
                || !code
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
            {
                return Err(invalid(
                    "fault_code",
                    "INVALID",
                    "fault_code must be 1..=40 ASCII letters/digits/_/-",
                ));
            }
            if !FAULT_CODES.iter().any(|(known, _, _)| *known == code) {
                return Err(invalid(
                    "fault_code",
                    "UNSUPPORTED",
                    format!(
                        "fault_code must be one of {}",
                        FAULT_CODES
                            .iter()
                            .map(|(code, _, _)| *code)
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                ));
            }
            Some(code)
        }
        _ => None,
    };
    let asset = asset_or_404(store, id)?;
    let from_status = asset.status.clone();
    let mut next = asset.clone();
    let mut created_order: Option<MaintenanceOrderRecord> = None;
    let mut order_created_now = false;
    let mut event_kind = "status_changed";
    let event_detail: String;
    let audit_action: &'static str;
    let now = now_unix();
    let open_orders = store.open_asset_orders(id).map_err(to_api_error)?;

    match action.as_str() {
        "report_fault" => {
            if !matches!(from_status.as_str(), "running" | "standby") {
                return Err(conflict(
                    "ASSET_INVALID_TRANSITION",
                    format!("report_fault is not allowed from {from_status}"),
                ));
            }
            let code = fault_code.unwrap_or_else(|| "OPERATOR_REPORTED".to_owned());
            let (_, label, penalty) = FAULT_CODES
                .iter()
                .find(|(known, _, _)| *known == code)
                .copied()
                .unwrap_or(("OPERATOR_REPORTED", "人工上报故障", 10.0));
            let before = next.health_pct;
            next.health_pct = (next.health_pct - penalty).clamp(0.0, 100.0);
            next.status = "fault".to_owned();
            next.fault_code = Some(code.clone());
            next.fault_latched = true;
            event_kind = "fault";
            event_detail = format!(
                "fault_code={code} ({label}); health {before:.1}% -> {:.1}%{}",
                next.health_pct,
                if reason.is_empty() {
                    String::new()
                } else {
                    format!("; reason={reason}")
                }
            );
            audit_action = "asset.fault";
        }
        "reset_fault" => {
            if from_status != "fault" {
                return Err(conflict(
                    "ASSET_INVALID_TRANSITION",
                    format!(
                        "reset_fault is only allowed from fault, current status is {from_status}"
                    ),
                ));
            }
            if !open_orders.is_empty() {
                return Err(conflict(
                    "ASSET_MAINTENANCE_OPEN",
                    format!(
                        "asset has {} open maintenance order(s); complete maintenance before resetting the fault latch",
                        open_orders.len()
                    ),
                ));
            }
            next.status = "running".to_owned();
            next.fault_code = None;
            next.fault_latched = false;
            event_kind = "fault_reset";
            event_detail = if reason.is_empty() {
                String::new()
            } else {
                reason.clone()
            };
            audit_action = "asset.fault_reset";
        }
        "start_maintenance" => {
            if !matches!(from_status.as_str(), "running" | "standby" | "fault") {
                return Err(conflict(
                    "ASSET_INVALID_TRANSITION",
                    format!("start_maintenance is not allowed from {from_status}"),
                ));
            }
            if let Some(existing) = open_orders.first() {
                event_detail = format!("existing_order_id={}", existing.id);
            } else {
                let order_title = title.as_deref().unwrap_or("例行检修");
                let order = create_order_record(
                    store,
                    &asset,
                    order_title,
                    &notes,
                    "manual",
                    None,
                    actor,
                    now,
                )?;
                event_detail = format!("order_id={} title={order_title}", order.id);
                created_order = Some(order);
                order_created_now = true;
            }
            next.status = "maintenance".to_owned();
            event_kind = "maintenance_started";
            audit_action = "asset.maintenance_started";
        }
        "complete_maintenance" => {
            if from_status != "maintenance" {
                return Err(conflict(
                    "ASSET_INVALID_TRANSITION",
                    format!("complete_maintenance is only allowed from maintenance, current status is {from_status}"),
                ));
            }
            let completed = store
                .complete_asset_orders(id, actor, now)
                .map_err(to_api_error)?;
            next.status = "running".to_owned();
            next.health_pct = 100.0;
            next.last_service_runtime_hours = next.runtime_hours;
            next.last_service_at = now;
            next.fault_latched = false;
            next.fault_code = None;
            event_kind = "maintenance_completed";
            event_detail = format!(
                "orders_completed={completed}; health=100%; last_service_runtime_hours={:.1}; last_service_at={now}",
                next.runtime_hours
            );
            audit_action = "asset.maintenance_completed";
        }
        "trip_esd" => {
            if from_status == "esd_tripped" {
                return Err(conflict(
                    "ASSET_INVALID_TRANSITION",
                    "asset is already esd_tripped",
                ));
            }
            next.pre_esd_status = from_status.clone();
            next.pre_esd_failover_active = next.failover_active;
            next.status = "esd_tripped".to_owned();
            event_kind = "esd_tripped";
            event_detail = if reason.is_empty() {
                String::new()
            } else {
                reason.clone()
            };
            audit_action = "asset.esd_tripped";
        }
        "reset_esd" => {
            if from_status != "esd_tripped" {
                return Err(conflict(
                    "ASSET_INVALID_TRANSITION",
                    format!("reset_esd is only allowed from esd_tripped, current status is {from_status}"),
                ));
            }
            let restored = restore_pre_esd_status(&mut next);
            event_kind = "esd_reset";
            event_detail = if reason.is_empty() {
                format!("restored_status={restored}")
            } else {
                format!("restored_status={restored}; reason={reason}")
            };
            audit_action = "asset.esd_reset";
        }
        "set_standby" => {
            if from_status != "running" {
                return Err(conflict(
                    "ASSET_INVALID_TRANSITION",
                    format!(
                        "set_standby is only allowed from running, current status is {from_status}"
                    ),
                ));
            }
            next.status = "standby".to_owned();
            event_detail = if reason.is_empty() {
                String::new()
            } else {
                reason.clone()
            };
            audit_action = "asset.standby";
        }
        "start_running" => {
            if from_status != "standby" {
                return Err(conflict(
                    "ASSET_INVALID_TRANSITION",
                    format!("start_running is only allowed from standby, current status is {from_status}"),
                ));
            }
            next.status = "running".to_owned();
            event_detail = if reason.is_empty() {
                String::new()
            } else {
                reason.clone()
            };
            audit_action = "asset.running";
        }
        _ => unreachable!("action checked above"),
    }

    if !next.backup_for.is_empty() && next.status != "running" {
        next.failover_active = false;
    }
    next.updated_at = now;
    store.update_asset(&next).map_err(to_api_error)?;
    let event = store
        .append_asset_event(
            id,
            now,
            event_kind,
            Some(&from_status),
            Some(&next.status),
            &event_detail,
            actor,
        )
        .map_err(to_api_error)?;
    let audit = store
        .append_audit(
            audit_action,
            actor,
            &format!("asset:{id}"),
            Some(asset.health_pct),
            Some(next.health_pct),
            &format!("status {from_status} -> {}; {event_detail}", next.status),
        )
        .map_err(to_api_error)?;
    let activated = if matches!(next.status.as_str(), "fault" | "maintenance") {
        activate_standby_backup(store, &next, actor, now)?
    } else {
        Vec::new()
    };
    let released = if next.status == "running" {
        release_failover_backups(store, &next.id, actor, now)?
    } else {
        Vec::new()
    };
    let mut payload = json!({
        "asset": asset_view(store, &next),
        "event": event_view(&event),
        "order": created_order.as_ref().map(order_view),
        "order_created": order_created_now,
        "audit_seq": audit.seq,
        "audit_action": audit.action,
        "failover": {"activated": activated, "released": released},
    });
    if let Some(order) = created_order.as_ref() {
        payload["order_id"] = json!(order.id);
    }
    Ok(payload)
}

pub fn add_runtime(
    store: &Store,
    id: &str,
    request: AssetRuntimeRequest,
    actor: &str,
) -> Result<Value, ApiError> {
    if !request.hours.is_finite() || request.hours <= 0.0 || request.hours > 100_000.0 {
        return Err(invalid(
            "hours",
            "OUT_OF_RANGE",
            "hours must be finite and within 0..=100000 (exclusive of 0)",
        ));
    }
    let reason = validate_reason(&request.reason)?;
    let asset = asset_or_404(store, id)?;
    let now = now_unix();
    let mut next = asset.clone();
    next.runtime_hours = round3(next.runtime_hours + request.hours);
    apply_runtime_wear(&mut next, request.hours);
    next.updated_at = now;
    store.update_asset(&next).map_err(to_api_error)?;
    let event = store
        .append_asset_event(
            id,
            now,
            "runtime",
            Some(&asset.status),
            Some(&asset.status),
            &format!(
                "+{:.3}h; total={:.3}h; health={:.2}%{}",
                request.hours,
                next.runtime_hours,
                next.health_pct,
                if reason.is_empty() {
                    String::new()
                } else {
                    format!("; reason={reason}")
                }
            ),
            actor,
        )
        .map_err(to_api_error)?;
    let audit = store
        .append_audit(
            "asset.runtime",
            actor,
            &format!("asset:{id}"),
            Some(asset.runtime_hours),
            Some(next.runtime_hours),
            &format!(
                "+{:.3}h{}",
                request.hours,
                if reason.is_empty() {
                    String::new()
                } else {
                    format!("; reason={reason}")
                }
            ),
        )
        .map_err(to_api_error)?;
    let created_order = maybe_create_due_order(store, &next, actor, now)?;
    Ok(json!({
        "asset": asset_view(store, &next),
        "event": event_view(&event),
        "created_order": created_order.as_ref().map(order_view),
        "audit_seq": audit.seq,
        "audit_action": audit.action,
    }))
}

/// Increment runtime for running assets mapped to field points written by an
/// automatic guardrail cycle. Normal increments are intentionally quiet (no
/// audit row per cycle); a due preventive-maintenance order writes its own
/// event + audit once.
pub fn record_runtime_for_points(store: &Store, points: &[String], hours: f64, actor: &str) {
    if !hours.is_finite() || hours <= 0.0 || points.is_empty() {
        return;
    }
    let now = now_unix();
    let assets = match store.list_assets() {
        Ok(assets) => assets,
        Err(error) => {
            tracing::warn!(%error, "asset runtime accounting skipped: list_assets failed");
            return;
        }
    };
    for asset in assets {
        if asset.status != "running"
            || asset.point_id.is_empty()
            || !points.iter().any(|point| point == &asset.point_id)
        {
            continue;
        }
        let mut next = asset.clone();
        next.runtime_hours = round3(next.runtime_hours + hours);
        apply_runtime_wear(&mut next, hours);
        next.updated_at = now;
        if let Err(error) = store.update_asset(&next) {
            tracing::warn!(asset = %asset.id, %error, "asset runtime update failed");
            continue;
        }
        if let Err(error) = maybe_create_due_order(store, &next, actor, now) {
            tracing::warn!(asset = %asset.id, error = ?error, "asset due-order check failed");
        }
    }
}

pub fn list_orders_payload(
    store: &Store,
    asset_id: Option<&str>,
    status: Option<&str>,
    limit: usize,
) -> Result<Value, ApiError> {
    let status = status.map(str::trim).filter(|value| !value.is_empty());
    if let Some(status) = status {
        if status != "all" && !ORDER_STATUSES.contains(&status) {
            return Err(invalid(
                "status",
                "UNSUPPORTED",
                format!("status must be one of all, {}", ORDER_STATUSES.join(", ")),
            ));
        }
    }
    let asset_id = asset_id.map(str::trim).filter(|value| !value.is_empty());
    let orders = store
        .list_asset_orders(asset_id, status, limit)
        .map_err(to_api_error)?;
    let assets = store.list_assets().map_err(to_api_error)?;
    let by_id: std::collections::HashMap<&str, &AssetRecord> = assets
        .iter()
        .map(|asset| (asset.id.as_str(), asset))
        .collect();
    let items = orders
        .iter()
        .map(|order| {
            let mut view = order_view(order);
            let asset = by_id.get(order.asset_id.as_str()).copied();
            view["asset_name"] = json!(asset.map(|item| item.name.as_str()).unwrap_or(""));
            view["asset_status"] = json!(asset.map(|item| item.status.as_str()).unwrap_or(""));
            view["cancel_allowed"] = json!(
                order.status == "open"
                    && asset
                        .map(|item| item.status != "maintenance")
                        .unwrap_or(true)
            );
            view
        })
        .collect::<Vec<_>>();
    Ok(json!({"items": items, "count": items.len()}))
}

pub fn create_order(
    store: &Store,
    asset_id: &str,
    request: MaintenanceOrderRequest,
    actor: &str,
) -> Result<Value, ApiError> {
    let asset = asset_or_404(store, asset_id)?;
    let title = request.title.trim();
    if title.is_empty() || !valid_text(title, 120) {
        return Err(invalid(
            "title",
            "INVALID",
            "title must be 1..=120 characters without control characters",
        ));
    }
    let notes = validate_notes(&request.notes)?;
    let priority = validate_priority(request.priority.as_deref())?;
    let assignee = validate_assignee(request.assignee.as_deref())?;
    let planned_hours = validate_planned_hours(request.planned_hours)?;
    let now = now_unix();
    let order = create_order_record_full(
        store,
        &asset,
        title,
        &notes,
        "manual",
        None,
        &priority,
        &assignee,
        planned_hours,
        actor,
        now,
    )?;
    let audit = store
        .append_audit(
            "asset.order_created",
            actor,
            &format!("asset:{asset_id}"),
            None,
            None,
            &format!(
                "order_id={} title={title} priority={priority} assigned_to={} planned_hours={planned_hours:.1}",
                order.id,
                if assignee.is_empty() { "-" } else { &assignee }
            ),
        )
        .map_err(to_api_error)?;
    Ok(json!({
        "order": order_view(&order),
        "asset": asset_view(store, &asset),
        "audit_seq": audit.seq,
        "audit_action": audit.action,
    }))
}

pub fn complete_order(
    store: &Store,
    order_id: &str,
    request: CompleteOrderRequest,
    actor: &str,
) -> Result<Value, ApiError> {
    let order = store
        .get_maintenance_order(order_id)
        .map_err(to_api_error)?
        .ok_or_else(|| {
            not_found(
                "MAINTENANCE_ORDER_NOT_FOUND",
                format!("maintenance order {order_id} does not exist"),
            )
        })?;
    let note = validate_notes(&request.note)?;
    if order.status != "open" && order.status != "in_progress" {
        return Err(conflict(
            "MAINTENANCE_ORDER_TERMINAL",
            format!("maintenance order {order_id} is already {}", order.status),
        ));
    }
    if request.parts.len() > 20 {
        return Err(invalid(
            "parts",
            "TOO_MANY",
            "parts may list at most 20 spare-part lines per completion",
        ));
    }
    let mut merged_parts: Vec<(String, f64)> = Vec::new();
    for (index, item) in request.parts.iter().enumerate() {
        let part_id = item.part_id.trim();
        let valid_id = !part_id.is_empty()
            && part_id.len() <= 64
            && part_id
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_');
        if !valid_id {
            let field = format!("parts[{index}].part_id");
            return Err(invalid(
                &field,
                "INVALID",
                "part_id must be 1..=64 ASCII letters/digits/-/_",
            ));
        }
        if !item.quantity.is_finite() || item.quantity <= 0.0 || item.quantity > 1_000_000.0 {
            let field = format!("parts[{index}].quantity");
            return Err(invalid(
                &field,
                "OUT_OF_RANGE",
                "quantity must be finite and within 0..=1000000 (exclusive of 0)",
            ));
        }
        if let Some((_, existing)) = merged_parts.iter_mut().find(|(known, _)| known == part_id) {
            *existing = round3(*existing + item.quantity);
        } else {
            merged_parts.push((part_id.to_owned(), item.quantity));
        }
    }
    if let Some((part_id, quantity)) = merged_parts
        .iter()
        .find(|(_, quantity)| !quantity.is_finite() || *quantity > 1_000_000.0)
    {
        return Err(invalid(
            "parts",
            "OUT_OF_RANGE",
            format!(
                "merged quantity for {part_id} is {quantity:.3}; total per part must be at most 1000000"
            ),
        ));
    }
    for (part_id, _) in &merged_parts {
        let part = store
            .get_spare_part(part_id)
            .map_err(to_api_error)?
            .ok_or_else(|| {
                not_found(
                    "SPARE_PART_NOT_FOUND",
                    format!("spare part {part_id} does not exist"),
                )
            })?;
        if !part.asset_id.is_empty() && part.asset_id != order.asset_id {
            return Err(invalid(
                "parts",
                "ASSET_MISMATCH",
                format!(
                    "spare part {part_id} is dedicated to asset {}, not {}",
                    part.asset_id, order.asset_id
                ),
            ));
        }
    }
    let now = now_unix();
    let consume_reason = format!("工单消耗 {order_id}");
    let (updated, consumed) = store
        .complete_maintenance_order_with_parts(
            order_id,
            actor,
            now,
            &note,
            &merged_parts,
            &consume_reason,
        )
        .map_err(to_api_error)?
        .ok_or_else(|| {
            conflict(
                "MAINTENANCE_ORDER_TERMINAL",
                format!("maintenance order {order_id} is no longer open"),
            )
        })?;
    let mut asset = asset_or_404(store, &updated.asset_id)?;
    let status_before = asset.status.clone();
    let remaining = store
        .open_asset_orders(&updated.asset_id)
        .map_err(to_api_error)?;
    let released_asset = asset.status == "maintenance" && remaining.is_empty();
    let mut audit_action = "asset.order_completed";
    let mut event_kind = "order_completed";
    let mut event_detail = format!(
        "order_id={order_id} status=completed{}",
        if note.is_empty() {
            String::new()
        } else {
            format!("; note={note}")
        }
    );
    let parts_consumed: Vec<Value> = consumed
        .iter()
        .map(|(part, movement)| {
            let mut item = spare_part_view(store, part);
            item["quantity_used"] = json!(round3(-movement.delta));
            item["movement"] = spare_movement_view(movement);
            item
        })
        .collect();
    if !parts_consumed.is_empty() {
        let summary = consumed
            .iter()
            .map(|(part, movement)| {
                format!(
                    "{}×{:.3}{} (remaining {:.3})",
                    part.id, -movement.delta, part.unit, part.on_hand
                )
            })
            .collect::<Vec<_>>()
            .join(", ");
        event_detail = format!("{event_detail}; parts_consumed={summary}");
    }
    if released_asset {
        asset.status = "running".to_owned();
        asset.health_pct = 100.0;
        asset.last_service_runtime_hours = asset.runtime_hours;
        asset.last_service_at = now;
        asset.fault_latched = false;
        asset.fault_code = None;
        asset.updated_at = now;
        store.update_asset(&asset).map_err(to_api_error)?;
        event_kind = "maintenance_completed";
        event_detail = format!(
            "{event_detail}; asset released running; health=100%; last_service_runtime_hours={:.1}; last_service_at={now}",
            asset.runtime_hours
        );
        audit_action = "asset.maintenance_completed";
    }
    let event = store
        .append_asset_event(
            &asset.id,
            now,
            event_kind,
            Some(&status_before),
            Some(&asset.status),
            &event_detail,
            actor,
        )
        .map_err(to_api_error)?;
    let audit = store
        .append_audit(
            audit_action,
            actor,
            &format!("asset:{}", asset.id),
            None,
            None,
            &event_detail,
        )
        .map_err(to_api_error)?;
    let mut spare_audit_seqs = Vec::new();
    for (part, movement) in &consumed {
        let spare_audit = store
            .append_audit(
                "spare.consumed",
                actor,
                &format!("spare:{}", part.id),
                Some(movement.balance_after - movement.delta),
                Some(part.on_hand),
                &format!(
                    "order_id={order_id} asset={}; delta={:+.3}; balance={:.3}",
                    asset.id, movement.delta, part.on_hand
                ),
            )
            .map_err(to_api_error)?;
        spare_audit_seqs.push(spare_audit.seq);
    }
    let failover_released = if released_asset {
        release_failover_backups(store, &asset.id, actor, now)?
    } else {
        Vec::new()
    };
    Ok(json!({
        "order": order_view(&updated),
        "asset": asset_view(store, &asset),
        "event": event_view(&event),
        "released_asset": released_asset,
        "parts_consumed": parts_consumed,
        "spare_audit_seqs": spare_audit_seqs,
        "failover_released": failover_released,
        "audit_seq": audit.seq,
        "audit_action": audit.action,
    }))
}

pub fn start_order(
    store: &Store,
    order_id: &str,
    request: StartOrderRequest,
    actor: &str,
) -> Result<Value, ApiError> {
    let order = store
        .get_maintenance_order(order_id)
        .map_err(to_api_error)?
        .ok_or_else(|| {
            not_found(
                "MAINTENANCE_ORDER_NOT_FOUND",
                format!("maintenance order {order_id} does not exist"),
            )
        })?;
    if order.status != "open" {
        return Err(conflict(
            "MAINTENANCE_ORDER_NOT_OPEN",
            format!(
                "maintenance order {order_id} is {} and cannot be started",
                order.status
            ),
        ));
    }
    let assignee = validate_assignee(request.assignee.as_deref())?;
    let asset = asset_or_404(store, &order.asset_id)?;
    if asset.status == "esd_tripped" {
        return Err(conflict(
            "ASSET_INVALID_TRANSITION",
            format!(
                "asset {} is esd_tripped; reset ESD before starting maintenance",
                asset.id
            ),
        ));
    }
    let now = now_unix();
    let updated = store
        .start_maintenance_order(
            order_id,
            if assignee.is_empty() {
                None
            } else {
                Some(assignee.as_str())
            },
            now,
        )
        .map_err(to_api_error)?
        .ok_or_else(|| {
            conflict(
                "MAINTENANCE_ORDER_NOT_OPEN",
                format!("maintenance order {order_id} is no longer open"),
            )
        })?;
    let mut next = asset.clone();
    let from_status = asset.status.clone();
    let transitioned = next.status != "maintenance";
    if transitioned {
        next.status = "maintenance".to_owned();
        if !next.backup_for.is_empty() {
            next.failover_active = false;
        }
        next.updated_at = now;
        store.update_asset(&next).map_err(to_api_error)?;
    }
    let detail =
        format!(
        "order_id={order_id} title={}; priority={}; assignee={}; planned_hours={:.1}; due_at={}",
        updated.title,
        updated.priority,
        if updated.assignee.is_empty() { "-" } else { &updated.assignee },
        updated.planned_hours,
        order_view(&updated)["due_at"]
    );
    let event = store
        .append_asset_event(
            &asset.id,
            now,
            "order_started",
            Some(&from_status),
            Some(&next.status),
            &detail,
            actor,
        )
        .map_err(to_api_error)?;
    let audit = store
        .append_audit(
            "asset.order_started",
            actor,
            &format!("asset:{}", asset.id),
            Some(asset.health_pct),
            Some(next.health_pct),
            &if transitioned {
                format!("status {from_status} -> maintenance; {detail}")
            } else {
                detail.clone()
            },
        )
        .map_err(to_api_error)?;
    let activated = if transitioned {
        activate_standby_backup(store, &next, actor, now)?
    } else {
        Vec::new()
    };
    Ok(json!({
        "order": order_view(&updated),
        "asset": asset_view(store, &next),
        "event": event_view(&event),
        "failover": {"activated": activated, "released": []},
        "audit_seq": audit.seq,
        "audit_action": audit.action,
    }))
}

pub fn cancel_order(
    store: &Store,
    order_id: &str,
    request: CancelOrderRequest,
    actor: &str,
) -> Result<Value, ApiError> {
    let order = store
        .get_maintenance_order(order_id)
        .map_err(to_api_error)?
        .ok_or_else(|| {
            not_found(
                "MAINTENANCE_ORDER_NOT_FOUND",
                format!("maintenance order {order_id} does not exist"),
            )
        })?;
    if order.status != "open" {
        return Err(conflict(
            "MAINTENANCE_ORDER_NOT_OPEN",
            format!(
                "maintenance order {order_id} is {} and cannot be cancelled",
                order.status
            ),
        ));
    }
    let asset = asset_or_404(store, &order.asset_id)?;
    if asset.status == "maintenance" {
        return Err(conflict(
            "ORDER_KEEPING_ASSET_IN_MAINTENANCE",
            "asset is in maintenance; complete the work order instead of cancelling it",
        ));
    }
    let reason = validate_reason(&request.reason)?;
    let reason = if reason.is_empty() {
        "人工取消".to_owned()
    } else {
        reason
    };
    let now = now_unix();
    let updated = store
        .cancel_maintenance_order(order_id, now, &reason)
        .map_err(to_api_error)?
        .ok_or_else(|| {
            conflict(
                "MAINTENANCE_ORDER_NOT_OPEN",
                format!("maintenance order {order_id} is no longer open"),
            )
        })?;
    let detail = format!(
        "order_id={order_id} title={}; reason={reason}",
        updated.title
    );
    let event = store
        .append_asset_event(
            &asset.id,
            now,
            "order_cancelled",
            Some(&asset.status),
            Some(&asset.status),
            &detail,
            actor,
        )
        .map_err(to_api_error)?;
    let audit = store
        .append_audit(
            "asset.order_cancelled",
            actor,
            &format!("asset:{}", asset.id),
            None,
            None,
            &detail,
        )
        .map_err(to_api_error)?;
    Ok(json!({
        "order": order_view(&updated),
        "asset": asset_view(store, &asset),
        "event": event_view(&event),
        "audit_seq": audit.seq,
        "audit_action": audit.action,
    }))
}

/// Plant-wide ESD: `trip` puts every non-ESD asset into `esd_tripped` while
/// remembering its prior status/failover state; `reset` restores each asset to
/// that prior state (running/standby/maintenance/fault) rather than blindly
/// forcing everything to running. Every asset transition writes an event and an
/// audit row; a summary audit row records the plant action as a whole.
pub fn plant_esd(store: &Store, request: PlantEsdRequest, actor: &str) -> Result<Value, ApiError> {
    let action = request.action.trim().to_ascii_lowercase();
    if action != "trip" && action != "reset" {
        return Err(invalid(
            "action",
            "UNSUPPORTED",
            "action must be trip or reset",
        ));
    }
    let reason = validate_reason(&request.reason)?;
    let now = now_unix();
    let assets = store.list_assets().map_err(to_api_error)?;
    let mut affected = 0_usize;
    let mut asset_audit_seqs = Vec::new();
    if action == "trip" {
        for asset in &assets {
            if asset.status == "esd_tripped" {
                continue;
            }
            let from_status = asset.status.clone();
            let mut next = asset.clone();
            next.pre_esd_status = from_status.clone();
            next.pre_esd_failover_active = next.failover_active;
            next.failover_active = false;
            next.status = "esd_tripped".to_owned();
            next.updated_at = now;
            store.update_asset(&next).map_err(to_api_error)?;
            let detail = if reason.is_empty() {
                format!("plant ESD trip; previous_status={from_status}")
            } else {
                format!("plant ESD trip; previous_status={from_status}; reason={reason}")
            };
            store
                .append_asset_event(
                    &asset.id,
                    now,
                    "plant_esd_tripped",
                    Some(&from_status),
                    Some("esd_tripped"),
                    &detail,
                    actor,
                )
                .map_err(to_api_error)?;
            let audit = store
                .append_audit(
                    "asset.plant_esd_tripped",
                    actor,
                    &format!("asset:{}", asset.id),
                    None,
                    None,
                    &detail,
                )
                .map_err(to_api_error)?;
            asset_audit_seqs.push(audit.seq);
            affected += 1;
        }
    } else {
        // First restore every ESD-latched asset, then release failover backups
        // whose primary ended up running again so ordering does not matter.
        for asset in &assets {
            if asset.status != "esd_tripped" {
                continue;
            }
            let mut next = asset.clone();
            let restored = restore_pre_esd_status(&mut next);
            next.updated_at = now;
            store.update_asset(&next).map_err(to_api_error)?;
            let detail = if reason.is_empty() {
                format!("plant ESD reset; restored_status={restored}")
            } else {
                format!("plant ESD reset; restored_status={restored}; reason={reason}")
            };
            store
                .append_asset_event(
                    &asset.id,
                    now,
                    "plant_esd_reset",
                    Some("esd_tripped"),
                    Some(&restored),
                    &detail,
                    actor,
                )
                .map_err(to_api_error)?;
            let audit = store
                .append_audit(
                    "asset.plant_esd_reset",
                    actor,
                    &format!("asset:{}", asset.id),
                    None,
                    None,
                    &detail,
                )
                .map_err(to_api_error)?;
            asset_audit_seqs.push(audit.seq);
            affected += 1;
        }
        let restored_assets = store.list_assets().map_err(to_api_error)?;
        for asset in &restored_assets {
            if asset.status == "running" && asset.backup_for.is_empty() {
                let _ = release_failover_backups(store, &asset.id, actor, now)?;
            }
        }
    }
    let summary_detail = format!(
        "action={action}; affected={affected}{}",
        if reason.is_empty() {
            String::new()
        } else {
            format!("; reason={reason}")
        }
    );
    let summary_audit = store
        .append_audit(
            if action == "trip" {
                "asset.plant_esd_tripped"
            } else {
                "asset.plant_esd_reset"
            },
            actor,
            "plant:assets",
            None,
            None,
            &summary_detail,
        )
        .map_err(to_api_error)?;
    let refreshed = store.list_assets().map_err(to_api_error)?;
    Ok(json!({
        "action": action,
        "affected": affected,
        "assets": refreshed.iter().map(|asset| asset_view(store, asset)).collect::<Vec<_>>(),
        "asset_audit_seqs": asset_audit_seqs,
        "audit_seq": summary_audit.seq,
        "audit_action": summary_audit.action,
    }))
}

/// One-line human-readable description of blocking assets for a field-write
/// rejection (used in blocked audit reasons and API details).
pub fn blocking_assets_detail(blocks: &[BlockingAssetRecord]) -> String {
    blocks
        .iter()
        .map(|asset| {
            let reason = asset
                .fault_code
                .as_deref()
                .map(|code| format!(",{code}"))
                .unwrap_or_default();
            format!("{}::{}({}{})", asset.id, asset.name, asset.status, reason)
        })
        .collect::<Vec<_>>()
        .join("; ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> Store {
        Store::in_memory(8).expect("store")
    }

    #[test]
    fn five_default_assets_are_seeded_and_blocking_filters_by_point() {
        let store = store();
        let assets = store.list_assets().expect("assets");
        assert_eq!(assets.len(), 5);
        assert_eq!(assets[0].id, "blower-aerobic");
        let points = vec!["aerobic.do".to_owned()];
        assert!(store
            .blocking_assets_for_points(&points)
            .expect("blocks")
            .is_empty());

        let out = transition_asset(
            &store,
            "blower-aerobic",
            AssetTransitionRequest {
                action: "report_fault".to_owned(),
                reason: "bearing noise".to_owned(),
                fault_code: Some("BEARING_OVERHEAT".to_owned()),
                title: None,
                notes: None,
            },
            "ops",
        )
        .expect("report fault");
        assert_eq!(out["asset"]["status"], "fault");
        assert_eq!(out["asset"]["fault_latched"], true);
        assert_eq!(out["asset"]["health_pct"], 92.0);
        assert_eq!(out["audit_action"], "asset.fault");

        let blocks = store.blocking_assets_for_points(&points).expect("blocks");
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].id, "blower-aerobic");
        assert!(blocking_assets_detail(&blocks).contains("BEARING_OVERHEAT"));
    }

    #[test]
    fn maintenance_lifecycle_creates_and_completes_orders_and_resets_health() {
        let store = store();
        let started = transition_asset(
            &store,
            "pump-ras",
            AssetTransitionRequest {
                action: "start_maintenance".to_owned(),
                reason: "planned service".to_owned(),
                fault_code: None,
                title: Some("RAS 泵例行检修".to_owned()),
                notes: Some("check seal".to_owned()),
            },
            "ops",
        )
        .expect("start maintenance");
        assert_eq!(started["asset"]["status"], "maintenance");
        assert_eq!(started["order"]["status"], "open");
        assert_eq!(started["asset"]["open_order_count"], 1);

        let completed = transition_asset(
            &store,
            "pump-ras",
            AssetTransitionRequest {
                action: "complete_maintenance".to_owned(),
                reason: "done".to_owned(),
                fault_code: None,
                title: None,
                notes: None,
            },
            "ops",
        )
        .expect("complete maintenance");
        assert_eq!(completed["asset"]["status"], "running");
        assert_eq!(completed["asset"]["health_pct"], 100.0);
        assert_eq!(completed["asset"]["open_order_count"], 0);
        let orders = store
            .list_asset_orders(Some("pump-ras"), None, 10)
            .expect("orders");
        assert_eq!(orders.len(), 1);
        assert_eq!(orders[0].status, "completed");
    }

    #[test]
    fn runtime_crossing_threshold_creates_one_due_order_and_completion_releases_asset() {
        let store = store();
        let result = add_runtime(
            &store,
            "dosing-pac",
            AssetRuntimeRequest {
                hours: 500.0,
                reason: "monthly total".to_owned(),
            },
            "ops",
        )
        .expect("runtime");
        assert_eq!(result["asset"]["runtime_hours"], 500.0);
        assert_eq!(result["asset"]["maintenance_due"], true);
        assert_eq!(result["created_order"]["trigger"], "runtime");
        assert_eq!(result["created_order"]["status"], "open");
        let order_id = result["created_order"]["id"].as_str().expect("order id");

        // Second runtime call must not duplicate the open due order.
        let again = add_runtime(
            &store,
            "dosing-pac",
            AssetRuntimeRequest {
                hours: 1.0,
                reason: String::new(),
            },
            "ops",
        )
        .expect("runtime again");
        assert!(again["created_order"].is_null());

        let started = transition_asset(
            &store,
            "dosing-pac",
            AssetTransitionRequest {
                action: "start_maintenance".to_owned(),
                reason: "due".to_owned(),
                fault_code: None,
                title: None,
                notes: None,
            },
            "ops",
        )
        .expect("start maintenance");
        assert_eq!(started["asset"]["status"], "maintenance");
        assert_eq!(started["asset"]["open_order_count"], 1);

        let completed = complete_order(
            &store,
            order_id,
            CompleteOrderRequest {
                note: "replaced seals".to_owned(),
                parts: Vec::new(),
            },
            "ops",
        )
        .expect("complete order");
        assert_eq!(completed["released_asset"], true);
        assert_eq!(completed["asset"]["status"], "running");
        assert_eq!(completed["asset"]["maintenance_due"], false);
        assert_eq!(completed["asset"]["last_service_runtime_hours"], 501.0);
    }

    #[test]
    fn fault_latch_esd_and_transition_guards_are_explicit() {
        let store = store();
        let fault = transition_asset(
            &store,
            "pump-was",
            AssetTransitionRequest {
                action: "report_fault".to_owned(),
                reason: "vibration".to_owned(),
                fault_code: Some("VIBRATION_HIGH".to_owned()),
                title: None,
                notes: None,
            },
            "ops",
        )
        .expect("fault");
        assert_eq!(fault["asset"]["fault_latched"], true);
        let tripped = transition_asset(
            &store,
            "pump-was",
            AssetTransitionRequest {
                action: "trip_esd".to_owned(),
                reason: "manual esd".to_owned(),
                fault_code: None,
                title: None,
                notes: None,
            },
            "ops",
        )
        .expect("esd");
        assert_eq!(tripped["asset"]["status"], "esd_tripped");
        let reset = transition_asset(
            &store,
            "pump-was",
            AssetTransitionRequest {
                action: "reset_esd".to_owned(),
                reason: "field checked".to_owned(),
                fault_code: None,
                title: None,
                notes: None,
            },
            "ops",
        )
        .expect("reset esd");
        assert_eq!(reset["asset"]["status"], "fault");
        assert_eq!(reset["asset"]["fault_latched"], true);

        // A fault cannot be reset while maintenance is open.
        transition_asset(
            &store,
            "pump-was",
            AssetTransitionRequest {
                action: "start_maintenance".to_owned(),
                reason: "repair".to_owned(),
                fault_code: None,
                title: None,
                notes: None,
            },
            "ops",
        )
        .expect("maintenance");
        let blocked = transition_asset(
            &store,
            "pump-was",
            AssetTransitionRequest {
                action: "reset_fault".to_owned(),
                reason: String::new(),
                fault_code: None,
                title: None,
                notes: None,
            },
            "ops",
        )
        .expect_err("invalid transition");
        assert_eq!(blocked.code, "ASSET_INVALID_TRANSITION");
    }

    #[test]
    fn quiet_runtime_accounting_only_runs_for_running_mapped_assets() {
        let store = store();
        transition_asset(
            &store,
            "pump-internal-recirc",
            AssetTransitionRequest {
                action: "set_standby".to_owned(),
                reason: "standby".to_owned(),
                fault_code: None,
                title: None,
                notes: None,
            },
            "ops",
        )
        .expect("standby");
        record_runtime_for_points(
            &store,
            &["anoxic.recirc".to_owned(), "aerobic.do".to_owned()],
            2.5,
            "loop",
        );
        let standby = store
            .get_asset("pump-internal-recirc")
            .expect("get")
            .expect("asset");
        assert_eq!(standby.runtime_hours, 0.0);
        let blower = store
            .get_asset("blower-aerobic")
            .expect("get")
            .expect("asset");
        assert_eq!(blower.runtime_hours, 2.5);
        assert!(store
            .blocking_assets_for_points(&["aerobic.do".to_owned()])
            .expect("blocks")
            .is_empty());
    }

    #[test]
    fn custom_asset_registration_validates_mapping_and_duplicate_ids() {
        let store = store();
        let points = vec!["aerobic.do".to_owned(), "custom.point".to_owned()];
        let created = register_asset(
            &store,
            RegisterAssetRequest {
                id: Some("custom-blower-2".to_owned()),
                name: "备用鼓风机".to_owned(),
                kind: "blower".to_owned(),
                point_id: None,
                control: Some("do_setpoint".to_owned()),
                maintenance_due_hours: Some(1000.0),
                critical: None,
                design_life_hours: None,
                calendar_due_days: None,
                backup_for: None,
            },
            "ops",
            &points,
        )
        .expect("register");
        assert_eq!(created["asset"]["id"], "custom-blower-2");
        assert_eq!(created["asset"]["point_id"], "aerobic.do");
        let duplicate = register_asset(
            &store,
            RegisterAssetRequest {
                id: Some("custom-blower-2".to_owned()),
                name: "重复".to_owned(),
                kind: "blower".to_owned(),
                point_id: None,
                control: None,
                maintenance_due_hours: None,
                critical: None,
                design_life_hours: None,
                calendar_due_days: None,
                backup_for: None,
            },
            "ops",
            &points,
        )
        .expect_err("duplicate");
        assert_eq!(duplicate.code, "ASSET_EXISTS");
        let unknown = register_asset(
            &store,
            RegisterAssetRequest {
                id: None,
                name: "未知点位设备".to_owned(),
                kind: "pump".to_owned(),
                point_id: Some("nope.point".to_owned()),
                control: None,
                maintenance_due_hours: None,
                critical: None,
                design_life_hours: None,
                calendar_due_days: None,
                backup_for: None,
            },
            "ops",
            &points,
        )
        .expect_err("unknown point");
        assert_eq!(unknown.code, "VALIDATION_FAILED");
    }

    #[test]
    fn standby_backup_auto_failover_release_and_esd_override() {
        let store = store();
        let points = vec![
            "aerobic.do".to_owned(),
            "anoxic.recirc".to_owned(),
            "clarifier.ras".to_owned(),
            "clarifier.was".to_owned(),
            "pac.dose".to_owned(),
        ];
        let created = register_asset(
            &store,
            RegisterAssetRequest {
                id: Some("blower-aerobic-backup".to_owned()),
                name: "备用好氧曝气风机".to_owned(),
                kind: "blower".to_owned(),
                point_id: None,
                control: None,
                maintenance_due_hours: Some(800.0),
                critical: Some(true),
                design_life_hours: None,
                calendar_due_days: None,
                backup_for: Some("blower-aerobic".to_owned()),
            },
            "ops",
            &points,
        )
        .expect("register backup");
        assert_eq!(created["is_backup"], true);
        assert_eq!(created["asset"]["status"], "standby");
        assert_eq!(created["asset"]["backup_for"], "blower-aerobic");
        assert_eq!(created["asset"]["point_id"], "aerobic.do");
        assert_eq!(created["asset"]["control"], "do_setpoint");

        let duplicate = register_asset(
            &store,
            RegisterAssetRequest {
                id: Some("blower-aerobic-backup-2".to_owned()),
                name: "第二台备用".to_owned(),
                kind: "blower".to_owned(),
                point_id: None,
                control: None,
                maintenance_due_hours: None,
                critical: None,
                design_life_hours: None,
                calendar_due_days: None,
                backup_for: Some("blower-aerobic".to_owned()),
            },
            "ops",
            &points,
        )
        .expect_err("duplicate backup");
        assert_eq!(duplicate.code, "ASSET_BACKUP_EXISTS");

        let fault = transition_asset(
            &store,
            "blower-aerobic",
            AssetTransitionRequest {
                action: "report_fault".to_owned(),
                reason: "bearing noise".to_owned(),
                fault_code: Some("BEARING_OVERHEAT".to_owned()),
                title: None,
                notes: None,
            },
            "ops",
        )
        .expect("primary fault");
        assert_eq!(
            fault["failover"]["activated"]
                .as_array()
                .expect("activated")
                .len(),
            1
        );
        let backup = store
            .get_asset("blower-aerobic-backup")
            .expect("asset")
            .expect("row");
        assert_eq!(backup.status, "running");
        assert!(backup.failover_active);
        assert!(store
            .blocking_assets_for_points(&["aerobic.do".to_owned()])
            .expect("blocks")
            .is_empty());

        record_runtime_for_points(&store, &["aerobic.do".to_owned()], 1.5, "loop");
        assert_eq!(
            store
                .get_asset("blower-aerobic-backup")
                .expect("asset")
                .expect("row")
                .runtime_hours,
            1.5
        );
        assert_eq!(
            store
                .get_asset("blower-aerobic")
                .expect("asset")
                .expect("row")
                .runtime_hours,
            0.0
        );

        let reset = transition_asset(
            &store,
            "blower-aerobic",
            AssetTransitionRequest {
                action: "reset_fault".to_owned(),
                reason: "checked".to_owned(),
                fault_code: None,
                title: None,
                notes: None,
            },
            "ops",
        )
        .expect("reset fault");
        assert_eq!(
            reset["failover"]["released"]
                .as_array()
                .expect("released")
                .len(),
            1
        );
        let backup = store
            .get_asset("blower-aerobic-backup")
            .expect("asset")
            .expect("row");
        assert_eq!(backup.status, "standby");
        assert!(!backup.failover_active);

        // A manually running healthy asset on the same point covers normal
        // fault/maintenance, but ESD always keeps the point blocked.
        transition_asset(
            &store,
            "blower-aerobic-backup",
            AssetTransitionRequest {
                action: "start_running".to_owned(),
                reason: "manual start".to_owned(),
                fault_code: None,
                title: None,
                notes: None,
            },
            "ops",
        )
        .expect("manual backup running");
        transition_asset(
            &store,
            "blower-aerobic",
            AssetTransitionRequest {
                action: "trip_esd".to_owned(),
                reason: "safety trip".to_owned(),
                fault_code: None,
                title: None,
                notes: None,
            },
            "ops",
        )
        .expect("esd");
        let blocks = store
            .blocking_assets_for_points(&["aerobic.do".to_owned()])
            .expect("blocks");
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].id, "blower-aerobic");
        assert_eq!(blocks[0].status, "esd_tripped");
    }

    #[test]
    fn spare_parts_adjust_and_complete_order_consumes_stock_atomically() {
        let store = store();
        let seeded = list_spare_parts_payload(&store).expect("seeded parts");
        assert_eq!(seeded["count"], 4);
        assert_eq!(seeded["summary"]["low_stock"], 1);
        let fuse = seeded["items"]
            .as_array()
            .expect("items")
            .iter()
            .find(|item| item["id"] == "sp-fuse-10a")
            .expect("fuse row");
        assert_eq!(fuse["low_stock"], true);
        assert_eq!(fuse["shortage"], 1.0);

        let created = register_spare_part(
            &store,
            RegisterSparePartRequest {
                id: Some("sp-test-seal".to_owned()),
                name: "测试密封件".to_owned(),
                sku: "TS-1".to_owned(),
                unit: Some("件".to_owned()),
                on_hand: 5.0,
                min_quantity: 2.0,
                location: "T-01".to_owned(),
                asset_id: None,
            },
            "ops",
        )
        .expect("register part");
        assert_eq!(created["part"]["on_hand"], 5.0);
        assert_eq!(created["initial_movement"]["delta"], 5.0);
        let duplicate = register_spare_part(
            &store,
            RegisterSparePartRequest {
                id: Some("sp-test-seal".to_owned()),
                name: "重复".to_owned(),
                sku: String::new(),
                unit: None,
                on_hand: 0.0,
                min_quantity: 0.0,
                location: String::new(),
                asset_id: None,
            },
            "ops",
        )
        .expect_err("duplicate part");
        assert_eq!(duplicate.code, "SPARE_PART_EXISTS");

        let adjusted = adjust_spare_part(
            &store,
            "sp-test-seal",
            AdjustSparePartRequest {
                delta: -2.0,
                reason: "manual issue".to_owned(),
                order_id: None,
            },
            "ops",
        )
        .expect("issue");
        assert_eq!(adjusted["part"]["on_hand"], 3.0);
        assert_eq!(adjusted["movement"]["delta"], -2.0);
        assert_eq!(adjusted["low_stock"], false);
        let too_much = adjust_spare_part(
            &store,
            "sp-test-seal",
            AdjustSparePartRequest {
                delta: -10.0,
                reason: "too much".to_owned(),
                order_id: None,
            },
            "ops",
        )
        .expect_err("insufficient");
        assert_eq!(too_much.status, StatusCode::CONFLICT);
        assert_eq!(too_much.code, "SPARE_PART_INSUFFICIENT");
        assert_eq!(
            store
                .get_spare_part("sp-test-seal")
                .expect("part")
                .expect("row")
                .on_hand,
            3.0
        );

        let order = create_order(
            &store,
            "pump-ras",
            MaintenanceOrderRequest {
                title: "更换密封".to_owned(),
                notes: String::new(),
                priority: None,
                assignee: None,
                planned_hours: None,
            },
            "ops",
        )
        .expect("create order");
        let order_id = order["order"]["id"].as_str().expect("order id");
        let completed = complete_order(
            &store,
            order_id,
            CompleteOrderRequest {
                note: "done".to_owned(),
                parts: vec![
                    OrderPartUse {
                        part_id: "sp-test-seal".to_owned(),
                        quantity: 2.0,
                    },
                    OrderPartUse {
                        part_id: "sp-bearing-6205".to_owned(),
                        quantity: 1.0,
                    },
                ],
            },
            "ops",
        )
        .expect("complete with parts");
        assert_eq!(completed["order"]["status"], "completed");
        assert_eq!(
            completed["parts_consumed"].as_array().expect("parts").len(),
            2
        );
        assert_eq!(
            completed["spare_audit_seqs"]
                .as_array()
                .expect("seqs")
                .len(),
            2
        );
        let seal = store
            .get_spare_part("sp-test-seal")
            .expect("part")
            .expect("row");
        assert_eq!(seal.on_hand, 1.0);
        assert_eq!(
            store
                .get_spare_part("sp-bearing-6205")
                .expect("part")
                .expect("row")
                .on_hand,
            5.0
        );
        let movements = store
            .list_spare_movements("sp-test-seal", 10)
            .expect("movements");
        assert_eq!(movements[0].delta, -2.0);
        assert_eq!(movements[0].order_id.as_deref(), Some(order_id));

        // Multi-part completion is atomic: one insufficient line must roll back
        // every line and leave the work order open.
        let order2 = create_order(
            &store,
            "pump-ras",
            MaintenanceOrderRequest {
                title: "原子回滚测试".to_owned(),
                notes: String::new(),
                priority: None,
                assignee: None,
                planned_hours: None,
            },
            "ops",
        )
        .expect("create order 2");
        let order2_id = order2["order"]["id"].as_str().expect("order 2 id");
        let failed = complete_order(
            &store,
            order2_id,
            CompleteOrderRequest {
                note: String::new(),
                parts: vec![
                    OrderPartUse {
                        part_id: "sp-mech-seal-45".to_owned(),
                        quantity: 1.0,
                    },
                    OrderPartUse {
                        part_id: "sp-fuse-10a".to_owned(),
                        quantity: 99.0,
                    },
                ],
            },
            "ops",
        )
        .expect_err("insufficient batch");
        assert_eq!(failed.status, StatusCode::CONFLICT);
        assert_eq!(failed.code, "SPARE_PART_INSUFFICIENT");
        assert_eq!(
            store
                .get_spare_part("sp-mech-seal-45")
                .expect("part")
                .expect("row")
                .on_hand,
            3.0
        );
        assert_eq!(
            store
                .get_spare_part("sp-fuse-10a")
                .expect("part")
                .expect("row")
                .on_hand,
            1.0
        );
        assert_eq!(
            store
                .get_maintenance_order(order2_id)
                .expect("order")
                .expect("row")
                .status,
            "open"
        );

        // Merging duplicate lines must not bypass the per-part total cap.
        let duplicate_lines = complete_order(
            &store,
            order2_id,
            CompleteOrderRequest {
                note: String::new(),
                parts: vec![
                    OrderPartUse {
                        part_id: "sp-test-seal".to_owned(),
                        quantity: 600_000.0,
                    },
                    OrderPartUse {
                        part_id: "sp-test-seal".to_owned(),
                        quantity: 600_000.0,
                    },
                ],
            },
            "ops",
        )
        .expect_err("merged quantity cap");
        assert_eq!(duplicate_lines.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(duplicate_lines.code, "VALIDATION_FAILED");
        assert_eq!(
            store
                .get_maintenance_order(order2_id)
                .expect("order")
                .expect("row")
                .status,
            "open"
        );

        // Dedicated spare parts can only be consumed by their owning asset.
        let mismatch = complete_order(
            &store,
            order2_id,
            CompleteOrderRequest {
                note: String::new(),
                parts: vec![OrderPartUse {
                    part_id: "sp-dosing-tube".to_owned(),
                    quantity: 1.0,
                }],
            },
            "ops",
        )
        .expect_err("asset mismatch");
        assert_eq!(mismatch.code, "VALIDATION_FAILED");
        assert_eq!(
            store
                .get_spare_part("sp-dosing-tube")
                .expect("part")
                .expect("row")
                .on_hand,
            2.0
        );
    }

    #[test]
    fn availability_metrics_reflect_blocked_intervals() {
        let store = store();
        let now = now_unix();
        let start = now - 10_000;
        let asset = AssetRecord {
            id: "avail-test".to_owned(),
            name: "可用率测试设备".to_owned(),
            kind: "pump".to_owned(),
            point_id: String::new(),
            control: String::new(),
            status: "running".to_owned(),
            health_pct: 100.0,
            runtime_hours: 0.0,
            fault_code: None,
            fault_latched: false,
            maintenance_due_hours: 500.0,
            last_service_runtime_hours: 0.0,
            critical: true,
            backup_for: String::new(),
            failover_active: false,
            design_life_hours: 40000.0,
            calendar_due_days: 90.0,
            last_service_at: start,
            pre_esd_status: String::new(),
            pre_esd_failover_active: false,
            created_at: start,
            updated_at: start,
        };
        store.insert_asset(&asset).expect("insert");
        store
            .append_asset_event(
                "avail-test",
                start,
                "registered",
                None,
                Some("running"),
                "seed",
                "test",
            )
            .expect("registered");
        store
            .append_asset_event(
                "avail-test",
                start + 1_000,
                "fault",
                Some("running"),
                Some("fault"),
                "bearing",
                "test",
            )
            .expect("fault");
        store
            .append_asset_event(
                "avail-test",
                start + 4_600,
                "fault_reset",
                Some("fault"),
                Some("running"),
                "fixed",
                "test",
            )
            .expect("reset");
        let metrics = reliability_metrics(&store, &asset, now);
        assert_eq!(metrics["availability_pct"], 64.0);
        assert_eq!(metrics["blocked_seconds"], 3_600.0);
        assert_eq!(metrics["fault_count"], 1);
        assert_eq!(metrics["mttr_hours"], 1.0);
        assert_eq!(metrics["mtbf_hours"], 1.778);
        assert_eq!(metrics["current_downtime_seconds"], 0.0);
    }

    #[test]
    fn esd_reset_restores_prior_status_and_plant_esd_roundtrip() {
        let store = store();
        // standby -> esd -> standby (not forced to running)
        let standby = transition_asset(
            &store,
            "pump-ras",
            AssetTransitionRequest {
                action: "set_standby".to_owned(),
                reason: "redundant pump".to_owned(),
                fault_code: None,
                title: None,
                notes: None,
            },
            "ops",
        )
        .expect("set standby");
        assert_eq!(standby["asset"]["status"], "standby");
        let tripped = transition_asset(
            &store,
            "pump-ras",
            AssetTransitionRequest {
                action: "trip_esd".to_owned(),
                reason: "test esd".to_owned(),
                fault_code: None,
                title: None,
                notes: None,
            },
            "ops",
        )
        .expect("trip esd");
        assert_eq!(tripped["asset"]["status"], "esd_tripped");
        assert_eq!(tripped["asset"]["pre_esd_status"], "standby");
        let reset = transition_asset(
            &store,
            "pump-ras",
            AssetTransitionRequest {
                action: "reset_esd".to_owned(),
                reason: "clear esd".to_owned(),
                fault_code: None,
                title: None,
                notes: None,
            },
            "ops",
        )
        .expect("reset esd");
        assert_eq!(reset["asset"]["status"], "standby");
        assert_eq!(reset["asset"]["pre_esd_status"], "");

        // maintenance -> esd -> maintenance (order and state preserved)
        let started = transition_asset(
            &store,
            "pump-was",
            AssetTransitionRequest {
                action: "start_maintenance".to_owned(),
                reason: "service".to_owned(),
                fault_code: None,
                title: Some("WAS 检修".to_owned()),
                notes: None,
            },
            "ops",
        )
        .expect("start maintenance");
        assert_eq!(started["asset"]["status"], "maintenance");
        let _ = transition_asset(
            &store,
            "pump-was",
            AssetTransitionRequest {
                action: "trip_esd".to_owned(),
                reason: "test".to_owned(),
                fault_code: None,
                title: None,
                notes: None,
            },
            "ops",
        )
        .expect("trip maintenance esd");
        let reset = transition_asset(
            &store,
            "pump-was",
            AssetTransitionRequest {
                action: "reset_esd".to_owned(),
                reason: "reset".to_owned(),
                fault_code: None,
                title: None,
                notes: None,
            },
            "ops",
        )
        .expect("reset maintenance esd");
        assert_eq!(reset["asset"]["status"], "maintenance");
        assert_eq!(reset["asset"]["open_order_count"], 1);

        // Plant ESD with a faulted primary covered by an active standby backup.
        let points = vec![
            "aerobic.do".to_owned(),
            "anoxic.recirc".to_owned(),
            "clarifier.ras".to_owned(),
            "clarifier.was".to_owned(),
            "pac.dose".to_owned(),
        ];
        register_asset(
            &store,
            RegisterAssetRequest {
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
        let fault = transition_asset(
            &store,
            "blower-aerobic",
            AssetTransitionRequest {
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
        let trip = plant_esd(
            &store,
            PlantEsdRequest {
                action: "trip".to_owned(),
                reason: "drill".to_owned(),
            },
            "ops",
        )
        .expect("plant esd trip");
        assert_eq!(trip["affected"], 6);
        let all = store.list_assets().expect("assets");
        assert!(all.iter().all(|asset| asset.status == "esd_tripped"));
        assert!(all.iter().all(|asset| !asset.failover_active));
        let blocks = store
            .blocking_assets_for_points(&["aerobic.do".to_owned()])
            .expect("blocks");
        assert!(!blocks.is_empty());
        let reset = plant_esd(
            &store,
            PlantEsdRequest {
                action: "reset".to_owned(),
                reason: "drill done".to_owned(),
            },
            "ops",
        )
        .expect("plant esd reset");
        assert_eq!(reset["affected"], 6);
        let blower = store
            .get_asset("blower-aerobic")
            .expect("get")
            .expect("row");
        assert_eq!(blower.status, "fault");
        assert!(blower.pre_esd_status.is_empty());
        let backup = store
            .get_asset("blower-aerobic-backup")
            .expect("get")
            .expect("row");
        assert_eq!(backup.status, "running");
        assert!(backup.failover_active);
        assert!(backup.pre_esd_status.is_empty());
        let was = store.get_asset("pump-was").expect("get").expect("row");
        assert_eq!(was.status, "maintenance");
        let ras = store.get_asset("pump-ras").expect("get").expect("row");
        assert_eq!(ras.status, "standby");
    }

    #[test]
    fn runtime_wear_and_dual_preventive_maintenance_triggers() {
        let store = store();
        let points = vec!["aerobic.do".to_owned()];
        register_asset(
            &store,
            RegisterAssetRequest {
                id: Some("wear-blower".to_owned()),
                name: "磨损测试风机".to_owned(),
                kind: "blower".to_owned(),
                point_id: Some("aerobic.do".to_owned()),
                control: None,
                maintenance_due_hours: Some(500.0),
                critical: None,
                design_life_hours: Some(1000.0),
                calendar_due_days: Some(30.0),
                backup_for: None,
            },
            "ops",
            &points,
        )
        .expect("register wear asset");
        let first = add_runtime(
            &store,
            "wear-blower",
            AssetRuntimeRequest {
                hours: 100.0,
                reason: "run".to_owned(),
            },
            "ops",
        )
        .expect("runtime 100h");
        assert_eq!(first["asset"]["health_pct"], 90.0);
        assert_eq!(first["asset"]["runtime_remaining_hours"], 400.0);
        assert_eq!(first["asset"]["maintenance_due"], false);
        assert_eq!(first["created_order"], Value::Null);

        let mut stored = store.get_asset("wear-blower").expect("get").expect("row");
        stored.last_service_at = now_unix() - 31 * 86_400;
        store.update_asset(&stored).expect("backdate service date");
        let calendar_due = add_runtime(
            &store,
            "wear-blower",
            AssetRuntimeRequest {
                hours: 1.0,
                reason: "run".to_owned(),
            },
            "ops",
        )
        .expect("calendar due runtime");
        assert_eq!(calendar_due["asset"]["health_pct"], 89.9);
        assert_eq!(calendar_due["asset"]["maintenance_due"], true);
        assert_eq!(calendar_due["asset"]["maintenance_due_reason"], "calendar");
        assert_eq!(calendar_due["asset"]["calendar_due"], true);
        assert_eq!(calendar_due["created_order"]["trigger"], "calendar");
        assert_eq!(calendar_due["created_order"]["priority"], "normal");

        register_asset(
            &store,
            RegisterAssetRequest {
                id: Some("runtime-blower".to_owned()),
                name: "运行小时测试风机".to_owned(),
                kind: "blower".to_owned(),
                point_id: Some("aerobic.do".to_owned()),
                control: None,
                maintenance_due_hours: Some(5.0),
                critical: None,
                design_life_hours: Some(100.0),
                calendar_due_days: Some(0.0),
                backup_for: None,
            },
            "ops",
            &points,
        )
        .expect("register runtime asset");
        let runtime_due = add_runtime(
            &store,
            "runtime-blower",
            AssetRuntimeRequest {
                hours: 5.0,
                reason: "run".to_owned(),
            },
            "ops",
        )
        .expect("runtime due");
        assert_eq!(runtime_due["asset"]["health_pct"], 95.0);
        assert_eq!(runtime_due["asset"]["maintenance_due_reason"], "runtime");
        assert_eq!(runtime_due["created_order"]["trigger"], "runtime");
        assert_eq!(runtime_due["asset"]["calendar_due_at"], Value::Null);

        let started = transition_asset(
            &store,
            "runtime-blower",
            AssetTransitionRequest {
                action: "start_maintenance".to_owned(),
                reason: "service due".to_owned(),
                fault_code: None,
                title: None,
                notes: None,
            },
            "ops",
        )
        .expect("start maintenance for due order");
        assert_eq!(started["asset"]["status"], "maintenance");
        assert_eq!(started["asset"]["open_order_count"], 1);
        let completed = transition_asset(
            &store,
            "runtime-blower",
            AssetTransitionRequest {
                action: "complete_maintenance".to_owned(),
                reason: "service done".to_owned(),
                fault_code: None,
                title: None,
                notes: None,
            },
            "ops",
        )
        .expect("complete maintenance");
        assert_eq!(completed["asset"]["status"], "running");
        assert_eq!(completed["asset"]["health_pct"], 100.0);
        assert_eq!(completed["asset"]["maintenance_due"], false);
        assert_eq!(completed["asset"]["last_service_runtime_hours"], 5.0);
    }

    #[test]
    fn order_lifecycle_priority_assignee_start_cancel_and_release() {
        let store = store();
        let created = create_order(
            &store,
            "pump-ras",
            MaintenanceOrderRequest {
                title: "更换机械密封".to_owned(),
                notes: "发现渗漏".to_owned(),
                priority: Some("urgent".to_owned()),
                assignee: Some("张工".to_owned()),
                planned_hours: Some(2.0),
            },
            "ops",
        )
        .expect("create order");
        let order_id = created["order"]["id"].as_str().expect("id").to_owned();
        assert_eq!(created["order"]["priority"], "urgent");
        assert_eq!(created["order"]["priority_label"], "紧急");
        assert_eq!(created["order"]["assignee"], "张工");
        assert_eq!(created["order"]["planned_hours"], 2.0);
        assert_eq!(created["order"]["overdue"], false);
        assert!(created["order"]["due_at"].as_i64().is_some());
        let listed = list_orders_payload(&store, Some("pump-ras"), None, 10).expect("list");
        assert_eq!(listed["items"][0]["asset_status"], "running");
        assert_eq!(listed["items"][0]["cancel_allowed"], true);

        let cancelled = cancel_order(
            &store,
            &order_id,
            CancelOrderRequest {
                reason: "计划调整".to_owned(),
            },
            "ops",
        )
        .expect("cancel");
        assert_eq!(cancelled["order"]["status"], "cancelled");
        assert_eq!(cancelled["order"]["cancel_reason"], "计划调整");
        assert!(cancelled["order"]["cancelled_at"].as_i64().is_some());
        assert_eq!(cancelled["audit_action"], "asset.order_cancelled");
        let again = cancel_order(
            &store,
            &order_id,
            CancelOrderRequest {
                reason: "again".to_owned(),
            },
            "ops",
        )
        .expect_err("cancel terminal");
        assert_eq!(again.code, "MAINTENANCE_ORDER_NOT_OPEN");

        let created2 = create_order(
            &store,
            "pump-ras",
            MaintenanceOrderRequest {
                title: "更换轴承".to_owned(),
                notes: String::new(),
                priority: Some("high".to_owned()),
                assignee: None,
                planned_hours: Some(4.0),
            },
            "ops",
        )
        .expect("create order 2");
        let order2 = created2["order"]["id"].as_str().expect("id").to_owned();
        let started = start_order(
            &store,
            &order2,
            StartOrderRequest {
                assignee: Some("李工".to_owned()),
            },
            "ops",
        )
        .expect("start order");
        assert_eq!(started["order"]["status"], "in_progress");
        assert_eq!(started["order"]["assignee"], "李工");
        assert!(started["order"]["started_at"].as_i64().is_some());
        assert_eq!(started["asset"]["status"], "maintenance");
        assert_eq!(started["audit_action"], "asset.order_started");
        let open_order = create_order(
            &store,
            "pump-ras",
            MaintenanceOrderRequest {
                title: "备件核对".to_owned(),
                notes: String::new(),
                priority: None,
                assignee: None,
                planned_hours: None,
            },
            "ops",
        )
        .expect("create open order while maintenance");
        let open_order_id = open_order["order"]["id"].as_str().expect("id").to_owned();
        let blocked = cancel_order(
            &store,
            &open_order_id,
            CancelOrderRequest {
                reason: "cancel".to_owned(),
            },
            "ops",
        )
        .expect_err("maintenance blocks cancel");
        assert_eq!(blocked.code, "ORDER_KEEPING_ASSET_IN_MAINTENANCE");
        let detail = asset_detail_payload(&store, "pump-ras").expect("detail");
        let in_progress_item = detail["orders"]
            .as_array()
            .expect("orders")
            .iter()
            .find(|item| item["id"] == order2.as_str())
            .expect("order 2 view");
        assert_eq!(in_progress_item["cancel_allowed"], false);

        let completed = complete_order(
            &store,
            &order2,
            CompleteOrderRequest {
                note: "换好".to_owned(),
                parts: Vec::new(),
            },
            "ops",
        )
        .expect("complete order 2");
        assert_eq!(completed["order"]["status"], "completed");
        assert!(completed["order"]["completed_at"].as_i64().is_some());
        assert_eq!(completed["released_asset"], false);
        let summary = list_assets_payload(&store).expect("summary");
        assert_eq!(summary["summary"]["in_progress_orders"], 0);
        assert_eq!(summary["summary"]["overdue_orders"], 0);
        let _ = complete_order(
            &store,
            &open_order_id,
            CompleteOrderRequest {
                note: "done".to_owned(),
                parts: Vec::new(),
            },
            "ops",
        )
        .expect("complete remaining order");
        let asset = store.get_asset("pump-ras").expect("get").expect("row");
        assert_eq!(asset.status, "running");
    }
}
