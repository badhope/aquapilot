//! HTTP surface for the versioned experiment API.

use std::collections::HashMap;
use std::convert::Infallible;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use axum::body::Bytes;
use axum::extract::rejection::QueryRejection;
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::{header, HeaderMap, HeaderName, HeaderValue, StatusCode};
use axum::middleware;
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use futures_util::stream::{self, Stream};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use tower_http::compression::CompressionLayer;
use uuid::Uuid;

use crate::accounts::{self, LoginRequest, RegisterRequest, SESSION_TTL_SECONDS};
use crate::ai::AiProvider;
use crate::analysis::{analyze, daily_csv, weekly_csv};
use crate::assets;
use crate::automation::{spawn_decision_cycle, AutomationRequest};
use crate::benchmarks::benchmark_reports;
use crate::calibration::{
    baseline_drift_pct, AutoCalibrationRequest, CalibrationRequest, CALIBRATABLE,
};
use crate::data::{
    parse_dataset, parse_normalized, public_case_csv, synthetic_sample_csv, CsvImportRequest,
};
use crate::error::{ApiError, FieldError};
use crate::estimation::{self, EstimationRequest, METHOD as ESTIMATION_METHOD};
use crate::industrial::{IndustrialHub, WriteRequest};
use crate::metrics::prometheus_text;
use crate::ml::{self, MlDatasetRequest, MlRunRequest, SplitSpec};
use crate::openapi::openapi_document;
use crate::runner::{samples_csv, ExperimentRequest, Sample};
use crate::security::{bearer_token, role_forbidden, unauthorized, AuthContext, Role, Security};
use crate::standards::industrial_standards_report;
use crate::store::{
    to_api_error, CalibrationJobRecord, CancelOutcome, DatasetRecord, DecisionCycleRecord,
    DecisionStepRecord, EstimationRunRecord, ExperimentRecord, Store, StudyChildSpec, UserRecord,
};
use crate::study::{markdown_text, study_detail, study_report, StudyRequest};
use crate::watchdog::Watchdog;
use crate::workflow::{self, WorkflowRequest, WorkflowRunParams};
use aquapilot_domain::PlantTopology;
use aquapilot_engine::{CompiledPlant, EngineError};

#[derive(Clone)]
pub struct AppState {
    pub store: Store,
    pub industrial: IndustrialHub,
    pub ai: AiProvider,
    pub security: Security,
    pub watchdog: Watchdog,
    pub started: Arc<Instant>,
}

impl AppState {
    /// Resolve a presented bearer credential into role + optional local user.
    /// Static env tokens win over session tokens (ops can override a browser
    /// session by opening the Token dialog). Unknown/missing tokens return None.
    pub fn identity(&self, headers: &HeaderMap) -> Option<(Role, Option<UserRecord>)> {
        if !self.security.enabled() {
            return Some((Role::Admin, None));
        }
        if let Some(role) = self.security.role_of(headers) {
            return Some((role, None));
        }
        if self.security.accounts_enabled() {
            if let Some(token) = bearer_token(headers) {
                let digest = accounts::session_token_hash(token);
                if let Ok(Some(user)) = self.store.user_by_session(&digest, accounts::now_unix()) {
                    let role = Role::parse(&user.role).unwrap_or(Role::Operator);
                    return Some((role, Some(user)));
                }
            }
        }
        None
    }

    pub fn authorize(&self, headers: &HeaderMap, required: Role) -> Result<AuthContext, ApiError> {
        self.authorize_with_guest(headers, required, true)
    }

    /// Same as `authorize` but never falls back to the anonymous guest role.
    /// Used by read-only POST endpoints (AI explain/preview, topology validate)
    /// so a guest can read GET content but cannot consume compute endpoints.
    pub fn authorize_authenticated(
        &self,
        headers: &HeaderMap,
        required: Role,
    ) -> Result<AuthContext, ApiError> {
        self.authorize_with_guest(headers, required, false)
    }

    fn authorize_with_guest(
        &self,
        headers: &HeaderMap,
        required: Role,
        allow_guest: bool,
    ) -> Result<AuthContext, ApiError> {
        if !self.security.enabled() {
            return Ok(AuthContext {
                subject: "local-dev".to_owned(),
                rate_subject: "local-dev".to_owned(),
                role: Role::Admin,
            });
        }
        if self.security.role_of(headers).is_some() {
            return self.security.authorize(headers, required);
        }
        if self.security.accounts_enabled() {
            if let Some(token) = bearer_token(headers) {
                let digest = accounts::session_token_hash(token);
                if let Some(user) = self
                    .store
                    .user_by_session(&digest, accounts::now_unix())
                    .map_err(to_api_error)?
                {
                    let role = Role::parse(&user.role).unwrap_or(Role::Operator);
                    if role < required {
                        return Err(role_forbidden(required, role));
                    }
                    return Ok(AuthContext {
                        subject: format!("user:{}#{}", user.id, user.username),
                        rate_subject: format!("user:{}", user.id),
                        role,
                    });
                }
            }
        }
        if allow_guest && self.security.guest_read() && required == Role::Viewer {
            return Ok(AuthContext {
                subject: "guest".to_owned(),
                rate_subject: "guest".to_owned(),
                role: Role::Viewer,
            });
        }
        let detail = if self.security.accounts_enabled() {
            "请先登录或注册后再操作"
        } else {
            "missing or invalid bearer token"
        };
        Err(unauthorized(detail))
    }
}

pub fn build_router(store: Store) -> Router {
    build_router_with(store, Security::from_env(), None)
}

pub fn build_router_with(store: Store, security: Security, watchdog: Option<Watchdog>) -> Router {
    let industrial = IndustrialHub::new(store.clone());
    let ai = AiProvider::new(store.clone());
    let watchdog = watchdog.unwrap_or_else(|| Watchdog::new(store.clone()));
    let state = AppState {
        store,
        industrial,
        ai,
        security,
        watchdog,
        started: Arc::new(Instant::now()),
    };
    state.industrial.spawn_poller();
    Router::new()
        .route("/", get(index))
        .route("/api/health", get(health))
        .route("/api/auth-required", get(auth_required))
        .route("/api/metrics", get(metrics))
        .route("/api/openapi.json", get(openapi))
        .route("/api/v1/presets", get(presets))
        .route("/api/v1/auth/register", post(auth_register))
        .route("/api/v1/auth/login", post(auth_login))
        .route("/api/v1/auth/me", get(auth_me))
        .route("/api/v1/auth/logout", post(auth_logout))
        .route("/api/v1/assets", get(list_assets).post(create_asset))
        .route("/api/v1/assets/aas", get(export_assets_aas))
        .route("/api/v1/assets/aas/validate", post(validate_assets_aas))
        .route("/api/v1/assets/esd", post(plant_esd_control))
        .route("/api/v1/assets/{id}", get(get_asset))
        .route("/api/v1/assets/{id}/aas", get(get_asset_aas))
        .route("/api/v1/assets/{id}/transition", post(transition_asset))
        .route("/api/v1/assets/{id}/runtime", post(add_asset_runtime))
        .route("/api/v1/assets/{id}/orders", post(create_asset_order))
        .route("/api/v1/maintenance/orders", get(list_maintenance_orders))
        .route(
            "/api/v1/maintenance/orders/{id}/start",
            post(start_maintenance_order),
        )
        .route(
            "/api/v1/maintenance/orders/{id}/cancel",
            post(cancel_maintenance_order),
        )
        .route(
            "/api/v1/maintenance/orders/{id}/complete",
            post(complete_maintenance_order),
        )
        .route(
            "/api/v1/spare-parts",
            get(list_spare_parts).post(create_spare_part),
        )
        .route("/api/v1/spare-parts/{id}", get(get_spare_part))
        .route("/api/v1/spare-parts/{id}/adjust", post(adjust_spare_part))
        .route("/api/v1/industrial/points", get(industrial_points))
        .route("/api/v1/industrial/adapters", get(industrial_adapters))
        .route("/api/v1/industrial/write", post(industrial_write))
        .route("/api/v1/industrial/audit", get(industrial_audit))
        .route("/api/v1/watchdog", get(watchdog_status))
        .route("/api/v1/ai/explain", post(ai_explain))
        .route("/api/v1/ai/status", get(ai_status))
        .route("/api/v1/ai/models", get(ai_models))
        .route("/api/v1/ai/plan/preview", post(preview_ai_plan))
        .route(
            "/api/v1/ai/cycles",
            post(create_ai_cycle).get(list_ai_cycles),
        )
        .route("/api/v1/ai/cycles/{id}", get(get_ai_cycle))
        .route("/api/v1/mpc/solve", post(solve_mpc))
        .route("/api/v1/mpc/pareto", post(solve_mpc_pareto))
        .route("/api/v1/automation/field-state", get(field_state))
        .route("/api/v1/automation/field-control", post(field_control))
        .route(
            "/api/v1/automation/field-confirmations",
            get(list_field_confirmations),
        )
        .route(
            "/api/v1/automation/field-confirmations/{id}/confirm",
            post(confirm_field_confirmation),
        )
        .route(
            "/api/v1/automation/field-confirmations/{id}/reject",
            post(reject_field_confirmation),
        )
        .route(
            "/api/v1/autolab/runs",
            post(create_autolab_run).get(list_autolab_runs),
        )
        .route("/api/v1/autolab/runs/{id}", get(get_autolab_run))
        .route("/api/v1/knowledge/backfill", post(backfill_knowledge))
        .route("/api/v1/knowledge", get(list_knowledge))
        .route("/api/v1/knowledge/{id}", get(get_knowledge))
        .route("/api/v1/strategies", get(list_strategies))
        .route("/api/v1/strategies/{id}", get(get_strategy))
        .route("/api/v1/topologies/validate", post(validate_topology))
        .route(
            "/api/v1/experiments",
            post(create_experiment).get(list_experiments),
        )
        .route("/api/v1/experiments/{id}", get(get_experiment))
        .route("/api/v1/experiments/{id}/cancel", post(cancel_experiment))
        .route("/api/v1/experiments/{id}/events", get(stream_experiment))
        .route("/api/v1/experiments/{id}/samples.csv", get(get_samples_csv))
        .route("/api/v1/experiments/{id}/daily.csv", get(get_daily_csv))
        .route("/api/v1/experiments/{id}/weekly.csv", get(get_weekly_csv))
        .route(
            "/api/v1/experiments/{id}/report.md",
            get(get_report_markdown),
        )
        .route("/api/v1/studies", post(create_study).get(list_studies))
        .route("/api/v1/studies/{id}", get(get_study))
        .route("/api/v1/studies/{id}/cancel", post(cancel_study))
        .route("/api/v1/studies/{id}/report.md", get(get_study_report))
        .route("/api/v1/benchmarks", get(get_benchmarks))
        .route(
            "/api/v1/standards/industrial",
            get(get_industrial_standards),
        )
        .route("/api/v1/datasets", post(import_dataset).get(list_datasets))
        .route("/api/v1/datasets/sample", get(get_sample_dataset))
        .route("/api/v1/datasets/public", get(get_public_dataset))
        .route("/api/v1/datasets/{id}", get(get_dataset))
        .route("/api/v1/ml/device", get(get_ml_device))
        .route("/api/v1/ml/drift", post(ml_drift_report))
        .route("/api/v1/ml/cv", post(ml_cv_folds))
        .route(
            "/api/v1/ml/datasets",
            get(list_ml_datasets).post(create_ml_dataset),
        )
        .route("/api/v1/ml/datasets/{id}", get(get_ml_dataset))
        .route("/api/v1/ml/datasets/{id}/csv", get(download_ml_dataset_csv))
        .route("/api/v1/ml/datasets/{id}/split", post(preview_ml_split))
        .route("/api/v1/ml/runs", get(list_ml_runs).post(create_ml_run))
        .route("/api/v1/ml/runs/{id}", get(get_ml_run))
        .route("/api/v1/ml/runs/{id}/report.md", get(get_ml_run_report))
        .route(
            "/api/v1/ml/runs/{id}/model-card",
            get(get_ml_run_model_card),
        )
        .route("/api/v1/ml/runs/{id}/predict", post(predict_ml_run))
        .route("/api/v1/ml/runs/{id}/promote", post(promote_ml_run))
        .route(
            "/api/v1/workflows",
            get(list_workflows).post(create_workflow),
        )
        .route("/api/v1/workflows/templates", get(get_workflow_templates))
        .route(
            "/api/v1/workflows/{id}",
            get(get_workflow)
                .put(update_workflow)
                .delete(delete_workflow),
        )
        .route("/api/v1/workflows/{id}/run", post(run_workflow))
        .route("/api/v1/workflow-runs", get(list_workflow_runs))
        .route("/api/v1/workflow-runs/{id}", get(get_workflow_run))
        .route(
            "/api/v1/calibrations",
            post(create_calibration).get(list_calibrations),
        )
        .route("/api/v1/calibrations/auto", post(auto_calibration))
        .route("/api/v1/calibrations/{id}", get(get_calibration))
        .route("/api/v1/calibrations/{id}/cancel", post(cancel_calibration))
        .route(
            "/api/v1/estimation/runs",
            post(create_estimation_run).get(list_estimation_runs),
        )
        .route("/api/v1/estimation/runs/{id}", get(get_estimation_run))
        .fallback(not_found)
        .layer(DefaultBodyLimit::max(64 * 1024))
        .layer(middleware::map_response(map_http_errors))
        // Outermost response mapper: security headers also cover 404/405/413
        // problem responses synthesized above.
        .layer(middleware::map_response(security_headers))
        // Gzip negotiates via Accept-Encoding; tower-http's default predicate
        // skips SSE (`text/event-stream`), images, gRPC and bodies smaller
        // than 32 bytes, and adds `Vary: accept-encoding`.
        .layer(CompressionLayer::new().gzip(true))
        .with_state(state)
}

async fn security_headers(mut response: Response) -> Response {
    let headers = response.headers_mut();
    headers
        .entry(HeaderName::from_static("x-content-type-options"))
        .or_insert(HeaderValue::from_static("nosniff"));
    headers
        .entry(HeaderName::from_static("x-frame-options"))
        .or_insert(HeaderValue::from_static("DENY"));
    headers
        .entry(HeaderName::from_static("referrer-policy"))
        .or_insert(HeaderValue::from_static("no-referrer"));
    headers
        .entry(HeaderName::from_static("permissions-policy"))
        .or_insert(HeaderValue::from_static(
            "camera=(), microphone=(), geolocation=()",
        ));
    response
}

async fn map_http_errors(response: Response) -> Response {
    let status = response.status();
    let content_type = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("");
    if content_type.starts_with("application/problem+json") {
        return response;
    }
    if status == StatusCode::PAYLOAD_TOO_LARGE {
        return ApiError::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            "PAYLOAD_TOO_LARGE",
            "Request body too large",
            "request body exceeds the 64 KiB limit",
        )
        .into_response();
    }
    if status == StatusCode::METHOD_NOT_ALLOWED {
        let allow = response.headers().get(header::ALLOW).cloned();
        let mut problem = ApiError::new(
            StatusCode::METHOD_NOT_ALLOWED,
            "METHOD_NOT_ALLOWED",
            "Method not allowed",
            "the route exists but does not support this HTTP method",
        )
        .into_response();
        if let Some(value) = allow {
            problem.headers_mut().insert(header::ALLOW, value);
        }
        return problem;
    }
    if status == StatusCode::UNSUPPORTED_MEDIA_TYPE {
        return ApiError::new(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "UNSUPPORTED_MEDIA_TYPE",
            "Unsupported media type",
            "Content-Type must be application/json",
        )
        .into_response();
    }
    if status == StatusCode::BAD_REQUEST && content_type.starts_with("text/plain") {
        return ApiError::new(
            StatusCode::BAD_REQUEST,
            "MALFORMED_JSON",
            "Malformed JSON",
            "request body is not valid JSON",
        )
        .into_response();
    }
    if status == StatusCode::UNPROCESSABLE_ENTITY && content_type.starts_with("text/plain") {
        return ApiError::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            "INVALID_REQUEST_BODY",
            "Request body does not match schema",
            "request body is valid JSON but does not match the route schema",
        )
        .into_response();
    }
    response
}

fn parse_request_json<T: DeserializeOwned>(body: &[u8], label: &str) -> Result<T, ApiError> {
    serde_json::from_slice(body).map_err(|error| {
        if matches!(error.classify(), serde_json::error::Category::Data) {
            ApiError::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                "INVALID_REQUEST_BODY",
                "Request body does not match schema",
                format!("{label}: {error}"),
            )
        } else {
            ApiError::new(
                StatusCode::BAD_REQUEST,
                "MALFORMED_JSON",
                "Malformed JSON",
                format!("{label}: {error}"),
            )
        }
    })
}

async fn health(State(state): State<AppState>) -> impl IntoResponse {
    let (active, storage_error) = match state.store.active_count() {
        Ok(active) => (json!(active), Value::Null),
        Err(error) => (Value::Null, json!(error.to_string())),
    };
    let mut watchdog = state.watchdog.snapshot();
    let watchdog_healthy = watchdog.get("healthy").and_then(Value::as_bool);
    let watchdog_age = watchdog
        .get("checked_at")
        .and_then(Value::as_u64)
        .map(|checked| {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|now| now.as_secs().saturating_sub(checked))
                .unwrap_or(0)
        });
    // A live watchdog checks every five seconds. A snapshot that stopped
    // advancing means the watchdog thread itself is gone; do not keep
    // reporting the last "healthy" value forever.
    // No checked_at means the watchdog has never produced evidence. Do not
    // treat missing evidence as fresh; a brand-new service may briefly report
    // degraded until the first five-second check completes.
    let watchdog_fresh = watchdog_age.map(|age| age <= 30).unwrap_or(false);
    if let Some(object) = watchdog.as_object_mut() {
        object.insert("fresh".to_owned(), json!(watchdog_fresh));
        if !watchdog_fresh {
            object.insert(
                "warning".to_owned(),
                json!(match watchdog_age {
                    Some(age) => format!("watchdog has not checked for {age} s"),
                    None => "watchdog has not checked yet".to_owned(),
                }),
            );
        }
    }
    let healthy = storage_error.is_null() && watchdog_healthy == Some(true) && watchdog_fresh;
    let uptime = state.started.elapsed();
    Json(json!({
        "ok": healthy,
        "status": if healthy { "ok" } else { "degraded" },
        "version": env!("CARGO_PKG_VERSION"),
        "uptime_seconds": uptime.as_secs_f64(),
        "queue": {
            "active": active,
            "capacity": state.store.capacity(),
            "error": storage_error
        },
        "persistence": "sqlite",
        "sqlite_synchronous": crate::store::configured_sqlite_synchronous(),
        "watchdog": watchdog,
        "auth": { "enabled": state.security.enabled(), "mode": if state.security.enabled() { "bearer+rbac" } else { "local-dev" } },
    }))
}

async fn auth_required(State(state): State<AppState>, headers: HeaderMap) -> Json<Value> {
    let required = state.security.enabled();
    let identity = if required {
        state.identity(&headers)
    } else {
        None
    };
    // 鉴权开启时把当前身份的角色一并告诉浏览器，前端据此隐藏/禁用当前角色
    // 做不到的操作；启用游客只读时未知/缺失 Token 返回 guest，否则为 null。
    let role = if !required {
        Some(Role::Admin.as_str())
    } else if let Some((role, _)) = identity.as_ref() {
        Some(role.as_str())
    } else if state.security.guest_read() {
        Some("guest")
    } else {
        None
    };
    let user = identity
        .as_ref()
        .and_then(|(_, user)| user.as_ref())
        .map(accounts::public_user);
    Json(json!({
        "required": required,
        "role": role,
        "accounts_enabled": state.security.accounts_enabled(),
        "registration_enabled": state.security.registration_enabled(),
        "guest_read": state.security.guest_read(),
        "user": user,
    }))
}

async fn auth_register(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    check_json_content_type(&headers)?;
    if !state.security.registration_enabled() {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "REGISTRATION_DISABLED",
            "Registration disabled",
            "当前站点暂未开放注册",
        ));
    }
    state.security.check_rate("auth:register")?;
    let request: RegisterRequest = parse_request_json(&body, "register request")?;
    let valid = accounts::validate_register(request)?;
    let password_hash =
        tokio::task::spawn_blocking(move || accounts::hash_password(&valid.password))
            .await
            .map_err(|_| ApiError::internal("PASSWORD_HASH_FAILED", "could not hash password"))??;
    let user_id = Uuid::new_v4().to_string();
    let initial = state
        .store
        .create_user(
            &user_id,
            &valid.username,
            &valid.email,
            &password_hash,
            "operator",
        )
        .map_err(to_api_error)?;
    let (token, digest) = accounts::new_session_token();
    let now = accounts::now_unix();
    let expires_at = now + SESSION_TTL_SECONDS;
    state
        .store
        .create_user_session(&digest, &initial.id, expires_at)
        .map_err(to_api_error)?;
    let _ = state.store.touch_last_login(&initial.id, now);
    let mut user = initial;
    user.last_login_at = Some(now);
    let _ = state.store.append_audit(
        "auth.register",
        &format!("user:{}", user.username),
        &user.username,
        None,
        None,
        "local account registered",
    );
    tracing::info!(username = %user.username, user_id = %user.id, "local account registered");
    Ok((
        StatusCode::CREATED,
        Json(json!({
            "token": token,
            "expires_at": expires_at,
            "user": accounts::public_user(&user),
        })),
    ))
}

async fn auth_login(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    check_json_content_type(&headers)?;
    let request: LoginRequest = parse_request_json(&body, "login request")?;
    let (identifier, password) = accounts::validate_login(request)?;
    state
        .security
        .check_rate(&format!("auth:login:{}", identifier.to_ascii_lowercase()))?;
    let user = state
        .store
        .find_user_by_identifier(&identifier)
        .map_err(to_api_error)?
        .ok_or_else(accounts::invalid_credentials)?;
    let stored_hash = user.password_hash.clone();
    let valid =
        tokio::task::spawn_blocking(move || accounts::verify_password(&password, &stored_hash))
            .await
            .unwrap_or(false);
    if !valid {
        return Err(accounts::invalid_credentials());
    }
    let (token, digest) = accounts::new_session_token();
    let now = accounts::now_unix();
    let expires_at = now + SESSION_TTL_SECONDS;
    state
        .store
        .create_user_session(&digest, &user.id, expires_at)
        .map_err(to_api_error)?;
    let _ = state.store.touch_last_login(&user.id, now);
    let mut user = user;
    user.last_login_at = Some(now);
    let _ = state.store.append_audit(
        "auth.login",
        &format!("user:{}", user.username),
        &user.username,
        None,
        None,
        "local account login",
    );
    Ok(Json(json!({
        "token": token,
        "expires_at": expires_at,
        "user": accounts::public_user(&user),
    })))
}

async fn auth_me(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let auth = state.authorize_authenticated(&headers, Role::Viewer)?;
    let user = state
        .identity(&headers)
        .and_then(|(_, user)| user)
        .map(|user| accounts::public_user(&user));
    Ok(Json(json!({
        "role": auth.role.as_str(),
        "subject": auth.subject,
        "user": user,
    })))
}

async fn auth_logout(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let Some(token) = bearer_token(&headers) else {
        return Err(unauthorized("missing bearer token"));
    };
    // Static env tokens are not sessions; logging out only revokes local
    // account sessions. Always answer 200 so a stale browser can clear itself.
    let digest = accounts::session_token_hash(token);
    let revoked = state
        .store
        .delete_user_session(&digest)
        .map_err(to_api_error)?;
    Ok(Json(json!({"ok": true, "revoked": revoked})))
}

async fn openapi() -> Json<Value> {
    // The contract is compiled into the binary and immutable per process; build
    // the large JSON tree once instead of re-allocating ~1k lines per request.
    static CACHE: OnceLock<Value> = OnceLock::new();
    Json(CACHE.get_or_init(openapi_document).clone())
}

#[derive(Debug, serde::Deserialize)]
struct MlDriftRequest {
    expected: Vec<f64>,
    actual: Vec<f64>,
}

async fn ml_drift_report(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    check_json_content_type(&headers)?;
    let auth = state.authorize(&headers, Role::Viewer)?;
    state.security.check_rate(&auth.rate_subject)?;
    let request: MlDriftRequest = parse_request_json(&body, "ML drift request")?;
    if request.expected.is_empty() || request.actual.is_empty() {
        return Err(ApiError::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            "INVALID_REQUEST_BODY",
            "expected and actual must be non-empty arrays",
            "drift arrays must contain at least one finite number",
        ));
    }
    if request.expected.len() > 20_000 || request.actual.len() > 20_000 {
        return Err(ApiError::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            "INVALID_REQUEST_BODY",
            "expected and actual arrays must not exceed 20000 values",
            "drift array too large",
        ));
    }
    let report =
        crate::mlops::drift_report(&request.expected, &request.actual).map_err(|detail| {
            ApiError::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                "INVALID_REQUEST_BODY",
                "drift inputs must be finite numbers",
                detail,
            )
        })?;
    Ok(Json(json!(report)))
}

#[derive(Debug, serde::Deserialize)]
struct MlCvRequest {
    n: usize,
    k: usize,
    #[serde(default)]
    seed: u64,
    #[serde(default)]
    labels: Option<Vec<usize>>,
    #[serde(default)]
    strategy: Option<String>,
}

async fn ml_cv_folds(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    check_json_content_type(&headers)?;
    let auth = state.authorize(&headers, Role::Viewer)?;
    state.security.check_rate(&auth.rate_subject)?;
    let request: MlCvRequest = parse_request_json(&body, "ML CV request")?;
    if request.n == 0 || request.n > 10_000 {
        return Err(ApiError::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            "INVALID_REQUEST_BODY",
            "n must be within 1..=10000",
            "invalid CV sample count",
        ));
    }
    if let Some(labels) = &request.labels {
        if labels.len() != request.n {
            return Err(ApiError::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                "INVALID_REQUEST_BODY",
                "labels length must equal n",
                "labels/sample count mismatch",
            ));
        }
    }
    let strategy = request.strategy.as_deref().unwrap_or("kfold");
    let folds = match strategy {
        "kfold" => crate::mlops::kfold_indices(request.n, request.k, request.seed),
        "stratified" => {
            let labels = request.labels.as_deref().ok_or_else(|| {
                ApiError::new(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    "INVALID_REQUEST_BODY",
                    "stratified strategy requires labels",
                    "missing labels for stratified k-fold",
                )
            })?;
            crate::mlops::stratified_kfold_indices(labels, request.k, request.seed)
        }
        "time_series" => crate::mlops::time_series_folds(request.n, request.k),
        other => {
            return Err(ApiError::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                "INVALID_REQUEST_BODY",
                "strategy must be kfold, stratified, or time_series",
                format!("unknown CV strategy {other}"),
            ))
        }
    }
    .map_err(|detail| {
        ApiError::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            "INVALID_REQUEST_BODY",
            "invalid CV parameters",
            detail,
        )
    })?;
    Ok(Json(
        json!({"strategy": strategy, "n": request.n, "k": request.k, "seed": request.seed, "folds": folds}),
    ))
}

async fn list_assets(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    Ok(Json(assets::list_assets_payload(&state.store)?))
}

async fn get_asset(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    Ok(Json(assets::asset_detail_payload(&state.store, &id)?))
}

async fn export_assets_aas(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    let records = state.store.list_assets().map_err(to_api_error)?;
    Ok(Json(crate::aas::export_bundle(&records)))
}

async fn validate_assets_aas(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    check_json_content_type(&headers)?;
    state.authorize(&headers, Role::Viewer)?;
    let value: Value = parse_request_json(&body, "AAS bundle").map_err(|_| {
        ApiError::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            "INVALID_AAS_BUNDLE",
            "AAS bundle must be a JSON object",
            "could not parse AAS bundle JSON",
        )
    })?;
    match crate::aas::parse_bundle(&value) {
        Ok(assets) => Ok(Json(
            json!({"valid": true, "count": assets.len(), "assets": assets}),
        )),
        Err(detail) => Ok(Json(json!({"valid": false, "count": 0, "error": detail}))),
    }
}

async fn get_asset_aas(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    let record = state
        .store
        .get_asset(&id)
        .map_err(to_api_error)?
        .ok_or_else(|| ApiError::not_found(format!("asset `{id}` not found")))?;
    Ok(Json(crate::aas::asset_shell(&record)))
}

