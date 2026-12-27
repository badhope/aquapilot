//! Offline deployment diagnostics for the `doctor` CLI command.
//!
//! Checks are deterministic and side-effect free: existing SQLite files are
//! opened read-only and model endpoints are not probed over the network (use
//! the running service's `/api/v1/ai/models` for a live probe). Secrets are
//! never included in the report — only whether a credential is configured.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::store::{normalized_sqlite_synchronous, verify_sqlite_integrity};

/// Snapshot of the process environment used for deterministic diagnostics.
#[derive(Debug, Clone, Default)]
pub struct DoctorEnv {
    pub tokens: Option<String>,
    pub api_token: Option<String>,
    pub rate_limit_per_min: Option<String>,
    pub sqlite_synchronous: Option<String>,
    pub local_model_url: Option<String>,
    pub local_model_name: Option<String>,
    pub local_model_api_key: Option<String>,
    pub ai_base_url: Option<String>,
    pub ai_model: Option<String>,
    pub ai_api_key: Option<String>,
    pub ai_max_tokens: Option<String>,
    pub gateway_config: Option<String>,
}

impl DoctorEnv {
    pub fn from_process() -> Self {
        let get = |name: &str| env::var(name).ok();
        Self {
            tokens: get("AQUAPILOT_TOKENS"),
            api_token: get("AQUAPILOT_API_TOKEN"),
            rate_limit_per_min: get("AQUAPILOT_RATE_LIMIT_PER_MIN"),
            sqlite_synchronous: get("AQUAPILOT_SQLITE_SYNCHRONOUS"),
            local_model_url: get("AQUAPILOT_LOCAL_MODEL_URL"),
            local_model_name: get("AQUAPILOT_LOCAL_MODEL_NAME"),
            local_model_api_key: get("AQUAPILOT_LOCAL_MODEL_API_KEY"),
            ai_base_url: get("AQUAPILOT_AI_BASE_URL"),
            ai_model: get("AQUAPILOT_AI_MODEL"),
            ai_api_key: get("AQUAPILOT_AI_API_KEY"),
            ai_max_tokens: get("AQUAPILOT_AI_MAX_TOKENS"),
            gateway_config: get("AQUAPILOT_GATEWAY_CONFIG"),
        }
    }
}