async fn create_asset(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, ApiError> {
    check_json_content_type(&headers)?;
    let auth = state.authorize(&headers, Role::Operator)?;
    state.security.check_rate(&auth.rate_subject)?;
    let request: assets::RegisterAssetRequest =
        parse_request_json(&body, "asset register request")?;
    let known_points: Vec<String> = state
        .industrial
        .points()
        .into_iter()
        .map(|point| point.id)
        .collect();
    let created = assets::register_asset(&state.store, request, &auth.subject, &known_points)?;
    let id = created["asset"]["id"].as_str().unwrap_or_default();
    let location = HeaderValue::from_str(&format!("/api/v1/assets/{id}"))
        .map_err(|_| ApiError::internal("INVALID_LOCATION", "could not build asset location"))?;
    let mut headers = HeaderMap::new();
    headers.insert(header::LOCATION, location);
    Ok((StatusCode::CREATED, headers, Json(created)).into_response())
}

async fn transition_asset(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    check_json_content_type(&headers)?;
    let auth = state.authorize(&headers, Role::Operator)?;
    state.security.check_rate(&auth.rate_subject)?;
    let request: assets::AssetTransitionRequest =
        parse_request_json(&body, "asset transition request")?;
    Ok(Json(assets::transition_asset(
        &state.store,
        &id,
        request,
        &auth.subject,
    )?))
}

async fn plant_esd_control(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    check_json_content_type(&headers)?;
    let auth = state.authorize(&headers, Role::Operator)?;
    state.security.check_rate(&auth.rate_subject)?;
    let request: assets::PlantEsdRequest = parse_request_json(&body, "plant ESD request")?;
    Ok(Json(assets::plant_esd(
        &state.store,
        request,
        &auth.subject,
    )?))
}

async fn add_asset_runtime(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    check_json_content_type(&headers)?;
    let auth = state.authorize(&headers, Role::Operator)?;
    state.security.check_rate(&auth.rate_subject)?;
    let request: assets::AssetRuntimeRequest = parse_request_json(&body, "asset runtime request")?;
    Ok(Json(assets::add_runtime(
        &state.store,
        &id,
        request,
        &auth.subject,
    )?))
}

async fn create_asset_order(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Bytes,
) -> Result<Response, ApiError> {
    check_json_content_type(&headers)?;
    let auth = state.authorize(&headers, Role::Operator)?;
    state.security.check_rate(&auth.rate_subject)?;
    let request: assets::MaintenanceOrderRequest =
        parse_request_json(&body, "maintenance order request")?;
    let created = assets::create_order(&state.store, &id, request, &auth.subject)?;
    let order_id = created["order"]["id"].as_str().unwrap_or_default();
    let location = HeaderValue::from_str(&format!("/api/v1/maintenance/orders/{order_id}"))
        .map_err(|_| ApiError::internal("INVALID_LOCATION", "could not build order location"))?;
    let mut headers = HeaderMap::new();
    headers.insert(header::LOCATION, location);
    Ok((StatusCode::CREATED, headers, Json(created)).into_response())
}

#[derive(Debug, Deserialize)]
struct MaintenanceOrdersQuery {
    #[serde(default)]
    asset_id: Option<String>,
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    limit: Option<usize>,
}

async fn list_maintenance_orders(
    State(state): State<AppState>,
    headers: HeaderMap,
    query: Result<Query<MaintenanceOrdersQuery>, QueryRejection>,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    let query = parse_query(query)?;
    let limit = bounded_limit(query.limit, 100)?;
    Ok(Json(assets::list_orders_payload(
        &state.store,
        query.asset_id.as_deref(),
        query.status.as_deref(),
        limit,
    )?))
}

async fn start_maintenance_order(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    check_json_content_type(&headers)?;
    let auth = state.authorize(&headers, Role::Operator)?;
    state.security.check_rate(&auth.rate_subject)?;
    let request: assets::StartOrderRequest =
        parse_request_json(&body, "maintenance start request")?;
    Ok(Json(assets::start_order(
        &state.store,
        &id,
        request,
        &auth.subject,
    )?))
}

async fn cancel_maintenance_order(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    check_json_content_type(&headers)?;
    let auth = state.authorize(&headers, Role::Operator)?;
    state.security.check_rate(&auth.rate_subject)?;
    let request: assets::CancelOrderRequest =
        parse_request_json(&body, "maintenance cancel request")?;
    Ok(Json(assets::cancel_order(
        &state.store,
        &id,
        request,
        &auth.subject,
    )?))
}

async fn complete_maintenance_order(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    check_json_content_type(&headers)?;
    let auth = state.authorize(&headers, Role::Operator)?;
    state.security.check_rate(&auth.rate_subject)?;
    let request: assets::CompleteOrderRequest =
        parse_request_json(&body, "maintenance complete request")?;
    Ok(Json(assets::complete_order(
        &state.store,
        &id,
        request,
        &auth.subject,
    )?))
}

async fn list_spare_parts(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    Ok(Json(assets::list_spare_parts_payload(&state.store)?))
}

async fn get_spare_part(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    Ok(Json(assets::spare_part_detail_payload(&state.store, &id)?))
}

async fn create_spare_part(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, ApiError> {
    check_json_content_type(&headers)?;
    let auth = state.authorize(&headers, Role::Operator)?;
    state.security.check_rate(&auth.rate_subject)?;
    let request: assets::RegisterSparePartRequest =
        parse_request_json(&body, "spare part register request")?;
    let created = assets::register_spare_part(&state.store, request, &auth.subject)?;
    let id = created["part"]["id"].as_str().unwrap_or_default();
    let location = HeaderValue::from_str(&format!("/api/v1/spare-parts/{id}")).map_err(|_| {
        ApiError::internal("INVALID_LOCATION", "could not build spare part location")
    })?;
    let mut headers = HeaderMap::new();
    headers.insert(header::LOCATION, location);
    Ok((StatusCode::CREATED, headers, Json(created)).into_response())
}

async fn adjust_spare_part(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    check_json_content_type(&headers)?;
    let auth = state.authorize(&headers, Role::Operator)?;
    state.security.check_rate(&auth.rate_subject)?;
    let request: assets::AdjustSparePartRequest =
        parse_request_json(&body, "spare part adjust request")?;
    Ok(Json(assets::adjust_spare_part(
        &state.store,
        &id,
        request,
        &auth.subject,
    )?))
}

async fn industrial_points(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    Ok(Json(json!({ "points": state.industrial.points() })))
}

async fn industrial_adapters(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    Ok(Json(state.industrial.adapters()))
}

#[derive(Debug, Deserialize)]
struct AuditQuery {
    limit: Option<usize>,
}

fn parse_cursor(raw: &str) -> Result<(i64, String), ApiError> {
    let (created, id) = raw.split_once(':').ok_or_else(|| {
        ApiError::bad_request(
            "INVALID_CURSOR",
            "cursor must be a pagination token returned by the previous page",
        )
    })?;
    let created = created.parse::<i64>().map_err(|_| {
        ApiError::bad_request(
            "INVALID_CURSOR",
            "cursor must be a pagination token returned by the previous page",
        )
    })?;
    if id.is_empty()
        || id.len() > 128
        || id
            .chars()
            .any(|character| !(character.is_ascii_alphanumeric() || matches!(character, '-' | '_')))
    {
        return Err(ApiError::bad_request(
            "INVALID_CURSOR",
            "cursor must be a pagination token returned by the previous page",
        ));
    }
    Ok((created, id.to_owned()))
}

fn parse_query<T>(query: Result<Query<T>, QueryRejection>) -> Result<T, ApiError> {
    query
        .map(|Query(value)| value)
        .map_err(|_| ApiError::bad_request("INVALID_QUERY", "query parameters are invalid"))
}

fn bounded_limit(value: Option<usize>, maximum: usize) -> Result<usize, ApiError> {
    match value {
        None => Ok(20),
        Some(0) => Err(ApiError::bad_request(
            "INVALID_LIMIT",
            format!("limit must be between 1 and {maximum}"),
        )),
        Some(value) if value > maximum => Err(ApiError::bad_request(
            "INVALID_LIMIT",
            format!("limit must be between 1 and {maximum}"),
        )),
        Some(value) => Ok(value),
    }
}

async fn industrial_write(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    check_json_content_type(&headers)?;
    // Authorize before deserializing a failed request body: an unauthenticated
    // caller must not learn schema details or force topology/schema work.
    let auth = state.authorize(&headers, Role::Operator)?;
    state.security.check_rate(&auth.rate_subject)?;
    let request: WriteRequest = parse_request_json(&body, "industrial write")?;
    let value = state.industrial.write(request, &auth.subject).await?;
    Ok((StatusCode::CREATED, Json(value)))
}

async fn industrial_audit(
    State(state): State<AppState>,
    headers: HeaderMap,
    query: Result<Query<AuditQuery>, QueryRejection>,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Admin)?;
    let query = parse_query(query)?;
    let limit = bounded_limit(query.limit, 200)?;
    Ok(Json(json!({ "records": state.industrial.audit(limit)? })))
}

async fn watchdog_status(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    Ok(Json(state.watchdog.snapshot()))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AiExplainRequest {
    experiment_id: String,
    #[serde(default)]
    question: String,
}

async fn ai_status(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    Ok(Json(state.ai.status()))
}

async fn ai_models(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    let ai = state.ai.clone();
    let payload = tokio::task::spawn_blocking(move || ai.models_payload())
        .await
        .map_err(|error| {
            ApiError::internal(
                "AI_PROBE_FAILED",
                format!("model probe task failed: {error}"),
            )
        })?;
    Ok(Json(payload))
}

async fn ai_explain(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    check_json_content_type(&headers)?;
    let auth = state.authorize_authenticated(&headers, Role::Viewer)?;
    state.security.check_rate(&auth.rate_subject)?;
    let request: AiExplainRequest = parse_request_json(&body, "ai explain request")?;
    let mut errors = Vec::new();
    if request.experiment_id.trim().is_empty() {
        errors.push(FieldError {
            field: "experiment_id".to_owned(),
            code: "REQUIRED".to_owned(),
            detail: "experiment_id must not be empty".to_owned(),
        });
    }
    if request.question.chars().count() > 500 {
        errors.push(FieldError {
            field: "question".to_owned(),
            code: "LENGTH".to_owned(),
            detail: "question must be at most 500 characters".to_owned(),
        });
    }
    if !errors.is_empty() {
        return Err(ApiError::invalid_request(errors));
    }
    let ai = state.ai.clone();
    let experiment_id = request.experiment_id.trim().to_owned();
    let question = request.question.clone();
    let actor = auth.subject.clone();
    // `ureq` is blocking. Keep a slow remote model or a hanging TCP connect off
    // the Tokio worker threads so health checks and queue reads stay responsive.
    let value = tokio::task::spawn_blocking(move || ai.explain(&experiment_id, &question, &actor))
        .await
        .map_err(|error| {
            ApiError::internal(
                "AI_TASK_FAILED",
                format!("AI explanation task failed: {error}"),
            )
        })??;
    Ok(Json(value))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AiCycleListQuery {
    limit: Option<usize>,
}

fn now_seconds() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or_default()
}

fn parse_optional_json(raw: &Option<String>) -> Value {
    match raw {
        Some(text) => serde_json::from_str(text).unwrap_or_else(|_| Value::String(text.clone())),
        None => Value::Null,
    }
}

fn decision_cycle_view(record: &DecisionCycleRecord) -> Value {
    json!({
        "id": record.id,
        "name": record.name,
        "mode": record.mode,
        "status": record.status,
        "provider": record.provider,
        "model": record.model,
        "degraded": record.degraded,
        "cycles_requested": record.cycles_requested,
        "cycles_completed": record.cycles_completed,
        "created_at": record.created_at,
        "updated_at": record.updated_at,
        "request": parse_optional_json(&Some(record.request_json.clone())),
        "summary": parse_optional_json(&record.summary_json),
        "error": record.error,
    })
}

fn decision_step_view(step: &DecisionStepRecord) -> Value {
    json!({
        "id": step.id,
        "cycle": step.cycle_index,
        "stage": step.stage,
        "status": step.status,
        "action": parse_optional_json(&step.action_json),
        "evidence": parse_optional_json(&step.evidence_json),
        "reason": step.reason,
        "created_at": step.created_at,
    })
}

fn field_state_view(record: &crate::store::FieldStateRecord, hub: &IndustrialHub) -> Value {
    json!({
        "emergency_stop": record.emergency_stop,
        "policy": record.policy,
        "actor": record.actor,
        "reason": record.reason,
        "updated_at": record.updated_at,
        "allowed_policies": crate::field::FieldExecutionPolicy::ALL
            .iter()
            .map(|policy| json!({"value": policy.as_str(), "label": policy.label()}))
            .collect::<Vec<_>>(),
        "gateway": {
            "simulated": !hub.real_configured(),
            "real_configured": hub.real_configured(),
            "note": if hub.real_configured() {
                "真实网关配置已加载；写入仍受白名单/联锁/限速/两阶段审计/回滚约束"
            } else {
                "模拟适配网关（未接现场）：只更新服务内点镜像并写审计链，不连接真实 PLC"
            },
        },
        "mappings": crate::field::mapping_summary(),
    })
}

fn field_state_payload(
    store: &crate::store::Store,
    record: &crate::store::FieldStateRecord,
    hub: &IndustrialHub,
) -> Value {
    let mut view = field_state_view(record, hub);
    let heartbeat = store.field_heartbeat().unwrap_or_default();
    let now = now_seconds();
    let age = if heartbeat.last_beat_at > 0 {
        Some(now.saturating_sub(heartbeat.last_beat_at))
    } else {
        None
    };
    let stale = heartbeat.armed
        && heartbeat.timeout_seconds > 0
        && heartbeat.last_beat_at > 0
        && age.unwrap_or_default() > heartbeat.timeout_seconds;
    view["deadman"] = json!({
        "armed": heartbeat.armed,
        "decision_cycle_id": heartbeat.decision_cycle_id,
        "last_beat_at": heartbeat.last_beat_at,
        "timeout_seconds": heartbeat.timeout_seconds,
        "age_seconds": age,
        "stale": stale,
        "note": "独立心跳看门狗：仅在安全包络内自动写周期 armed；超过 timeout_seconds 未更新会由独立线程锁存急停并写 field.emergency_stop 审计",
    });
    view
}

async fn field_state(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    let record = state.store.field_state().map_err(to_api_error)?;
    Ok(Json(field_state_payload(
        &state.store,
        &record,
        &state.industrial,
    )))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FieldControlRequest {
    action: String,
    #[serde(default)]
    policy: Option<String>,
    #[serde(default)]
    reason: String,
}

async fn field_control(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    check_json_content_type(&headers)?;
    let auth = state.authorize(&headers, Role::Operator)?;
    state.security.check_rate(&auth.rate_subject)?;
    let request: FieldControlRequest = parse_request_json(&body, "field control request")?;
    let action = request.action.trim();
    if !matches!(
        action,
        "emergency_stop" | "clear_emergency_stop" | "set_policy"
    ) {
        return Err(ApiError::invalid_request(vec![FieldError {
            field: "action".to_owned(),
            code: "UNSUPPORTED".to_owned(),
            detail: "action must be emergency_stop, clear_emergency_stop or set_policy".to_owned(),
        }]));
    }
    let reason = request.reason.trim();
    if reason.chars().count() > 200 || reason.chars().any(char::is_control) {
        return Err(ApiError::invalid_request(vec![FieldError {
            field: "reason".to_owned(),
            code: "INVALID".to_owned(),
            detail: "reason must be at most 200 characters without control characters".to_owned(),
        }]));
    }
    let current = state.store.field_state().map_err(to_api_error)?;
    let (next_emergency_stop, next_policy, audit_action) = match action {
        "emergency_stop" => (true, current.policy.clone(), "field.emergency_stop"),
        "clear_emergency_stop" => (false, current.policy.clone(), "field.emergency_clear"),
        "set_policy" => {
            let raw = request
                .policy
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .ok_or_else(|| {
                    ApiError::invalid_request(vec![FieldError {
                        field: "policy".to_owned(),
                        code: "REQUIRED".to_owned(),
                        detail: "set_policy requires policy".to_owned(),
                    }])
                })?;
            let Some(policy) = crate::field::FieldExecutionPolicy::parse(raw) else {
                let allowed = crate::field::FieldExecutionPolicy::ALL
                    .iter()
                    .map(|p| p.as_str())
                    .collect::<Vec<_>>()
                    .join("|");
                return Err(ApiError::invalid_request(vec![FieldError {
                    field: "policy".to_owned(),
                    code: "UNSUPPORTED".to_owned(),
                    detail: format!("policy must be one of {allowed}"),
                }]));
            };
            (
                current.emergency_stop,
                policy.as_str().to_owned(),
                "field.policy_changed",
            )
        }
        _ => unreachable!(),
    };
    let reason_text = if reason.is_empty() {
        format!(
            "action={action}; previous_policy={} previous_emergency_stop={} actor={}",
            current.policy, current.emergency_stop, auth.subject
        )
    } else {
        format!(
            "action={action}; previous_policy={} previous_emergency_stop={} actor={}; operator_reason={reason}",
            current.policy, current.emergency_stop, auth.subject
        )
    };
    let updated = state
        .store
        .update_field_state(
            next_emergency_stop,
            &next_policy,
            &auth.subject,
            &reason_text,
        )
        .map_err(to_api_error)?;
    let audit = state
        .store
        .append_audit(
            audit_action,
            &auth.subject,
            "field-safety",
            Some(if current.emergency_stop { 1.0 } else { 0.0 }),
            Some(if next_emergency_stop { 1.0 } else { 0.0 }),
            &format!(
                "policy={} previous_policy={} emergency_stop={} previous_emergency_stop={} reason={}",
                next_policy,
                current.policy,
                next_emergency_stop,
                current.emergency_stop,
                if reason.is_empty() { "operator field control" } else { reason }
            ),
        )
        .map_err(to_api_error)?;
    let mut view = field_state_payload(&state.store, &updated, &state.industrial);
    view["audit_seq"] = json!(audit.seq);
    view["audit_action"] = json!(audit.action);
    Ok(Json(view))
}

#[derive(Debug, Deserialize)]
struct FieldConfirmationQuery {
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    limit: Option<usize>,
}

async fn list_field_confirmations(
    State(state): State<AppState>,
    headers: HeaderMap,
    query: Result<Query<FieldConfirmationQuery>, QueryRejection>,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    let query = parse_query(query)?;
    let limit = bounded_limit(query.limit, 100)?;
    let status_filter = query
        .status
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    if let Some(status) = status_filter {
        if !matches!(status, "pending" | "confirmed" | "rejected" | "failed") {
            return Err(ApiError::bad_request(
                "INVALID_QUERY",
                "status must be pending, confirmed, rejected or failed",
            ));
        }
    }
    let records = state
        .store
        .list_field_confirmations(status_filter, limit)
        .map_err(to_api_error)?;
    Ok(Json(json!({
        "items": records
            .iter()
            .map(crate::field::field_confirmation_view)
            .collect::<Vec<_>>(),
    })))
}

#[derive(Debug, Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct ConfirmationDecisionRequest {
    #[serde(default)]
    note: String,
}

async fn field_confirmation_decision(
    state: AppState,
    headers: HeaderMap,
    id: &str,
    body: &Bytes,
    confirm: bool,
) -> Result<Json<Value>, ApiError> {
    check_json_content_type(&headers)?;
    let auth = state.authorize(&headers, Role::Operator)?;
    state.security.check_rate(&auth.rate_subject)?;
    let request: ConfirmationDecisionRequest =
        parse_request_json(body, "field confirmation decision request")?;
    let note = request.note.trim();
    if note.chars().count() > 200 || note.chars().any(char::is_control) {
        return Err(ApiError::invalid_request(vec![FieldError {
            field: "note".to_owned(),
            code: "INVALID".to_owned(),
            detail: "note must be at most 200 characters without control characters".to_owned(),
        }]));
    }
    match crate::field::decide_field_confirmation(
        &state.store,
        &state.industrial,
        id,
        &auth.subject,
        confirm,
        note,
    )
    .await
    {
        Ok(value) => Ok(Json(value)),
        Err(error) => {
            let status =
                StatusCode::from_u16(error.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
            Err(ApiError::new(status, error.code, error.title, error.detail))
        }
    }
}

async fn confirm_field_confirmation(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    field_confirmation_decision(state, headers, &id, &body, true).await
}

async fn reject_field_confirmation(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    field_confirmation_decision(state, headers, &id, &body, false).await
}

fn default_knowledge_backfill_limit() -> usize {
    50
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct KnowledgeBackfillRequest {
    #[serde(default = "default_knowledge_backfill_limit")]
    limit: usize,
}

async fn backfill_knowledge(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    check_json_content_type(&headers)?;
    let auth = state.authorize(&headers, Role::Operator)?;
    state.security.check_rate(&auth.rate_subject)?;
    let request: KnowledgeBackfillRequest =
        parse_request_json(&body, "knowledge backfill request")?;
    if !(1..=200).contains(&request.limit) {
        return Err(ApiError::invalid_request(vec![FieldError {
            field: "limit".to_owned(),
            code: "RANGE".to_owned(),
            detail: "limit must be between 1 and 200".to_owned(),
        }]));
    }
    let result =
        crate::autolab::backfill_historical_knowledge(&state.store, request.limit, &auth.subject)
            .map_err(|error| ApiError::internal("KNOWLEDGE_BACKFILL_FAILED", error))?;
    Ok(Json(result))
}

async fn preview_ai_plan(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    check_json_content_type(&headers)?;
    state.authorize_authenticated(&headers, Role::Viewer)?;
    let request: AutomationRequest = parse_request_json(&body, "AI task plan preview request")?;
    let resolved = request
        .resolve(&state.ai)
        .map_err(ApiError::invalid_request)?;
    let guard = estimation::estimation_guard(&request.sensor_faults).map_err(|error| {
        ApiError::invalid_request(vec![FieldError {
            field: "sensor_faults".to_owned(),
            code: "EKF_GUARD".to_owned(),
            detail: format!("failed to evaluate EKF guard for preview: {error}"),
        }])
    })?;
    let runtime = state.store.field_state().unwrap_or_default();
    let strategy = state.store.latest_accepted_strategy().ok().flatten();
    let plan = crate::planning::build_task_plan(
        &request,
        &guard,
        &runtime.policy,
        strategy
            .as_ref()
            .map(|record| (record.id.as_str(), record.name.as_str())),
    );
    Ok(Json(json!({
        "preview": true,
        "schema": crate::planning::PLAN_SCHEMA,
        "deterministic": true,
        "simulation_only": true,
        "field_write": false,
        "provider": resolved.provider,
        "model": resolved.model,
        "plan": plan,
    })))
}

async fn create_ai_cycle(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, ApiError> {
    check_json_content_type(&headers)?;
    let auth = state.authorize(&headers, Role::Operator)?;
    state.security.check_rate(&auth.rate_subject)?;
    let request: AutomationRequest = parse_request_json(&body, "AI decision cycle request")?;
    let resolved = request
        .resolve(&state.ai)
        .map_err(ApiError::invalid_request)?;
    let id = uuid::Uuid::new_v4().to_string();
    let now = now_seconds();
    let request_json = serde_json::to_string(&request)
        .map_err(|error| ApiError::internal("SERIALIZE_ERROR", error.to_string()))?;
    let record = DecisionCycleRecord {
        id: id.clone(),
        name: request.name.trim().to_owned(),
        mode: request.mode.as_str().to_owned(),
        status: "running".to_owned(),
        provider: resolved.provider.clone(),
        model: resolved.model.clone(),
        degraded: false,
        cycles_requested: request.cycles as i64,
        cycles_completed: 0,
        request_json,
        summary_json: None,
        error: None,
        created_at: now,
        updated_at: now,
    };
    state
        .store
        .create_decision_cycle(&record)
        .map_err(to_api_error)?;
    if let Err(error) = spawn_decision_cycle(
        state.store.clone(),
        state.ai.clone(),
        state.industrial.clone(),
        record.clone(),
        resolved,
        auth.subject.clone(),
    ) {
        let _ = state.store.update_decision_cycle(
            &id,
            "failed",
            0,
            false,
            None,
            None,
            None,
            Some(&error),
        );
        return Err(ApiError::internal("AI_LOOP_SPAWN_FAILED", error));
    }
    let mut response = (StatusCode::ACCEPTED, Json(decision_cycle_view(&record))).into_response();
    if let Ok(value) = HeaderValue::from_str(&format!("/api/v1/ai/cycles/{id}")) {
        response.headers_mut().insert(header::LOCATION, value);
    }
    Ok(response)
}

async fn solve_mpc(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    check_json_content_type(&headers)?;
    let auth = state.authorize(&headers, Role::Operator)?;
    state.security.check_rate(&auth.rate_subject)?;
    let request: crate::mpc::MpcRequest = parse_request_json(&body, "MPC solve request")?;
    if let Err(errors) = request.validate() {
        return Err(ApiError::invalid_request(errors));
    }
    let response = crate::mpc::solve(&request)
        .map_err(|error| ApiError::internal("MPC_SOLVE_FAILED", error))?;
    let reason = format!(
        "status={} solved={} horizon_h={} stages={} simulation_only=true field_write=false",
        response.status, response.solved, response.horizon_h, response.qp.stages
    );
    state
        .store
        .append_audit(
            if response.solved {
                "mpc.solved"
            } else {
                "mpc.fallback"
            },
            &auth.subject,
            &format!("mpc:{}", request.name.trim()),
            None,
            None,
            &reason,
        )
        .map_err(to_api_error)?;
    let value = serde_json::to_value(response)
        .map_err(|error| ApiError::internal("SERIALIZE_ERROR", error.to_string()))?;
    Ok(Json(value))
}

async fn solve_mpc_pareto(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    check_json_content_type(&headers)?;
    let auth = state.authorize(&headers, Role::Operator)?;
    state.security.check_rate(&auth.rate_subject)?;
    let request: crate::mpc::MpcRequest = parse_request_json(&body, "MPC Pareto request")?;
    if let Err(errors) = request.validate() {
        return Err(ApiError::invalid_request(errors));
    }
    let response = crate::mpc::solve_pareto(&request)
        .map_err(|error| ApiError::internal("MPC_PARETO_FAILED", error))?;
    let solved_points = response.points.iter().filter(|point| point.solved).count();
    let reason = format!(
        "recommended_preset={} solved_points={} total_points={} simulation_only=true field_write=false",
        response.recommended_preset.unwrap_or("none"),
        solved_points,
        response.points.len()
    );
    state
        .store
        .append_audit(
            "mpc.pareto_solved",
            &auth.subject,
            &format!("mpc-pareto:{}", request.name.trim()),
            None,
            None,
            &reason,
        )
        .map_err(to_api_error)?;
    let value = serde_json::to_value(response)
        .map_err(|error| ApiError::internal("SERIALIZE_ERROR", error.to_string()))?;
    Ok(Json(value))
}

async fn create_autolab_run(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, ApiError> {
    check_json_content_type(&headers)?;
    let auth = state.authorize(&headers, Role::Operator)?;
    state.security.check_rate(&auth.rate_subject)?;
    let request: crate::autolab::AutoLabRequest = parse_request_json(&body, "auto-lab request")?;
    if let Err(errors) = request.validate() {
        return Err(ApiError::invalid_request(errors));
    }
    let store = state.store.clone();
    let actor = auth.subject.clone();
    let result =
        tokio::task::spawn_blocking(move || crate::autolab::run_autolab(&store, &request, &actor))
            .await
            .map_err(|error| ApiError::internal("AUTOLAB_TASK_FAILED", error.to_string()))?
            .map_err(|error| ApiError::internal("AUTOLAB_FAILED", error))?;
    let id = result
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let mut response = (StatusCode::CREATED, Json(result)).into_response();
    if let Ok(value) = HeaderValue::from_str(&format!("/api/v1/autolab/runs/{id}")) {
        response.headers_mut().insert(header::LOCATION, value);
    }
    Ok(response)
}

async fn list_autolab_runs(
    State(state): State<AppState>,
    headers: HeaderMap,
    query: Result<Query<AuditQuery>, QueryRejection>,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    let query = parse_query(query)?;
    let limit = bounded_limit(query.limit, 100)?;
    let runs = state.store.list_autolab_runs(limit).map_err(to_api_error)?;
    Ok(Json(json!({
        "runs": runs.iter().map(crate::autolab::autolab_run_view).collect::<Vec<_>>(),
    })))
}

async fn get_autolab_run(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    let record = state
        .store
        .get_autolab_run(&id)
        .map_err(to_api_error)?
        .ok_or_else(|| {
            ApiError::not_found_with_code("AUTOLAB_RUN_NOT_FOUND", "auto-lab run not found")
        })?;
    Ok(Json(crate::autolab::autolab_run_view(&record)))
}

#[derive(Debug, Deserialize)]
struct KnowledgeQuery {
    limit: Option<usize>,
    kind: Option<String>,
    query: Option<String>,
}

async fn list_knowledge(
    State(state): State<AppState>,
    headers: HeaderMap,
    query: Result<Query<KnowledgeQuery>, QueryRejection>,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    let query = parse_query(query)?;
    let limit = bounded_limit(query.limit, 100)?;
    let kind = query
        .kind
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    if let Some(kind) = kind {
        if kind.len() > 40 || kind.chars().any(char::is_control) {
            return Err(ApiError::bad_request(
                "INVALID_QUERY",
                "kind must be at most 40 characters without control characters",
            ));
        }
    }
    let search = query
        .query
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    if let Some(search) = search {
        if search.chars().count() > 120 || search.chars().any(char::is_control) {
            return Err(ApiError::bad_request(
                "INVALID_QUERY",
                "query must be at most 120 characters without control characters",
            ));
        }
    }
    let entries = state
        .store
        .list_knowledge_entries(limit, kind, search)
        .map_err(to_api_error)?;
    Ok(Json(json!({
        "entries": entries.iter().map(crate::autolab::knowledge_entry_view).collect::<Vec<_>>(),
    })))
}

async fn get_knowledge(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    let record = state
        .store
        .get_knowledge_entry(&id)
        .map_err(to_api_error)?
        .ok_or_else(|| {
            ApiError::not_found_with_code("KNOWLEDGE_NOT_FOUND", "knowledge entry not found")
        })?;
    Ok(Json(crate::autolab::knowledge_entry_view(&record)))
}

async fn list_strategies(
    State(state): State<AppState>,
    headers: HeaderMap,
    query: Result<Query<AuditQuery>, QueryRejection>,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    let query = parse_query(query)?;
    let limit = bounded_limit(query.limit, 100)?;
    let strategies = state
        .store
        .list_strategy_candidates(limit)
        .map_err(to_api_error)?;
    Ok(Json(json!({
        "strategies": strategies.iter().map(crate::autolab::strategy_candidate_view).collect::<Vec<_>>(),
    })))
}

async fn get_strategy(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    let record = state
        .store
        .get_strategy_candidate(&id)
        .map_err(to_api_error)?
        .ok_or_else(|| {
            ApiError::not_found_with_code("STRATEGY_NOT_FOUND", "strategy candidate not found")
        })?;
    Ok(Json(crate::autolab::strategy_candidate_view(&record)))
}

async fn list_ai_cycles(
    State(state): State<AppState>,
    headers: HeaderMap,
    query: Result<Query<AiCycleListQuery>, QueryRejection>,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    let query = parse_query(query)?;
    let limit = bounded_limit(query.limit, 100)?;
    let records = state
        .store
        .list_decision_cycles(limit)
        .map_err(to_api_error)?;
    Ok(Json(json!({
        "items": records.iter().map(decision_cycle_view).collect::<Vec<_>>(),
    })))
}

async fn get_ai_cycle(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    let record = state
        .store
        .get_decision_cycle(&id)
        .map_err(to_api_error)?
        .ok_or_else(|| ApiError::not_found(format!("AI decision cycle {id} does not exist")))?;
    let steps = state.store.list_decision_steps(&id).map_err(to_api_error)?;
    let mut view = decision_cycle_view(&record);
    view["steps"] = json!(steps.iter().map(decision_step_view).collect::<Vec<_>>());
    Ok(Json(view))
}

fn dataset_view(record: &DatasetRecord, include_preview: bool) -> Value {
    let preview: Option<Vec<&str>> =
        include_preview.then(|| record.csv_text.lines().take(6).collect::<Vec<_>>());
    json!({
        "id": record.id,
        "name": record.name,
        "created_at": record.created_at,
        "row_count": record.row_count,
        "schema": parse_optional_json(&Some(record.schema_json.clone())),
        "qc": parse_optional_json(&Some(record.qc_json.clone())),
        "normalized_csv_preview": preview,
    })
}

fn calibration_job_view(record: &CalibrationJobRecord, include_result: bool) -> Value {
    let result = parse_optional_json(&record.result_json);
    let summary = if result.is_object() {
        json!({
            "recommendation": result.get("recommendation"),
            "objective": result.get("objective"),
            "parameters": result.get("parameters"),
            "auto_applied": result.get("auto_applied"),
            "requires_approval": result.get("requires_approval"),
        })
    } else {
        Value::Null
    };
    json!({
        "id": record.id,
        "name": record.name,
        "status": record.status,
        "dataset_id": record.dataset_id,
        "created_at": record.created_at,
        "updated_at": record.updated_at,
        "started_at": record.started_at,
        "finished_at": record.finished_at,
        "cancel_requested": record.cancel_requested,
        "request": parse_optional_json(&Some(record.request_json.clone())),
        "summary": summary,
        "result": if include_result { result } else { Value::Null },
        "error": record.error,
        "auto_applied": false,
        "requires_approval": true,
        "production_parameters_changed": false,
    })
}

fn validate_calibration_request(request: &CalibrationRequest) -> Result<(), ApiError> {
    let mut errors = Vec::new();
    if request.name.trim().is_empty() {
        errors.push(FieldError {
            field: "name".to_owned(),
            code: "empty".to_owned(),
            detail: "calibration name must not be empty".to_owned(),
        });
    }
    if request.name.chars().count() > 120 {
        errors.push(FieldError {
            field: "name".to_owned(),
            code: "too_long".to_owned(),
            detail: "calibration name must be at most 120 characters".to_owned(),
        });
    }
    if request.dataset_id.trim().is_empty() {
        errors.push(FieldError {
            field: "dataset_id".to_owned(),
            code: "empty".to_owned(),
            detail: "dataset_id must not be empty".to_owned(),
        });
    }
    if request.model != "bsm1" {
        errors.push(FieldError {
            field: "model".to_owned(),
            code: "unsupported".to_owned(),
            detail: "calibration currently supports model `bsm1` only".to_owned(),
        });
    }
    let mut seen = std::collections::BTreeSet::new();
    let mut unknown = Vec::new();
    for key in &request.parameters {
        if !seen.insert(key.as_str()) {
            errors.push(FieldError {
                field: "parameters".to_owned(),
                code: "duplicate".to_owned(),
                detail: format!("parameter `{key}` is listed more than once"),
            });
        }
        if !CALIBRATABLE.iter().any(|spec| spec.key == key) {
            unknown.push(key.as_str());
        }
    }
    if !unknown.is_empty() {
        errors.push(FieldError {
            field: "parameters".to_owned(),
            code: "unknown".to_owned(),
            detail: format!(
                "parameters not calibratable: {}; allowed: {}",
                unknown.join(", "),
                CALIBRATABLE
                    .iter()
                    .map(|spec| spec.key)
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        });
    }
    if let Some(iterations) = request.max_iterations {
        if !(1..=20).contains(&iterations) {
            errors.push(FieldError {
                field: "max_iterations".to_owned(),
                code: "out_of_range".to_owned(),
                detail: "max_iterations must be between 1 and 20".to_owned(),
            });
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(ApiError::invalid_request(errors))
    }
}

fn new_calibration_job(
    state: &AppState,
    name: &str,
    dataset_id: &str,
    request_json: String,
    actor: &str,
    reason: &str,
) -> Result<CalibrationJobRecord, ApiError> {
    let id = format!("cal-{}", uuid::Uuid::new_v4().simple());
    let now = now_seconds();
    let record = CalibrationJobRecord {
        id: id.clone(),
        name: name.trim().to_owned(),
        status: "queued".to_owned(),
        dataset_id: dataset_id.to_owned(),
        request_json,
        result_json: None,
        error: None,
        cancel_requested: false,
        created_at: now,
        updated_at: now,
        started_at: None,
        finished_at: None,
    };
    state
        .store
        .create_calibration_job(&record)
        .map_err(to_api_error)?;
    state
        .store
        .append_audit("calibration.queued", actor, &id, None, None, reason)
        .map_err(to_api_error)?;
    Ok(record)
}

async fn get_benchmarks(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    static CACHE: OnceLock<Value> = OnceLock::new();
    // Benchmark reports are deterministic locks; compute them once per process.
    // The first build runs several BSM simulations, so keep it off the async
    // workers or a cold /benchmarks request can stall unrelated API calls.
    if let Some(value) = CACHE.get() {
        return Ok(Json(value.clone()));
    }
    let value = tokio::task::spawn_blocking(|| {
        CACHE
            .get_or_init(|| {
                json!({
                    "version": env!("CARGO_PKG_VERSION"),
                    "benchmarks": benchmark_reports(),
                    "note": "Honest benchmark reports. BSM1 official passes all 24 gated Table 6 rows after 0.0.45 IWA alignment; legacy calibrated candidate is withdrawn; BSM2 waterline is partial with explicit missing modules.",
                })
            })
            .clone()
    })
    .await
    .map_err(|error| ApiError::internal("benchmark_worker_failed", error.to_string()))?;
    Ok(Json(value))
}

async fn get_industrial_standards(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    static CACHE: OnceLock<Value> = OnceLock::new();
    if let Some(value) = CACHE.get() {
        return Ok(Json(value.clone()));
    }
    let value = tokio::task::spawn_blocking(|| {
        CACHE
            .get_or_init(|| {
                serde_json::to_value(industrial_standards_report())
                    .expect("standards report serializes")
            })
            .clone()
    })
    .await
    .map_err(|error| ApiError::internal("standards_worker_failed", error.to_string()))?;
    Ok(Json(value))
}

async fn get_sample_dataset(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    Ok(Json(json!({
        "name": "示例数据（合成，非真实水厂）",
        "csv": synthetic_sample_csv(),
        "note": "内置合成样例，故意包含缺失值、重复时间戳和越界值，仅用于演示 schema/QC 与标定流程，不代表任何真实水厂数据。",
    })))
}

async fn get_public_dataset(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    Ok(Json(json!({
        "name": "UCI 城市污水处理厂真实公开数据（30 天连续日均值）",
        "csv": public_case_csv(),
        "note": "真实公开数据：UCI Water Treatment Plant（Poch 1993，DOI 10.24432/C5FS4C，CC BY 4.0），原始 527 条日均记录中的连续 30 天完整切片；不是模拟数据。时间轴按原始行序编号（原日期字符串保留在 source_date 列）。",
        "source": {
            "dataset": "UCI Machine Learning Repository ID 106 — Water Treatment Plant",
            "creator": "Manel Poch (Universitat Autonoma de Barcelona, 1993)",
            "url": "https://archive.ics.uci.edu/dataset/106/water+",
            "doi": "https://doi.org/10.24432/C5FS4C",
            "license": "CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/)",
            "retrieved_at": "2026-12-25",
            "original_rows": 527,
            "window_rows_zero_based": [253, 282],
            "rows": 30,
            "columns": {
                "time_d": "day index by source row order (1 day = 1440 min)",
                "flow_m3_d": "Q-E input flow to plant (m3/d), converted to flow_m3_h internally",
                "cod": "DQO-S effluent COD (mg/L)",
                "bod": "DBO-S effluent BOD (mg/L; measured BOD, not BSM proxy)",
                "ss": "SS-S effluent suspended solids (mg/L)",
                "ph": "PH-S effluent pH",
                "source_date": "original UCI date string, ignored by importer"
            },
            "caveat": "Historic daily means from an urban WWTP (1990-1991). No NH4/TN/TP/DO/MLSS/temperature and no plant configuration; BSM1 calibration output on this window is a pipeline/drift demonstration, not a plant-specific calibration conclusion."
        },
    })))
}

async fn import_dataset(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, ApiError> {
    check_json_content_type(&headers)?;
    let auth = state.authorize(&headers, Role::Operator)?;
    state.security.check_rate(&auth.rate_subject)?;
    let request: CsvImportRequest = parse_request_json(&body, "dataset import request")?;
    let name = request.name.trim().to_owned();
    if name.is_empty() || name.chars().count() > 120 {
        return Err(ApiError::invalid_request(vec![FieldError {
            field: "name".to_owned(),
            code: if name.is_empty() { "empty" } else { "too_long" }.to_owned(),
            detail: "dataset name must be 1-120 characters".to_owned(),
        }]));
    }
    if request.csv.trim().is_empty() {
        return Err(ApiError::invalid_request(vec![FieldError {
            field: "csv".to_owned(),
            code: "empty".to_owned(),
            detail: "csv must contain a header and data rows".to_owned(),
        }]));
    }
    let parsed = parse_dataset(&request.csv, &request.units).map_err(|message| {
        ApiError::invalid_request(vec![FieldError {
            field: "csv".to_owned(),
            code: "invalid_schema".to_owned(),
            detail: message,
        }])
    })?;
    let id = format!("ds-{}", uuid::Uuid::new_v4().simple());
    let record = DatasetRecord {
        id: id.clone(),
        name,
        created_at: now_seconds(),
        row_count: parsed.row_count as i64,
        schema_json: serde_json::to_string(&parsed.schema)
            .map_err(|error| ApiError::internal("SERIALIZE_ERROR", error.to_string()))?,
        qc_json: parsed.qc.to_string(),
        csv_text: parsed.normalized_csv,
    };
    state.store.insert_dataset(&record).map_err(to_api_error)?;
    let score = parse_optional_json(&Some(record.qc_json.clone()))["score"]
        .as_f64()
        .unwrap_or(0.0);
    let note = request.source_note.unwrap_or_default();
    let reason = if note.trim().is_empty() {
        format!(
            "imported {} valid rows; QC score {:.1}; unit-normalized; csv sha256 prefix {}",
            record.row_count,
            score,
            sha256_hex(request.csv.as_bytes())
                .chars()
                .take(12)
                .collect::<String>()
        )
    } else {
        format!(
            "imported {} valid rows; QC score {:.1}; source note: {}",
            record.row_count,
            score,
            note.chars().take(160).collect::<String>()
        )
    };
    state
        .store
        .append_audit(
            "dataset.imported",
            &auth.subject,
            &record.id,
            None,
            None,
            &reason,
        )
        .map_err(to_api_error)?;
    let mut response = (StatusCode::CREATED, Json(dataset_view(&record, true))).into_response();
    if let Ok(value) = HeaderValue::from_str(&format!("/api/v1/datasets/{id}")) {
        response.headers_mut().insert(header::LOCATION, value);
    }
    Ok(response)
}

async fn list_datasets(
    State(state): State<AppState>,
    headers: HeaderMap,
    query: Result<Query<AiCycleListQuery>, QueryRejection>,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    let query = parse_query(query)?;
    let limit = bounded_limit(query.limit, 100)?;
    let records = state.store.list_datasets(limit).map_err(to_api_error)?;
    Ok(Json(json!({
        "items": records.iter().map(|record| dataset_view(record, false)).collect::<Vec<_>>(),
    })))
}

async fn get_dataset(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    let record = state
        .store
        .get_dataset(&id)
        .map_err(to_api_error)?
        .ok_or_else(|| {
            ApiError::not_found_with_code(
                "DATASET_NOT_FOUND",
                format!("dataset {id} does not exist"),
            )
        })?;
    Ok(Json(dataset_view(&record, true)))
}

async fn create_calibration(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, ApiError> {
    check_json_content_type(&headers)?;
    let auth = state.authorize(&headers, Role::Operator)?;
    state.security.check_rate(&auth.rate_subject)?;
    let request: CalibrationRequest = parse_request_json(&body, "calibration request")?;
    validate_calibration_request(&request)?;
    let dataset = state
        .store
        .get_dataset(request.dataset_id.trim())
        .map_err(to_api_error)?
        .ok_or_else(|| {
            ApiError::invalid_request(vec![FieldError {
                field: "dataset_id".to_owned(),
                code: "not_found".to_owned(),
                detail: format!("dataset `{}` does not exist", request.dataset_id),
            }])
        })?;
    let qc = parse_optional_json(&Some(dataset.qc_json.clone()));
    if qc["usable"] != Value::Bool(true) {
        return Err(ApiError::invalid_request(vec![FieldError {
            field: "dataset_id".to_owned(),
            code: "not_usable".to_owned(),
            detail:
                "dataset QC marked it not usable for calibration; review its quality report first"
                    .to_owned(),
        }]));
    }
    let request_json = serde_json::to_string(&request)
        .map_err(|error| ApiError::internal("SERIALIZE_ERROR", error.to_string()))?;
    let reason = format!(
        "dataset {}; parameters [{}]; simulation-only candidate; requires manual approval and regression gate; auto-applied=false",
        dataset.id,
        if request.parameters.is_empty() {
            "default".to_owned()
        } else {
            request.parameters.join(",")
        }
    );
    let record = new_calibration_job(
        &state,
        &request.name,
        &dataset.id,
        request_json,
        &auth.subject,
        &reason,
    )?;
    let mut response = (
        StatusCode::ACCEPTED,
        Json(calibration_job_view(&record, false)),
    )
        .into_response();
    if let Ok(value) = HeaderValue::from_str(&format!("/api/v1/calibrations/{}", record.id)) {
        response.headers_mut().insert(header::LOCATION, value);
    }
    Ok(response)
}

async fn auto_calibration(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, ApiError> {
    check_json_content_type(&headers)?;
    let auth = state.authorize(&headers, Role::Operator)?;
    state.security.check_rate(&auth.rate_subject)?;
    let request: AutoCalibrationRequest = parse_request_json(&body, "auto calibration request")?;
    let threshold = request.threshold_pct.unwrap_or(15.0);
    if !threshold.is_finite() || !(0.0..=1000.0).contains(&threshold) {
        return Err(ApiError::invalid_request(vec![FieldError {
            field: "threshold_pct".to_owned(),
            code: "out_of_range".to_owned(),
            detail: "threshold_pct must be in [0, 1000]".to_owned(),
        }]));
    }
    if request.dataset_id.trim().is_empty() {
        return Err(ApiError::invalid_request(vec![FieldError {
            field: "dataset_id".to_owned(),
            code: "empty".to_owned(),
            detail: "dataset_id must not be empty".to_owned(),
        }]));
    }
    let dataset = state
        .store
        .get_dataset(request.dataset_id.trim())
        .map_err(to_api_error)?
        .ok_or_else(|| {
            ApiError::invalid_request(vec![FieldError {
                field: "dataset_id".to_owned(),
                code: "not_found".to_owned(),
                detail: format!("dataset `{}` does not exist", request.dataset_id),
            }])
        })?;
    let rows = parse_normalized(&dataset.csv_text).map_err(|message| {
        ApiError::invalid_request(vec![FieldError {
            field: "dataset_id".to_owned(),
            code: "corrupt".to_owned(),
            detail: message,
        }])
    })?;
    let drift = baseline_drift_pct(&rows).map_err(|message| {
        ApiError::invalid_request(vec![FieldError {
            field: "dataset_id".to_owned(),
            code: "not_enough_data".to_owned(),
            detail: message,
        }])
    })?;
    if drift <= threshold {
        return Ok((
            StatusCode::OK,
            Json(json!({
                "triggered": false,
                "drift_pct": drift,
                "threshold_pct": threshold,
                "dataset_id": dataset.id,
                "reason": "baseline deviation is within threshold; no calibration job queued",
                "auto_applied": false,
                "requires_approval": true,
            })),
        )
            .into_response());
    }
    let name = request
        .name
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| format!("自动触发标定 · {}", dataset.name));
    let calibration = CalibrationRequest {
        name: name.chars().take(120).collect(),
        dataset_id: dataset.id.clone(),
        model: "bsm1".to_owned(),
        parameters: request.parameters.clone(),
        max_iterations: Some(8),
        initial_parameters: HashMap::new(),
        uncertainty: request.uncertainty,
    };
    validate_calibration_request(&calibration)?;
    let request_json = serde_json::to_string(&calibration)
        .map_err(|error| ApiError::internal("SERIALIZE_ERROR", error.to_string()))?;
    let reason = format!(
        "auto drift trigger: baseline deviation {:.2}% > threshold {:.2}%; dataset {}; simulation-only candidate; requires manual approval and regression gate; auto-applied=false",
        drift, threshold, dataset.id
    );
    let record = new_calibration_job(
        &state,
        &calibration.name,
        &dataset.id,
        request_json,
        &auth.subject,
        &reason,
    )?;
    let mut response = (
        StatusCode::ACCEPTED,
        Json(json!({
            "triggered": true,
            "drift_pct": drift,
            "threshold_pct": threshold,
            "dataset_id": dataset.id,
            "job": calibration_job_view(&record, false),
            "auto_applied": false,
            "requires_approval": true,
        })),
    )
        .into_response();
    if let Ok(value) = HeaderValue::from_str(&format!("/api/v1/calibrations/{}", record.id)) {
        response.headers_mut().insert(header::LOCATION, value);
    }
    Ok(response)
}

async fn list_calibrations(
    State(state): State<AppState>,
    headers: HeaderMap,
    query: Result<Query<AiCycleListQuery>, QueryRejection>,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    let query = parse_query(query)?;
    let limit = bounded_limit(query.limit, 100)?;
    let records = state
        .store
        .list_calibration_jobs(limit)
        .map_err(to_api_error)?;
    Ok(Json(json!({
        "items": records.iter().map(|record| calibration_job_view(record, false)).collect::<Vec<_>>(),
        "auto_applied": false,
        "requires_approval": true,
    })))
}

async fn get_calibration(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    let record = state
        .store
        .get_calibration_job(&id)
        .map_err(to_api_error)?
        .ok_or_else(|| {
            ApiError::not_found_with_code(
                "CALIBRATION_NOT_FOUND",
                format!("calibration job {id} does not exist"),
            )
        })?;
    Ok(Json(calibration_job_view(&record, true)))
}

async fn cancel_calibration(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    let auth = state.authorize(&headers, Role::Operator)?;
    state.security.check_rate(&auth.rate_subject)?;
    match state
        .store
        .request_calibration_cancel(&id)
        .map_err(to_api_error)?
    {
        CancelOutcome::NotFound => Err(ApiError::not_found_with_code(
            "CALIBRATION_NOT_FOUND",
            format!("calibration job {id} does not exist"),
        )),
        CancelOutcome::Terminal => Err(ApiError::conflict(
            "CALIBRATION_TERMINAL",
            "calibration job has already reached a terminal status",
        )),
        CancelOutcome::Cancelled | CancelOutcome::CancelRequested => {
            let record = state
                .store
                .get_calibration_job(&id)
                .map_err(to_api_error)?
                .ok_or_else(|| {
                    ApiError::not_found_with_code(
                        "CALIBRATION_NOT_FOUND",
                        format!("calibration job {id} does not exist"),
                    )
                })?;
            Ok((
                StatusCode::ACCEPTED,
                Json(calibration_job_view(&record, false)),
            )
                .into_response())
        }
    }
}

fn estimation_run_view(record: &EstimationRunRecord, include_result: bool) -> Value {
    let result = if include_result {
        parse_optional_json(&record.result_json)
    } else {
        Value::Null
    };
    json!({
        "id": record.id,
        "name": record.name,
        "scenario": record.scenario,
        "status": record.status,
        "created_at": record.created_at,
        "method": ESTIMATION_METHOD,
        "simulation_only": true,
        "field_write": false,
        "request": parse_optional_json(&Some(record.request_json.clone())),
        "summary": parse_optional_json(&Some(record.summary_json.clone())),
        "result": result,
    })
}

async fn create_estimation_run(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, ApiError> {
    check_json_content_type(&headers)?;
    let auth = state.authorize(&headers, Role::Operator)?;
    state.security.check_rate(&auth.rate_subject)?;
    let request: EstimationRequest = parse_request_json(&body, "state estimation request")?;
    let output = estimation::run_estimation(&request).map_err(ApiError::invalid_request)?;
    let id = format!("est-{}", uuid::Uuid::new_v4().simple());
    let record = EstimationRunRecord {
        id: id.clone(),
        name: request.name.trim().to_owned(),
        scenario: output.scenario.clone(),
        status: "succeeded".to_owned(),
        request_json: serde_json::to_string(&request)
            .map_err(|error| ApiError::internal("SERIALIZE_ERROR", error.to_string()))?,
        summary_json: serde_json::to_string(&output.summary)
            .map_err(|error| ApiError::internal("SERIALIZE_ERROR", error.to_string()))?,
        result_json: Some(
            serde_json::to_string(&output.result)
                .map_err(|error| ApiError::internal("SERIALIZE_ERROR", error.to_string()))?,
        ),
        created_at: now_seconds(),
    };
    state
        .store
        .insert_estimation_run(&record)
        .map_err(to_api_error)?;
    let summary = &output.summary;
    let reason = format!(
        "scenario={} data_quality={} critical_faults={} auto_execution_allowed={} degraded={} simulation_only=true field_write=false",
        output.scenario,
        summary["data_quality_score"],
        summary["critical_fault_count"],
        summary["auto_execution_allowed"],
        summary["degraded"],
    );
    state
        .store
        .append_audit(
            "estimation.completed",
            &auth.subject,
            &id,
            None,
            None,
            &reason,
        )
        .map_err(to_api_error)?;
    if summary["degraded"] == Value::Bool(true) {
        let failure_reason = output.result["safety"]["reason"]
            .as_str()
            .unwrap_or("state estimation degraded; automatic execution blocked");
        state
            .store
            .append_audit(
                "estimation.diagnostic_requested",
                &auth.subject,
                &id,
                None,
                None,
                &format!(
                    "{failure_reason}; calibration_experiment_request=requested; field_write=false"
                ),
            )
            .map_err(to_api_error)?;
    }
    let mut response = (
        StatusCode::CREATED,
        Json(estimation_run_view(&record, true)),
    )
        .into_response();
    if let Ok(value) = HeaderValue::from_str(&format!("/api/v1/estimation/runs/{id}")) {
        response.headers_mut().insert(header::LOCATION, value);
    }
    Ok(response)
}

async fn list_estimation_runs(
    State(state): State<AppState>,
    headers: HeaderMap,
    query: Result<Query<AiCycleListQuery>, QueryRejection>,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    let query = parse_query(query)?;
    let limit = bounded_limit(query.limit, 100)?;
    let records = state
        .store
        .list_estimation_runs(limit)
        .map_err(to_api_error)?;
    Ok(Json(json!({
        "items": records.iter().map(|record| estimation_run_view(record, false)).collect::<Vec<_>>(),
        "method": ESTIMATION_METHOD,
        "simulation_only": true,
        "field_write": false,
    })))
}

async fn get_estimation_run(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    let record = state
        .store
        .get_estimation_run(&id)
        .map_err(to_api_error)?
        .ok_or_else(|| {
            ApiError::not_found_with_code(
                "ESTIMATION_NOT_FOUND",
                format!("state estimation run {id} does not exist"),
            )
        })?;
    Ok(Json(estimation_run_view(&record, true)))
}

fn index_etag() -> &'static str {
    static ETAG: OnceLock<String> = OnceLock::new();
    ETAG.get_or_init(|| {
        let digest = Sha256::digest(include_bytes!("../web/index.html"));
        format!("\"{}\"", hex::encode(&digest[..16]))
    })
}

fn index_cache_headers(headers: &mut HeaderMap) {
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=0, must-revalidate"),
    );
    headers.insert(header::ETAG, HeaderValue::from_static(index_etag()));
}

async fn index(request_headers: HeaderMap) -> Response {
    // The console is a single release-stamped HTML file. `If-None-Match`
    // turns repeat visits into a cheap 304 revalidation while first visits
    // get gzip from CompressionLayer (~2.67 MB -> ~1.33 MB; the rest is
    // already-compressed inline WebP textures).
    let not_modified = request_headers
        .get(header::IF_NONE_MATCH)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|raw| raw.split(',').any(|part| part.trim() == index_etag()));
    if not_modified {
        let mut response = StatusCode::NOT_MODIFIED.into_response();
        index_cache_headers(response.headers_mut());
        return response;
    }
    let mut response = Html(include_str!("../web/index.html")).into_response();
    let headers = response.headers_mut();
    index_cache_headers(headers);
    // Single-file console: scripts/styles are inline by design, so CSP allows
    // inline code but forbids external script/style/frame/object origins.
    headers.insert(
        HeaderName::from_static("content-security-policy"),
        HeaderValue::from_static(
            "default-src 'self'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self' data:; connect-src 'self'; worker-src 'self' blob:; object-src 'none'; base-uri 'none'; frame-ancestors 'none'",
        ),
    );
    response
}

async fn presets() -> Json<Value> {
    Json(json!({
        "default": "a2o-pac-tertiary",
        "presets": [
            {
                "id": "a2o-basic",
                "label": "A2O 基础",
                "model": "asm2d",
                "description": "1000 m3/h，5 池 A2O，无 PAC、无三级过滤。",
                "config": fixture(include_str!("../../../fixtures/a2o-asm2d.json"))
            },
            {
                "id": "a2o-pac-tertiary",
                "label": "PAC + 三级过滤",
                "model": "asm2d",
                "description": "PAC 20 mg/L，90% TSS 捕集，70% PO4 抛光。",
                "config": fixture(include_str!("../../../fixtures/a2o-asm2d-pac-tertiary.json"))
            },
            {
                "id": "a2o-loop",
                "label": "A2O + ADM1 回流闭环",
                "model": "asm2d-adm1-loop",
                "description": "A2O 与 ADM1 泥线回流闭环，默认泥线配置。",
                "config": { "plant": fixture(include_str!("../../../fixtures/a2o-asm2d-pac-tertiary.json")) }
            },
            {
                "id": "a2o-2train",
                "label": "A2O 双系列 2×500",
                "model": "asm2d-parallel",
                "description": "两条并列 A2O 系列，各 500 m³/h，各自二沉池与 RAS/WAS；出水与三本账按流量加权汇总。",
                "config": fixture(include_str!("../../../fixtures/a2o-asm2d-2train.json"))
            },
            {
                "id": "bsm1",
                "label": "BSM1 基准",
                "model": "asm1",
                "description": "官方 BSM1 拓扑，用于基准与回归。",
                "config": fixture(include_str!("../../../fixtures/bsm1-official.json"))
            },
            {
                "id": "asm1-three-stage",
                "label": "ASM1 三池自由拓扑",
                "model": "asm1",
                "description": "厌氧/缺氧/好氧三池，无二沉池；可增删节点和连边。",
                "config": fixture(include_str!("../../../fixtures/three-stage.json"))
            },
            {
                "id": "asm1-single",
                "label": "ASM1 单池",
                "model": "asm1",
                "description": "单好氧池 + 进水/出水，最小自由拓扑画布。",
                "config": fixture(include_str!("../../../fixtures/single-aerobic.json"))
            },
            {
                "id": "adm1",
                "label": "ADM1 消化器",
                "model": "adm1",
                "description": "850 m3 厌氧消化器 CSTR 教程参数。",
                "config": fixture(include_str!("../../../fixtures/adm1-tutorial.json"))
            },
            {
                "id": "sludge-line",
                "label": "完整泥线",
                "model": "sludge-line",
                "description": "浓缩 + ADM1 消化 + 脱水 + 沼气 + 滤液。",
                "config": fixture(include_str!("../../../fixtures/adm1-sludge-line.json"))
            }
        ]
    }))
}

async fn validate_topology(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    check_json_content_type(&headers)?;
    let auth = state.authorize_authenticated(&headers, Role::Viewer)?;
    state.security.check_rate(&auth.rate_subject)?;
    let topology: PlantTopology = parse_request_json(&body, "topology")?;
    let compiled = CompiledPlant::compile(&topology).map_err(topology_error)?;
    Ok(Json(json!({
        "valid": true,
        "name": topology.name,
        "units": topology.units.len(),
        "connections": topology.connections.len(),
        "reactors": compiled.reactors.len(),
        "clarifiers": compiled.clarifiers.len(),
        "influent_flow_m3_h": compiled.influent_flow_m3_h,
        "effluent_flow_m3_h": compiled.effluent_flow_m3_h,
    })))
}

fn topology_error(error: EngineError) -> ApiError {
    ApiError::invalid_request(vec![FieldError {
        field: "topology".to_owned(),
        code: "TOPOLOGY_INVALID".to_owned(),
        detail: error.to_string(),
    }])
}

fn fixture(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|error| json!({ "fixture_error": error.to_string() }))
}

async fn create_experiment(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, ApiError> {
    check_json_content_type(&headers)?;
    let auth = state.authorize(&headers, Role::Operator)?;
    state.security.check_rate(&auth.rate_subject)?;
    let request: ExperimentRequest = parse_request_json(&body, "experiment request")?;
    request.validate().map_err(ApiError::invalid_request)?;

    let key = headers
        .get("idempotency-key")
        .map(|value| value.to_str())
        .transpose()
        .map_err(|_| {
            ApiError::bad_request("INVALID_IDEMPOTENCY_KEY", "Idempotency-Key must be ASCII")
        })?
        .map(str::trim)
        .filter(|value| !value.is_empty());
    if let Some(key) = key {
        if key.len() > 128 || key.chars().any(char::is_control) {
            return Err(ApiError::bad_request(
                "INVALID_IDEMPOTENCY_KEY",
                "Idempotency-Key must be 1 to 128 ASCII characters",
            ));
        }
    }
    let key_hash = key.map(|value| sha256_hex(value.as_bytes()));
    let request_hash = sha256_hex(&body);
    let id = uuid::Uuid::new_v4().to_string();
    let model = request.model.as_str().to_owned();
    let request_json = serde_json::to_string(&request)
        .map_err(|error| ApiError::internal("SERIALIZE_ERROR", error.to_string()))?;

    let outcome = state
        .store
        .create(
            &id,
            request.name.trim(),
            &model,
            &request_json,
            key_hash.as_deref(),
            &request_hash,
        )
        .map_err(to_api_error)?;

    let status = if outcome.created {
        StatusCode::ACCEPTED
    } else {
        StatusCode::OK
    };
    let body = Json(experiment_view(&outcome.record, false, true));
    let mut response = (status, body).into_response();
    let location = format!("/api/v1/experiments/{}", outcome.record.id);
    if let Ok(value) = HeaderValue::from_str(&location) {
        response.headers_mut().insert(header::LOCATION, value);
    }
    Ok(response)
}

#[derive(Debug, Deserialize)]
struct ListQuery {
    status: Option<String>,
    limit: Option<usize>,
    cursor: Option<String>,
}

async fn list_experiments(
    State(state): State<AppState>,
    headers: HeaderMap,
    query: Result<Query<ListQuery>, QueryRejection>,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    let query = parse_query(query)?;
    if let Some(status) = query.status.as_deref() {
        if !matches!(
            status,
            "queued" | "running" | "succeeded" | "failed" | "cancelled"
        ) {
            return Err(ApiError::bad_request(
                "INVALID_STATUS_FILTER",
                "status must be one of queued, running, succeeded, failed, cancelled",
            ));
        }
    }
    let limit = bounded_limit(query.limit, 100)?;
    let cursor = query.cursor.as_deref().map(parse_cursor).transpose()?;
    let (records, next) = state
        .store
        .list_keyset(
            query.status.as_deref(),
            limit,
            cursor.as_ref().map(|(created, id)| (*created, id.as_str())),
        )
        .map_err(to_api_error)?;
    Ok(Json(json!({
        "items": records.iter().map(|record| experiment_view(record, false, false)).collect::<Vec<_>>(),
        "next_cursor": next,
    })))
}

async fn get_experiment(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    let record = state
        .store
        .get(&id)
        .map_err(to_api_error)?
        .ok_or_else(|| ApiError::not_found(format!("experiment {id} does not exist")))?;
    Ok(Json(experiment_view(&record, true, true)))
}

async fn cancel_experiment(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    let auth = state.authorize(&headers, Role::Operator)?;
    state.security.check_rate(&auth.rate_subject)?;
    match state.store.cancel(&id).map_err(to_api_error)? {
        CancelOutcome::NotFound => Err(ApiError::not_found(format!(
            "experiment {id} does not exist"
        ))),
        CancelOutcome::Terminal => Err(ApiError::conflict(
            "EXPERIMENT_TERMINAL",
            "experiment has already reached a terminal status",
        )),
        CancelOutcome::Cancelled | CancelOutcome::CancelRequested => {
            let record =
                state.store.get(&id).map_err(to_api_error)?.ok_or_else(|| {
                    ApiError::not_found(format!("experiment {id} does not exist"))
                })?;
            let view = experiment_view(&record, false, false);
            let mut response = (StatusCode::ACCEPTED, Json(view)).into_response();
            response.headers_mut().insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/json"),
            );
            Ok(response)
        }
    }
}

async fn stream_experiment(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    if state.store.get(&id).map_err(to_api_error)?.is_none() {
        return Err(ApiError::not_found(format!(
            "experiment {id} does not exist"
        )));
    }
    let stream = stream::unfold((state, id, false), |(state, id, done)| async move {
        if done {
            return None;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
        match state.store.get(&id) {
            Ok(Some(record)) => {
                let terminal =
                    matches!(record.status.as_str(), "succeeded" | "failed" | "cancelled");
                let view = experiment_view(&record, false, false);
                let payload = serde_json::to_string(&view)
                    .unwrap_or_else(|error| json!({"error": error.to_string()}).to_string());
                let event = Event::default().event("experiment").data(payload);
                Some((Ok(event), (state, id, terminal)))
            }
            Ok(None) => {
                let event = Event::default()
                    .event("error")
                    .data(json!({"code": "EXPERIMENT_NOT_FOUND"}).to_string());
                Some((Ok(event), (state, id, true)))
            }
            Err(error) => {
                let event = Event::default()
                    .event("error")
                    .data(json!({"code": "STORE_ERROR", "detail": error.to_string()}).to_string());
                Some((Ok(event), (state, id, true)))
            }
        }
    });
    Ok(Sse::new(stream).keep_alive(KeepAlive::default()))
}

async fn get_samples_csv(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    let record = state
        .store
        .get(&id)
        .map_err(to_api_error)?
        .ok_or_else(|| ApiError::not_found(format!("experiment {id} does not exist")))?;
    ensure_succeeded(&record)?;
    let samples_json = record.samples_json.as_deref().ok_or_else(|| {
        ApiError::internal(
            "SAMPLES_MISSING",
            "experiment is marked succeeded but has no stored samples",
        )
    })?;
    let samples: Vec<Sample> = serde_json::from_str(samples_json)
        .map_err(|error| ApiError::internal("SAMPLE_DECODE_ERROR", error.to_string()))?;
    if samples.is_empty() {
        return Err(ApiError::internal(
            "SAMPLES_EMPTY",
            "experiment is marked succeeded but its samples array is empty",
        ));
    }
    let csv = samples_csv(&samples);
    let mut response = (StatusCode::OK, csv).into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/csv; charset=utf-8"),
    );
    if let Ok(value) = HeaderValue::from_str(&format!(
        "attachment; filename=\"experiment-{}.csv\"",
        record.id
    )) {
        response
            .headers_mut()
            .insert(header::CONTENT_DISPOSITION, value);
    }
    Ok(response)
}

async fn get_daily_csv(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    get_period_csv(state, headers, id, true).await
}

async fn get_weekly_csv(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    get_period_csv(state, headers, id, false).await
}

async fn get_period_csv(
    state: AppState,
    headers: HeaderMap,
    id: String,
    daily: bool,
) -> Result<Response, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    let record = state
        .store
        .get(&id)
        .map_err(to_api_error)?
        .ok_or_else(|| ApiError::not_found(format!("experiment {id} does not exist")))?;
    ensure_succeeded(&record)?;
    let analysis = analyze(&record).ok_or_else(|| {
        ApiError::internal(
            "ANALYSIS_DECODE_ERROR",
            "stored result or samples are missing, empty, corrupt, or not a result object",
        )
    })?;
    let csv = if daily {
        daily_csv(&analysis)
    } else {
        weekly_csv(&analysis)
    };
    let mut response = (StatusCode::OK, csv).into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/csv; charset=utf-8"),
    );
    if let Ok(value) = HeaderValue::from_str(&format!(
        "attachment; filename=\"experiment-{}-{}.csv\"",
        record.id,
        if daily { "daily" } else { "weekly" }
    )) {
        response
            .headers_mut()
            .insert(header::CONTENT_DISPOSITION, value);
    }
    Ok(response)
}

async fn get_report_markdown(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    let record = state
        .store
        .get(&id)
        .map_err(to_api_error)?
        .ok_or_else(|| ApiError::not_found(format!("experiment {id} does not exist")))?;
    ensure_succeeded(&record)?;
    let result_json = record.result_json.as_deref().ok_or_else(|| {
        ApiError::internal(
            "RESULT_MISSING",
            "experiment is marked succeeded but has no stored result",
        )
    })?;
    let result: Value = serde_json::from_str(result_json)
        .map_err(|error| ApiError::internal("RESULT_DECODE_ERROR", error.to_string()))?;
    if !result.is_object() {
        return Err(ApiError::internal(
            "RESULT_DECODE_ERROR",
            "stored result is JSON but not a result object",
        ));
    }
    let report = report_markdown(&record);
    let mut response = (StatusCode::OK, report).into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/markdown; charset=utf-8"),
    );
    if let Ok(value) =
        HeaderValue::from_str(&format!("inline; filename=\"experiment-{}.md\"", record.id))
    {
        response
            .headers_mut()
            .insert(header::CONTENT_DISPOSITION, value);
    }
    Ok(response)
}

async fn not_found() -> ApiError {
    ApiError::not_found_with_code("ROUTE_NOT_FOUND", "the requested API route does not exist")
        .with_instance("urn:aquapilot:route")
}

fn check_json_content_type(headers: &HeaderMap) -> Result<(), ApiError> {
    let content_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("");
    let is_json = content_type
        .trim()
        .parse::<mime::Mime>()
        .is_ok_and(|media| media.essence_str().eq_ignore_ascii_case("application/json"));
    if !is_json {
        return Err(ApiError::new(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "UNSUPPORTED_MEDIA_TYPE",
            "Unsupported media type",
            "Content-Type must be application/json",
        ));
    }
    Ok(())
}

fn ensure_succeeded(record: &ExperimentRecord) -> Result<(), ApiError> {
    match record.status.as_str() {
        "succeeded" => Ok(()),
        "failed" => Err(ApiError::conflict(
            "EXPERIMENT_FAILED",
            "experiment failed; no successful output is available",
        )),
        "cancelled" => Err(ApiError::conflict(
            "EXPERIMENT_CANCELLED",
            "experiment was cancelled; no successful output is available",
        )),
        other => Err(ApiError::conflict(
            "EXPERIMENT_NOT_SUCCEEDED",
            format!("experiment is {other}; wait until it succeeds"),
        )),
    }
}

async fn metrics(State(state): State<AppState>, headers: HeaderMap) -> Result<Response, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    let uptime = state.started.elapsed().as_secs();
    let text = prometheus_text(&state.store, env!("CARGO_PKG_VERSION"), uptime);
    let mut response = (StatusCode::OK, text).into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; version=0.0.4; charset=utf-8"),
    );
    Ok(response)
}

async fn create_study(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, ApiError> {
    check_json_content_type(&headers)?;
    let auth = state.authorize(&headers, Role::Operator)?;
    state.security.check_rate(&auth.rate_subject)?;
    let request: StudyRequest = parse_request_json(&body, "study request")?;
    let idempotency = parse_idempotency_key(&headers)?;
    let key_hash = idempotency
        .as_deref()
        .map(|value| sha256_hex(value.as_bytes()));
    let request_hash = sha256_hex(&body);
    let ids: Vec<String> = (0..24).map(|_| uuid::Uuid::new_v4().to_string()).collect();
    let expanded = request.expand(&ids).map_err(ApiError::invalid_request)?;
    let spec_json = serde_json::to_string(&request)
        .map_err(|error| ApiError::internal("SERIALIZE_ERROR", error.to_string()))?;
    let child_specs: Vec<StudyChildSpec> = expanded
        .children
        .iter()
        .zip(expanded.assignments.iter())
        .map(|(child, assignment)| {
            Ok(StudyChildSpec {
                id: assignment.id.clone(),
                name: child.name.clone(),
                model: child.model.as_str().to_owned(),
                request_json: serde_json::to_string(child)
                    .map_err(|error| ApiError::internal("SERIALIZE_ERROR", error.to_string()))?,
            })
        })
        .collect::<Result<Vec<_>, ApiError>>()?;
    let study_id = uuid::Uuid::new_v4().to_string();
    let outcome = state
        .store
        .create_study(
            &study_id,
            request.name.trim(),
            &spec_json,
            &child_specs,
            key_hash.as_deref(),
            &request_hash,
        )
        .map_err(to_api_error)?;
    let status = if outcome.created {
        StatusCode::ACCEPTED
    } else {
        StatusCode::OK
    };
    let body = Json(study_detail(&outcome.record, &outcome.children));
    let mut response = (status, body).into_response();
    response.headers_mut().insert(
        header::LOCATION,
        HeaderValue::from_str(&format!("/api/v1/studies/{}", outcome.record.id))
            .expect("study location is ASCII"),
    );
    Ok(response)
}

async fn list_studies(
    State(state): State<AppState>,
    headers: HeaderMap,
    query: Result<Query<ListQuery>, QueryRejection>,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    let query = parse_query(query)?;
    if let Some(status) = query.status.as_deref() {
        if !matches!(
            status,
            "queued" | "running" | "succeeded" | "partial" | "failed" | "cancelled" | "empty"
        ) {
            return Err(ApiError::bad_request(
                "INVALID_STATUS_FILTER",
                "status must be one of queued, running, succeeded, partial, failed, cancelled, empty",
            ));
        }
    }
    let limit = bounded_limit(query.limit, 100)?;
    let cursor = query.cursor.as_deref().map(parse_cursor).transpose()?;
    let (records, next) = state
        .store
        .list_studies_keyset(
            query.status.as_deref(),
            limit,
            cursor.as_ref().map(|(created, id)| (*created, id.as_str())),
        )
        .map_err(to_api_error)?;
    let mut items = Vec::new();
    for record in records {
        let children = state.store.study_children(&record).map_err(to_api_error)?;
        items.push(study_detail(&record, &children));
    }
    Ok(Json(json!({"items": items, "next_cursor": next})))
}

async fn get_study(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    let record = state
        .store
        .get_study(&id)
        .map_err(to_api_error)?
        .ok_or_else(|| not_found_error("study", &id))?;
    let children = state.store.study_children(&record).map_err(to_api_error)?;
    Ok(Json(study_detail(&record, &children)))
}

async fn cancel_study(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let auth = state.authorize(&headers, Role::Operator)?;
    state.security.check_rate(&auth.rate_subject)?;
    let record = state
        .store
        .get_study(&id)
        .map_err(to_api_error)?
        .ok_or_else(|| not_found_error("study", &id))?;
    let children = state.store.study_children(&record).map_err(to_api_error)?;
    let mut cancelled = 0;
    let mut requested = 0;
    let mut terminal = 0;
    for child in &children {
        match state.store.cancel(&child.id).map_err(to_api_error)? {
            CancelOutcome::Cancelled => cancelled += 1,
            CancelOutcome::CancelRequested => requested += 1,
            CancelOutcome::Terminal => terminal += 1,
            CancelOutcome::NotFound => {}
        }
    }
    let children = state.store.study_children(&record).map_err(to_api_error)?;
    let mut detail = study_detail(&record, &children);
    detail["cancel"] = json!({
        "cancelled": cancelled,
        "cancel_requested": requested,
        "already_terminal": terminal,
    });
    Ok(Json(detail))
}

async fn get_study_report(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    let record = state
        .store
        .get_study(&id)
        .map_err(to_api_error)?
        .ok_or_else(|| not_found_error("study", &id))?;
    let children = state.store.study_children(&record).map_err(to_api_error)?;
    let mut response = (StatusCode::OK, study_report(&record, &children)).into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/markdown; charset=utf-8"),
    );
    Ok(response)
}

fn parse_idempotency_key(headers: &HeaderMap) -> Result<Option<String>, ApiError> {
    let key = headers
        .get("idempotency-key")
        .map(|value| value.to_str())
        .transpose()
        .map_err(|_| {
            ApiError::bad_request("INVALID_IDEMPOTENCY_KEY", "Idempotency-Key must be ASCII")
        })?
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned);
    if let Some(key) = &key {
        if key.len() > 128 || key.chars().any(char::is_control) {
            return Err(ApiError::bad_request(
                "INVALID_IDEMPOTENCY_KEY",
                "Idempotency-Key must be 1 to 128 ASCII characters",
            ));
        }
    }
    Ok(key)
}

fn not_found_error(kind: &str, id: &str) -> ApiError {
    let code = match kind {
        "study" => "STUDY_NOT_FOUND",
        _ => "EXPERIMENT_NOT_FOUND",
    };
    ApiError::not_found_with_code(code, format!("no {kind} exists with id {id}"))
}

fn parse_request_metadata(raw: &str) -> (Value, Option<String>) {
    match serde_json::from_str::<Value>(raw) {
        Ok(value) if value.is_object() => (value, None),
        Ok(_) => (
            Value::Null,
            Some("request_json is not a JSON object".to_owned()),
        ),
        Err(error) => (Value::Null, Some(error.to_string())),
    }
}

fn experiment_view(record: &ExperimentRecord, include_result: bool, include_spec: bool) -> Value {
    let (request, spec_error): (Value, Option<String>) = if include_spec {
        parse_request_metadata(&record.request_json)
    } else {
        (Value::Null, None)
    };
    let status = if record.status == "running" && record.cancel_requested {
        "cancelling"
    } else {
        record.status.as_str()
    };
    let result: Option<Value> = if include_result {
        record
            .result_json
            .as_deref()
            .and_then(|json| serde_json::from_str(json).ok())
    } else {
        None
    };
    let mut value = json!({
        "id": record.id,
        "name": record.name,
        "model": record.model,
        "status": status,
        "progress": record.progress,
        "created_at": record.created_at,
        "updated_at": record.updated_at,
        "error": record.error,
        "links": {
            "self": format!("/api/v1/experiments/{}", record.id),
            "cancel": format!("/api/v1/experiments/{}/cancel", record.id),
            "samples": format!("/api/v1/experiments/{}/samples.csv", record.id),
            "daily": format!("/api/v1/experiments/{}/daily.csv", record.id),
            "weekly": format!("/api/v1/experiments/{}/weekly.csv", record.id),
            "report": format!("/api/v1/experiments/{}/report.md", record.id),
        },
    });
    if include_spec {
        value["spec"] = request;
        if let Some(error) = spec_error {
            value["spec_error"] = json!(error);
        }
    }
    if include_result {
        if let Some(result) = result {
            value["result"] = result;
        }
        if let Some(analysis) =
            analyze(record).and_then(|analysis| serde_json::to_value(analysis).ok())
        {
            value["analysis"] = analysis;
        }
    }
    value
}

fn period_cell(value: f64, precision: usize) -> String {
    if value.is_finite() {
        format!("{value:.precision$}")
    } else {
        "—".to_owned()
    }
}

fn period_markdown(periods: &[crate::analysis::PeriodSummary]) -> String {
    if periods.is_empty() {
        return "No samples in this period range.\n".to_owned();
    }
    let mut text = String::from(
        "| Period | Samples | COD | BOD5 | SS | NH4-N | TN | TP | DO min | Flow |\n|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|\n",
    );
    for period in periods {
        text.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |\n",
            period.period,
            period.sample_count,
            period_cell(period.cod_mean, 3),
            period
                .bod_mean
                .map_or_else(|| "—".to_owned(), |value| period_cell(value, 3)),
            period_cell(period.ss_mean, 3),
            period_cell(period.nh4_n_mean, 3),
            period_cell(period.tn_mean, 3),
            period_cell(period.tp_mean, 3),
            period_cell(period.do_min, 3),
            period_cell(period.flow_mean, 1)
        ));
    }
    text
}

fn report_markdown(record: &ExperimentRecord) -> String {
    let (request, request_error) = parse_request_metadata(&record.request_json);
    let result: Value = record
        .result_json
        .as_deref()
        .and_then(|json| serde_json::from_str(json).ok())
        .unwrap_or(Value::Null);
    let effluent = result
        .get("effluent")
        .or_else(|| result.get("asm2d").and_then(|value| value.get("effluent")))
        .cloned()
        .unwrap_or(Value::Null);
    let mut report = String::new();
    report.push_str(&format!(
        "# Experiment `{}` — {}\n\n",
        record.id,
        markdown_text(&record.name)
    ));
    report.push_str(&format!("- Model: `{}`\n", record.model));
    report.push_str(&format!("- Status: `{}`\n", record.status));
    report.push_str(&format!("- Created: `{}`\n", record.created_at));
    report.push_str(&format!("- Updated: `{}`\n", record.updated_at));
    report.push_str(&format!("- Progress: {:.1}%\n", record.progress * 100.0));
    if let Some(error) = request_error {
        report.push_str(&format!(
            "- Request metadata: **unavailable** — {}\n",
            markdown_text(&error)
        ));
    }
    report.push('\n');
    report.push_str("## Effluent (final state)\n\n");
    report.push_str("| Metric | Value | Unit |\n|---|---:|---|\n");
    for (key, unit) in [
        ("cod", "mg/L"),
        ("bod5_mg_l", "mg/L"),
        ("ss", "mg/L"),
        ("nh4_n", "mg/L"),
        ("tn", "mg/L"),
        ("tp", "mg/L"),
        ("po4_p", "mg/L"),
        ("flow_m3_h", "m3/h"),
        ("do", "mg/L"),
    ] {
        if let Some(value) = effluent.get(key).and_then(Value::as_f64) {
            report.push_str(&format!("| {} | {:.4} | {} |\n", key, value, unit));
        }
    }
    if effluent.get("bod5_mg_l").and_then(Value::as_f64).is_none() {
        report.push_str("| bod5_mg_l | n/a (explicitly absent for this model) | mg/L |\n");
    }
    report.push_str("\n## Mass balance\n\n");
    let balance = result
        .get("whole_balance")
        .or_else(|| result.get("mass_balance"))
        .cloned()
        .unwrap_or(Value::Null);
    if balance.is_object() {
        report.push_str("```json\n");
        report.push_str(&serde_json::to_string_pretty(&balance).unwrap_or_default());
        report.push_str("\n```\n");
    } else {
        report.push_str("No mass-balance object in the final snapshot.\n");
    }
    if let Some(analysis) = analyze(record) {
        report.push_str("\n## Scorecard\n\n");
        report.push_str(&format!(
            "- Grade: **{}** (effluent score {:.1}/100, {}/{} limits passed)\n",
            analysis.scorecard.grade,
            analysis.scorecard.score,
            analysis.scorecard.passed,
            analysis.scorecard.total
        ));
        if let Some(closed) = analysis.scorecard.mass_balance_closed {
            let residual = analysis
                .scorecard
                .max_balance_residual_pct
                .map(|value| format!("{value:.2}%"))
                .unwrap_or_else(|| "not provided".to_owned());
            report.push_str(&format!(
                "- Mass balance closed: `{}`; max residual: {}\n",
                closed, residual
            ));
        }
        report.push_str(&format!("- Applicability: `{}`\n", analysis.applicability));
        report.push_str("\n## Alarms\n\n");
        if analysis.alarms.is_empty() {
            report.push_str("No alarms.\n");
        } else {
            report.push_str("| Code | Severity | Scope | Message |\n|---|---|---|---|\n");
            for alarm in &analysis.alarms {
                report.push_str(&format!(
                    "| `{}` | {} | {} | {} |\n",
                    alarm.code, alarm.severity, alarm.scope, alarm.message
                ));
            }
            report.push_str("\n### Alarm explanations\n\n");
            for alarm in &analysis.alarms {
                if alarm.evidence.is_empty()
                    && alarm.possible_causes.is_empty()
                    && alarm.recommended_actions.is_empty()
                {
                    continue;
                }
                report.push_str(&format!("- **`{}`**\n", alarm.code));
                if !alarm.evidence.is_empty() {
                    report.push_str(&format!("  - Evidence: {}\n", alarm.evidence.join("；")));
                }
                if !alarm.possible_causes.is_empty() {
                    report.push_str(&format!(
                        "  - Possible causes: {}\n",
                        alarm.possible_causes.join("；")
                    ));
                }
                if !alarm.recommended_actions.is_empty() {
                    report.push_str(&format!(
                        "  - Recommended actions: {}\n",
                        alarm.recommended_actions.join("；")
                    ));
                }
            }
        }
        report.push_str("\n## Daily averages\n\n");
        report.push_str(&period_markdown(&analysis.daily));
        report.push_str("\n## Weekly averages\n\n");
        report.push_str(&period_markdown(&analysis.weekly));
        report.push_str("\n## Data quality\n\n");
        report.push_str(&format!(
            "- Samples: {}; finite: {}; duplicate minutes: {}\n- Missing optional fields: `{}`\n- BOD5 explicit: `{}`\n",
            analysis.data_quality.sample_count,
            analysis.data_quality.finite_sample_count,
            analysis.data_quality.duplicate_minutes,
            analysis.data_quality.missing_optional_fields.join(", "),
            analysis.data_quality.bod5_explicit
        ));
        if let Some(method) = &analysis.data_quality.bod5_method {
            report.push_str(&format!("- BOD5 basis: {}\n", markdown_text(method)));
        } else {
            report.push_str("- BOD5 basis: explicitly absent (not fabricated, not zero-filled)\n");
        }
    } else {
        report.push_str(
            "\n## Scorecard\n\nAnalysis unavailable: stored result or samples are missing/corrupt.\n",
        );
    }
    report.push_str("\n## Reproduction\n\n");
    report.push_str(
        "Submit the same `spec` body to `POST /api/v1/experiments` with the same\n\
         `Idempotency-Key` to replay this experiment, or omit the key to run it again.\n",
    );
    report.push_str("\n## Request spec\n\n```json\n");
    report.push_str(&serde_json::to_string_pretty(&request).unwrap_or_default());
    report.push_str("\n```\n");
    report
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    hex::encode(digest)
}