fn nonempty(value: &Option<String>) -> Option<String> {
    value
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

fn check(id: &str, status: &str, detail: impl Into<String>, data: Value) -> Value {
    json!({
        "id": id,
        "status": status,
        "detail": detail.into(),
        "data": data,
    })
}

fn sqlite_table_count(path: &Path) -> Option<i64> {
    let conn = rusqlite::Connection::open_with_flags(
        path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .ok()?;
    conn.query_row(
        "SELECT count(*) FROM sqlite_master WHERE type = 'table';",
        [],
        |row| row.get(0),
    )
    .ok()
}

fn database_check(db_path: &Path) -> Value {
    if !db_path.exists() {
        let parent = db_path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let parent_exists = parent.is_dir();
        let status = if parent_exists { "warn" } else { "fail" };
        let detail = if parent_exists {
            format!(
                "database {} does not exist yet; it will be created on first launch",
                db_path.display()
            )
        } else {
            format!(
                "database parent directory {} does not exist",
                parent.display()
            )
        };
        return check(
            "database",
            status,
            detail,
            json!({
                "path": db_path.display().to_string(),
                "exists": false,
                "parent_exists": parent_exists,
            }),
        );
    }
    let size_bytes = fs::metadata(db_path).map(|meta| meta.len()).unwrap_or(0);
    match verify_sqlite_integrity(db_path) {
        Ok(()) => check(
            "database",
            "pass",
            "database readable and SQLite integrity_check returned ok",
            json!({
                "path": db_path.display().to_string(),
                "exists": true,
                "size_bytes": size_bytes,
                "tables": sqlite_table_count(db_path).unwrap_or(0),
                "integrity": "ok",
            }),
        ),
        Err(error) => check(
            "database",
            "fail",
            format!("database integrity check failed: {error}"),
            json!({
                "path": db_path.display().to_string(),
                "exists": true,
                "size_bytes": size_bytes,
                "integrity": "failed",
            }),
        ),
    }
}

fn durability_check(env: &DoctorEnv) -> Value {
    match nonempty(&env.sqlite_synchronous) {
        None => check(
            "sqlite_durability",
            "pass",
            "AQUAPILOT_SQLITE_SYNCHRONOUS not set; using default normal (WAL)",
            json!({ "mode": "normal", "source": "default" }),
        ),
        Some(value)
            if matches!(
                value.to_ascii_lowercase().as_str(),
                "normal" | "full" | "extra"
            ) =>
        {
            let mode = normalized_sqlite_synchronous(Some(&value));
            check(
                "sqlite_durability",
                "pass",
                format!("SQLite synchronous mode configured as {mode}"),
                json!({ "mode": mode, "source": "AQUAPILOT_SQLITE_SYNCHRONOUS" }),
            )
        }
        Some(value) => check(
            "sqlite_durability",
            "warn",
            "AQUAPILOT_SQLITE_SYNCHRONOUS is invalid; falling back to normal",
            json!({ "mode": "normal", "source": "AQUAPILOT_SQLITE_SYNCHRONOUS", "configured": value }),
        ),
    }
}

fn auth_check(env: &DoctorEnv) -> Value {
    let mut valid_tokens = 0_usize;
    let mut malformed_entries = 0_usize;
    let mut unknown_role_entries = 0_usize;
    let mut roles: Vec<&'static str> = Vec::new();
    if let Some(raw) = env.tokens.as_deref() {
        for entry in raw
            .split(',')
            .map(str::trim)
            .filter(|entry| !entry.is_empty())
        {
            let mut parts = entry.splitn(2, ':');
            let token = parts.next().unwrap_or_default().trim();
            let role = parts.next().map(str::trim).filter(|role| !role.is_empty());
            if token.is_empty() {
                malformed_entries += 1;
                continue;
            }
            valid_tokens += 1;
            let normalized = match role.map(|value| value.to_ascii_lowercase()) {
                None => {
                    if !roles.contains(&"viewer") {
                        roles.push("viewer");
                    }
                    continue;
                }
                Some(value) => value,
            };
            let parsed = match normalized.as_str() {
                "viewer" | "read" => "viewer",
                "operator" | "write" => "operator",
                "admin" => "admin",
                _ => {
                    unknown_role_entries += 1;
                    "viewer"
                }
            };
            if !roles.contains(&parsed) {
                roles.push(parsed);
            }
        }
    }
    let legacy_admin = nonempty(&env.api_token).is_some();
    if legacy_admin {
        valid_tokens += 1;
        if !roles.contains(&"admin") {
            roles.push("admin");
        }
    }
    let rate_limit_valid = env
        .rate_limit_per_min
        .as_deref()
        .map(|value| value.trim().is_empty() || value.trim().parse::<u32>().is_ok())
        .unwrap_or(true);
    let rate_limit = env
        .rate_limit_per_min
        .as_deref()
        .and_then(|value| value.trim().parse::<u32>().ok())
        .unwrap_or(30);
    roles.sort_unstable();
    let enabled = valid_tokens > 0;
    let (status, detail) = if !enabled {
        (
            "warn",
            "bearer auth disabled (local development posture); configure AQUAPILOT_TOKENS or AQUAPILOT_API_TOKEN".to_owned(),
        )
    } else if malformed_entries > 0 || unknown_role_entries > 0 || !rate_limit_valid {
        (
            "warn",
            format!(
                "bearer auth enabled with RBAC, but some settings need review (malformed entries: {malformed_entries}, unknown roles: {unknown_role_entries}, rate limit valid: {rate_limit_valid})"
            ),
        )
    } else {
        (
            "pass",
            format!("bearer auth enabled with RBAC ({} token(s))", valid_tokens),
        )
    };
    check(
        "auth",
        status,
        detail,
        json!({
            "enabled": enabled,
            "tokens": valid_tokens,
            "roles": roles,
            "legacy_admin_token": legacy_admin,
            "malformed_entries": malformed_entries,
            "unknown_role_entries": unknown_role_entries,
            "rate_limit_per_minute": rate_limit,
            "rate_limit_valid": rate_limit_valid,
        }),
    )
}

fn ai_check(env: &DoctorEnv) -> Value {
    let local = nonempty(&env.local_model_url);
    let remote = nonempty(&env.ai_base_url);
    let (source, env_name) = if local.is_some() {
        ("local_model", "AQUAPILOT_LOCAL_MODEL_URL")
    } else if remote.is_some() {
        ("remote_model", "AQUAPILOT_AI_BASE_URL")
    } else {
        ("rules", "")
    };
    let model = if source == "local_model" {
        nonempty(&env.local_model_name)
    } else if source == "remote_model" {
        nonempty(&env.ai_model)
    } else {
        None
    }
    .unwrap_or_else(|| "auto".to_owned());
    let api_key_configured = if source == "local_model" {
        nonempty(&env.local_model_api_key).is_some()
    } else {
        nonempty(&env.ai_api_key).is_some()
    };
    let max_tokens_value = nonempty(&env.ai_max_tokens);
    let max_tokens_valid = max_tokens_value
        .as_deref()
        .map(|value| value.parse::<u32>().is_ok())
        .unwrap_or(true);
    let max_tokens = max_tokens_value
        .as_deref()
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(512)
        .clamp(32, 4096);
    let (status, detail) = match source {
        "local_model" if max_tokens_valid => (
            "pass",
            "local OpenAI-compatible model endpoint configured; no API key required".to_owned(),
        ),
        "local_model" => (
            "warn",
            "local model configured but AQUAPILOT_AI_MAX_TOKENS is not a valid integer".to_owned(),
        ),
        "remote_model" if api_key_configured && max_tokens_valid => (
            "pass",
            "remote model endpoint configured with API key".to_owned(),
        ),
        "remote_model" if !api_key_configured => (
            "warn",
            "remote model endpoint configured without AQUAPILOT_AI_API_KEY".to_owned(),
        ),
        "remote_model" => (
            "warn",
            "remote model configured but AQUAPILOT_AI_MAX_TOKENS is not a valid integer".to_owned(),
        ),
        _ => (
            "pass",
            "no model endpoint configured; deterministic local rules will be used".to_owned(),
        ),
    };
    check(
        "ai",
        status,
        detail,
        json!({
            "provider_kind": source,
            "endpoint_env": env_name,
            "model": model,
            "api_key_configured": api_key_configured,
            "max_tokens": max_tokens,
            "max_tokens_valid": max_tokens_valid,
            "network_probe": false,
        }),
    )
}

fn gateway_check(env: &DoctorEnv) -> Value {
    let Some(path) = nonempty(&env.gateway_config) else {
        return check(
            "gateway",
            "pass",
            "field gateway not configured (simulation / read-only posture)",
            json!({ "configured": false }),
        );
    };
    let path_buf = PathBuf::from(&path);
    match fs::read_to_string(&path_buf) {
        Ok(text) => match serde_json::from_str::<Value>(&text) {
            Ok(value) if value.is_object() => match crate::gateway::validate_config(&value) {
                Ok(validation) => check(
                    "gateway",
                    "pass",
                    "AQUAPILOT_GATEWAY_CONFIG present, valid JSON and gateway schema",
                    json!({
                        "configured": true,
                        "path": path,
                        "valid_json": true,
                        "schema_valid": true,
                        "adapters": validation["adapters"],
                    }),
                ),
                Err(error) => check(
                    "gateway",
                    "fail",
                    format!("AQUAPILOT_GATEWAY_CONFIG schema is invalid: {error}"),
                    json!({ "configured": true, "path": path, "valid_json": true, "schema_valid": false }),
                ),
            },
            Ok(_) => check(
                "gateway",
                "fail",
                "AQUAPILOT_GATEWAY_CONFIG JSON must be an object",
                json!({ "configured": true, "path": path, "valid_json": false, "schema_valid": false }),
            ),
            Err(error) => check(
                "gateway",
                "fail",
                format!("AQUAPILOT_GATEWAY_CONFIG is not valid JSON: {error}"),
                json!({ "configured": true, "path": path, "valid_json": false, "schema_valid": false }),
            ),
        },
        Err(error) => check(
            "gateway",
            "fail",
            format!("AQUAPILOT_GATEWAY_CONFIG cannot be read: {error}"),
            json!({ "configured": true, "path": path, "exists": false }),
        ),
    }
}

/// Build the offline doctor report for `db_path` and the current process env.
pub fn doctor_report(db_path: &Path) -> Value {
    doctor_report_with_env(db_path, &DoctorEnv::from_process())
}

/// Build the offline doctor report from an explicit environment snapshot.
pub fn doctor_report_with_env(db_path: &Path, env: &DoctorEnv) -> Value {
    let checks = vec![
        database_check(db_path),
        durability_check(env),
        auth_check(env),
        ai_check(env),
        gateway_check(env),
    ];
    let failed = checks
        .iter()
        .filter(|item| item["status"] == "fail")
        .count();
    let warnings = checks
        .iter()
        .filter(|item| item["status"] == "warn")
        .count();
    let passed = checks
        .iter()
        .filter(|item| item["status"] == "pass")
        .count();
    let (ok, status) = if failed > 0 {
        (false, "fail")
    } else if warnings > 0 {
        (true, "warn")
    } else {
        (true, "pass")
    };
    json!({
        "ok": ok,
        "status": status,
        "version": env!("CARGO_PKG_VERSION"),
        "summary": {
            "passed": passed,
            "warnings": warnings,
            "failed": failed,
            "total": checks.len(),
        },
        "checks": checks,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check_status<'a>(report: &'a Value, id: &str) -> &'a str {
        report["checks"]
            .as_array()
            .expect("checks array")
            .iter()
            .find(|item| item["id"] == id)
            .and_then(|item| item["status"].as_str())
            .expect("check id")
    }

    fn check_data<'a>(report: &'a Value, id: &str) -> &'a Value {
        &report["checks"]
            .as_array()
            .expect("checks array")
            .iter()
            .find(|item| item["id"] == id)
            .expect("check id")["data"]
    }

    #[test]
    fn doctor_reports_missing_database_without_failing_when_parent_exists() {
        let dir = std::env::temp_dir().join(format!("aquapilot-doctor-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).expect("dir");
        let report = doctor_report_with_env(&dir.join("missing.sqlite"), &DoctorEnv::default());
        assert_eq!(report["version"], env!("CARGO_PKG_VERSION"));
        assert_eq!(check_status(&report, "database"), "warn");
        let checks = report["checks"].as_array().expect("checks");
        let ids: Vec<&str> = checks
            .iter()
            .filter_map(|item| item["id"].as_str())
            .collect();
        assert_eq!(
            ids,
            vec!["database", "sqlite_durability", "auth", "ai", "gateway"]
        );
        let report = doctor_report(&dir.join("missing.sqlite"));
        assert!(report["checks"].as_array().is_some());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn doctor_accepts_live_database_and_flags_corrupt_file() {
        let dir =
            std::env::temp_dir().join(format!("aquapilot-doctor-live-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).expect("dir");
        let db = dir.join("live.sqlite");
        {
            let _store = crate::store::Store::open(&db, 2).expect("open store");
        }
        let report = doctor_report_with_env(&db, &DoctorEnv::default());
        assert_eq!(check_status(&report, "database"), "pass");
        let database = check_data(&report, "database");
        assert_eq!(database["integrity"], "ok");
        assert!(database["tables"].as_u64().unwrap_or(0) > 0);

        let corrupt = dir.join("corrupt.sqlite");
        fs::write(&corrupt, b"this is not a sqlite database").expect("write corrupt");
        let corrupt_report = doctor_report_with_env(&corrupt, &DoctorEnv::default());
        assert_eq!(check_status(&corrupt_report, "database"), "fail");
        assert_eq!(corrupt_report["ok"], false);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn doctor_auth_and_durability_checks_cover_warning_and_pass_paths() {
        let dir =
            std::env::temp_dir().join(format!("aquapilot-doctor-env-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).expect("dir");
        let db = dir.join("env.sqlite");
        let mut env = DoctorEnv {
            tokens: Some(
                "viewer-token:viewer, operator-token:write, mystery:unknown, no-role".to_owned(),
            ),
            rate_limit_per_min: Some("not-a-number".to_owned()),
            sqlite_synchronous: Some("FULL".to_owned()),
            ..DoctorEnv::default()
        };
        let report = doctor_report_with_env(&db, &env);
        assert_eq!(check_status(&report, "sqlite_durability"), "pass");
        assert_eq!(check_data(&report, "sqlite_durability")["mode"], "full");
        assert_eq!(check_status(&report, "auth"), "warn");
        assert_eq!(check_data(&report, "auth")["enabled"], true);
        assert_eq!(check_data(&report, "auth")["unknown_role_entries"], 1);
        assert_eq!(check_data(&report, "auth")["rate_limit_valid"], false);

        env.tokens = Some("admin-token:admin".to_owned());
        env.rate_limit_per_min = Some("120".to_owned());
        env.sqlite_synchronous = Some("bogus".to_owned());
        let report = doctor_report_with_env(&db, &env);
        assert_eq!(check_status(&report, "auth"), "pass");
        assert_eq!(check_data(&report, "auth")["roles"], json!(["admin"]));
        assert_eq!(check_status(&report, "sqlite_durability"), "warn");
        assert_eq!(
            check_data(&report, "sqlite_durability")["configured"],
            "bogus"
        );

        env.tokens = None;
        env.api_token = Some("legacy-admin".to_owned());
        env.rate_limit_per_min = None;
        env.sqlite_synchronous = None;
        let report = doctor_report_with_env(&db, &env);
        assert_eq!(check_status(&report, "auth"), "pass");
        assert_eq!(check_data(&report, "auth")["legacy_admin_token"], true);
        assert_eq!(check_data(&report, "auth")["roles"], json!(["admin"]));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn doctor_ai_and_gateway_checks_cover_local_remote_and_invalid_json() {
        let dir =
            std::env::temp_dir().join(format!("aquapilot-doctor-ai-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).expect("dir");
        let db = dir.join("ai.sqlite");
        let mut env = DoctorEnv::default();
        let mut report = doctor_report_with_env(&db, &env);
        assert_eq!(check_status(&report, "ai"), "pass");
        assert_eq!(check_data(&report, "ai")["provider_kind"], "rules");

        env.local_model_url = Some("http://127.0.0.1:11434".to_owned());
        env.local_model_name = Some("qwen2.5:7b".to_owned());
        env.ai_max_tokens = Some("not-int".to_owned());
        report = doctor_report_with_env(&db, &env);
        assert_eq!(check_status(&report, "ai"), "warn");
        assert_eq!(check_data(&report, "ai")["max_tokens_valid"], false);

        env.local_model_url = None;
        env.ai_base_url = Some("https://model.example/v1".to_owned());
        env.ai_model = Some("chat-model".to_owned());
        env.ai_max_tokens = Some("1024".to_owned());
        report = doctor_report_with_env(&db, &env);
        assert_eq!(check_status(&report, "ai"), "warn");
        assert_eq!(check_data(&report, "ai")["api_key_configured"], false);

        env.ai_api_key = Some("configured-key-placeholder".to_owned());
        report = doctor_report_with_env(&db, &env);
        assert_eq!(check_status(&report, "ai"), "pass");
        assert_eq!(check_data(&report, "ai")["provider_kind"], "remote_model");

        let gateway = dir.join("gateway.json");
        env.gateway_config = Some(gateway.display().to_string());
        report = doctor_report_with_env(&db, &env);
        assert_eq!(check_status(&report, "gateway"), "fail");
        assert_eq!(report["ok"], false);

        fs::write(&gateway, "[1,2,3]").expect("write array");
        report = doctor_report_with_env(&db, &env);
        assert_eq!(check_status(&report, "gateway"), "fail");

        fs::write(&gateway, "{not json").expect("write bad json");
        report = doctor_report_with_env(&db, &env);
        assert_eq!(check_status(&report, "gateway"), "fail");

        fs::write(&gateway, r#"{"gateways":[]}"#).expect("write object");
        report = doctor_report_with_env(&db, &env);
        assert_eq!(check_status(&report, "gateway"), "fail");

        fs::write(
            &gateway,
            r#"{"modbus":{"endpoint":"127.0.0.1:502","read":[{"register":1,"point_id":"aerobic.do"}]}}"#,
        )
        .expect("write valid modbus config");
        report = doctor_report_with_env(&db, &env);
        assert_eq!(check_status(&report, "gateway"), "pass");
        assert_eq!(check_data(&report, "gateway")["schema_valid"], true);
        let _ = fs::remove_dir_all(&dir);
    }
}