/// Data-reading endpoints that need a bearer token once auth is enabled:
/// `viewer` for everything except `/api/v1/industrial/audit` (admin only).
/// `/api/health`, `/api/auth-required`, `/api/openapi.json`, `/api/v1/presets`
/// and `/` stay public so probes and the HTML shell keep working without a token.
pub(crate) const AUTH_READ_PATHS: [&str; 55] = [
    "/api/metrics",
    "/api/v1/auth/me",
    "/api/v1/assets",
    "/api/v1/assets/{id}",
    "/api/v1/maintenance/orders",
    "/api/v1/spare-parts",
    "/api/v1/spare-parts/{id}",
    "/api/v1/industrial/points",
    "/api/v1/industrial/adapters",
    "/api/v1/industrial/audit",
    "/api/v1/watchdog",
    "/api/v1/automation/field-state",
    "/api/v1/automation/field-confirmations",
    "/api/v1/ai/status",
    "/api/v1/ai/models",
    "/api/v1/ai/cycles",
    "/api/v1/ai/cycles/{id}",
    "/api/v1/experiments",
    "/api/v1/experiments/{id}",
    "/api/v1/experiments/{id}/events",
    "/api/v1/experiments/{id}/samples.csv",
    "/api/v1/experiments/{id}/daily.csv",
    "/api/v1/experiments/{id}/weekly.csv",
    "/api/v1/experiments/{id}/report.md",
    "/api/v1/studies",
    "/api/v1/studies/{id}",
    "/api/v1/studies/{id}/report.md",
    "/api/v1/benchmarks",
    "/api/v1/standards/industrial",
    "/api/v1/datasets",
    "/api/v1/datasets/sample",
    "/api/v1/datasets/public",
    "/api/v1/datasets/{id}",
    "/api/v1/calibrations",
    "/api/v1/calibrations/{id}",
    "/api/v1/estimation/runs",
    "/api/v1/estimation/runs/{id}",
    "/api/v1/autolab/runs",
    "/api/v1/autolab/runs/{id}",
    "/api/v1/knowledge",
    "/api/v1/knowledge/{id}",
    "/api/v1/strategies",
    "/api/v1/strategies/{id}",
    "/api/v1/ml/device",
    "/api/v1/ml/datasets",
    "/api/v1/ml/datasets/{id}",
    "/api/v1/ml/datasets/{id}/csv",
    "/api/v1/ml/runs",
    "/api/v1/ml/runs/{id}",
    "/api/v1/ml/runs/{id}/report.md",
    "/api/v1/workflows",
    "/api/v1/workflows/templates",
    "/api/v1/workflows/{id}",
    "/api/v1/workflow-runs",
    "/api/v1/workflow-runs/{id}",
];

// ---------------------------------------------------------------------------
// ML laboratory + workflow orchestration handlers

#[derive(Deserialize)]
struct MlSplitPreviewRequest {
    target: String,
    #[serde(default)]
    features: Vec<String>,
    #[serde(default)]
    split: SplitSpec,
}

#[derive(Deserialize)]
struct MlPredictRequest {
    rows: Vec<HashMap<String, f64>>,
}

fn ml_dataset_not_found(id: &str) -> ApiError {
    ApiError::not_found_with_code(
        "ML_DATASET_NOT_FOUND",
        format!("ML dataset {id} does not exist"),
    )
}

fn ml_run_not_found(id: &str) -> ApiError {
    ApiError::not_found_with_code("ML_RUN_NOT_FOUND", format!("ML run {id} does not exist"))
}

fn workflow_not_found(id: &str) -> ApiError {
    ApiError::not_found_with_code(
        "WORKFLOW_NOT_FOUND",
        format!("workflow {id} does not exist"),
    )
}

fn workflow_run_not_found(id: &str) -> ApiError {
    ApiError::not_found_with_code(
        "WORKFLOW_RUN_NOT_FOUND",
        format!("workflow run {id} does not exist"),
    )
}

async fn get_ml_device(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    Ok(Json(ml::device_info()))
}

async fn list_ml_datasets(
    State(state): State<AppState>,
    headers: HeaderMap,
    query: Result<Query<AiCycleListQuery>, QueryRejection>,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    let limit = bounded_limit(parse_query(query)?.limit, 100)?;
    let records = state.store.list_ml_datasets(limit).map_err(to_api_error)?;
    Ok(Json(json!({
        "items": records.iter().map(|record| ml::dataset_view(record, false)).collect::<Vec<_>>(),
    })))
}

async fn create_ml_dataset(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, ApiError> {
    check_json_content_type(&headers)?;
    let auth = state.authorize(&headers, Role::Operator)?;
    state.security.check_rate(&auth.rate_subject)?;
    let request: MlDatasetRequest = parse_request_json(&body, "ML dataset request")?;
    let (table, note) =
        ml::build_dataset_table(&state.store, &request).map_err(ApiError::invalid_request)?;
    let record = ml::make_ml_dataset_record(&request.name, &request.source, &table, note);
    state
        .store
        .insert_ml_dataset(&record)
        .map_err(to_api_error)?;
    state
        .store
        .append_audit(
            "ml.dataset.created",
            &auth.subject,
            &record.id,
            None,
            Some(record.row_count as f64),
            &format!(
                "source={} rows={} sha256={}",
                record.source, record.row_count, record.sha256
            ),
        )
        .map_err(to_api_error)?;
    let mut response = (StatusCode::CREATED, Json(ml::dataset_view(&record, true))).into_response();
    if let Ok(value) = HeaderValue::from_str(&format!("/api/v1/ml/datasets/{}", record.id)) {
        response.headers_mut().insert(header::LOCATION, value);
    }
    Ok(response)
}

async fn get_ml_dataset(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    let record = state
        .store
        .get_ml_dataset(&id)
        .map_err(to_api_error)?
        .ok_or_else(|| ml_dataset_not_found(&id))?;
    Ok(Json(ml::dataset_view(&record, true)))
}

async fn download_ml_dataset_csv(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    let record = state
        .store
        .get_ml_dataset(&id)
        .map_err(to_api_error)?
        .ok_or_else(|| ml_dataset_not_found(&id))?;
    let mut response = (StatusCode::OK, record.csv_text).into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/csv; charset=utf-8"),
    );
    if let Ok(value) = HeaderValue::from_str(&format!(
        "attachment; filename=\"ml-dataset-{}.csv\"",
        record.id
    )) {
        response
            .headers_mut()
            .insert(header::CONTENT_DISPOSITION, value);
    }
    Ok(response)
}

async fn preview_ml_split(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    check_json_content_type(&headers)?;
    state.authorize(&headers, Role::Viewer)?;
    let request: MlSplitPreviewRequest = parse_request_json(&body, "split preview request")?;
    let record = state
        .store
        .get_ml_dataset(&id)
        .map_err(to_api_error)?
        .ok_or_else(|| ml_dataset_not_found(&id))?;
    let table = ml::table_from_record(&record)
        .map_err(|message| ApiError::internal("ML_DATASET_CORRUPT", message))?;
    let target_idx = table
        .columns
        .iter()
        .position(|c| c == &request.target)
        .ok_or_else(|| {
            ApiError::invalid_request(vec![FieldError {
                field: "target".to_owned(),
                code: "not_found".to_owned(),
                detail: format!("target column `{}` not found", request.target),
            }])
        })?;
    let feature_idx: Vec<usize> = request
        .features
        .iter()
        .filter_map(|f| table.columns.iter().position(|c| c == f))
        .collect();
    let mut complete = 0usize;
    let mut example_rows = Vec::new();
    for (ri, row) in table.rows.iter().enumerate() {
        let y = row.get(target_idx).copied().filter(|v| v.is_finite());
        let fs: Option<Vec<f64>> = feature_idx
            .iter()
            .map(|fi| row.get(*fi).copied().filter(|v| v.is_finite()))
            .collect();
        if y.is_some() && fs.is_some() {
            complete += 1;
            if example_rows.len() < 5 {
                example_rows.push(ri);
            }
        }
    }
    let split = ml::split_indices(complete, &request.split).map_err(|message| {
        ApiError::invalid_request(vec![FieldError {
            field: "split".to_owned(),
            code: "invalid".to_owned(),
            detail: message,
        }])
    })?;
    Ok(Json(json!({
        "dataset_id": id,
        "target": request.target,
        "features": request.features,
        "n_total": table.rows.len(),
        "n_complete": complete,
        "n_train": split.train.len(),
        "n_val": split.val.len(),
        "n_test": split.test.len(),
        "split": request.split,
        "example_rows": example_rows,
        "note": "complete-case rows for selected target + features; chronological keeps dataset row order, random shuffles with the seed",
    })))
}

async fn list_ml_runs(
    State(state): State<AppState>,
    headers: HeaderMap,
    query: Result<Query<AiCycleListQuery>, QueryRejection>,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    let limit = bounded_limit(parse_query(query)?.limit, 100)?;
    let records = state.store.list_ml_runs(limit).map_err(to_api_error)?;
    Ok(Json(json!({
        "items": records.iter().map(ml::run_view).collect::<Vec<_>>(),
        "models": ml::MODELS,
    })))
}

async fn create_ml_run(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, ApiError> {
    check_json_content_type(&headers)?;
    let auth = state.authorize(&headers, Role::Operator)?;
    state.security.check_rate(&auth.rate_subject)?;
    let request: MlRunRequest = parse_request_json(&body, "ML run request")?;
    let record =
        ml::start_run(&state.store, &request, &auth.subject).map_err(ApiError::invalid_request)?;
    let mut response = (
        StatusCode::ACCEPTED,
        Json(json!({
            "run": ml::run_view(&record),
            "status_url": format!("/api/v1/ml/runs/{}", record.id),
        })),
    )
        .into_response();
    if let Ok(value) = HeaderValue::from_str(&format!("/api/v1/ml/runs/{}", record.id)) {
        response.headers_mut().insert(header::LOCATION, value);
    }
    Ok(response)
}

async fn get_ml_run(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    let record = state
        .store
        .get_ml_run(&id)
        .map_err(to_api_error)?
        .ok_or_else(|| ml_run_not_found(&id))?;
    Ok(Json(ml::run_view(&record)))
}

async fn get_ml_run_model_card(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    let record = state
        .store
        .get_ml_run(&id)
        .map_err(to_api_error)?
        .ok_or_else(|| ml_run_not_found(&id))?;
    let dataset_hash = state
        .store
        .get_ml_dataset(&record.dataset_id)
        .ok()
        .flatten()
        .map(|dataset| dataset.sha256)
        .unwrap_or_default();
    let features: Vec<String> = serde_json::from_str(&record.features_json).unwrap_or_default();
    let metrics: Value = record
        .metrics_json
        .as_deref()
        .and_then(|raw| serde_json::from_str(raw).ok())
        .unwrap_or_else(|| json!({}));
    let hyperparameters: Value =
        serde_json::from_str(&record.params_json).unwrap_or_else(|_| json!({}));
    let training_note = match (&record.error, record.status.as_str()) {
        (Some(error), _) => format!("run {} failed: {error}", record.id),
        (None, status) => format!(
            "run {} status={status}; AquaPilot synthetic/real dataset run",
            record.id
        ),
    };
    let card = crate::mlops::ModelCard {
        model_name: record.model_name.clone(),
        model_kind: record.model_kind.clone(),
        dataset_id: record.dataset_id.clone(),
        dataset_hash,
        features,
        target: record.target.clone(),
        metrics,
        hyperparameters,
        training_note,
    };
    let markdown = card.to_markdown();
    Ok(Json(json!({"card": card, "markdown": markdown})))
}

async fn get_ml_run_report(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    let record = state
        .store
        .get_ml_run(&id)
        .map_err(to_api_error)?
        .ok_or_else(|| ml_run_not_found(&id))?;
    let report = record
        .report_md
        .unwrap_or_else(|| "# 训练尚未完成\n".to_owned());
    let mut response = (StatusCode::OK, report).into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/markdown; charset=utf-8"),
    );
    if let Ok(value) =
        HeaderValue::from_str(&format!("attachment; filename=\"ml-run-{}.md\"", record.id))
    {
        response
            .headers_mut()
            .insert(header::CONTENT_DISPOSITION, value);
    }
    Ok(response)
}

async fn predict_ml_run(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    check_json_content_type(&headers)?;
    let auth = state.authorize(&headers, Role::Viewer)?;
    state.security.check_rate(&auth.rate_subject)?;
    let request: MlPredictRequest = parse_request_json(&body, "ML predict request")?;
    if request.rows.is_empty() || request.rows.len() > 500 {
        return Err(ApiError::invalid_request(vec![FieldError {
            field: "rows".to_owned(),
            code: "range".to_owned(),
            detail: "rows must contain 1-500 feature objects".to_owned(),
        }]));
    }
    let record = state
        .store
        .get_ml_run(&id)
        .map_err(to_api_error)?
        .ok_or_else(|| ml_run_not_found(&id))?;
    if record.status != "succeeded" {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "ML_RUN_NOT_READY",
            "ML run not ready",
            format!("ML run {id} is {}", record.status),
        ));
    }
    let predictions = ml::predict_with_artifact(&record, &request.rows).map_err(|message| {
        ApiError::invalid_request(vec![FieldError {
            field: "rows".to_owned(),
            code: "invalid_features".to_owned(),
            detail: message,
        }])
    })?;
    Ok(Json(json!({
        "run_id": record.id,
        "model_name": record.model_name,
        "model_kind": record.model_kind,
        "target": record.target,
        "count": predictions.len(),
        "predictions": predictions.iter().map(|v| (v * 1_000_000.0).round() / 1_000_000.0).collect::<Vec<_>>(),
    })))
}

async fn promote_ml_run(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let auth = state.authorize(&headers, Role::Operator)?;
    state.security.check_rate(&auth.rate_subject)?;
    let promoted = state
        .store
        .promote_ml_run(&id)
        .map_err(to_api_error)?
        .ok_or_else(|| ml_run_not_found(&id))?;
    state
        .store
        .append_audit(
            "ml.model.promoted",
            &auth.subject,
            &id,
            None,
            None,
            &format!(
                "model={} version={} promoted to champion",
                promoted.model_name, promoted.id
            ),
        )
        .map_err(to_api_error)?;
    Ok(Json(
        json!({"run": ml::run_view(&promoted), "model_name": promoted.model_name, "stage": promoted.stage}),
    ))
}

async fn get_workflow_templates(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    Ok(Json(workflow::workflow_templates()))
}

async fn list_workflows(
    State(state): State<AppState>,
    headers: HeaderMap,
    query: Result<Query<AiCycleListQuery>, QueryRejection>,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    let limit = bounded_limit(parse_query(query)?.limit, 100)?;
    let records = state.store.list_workflows(limit).map_err(to_api_error)?;
    Ok(Json(
        json!({"items": records.iter().map(workflow::workflow_view).collect::<Vec<_>>()}),
    ))
}

async fn create_workflow(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, ApiError> {
    check_json_content_type(&headers)?;
    let auth = state.authorize(&headers, Role::Operator)?;
    state.security.check_rate(&auth.rate_subject)?;
    let request: WorkflowRequest = parse_request_json(&body, "workflow request")?;
    let record = workflow::create_workflow_record(&state.store, &request, &auth.subject)
        .map_err(ApiError::invalid_request)?;
    state
        .store
        .append_audit(
            "workflow.created",
            &auth.subject,
            &record.id,
            None,
            None,
            &format!("workflow `{}` v{}", record.name, record.version),
        )
        .map_err(to_api_error)?;
    let mut response =
        (StatusCode::CREATED, Json(workflow::workflow_view(&record))).into_response();
    if let Ok(value) = HeaderValue::from_str(&format!("/api/v1/workflows/{}", record.id)) {
        response.headers_mut().insert(header::LOCATION, value);
    }
    Ok(response)
}

async fn get_workflow(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    let record = state
        .store
        .get_workflow(&id)
        .map_err(to_api_error)?
        .ok_or_else(|| workflow_not_found(&id))?;
    Ok(Json(workflow::workflow_view(&record)))
}

async fn update_workflow(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    check_json_content_type(&headers)?;
    let auth = state.authorize(&headers, Role::Operator)?;
    state.security.check_rate(&auth.rate_subject)?;
    let existing = state
        .store
        .get_workflow(&id)
        .map_err(to_api_error)?
        .ok_or_else(|| workflow_not_found(&id))?;
    let request: WorkflowRequest = parse_request_json(&body, "workflow request")?;
    let record = workflow::update_workflow_record(&state.store, &existing, &request, &auth.subject)
        .map_err(ApiError::invalid_request)?;
    state
        .store
        .append_audit(
            "workflow.updated",
            &auth.subject,
            &record.id,
            None,
            None,
            &format!("workflow `{}` v{}", record.name, record.version),
        )
        .map_err(to_api_error)?;
    Ok(Json(workflow::workflow_view(&record)))
}

async fn delete_workflow(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let auth = state.authorize(&headers, Role::Operator)?;
    state.security.check_rate(&auth.rate_subject)?;
    let deleted = state.store.delete_workflow(&id).map_err(to_api_error)?;
    if !deleted {
        return Err(workflow_not_found(&id));
    }
    state
        .store
        .append_audit(
            "workflow.deleted",
            &auth.subject,
            &id,
            None,
            None,
            "workflow deleted",
        )
        .map_err(to_api_error)?;
    Ok(Json(json!({"deleted": true, "id": id})))
}

async fn run_workflow(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Bytes,
) -> Result<Response, ApiError> {
    check_json_content_type(&headers)?;
    let auth = state.authorize(&headers, Role::Operator)?;
    state.security.check_rate(&auth.rate_subject)?;
    let existing = state
        .store
        .get_workflow(&id)
        .map_err(to_api_error)?
        .ok_or_else(|| workflow_not_found(&id))?;
    let params: WorkflowRunParams = if body.iter().all(|b| b.is_ascii_whitespace()) {
        WorkflowRunParams::default()
    } else {
        parse_request_json(&body, "workflow run params")?
    };
    let run = workflow::start_workflow_run(&state.store, &existing, &params, &auth.subject)
        .map_err(ApiError::invalid_request)?;
    let mut response = (
        StatusCode::ACCEPTED,
        Json(json!({
            "run": workflow::workflow_run_view(&run),
            "status_url": format!("/api/v1/workflow-runs/{}", run.id),
        })),
    )
        .into_response();
    if let Ok(value) = HeaderValue::from_str(&format!("/api/v1/workflow-runs/{}", run.id)) {
        response.headers_mut().insert(header::LOCATION, value);
    }
    Ok(response)
}

async fn list_workflow_runs(
    State(state): State<AppState>,
    headers: HeaderMap,
    query: Result<Query<AiCycleListQuery>, QueryRejection>,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    let limit = bounded_limit(parse_query(query)?.limit, 100)?;
    let records = state
        .store
        .list_workflow_runs(limit)
        .map_err(to_api_error)?;
    Ok(Json(
        json!({"items": records.iter().map(workflow::workflow_run_view).collect::<Vec<_>>()}),
    ))
}

async fn get_workflow_run(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    state.authorize(&headers, Role::Viewer)?;
    let record = state
        .store
        .get_workflow_run(&id)
        .map_err(to_api_error)?
        .ok_or_else(|| workflow_run_not_found(&id))?;
    Ok(Json(workflow::workflow_run_view(&record)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    fn request(body: Value) -> Request<Body> {
        request_with_key(body, "test-key")
    }

    fn request_with_key(body: Value, key: &str) -> Request<Body> {
        Request::builder()
            .method("POST")
            .uri("/api/v1/experiments")
            .header(header::CONTENT_TYPE, "application/json")
            .header("Idempotency-Key", key)
            .body(Body::from(serde_json::to_vec(&body).expect("json")))
            .expect("request")
    }

    fn minimal_body(name: &str) -> Value {
        let config: Value = serde_json::from_str(include_str!("../../../fixtures/a2o-asm2d.json"))
            .expect("ASM2d fixture");
        json!({
            "name": name,
            "model": "asm2d",
            "config": config,
            "duration_min": 30.0,
            "dt_min": 1.0
        })
    }

    async fn body_json(response: Response) -> Value {
        let bytes = response
            .into_body()
            .collect()
            .await
            .expect("body")
            .to_bytes();
        serde_json::from_slice(&bytes).expect("json response")
    }

    #[tokio::test]
    async fn study_create_detail_report_replay_and_conflict() {
        let store = Store::in_memory(8).expect("store");
        let router = build_router(store);
        let body = json!({
            "name": "study-api",
            "base": {
                "model": "asm2d",
                "config": serde_json::from_str::<Value>(include_str!("../../../fixtures/a2o-asm2d.json")).expect("fixture"),
                "duration_min": 30.0
            },
            "variants": [
                {"name": "do-2", "controls": {"do_setpoint": 2.0}},
                {"name": "do-1", "controls": {"do_setpoint": 1.0}}
            ],
            "objectives": [{"metric": "effluent.cod", "direction": "min"}]
        });
        let request = Request::builder()
            .method("POST")
            .uri("/api/v1/studies")
            .header(header::CONTENT_TYPE, "application/json")
            .header("Idempotency-Key", "study-key")
            .body(Body::from(serde_json::to_vec(&body).expect("json")))
            .expect("request");
        let response = router.clone().oneshot(request).await.expect("post");
        assert_eq!(response.status(), StatusCode::ACCEPTED);
        let location = response
            .headers()
            .get(header::LOCATION)
            .expect("location")
            .to_str()
            .expect("location text")
            .to_owned();
        let created = body_json(response).await;
        let id = created["id"].as_str().expect("id").to_owned();
        assert_eq!(location, format!("/api/v1/studies/{id}"));
        assert_eq!(created["children"].as_array().expect("children").len(), 2);
        assert_eq!(created["status"], "queued");

        let same = Request::builder()
            .method("POST")
            .uri("/api/v1/studies")
            .header(header::CONTENT_TYPE, "application/json")
            .header("Idempotency-Key", "study-key")
            .body(Body::from(serde_json::to_vec(&body).expect("json")))
            .expect("request");
        let response = router.clone().oneshot(same).await.expect("replay");
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(body_json(response).await["id"], id);

        let detail = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/api/v1/studies/{id}"))
                    .body(Body::empty())
                    .expect("detail"),
            )
            .await
            .expect("detail");
        assert_eq!(detail.status(), StatusCode::OK);
        assert_eq!(
            body_json(detail).await["aggregate"]["variants"]
                .as_array()
                .expect("variants")
                .len(),
            2
        );

        let report = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/api/v1/studies/{id}/report.md"))
                    .body(Body::empty())
                    .expect("report"),
            )
            .await
            .expect("report");
        assert_eq!(report.status(), StatusCode::OK);
        assert_eq!(
            report.headers().get(header::CONTENT_TYPE).expect("type"),
            "text/markdown; charset=utf-8"
        );

        let mut changed = body;
        changed["name"] = json!("study-api-2");
        let conflict = Request::builder()
            .method("POST")
            .uri("/api/v1/studies")
            .header(header::CONTENT_TYPE, "application/json")
            .header("Idempotency-Key", "study-key")
            .body(Body::from(serde_json::to_vec(&changed).expect("json")))
            .expect("request");
        let response = router.oneshot(conflict).await.expect("conflict");
        assert_eq!(response.status(), StatusCode::CONFLICT);
    }

    #[test]
    fn corrupt_request_json_is_reported_instead_of_silently_null() {
        let record = crate::store::ExperimentRecord {
            id: "exp-corrupt".to_owned(),
            name: "corrupt".to_owned(),
            model: "asm1".to_owned(),
            status: "succeeded".to_owned(),
            progress: 1.0,
            cancel_requested: false,
            created_at: 1,
            updated_at: 1,
            request_json: "{bad json".to_owned(),
            error: None,
            result_json: Some("{}".to_owned()),
            samples_json: Some("[]".to_owned()),
            idempotency_key_hash: None,
            request_hash: None,
        };
        let view = experiment_view(&record, false, true);
        assert_eq!(view["spec"], Value::Null);
        assert!(view["spec_error"]
            .as_str()
            .is_some_and(|text| text.contains("key")));
        let report = report_markdown(&record);
        assert!(
            report.contains("Request metadata: **unavailable**"),
            "{report}"
        );

        let mut array_record = record;
        array_record.request_json = "[]".to_owned();
        let view = experiment_view(&array_record, false, true);
        assert_eq!(view["spec"], Value::Null);
        assert!(view["spec_error"]
            .as_str()
            .is_some_and(|text| text.contains("not a JSON object")));
    }

    #[tokio::test]
    async fn removed_legacy_monitoring_routes_are_not_served() {
        let router = build_router(Store::in_memory(2).expect("store"));
        for path in [
            "/api/snapshot",
            "/api/topology",
            "/api/history/snapshots",
            "/api/standards",
            "/api/limits",
        ] {
            let response = router
                .clone()
                .oneshot(
                    Request::builder()
                        .uri(path)
                        .body(Body::empty())
                        .expect("legacy route request"),
                )
                .await
                .expect("legacy route response");
            assert_eq!(response.status(), StatusCode::NOT_FOUND, "{path}");
        }

        let metrics = router
            .oneshot(
                Request::builder()
                    .uri("/api/metrics")
                    .body(Body::empty())
                    .expect("metrics"),
            )
            .await
            .expect("metrics response");
        assert_eq!(metrics.status(), StatusCode::OK);
        assert_eq!(
            metrics.headers().get(header::CONTENT_TYPE).expect("type"),
            "text/plain; version=0.0.4; charset=utf-8"
        );
        let body = axum::body::to_bytes(metrics.into_body(), usize::MAX)
            .await
            .expect("metrics body");
        let text = String::from_utf8(body.to_vec()).expect("utf8 metrics");
        assert!(text.contains("aquapilot_info{version="), "{text}");
        assert!(!text.contains("legacy-read-projection"), "{text}");
    }

    #[tokio::test]
    async fn create_replay_conflict_and_validation() {
        let store = Store::in_memory(2).expect("store");
        let router = build_router(store);
        let body = minimal_body("api-test");
        let response = router
            .clone()
            .oneshot(request(body.clone()))
            .await
            .expect("post");
        assert_eq!(response.status(), StatusCode::ACCEPTED);
        let created = body_json(response).await;
        let id = created["id"].as_str().expect("id").to_owned();
        assert_eq!(created["status"], "queued");

        let replay = router
            .clone()
            .oneshot(request(body.clone()))
            .await
            .expect("replay");
        assert_eq!(replay.status(), StatusCode::OK);
        let replay_body = body_json(replay).await;
        assert_eq!(replay_body["id"], id);

        let mut changed = body;
        changed["name"] = json!("api-test-2");
        let conflict = router
            .clone()
            .oneshot(request(changed))
            .await
            .expect("conflict");
        assert_eq!(conflict.status(), StatusCode::CONFLICT);
        assert_eq!(
            conflict
                .headers()
                .get(header::CONTENT_TYPE)
                .expect("content type"),
            "application/problem+json"
        );

        let bad = Request::builder()
            .method("POST")
            .uri("/api/v1/experiments")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(r#"{"name":"","model":"asm2d","config":{}}"#))
            .expect("bad request");
        let response = router.oneshot(bad).await.expect("validation");
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let problem = body_json(response).await;
        assert_eq!(problem["code"], "VALIDATION_FAILED");
        assert!(!problem["errors"].as_array().expect("errors").is_empty());
    }

    #[tokio::test]
    async fn detail_analysis_daily_weekly_and_report_routes() {
        let store = Store::in_memory(2).expect("store");
        let router = build_router(store.clone());
        let response = router
            .clone()
            .oneshot(request(minimal_body("analysis-route")))
            .await
            .expect("post");
        let created = body_json(response).await;
        let id = created["id"].as_str().expect("id").to_owned();
        let record = store.claim_next().expect("claim").expect("queued record");
        assert_eq!(record.id, id);

        let samples = vec![
            Sample {
                minute: 0.0,
                flow_m3_h: 1000.0,
                cod: 30.0,
                bod: Some(8.0),
                ss: 2.0,
                nh4_n: 1.0,
                tn: 8.0,
                tp: 0.1,
                po4_p: Some(0.05),
                ph: Some(7.0),
                temperature_c: Some(20.0),
                do_mg_l: 2.0,
                mlss: Some(3000.0),
                srt_d: Some(15.0),
                energy_kw: Some(100.0),
                score: None,
                blanket_depth_m: Some(0.5),
            },
            Sample {
                minute: 1440.0,
                flow_m3_h: 1000.0,
                cod: 30.0,
                bod: Some(8.0),
                ss: 2.0,
                nh4_n: 1.0,
                tn: 8.0,
                tp: 0.1,
                po4_p: Some(0.05),
                ph: Some(7.0),
                temperature_c: Some(20.0),
                do_mg_l: 2.0,
                mlss: Some(3000.0),
                srt_d: Some(15.0),
                energy_kw: Some(100.0),
                score: None,
                blanket_depth_m: Some(0.5),
            },
        ];
        let result = json!({
            "effluent": {"cod": 30.0, "ss": 2.0, "nh4_n": 1.0, "tn": 8.0, "tp": 0.1, "po4_p": 0.05, "flow_m3_h": 1000.0}
        });
        assert!(store
            .finish_success(
                &id,
                &result.to_string(),
                &serde_json::to_string(&samples).expect("samples")
            )
            .expect("finish"));

        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/api/v1/experiments/{id}"))
                    .body(Body::empty())
                    .expect("detail request"),
            )
            .await
            .expect("detail");
        assert_eq!(response.status(), StatusCode::OK);
        let detail = body_json(response).await;
        assert_eq!(detail["analysis"]["scorecard"]["grade"], "A");
        assert_eq!(detail["analysis"]["scorecard"]["passed"], 7);
        assert_eq!(
            detail["analysis"]["daily"].as_array().expect("daily").len(),
            1
        );

        for suffix in ["daily.csv", "weekly.csv"] {
            let response = router
                .clone()
                .oneshot(
                    Request::builder()
                        .uri(format!("/api/v1/experiments/{id}/{suffix}"))
                        .body(Body::empty())
                        .expect("period csv"),
                )
                .await
                .expect("period csv response");
            assert_eq!(response.status(), StatusCode::OK);
            let bytes = response
                .into_body()
                .collect()
                .await
                .expect("body")
                .to_bytes();
            assert!(bytes.starts_with(b"period,start_minute,end_minute"));
        }

        let response = router
            .oneshot(
                Request::builder()
                    .uri(format!("/api/v1/experiments/{id}/report.md"))
                    .body(Body::empty())
                    .expect("report"),
            )
            .await
            .expect("report response");
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = response
            .into_body()
            .collect()
            .await
            .expect("body")
            .to_bytes();
        let text = std::str::from_utf8(&bytes).expect("utf8");
        assert!(text.contains("## Scorecard"));
        assert!(text.contains("## Daily averages"));
    }

    #[tokio::test]
    async fn topology_validation_compiles_three_stage() {
        let router = build_router(Store::in_memory(2).expect("store"));
        let topology: PlantTopology =
            serde_json::from_str(include_str!("../../../fixtures/three-stage.json"))
                .expect("three-stage fixture");
        let request = Request::builder()
            .method("POST")
            .uri("/api/v1/topologies/validate")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(serde_json::to_string(&topology).expect("json")))
            .expect("request");
        let response = router.clone().oneshot(request).await.expect("validate");
        assert_eq!(response.status(), StatusCode::OK);
        let body = body_json(response).await;
        assert_eq!(body["valid"], true);
        assert_eq!(body["reactors"], 3);

        let mut broken = serde_json::to_value(&topology).expect("topology json");
        broken["connections"] = json!([]);
        let request = Request::builder()
            .method("POST")
            .uri("/api/v1/topologies/validate")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(serde_json::to_string(&broken).expect("json")))
            .expect("request");
        let response = router.oneshot(request).await.expect("validate");
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let body = body_json(response).await;
        assert_eq!(body["code"], "VALIDATION_FAILED");
        assert_eq!(body["errors"][0]["code"], "TOPOLOGY_INVALID");
    }

    #[tokio::test]
    async fn queue_full_and_cancel_queued() {
        let store = Store::in_memory(1).expect("store");
        let router = build_router(store);
        let first = router
            .clone()
            .oneshot(request(minimal_body("first")))
            .await
            .expect("first");
        assert_eq!(first.status(), StatusCode::ACCEPTED);
        let first_body = body_json(first).await;
        let id = first_body["id"].as_str().expect("id").to_owned();

        let second = router
            .clone()
            .oneshot(request_with_key(minimal_body("second"), "test-key-2"))
            .await
            .expect("second");
        assert_eq!(second.status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(
            second.headers().get(header::RETRY_AFTER).expect("retry"),
            "30"
        );
        let full = body_json(second).await;
        assert_eq!(full["code"], "QUEUE_FULL");

        let cancel = Request::builder()
            .method("POST")
            .uri(format!("/api/v1/experiments/{id}/cancel"))
            .body(Body::empty())
            .expect("cancel request");
        let response = router
            .clone()
            .oneshot(cancel)
            .await
            .expect("cancel response");
        assert_eq!(response.status(), StatusCode::ACCEPTED);
        let cancelled = body_json(response).await;
        assert_eq!(cancelled["status"], "cancelled");

        let detail = router
            .oneshot(
                Request::builder()
                    .uri(format!("/api/v1/experiments/{id}"))
                    .body(Body::empty())
                    .expect("detail request"),
            )
            .await
            .expect("detail response");
        assert_eq!(detail.status(), StatusCode::OK);
        assert_eq!(body_json(detail).await["status"], "cancelled");
    }

    #[tokio::test]
    async fn content_type_parameters_are_accepted_and_json_suffix_is_not() {
        let store = Store::in_memory(2).expect("store");
        let router = build_router(store);
        let body = minimal_body("content-type");
        let accepted = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/experiments")
                    .header(header::CONTENT_TYPE, "application/json; charset=utf-8")
                    .header("Idempotency-Key", "charset-key")
                    .body(Body::from(serde_json::to_vec(&body).expect("json")))
                    .expect("request"),
            )
            .await
            .expect("response");
        assert_eq!(accepted.status(), StatusCode::ACCEPTED);

        let rejected = router
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/experiments")
                    .header(header::CONTENT_TYPE, "application/jsonx")
                    .header("Idempotency-Key", "suffix-key")
                    .body(Body::from(serde_json::to_vec(&body).expect("json")))
                    .expect("request"),
            )
            .await
            .expect("response");
        assert_eq!(rejected.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);
        assert_eq!(body_json(rejected).await["code"], "UNSUPPORTED_MEDIA_TYPE");
    }

    #[tokio::test]
    async fn oversized_body_is_problem_json() {
        let store = Store::in_memory(2).expect("store");
        let router = build_router(store);
        let body = format!("{{\"name\":\"big\",\"blob\":\"{}\"}}", "a".repeat(70_000));
        let response = router
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/experiments")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(body))
                    .expect("oversized request"),
            )
            .await
            .expect("response");
        assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);
        assert_eq!(
            response
                .headers()
                .get(header::CONTENT_TYPE)
                .expect("content type"),
            "application/problem+json"
        );
        assert_eq!(body_json(response).await["code"], "PAYLOAD_TOO_LARGE");
    }

    #[tokio::test]
    async fn dataset_import_auto_calibration_and_cancel_flow() {
        let store = Store::in_memory(8).expect("store");
        let security = Security::with_tokens(
            &[
                ("view", Role::Viewer),
                ("ops", Role::Operator),
                ("root", Role::Admin),
            ],
            10_000,
        );
        let router = build_router_with(store, security, None);

        // Benchmark report is readable by viewer, and honestly marks BSM2 as partial.
        let anon = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/benchmarks")
                    .body(Body::empty())
                    .expect("anon benchmarks"),
            )
            .await
            .expect("anon benchmarks response");
        assert_eq!(anon.status(), StatusCode::UNAUTHORIZED);
        let benchmarks = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/benchmarks")
                    .header(header::AUTHORIZATION, "Bearer view")
                    .body(Body::empty())
                    .expect("viewer benchmarks"),
            )
            .await
            .expect("viewer benchmarks response");
        assert_eq!(benchmarks.status(), StatusCode::OK);
        let benchmarks = body_json(benchmarks).await;
        let reports = benchmarks["benchmarks"].as_array().expect("reports");
        assert_eq!(reports.len(), 6);
        let bsm2_units = reports
            .iter()
            .find(|report| report["id"] == "bsm2-units")
            .expect("bsm2 units report");
        assert_eq!(bsm2_units["status"], "pass");
        assert_eq!(bsm2_units["reference_aligned"], true);
        assert_eq!(bsm2_units["official_parity"], false);
        let bsm2 = reports
            .iter()
            .find(|report| report["id"] == "bsm2-waterline")
            .expect("bsm2 report");
        assert_eq!(bsm2["official_parity"], false);
        assert_eq!(bsm2["scope_complete"], false);
        assert!(!bsm2["missing_modules"]
            .as_array()
            .expect("missing modules")
            .is_empty());
        let official = reports
            .iter()
            .find(|report| report["id"] == "bsm1-official")
            .expect("bsm1 official report");
        assert_eq!(official["official_parameter_set"], true);
        assert_eq!(official["official_parity"], true);
        assert_eq!(official["reference_aligned"], true);
        assert_eq!(official["status"], "pass");
        let withdrawn = reports
            .iter()
            .find(|report| report["id"] == "bsm1-calibrated")
            .expect("legacy report");
        assert_eq!(withdrawn["reference_aligned"], false);
        assert!(withdrawn["title"]
            .as_str()
            .expect("title")
            .contains("withdrawn"));

        let standards_anon = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/standards/industrial")
                    .body(Body::empty())
                    .expect("anon standards"),
            )
            .await
            .expect("anon standards response");
        assert_eq!(standards_anon.status(), StatusCode::UNAUTHORIZED);
        let standards = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/standards/industrial")
                    .header(header::AUTHORIZATION, "Bearer view")
                    .body(Body::empty())
                    .expect("viewer standards"),
            )
            .await
            .expect("viewer standards response");
        assert_eq!(standards.status(), StatusCode::OK);
        let standards = body_json(standards).await;
        assert_eq!(standards["version"], env!("CARGO_PKG_VERSION"));
        assert!(standards["summary"]["gap"].as_u64().unwrap_or(0) >= 1);
        assert!(standards["standards"]
            .as_array()
            .expect("standards array")
            .iter()
            .any(|item| item["id"] == "iwa-takacs" && item["status"] == "aligned"));
        assert_eq!(standards["reference_oracles"][0]["name"], "bsm2-python");

        // Viewer can read the sample but cannot import.
        let sample = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/datasets/sample")
                    .header(header::AUTHORIZATION, "Bearer view")
                    .body(Body::empty())
                    .expect("sample"),
            )
            .await
            .expect("sample response");
        assert_eq!(sample.status(), StatusCode::OK);
        let sample = body_json(sample).await;
        let csv = sample["csv"].as_str().expect("sample csv").to_owned();
        let import_body = json!({"name": "API 合成数据", "csv": csv});
        let raw_import = serde_json::to_vec(&import_body).expect("import json");
        let viewer_import = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/datasets")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer view")
                    .body(Body::from(raw_import.clone()))
                    .expect("viewer import"),
            )
            .await
            .expect("viewer import response");
        assert_eq!(viewer_import.status(), StatusCode::FORBIDDEN);

        let imported = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/datasets")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer ops")
                    .body(Body::from(raw_import))
                    .expect("import"),
            )
            .await
            .expect("import response");
        assert_eq!(imported.status(), StatusCode::CREATED);
        let location = imported
            .headers()
            .get(header::LOCATION)
            .and_then(|value| value.to_str().ok())
            .expect("dataset location")
            .to_owned();
        let imported = body_json(imported).await;
        let dataset_id = imported["id"].as_str().expect("dataset id").to_owned();
        assert_eq!(location, format!("/api/v1/datasets/{dataset_id}"));
        assert_eq!(imported["qc"]["usable"], true, "{imported}");
        assert!(
            imported["normalized_csv_preview"]
                .as_array()
                .expect("preview")
                .len()
                >= 2
        );
        assert!(
            imported["schema"]["columns"]
                .as_array()
                .expect("cols")
                .len()
                >= 5
        );

        let list = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/datasets?limit=10")
                    .header(header::AUTHORIZATION, "Bearer view")
                    .body(Body::empty())
                    .expect("list datasets"),
            )
            .await
            .expect("list datasets response");
        assert_eq!(list.status(), StatusCode::OK);
        let list = body_json(list).await;
        assert_eq!(list["items"].as_array().expect("items").len(), 1);
        assert_eq!(list["items"][0]["id"], dataset_id);

        // Auto drift trigger: synthetic sample is intentionally far from the
        // official BSM1 baseline, so a zero threshold must queue a job.
        let auto_body = json!({"dataset_id": dataset_id, "threshold_pct": 0.0});
        let viewer_auto = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/calibrations/auto")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer view")
                    .body(Body::from(
                        serde_json::to_vec(&auto_body).expect("auto json"),
                    ))
                    .expect("viewer auto"),
            )
            .await
            .expect("viewer auto response");
        assert_eq!(viewer_auto.status(), StatusCode::FORBIDDEN);

        let triggered = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/calibrations/auto")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer ops")
                    .body(Body::from(
                        serde_json::to_vec(&auto_body).expect("auto json"),
                    ))
                    .expect("auto"),
            )
            .await
            .expect("auto response");
        assert_eq!(triggered.status(), StatusCode::ACCEPTED);
        let triggered = body_json(triggered).await;
        assert_eq!(triggered["triggered"], true, "{triggered}");
        assert_eq!(triggered["auto_applied"], false);
        assert_eq!(triggered["requires_approval"], true);
        assert!(triggered["drift_pct"].as_f64().expect("drift") > 0.0);
        let job_id = triggered["job"]["id"].as_str().expect("job id").to_owned();
        assert_eq!(triggered["job"]["status"], "queued");
        assert_eq!(triggered["job"]["auto_applied"], false);
        assert_eq!(triggered["job"]["production_parameters_changed"], false);

        let detail = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/api/v1/calibrations/{job_id}"))
                    .header(header::AUTHORIZATION, "Bearer view")
                    .body(Body::empty())
                    .expect("job detail"),
            )
            .await
            .expect("job detail response");
        assert_eq!(detail.status(), StatusCode::OK);
        let detail = body_json(detail).await;
        assert_eq!(detail["status"], "queued");
        assert_eq!(detail["auto_applied"], false);
        assert_eq!(detail["requires_approval"], true);
        assert_eq!(detail["production_parameters_changed"], false);

        let viewer_cancel = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/api/v1/calibrations/{job_id}/cancel"))
                    .header(header::AUTHORIZATION, "Bearer view")
                    .body(Body::empty())
                    .expect("viewer cancel"),
            )
            .await
            .expect("viewer cancel response");
        assert_eq!(viewer_cancel.status(), StatusCode::FORBIDDEN);

        let cancelled = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/api/v1/calibrations/{job_id}/cancel"))
                    .header(header::AUTHORIZATION, "Bearer ops")
                    .body(Body::empty())
                    .expect("cancel"),
            )
            .await
            .expect("cancel response");
        assert_eq!(cancelled.status(), StatusCode::ACCEPTED);
        let cancelled = body_json(cancelled).await;
        assert_eq!(cancelled["status"], "cancelled");

        let again = router
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/api/v1/calibrations/{job_id}/cancel"))
                    .header(header::AUTHORIZATION, "Bearer ops")
                    .body(Body::empty())
                    .expect("cancel again"),
            )
            .await
            .expect("cancel again response");
        assert_eq!(again.status(), StatusCode::CONFLICT);
        let again = body_json(again).await;
        assert_eq!(again["code"], "CALIBRATION_TERMINAL");
    }

    #[tokio::test]
    async fn public_uci_real_dataset_endpoint_and_import_flow() {
        let store = Store::in_memory(8).expect("store");
        let security = Security::with_tokens(
            &[
                ("view", Role::Viewer),
                ("ops", Role::Operator),
                ("root", Role::Admin),
            ],
            10_000,
        );
        let router = build_router_with(store, security, None);

        let anon = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/datasets/public")
                    .body(Body::empty())
                    .expect("anon public"),
            )
            .await
            .expect("anon public response");
        assert_eq!(anon.status(), StatusCode::UNAUTHORIZED);

        let public = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/datasets/public")
                    .header(header::AUTHORIZATION, "Bearer view")
                    .body(Body::empty())
                    .expect("viewer public"),
            )
            .await
            .expect("viewer public response");
        assert_eq!(public.status(), StatusCode::OK);
        let public = body_json(public).await;
        assert_eq!(
            public["source"]["dataset"],
            "UCI Machine Learning Repository ID 106 — Water Treatment Plant"
        );
        assert_eq!(
            public["source"]["license"],
            "CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/)"
        );
        assert_eq!(public["source"]["rows"], 30);
        assert_eq!(public["source"]["original_rows"], 527);
        assert!(public["csv"]
            .as_str()
            .expect("public csv")
            .contains("source_date"));
        let csv = public["csv"].as_str().expect("public csv").to_owned();

        // Viewer can preview the public data but cannot import it.
        let body = json!({"name": "UCI 城市污水处理厂真实公开数据（30 天）", "csv": csv});
        let raw = serde_json::to_vec(&body).expect("json");
        let denied = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/datasets")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer view")
                    .body(Body::from(raw.clone()))
                    .expect("viewer import"),
            )
            .await
            .expect("viewer import response");
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);

        let imported = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/datasets")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer ops")
                    .body(Body::from(raw))
                    .expect("import"),
            )
            .await
            .expect("import response");
        assert_eq!(imported.status(), StatusCode::CREATED);
        let imported = body_json(imported).await;
        let dataset_id = imported["id"].as_str().expect("dataset id").to_owned();
        assert_eq!(imported["row_count"], 30);
        assert_eq!(imported["qc"]["rows_total"], 30);
        assert_eq!(imported["qc"]["rows_valid"], 30);
        assert_eq!(
            imported["qc"]["issues"].as_array().expect("issues").len(),
            0
        );
        assert_eq!(imported["qc"]["usable"], true);
        assert_eq!(imported["qc"]["score"], 100.0);
        assert!((imported["qc"]["metrics"]["bod"]["mean"].as_f64().unwrap() - 15.4).abs() < 0.01);
        assert!(
            (imported["qc"]["metrics"]["cod"]["mean"].as_f64().unwrap() - 83.8667).abs() < 0.01
        );
        assert!(
            imported["normalized_csv_preview"]
                .as_array()
                .expect("preview")
                .len()
                >= 2
        );

        // A real 30-day window is far from the BSM1 built-in influent baseline,
        // so the 15% drift check must queue a candidate calibration (never auto-apply).
        let auto_body = json!({"dataset_id": dataset_id, "threshold_pct": 15.0});
        let triggered = router
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/calibrations/auto")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer ops")
                    .body(Body::from(
                        serde_json::to_vec(&auto_body).expect("auto json"),
                    ))
                    .expect("auto"),
            )
            .await
            .expect("auto response");
        assert_eq!(triggered.status(), StatusCode::ACCEPTED);
        let triggered = body_json(triggered).await;
        assert_eq!(triggered["triggered"], true, "{triggered}");
        assert!(triggered["drift_pct"].as_f64().expect("drift") > 15.0);
        assert_eq!(triggered["auto_applied"], false);
        assert_eq!(triggered["requires_approval"], true);
        assert_eq!(triggered["job"]["status"], "queued");
        assert_eq!(triggered["job"]["production_parameters_changed"], false);
    }

    #[tokio::test]
    async fn estimation_runs_clean_vs_sensor_faults_with_auth_audit_and_detail() {
        let store = Store::in_memory(8).expect("store");
        let security = Security::with_tokens(
            &[
                ("view", Role::Viewer),
                ("ops", Role::Operator),
                ("root", Role::Admin),
            ],
            10_000,
        );
        let router = build_router_with(store.clone(), security, None);

        let anon = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/estimation/runs")
                    .body(Body::empty())
                    .expect("anon list"),
            )
            .await
            .expect("anon list response");
        assert_eq!(anon.status(), StatusCode::UNAUTHORIZED);

        let clean_body = json!({
            "name": "API 正常工况 EKF",
            "scenario": "clean",
            "duration_min": 720.0,
            "sample_every_min": 15,
            "seed": 7
        });
        let raw_clean = serde_json::to_vec(&clean_body).expect("json");
        let forbidden = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/estimation/runs")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer view")
                    .body(Body::from(raw_clean.clone()))
                    .expect("viewer create"),
            )
            .await
            .expect("viewer create response");
        assert_eq!(forbidden.status(), StatusCode::FORBIDDEN);

        let created = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/estimation/runs")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer ops")
                    .body(Body::from(raw_clean))
                    .expect("operator clean"),
            )
            .await
            .expect("clean response");
        assert_eq!(created.status(), StatusCode::CREATED);
        let location = created
            .headers()
            .get(header::LOCATION)
            .and_then(|value| value.to_str().ok())
            .expect("location")
            .to_owned();
        let clean = body_json(created).await;
        let clean_id = clean["id"].as_str().expect("clean id").to_owned();
        assert_eq!(clean["method"], ESTIMATION_METHOD);
        assert_eq!(clean["simulation_only"], true);
        assert_eq!(clean["field_write"], false);
        assert_eq!(clean["summary"]["fault_count"], 0);
        assert_eq!(clean["summary"]["auto_execution_allowed"], true);
        assert_eq!(clean["summary"]["hidden_state_within_threshold"], true);
        assert_eq!(clean["result"]["soft_sensors"]["x_bh"]["measured"], false);
        assert!(clean["result"]["soft_sensors"]["x_bh"]["ci95_low"]
            .as_f64()
            .is_some());
        assert!(clean["result"]["series"]
            .as_array()
            .is_some_and(|s| s.len() >= 40));
        assert!(!location.is_empty());

        let compound_body = json!({
            "name": "API 复合传感器故障 EKF",
            "scenario": "compound",
            "duration_min": 720.0,
            "sample_every_min": 15
        });
        let created = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/estimation/runs")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer ops")
                    .body(Body::from(
                        serde_json::to_vec(&compound_body).expect("compound json"),
                    ))
                    .expect("compound create"),
            )
            .await
            .expect("compound response");
        assert_eq!(created.status(), StatusCode::CREATED);
        let compound = body_json(created).await;
        let compound_id = compound["id"].as_str().expect("compound id").to_owned();
        assert_eq!(compound["summary"]["degraded"], true);
        assert_eq!(compound["summary"]["auto_execution_allowed"], false);
        assert!(compound["summary"]["data_quality_score"]
            .as_f64()
            .is_some_and(|score| score < 80.0));
        let faulty = compound["summary"]["faulty_sensors"]
            .as_array()
            .expect("faulty sensors");
        for sensor in ["do", "nh4_n", "cod"] {
            assert!(faulty.iter().any(|item| item == sensor), "{faulty:?}");
        }
        assert_eq!(compound["result"]["safety"]["hold_current_controls"], true);
        assert_eq!(
            compound["result"]["safety"]["calibration_experiment_request"]["status"],
            "requested"
        );
        assert!(compound["result"]["safety"]["diagnostic_requests"]
            .as_array()
            .is_some_and(|items| !items.is_empty()));
        assert_eq!(
            compound["result"]["hidden_state_validation"]["within_threshold"],
            true
        );

        let detail = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/api/v1/estimation/runs/{compound_id}"))
                    .header(header::AUTHORIZATION, "Bearer view")
                    .body(Body::empty())
                    .expect("viewer detail"),
            )
            .await
            .expect("detail response");
        assert_eq!(detail.status(), StatusCode::OK);
        let detail = body_json(detail).await;
        assert_eq!(detail["id"], compound_id);
        assert_eq!(detail["result"]["method"], ESTIMATION_METHOD);
        assert!(detail["result"]["faults"]
            .as_array()
            .is_some_and(|f| f.len() >= 3));

        let list = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/estimation/runs?limit=10")
                    .header(header::AUTHORIZATION, "Bearer view")
                    .body(Body::empty())
                    .expect("list"),
            )
            .await
            .expect("list response");
        assert_eq!(list.status(), StatusCode::OK);
        let list = body_json(list).await;
        let list_items = list["items"].as_array().expect("items");
        assert_eq!(list_items.len(), 2);
        let list_ids: Vec<&str> = list_items
            .iter()
            .filter_map(|item| item["id"].as_str())
            .collect();
        assert!(list_ids.contains(&compound_id.as_str()), "{list_ids:?}");
        assert!(list_ids.contains(&clean_id.as_str()), "{list_ids:?}");
        assert!(list_items.iter().all(|item| item["result"] == Value::Null));

        let missing = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/estimation/runs/est-missing")
                    .header(header::AUTHORIZATION, "Bearer view")
                    .body(Body::empty())
                    .expect("missing"),
            )
            .await
            .expect("missing response");
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
        let missing = body_json(missing).await;
        assert_eq!(missing["code"], "ESTIMATION_NOT_FOUND");

        let invalid_body = json!({
            "name": "bad duration",
            "duration_min": 30.0,
            "sample_every_min": 15
        });
        let invalid = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/estimation/runs")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer ops")
                    .body(Body::from(
                        serde_json::to_vec(&invalid_body).expect("invalid json"),
                    ))
                    .expect("invalid create"),
            )
            .await
            .expect("invalid response");
        assert_eq!(invalid.status(), StatusCode::UNPROCESSABLE_ENTITY);

        let audits = store.list_audit(50).expect("audits");
        assert!(audits
            .iter()
            .any(|audit| audit.action == "estimation.completed" && audit.target == clean_id));
        assert!(audits.iter().any(|audit| {
            audit.action == "estimation.diagnostic_requested" && audit.target == compound_id
        }));
    }

    #[tokio::test]
    async fn ai_cycle_with_injected_sensor_fault_blocks_execution_and_holds_controls() {
        let store = Store::in_memory(8).expect("store");
        let security = Security::with_tokens(
            &[
                ("view", Role::Viewer),
                ("ops", Role::Operator),
                ("root", Role::Admin),
            ],
            10_000,
        );
        let router = build_router_with(store.clone(), security, None);
        let body = json!({
            "name": "api-cycle-bad-sensor",
            "model": "asm2d",
            "mode": "auto",
            "cycles": 1,
            "warmup_min": 60.0,
            "cycle_min": 60.0,
            "sensor_faults": [{"sensor": "do", "kind": "stuck", "start_min": 240.0}]
        });
        let created = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/ai/cycles")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer ops")
                    .body(Body::from(serde_json::to_vec(&body).expect("json")))
                    .expect("create"),
            )
            .await
            .expect("create response");
        assert_eq!(created.status(), StatusCode::ACCEPTED);
        let created = body_json(created).await;
        let id = created["id"].as_str().expect("cycle id").to_owned();
        let mut detail = Value::Null;
        for _ in 0..200 {
            let response = router
                .clone()
                .oneshot(
                    Request::builder()
                        .uri(format!("/api/v1/ai/cycles/{id}"))
                        .header(header::AUTHORIZATION, "Bearer view")
                        .body(Body::empty())
                        .expect("detail"),
                )
                .await
                .expect("detail response");
            assert_eq!(response.status(), StatusCode::OK);
            detail = body_json(response).await;
            if detail["status"] != "running" {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        assert_eq!(detail["status"], "succeeded", "{detail}");
        assert_eq!(detail["cycles_completed"], 1);
        let steps = detail["steps"].as_array().expect("steps");
        assert_eq!(steps.len(), 8);
        assert_eq!(steps[1]["stage"], "estimate");
        assert_eq!(steps[1]["status"], "warning");
        assert_eq!(steps[1]["evidence"]["method"], ESTIMATION_METHOD);
        assert_eq!(steps[1]["evidence"]["auto_execution_allowed"], false);
        assert_eq!(steps[4]["stage"], "verify");
        assert_eq!(steps[4]["status"], "blocked");
        assert_eq!(steps[4]["evidence"]["estimation_blocked"], true);
        assert_eq!(steps[5]["stage"], "execute");
        assert_eq!(steps[5]["evidence"]["executed"], false);
        assert_eq!(steps[5]["evidence"]["field_write"], false);
        let summary = &detail["summary"];
        assert_eq!(summary["executed_actions"], 0);
        assert_eq!(summary["auto_cycles"], 0);
        assert_eq!(summary["control_changes"], 0);
        assert_eq!(summary["estimation_blocks"], 1);
        assert_eq!(summary["zero_violation_execution"], true);
        assert_eq!(summary["final_controls"], summary["initial_controls"]);
        assert_eq!(summary["field_write"], false);
        assert!(summary["estimation_guard"]["faulty_sensors"]
            .as_array()
            .is_some_and(|items| items.iter().any(|item| item == "do")));
    }

    #[tokio::test]
    async fn web_console_and_presets_are_served() {
        let store = Store::in_memory(2).expect("store");
        let router = build_router(store);

        let page = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/")
                    .body(Body::empty())
                    .expect("page request"),
            )
            .await
            .expect("page response");
        assert_eq!(page.status(), StatusCode::OK);
        assert_eq!(
            page.headers()
                .get(header::CONTENT_TYPE)
                .expect("page content type"),
            "text/html; charset=utf-8"
        );
        let body = page
            .into_body()
            .collect()
            .await
            .expect("page body")
            .to_bytes();
        let html = String::from_utf8(body.to_vec()).expect("utf8 page");
        assert!(html.contains("工艺编排台"));
        assert!(html.contains("FREEFORM TOPOLOGY"));
        assert!(html.contains("/api/v1/topologies/validate"));
        assert!(html.contains("/api/v1/presets"));
        assert!(html.contains("setInterval(() => loadIndustrial(), 10000)"));
        assert!(html.contains("state.industrial.auditForbidden = true"));
        assert!(html.contains("function stopWatch"));
        assert!(html.contains("selected.id !== previousPoint"));

        let presets = router
            .oneshot(
                Request::builder()
                    .uri("/api/v1/presets")
                    .body(Body::empty())
                    .expect("presets request"),
            )
            .await
            .expect("presets response");
        assert_eq!(presets.status(), StatusCode::OK);
        let document = body_json(presets).await;
        let items = document["presets"].as_array().expect("presets");
        assert_eq!(items.len(), 9);
        assert!(items.iter().any(|item| item["label"] == "PAC + 三级过滤"));
        assert!(items
            .iter()
            .all(|item| item["config"].is_object() && item["model"].is_string()));
    }

    #[tokio::test]
    async fn web_console_compression_etag_and_revalidation() {
        use std::io::Read as _;

        let store = Store::in_memory(2).expect("store");
        let router = build_router(store);

        let gz = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/")
                    .header(header::ACCEPT_ENCODING, "gzip")
                    .body(Body::empty())
                    .expect("gzip request"),
            )
            .await
            .expect("gzip response");
        assert_eq!(gz.status(), StatusCode::OK);
        assert_eq!(gz.headers().get(header::CONTENT_ENCODING).unwrap(), "gzip");
        assert_eq!(
            gz.headers().get(header::CACHE_CONTROL).unwrap(),
            "public, max-age=0, must-revalidate"
        );
        assert!(gz
            .headers()
            .get(header::VARY)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| value.contains("accept-encoding")));
        let etag = gz
            .headers()
            .get(header::ETAG)
            .and_then(|value| value.to_str().ok())
            .expect("etag header")
            .to_owned();
        assert!(etag.starts_with('"') && etag.ends_with('"'));
        let gz_body = gz
            .into_body()
            .collect()
            .await
            .expect("gzip body")
            .to_bytes();
        assert_eq!(&gz_body[..2], &[0x1f, 0x8b]);
        let mut decoder = flate2::read::GzDecoder::new(&gz_body[..]);
        let mut decoded = String::new();
        decoder.read_to_string(&mut decoded).expect("gunzip");
        assert!(decoded.contains("工艺编排台"));
        assert!(decoded.contains("aquapilot-session-token"));

        let not_modified = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/")
                    .header(header::IF_NONE_MATCH, &etag)
                    .header(header::ACCEPT_ENCODING, "gzip")
                    .body(Body::empty())
                    .expect("conditional request"),
            )
            .await
            .expect("conditional response");
        assert_eq!(not_modified.status(), StatusCode::NOT_MODIFIED);
        assert_eq!(
            not_modified.headers().get(header::ETAG).unwrap(),
            etag.as_str()
        );
        assert_eq!(
            not_modified.headers().get(header::CACHE_CONTROL).unwrap(),
            "public, max-age=0, must-revalidate"
        );
        assert!(not_modified
            .headers()
            .get(header::CONTENT_ENCODING)
            .is_none());
        let body = not_modified
            .into_body()
            .collect()
            .await
            .expect("304 body")
            .to_bytes();
        assert!(body.is_empty());

        let stale = router
            .oneshot(
                Request::builder()
                    .uri("/")
                    .header(header::IF_NONE_MATCH, "\"stale\"")
                    .body(Body::empty())
                    .expect("stale etag request"),
            )
            .await
            .expect("stale etag response");
        assert_eq!(stale.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn openapi_and_health_are_stable() {
        let store = Store::in_memory(2).expect("store");
        let router = build_router(store);
        let openapi = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/openapi.json")
                    .body(Body::empty())
                    .expect("openapi request"),
            )
            .await
            .expect("openapi response");
        assert_eq!(openapi.status(), StatusCode::OK);
        let document = body_json(openapi).await;
        assert_eq!(document["openapi"], "3.1.0");
        assert_eq!(document["info"]["version"], env!("CARGO_PKG_VERSION"));
        assert!(document["paths"]["/api/v1/experiments"].is_object());
        assert!(document["paths"]["/api/v1/presets"].is_object());
        assert!(document["paths"]["/api/v1/topologies/validate"].is_object());
        assert!(document["paths"]["/api/v1/experiments/{id}/daily.csv"].is_object());
        assert!(document["paths"]["/api/v1/experiments/{id}/weekly.csv"].is_object());
        assert!(document["paths"]["/api/v1/studies"].is_object());
        assert!(document["paths"]["/api/v1/studies/{id}/report.md"].is_object());
        assert!(document["paths"]["/api/v1/benchmarks"].is_object());
        assert!(document["paths"]["/api/v1/datasets"].is_object());
        assert!(document["paths"]["/api/v1/calibrations"].is_object());
        assert!(document["paths"]["/api/v1/calibrations/auto"].is_object());
        assert!(document["paths"]["/api/v1/estimation/runs"].is_object());
        assert!(document["paths"]["/api/v1/estimation/runs/{id}"].is_object());
        assert!(document["paths"]["/api/v1/autolab/runs"].is_object());
        assert!(document["paths"]["/api/v1/autolab/runs/{id}"].is_object());
        assert!(document["paths"]["/api/v1/knowledge"].is_object());
        assert!(document["paths"]["/api/v1/knowledge/{id}"].is_object());
        assert!(document["paths"]["/api/v1/strategies"].is_object());
        assert!(document["paths"]["/api/v1/strategies/{id}"].is_object());
        assert!(document["paths"]["/api/v1/automation/field-state"].is_object());
        assert!(document["paths"]["/api/v1/automation/field-control"].is_object());

        let auth = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/auth-required")
                    .body(Body::empty())
                    .expect("auth request"),
            )
            .await
            .expect("auth response");
        assert_eq!(auth.status(), StatusCode::OK);
        assert_eq!(body_json(auth).await["required"], false);

        let health = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/health")
                    .body(Body::empty())
                    .expect("health request"),
            )
            .await
            .expect("health response");
        assert_eq!(health.status(), StatusCode::OK);
        let health = body_json(health).await;
        assert_eq!(health["ok"], false);
        assert_eq!(health["status"], "degraded");
        assert_eq!(health["watchdog"]["fresh"], false);

        let method = router
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri("/api/v1/experiments")
                    .body(Body::empty())
                    .expect("method request"),
            )
            .await
            .expect("method response");
        assert_eq!(method.status(), StatusCode::METHOD_NOT_ALLOWED);
        assert_eq!(
            method
                .headers()
                .get(header::CONTENT_TYPE)
                .expect("content type"),
            "application/problem+json"
        );
        assert_eq!(body_json(method).await["code"], "METHOD_NOT_ALLOWED");
    }

    #[tokio::test]
    async fn json_extractor_failures_are_problem_json_and_study_status_is_validated() {
        let store = Store::in_memory(2).expect("store");
        let router = build_router(store);

        let malformed = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/industrial/write")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from("{"))
                    .expect("malformed request"),
            )
            .await
            .expect("malformed response");
        assert_eq!(malformed.status(), StatusCode::BAD_REQUEST);
        assert_eq!(
            malformed
                .headers()
                .get(header::CONTENT_TYPE)
                .expect("content type"),
            "application/problem+json"
        );
        assert_eq!(body_json(malformed).await["code"], "MALFORMED_JSON");

        let missing_type = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/industrial/write")
                    .body(Body::from(r#"{"point_id":"influent.flow","value":1500}"#))
                    .expect("missing content type"),
            )
            .await
            .expect("missing content type response");
        assert_eq!(missing_type.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);
        assert_eq!(
            body_json(missing_type).await["code"],
            "UNSUPPORTED_MEDIA_TYPE"
        );

        let topology = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/topologies/validate")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from("{"))
                    .expect("bad topology"),
            )
            .await
            .expect("topology response");
        assert_eq!(topology.status(), StatusCode::BAD_REQUEST);
        assert_eq!(body_json(topology).await["code"], "MALFORMED_JSON");

        let invalid_status = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/studies?status=bogus")
                    .body(Body::empty())
                    .expect("study status"),
            )
            .await
            .expect("study status response");
        assert_eq!(invalid_status.status(), StatusCode::BAD_REQUEST);
        assert_eq!(
            body_json(invalid_status).await["code"],
            "INVALID_STATUS_FILTER"
        );

        let bad_ai = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/ai/explain")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"experiment_id":"","question":"x"}"#))
                    .expect("bad ai request"),
            )
            .await
            .expect("bad ai response");
        assert_eq!(bad_ai.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(body_json(bad_ai).await["code"], "VALIDATION_FAILED");

        let invalid_query = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/studies?limit=abc")
                    .body(Body::empty())
                    .expect("invalid query"),
            )
            .await
            .expect("invalid query response");
        assert_eq!(invalid_query.status(), StatusCode::BAD_REQUEST);
        assert_eq!(body_json(invalid_query).await["code"], "INVALID_QUERY");

        let unknown_field = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/experiments")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        r#"{"name":"typo","model":"asm1","config":{},"duration_minutes":60}"#,
                    ))
                    .expect("unknown field"),
            )
            .await
            .expect("unknown field response");
        assert_eq!(unknown_field.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let unknown_body = body_json(unknown_field).await;
        assert_eq!(unknown_body["code"], "INVALID_REQUEST_BODY");
        assert!(unknown_body["detail"]
            .as_str()
            .expect("detail")
            .contains("unknown field"));

        let valid_status = router
            .oneshot(
                Request::builder()
                    .uri("/api/v1/studies?status=running")
                    .body(Body::empty())
                    .expect("valid study status"),
            )
            .await
            .expect("valid study status response");
        assert_eq!(valid_status.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn industrial_write_is_validated_and_audited() {
        let store = Store::in_memory(2).expect("store");
        let router = build_router(store);
        let points = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/industrial/points")
                    .body(Body::empty())
                    .expect("points"),
            )
            .await
            .expect("points response");
        assert_eq!(points.status(), StatusCode::OK);
        let document = body_json(points).await;
        assert_eq!(document["points"].as_array().expect("points").len(), 11);

        let missing_value = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/industrial/write")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"point_id":"influent.flow"}"#))
                    .expect("missing value"),
            )
            .await
            .expect("missing value response");
        assert_eq!(missing_value.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(
            body_json(missing_value).await["code"],
            "INVALID_REQUEST_BODY"
        );

        let write = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/industrial/write")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"point_id":"influent.flow","value":1500,"client_id":"test-op","reason":"acceptance"}"#))
                    .expect("write"),
            )
            .await
            .expect("write response");
        assert_eq!(write.status(), StatusCode::CREATED);
        let written = body_json(write).await;
        assert_eq!(written["point"]["value"], 1500.0);
        assert_eq!(written["audit_intent"]["seq"], 1);
        assert_eq!(written["audit_intent"]["action"], "industrial.write.intent");
        assert_eq!(written["audit_intent"]["previous_hash"], "genesis");
        assert_eq!(written["audit"]["seq"], 2);
        assert_eq!(written["audit"]["action"], "industrial.write");
        assert_eq!(
            written["audit"]["previous_hash"],
            written["audit_intent"]["hash"]
        );

        let read_only = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/industrial/write")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"point_id":"effluent.cod","value":10}"#))
                    .expect("read-only"),
            )
            .await
            .expect("read-only response");
        assert_eq!(read_only.status(), StatusCode::CONFLICT);

        let range = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/industrial/write")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"point_id":"aerobic.do","value":99}"#))
                    .expect("range"),
            )
            .await
            .expect("range response");
        assert_eq!(range.status(), StatusCode::UNPROCESSABLE_ENTITY);

        let audit = router
            .oneshot(
                Request::builder()
                    .uri("/api/v1/industrial/audit?limit=5")
                    .body(Body::empty())
                    .expect("audit"),
            )
            .await
            .expect("audit response");
        assert_eq!(audit.status(), StatusCode::OK);
        let records = body_json(audit).await;
        let records = records["records"].as_array().expect("records");
        assert_eq!(records.len(), 2);
        assert_eq!(records[0]["action"], "industrial.write");
        assert_eq!(records[0]["actor"], "local-dev");
        assert_eq!(records[0]["new_value"], 1500.0);
        assert_eq!(records[0]["previous_hash"], records[1]["hash"]);
        assert_eq!(records[0]["hash"].as_str().expect("hash").len(), 64);
        assert_eq!(records[1]["action"], "industrial.write.intent");
        assert_eq!(records[1]["actor"], "local-dev");
        assert_eq!(records[1]["previous_value"], 1000.0);
        assert_eq!(records[1]["new_value"], 1500.0);
        assert_eq!(records[1]["previous_hash"], "genesis");
    }

    #[tokio::test]
    async fn bearer_roles_rate_limit_and_audit_access_are_enforced() {
        let store = Store::in_memory(4).expect("store");
        let security = Security::with_tokens(&[("ops", Role::Operator), ("root", Role::Admin)], 1);
        let router = build_router_with(store, security, None);

        let unauthorized = router
            .clone()
            .oneshot(request(
                json!({"name": "no-auth", "model": "asm2d", "config": {}}),
            ))
            .await
            .expect("unauthorized response");
        assert_eq!(unauthorized.status(), StatusCode::UNAUTHORIZED);
        assert!(unauthorized
            .headers()
            .get(header::WWW_AUTHENTICATE)
            .is_some());

        let mut authorized = request(minimal_body("with-auth"));
        authorized.headers_mut().insert(
            header::AUTHORIZATION,
            HeaderValue::from_static("bEaReR ops"),
        );
        let created = router.clone().oneshot(authorized).await.expect("create");
        assert_eq!(created.status(), StatusCode::ACCEPTED);

        let mut limited = request_with_key(minimal_body("rate-limited"), "test-key-2");
        limited.headers_mut().insert(
            header::AUTHORIZATION,
            HeaderValue::from_static("Bearer ops"),
        );
        let limited = router.clone().oneshot(limited).await.expect("limited");
        assert_eq!(limited.status(), StatusCode::TOO_MANY_REQUESTS);
        assert!(limited.headers().get(header::RETRY_AFTER).is_some());

        let no_token = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/industrial/audit")
                    .body(Body::empty())
                    .expect("audit"),
            )
            .await
            .expect("audit anon");
        assert_eq!(no_token.status(), StatusCode::UNAUTHORIZED);

        // A malformed body must not be deserialized before the token check:
        // an anonymous caller gets 401, not a schema error.
        for path in ["/api/v1/industrial/write", "/api/v1/topologies/validate"] {
            let malformed_anon = router
                .clone()
                .oneshot(
                    Request::builder()
                        .method("POST")
                        .uri(path)
                        .header(header::CONTENT_TYPE, "application/json")
                        .body(Body::from("{"))
                        .expect("malformed anon"),
                )
                .await
                .expect("malformed anon response");
            assert_eq!(
                malformed_anon.status(),
                StatusCode::UNAUTHORIZED,
                "{path} parsed the body before checking auth"
            );
        }

        let ops_audit = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/industrial/audit")
                    .header(header::AUTHORIZATION, "Bearer ops")
                    .body(Body::empty())
                    .expect("audit ops"),
            )
            .await
            .expect("audit ops");
        assert_eq!(ops_audit.status(), StatusCode::FORBIDDEN);

        let root_audit = router
            .oneshot(
                Request::builder()
                    .uri("/api/v1/industrial/audit")
                    .header(header::AUTHORIZATION, "Bearer root")
                    .body(Body::empty())
                    .expect("audit root"),
            )
            .await
            .expect("audit root");
        assert_eq!(root_audit.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn auth_enabled_reads_require_viewer_token() {
        let store = Store::in_memory(8).expect("store");
        let security = Security::with_tokens(
            &[
                ("view", Role::Viewer),
                ("ops", Role::Operator),
                ("root", Role::Admin),
            ],
            10_000,
        );
        let router = build_router_with(store, security, None);

        let mut create = request(minimal_body("auth-reads"));
        create.headers_mut().insert(
            header::AUTHORIZATION,
            HeaderValue::from_static("Bearer ops"),
        );
        let created = router.clone().oneshot(create).await.expect("create");
        assert_eq!(created.status(), StatusCode::ACCEPTED);
        let exp_id = body_json(created).await["id"]
            .as_str()
            .expect("experiment id")
            .to_owned();

        let study_body = json!({
            "name": "auth-study",
            "base": {
                "model": "asm2d",
                "config": serde_json::from_str::<Value>(include_str!("../../../fixtures/a2o-asm2d.json")).expect("fixture"),
                "duration_min": 30.0
            },
            "variants": [{"name": "a", "controls": {"do_setpoint": 2.0}}]
        });
        let study_request = Request::builder()
            .method("POST")
            .uri("/api/v1/studies")
            .header(header::CONTENT_TYPE, "application/json")
            .header("Idempotency-Key", "auth-study-key")
            .header(header::AUTHORIZATION, "Bearer ops")
            .body(Body::from(serde_json::to_vec(&study_body).expect("json")))
            .expect("study request");
        let study_response = router.clone().oneshot(study_request).await.expect("study");
        assert_eq!(study_response.status(), StatusCode::ACCEPTED);
        let study_id = body_json(study_response).await["id"]
            .as_str()
            .expect("study id")
            .to_owned();

        let reads = [
            "/api/v1/experiments".to_owned(),
            format!("/api/v1/experiments/{exp_id}"),
            format!("/api/v1/experiments/{exp_id}/events"),
            format!("/api/v1/experiments/{exp_id}/samples.csv"),
            format!("/api/v1/experiments/{exp_id}/daily.csv"),
            format!("/api/v1/experiments/{exp_id}/weekly.csv"),
            format!("/api/v1/experiments/{exp_id}/report.md"),
            "/api/v1/studies".to_owned(),
            format!("/api/v1/studies/{study_id}"),
            format!("/api/v1/studies/{study_id}/report.md"),
            "/api/v1/industrial/points".to_owned(),
            "/api/v1/industrial/adapters".to_owned(),
            "/api/v1/watchdog".to_owned(),
            "/api/v1/ai/status".to_owned(),
            "/api/v1/ai/cycles".to_owned(),
            "/api/metrics".to_owned(),
        ];
        for path in &reads {
            let anonymous = router
                .clone()
                .oneshot(
                    Request::builder()
                        .uri(path)
                        .body(Body::empty())
                        .expect("anon read"),
                )
                .await
                .expect("anon response");
            assert_eq!(
                anonymous.status(),
                StatusCode::UNAUTHORIZED,
                "{path} answered without a token while auth is enabled"
            );
            let viewer = router
                .clone()
                .oneshot(
                    Request::builder()
                        .uri(path)
                        .header(header::AUTHORIZATION, "Bearer view")
                        .body(Body::empty())
                        .expect("viewer read"),
                )
                .await
                .expect("viewer response");
            let status = viewer.status();
            assert_ne!(
                status,
                StatusCode::UNAUTHORIZED,
                "{path} rejected a viewer token"
            );
            assert_ne!(
                status,
                StatusCode::FORBIDDEN,
                "{path} rejected a viewer token"
            );
        }

        // The SSE stream accepts a bearer header (the HTML console reads it
        // with fetch + ReadableStream instead of EventSource for this reason).
        let sse = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/api/v1/experiments/{exp_id}/events"))
                    .header(header::AUTHORIZATION, "Bearer view")
                    .header(header::ACCEPT_ENCODING, "gzip")
                    .body(Body::empty())
                    .expect("sse"),
            )
            .await
            .expect("sse response");
        assert_eq!(sse.status(), StatusCode::OK);
        assert!(sse
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or("")
            .starts_with("text/event-stream"));
        assert!(
            sse.headers().get(header::CONTENT_ENCODING).is_none(),
            "SSE streams must stay identity-encoded for incremental delivery"
        );

        // The write audit stays admin-only: a viewer token is 403, not 200.
        let audit = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/industrial/audit")
                    .header(header::AUTHORIZATION, "Bearer view")
                    .body(Body::empty())
                    .expect("audit"),
            )
            .await
            .expect("audit response");
        assert_eq!(audit.status(), StatusCode::FORBIDDEN);

        // An unknown token is 401 so a typo is distinguishable from a role gap.
        let bad = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/experiments")
                    .header(header::AUTHORIZATION, "Bearer nope")
                    .body(Body::empty())
                    .expect("bad token"),
            )
            .await
            .expect("bad token response");
        assert_eq!(bad.status(), StatusCode::UNAUTHORIZED);

        // Probes, static metadata and the HTML shell stay public.
        for path in [
            "/",
            "/api/health",
            "/api/auth-required",
            "/api/openapi.json",
            "/api/v1/presets",
        ] {
            let public = router
                .clone()
                .oneshot(
                    Request::builder()
                        .uri(path)
                        .body(Body::empty())
                        .expect("public read"),
                )
                .await
                .expect("public response");
            assert_eq!(
                public.status(),
                StatusCode::OK,
                "{path} must stay public without a token"
            );
        }

        // OpenAPI declares 401/403 on every auth-gated read.
        let document = body_json(
            router
                .clone()
                .oneshot(
                    Request::builder()
                        .uri("/api/openapi.json")
                        .body(Body::empty())
                        .expect("openapi"),
                )
                .await
                .expect("openapi response"),
        )
        .await;
        for path in AUTH_READ_PATHS {
            assert!(
                document["paths"][path]["get"]["responses"]["401"].is_object(),
                "OpenAPI {path} is missing a 401 response"
            );
            assert!(
                document["paths"][path]["get"]["responses"]["403"].is_object(),
                "OpenAPI {path} is missing a 403 response"
            );
        }
    }

    #[tokio::test]
    async fn study_cancel_requires_operator_and_cancels_children() {
        let store = Store::in_memory(8).expect("store");
        let security = Security::with_tokens(
            &[
                ("view", Role::Viewer),
                ("ops", Role::Operator),
                ("root", Role::Admin),
            ],
            10_000,
        );
        let router = build_router_with(store, security, None);
        let study_body = json!({
            "name": "cancel-study",
            "base": {
                "model": "asm2d",
                "config": serde_json::from_str::<Value>(include_str!("../../../fixtures/a2o-asm2d.json")).expect("fixture"),
                "duration_min": 30.0
            },
            "variants": [
                {"name": "do-1", "controls": {"do_setpoint": 1.0}},
                {"name": "do-2", "controls": {"do_setpoint": 2.0}}
            ]
        });
        let created = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/studies")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header("Idempotency-Key", "cancel-study-key")
                    .header(header::AUTHORIZATION, "Bearer ops")
                    .body(Body::from(serde_json::to_vec(&study_body).expect("json")))
                    .expect("study request"),
            )
            .await
            .expect("study response");
        assert_eq!(created.status(), StatusCode::ACCEPTED);
        let created = body_json(created).await;
        let study_id = created["id"].as_str().expect("study id").to_owned();
        assert_eq!(created["status"], "queued");
        let cancel_uri = format!("/api/v1/studies/{study_id}/cancel");

        let anonymous = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(&cancel_uri)
                    .body(Body::empty())
                    .expect("anon cancel"),
            )
            .await
            .expect("anon cancel response");
        assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);

        let viewer = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(&cancel_uri)
                    .header(header::AUTHORIZATION, "Bearer view")
                    .body(Body::empty())
                    .expect("viewer cancel"),
            )
            .await
            .expect("viewer cancel response");
        assert_eq!(viewer.status(), StatusCode::FORBIDDEN);

        let operator = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(&cancel_uri)
                    .header(header::AUTHORIZATION, "Bearer ops")
                    .body(Body::empty())
                    .expect("operator cancel"),
            )
            .await
            .expect("operator cancel response");
        assert_eq!(operator.status(), StatusCode::OK);
        let cancelled = body_json(operator).await;
        assert_eq!(cancelled["cancel"]["cancelled"], 2);
        assert_eq!(cancelled["cancel"]["cancel_requested"], 0);
        assert_eq!(cancelled["status"], "cancelled");
        assert_eq!(cancelled["aggregate"]["cancelled"], 2);
        assert!(cancelled["children"]
            .as_array()
            .expect("children")
            .iter()
            .all(|child| child["status"] == "cancelled"));

        let detail = router
            .oneshot(
                Request::builder()
                    .uri(format!("/api/v1/studies/{study_id}"))
                    .header(header::AUTHORIZATION, "Bearer view")
                    .body(Body::empty())
                    .expect("detail"),
            )
            .await
            .expect("detail response");
        assert_eq!(detail.status(), StatusCode::OK);
        let detail = body_json(detail).await;
        assert_eq!(detail["status"], "cancelled");
        assert!(detail.get("cancel").is_none());
    }

    #[tokio::test]
    async fn ai_cycle_requires_operator_and_runs_one_cycle_to_replayable_chain() {
        let store = Store::in_memory(8).expect("store");
        let security = Security::with_tokens(
            &[
                ("view", Role::Viewer),
                ("ops", Role::Operator),
                ("root", Role::Admin),
            ],
            10_000,
        );
        let router = build_router_with(store.clone(), security, None);
        let body = json!({
            "name": "api-cycle",
            "model": "asm2d",
            "mode": "explain",
            "cycles": 1,
            "warmup_min": 60.0,
            "cycle_min": 60.0
        });
        let raw = serde_json::to_vec(&body).expect("json");
        let anonymous = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/ai/cycles")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(raw.clone()))
                    .expect("anon"),
            )
            .await
            .expect("anon response");
        assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);
        let viewer = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/ai/cycles")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer view")
                    .body(Body::from(raw.clone()))
                    .expect("viewer"),
            )
            .await
            .expect("viewer response");
        assert_eq!(viewer.status(), StatusCode::FORBIDDEN);
        let created = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/ai/cycles")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer ops")
                    .body(Body::from(raw))
                    .expect("operator"),
            )
            .await
            .expect("create response");
        assert_eq!(created.status(), StatusCode::ACCEPTED);
        let created = body_json(created).await;
        let id = created["id"].as_str().expect("cycle id").to_owned();
        assert_eq!(created["cycles_requested"], 1);
        let mut detail = Value::Null;
        for _ in 0..100 {
            let response = router
                .clone()
                .oneshot(
                    Request::builder()
                        .uri(format!("/api/v1/ai/cycles/{id}"))
                        .header(header::AUTHORIZATION, "Bearer view")
                        .body(Body::empty())
                        .expect("detail"),
                )
                .await
                .expect("detail response");
            assert_eq!(response.status(), StatusCode::OK);
            detail = body_json(response).await;
            if detail["status"] != "running" {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        assert_eq!(detail["status"], "succeeded", "{detail}");
        assert_eq!(detail["cycles_completed"], 1);
        assert_eq!(detail["steps"].as_array().expect("steps").len(), 8);
        assert_eq!(detail["steps"][0]["stage"], "observe");
        assert_eq!(detail["steps"][7]["stage"], "review");
        assert_eq!(detail["summary"]["simulation_only"], true);
        assert_eq!(detail["summary"]["zero_violation_execution"], true);
        let list = router
            .oneshot(
                Request::builder()
                    .uri("/api/v1/ai/cycles?limit=10")
                    .header(header::AUTHORIZATION, "Bearer view")
                    .body(Body::empty())
                    .expect("list"),
            )
            .await
            .expect("list response");
        assert_eq!(list.status(), StatusCode::OK);
        let list = body_json(list).await;
        assert_eq!(list["items"].as_array().expect("items").len(), 1);
        assert_eq!(list["items"][0]["id"], id);
    }

    #[tokio::test]
    async fn auth_required_reports_role_of_presented_token() {
        let open = build_router(Store::in_memory(2).expect("store"));
        let probe = open
            .oneshot(
                Request::builder()
                    .uri("/api/auth-required")
                    .body(Body::empty())
                    .expect("probe"),
            )
            .await
            .expect("probe response");
        assert_eq!(probe.status(), StatusCode::OK);
        let payload = body_json(probe).await;
        assert_eq!(payload["required"], false);
        assert_eq!(payload["role"], "admin");

        let security = Security::with_tokens(
            &[
                ("view", Role::Viewer),
                ("ops", Role::Operator),
                ("root", Role::Admin),
            ],
            10_000,
        );
        let router = build_router_with(Store::in_memory(2).expect("store"), security, None);
        let cases: [(&str, Option<&str>); 6] = [
            ("", None),
            ("Bearer view", Some("viewer")),
            ("Bearer ops", Some("operator")),
            ("Bearer root", Some("admin")),
            ("Bearer nope", None),
            ("Basic view", None),
        ];
        for (header_value, expected) in cases {
            let mut request = Request::builder()
                .uri("/api/auth-required")
                .body(Body::empty())
                .expect("probe");
            if !header_value.is_empty() {
                request.headers_mut().insert(
                    header::AUTHORIZATION,
                    HeaderValue::from_str(header_value).expect("ascii"),
                );
            }
            let response = router
                .clone()
                .oneshot(request)
                .await
                .expect("probe response");
            assert_eq!(
                response.status(),
                StatusCode::OK,
                "probe must stay public for {header_value:?}"
            );
            let payload = body_json(response).await;
            assert_eq!(payload["required"], true);
            assert_eq!(
                payload["role"],
                json!(expected),
                "role mismatch for header {header_value:?}"
            );
        }
    }

    #[test]
    fn web_console_tabs_and_ids_are_consistent() {
        let html = include_str!("../web/index.html");
        let markup = html.split("<script>").next().unwrap_or("");
        let mut ids = std::collections::HashSet::new();
        let mut duplicates = Vec::new();
        for chunk in markup.split("id=\"").skip(1) {
            let id = chunk.split('"').next().unwrap_or("");
            if !ids.insert(id.to_string()) {
                duplicates.push(id.to_string());
            }
        }
        assert!(
            duplicates.is_empty(),
            "duplicate static ids: {duplicates:?}"
        );
        for needle in [
            "data-tab=\"run\"",
            "data-tab=\"results\"",
            "data-tab=\"topology\"",
            "data-tab=\"studies\"",
            "data-tab=\"ai\"",
            "data-tab=\"industrial\"",
            "data-tab-panel=\"run\"",
            "data-tab-panel=\"results\"",
            "data-tab-panel=\"topology\"",
            "data-tab-panel=\"studies\"",
            "data-tab-panel=\"ai\"",
            "data-tab-panel=\"industrial\"",
            "id=\"metric-grid\"",
            "id=\"queue-list\"",
            "id=\"study-detail\"",
            "id=\"inspector\"",
            "id=\"launch\"",
            "id=\"auth-banner\"",
            "id=\"auth-banner-btn\"",
            "id=\"auth-dialog\"",
            "id=\"auth-token-input\"",
            "id=\"auth-token-save\"",
            "id=\"auth-token-clear\"",
            "id=\"auth-token-cancel\"",
            "id=\"stream-note\"",
            "id=\"study-create\"",
            "id=\"study-name\"",
            "id=\"study-base-preset\"",
            "id=\"study-duration-days\"",
            "id=\"study-replicates\"",
            "id=\"study-variants\"",
            "id=\"study-add-variant\"",
            "id=\"study-objectives\"",
            "id=\"study-add-objective\"",
            "id=\"study-objective-empty\"",
            "id=\"study-draft-state\"",
            "id=\"study-create-btn\"",
            "id=\"field-safety-card\"",
            "id=\"field-pending\"",
            "id=\"knowledge-backfill\"",
            "data-field-confirm",
            "data-field-reject",
            "function renderFieldPending(",
            "async function decideFieldPending(",
            "async function backfillKnowledge(",
            "/api/v1/automation/field-confirmations",
            "/api/v1/knowledge/backfill",
            "id=\"field-policy\"",
            "id=\"field-policy-save\"",
            "id=\"field-estop\"",
            "id=\"field-clear-estop\"",
            "id=\"ai-field-policy\"",
            "id=\"ai-field-fault\"",
            "function renderFieldState(",
            "async function saveFieldPolicy(",
            "async function fieldSafetyAction(",
            "/api/v1/automation/field-state",
            "/api/v1/automation/field-control",
            "function switchTab(",
            "function renderPresets(",
            "function handleStreamEvent(",
            "function checkAuth(",
            "function refreshRole(",
            "function openTokenDialog(",
            "function applyTokenFromDialog(",
            "function openAccountDialog(",
            "async function submitAccountAuth(",
            "const SESSION_TOKEN_KEY = \"aquapilot-session-token\";",
            "游客只读模式：可以浏览只读内容",
            "function hasRole(",
            "function applyRoleGates(",
            "function streamNote(",
            "function renderStudyBase(",
            "function variantRowHtml(",
            "function addObjectiveRow(",
            "function saveStudyDraft(",
            "function resetStudyForm(",
            "function statusLabel(",
            "function studyDefaultsForModel(",
            "function studyBaseRuntime(",
            "function armStudyCancel(",
            "async function createStudy(",
            "async function cancelStudy(",
            "async function loadAiCycles(",
            "async function loadAiDetail(",
            "async function startAiCycle(",
            "function renderAiCycleList(",
            "function renderAiDetail(",
            "function aiStepSummary(",
            "function updateAiStartLabel(",
            "function runFormIssue(",
            "function datasetUnusableReason(",
            "function calRecommendationZh(",
            "function adoptExperimentConfig(",
            "if (seq !== state.studySeq) return;",
            "function bindControlId(",
            "function configShapeIssue(",
            "const EST_SCENARIO_MIN_DURATION",
            "event.target.value = \"\";",
            "updateCustomPreview();",
        ] {
            assert!(html.contains(needle), "web console missing {needle}");
        }
        // 0.0.38: the console must read its role from the public probe, disable
        // operator-only buttons, skip audit requests for non-admin tokens, and
        // reconnect the progress stream with backoff instead of giving up.
        assert!(html.contains("state.authRequired = info.required === true"));
        assert!(html.contains("state.role = info.role ||"));
        assert!(html.contains("const auditAllowed = hasRole(\"admin\")"));
        assert!(html.contains("reconnect(\"进度流中断\")"));
        assert!(html.contains("服务暂时连不上"));
        assert!(html.contains("async function createStudy("));
        assert!(html.contains("/api/v1/studies"));
        // 0.0.39: role is re-probed on focus/visibility/60s, a 401 immediately
        // flips the rendered buttons to read-only, study objectives and tab
        // drafts are wired, and manual #hash edits switch tabs.
        assert!(html.contains("state.role = info.role || (state.authRequired ? null : \"admin\")"));
        assert!(html
            .contains("window.addEventListener(\"focus\", () => refreshRole({announce: true}))"));
        assert!(html.contains("document.addEventListener(\"visibilitychange\""));
        assert!(html.contains("setInterval(() => refreshRole({announce: true}), 60000)"));
        assert!(html.contains("if (response.status === 401) noteUnauthorized();"));
        assert!(html.contains("window.addEventListener(\"hashchange\""));
        assert!(html.contains("function noteUnauthorized()"));
        assert!(html.contains("applyRoleGates();"));
        assert!(html.contains("aquapilot-study-draft-v1"));
        assert!(html.contains("function objectiveValueText("));
        assert!(html.contains("function objectiveMetricMean("));
        assert!(html.contains("...(objectives.length ? {objectives} : {})"));
        assert!(html.contains("Pareto 前沿"));
        assert!(html.contains("if (objectives.length) {"));
        assert!(html.contains("clearStudyDraft();"));
        // 0.0.40: the study form chooses its own baseline preset and duration
        // (without mutating the Run tab), active studies can be cancelled from
        // the detail panel, and rendered status labels are human-readable while
        // keeping the raw status in data-status/title.
        assert!(html.contains(
            "const STATUS_LABELS = {idle: \"未开始\", queued: \"排队中\", running: \"运行中\""
        ));
        // v0.2.23: detail polish — localized alarms, ASM1 TP non-modelled,
        // four-column metric grid, dialog semantics + keyboard close.
        assert!(html.contains("function alarmLabel("));
        assert!(html.contains("function alarmMessage("));
        assert!(html.contains("resultState.model === \"asm1\""));
        assert!(html.contains("metricGrid.classList.toggle(\"four\""));
        assert!(html.contains("id=\"json-modal\" role=\"dialog\" aria-modal=\"true\""));
        assert!(html.contains("id=\"flow-scroll-hint\""));
        assert!(html.contains("benchOpen: null"));
        assert!(html.contains("function studyDaysValue("));
        assert!(html.contains("basePresetId: $(\"#study-base-preset\")?.value || \"\""));
        assert!(html.contains("durationDays: $(\"#study-duration-days\")?.value || \"\""));
        assert!(html.contains("在这里换基准或时长不会改动「运行实验」里的配置。"));
        assert!(html.contains("const durationMin = Math.max(1, Math.round(durationDays * 1440));"));
        assert!(html.contains("if (name === \"studies\" && state.booted) renderStudyBase();"));
        assert!(html.contains("$(\"#study-base-preset\").addEventListener(\"change\""));
        assert!(html.contains("let studyCancelArmId = null;"));
        assert!(html.contains("studyCancelling: false"));
        assert!(html.contains("data-study-cancel="));
        assert!(html.contains("esc(statusLabel(status))"));
        assert!(html.contains("/api/v1/studies/${encodeURIComponent(id)}/cancel"));
        assert!(html.contains("$(\"#study-detail\").addEventListener(\"click\""));
        assert_eq!(
            html.matches("function pollHealth(").count(),
            1,
            "pollHealth must be declared exactly once"
        );
        // EventSource cannot attach an Authorization header, so the progress
        // stream must be a fetch() stream that sends the bearer token.
        assert!(
            !html.contains("new EventSource("),
            "web console must not fall back to EventSource: it cannot send the bearer token"
        );
        assert!(
            html.contains("authHeaders()"),
            "web console must send Authorization headers on authenticated calls"
        );
        // 0.0.41: AI decision loop tab, replay of each cycle's eight stages,
        // role-gated start, degraded badge and manual cycle navigation.
        assert!(html.contains("AI 闭环"));
        assert!(html.contains("/api/v1/ai/cycles"));
        assert!(html.contains("data-ai-cycle="));
        assert!(html.contains("data-ai-step="));
        assert!(html.contains("data-ai-latest"));
        assert!(html.contains("已降级 · 本地策略"));
        assert!(html.contains("function aiActionText("));
        assert!(html.contains("function aiStageLabel("));
        assert!(html.contains("function aiStepStatusLabel("));
        // v0.2.10: switching to the AI tab must auto-load the latest cycle detail so the
        // live 3D orbit binds stage statuses without requiring a manual cycle click.
        assert!(html.contains("if (name === \"ai\" && state.booted) {"));
        assert!(html.contains("switchAiSub(state.aiSub, { keepScroll: true });"));
        assert!(html.contains("loadAiCycles();"));
        assert!(html.contains("loadAiPlanPreview();"));
        assert!(html.contains("if (state.tab === \"ai\") {"));
        assert!(html.contains("loadAiPlanPreview({force: true});"));
        assert!(html.contains("aiStart.disabled = state.aiBusy === true || !canOperate;"));
        // v0.2.12: deterministic six-milestone task plan card + preview API.
        assert!(html.contains("id=\"ai-plan-card\""));
        assert!(html.contains("/api/v1/ai/plan/preview"));
        assert!(html.contains("function renderAiPlan("));
        assert!(html.contains("function readAiFormRequest("));
        assert!(html.contains("function loadAiPlanPreview("));
        assert!(html.contains("重规划 / 安全事件"));
        assert!(html.contains("默认跟随现场策略（默认仿真，不写现场）"));
        // v0.2.33: daylight industrial theme, offline Cytoscape.js knowledge graph,
        // tiered sub-navigation, foldable advanced AI parameters and quick tools.
        assert!(html.contains("AQUAPILOT · DAYLIGHT INDUSTRIAL"));
        assert!(html.contains("id=\"knowledge-graph\""));
        assert!(html.contains("function renderKnowledgeGraph("));
        assert!(html.contains("window.cytoscape("));
        assert!(html.contains("Cytoscape.js 3.33.1") || html.contains("MIT"));
        assert!(html.contains("data-ai-sub=\"graph\""));
        assert!(html.contains("data-ai-sub=\"plan\""));
        assert!(html.contains("data-ai-sub=\"lab\""));
        assert!(html.contains("data-ai-sub=\"replay\""));
        assert!(html.contains("data-ind-sub=\"safety\""));
        assert!(html.contains("data-bench-sub=\"calib\""));
        assert!(html.contains("class=\"advanced-box\""));
        assert!(html.contains("id=\"command-dialog\""));
        assert!(html.contains("id=\"graph-node-select\""));
        assert!(html.contains("id=\"copy-exp-summary\""));
        assert!(html.contains("id=\"back-to-top\""));
        assert!(html.contains("aquapilot-compact"));
        assert!(html.contains("#abyss-bg{display:none!important}"));
        // v0.2.34: GPU adaptive render quality ladder (low = legacy ceiling, ultra = GPU max),
        // offline Three.js r160 addons (SSAO/GTAO/FXAA/SMAA) and render dialog.
        assert!(html.contains("id=\"render-dialog\""));
        assert!(html.contains("id=\"render-open\""));
        assert!(html.contains("data-render-mode=\"auto\""));
        assert!(html.contains("data-render-mode=\"low\""));
        assert!(html.contains("data-render-mode=\"ultra\""));
        assert!(html.contains("id=\"render-adaptive\""));
        assert!(html.contains("id=\"render-shadow-size\""));
        assert!(html.contains("id=\"render-ao\""));
        assert!(html.contains("id=\"render-aa\""));
        assert!(html.contains("window.AquaRender ="));
        assert!(html.contains("function applyRenderQuality("));
        assert!(html.contains("function probeRenderGpu("));
        assert!(html.contains("RENDER_PRESETS"));
        assert!(html.contains("hideTransparencyForAo"));
        assert!(html.contains("GTAOPass"));
        assert!(html.contains("SSAOPass"));
        assert!(html.contains("SMAAPass"));
        assert!(html.contains("FXAAShader"));
        assert!(html.contains("window.AquaPost="));
        // v0.2.35: real cannon-es rigid-body physics (tracer buoys, buoyancy,
        // collisions, impulse, ripples/splashes) + tiered cinematic FX.
        assert!(html.contains("window.AquaPhysics ="));
        assert!(html.contains("var CANNON="));
        assert!(html.contains("cannon-es 0.20.0"));
        assert!(html.contains("function buildPlantPhysics("));
        assert!(html.contains("function stepPlantPhysics("));
        assert!(html.contains("function physicsImpulse("));
        assert!(html.contains("function spawnSplash("));
        assert!(html.contains("id=\"render-fx-cinematic\""));
        assert!(html.contains("id=\"physics-drop\""));
        assert!(html.contains("id=\"physics-impulse\""));
        assert!(html.contains("id=\"physics-reset\""));
        assert!(html.contains("const CINE_SHADER"));
        assert!(html.contains("uFx"));
        assert!(html.contains("window.CANNON"));
        assert!(
            !html.contains("window.prompt("),
            "token entry must use the inline dialog, not a blocking prompt"
        );
        assert!(html.contains("Bearer Token 已保存到本会话"));
        // 0.0.42: benchmark/calibration tab, sample CSV import, QC summary,
        // calibration job polling/cancel, and explicit non-production guardrails.
        assert!(html.contains("data-tab=\"bench\""));
        assert!(html.contains("基准标定"));
        assert!(html.contains("/api/v1/benchmarks"));
        assert!(html.contains("/api/v1/datasets/sample"));
        assert!(html.contains("/api/v1/datasets/public"));
        assert!(html.contains("id=\"ds-public\""));
        assert!(html.contains("UCI 城市污水处理厂真实公开数据"));
        assert!(html.contains("/api/v1/calibrations/auto"));
        assert!(html.contains("data-cal-job="));
        assert!(html.contains("data-cal-cancel="));
        assert!(html.contains("不会自动替换生产参数"));
        assert!(html.contains("if (name === \"bench\") {"));
        assert!(html.contains("switchBenchSub(state.benchSub);"));
        assert!(html.contains("if (state.booted) loadBenchTab({quiet: true});"));
        assert!(html.contains("if (state.tab === \"bench\") loadBenchTab();"));
        // 0.0.43: EKF state estimation tab, soft sensors, sensor fault health,
        // safe downgrade and bad-data AI-cycle verification.
        assert!(html.contains("data-tab=\"est\""));
        assert!(html.contains("data-tab-panel=\"est\""));
        assert!(html.contains("状态估计"));
        assert!(html.contains("/api/v1/estimation/runs"));
        assert!(html.contains("id=\"est-run\""));
        assert!(html.contains("id=\"est-verify-loop\""));
        assert!(html.contains("data-est-run="));
        assert!(html.contains("data-open-ai-cycle="));
        assert!(html.contains("EKF-ASM1-CSTR") || html.contains("EKF"));
        assert!(html.contains("软测量"));
        assert!(html.contains("id=\"ai-faults\""));
        assert!(html
            .contains("if (name === \"est\" && state.booted) loadEstimationTab({quiet: true});"));
        assert!(html.contains("if (state.tab === \"est\") loadEstimationTab();"));
        assert!(html.contains("function runEstimation("));
        assert!(html.contains("function runEstimationLoop("));
        assert!(html.contains("function renderEstimationDetail("));
        assert!(html.contains("sensor_faults: sensorFaults"));
        assert!(html.contains("estRun.disabled = state.estBusy === true || !canOperate;"));
        // 0.0.46: constrained multi-objective MPC and Pareto comparison in the AI tab.
        assert!(html.contains("id=\"mpc-card\""));
        assert!(html.contains("id=\"mpc-solve\""));
        assert!(html.contains("id=\"mpc-pareto\""));
        assert!(html.contains("/api/v1/mpc/solve"));
        assert!(html.contains("/api/v1/autolab/runs"));
        assert!(html.contains("/api/v1/knowledge"));
        assert!(html.contains("id=\"autolab-run\""));
        assert!(html.contains("id=\"autolab-history-context\""));
        assert!(html.contains("history_context"));
        assert!(html.contains("/api/v1/mpc/pareto"));
        assert!(html.contains("function solveMpc("));
        assert!(html.contains("function solveMpcPareto("));
        assert!(html.contains("mpcSolve.disabled") || html.contains("#mpc-solve"));
        // 0.0.47: AI Conductor x MPC integration and closed-loop scenario controls.
        assert!(html.contains("id=\"ai-scenario\""));
        assert!(html.contains("id=\"ai-mpc\""));
        assert!(html.contains("scenario,"));
        assert!(html.contains("mpc_enabled: mpcEnabled"));
        assert!(html.contains("MPC 联动"));
        assert!(html.contains("const scenario = $(\"#ai-scenario\")"));
    }

    #[tokio::test]
    async fn autolab_api_replays_backfilled_history_context_as_computed_variant() {
        use crate::store::KnowledgeEntryRecord;
        let store = Store::in_memory(8).expect("store");
        store
            .insert_knowledge_entry(&KnowledgeEntryRecord {
                id: "kn-hist-dc-api".to_owned(),
                kind: "decision_history".to_owned(),
                title: "历史 AI 闭环复盘 · API".to_owned(),
                summary: "historical decision".to_owned(),
                evidence_json: json!({
                    "decision_cycle_id": "dc-api",
                    "final_controls": {
                        "do_setpoint": 1.35,
                        "internal_recirc": 2.4,
                        "ras_ratio": 1.0,
                        "was_ratio": 0.02,
                        "pac_dose": 20.0
                    },
                    "final_outcome": {"cost": 0.70, "feasible": true}
                })
                .to_string(),
                tags_json: json!(["history", "decision"]).to_string(),
                source_id: Some("dc-api".to_owned()),
                created_at: 1_790_000_000,
            })
            .expect("insert history");
        let security = Security::with_tokens(&[("ops", Role::Operator)], 10_000);
        let router = build_router_with(store, security, None);
        let created = router
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/autolab/runs")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer ops")
                    .body(Body::from(
                        serde_json::to_vec(&json!({
                            "name": "api-history-autolab",
                            "model": "asm2d",
                            "duration_min": 1440
                        }))
                        .expect("json"),
                    ))
                    .expect("request"),
            )
            .await
            .expect("response");
        assert_eq!(created.status(), StatusCode::CREATED);
        let body = body_json(created).await;
        assert_eq!(body["history_context"]["backfilled_entries"], 1);
        assert_eq!(
            body["history_context"]["replay_variant"],
            "history_best_replay"
        );
        assert_eq!(
            body["history_context"]["replay_source_entry"],
            "kn-hist-dc-api"
        );
        assert!(body["variants"]
            .as_array()
            .expect("variants")
            .iter()
            .any(|variant| variant["name"] == "history_best_replay"));
        assert!(
            body["strategy_candidate"]["checks"]
                .as_array()
                .expect("checks")
                .iter()
                .any(|check| check["name"] == "historical_replay_evaluated"
                    && check["passed"] == true)
        );
        assert_eq!(body["simulation_only"], true);
        assert_eq!(body["field_write"], false);
    }

    #[tokio::test]
    async fn autolab_endpoint_gates_and_exposes_knowledge_and_strategies() {
        let store = Store::in_memory(8).expect("store");
        let security = Security::with_tokens(
            &[
                ("view", Role::Viewer),
                ("ops", Role::Operator),
                ("root", Role::Admin),
            ],
            10_000,
        );
        let router = build_router_with(store, security, None);
        let body = json!({"name": "api-autolab", "model": "asm2d", "duration_min": 1440});
        let payload = serde_json::to_vec(&body).expect("json");

        for (token, expected) in [
            (None, StatusCode::UNAUTHORIZED),
            (Some("Bearer view"), StatusCode::FORBIDDEN),
        ] {
            let mut builder = Request::builder()
                .method("POST")
                .uri("/api/v1/autolab/runs")
                .header(header::CONTENT_TYPE, "application/json");
            if let Some(token) = token {
                builder = builder.header(header::AUTHORIZATION, token);
            }
            let response = router
                .clone()
                .oneshot(builder.body(Body::from(payload.clone())).expect("request"))
                .await
                .expect("autolab gated response");
            assert_eq!(response.status(), expected);
        }

        // Malformed JSON from an anonymous caller is rejected at auth, not schema parsing.
        let malformed = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/autolab/runs")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from("{"))
                    .expect("malformed"),
            )
            .await
            .expect("malformed response");
        assert_eq!(malformed.status(), StatusCode::UNAUTHORIZED);

        let invalid = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/autolab/runs")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer ops")
                    .body(Body::from(
                        serde_json::to_vec(
                            &json!({"name": "bad", "model": "adm1", "duration_min": 30}),
                        )
                        .expect("json"),
                    ))
                    .expect("invalid request"),
            )
            .await
            .expect("invalid response");
        assert_eq!(invalid.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let invalid = body_json(invalid).await;
        assert_eq!(invalid["code"], "VALIDATION_FAILED");

        let created = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/autolab/runs")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer ops")
                    .body(Body::from(payload))
                    .expect("autolab request"),
            )
            .await
            .expect("autolab response");
        assert_eq!(created.status(), StatusCode::CREATED);
        let location = created
            .headers()
            .get(header::LOCATION)
            .and_then(|value| value.to_str().ok())
            .expect("location")
            .to_owned();
        let created = body_json(created).await;
        let run_id = created["id"].as_str().expect("run id").to_owned();
        assert_eq!(location, format!("/api/v1/autolab/runs/{run_id}"));
        assert_eq!(created["strategy_candidate"]["status"], "accepted");
        let knowledge_ids = created["knowledge_ids"]
            .as_array()
            .expect("knowledge ids")
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect::<Vec<_>>();
        assert!(knowledge_ids.len() >= 4);
        let strategy_id = created["strategy_candidate"]["id"]
            .as_str()
            .expect("strategy id")
            .to_owned();

        for path in [
            "/api/v1/autolab/runs",
            "/api/v1/knowledge",
            "/api/v1/strategies",
        ] {
            let anon = router
                .clone()
                .oneshot(
                    Request::builder()
                        .uri(path)
                        .body(Body::empty())
                        .expect("anon read"),
                )
                .await
                .expect("anon read response");
            assert_eq!(anon.status(), StatusCode::UNAUTHORIZED, "{path}");
            let viewer = router
                .clone()
                .oneshot(
                    Request::builder()
                        .uri(path)
                        .header(header::AUTHORIZATION, "Bearer view")
                        .body(Body::empty())
                        .expect("viewer read"),
                )
                .await
                .expect("viewer read response");
            assert_eq!(viewer.status(), StatusCode::OK, "{path}");
        }

        let list = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/autolab/runs?limit=10")
                    .header(header::AUTHORIZATION, "Bearer view")
                    .body(Body::empty())
                    .expect("list"),
            )
            .await
            .expect("list response");
        let list = body_json(list).await;
        assert!(list["runs"]
            .as_array()
            .is_some_and(|runs| runs.iter().any(|run| run["id"] == run_id)));

        let detail = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri(&location)
                    .header(header::AUTHORIZATION, "Bearer view")
                    .body(Body::empty())
                    .expect("detail"),
            )
            .await
            .expect("detail response");
        assert_eq!(detail.status(), StatusCode::OK);
        let detail = body_json(detail).await;
        assert_eq!(detail["id"], run_id);
        assert_eq!(
            detail["result"]["hypotheses"]
                .as_array()
                .expect("hypotheses")
                .len(),
            4
        );

        let knowledge = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/knowledge?kind=hypothesis&limit=10")
                    .header(header::AUTHORIZATION, "Bearer view")
                    .body(Body::empty())
                    .expect("knowledge list"),
            )
            .await
            .expect("knowledge list response");
        let knowledge = body_json(knowledge).await;
        let entries = knowledge["entries"].as_array().expect("entries");
        assert!(!entries.is_empty());
        assert!(entries.iter().all(|entry| entry["kind"] == "hypothesis"));
        let entry_id = entries[0]["id"].as_str().expect("entry id").to_owned();
        let entry = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/api/v1/knowledge/{entry_id}"))
                    .header(header::AUTHORIZATION, "Bearer view")
                    .body(Body::empty())
                    .expect("knowledge detail"),
            )
            .await
            .expect("knowledge detail response");
        assert_eq!(entry.status(), StatusCode::OK);
        assert_eq!(body_json(entry).await["id"], entry_id);
        let missing = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/knowledge/kn-missing")
                    .header(header::AUTHORIZATION, "Bearer view")
                    .body(Body::empty())
                    .expect("knowledge missing"),
            )
            .await
            .expect("knowledge missing response");
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
        assert_eq!(body_json(missing).await["code"], "KNOWLEDGE_NOT_FOUND");

        let strategy = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/api/v1/strategies/{strategy_id}"))
                    .header(header::AUTHORIZATION, "Bearer view")
                    .body(Body::empty())
                    .expect("strategy detail"),
            )
            .await
            .expect("strategy detail response");
        assert_eq!(strategy.status(), StatusCode::OK);
        let strategy = body_json(strategy).await;
        assert_eq!(strategy["status"], "accepted");
        assert_eq!(strategy["benchmark"].as_array().expect("rows").len(), 5);
        assert_eq!(strategy["regression"]["passed"], true);
        let missing = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/strategies/st-missing")
                    .header(header::AUTHORIZATION, "Bearer view")
                    .body(Body::empty())
                    .expect("strategy missing"),
            )
            .await
            .expect("strategy missing response");
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
        assert_eq!(body_json(missing).await["code"], "STRATEGY_NOT_FOUND");
    }

    #[tokio::test]
    async fn field_control_api_gates_and_auto_cycle_writes_gateway_with_audit_trace() {
        let store = Store::in_memory(8).expect("store");
        let security = Security::with_tokens(
            &[
                ("view", Role::Viewer),
                ("ops", Role::Operator),
                ("root", Role::Admin),
            ],
            10_000,
        );
        let router = build_router_with(store.clone(), security, None);

        let anon = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/automation/field-state")
                    .body(Body::empty())
                    .expect("anon state"),
            )
            .await
            .expect("anon state response");
        assert_eq!(anon.status(), StatusCode::UNAUTHORIZED);
        let state_response = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/automation/field-state")
                    .header(header::AUTHORIZATION, "Bearer view")
                    .body(Body::empty())
                    .expect("viewer state"),
            )
            .await
            .expect("viewer state response");
        assert_eq!(state_response.status(), StatusCode::OK);
        let state = body_json(state_response).await;
        assert_eq!(state["emergency_stop"], false);
        assert_eq!(state["policy"], "simulation");
        assert_eq!(state["gateway"]["simulated"], true);
        assert_eq!(
            state["allowed_policies"]
                .as_array()
                .expect("policies")
                .len(),
            5
        );
        assert_eq!(state["mappings"].as_array().expect("mappings").len(), 5);

        let control = |token: &'static str, body: Value| {
            let router = router.clone();
            async move {
                router
                    .oneshot(
                        Request::builder()
                            .method("POST")
                            .uri("/api/v1/automation/field-control")
                            .header(header::CONTENT_TYPE, "application/json")
                            .header(header::AUTHORIZATION, format!("Bearer {token}"))
                            .body(Body::from(serde_json::to_vec(&body).expect("json")))
                            .expect("control request"),
                    )
                    .await
                    .expect("control response")
            }
        };
        let viewer = control("view", json!({"action": "emergency_stop"})).await;
        assert_eq!(viewer.status(), StatusCode::FORBIDDEN);
        let estop = control(
            "ops",
            json!({"action": "emergency_stop", "reason": "api-test"}),
        )
        .await;
        assert_eq!(estop.status(), StatusCode::OK);
        let estop = body_json(estop).await;
        assert_eq!(estop["emergency_stop"], true);
        assert!(estop["audit_seq"].as_i64().unwrap_or(0) > 0);
        assert_eq!(estop["audit_action"], "field.emergency_stop");
        let cleared = control(
            "ops",
            json!({"action": "clear_emergency_stop", "reason": "api-test"}),
        )
        .await;
        assert_eq!(cleared.status(), StatusCode::OK);
        assert_eq!(body_json(cleared).await["emergency_stop"], false);
        let policy = control(
            "ops",
            json!({"action": "set_policy", "policy": "auto_with_guardrails", "reason": "api-test"}),
        )
        .await;
        assert_eq!(policy.status(), StatusCode::OK);
        let policy = body_json(policy).await;
        assert_eq!(policy["policy"], "auto_with_guardrails");
        assert_eq!(policy["audit_action"], "field.policy_changed");
        let bad_action = control("ops", json!({"action": "nope"})).await;
        assert_eq!(bad_action.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let bad_policy = control("ops", json!({"action": "set_policy", "policy": "yolo"})).await;
        assert_eq!(bad_policy.status(), StatusCode::UNPROCESSABLE_ENTITY);

        let body = json!({
            "name": "api-field-auto",
            "model": "asm2d",
            "mode": "auto",
            "cycles": 1,
            "warmup_min": 1440.0,
            "cycle_min": 60.0,
            "field_policy": "auto_with_guardrails"
        });
        let created = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/ai/cycles")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer ops")
                    .body(Body::from(serde_json::to_vec(&body).expect("json")))
                    .expect("create"),
            )
            .await
            .expect("create response");
        assert_eq!(created.status(), StatusCode::ACCEPTED);
        let id = body_json(created).await["id"]
            .as_str()
            .expect("id")
            .to_owned();
        let mut detail = Value::Null;
        for _ in 0..150 {
            let response = router
                .clone()
                .oneshot(
                    Request::builder()
                        .uri(format!("/api/v1/ai/cycles/{id}"))
                        .header(header::AUTHORIZATION, "Bearer view")
                        .body(Body::empty())
                        .expect("detail"),
                )
                .await
                .expect("detail response");
            assert_eq!(response.status(), StatusCode::OK);
            detail = body_json(response).await;
            if detail["status"] != "running" {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        assert_eq!(detail["status"], "succeeded", "{detail}");
        assert_eq!(
            detail["summary"]["field_execution"]["effective_policy"],
            "auto_with_guardrails"
        );
        assert_eq!(
            detail["summary"]["field_execution"]["gateway_real_configured"],
            false
        );
        assert_eq!(detail["summary"]["field_write"], true, "{detail}");
        assert!(
            detail["summary"]["field_execution"]["writes_applied"]
                .as_u64()
                .unwrap_or(0)
                >= 1
        );
        let step = detail["steps"]
            .as_array()
            .expect("steps")
            .iter()
            .find(|step| step["stage"] == "execute")
            .expect("execute step");
        assert_eq!(step["evidence"]["field_write"], true);
        assert_eq!(step["evidence"]["field_policy"], "auto_with_guardrails");
        let points = body_json(
            router
                .clone()
                .oneshot(
                    Request::builder()
                        .uri("/api/v1/industrial/points")
                        .header(header::AUTHORIZATION, "Bearer view")
                        .body(Body::empty())
                        .expect("points"),
                )
                .await
                .expect("points response"),
        )
        .await;
        assert_eq!(points["points"].as_array().expect("points").len(), 11);
        let audit = body_json(
            router
                .clone()
                .oneshot(
                    Request::builder()
                        .uri("/api/v1/industrial/audit?limit=50")
                        .header(header::AUTHORIZATION, "Bearer root")
                        .body(Body::empty())
                        .expect("audit"),
                )
                .await
                .expect("audit response"),
        )
        .await;
        let trace = format!("dc={id}");
        assert!(audit["records"]
            .as_array()
            .expect("records")
            .iter()
            .any(|record| {
                record["action"] == "industrial.write"
                    && record["reason"].as_str().unwrap_or("").contains(&trace)
                    && record["reason"]
                        .as_str()
                        .unwrap_or("")
                        .contains("policy=auto_with_guardrails")
                    && record["reason"].as_str().unwrap_or("").contains("model=")
            }));
        let field_state = body_json(
            router
                .clone()
                .oneshot(
                    Request::builder()
                        .uri("/api/v1/automation/field-state")
                        .header(header::AUTHORIZATION, "Bearer view")
                        .body(Body::empty())
                        .expect("field state"),
                )
                .await
                .expect("field state response"),
        )
        .await;
        assert_eq!(field_state["deadman"]["armed"], false);
        assert!(
            field_state["deadman"]["last_beat_at"].as_i64().unwrap_or(0) > 0,
            "auto loop must have emitted at least one dead-man heartbeat: {field_state}"
        );
        let gate = router
            .oneshot(
                Request::builder()
                    .uri("/api/openapi.json")
                    .body(Body::empty())
                    .expect("openapi"),
            )
            .await
            .expect("openapi response");
        assert_eq!(gate.status(), StatusCode::OK);
        let document = body_json(gate).await;
        assert!(document["paths"]["/api/v1/automation/field-confirmations"].is_object());
        assert!(
            document["paths"]["/api/v1/automation/field-confirmations/{id}/confirm"].is_object()
        );
        assert!(
            document["paths"]["/api/v1/automation/field-confirmations/{id}/reject"].is_object()
        );
        assert!(document["paths"]["/api/v1/knowledge/backfill"].is_object());
    }

    #[tokio::test]
    async fn manual_confirm_confirmation_api_and_knowledge_backfill_flow() {
        let store = Store::in_memory(8).expect("store");
        let security = Security::with_tokens(
            &[
                ("view", Role::Viewer),
                ("ops", Role::Operator),
                ("root", Role::Admin),
            ],
            10_000,
        );
        let router = build_router_with(store.clone(), security, None);
        let post_json = |uri: String, token: &'static str, body: Value| {
            let router = router.clone();
            async move {
                router
                    .oneshot(
                        Request::builder()
                            .method("POST")
                            .uri(uri)
                            .header(header::CONTENT_TYPE, "application/json")
                            .header(header::AUTHORIZATION, format!("Bearer {token}"))
                            .body(Body::from(serde_json::to_vec(&body).expect("json")))
                            .expect("request"),
                    )
                    .await
                    .expect("response")
            }
        };
        let get_json = |uri: String, token: &'static str| {
            let router = router.clone();
            async move {
                router
                    .oneshot(
                        Request::builder()
                            .uri(uri)
                            .header(header::AUTHORIZATION, format!("Bearer {token}"))
                            .body(Body::empty())
                            .expect("request"),
                    )
                    .await
                    .expect("response")
            }
        };
        let policy = post_json(
            "/api/v1/automation/field-control".to_owned(),
            "ops",
            json!({"action": "set_policy", "policy": "manual_confirm", "reason": "api manual test"}),
        )
        .await;
        assert_eq!(policy.status(), StatusCode::OK);
        let created = post_json(
            "/api/v1/ai/cycles".to_owned(),
            "ops",
            json!({
                "name": "api-manual-confirm",
                "model": "asm2d",
                "mode": "auto",
                "cycles": 1,
                "warmup_min": 1440.0,
                "cycle_min": 60.0,
                "field_policy": "manual_confirm"
            }),
        )
        .await;
        assert_eq!(created.status(), StatusCode::ACCEPTED);
        let cycle_id = body_json(created).await["id"]
            .as_str()
            .expect("cycle id")
            .to_owned();
        let mut detail = Value::Null;
        for _ in 0..150 {
            let response = get_json(format!("/api/v1/ai/cycles/{cycle_id}"), "view").await;
            assert_eq!(response.status(), StatusCode::OK);
            detail = body_json(response).await;
            if detail["status"] != "running" {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        assert_eq!(detail["status"], "succeeded", "{detail}");
        assert_eq!(
            detail["summary"]["field_execution"]["effective_policy"],
            "manual_confirm"
        );
        assert_eq!(detail["summary"]["field_write"], false);
        let pending = detail["summary"]["field_execution"]["pending_confirmations"]
            .as_array()
            .expect("pending confirmations");
        assert_eq!(pending.len(), 1, "{detail}");
        let confirmation_id = pending[0]["confirmation_id"]
            .as_str()
            .expect("confirmation id")
            .to_owned();
        assert!(confirmation_id.starts_with("fc-"));

        let listed = body_json(
            get_json(
                "/api/v1/automation/field-confirmations?status=pending&limit=5".to_owned(),
                "view",
            )
            .await,
        )
        .await;
        assert_eq!(listed["items"].as_array().expect("items").len(), 1);
        assert_eq!(listed["items"][0]["id"], confirmation_id);
        assert_eq!(listed["items"][0]["status"], "pending");
        assert!(!listed["items"][0]["commands"]
            .as_array()
            .expect("commands")
            .is_empty());

        let viewer_confirm = post_json(
            format!("/api/v1/automation/field-confirmations/{confirmation_id}/confirm"),
            "view",
            json!({"note": "viewer should not confirm"}),
        )
        .await;
        assert_eq!(viewer_confirm.status(), StatusCode::FORBIDDEN);
        let bad_note = post_json(
            format!("/api/v1/automation/field-confirmations/{confirmation_id}/confirm"),
            "ops",
            json!({"note": "x".repeat(201)}),
        )
        .await;
        assert_eq!(bad_note.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let confirmed = post_json(
            format!("/api/v1/automation/field-confirmations/{confirmation_id}/confirm"),
            "ops",
            json!({"note": "api verified"}),
        )
        .await;
        assert_eq!(confirmed.status(), StatusCode::OK);
        let confirmed = body_json(confirmed).await;
        assert_eq!(confirmed["audit_action"], "field.confirm.applied");
        assert_eq!(confirmed["confirmation"]["status"], "confirmed");
        assert!(confirmed["applied_count"].as_u64().unwrap_or(0) >= 1);
        assert_eq!(confirmed["field_write"], true);
        assert!(confirmed["audit_seq"].as_i64().unwrap_or(0) > 0);
        let remaining = body_json(
            get_json(
                "/api/v1/automation/field-confirmations?status=pending&limit=5".to_owned(),
                "view",
            )
            .await,
        )
        .await;
        assert!(remaining["items"].as_array().expect("items").is_empty());
        let not_found = post_json(
            "/api/v1/automation/field-confirmations/fc-missing/confirm".to_owned(),
            "ops",
            json!({"note": "missing"}),
        )
        .await;
        assert_eq!(not_found.status(), StatusCode::NOT_FOUND);

        let viewer_backfill = post_json(
            "/api/v1/knowledge/backfill".to_owned(),
            "view",
            json!({"limit": 20}),
        )
        .await;
        assert_eq!(viewer_backfill.status(), StatusCode::FORBIDDEN);
        let backfill = post_json(
            "/api/v1/knowledge/backfill".to_owned(),
            "ops",
            json!({"limit": 20}),
        )
        .await;
        assert_eq!(backfill.status(), StatusCode::OK);
        let backfill = body_json(backfill).await;
        assert!(
            backfill["inserted_decision_cycles"].as_u64().unwrap_or(0) >= 1,
            "{backfill}"
        );
        assert!(backfill["entry_ids"]
            .as_array()
            .expect("entry ids")
            .iter()
            .any(|id| id.as_str().unwrap_or("").starts_with("kn-hist-dc-")));
        assert!(backfill["audit_seq"].as_i64().unwrap_or(0) > 0);
        let again = post_json(
            "/api/v1/knowledge/backfill".to_owned(),
            "ops",
            json!({"limit": 20}),
        )
        .await;
        let again = body_json(again).await;
        assert_eq!(again["inserted"], 0, "{again}");
        assert!(again["skipped_existing"].as_u64().unwrap_or(0) >= 1);
        let knowledge = body_json(
            get_json(
                "/api/v1/knowledge?kind=decision_history&limit=10".to_owned(),
                "view",
            )
            .await,
        )
        .await;
        assert!(!knowledge["entries"].as_array().expect("entries").is_empty());
        let audits = store.list_audit(120).expect("audit");
        assert!(audits
            .iter()
            .any(|record| record.action == "field.confirm.applied"));
        assert!(audits
            .iter()
            .any(|record| record.action == "knowledge.backfill"));
    }

    #[tokio::test]
    async fn mpc_endpoint_requires_operator_and_returns_safe_plan() {
        let store = Store::in_memory(8).expect("store");
        let security = Security::with_tokens(
            &[
                ("view", Role::Viewer),
                ("ops", Role::Operator),
                ("root", Role::Admin),
            ],
            10_000,
        );
        let router = build_router_with(store, security, None);
        let body = json!({
            "name": "api-mpc",
            "model": "asm2d",
            "horizon_h": 24,
            "stages": 2
        });
        let payload = serde_json::to_vec(&body).expect("json");
        let anon = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/mpc/solve")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(payload.clone()))
                    .expect("anon mpc"),
            )
            .await
            .expect("anon mpc response");
        assert_eq!(anon.status(), StatusCode::UNAUTHORIZED);
        let viewer = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/mpc/solve")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer view")
                    .body(Body::from(payload.clone()))
                    .expect("viewer mpc"),
            )
            .await
            .expect("viewer mpc response");
        assert_eq!(viewer.status(), StatusCode::FORBIDDEN);
        let invalid = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/mpc/solve")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer ops")
                    .body(Body::from(
                        serde_json::to_vec(&json!({"horizon_h": 1})).expect("json"),
                    ))
                    .expect("invalid mpc"),
            )
            .await
            .expect("invalid mpc response");
        assert_eq!(invalid.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let ok = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/mpc/solve")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer ops")
                    .body(Body::from(payload))
                    .expect("operator mpc"),
            )
            .await
            .expect("operator mpc response");
        assert_eq!(ok.status(), StatusCode::OK);
        let value = body_json(ok).await;
        assert_eq!(value["method"], "linearized-gain-mpc-clarabel");
        assert_eq!(value["simulation_only"], true);
        assert_eq!(value["field_write"], false);
        assert_eq!(value["qp"]["stages"], 2);
        assert!(value["robustness"]["scenarios"].is_array());
        assert!(value["recommended_controls"].is_object());
        assert!(value["plan"].as_array().unwrap().len() == 2);
    }

    #[tokio::test]
    async fn ai_task_plan_preview_is_read_only_viewer_safe_and_guard_aware() {
        let store = Store::in_memory(8).expect("store");
        let security =
            Security::with_tokens(&[("view", Role::Viewer), ("ops", Role::Operator)], 10_000);
        let router = build_router_with(store, security, None);
        let body = json!({
            "name": "api-plan-preview",
            "model": "asm2d",
            "mode": "auto",
            "cycles": 6,
            "cycle_min": 60,
            "warmup_min": 60,
            "mpc_enabled": true,
            "goal": {"effluent_limits": {"cod": 50, "ss": 10, "nh4_n": 5, "tn": 15, "tp": 0.5}}
        });
        let raw = serde_json::to_vec(&body).expect("json");
        let anonymous = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/ai/plan/preview")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(raw.clone()))
                    .expect("anon plan"),
            )
            .await
            .expect("anon plan response");
        assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);

        let viewer = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/ai/plan/preview")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer view")
                    .body(Body::from(raw.clone()))
                    .expect("viewer plan"),
            )
            .await
            .expect("viewer plan response");
        assert_eq!(viewer.status(), StatusCode::OK);
        let value = body_json(viewer).await;
        assert_eq!(value["preview"], true);
        assert_eq!(value["deterministic"], true);
        assert_eq!(value["simulation_only"], true);
        assert_eq!(value["field_write"], false);
        assert_eq!(value["plan"]["schema"], "aquapilot.task-plan/1");
        assert_eq!(value["plan"]["status"], "planned");
        assert_eq!(
            value["plan"]["milestones"]
                .as_array()
                .expect("milestones")
                .len(),
            6
        );
        assert_eq!(
            value["plan"]["replan_rules"]
                .as_array()
                .expect("rules")
                .len(),
            6
        );
        assert_eq!(value["plan"]["levers"][0]["enabled"], true);

        // Guard preview is deterministic: a stuck DO sensor marks M2 blocked
        // and surfaces a P0 safe-hold adaptation before anything is launched.
        let mut guarded = body.clone();
        guarded["sensor_faults"] = json!([{"sensor": "do", "kind": "stuck", "start_min": 240}]);
        let guarded_response = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/ai/plan/preview")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer view")
                    .body(Body::from(
                        serde_json::to_vec(&guarded).expect("guarded json"),
                    ))
                    .expect("guarded plan"),
            )
            .await
            .expect("guarded plan response");
        assert_eq!(guarded_response.status(), StatusCode::OK);
        let guarded_value = body_json(guarded_response).await;
        assert_eq!(guarded_value["plan"]["status"], "planned_degraded");
        assert_eq!(guarded_value["plan"]["milestones"][1]["status"], "blocked");
        assert_eq!(
            guarded_value["plan"]["adaptations"][0]["trigger"],
            "guard_untrusted"
        );
        assert_eq!(guarded_value["plan"]["adaptations"][0]["priority"], "P0");

        let mut invalid = body.clone();
        invalid["cycles"] = json!(0);
        let invalid_response = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/ai/plan/preview")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer view")
                    .body(Body::from(
                        serde_json::to_vec(&invalid).expect("invalid json"),
                    ))
                    .expect("invalid plan"),
            )
            .await
            .expect("invalid plan response");
        assert_eq!(invalid_response.status(), StatusCode::UNPROCESSABLE_ENTITY);

        // Preview must not enqueue a decision cycle.
        let cycles = router
            .oneshot(
                Request::builder()
                    .uri("/api/v1/ai/cycles")
                    .header(header::AUTHORIZATION, "Bearer view")
                    .body(Body::empty())
                    .expect("list cycles"),
            )
            .await
            .expect("cycles response");
        assert_eq!(cycles.status(), StatusCode::OK);
        let cycles_value = body_json(cycles).await;
        assert_eq!(cycles_value["items"].as_array().expect("items").len(), 0);

        let document = {
            let store = Store::in_memory(8).expect("store");
            let router = build_router(store);
            let response = router
                .oneshot(
                    Request::builder()
                        .uri("/api/openapi.json")
                        .body(Body::empty())
                        .expect("openapi"),
                )
                .await
                .expect("openapi response");
            body_json(response).await
        };
        assert!(
            document["paths"]["/api/v1/ai/plan/preview"]["post"]["responses"]["200"].is_object()
        );
    }

    #[tokio::test]
    async fn security_headers_csp_and_openapi_security_contract() {
        let store = Store::in_memory(4).expect("store");
        let router = build_router(store);

        let index = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/")
                    .body(Body::empty())
                    .expect("index request"),
            )
            .await
            .expect("index response");
        assert_eq!(index.status(), StatusCode::OK);
        let headers = index.headers();
        for (name, expected) in [
            ("x-content-type-options", "nosniff"),
            ("x-frame-options", "DENY"),
            ("referrer-policy", "no-referrer"),
            (
                "permissions-policy",
                "camera=(), microphone=(), geolocation=()",
            ),
        ] {
            assert_eq!(
                headers.get(name).and_then(|value| value.to_str().ok()),
                Some(expected),
                "missing or wrong {name} header"
            );
        }
        let csp = headers
            .get("content-security-policy")
            .and_then(|value| value.to_str().ok())
            .expect("CSP header");
        assert!(csp.contains("default-src 'self'"), "{csp}");
        assert!(csp.contains("frame-ancestors 'none'"), "{csp}");
        assert!(csp.contains("object-src 'none'"), "{csp}");
        let html = index
            .into_body()
            .collect()
            .await
            .expect("index body")
            .to_bytes();
        let html = String::from_utf8(html.to_vec()).expect("utf8 index");
        assert!(html.contains("q.active ?? \"—\""));

        let health = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/health")
                    .body(Body::empty())
                    .expect("health request"),
            )
            .await
            .expect("health response");
        assert_eq!(
            health
                .headers()
                .get("x-content-type-options")
                .and_then(|value| value.to_str().ok()),
            Some("nosniff")
        );

        let openapi = router
            .oneshot(
                Request::builder()
                    .uri("/api/openapi.json")
                    .body(Body::empty())
                    .expect("openapi request"),
            )
            .await
            .expect("openapi response");
        let document = body_json(openapi).await;
        assert_eq!(document["security"], json!([{"bearerAuth": []}]));
        assert_eq!(
            document["components"]["securitySchemes"]["bearerAuth"]["scheme"],
            "bearer"
        );
        for path in [
            "/",
            "/api/health",
            "/api/auth-required",
            "/api/openapi.json",
            "/api/v1/presets",
        ] {
            assert_eq!(
                document["paths"][path]["get"]["security"],
                json!([]),
                "public path {path} must override security to []"
            );
        }
        assert!(
            document["paths"]["/api/v1/experiments"]["get"]
                .get("security")
                .is_none(),
            "protected paths inherit document-level bearerAuth"
        );
    }

    #[tokio::test]
    async fn health_reports_unreadable_queue_as_null_not_zero() {
        let db = std::env::temp_dir().join(format!(
            "aquapilot-health-broken-{}-{}.sqlite",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or_default()
        ));
        {
            let store = Store::open(&db, 2).expect("create database");
            drop(store);
        }
        {
            let conn = rusqlite::Connection::open(&db).expect("open raw database");
            conn.execute_batch("DROP TABLE experiments;")
                .expect("break experiments table");
        }
        let store = Store::open_read_only(&db).expect("read-only open");
        let router = build_router(store);
        let health = router
            .oneshot(
                Request::builder()
                    .uri("/api/health")
                    .body(Body::empty())
                    .expect("health request"),
            )
            .await
            .expect("health response");
        assert_eq!(health.status(), StatusCode::OK);
        let health = body_json(health).await;
        assert_eq!(health["ok"], false);
        assert_eq!(health["status"], "degraded");
        assert_eq!(health["queue"]["active"], Value::Null);
        assert!(
            health["queue"]["error"]
                .as_str()
                .is_some_and(|error| !error.is_empty()),
            "storage error must be reported: {health}"
        );
        let _ = std::fs::remove_file(&db);
        let _ = std::fs::remove_file(format!("{}-wal", db.display()));
        let _ = std::fs::remove_file(format!("{}-shm", db.display()));
    }

    #[tokio::test]
    async fn asset_registry_api_enforces_roles_and_full_workflow() {
        let store = Store::in_memory(8).expect("store");
        let security =
            Security::with_tokens(&[("view", Role::Viewer), ("ops", Role::Operator)], 10_000);
        let router = build_router_with(store, security, None);

        let anon = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/assets")
                    .body(Body::empty())
                    .expect("anon assets"),
            )
            .await
            .expect("anon response");
        assert_eq!(anon.status(), StatusCode::UNAUTHORIZED);

        let listed = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/assets")
                    .header(header::AUTHORIZATION, "Bearer view")
                    .body(Body::empty())
                    .expect("list assets"),
            )
            .await
            .expect("list response");
        assert_eq!(listed.status(), StatusCode::OK);
        let listed = body_json(listed).await;
        assert_eq!(listed["items"].as_array().expect("items").len(), 5);
        assert_eq!(listed["summary"]["total"], 5);
        assert_eq!(listed["summary"]["running"], 5);

        let register_body = json!({
            "id": "pump-custom-9",
            "name": "备用提升泵",
            "kind": "pump",
            "point_id": "clarifier.ras",
            "maintenance_due_hours": 1000
        });
        let viewer_register = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/assets")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer view")
                    .body(Body::from(
                        serde_json::to_vec(&register_body).expect("json"),
                    ))
                    .expect("viewer register"),
            )
            .await
            .expect("viewer register response");
        assert_eq!(viewer_register.status(), StatusCode::FORBIDDEN);

        let registered = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/assets")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer ops")
                    .body(Body::from(
                        serde_json::to_vec(&register_body).expect("json"),
                    ))
                    .expect("register"),
            )
            .await
            .expect("register response");
        assert_eq!(registered.status(), StatusCode::CREATED);
        assert_eq!(
            registered
                .headers()
                .get(header::LOCATION)
                .and_then(|value| value.to_str().ok()),
            Some("/api/v1/assets/pump-custom-9")
        );

        let duplicate = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/assets")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer ops")
                    .body(Body::from(
                        serde_json::to_vec(&register_body).expect("json"),
                    ))
                    .expect("duplicate register"),
            )
            .await
            .expect("duplicate response");
        assert_eq!(duplicate.status(), StatusCode::CONFLICT);
        assert_eq!(body_json(duplicate).await["code"], "ASSET_EXISTS");

        let fault_body = json!({
            "action": "report_fault",
            "reason": "bearing noise",
            "fault_code": "BEARING_OVERHEAT"
        });
        let faulted = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/assets/blower-aerobic/transition")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer ops")
                    .body(Body::from(serde_json::to_vec(&fault_body).expect("json")))
                    .expect("fault"),
            )
            .await
            .expect("fault response");
        assert_eq!(faulted.status(), StatusCode::OK);
        let faulted = body_json(faulted).await;
        assert_eq!(faulted["asset"]["status"], "fault");
        assert_eq!(faulted["asset"]["blocked"], true);
        assert_eq!(faulted["audit_action"], "asset.fault");

        let detail = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/assets/blower-aerobic")
                    .header(header::AUTHORIZATION, "Bearer view")
                    .body(Body::empty())
                    .expect("detail"),
            )
            .await
            .expect("detail response");
        assert_eq!(detail.status(), StatusCode::OK);
        let detail = body_json(detail).await;
        assert_eq!(detail["events"].as_array().expect("events").len(), 1);
        assert!(detail["asset"]["actions_allowed"]
            .as_array()
            .expect("actions")
            .contains(&json!("reset_fault")));

        let start_body =
            json!({"action": "start_maintenance", "reason": "repair", "title": "鼓风机检修"});
        let started = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/assets/blower-aerobic/transition")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer ops")
                    .body(Body::from(serde_json::to_vec(&start_body).expect("json")))
                    .expect("start maintenance"),
            )
            .await
            .expect("start maintenance response");
        assert_eq!(started.status(), StatusCode::OK);
        let started = body_json(started).await;
        assert_eq!(started["asset"]["status"], "maintenance");
        assert_eq!(started["order"]["status"], "open");

        let complete_body = json!({"action": "complete_maintenance", "reason": "done"});
        let completed = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/assets/blower-aerobic/transition")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer ops")
                    .body(Body::from(
                        serde_json::to_vec(&complete_body).expect("json"),
                    ))
                    .expect("complete maintenance"),
            )
            .await
            .expect("complete maintenance response");
        assert_eq!(completed.status(), StatusCode::OK);
        let completed = body_json(completed).await;
        assert_eq!(completed["asset"]["status"], "running");
        assert_eq!(completed["asset"]["open_order_count"], 0);

        let runtime = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/assets/blower-aerobic/runtime")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer ops")
                    .body(Body::from(
                        serde_json::to_vec(&json!({"hours": 500.0, "reason": "accumulated"}))
                            .expect("json"),
                    ))
                    .expect("runtime"),
            )
            .await
            .expect("runtime response");
        assert_eq!(runtime.status(), StatusCode::OK);
        let runtime = body_json(runtime).await;
        assert_eq!(runtime["asset"]["runtime_hours"], 500.0);
        assert_eq!(runtime["asset"]["maintenance_due"], true);
        assert_eq!(runtime["created_order"]["trigger"], "runtime");

        let orders = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/maintenance/orders?asset_id=blower-aerobic&status=open&limit=10")
                    .header(header::AUTHORIZATION, "Bearer view")
                    .body(Body::empty())
                    .expect("orders"),
            )
            .await
            .expect("orders response");
        assert_eq!(orders.status(), StatusCode::OK);
        let orders = body_json(orders).await;
        assert_eq!(orders["count"], 1);
        assert_eq!(orders["items"][0]["title"], "运行小时到期预防性维护");

        let manual_order = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/assets/pump-ras/orders")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer ops")
                    .body(Body::from(
                        serde_json::to_vec(&json!({"title": "密封检查", "notes": "preventive"}))
                            .expect("json"),
                    ))
                    .expect("manual order"),
            )
            .await
            .expect("manual order response");
        assert_eq!(manual_order.status(), StatusCode::CREATED);
        let manual_order = body_json(manual_order).await;
        let order_id = manual_order["order"]["id"].as_str().expect("order id");
        let completed_order = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/api/v1/maintenance/orders/{order_id}/complete"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer ops")
                    .body(Body::from(
                        serde_json::to_vec(&json!({"note": "checked"})).expect("json"),
                    ))
                    .expect("complete order"),
            )
            .await
            .expect("complete order response");
        assert_eq!(completed_order.status(), StatusCode::OK);
        let completed_order = body_json(completed_order).await;
        assert_eq!(completed_order["order"]["status"], "completed");
        assert_eq!(completed_order["released_asset"], false);

        let invalid_limit = router
            .oneshot(
                Request::builder()
                    .uri("/api/v1/maintenance/orders?limit=0")
                    .header(header::AUTHORIZATION, "Bearer view")
                    .body(Body::empty())
                    .expect("invalid limit"),
            )
            .await
            .expect("invalid limit response");
        assert_eq!(invalid_limit.status(), StatusCode::BAD_REQUEST);
        assert_eq!(body_json(invalid_limit).await["code"], "INVALID_LIMIT");
    }

    #[tokio::test]
    async fn spare_parts_and_standby_failover_api_workflow() {
        let store = Store::in_memory(8).expect("store");
        let security =
            Security::with_tokens(&[("view", Role::Viewer), ("ops", Role::Operator)], 10_000);
        let router = build_router_with(store, security, None);

        // N+1 standby backup registration and automatic failover/release.
        let backup_body = json!({
            "id": "blower-aerobic-backup",
            "name": "备用好氧曝气风机",
            "kind": "blower",
            "backup_for": "blower-aerobic"
        });
        let backup = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/assets")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer ops")
                    .body(Body::from(serde_json::to_vec(&backup_body).expect("json")))
                    .expect("backup request"),
            )
            .await
            .expect("backup response");
        assert_eq!(backup.status(), StatusCode::CREATED);
        let backup = body_json(backup).await;
        assert_eq!(backup["asset"]["status"], "standby");
        assert_eq!(backup["asset"]["backup_for"], "blower-aerobic");
        assert_eq!(backup["asset"]["point_id"], "aerobic.do");

        let fault = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/assets/blower-aerobic/transition")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer ops")
                    .body(Body::from(
                        serde_json::to_vec(&json!({
                            "action": "report_fault",
                            "reason": "bearing",
                            "fault_code": "BEARING_OVERHEAT"
                        }))
                        .expect("json"),
                    ))
                    .expect("fault request"),
            )
            .await
            .expect("fault response");
        assert_eq!(fault.status(), StatusCode::OK);
        let fault = body_json(fault).await;
        assert_eq!(
            fault["failover"]["activated"]
                .as_array()
                .expect("activated")
                .len(),
            1
        );
        assert_eq!(
            fault["failover"]["activated"][0]["id"],
            "blower-aerobic-backup"
        );
        let detail = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/assets/blower-aerobic")
                    .header(header::AUTHORIZATION, "Bearer view")
                    .body(Body::empty())
                    .expect("detail request"),
            )
            .await
            .expect("detail response");
        let detail = body_json(detail).await;
        assert_eq!(
            detail["backup_assets"].as_array().expect("backups").len(),
            1
        );
        assert_eq!(detail["backup_assets"][0]["status"], "running");
        assert_eq!(detail["backup_assets"][0]["failover_active"], true);

        // Spare parts: auth, seeded inventory, register, adjust, complete order.
        let anon = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/spare-parts")
                    .body(Body::empty())
                    .expect("anon parts"),
            )
            .await
            .expect("anon parts response");
        assert_eq!(anon.status(), StatusCode::UNAUTHORIZED);
        let listed = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/spare-parts")
                    .header(header::AUTHORIZATION, "Bearer view")
                    .body(Body::empty())
                    .expect("parts list"),
            )
            .await
            .expect("parts response");
        assert_eq!(listed.status(), StatusCode::OK);
        let listed = body_json(listed).await;
        assert_eq!(listed["count"], 4);
        assert_eq!(listed["summary"]["low_stock"], 1);

        let viewer_register = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/spare-parts")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer view")
                    .body(Body::from(
                        serde_json::to_vec(&json!({"name": "禁止", "on_hand": 1})).expect("json"),
                    ))
                    .expect("viewer register"),
            )
            .await
            .expect("viewer register response");
        assert_eq!(viewer_register.status(), StatusCode::FORBIDDEN);

        let part_body = json!({
            "id": "sp-api-seal",
            "name": "API 测试密封",
            "sku": "API-SEAL",
            "unit": "件",
            "on_hand": 2,
            "min_quantity": 1,
            "location": "T-02"
        });
        let part = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/spare-parts")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer ops")
                    .body(Body::from(serde_json::to_vec(&part_body).expect("json")))
                    .expect("part register"),
            )
            .await
            .expect("part register response");
        assert_eq!(part.status(), StatusCode::CREATED);
        assert_eq!(
            part.headers()
                .get(header::LOCATION)
                .and_then(|value| value.to_str().ok()),
            Some("/api/v1/spare-parts/sp-api-seal")
        );
        let insufficient = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/spare-parts/sp-api-seal/adjust")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer ops")
                    .body(Body::from(
                        serde_json::to_vec(&json!({"delta": -5, "reason": "too much"}))
                            .expect("json"),
                    ))
                    .expect("insufficient adjust"),
            )
            .await
            .expect("insufficient response");
        assert_eq!(insufficient.status(), StatusCode::CONFLICT);
        assert_eq!(
            body_json(insufficient).await["code"],
            "SPARE_PART_INSUFFICIENT"
        );
        let received = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/spare-parts/sp-api-seal/adjust")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer ops")
                    .body(Body::from(
                        serde_json::to_vec(&json!({"delta": 4, "reason": "restock"}))
                            .expect("json"),
                    ))
                    .expect("receive adjust"),
            )
            .await
            .expect("receive response");
        assert_eq!(received.status(), StatusCode::OK);
        assert_eq!(body_json(received).await["part"]["on_hand"], 6.0);

        let order = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/assets/pump-ras/orders")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer ops")
                    .body(Body::from(
                        serde_json::to_vec(&json!({"title": "API 工单", "notes": "test"}))
                            .expect("json"),
                    ))
                    .expect("order create"),
            )
            .await
            .expect("order response");
        assert_eq!(order.status(), StatusCode::CREATED);
        let order_id = body_json(order).await["order"]["id"]
            .as_str()
            .expect("order id")
            .to_owned();
        let completed = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/api/v1/maintenance/orders/{order_id}/complete"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer ops")
                    .body(Body::from(
                        serde_json::to_vec(&json!({
                            "note": "done",
                            "parts": [
                                {"part_id": "sp-api-seal", "quantity": 2},
                                {"part_id": "sp-fuse-10a", "quantity": 1}
                            ]
                        }))
                        .expect("json"),
                    ))
                    .expect("complete parts"),
            )
            .await
            .expect("complete parts response");
        assert_eq!(completed.status(), StatusCode::OK);
        let completed = body_json(completed).await;
        assert_eq!(completed["order"]["status"], "completed");
        assert_eq!(
            completed["parts_consumed"].as_array().expect("parts").len(),
            2
        );
        let part_detail = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/spare-parts/sp-api-seal")
                    .header(header::AUTHORIZATION, "Bearer view")
                    .body(Body::empty())
                    .expect("part detail"),
            )
            .await
            .expect("part detail response");
        let part_detail = body_json(part_detail).await;
        assert_eq!(part_detail["part"]["on_hand"], 4.0);
        assert_eq!(
            part_detail["movements"]
                .as_array()
                .expect("movements")
                .len(),
            3
        );
        assert_eq!(part_detail["movements"][0]["order_id"], order_id);

        // Releasing the primary fault returns the auto-started backup to standby.
        let reset = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/assets/blower-aerobic/transition")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer ops")
                    .body(Body::from(
                        serde_json::to_vec(&json!({"action": "reset_fault", "reason": "checked"}))
                            .expect("json"),
                    ))
                    .expect("reset request"),
            )
            .await
            .expect("reset response");
        assert_eq!(reset.status(), StatusCode::OK);
        let reset = body_json(reset).await;
        assert_eq!(
            reset["failover"]["released"]
                .as_array()
                .expect("released")
                .len(),
            1
        );
        assert_eq!(reset["failover"]["released"][0]["status"], "standby");
    }

    #[tokio::test]
    async fn asset_ops_v0217_esd_order_lifecycle_workflow() {
        let store = Store::in_memory(8).expect("store");
        let security =
            Security::with_tokens(&[("view", Role::Viewer), ("ops", Role::Operator)], 10_000);
        let router = build_router_with(store, security, None);
        let call = |method: &str, uri: &str, token: &str, body: Option<Value>| {
            let mut builder = Request::builder().method(method).uri(uri);
            if !token.is_empty() {
                builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
            }
            let body = match body {
                Some(value) => {
                    builder = builder.header(header::CONTENT_TYPE, "application/json");
                    Body::from(serde_json::to_vec(&value).expect("json"))
                }
                None => Body::empty(),
            };
            builder.body(body).expect("request")
        };

        assert_eq!(
            router
                .clone()
                .oneshot(call(
                    "POST",
                    "/api/v1/assets/esd",
                    "",
                    Some(json!({"action":"trip"}))
                ))
                .await
                .expect("anon esd")
                .status(),
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            router
                .clone()
                .oneshot(call(
                    "POST",
                    "/api/v1/assets/esd",
                    "view",
                    Some(json!({"action":"trip"}))
                ))
                .await
                .expect("viewer esd")
                .status(),
            StatusCode::FORBIDDEN
        );
        let trip = router
            .clone()
            .oneshot(call(
                "POST",
                "/api/v1/assets/esd",
                "ops",
                Some(json!({"action":"trip","reason":"api drill"})),
            ))
            .await
            .expect("trip esd");
        assert_eq!(trip.status(), StatusCode::OK);
        let trip = body_json(trip).await;
        assert_eq!(trip["affected"], 5);
        assert_eq!(trip["audit_action"], "asset.plant_esd_tripped");
        assert!(trip["assets"]
            .as_array()
            .expect("assets")
            .iter()
            .all(|asset| asset["status"] == "esd_tripped"));
        let listed = router
            .clone()
            .oneshot(call("GET", "/api/v1/assets", "view", None))
            .await
            .expect("list after trip");
        let listed = body_json(listed).await;
        assert_eq!(listed["summary"]["esd_tripped"], 5);
        assert_eq!(listed["summary"]["blocked"], 5);
        let reset = router
            .clone()
            .oneshot(call(
                "POST",
                "/api/v1/assets/esd",
                "ops",
                Some(json!({"action":"reset","reason":"api drill done"})),
            ))
            .await
            .expect("reset esd");
        assert_eq!(reset.status(), StatusCode::OK);
        let reset = body_json(reset).await;
        assert_eq!(reset["affected"], 5);
        assert_eq!(reset["audit_action"], "asset.plant_esd_reset");
        assert!(reset["assets"]
            .as_array()
            .expect("assets")
            .iter()
            .all(|asset| asset["status"] == "running"));

        let created = router
            .clone()
            .oneshot(call(
                "POST",
                "/api/v1/assets/pump-ras/orders",
                "ops",
                Some(json!({
                    "title": "API 工单",
                    "priority": "high",
                    "assignee": "王工",
                    "planned_hours": 2.0
                })),
            ))
            .await
            .expect("create order");
        assert_eq!(created.status(), StatusCode::CREATED);
        let created = body_json(created).await;
        let order_id = created["order"]["id"]
            .as_str()
            .expect("order id")
            .to_owned();
        assert_eq!(created["order"]["priority"], "high");
        assert_eq!(created["order"]["assignee"], "王工");
        assert!(created["order"]["due_at"].as_i64().is_some());
        let orders = router
            .clone()
            .oneshot(call(
                "GET",
                "/api/v1/maintenance/orders?asset_id=pump-ras",
                "view",
                None,
            ))
            .await
            .expect("list orders");
        let orders = body_json(orders).await;
        assert_eq!(orders["items"][0]["asset_status"], "running");
        assert_eq!(orders["items"][0]["cancel_allowed"], true);
        let started = router
            .clone()
            .oneshot(call(
                "POST",
                &format!("/api/v1/maintenance/orders/{order_id}/start"),
                "ops",
                Some(json!({"assignee":"李工"})),
            ))
            .await
            .expect("start order");
        assert_eq!(started.status(), StatusCode::OK);
        let started = body_json(started).await;
        assert_eq!(started["order"]["status"], "in_progress");
        assert_eq!(started["order"]["assignee"], "李工");
        assert_eq!(started["asset"]["status"], "maintenance");
        let cancel_active = router
            .clone()
            .oneshot(call(
                "POST",
                &format!("/api/v1/maintenance/orders/{order_id}/cancel"),
                "ops",
                Some(json!({"reason":"no"})),
            ))
            .await
            .expect("cancel active");
        assert_eq!(cancel_active.status(), StatusCode::CONFLICT);
        let completed = router
            .clone()
            .oneshot(call(
                "POST",
                &format!("/api/v1/maintenance/orders/{order_id}/complete"),
                "ops",
                Some(json!({"note":"done","parts":[]})),
            ))
            .await
            .expect("complete order");
        assert_eq!(completed.status(), StatusCode::OK);
        let completed = body_json(completed).await;
        assert_eq!(completed["order"]["status"], "completed");
        assert_eq!(completed["asset"]["status"], "running");

        let created2 = router
            .clone()
            .oneshot(call(
                "POST",
                "/api/v1/assets/pump-ras/orders",
                "ops",
                Some(json!({"title":"待取消工单"})),
            ))
            .await
            .expect("create order 2");
        let created2 = body_json(created2).await;
        let order2 = created2["order"]["id"].as_str().expect("order 2 id");
        let cancelled = router
            .clone()
            .oneshot(call(
                "POST",
                &format!("/api/v1/maintenance/orders/{order2}/cancel"),
                "ops",
                Some(json!({"reason":"计划调整"})),
            ))
            .await
            .expect("cancel order");
        assert_eq!(cancelled.status(), StatusCode::OK);
        let cancelled = body_json(cancelled).await;
        assert_eq!(cancelled["order"]["status"], "cancelled");
        assert_eq!(cancelled["order"]["cancel_reason"], "计划调整");

        let openapi = router
            .clone()
            .oneshot(call("GET", "/api/openapi.json", "", None))
            .await
            .expect("openapi");
        let openapi = body_json(openapi).await;
        assert!(openapi["paths"]["/api/v1/assets/esd"]["post"].is_object());
        assert!(openapi["paths"]["/api/v1/maintenance/orders/{id}/start"]["post"].is_object());
        assert!(openapi["paths"]["/api/v1/maintenance/orders/{id}/cancel"]["post"].is_object());
    }

    #[tokio::test]
    async fn ai_models_probe_contract_and_status_kind() {
        let store = Store::in_memory(4).expect("store");
        let security =
            Security::with_tokens(&[("view", Role::Viewer), ("ops", Role::Operator)], 10_000);
        let router = build_router_with(store, security, None);
        let anon = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/ai/models")
                    .body(Body::empty())
                    .expect("anon request"),
            )
            .await
            .expect("anon response");
        assert_eq!(anon.status(), StatusCode::UNAUTHORIZED);
        let viewer = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/ai/models")
                    .header(header::AUTHORIZATION, "Bearer view")
                    .body(Body::empty())
                    .expect("viewer request"),
            )
            .await
            .expect("viewer response");
        assert_eq!(viewer.status(), StatusCode::OK);
        let viewer = body_json(viewer).await;
        assert_eq!(viewer["configured"], false);
        assert_eq!(viewer["local"], true);
        assert_eq!(viewer["provider_kind"], "rules");
        assert_eq!(viewer["reachable"], false);
        assert_eq!(viewer["models"].as_array().expect("models").len(), 0);
        let status = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/ai/status")
                    .header(header::AUTHORIZATION, "Bearer view")
                    .body(Body::empty())
                    .expect("status request"),
            )
            .await
            .expect("status response");
        assert_eq!(status.status(), StatusCode::OK);
        let status = body_json(status).await;
        assert_eq!(status["provider"], "local-evidence");
        assert_eq!(status["provider_kind"], "rules");
        assert_eq!(status["local"], true);
        assert_eq!(status["api_key_required"], false);
        assert_eq!(status["local_setup"].as_array().expect("setup").len(), 4);
        let openapi = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/openapi.json")
                    .body(Body::empty())
                    .expect("openapi request"),
            )
            .await
            .expect("openapi response");
        let openapi = body_json(openapi).await;
        assert!(openapi["paths"]["/api/v1/ai/models"]["get"].is_object());
    }
    async fn account_call(
        router: &Router,
        method: &str,
        uri: &str,
        token: Option<&str>,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        let mut builder = Request::builder().method(method).uri(uri);
        if body.is_some() {
            builder = builder.header(header::CONTENT_TYPE, "application/json");
        }
        if method == "POST" {
            builder = builder.header(
                "Idempotency-Key",
                format!("account-test-{}", uri.replace('/', "-")),
            );
        }
        if let Some(token) = token {
            builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
        }
        let request = builder
            .body(match body {
                Some(value) => Body::from(serde_json::to_vec(&value).expect("json")),
                None => Body::empty(),
            })
            .expect("account request");
        let response = router
            .clone()
            .oneshot(request)
            .await
            .expect("account response");
        let status = response.status();
        let payload = if response
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .map(|value| value.contains("json"))
            .unwrap_or(false)
        {
            body_json(response).await
        } else {
            Value::Null
        };
        (status, payload)
    }

    #[tokio::test]
    async fn accounts_register_login_guest_read_and_write_boundary() {
        let security = Security::with_accounts(&[], 10_000, true, true);
        let router = build_router_with(Store::in_memory(8).expect("store"), security, None);

        let (status, probe) = account_call(&router, "GET", "/api/auth-required", None, None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(probe["required"], true);
        assert_eq!(probe["role"], "guest");
        assert_eq!(probe["accounts_enabled"], true);
        assert_eq!(probe["registration_enabled"], true);
        assert_eq!(probe["guest_read"], true);
        assert!(probe["user"].is_null());

        let (status, payload) =
            account_call(&router, "GET", "/api/v1/experiments", None, None).await;
        assert_eq!(status, StatusCode::OK, "guest GET must work: {payload}");
        let (status, _) = account_call(
            &router,
            "POST",
            "/api/v1/experiments",
            None,
            Some(minimal_body("guest-must-not-run")),
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        let (status, _) = account_call(
            &router,
            "POST",
            "/api/v1/ai/explain",
            None,
            Some(json!({"experiment_id": "00000000-0000-0000-0000-000000000000"})),
        )
        .await;
        assert_eq!(
            status,
            StatusCode::UNAUTHORIZED,
            "guest must not call AI explain"
        );

        let (status, invalid) = account_call(
            &router,
            "POST",
            "/api/v1/auth/register",
            None,
            Some(json!({"username": "a b", "email": "not-an-email", "password": "short"})),
        )
        .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(invalid["errors"].as_array().expect("errors").len(), 3);

        let (status, registered) = account_call(
            &router,
            "POST",
            "/api/v1/auth/register",
            None,
            Some(json!({"username": "demo_user", "email": "Demo@Example.com", "password": "password123"})),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "{registered}");
        assert_eq!(registered["user"]["username"], "demo_user");
        assert_eq!(registered["user"]["email"], "demo@example.com");
        assert_eq!(registered["user"]["role"], "operator");
        assert!(!registered.to_string().contains("argon2"));
        assert!(!registered.to_string().contains("password123"));
        let token = registered["token"]
            .as_str()
            .expect("session token")
            .to_owned();
        assert!(token.starts_with("aqs_"));

        let (status, duplicate_username) = account_call(
            &router,
            "POST",
            "/api/v1/auth/register",
            None,
            Some(json!({"username": "DEMO_USER", "email": "other@example.com", "password": "password123"})),
        )
        .await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(duplicate_username["code"], "USERNAME_TAKEN");
        let (status, duplicate_email) = account_call(
            &router,
            "POST",
            "/api/v1/auth/register",
            None,
            Some(json!({"username": "another_user", "email": "DEMO@example.com", "password": "password123"})),
        )
        .await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(duplicate_email["code"], "EMAIL_TAKEN");

        let (status, probe) =
            account_call(&router, "GET", "/api/auth-required", Some(&token), None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(probe["role"], "operator");
        assert_eq!(probe["user"]["username"], "demo_user");
        let (status, me) =
            account_call(&router, "GET", "/api/v1/auth/me", Some(&token), None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(me["role"], "operator");
        assert_eq!(me["user"]["email"], "demo@example.com");
        let (status, created) = account_call(
            &router,
            "POST",
            "/api/v1/experiments",
            Some(&token),
            Some(minimal_body("account-user-run")),
        )
        .await;
        assert_eq!(status, StatusCode::ACCEPTED, "{created}");
        let (status, _) = account_call(
            &router,
            "POST",
            "/api/v1/ai/explain",
            Some(&token),
            Some(json!({"experiment_id": "00000000-0000-0000-0000-000000000000"})),
        )
        .await;
        assert_eq!(
            status,
            StatusCode::NOT_FOUND,
            "signed-in operator may call AI explain"
        );

        let (status, bad_login) = account_call(
            &router,
            "POST",
            "/api/v1/auth/login",
            None,
            Some(json!({"identifier": "demo@example.com", "password": "wrong-password"})),
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(bad_login["code"], "INVALID_CREDENTIALS");
        let (status, logged_in) = account_call(
            &router,
            "POST",
            "/api/v1/auth/login",
            None,
            Some(json!({"identifier": "DEMO_USER", "password": "password123"})),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{logged_in}");
        let second_token = logged_in["token"]
            .as_str()
            .expect("second token")
            .to_owned();
        assert_ne!(second_token, token);
        let (status, logged_out) = account_call(
            &router,
            "POST",
            "/api/v1/auth/logout",
            Some(&second_token),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(logged_out["revoked"], true);
        let (_, probe) = account_call(
            &router,
            "GET",
            "/api/auth-required",
            Some(&second_token),
            None,
        )
        .await;
        assert_eq!(probe["role"], "guest");
        assert!(probe["user"].is_null());
        let (status, _) =
            account_call(&router, "GET", "/api/v1/experiments", Some(&token), None).await;
        assert_eq!(
            status,
            StatusCode::OK,
            "logout must not revoke other sessions"
        );

        let (status, openapi) = account_call(&router, "GET", "/api/openapi.json", None, None).await;
        assert_eq!(status, StatusCode::OK);
        for path in [
            "/api/v1/auth/register",
            "/api/v1/auth/login",
            "/api/v1/auth/me",
            "/api/v1/auth/logout",
        ] {
            assert!(openapi["paths"][path].is_object(), "OpenAPI missing {path}");
        }
        assert_eq!(
            openapi["paths"]["/api/v1/auth/register"]["post"]["security"],
            json!([])
        );
        assert_eq!(
            openapi["paths"]["/api/v1/auth/login"]["post"]["security"],
            json!([])
        );

        let closed = build_router_with(
            Store::in_memory(2).expect("store"),
            Security::with_accounts(&[], 10_000, true, false),
            None,
        );
        let (status, disabled) = account_call(
            &closed,
            "POST",
            "/api/v1/auth/register",
            None,
            Some(json!({"username": "closed_user", "email": "closed@example.com", "password": "password123"})),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(disabled["code"], "REGISTRATION_DISABLED");
    }

    #[tokio::test]
    async fn ml_lab_and_workflow_api_contract_end_to_end() {
        let store = Store::in_memory(4).expect("store");
        let security =
            Security::with_tokens(&[("view", Role::Viewer), ("ops", Role::Operator)], 10_000);
        let router = build_router_with(store, security, None);

        async fn call(
            router: &Router,
            method: &str,
            uri: &str,
            token: Option<&str>,
            body: Option<Value>,
        ) -> (StatusCode, Value) {
            let mut builder = Request::builder().method(method).uri(uri);
            if body.is_some() {
                builder = builder.header(header::CONTENT_TYPE, "application/json");
            }
            if let Some(token) = token {
                builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
            }
            let response = router
                .clone()
                .oneshot(
                    builder
                        .body(match body {
                            Some(value) => Body::from(serde_json::to_vec(&value).expect("json")),
                            None => Body::empty(),
                        })
                        .expect("request"),
                )
                .await
                .expect("response");
            let status = response.status();
            let payload = if response
                .headers()
                .get(header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .map(|v| v.contains("json"))
                .unwrap_or(false)
            {
                body_json(response).await
            } else {
                Value::Null
            };
            (status, payload)
        }

        // Guest/read boundary: anonymous rejected, viewer can read, viewer cannot write.
        let (status, _) = call(&router, "GET", "/api/v1/ml/datasets", None, None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        let (status, _) = call(&router, "GET", "/api/v1/ml/datasets", Some("view"), None).await;
        assert_eq!(status, StatusCode::OK);
        let (status, _) = call(
            &router,
            "POST",
            "/api/v1/ml/datasets",
            Some("view"),
            Some(json!({"name": "denied", "source": "synthetic_plant", "rows": 120, "seed": 1})),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        let (status, _) = call(
            &router,
            "GET",
            "/api/v1/workflows/templates",
            Some("view"),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);

        // Synthetic dataset + invalid request validation.
        let (status, bad) = call(
            &router,
            "POST",
            "/api/v1/ml/datasets",
            Some("ops"),
            Some(json!({"name": "bad", "source": "upload"})),
        )
        .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert!(
            bad["details"].is_string() || bad["details"].is_array() || bad["detail"].is_string(),
            "{bad}"
        );
        let (status, dataset) = call(
            &router,
            "POST",
            "/api/v1/ml/datasets",
            Some("ops"),
            Some(json!({"name": "合成厂测试集", "source": "synthetic_plant", "rows": 600, "seed": 42})),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        let dataset_id = dataset["id"].as_str().expect("dataset id").to_owned();
        assert!(dataset["columns"]
            .as_array()
            .expect("columns")
            .contains(&json!("effluent_nh4")));

        // Public UCI dataset now normalizes dates instead of rejecting the CSV.
        let (status, uci) = call(
            &router,
            "POST",
            "/api/v1/ml/datasets",
            Some("ops"),
            Some(json!({"name": "UCI 公开集", "source": "uci_public"})),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "{uci}");
        assert_eq!(uci["row_count"], 30);

        // Split preview.
        let features: Vec<&str> = vec![
            "flow_m3_h",
            "temperature_c",
            "do_mg_l",
            "kla_d1",
            "mlss_mg_l",
            "srt_d",
            "pac_mg_l",
            "influent_cod",
            "influent_bod",
            "influent_ss",
            "influent_nh4",
            "influent_tn",
            "influent_tp",
        ];
        let (status, split) = call(
            &router,
            "POST",
            &format!("/api/v1/ml/datasets/{dataset_id}/split"),
            Some("ops"),
            Some(json!({"target": "effluent_nh4", "features": features, "split": {"train": 0.7, "val": 0.15, "test": 0.15, "seed": 42, "order": "chronological"}})),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{split}");
        assert_eq!(split["n_total"].as_u64(), Some(600));
        assert_eq!(split["n_train"].as_u64(), Some(420));
        assert_eq!(split["n_val"].as_u64(), Some(90));
        assert_eq!(split["n_test"].as_u64(), Some(90));

        // Ridge training run: queued 202 -> poll succeeded -> report -> predict -> promote.
        let (status, queued) = call(
            &router,
            "POST",
            "/api/v1/ml/runs",
            Some("ops"),
            Some(json!({
                "name": "API ridge baseline",
                "dataset_id": dataset_id,
                "target": "effluent_nh4",
                "features": features,
                "model_kind": "ridge",
                "model_name": "api-nh4",
                "params": {"alpha": 1.0},
                "split": {"train": 0.7, "val": 0.15, "test": 0.15, "seed": 42, "order": "chronological"}
            })),
        )
        .await;
        assert_eq!(status, StatusCode::ACCEPTED, "{queued}");
        let run_id = queued["run"]["id"].as_str().expect("run id").to_owned();
        let mut run = queued["run"].clone();
        for _ in 0..200 {
            let (status, current) = call(
                &router,
                "GET",
                &format!("/api/v1/ml/runs/{run_id}"),
                Some("view"),
                None,
            )
            .await;
            assert_eq!(status, StatusCode::OK);
            run = current;
            if run["status"] == "succeeded" || run["status"] == "failed" {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
        assert_eq!(run["status"], "succeeded", "{run}");
        assert!(
            run["metrics"]["test"]["r2"].as_f64().expect("r2") > 0.3,
            "{run}"
        );
        assert_eq!(run["metrics"]["test"]["n"].as_u64(), Some(90));

        let (status, report) = call(
            &router,
            "GET",
            &format!("/api/v1/ml/runs/{run_id}/report.md"),
            Some("view"),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert!(report.is_null());

        let (status, prediction) = call(
            &router,
            "POST",
            &format!("/api/v1/ml/runs/{run_id}/predict"),
            Some("ops"),
            Some(json!({"rows": [{"flow_m3_h": 900.0, "temperature_c": 20.5, "do_mg_l": 2.1, "kla_d1": 180.0, "mlss_mg_l": 3400.0, "srt_d": 16.0, "pac_mg_l": 32.0, "influent_cod": 430.0, "influent_bod": 175.0, "influent_ss": 208.0, "influent_nh4": 34.0, "influent_tn": 43.0, "influent_tp": 6.2}]})),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{prediction}");
        assert_eq!(
            prediction["predictions"].as_array().expect("preds").len(),
            1
        );

        let (status, promoted) = call(
            &router,
            "POST",
            &format!("/api/v1/ml/runs/{run_id}/promote"),
            Some("ops"),
            Some(json!({})),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{promoted}");
        assert_eq!(promoted["stage"], "champion");
        let (status, promoted_again) = call(
            &router,
            "POST",
            &format!("/api/v1/ml/runs/{run_id}/promote"),
            Some("ops"),
            Some(json!({})),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(promoted_again["stage"], "champion");

        let (status, _) = call(
            &router,
            "GET",
            "/api/v1/ml/runs/mlrun-does-not-exist",
            Some("view"),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);

        // Workflow templates + CRUD + validation + background run.
        let (status, templates) = call(
            &router,
            "GET",
            "/api/v1/workflows/templates",
            Some("view"),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let templates = templates["templates"]
            .as_array()
            .expect("templates")
            .clone();
        assert_eq!(templates.len(), 3);
        let ridge_template = templates
            .iter()
            .find(|t| t["id"] == "ridge_baseline")
            .expect("ridge template");
        let (status, created) = call(
            &router,
            "POST",
            "/api/v1/workflows",
            Some("ops"),
            Some(json!({"name": "API 流程", "description": "ridge pipeline", "definition": ridge_template["definition"]})),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "{created}");
        let workflow_id = created["id"].as_str().expect("workflow id").to_owned();

        let (status, invalid) = call(
            &router,
            "POST",
            "/api/v1/workflows",
            Some("ops"),
            Some(json!({"name": "坏流程", "definition": {"nodes": [{"id": "a", "type": "not.a.type"}], "edges": []}})),
        )
        .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{invalid}");

        let (status, updated) = call(
            &router,
            "PUT",
            &format!("/api/v1/workflows/{workflow_id}"),
            Some("ops"),
            Some(json!({"name": "API 流程 v2", "description": "ridge pipeline", "definition": ridge_template["definition"]})),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{updated}");
        assert_eq!(updated["name"], "API 流程 v2");

        let (status, workflow_run) = call(
            &router,
            "POST",
            &format!("/api/v1/workflows/{workflow_id}/run"),
            Some("ops"),
            Some(json!({"dataset_id": dataset_id})),
        )
        .await;
        assert_eq!(status, StatusCode::ACCEPTED, "{workflow_run}");
        let workflow_run_id = workflow_run["run"]["id"]
            .as_str()
            .expect("workflow run id")
            .to_owned();
        let mut current = workflow_run["run"].clone();
        for _ in 0..300 {
            let (status, fetched) = call(
                &router,
                "GET",
                &format!("/api/v1/workflow-runs/{workflow_run_id}"),
                Some("view"),
                None,
            )
            .await;
            assert_eq!(status, StatusCode::OK);
            current = fetched;
            if current["status"] == "succeeded" || current["status"] == "failed" {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
        assert_eq!(current["status"], "succeeded", "{current}");
        let nodes = current["nodes"].as_array().expect("nodes");
        assert_eq!(nodes.len(), 5);
        assert!(nodes.iter().all(|n| n["status"] == "succeeded"));
        // Non-effluent features only (no leakage from sibling effluent outputs).
        let load_node = nodes
            .iter()
            .find(|n| n["type"] == "data.load")
            .expect("load node");
        let workflow_features = load_node["output"]["features"]
            .as_array()
            .expect("features");
        assert_eq!(workflow_features.len(), 13);
        assert!(workflow_features
            .iter()
            .all(|f| !f.as_str().unwrap_or("").starts_with("effluent_")));
        let (status, _) = call(
            &router,
            "DELETE",
            &format!("/api/v1/workflows/{workflow_id}"),
            Some("ops"),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let (status, _) = call(
            &router,
            "GET",
            &format!("/api/v1/workflows/{workflow_id}"),
            Some("view"),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);

        let (status, openapi) = call(&router, "GET", "/api/openapi.json", None, None).await;
        assert_eq!(status, StatusCode::OK);
        for path in [
            "/api/v1/ml/device",
            "/api/v1/ml/datasets/{id}",
            "/api/v1/ml/datasets/{id}/csv",
            "/api/v1/ml/datasets/{id}/split",
            "/api/v1/ml/runs",
            "/api/v1/ml/runs/{id}",
            "/api/v1/ml/runs/{id}/report.md",
            "/api/v1/ml/runs/{id}/predict",
            "/api/v1/ml/runs/{id}/promote",
            "/api/v1/workflows/templates",
            "/api/v1/workflows",
            "/api/v1/workflows/{id}",
            "/api/v1/workflows/{id}/run",
            "/api/v1/workflow-runs",
            "/api/v1/workflow-runs/{id}",
        ] {
            assert!(
                openapi["paths"][path].is_object(),
                "missing OpenAPI path {path}"
            );
        }
    }

    #[tokio::test]
    async fn ml_device_probe_and_gpu_fallback_contract() {
        use axum::body::Body;
        use http_body_util::BodyExt;
        use tower::ServiceExt;
        let store = Store::in_memory(4).expect("store");
        let security =
            Security::with_tokens(&[("view", Role::Viewer), ("ops", Role::Operator)], 10_000);
        let router = build_router_with(store, security, None);

        async fn call(
            router: &Router,
            method: &str,
            uri: &str,
            token: Option<&str>,
            body: Option<Value>,
        ) -> (StatusCode, Value) {
            let mut builder = Request::builder().method(method).uri(uri);
            if body.is_some() {
                builder = builder.header(header::CONTENT_TYPE, "application/json");
            }
            if let Some(token) = token {
                builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
            }
            let response = router
                .clone()
                .oneshot(
                    builder
                        .body(match body {
                            Some(value) => Body::from(serde_json::to_vec(&value).expect("json")),
                            None => Body::empty(),
                        })
                        .expect("request"),
                )
                .await
                .expect("response");
            let status = response.status();
            let content_type = response
                .headers()
                .get(header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("")
                .to_owned();
            let bytes = response
                .into_body()
                .collect()
                .await
                .expect("body")
                .to_bytes();
            let payload = if content_type.contains("json") {
                serde_json::from_slice(&bytes).expect("json response")
            } else {
                json!({"text": String::from_utf8_lossy(&bytes)})
            };
            (status, payload)
        }

        let (status, _) = call(&router, "GET", "/api/v1/ml/device", None, None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        let (status, info) = call(&router, "GET", "/api/v1/ml/device", Some("view"), None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(info["schema"], "aquapilot.ml_device.v1");
        assert!(info["cpu_cores"].as_u64().expect("cpu cores") >= 1);
        assert_eq!(
            info["requested_options"].as_array().expect("options").len(),
            4
        );
        assert!(info["models"]["mlp"].is_object());
        assert_eq!(info["models"]["ridge"]["device"], "cpu");
        let gpu_available = info["gpu_available"].as_bool().expect("gpu_available");
        let auto_backend = info["auto_backend"]
            .as_str()
            .expect("auto_backend")
            .to_owned();
        if !gpu_available {
            assert_eq!(info["degraded"], true);
            assert_eq!(auto_backend, "cpu");
            assert!(!info["reason"].as_str().unwrap_or("").is_empty());
            assert!(info["message"].as_str().unwrap().contains("GPU 不可用"));
        }

        let (status, dataset) = call(
            &router,
            "POST",
            "/api/v1/ml/datasets",
            Some("ops"),
            Some(json!({"name": "设备探测数据集", "source": "synthetic_plant", "rows": 240, "seed": 5})),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "{dataset}");
        let dataset_id = dataset["id"].as_str().expect("dataset id").to_owned();
        let features: Vec<&str> = vec![
            "flow_m3_h",
            "temperature_c",
            "do_mg_l",
            "kla_d1",
            "mlss_mg_l",
            "srt_d",
            "pac_mg_l",
            "influent_cod",
            "influent_bod",
            "influent_ss",
            "influent_nh4",
            "influent_tn",
            "influent_tp",
        ];
        let split =
            json!({"train": 0.7, "val": 0.15, "test": 0.15, "seed": 42, "order": "chronological"});

        // Invalid device value is rejected at validation.
        let (status, invalid) = call(
            &router,
            "POST",
            "/api/v1/ml/runs",
            Some("ops"),
            Some(json!({
                "name": "bad-device", "dataset_id": dataset_id, "target": "effluent_nh4",
                "features": features, "model_kind": "mlp", "model_name": "dev-test",
                "params": {"hidden_layers": [8], "epochs": 8, "device": "tpu"}, "split": split
            })),
        )
        .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{invalid}");

        // Requesting CUDA on a CPU-only host must transparently degrade and say why.
        let (status, queued) = call(
            &router,
            "POST",
            "/api/v1/ml/runs",
            Some("ops"),
            Some(json!({
                "name": "cuda-fallback", "dataset_id": dataset_id, "target": "effluent_nh4",
                "features": features, "model_kind": "mlp", "model_name": "dev-test",
                "params": {"hidden_layers": [8], "epochs": 6, "device": "cuda"}, "split": split
            })),
        )
        .await;
        assert_eq!(status, StatusCode::ACCEPTED, "{queued}");
        let run_id = queued["run"]["id"].as_str().expect("run id").to_owned();
        let mut run = queued["run"].clone();
        for _ in 0..200 {
            let (status, current) = call(
                &router,
                "GET",
                &format!("/api/v1/ml/runs/{run_id}"),
                Some("view"),
                None,
            )
            .await;
            assert_eq!(status, StatusCode::OK);
            run = current;
            if run["status"] == "succeeded" || run["status"] == "failed" {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(80)).await;
        }
        assert_eq!(run["status"], "succeeded", "{run}");
        let device = &run["metrics"]["device"];
        assert_eq!(device["requested"], "cuda");
        assert_eq!(run["device"]["backend_used"], device["backend_used"]);
        if !gpu_available || auto_backend != "cuda" {
            assert_eq!(device["backend_used"], "cpu");
            assert_eq!(device["degraded"], true);
            assert!(
                device["reason"]
                    .as_str()
                    .expect("fallback reason")
                    .contains("CUDA")
                    || !gpu_available
            );
            assert!(device["message"]
                .as_str()
                .expect("fallback message")
                .contains("降级"));
        } else {
            assert_eq!(device["backend_used"], "cuda");
            assert_eq!(device["degraded"], false);
        }
        let (status, report) = call(
            &router,
            "GET",
            &format!("/api/v1/ml/runs/{run_id}/report.md"),
            Some("view"),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let report_text = report["text"].as_str().expect("markdown text");
        assert!(
            report_text.contains("训练设备：请求 cuda → 实际"),
            "{report_text}"
        );

        // Explicit CPU request is never marked as degraded.
        let (status, queued) = call(
            &router,
            "POST",
            "/api/v1/ml/runs",
            Some("ops"),
            Some(json!({
                "name": "cpu-explicit", "dataset_id": dataset_id, "target": "effluent_nh4",
                "features": features, "model_kind": "mlp", "model_name": "dev-cpu",
                "params": {"hidden_layers": [8], "epochs": 6, "device": "cpu"}, "split": split
            })),
        )
        .await;
        assert_eq!(status, StatusCode::ACCEPTED, "{queued}");
        let run_id = queued["run"]["id"].as_str().expect("run id").to_owned();
        let mut run = queued["run"].clone();
        for _ in 0..200 {
            let (status, current) = call(
                &router,
                "GET",
                &format!("/api/v1/ml/runs/{run_id}"),
                Some("view"),
                None,
            )
            .await;
            assert_eq!(status, StatusCode::OK);
            run = current;
            if run["status"] == "succeeded" || run["status"] == "failed" {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(80)).await;
        }
        assert_eq!(run["status"], "succeeded", "{run}");
        assert_eq!(run["metrics"]["device"]["requested"], "cpu");
        assert_eq!(run["metrics"]["device"]["backend_used"], "cpu");
        assert_eq!(run["metrics"]["device"]["degraded"], false);
    }
}
