//! SQLite-backed experiment queue.
//!
//! The service keeps the queue in a single SQLite file: experiments are
//! addressable resources, and a process restart requeues work that was
//! interrupted while running. Idempotency is stored as hashes of the key and
//! request body; raw idempotency tokens are never persisted.

use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::ApiError;

#[cfg(target_os = "linux")]
fn rename_noreplace(from: &Path, to: &Path) -> std::io::Result<()> {
    use rustix::fs::{renameat_with, RenameFlags, CWD};
    use rustix::io::Errno;

    match renameat_with(CWD, from, CWD, to, RenameFlags::NOREPLACE) {
        Ok(()) => Ok(()),
        Err(Errno::NOSYS | Errno::INVAL | Errno::OPNOTSUPP) => {
            // Some filesystems do not implement RENAME_NOREPLACE. Keep the
            // conservative pre-check fallback; callers still get a clear error
            // if the destination exists at the time of the check.
            if to.exists() {
                return Err(std::io::Error::from(std::io::ErrorKind::AlreadyExists));
            }
            std::fs::rename(from, to)
        }
        Err(error) => Err(error.into()),
    }
}

#[cfg(not(target_os = "linux"))]
fn rename_noreplace(from: &Path, to: &Path) -> std::io::Result<()> {
    if to.exists() {
        return Err(std::io::Error::from(std::io::ErrorKind::AlreadyExists));
    }
    std::fs::rename(from, to)
}

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("experiment queue is full")]
    QueueFull,
    #[error("idempotency key was reused with a different request")]
    IdempotencyConflict,
    #[error("backup destination already exists")]
    BackupExists,
    #[error("backup path is not valid UTF-8")]
    InvalidBackupPath,
    #[error("backup failed SQLite integrity check: {0}")]
    BackupIntegrityFailed(String),
    #[error("stored data is corrupt: {0}")]
    Corrupt(String),
    #[error("another decision cycle is already running")]
    DecisionCycleBusy,
    #[error("spare part {0} does not exist")]
    SparePartNotFound(String),
    #[error(
        "spare part {part_id} has insufficient stock: requested {requested}, available {available}"
    )]
    SparePartInsufficient {
        part_id: String,
        requested: f64,
        available: f64,
    },
    #[error("username is already registered")]
    UsernameTaken,
    #[error("email is already registered")]
    EmailTaken,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExperimentRecord {
    pub id: String,
    pub name: String,
    pub model: String,
    pub status: String,
    pub progress: f64,
    pub cancel_requested: bool,
    pub created_at: i64,
    pub updated_at: i64,
    pub request_json: String,
    pub error: Option<String>,
    pub result_json: Option<String>,
    pub samples_json: Option<String>,
    #[serde(skip)]
    pub idempotency_key_hash: Option<String>,
    #[serde(skip)]
    pub request_hash: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StudyRecord {
    pub id: String,
    pub name: String,
    pub spec_json: String,
    pub child_ids_json: String,
    pub created_at: i64,
    pub updated_at: i64,
    #[serde(skip)]
    pub idempotency_key_hash: Option<String>,
    #[serde(skip)]
    pub request_hash: Option<String>,
}

#[derive(Debug, Clone)]
pub struct StudyChildSpec {
    pub id: String,
    pub name: String,
    pub model: String,
    pub request_json: String,
}

#[derive(Debug)]
pub struct StudyOutcome {
    pub record: StudyRecord,
    pub children: Vec<ExperimentRecord>,
    pub created: bool,
}

#[derive(Debug, Clone)]
pub struct UserRecord {
    pub id: String,
    pub username: String,
    pub email: String,
    pub password_hash: String,
    pub role: String,
    pub email_verified: bool,
    pub created_at: i64,
    pub last_login_at: Option<i64>,
}

#[derive(Debug)]
pub struct CreateOutcome {
    pub record: ExperimentRecord,
    /// `true` when this request created a new resource, `false` for a replay.
    pub created: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecisionCycleRecord {
    pub id: String,
    pub name: String,
    pub mode: String,
    pub status: String,
    pub provider: String,
    pub model: String,
    pub degraded: bool,
    pub cycles_requested: i64,
    pub cycles_completed: i64,
    pub request_json: String,
    pub summary_json: Option<String>,
    pub error: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecisionStepRecord {
    pub id: i64,
    pub cycle_id: String,
    pub cycle_index: i64,
    pub stage: String,
    pub status: String,
    pub action_json: Option<String>,
    pub evidence_json: Option<String>,
    pub reason: Option<String>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatasetRecord {
    pub id: String,
    pub name: String,
    pub created_at: i64,
    pub row_count: i64,
    pub schema_json: String,
    pub qc_json: String,
    #[serde(skip_serializing)]
    pub csv_text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MlDatasetRecord {
    pub id: String,
    pub name: String,
    pub source: String,
    pub sha256: String,
    pub row_count: i64,
    pub columns_json: String,
    pub summary_json: String,
    #[serde(skip_serializing)]
    pub csv_text: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MlRunRecord {
    pub id: String,
    pub name: String,
    pub dataset_id: String,
    pub model_name: String,
    pub model_kind: String,
    pub status: String,
    pub target: String,
    pub features_json: String,
    pub split_json: String,
    pub params_json: String,
    pub metrics_json: Option<String>,
    pub curve_json: Option<String>,
    pub predictions_json: Option<String>,
    pub importance_json: Option<String>,
    pub artifact_json: Option<String>,
    pub report_md: Option<String>,
    pub error: Option<String>,
    pub stage: String,
    pub created_at: i64,
    pub started_at: Option<i64>,
    pub finished_at: Option<i64>,
    pub actor: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkflowRecord {
    pub id: String,
    pub name: String,
    pub description: String,
    pub definition_json: String,
    pub version: i64,
    pub created_at: i64,
    pub updated_at: i64,
    pub actor: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkflowRunRecord {
    pub id: String,
    pub workflow_id: String,
    pub workflow_name: String,
    pub status: String,
    pub definition_json: String,
    pub params_json: String,
    pub node_results_json: String,
    pub result_json: Option<String>,
    pub error: Option<String>,
    pub created_at: i64,
    pub started_at: Option<i64>,
    pub finished_at: Option<i64>,
    pub actor: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalibrationJobRecord {
    pub id: String,
    pub name: String,
    pub status: String,
    pub dataset_id: String,
    pub request_json: String,
    pub result_json: Option<String>,
    pub error: Option<String>,
    pub cancel_requested: bool,
    pub created_at: i64,
    pub updated_at: i64,
    pub started_at: Option<i64>,
    pub finished_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EstimationRunRecord {
    pub id: String,
    pub name: String,
    pub scenario: String,
    pub status: String,
    pub request_json: String,
    pub summary_json: String,
    pub result_json: Option<String>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KnowledgeEntryRecord {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub summary: String,
    pub evidence_json: String,
    pub tags_json: String,
    pub source_id: Option<String>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutoLabRunRecord {
    pub id: String,
    pub name: String,
    pub status: String,
    pub request_json: String,
    pub result_json: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StrategyCandidateRecord {
    pub id: String,
    pub name: String,
    pub status: String,
    pub change_json: String,
    pub benchmark_json: String,
    pub regression_json: String,
    pub source_run_id: Option<String>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FieldStateRecord {
    pub emergency_stop: bool,
    pub policy: String,
    pub actor: String,
    pub reason: String,
    pub updated_at: i64,
}

impl Default for FieldStateRecord {
    fn default() -> Self {
        Self {
            emergency_stop: false,
            policy: "simulation".to_owned(),
            actor: String::new(),
            reason: String::new(),
            updated_at: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FieldConfirmationRecord {
    pub id: String,
    pub decision_cycle_id: String,
    pub cycle_no: i64,
    pub status: String,
    pub created_by: String,
    pub reason: String,
    pub commands_json: String,
    pub result_json: Option<String>,
    pub decided_by: Option<String>,
    pub decided_at: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FieldHeartbeatRecord {
    pub armed: bool,
    pub decision_cycle_id: String,
    pub last_beat_at: i64,
    pub timeout_seconds: i64,
    pub updated_at: i64,
}

impl Default for FieldHeartbeatRecord {
    fn default() -> Self {
        Self {
            armed: false,
            decision_cycle_id: String::new(),
            last_beat_at: 0,
            timeout_seconds: 600,
            updated_at: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetRecord {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub point_id: String,
    pub control: String,
    pub status: String,
    pub health_pct: f64,
    pub runtime_hours: f64,
    pub fault_code: Option<String>,
    pub fault_latched: bool,
    pub maintenance_due_hours: f64,
    pub last_service_runtime_hours: f64,
    pub critical: bool,
    #[serde(default)]
    pub backup_for: String,
    #[serde(default)]
    pub failover_active: bool,
    #[serde(default = "default_design_life_hours")]
    pub design_life_hours: f64,
    #[serde(default = "default_calendar_due_days")]
    pub calendar_due_days: f64,
    #[serde(default)]
    pub last_service_at: i64,
    #[serde(default)]
    pub pre_esd_status: String,
    #[serde(default)]
    pub pre_esd_failover_active: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

fn default_design_life_hours() -> f64 {
    40_000.0
}

fn default_calendar_due_days() -> f64 {
    90.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MaintenanceOrderRecord {
    pub id: String,
    pub asset_id: String,
    pub title: String,
    pub status: String,
    pub trigger_kind: String,
    pub due_runtime_hours: Option<f64>,
    pub notes: String,
    pub created_by: String,
    pub completed_by: Option<String>,
    #[serde(default = "default_order_priority")]
    pub priority: String,
    #[serde(default)]
    pub assignee: String,
    #[serde(default = "default_order_planned_hours")]
    pub planned_hours: f64,
    #[serde(default)]
    pub started_at: Option<i64>,
    #[serde(default)]
    pub completed_at: Option<i64>,
    #[serde(default)]
    pub cancelled_at: Option<i64>,
    #[serde(default)]
    pub cancel_reason: String,
    pub created_at: i64,
    pub updated_at: i64,
}

fn default_order_priority() -> String {
    "normal".to_owned()
}

fn default_order_planned_hours() -> f64 {
    24.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetEventRecord {
    pub id: i64,
    pub asset_id: String,
    pub at: i64,
    pub kind: String,
    pub from_status: Option<String>,
    pub to_status: Option<String>,
    pub detail: String,
    pub actor: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlockingAssetRecord {
    pub id: String,
    pub name: String,
    pub status: String,
    pub point_id: String,
    pub fault_code: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SparePartRecord {
    pub id: String,
    pub name: String,
    pub sku: String,
    pub unit: String,
    pub on_hand: f64,
    pub min_quantity: f64,
    pub location: String,
    pub asset_id: String,
    pub created_at: i64,
    pub updated_at: i64,
}

pub type SpareConsumption = Vec<(SparePartRecord, SpareMovementRecord)>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpareMovementRecord {
    pub id: i64,
    pub part_id: String,
    pub at: i64,
    pub delta: f64,
    pub balance_after: f64,
    pub reason: String,
    pub order_id: Option<String>,
    pub actor: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditRecord {
    pub seq: i64,
    pub created_at: i64,
    pub action: String,
    pub actor: String,
    pub target: String,
    pub previous_value: Option<f64>,
    pub new_value: Option<f64>,
    pub reason: String,
    pub previous_hash: String,
    pub hash: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CancelOutcome {
    Cancelled,
    CancelRequested,
    NotFound,
    Terminal,
}

/// SQLite durability mode for the connection. Defaults to NORMAL (WAL-friendly
/// and fast); `full` / `extra` trade write latency for stronger power-loss
/// durability (useful for audit/field-write deployments).
fn sqlite_synchronous_pragma_value(raw: Option<&str>) -> &'static str {
    match raw.map(|value| value.trim().to_ascii_lowercase()) {
        Some(value) if value == "full" => "FULL",
        Some(value) if value == "extra" => "EXTRA",
        _ => "NORMAL",
    }
}

fn sqlite_synchronous_pragma() -> &'static str {
    sqlite_synchronous_pragma_value(
        std::env::var("AQUAPILOT_SQLITE_SYNCHRONOUS")
            .ok()
            .as_deref(),
    )
}

/// Normalized durability mode (`normal`, `full`, `extra`) for any raw setting.
pub fn normalized_sqlite_synchronous(raw: Option<&str>) -> &'static str {
    match sqlite_synchronous_pragma_value(raw) {
        "FULL" => "full",
        "EXTRA" => "extra",
        _ => "normal",
    }
}

/// Normalized durability mode for diagnostics/health (`normal`, `full`, `extra`).
pub fn configured_sqlite_synchronous() -> &'static str {
    normalized_sqlite_synchronous(
        std::env::var("AQUAPILOT_SQLITE_SYNCHRONOUS")
            .ok()
            .as_deref(),
    )
}

const SQLITE_BUSY_TIMEOUT: Duration = Duration::from_secs(5);

/// Run SQLite's built-in integrity check against an existing database file.
/// Opens read-only so diagnostics/backup verification never mutate the file.
pub fn verify_sqlite_integrity(path: &Path) -> Result<(), StoreError> {
    let conn = Connection::open_with_flags(
        path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    let mut stmt = conn.prepare("PRAGMA integrity_check;")?;
    let messages = stmt
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    if messages.len() == 1 && messages[0].eq_ignore_ascii_case("ok") {
        Ok(())
    } else {
        Err(StoreError::BackupIntegrityFailed(if messages.is_empty() {
            "integrity_check returned no rows".to_owned()
        } else {
            messages.join("; ")
        }))
    }
}

#[derive(Clone)]
pub struct Store {
    conn: Arc<Mutex<Connection>>,
    capacity: usize,
}

impl Store {
    /// Recover the SQLite connection even if a previous holder panicked. The
    /// panic unwinds the transaction and drops the guard, so the connection
    /// remains usable; dying on a poisoned mutex would take the whole queue
    /// down for one bad experiment.
    fn locked(&self) -> MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(|poisoned| {
            tracing::error!("store mutex was poisoned; recovering SQLite connection");
            poisoned.into_inner()
        })
    }

    pub fn open(path: impl AsRef<Path>, capacity: usize) -> Result<Self, StoreError> {
        if capacity == 0 {
            return Err(StoreError::QueueFull);
        }
        let conn = Connection::open(path)?;
        Self::from_connection(conn, capacity)
    }

    /// Open an existing database without applying migrations or creating any
    /// schema. Used by the backup command so a backup never mutates its source.
    pub fn open_read_only(path: impl AsRef<Path>) -> Result<Self, StoreError> {
        let conn = Connection::open_with_flags(
            path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        conn.busy_timeout(SQLITE_BUSY_TIMEOUT)?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
            capacity: 1,
        })
    }

    pub fn in_memory(capacity: usize) -> Result<Self, StoreError> {
        if capacity == 0 {
            return Err(StoreError::QueueFull);
        }
        let conn = Connection::open_in_memory()?;
        Self::from_connection(conn, capacity)
    }

    fn from_connection(conn: Connection, capacity: usize) -> Result<Self, StoreError> {
        conn.busy_timeout(SQLITE_BUSY_TIMEOUT)?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             CREATE TABLE IF NOT EXISTS experiments (
                 id TEXT PRIMARY KEY,
                 name TEXT NOT NULL,
                 model TEXT NOT NULL,
                 status TEXT NOT NULL,
                 progress REAL NOT NULL DEFAULT 0,
                 cancel_requested INTEGER NOT NULL DEFAULT 0,
                 created_at INTEGER NOT NULL,
                 updated_at INTEGER NOT NULL,
                 started_at INTEGER,
                 finished_at INTEGER,
                 error TEXT,
                 result_json TEXT,
                 samples_json TEXT,
                 request_json TEXT NOT NULL,
                 idempotency_key_hash TEXT,
                 request_hash TEXT
             );
             CREATE UNIQUE INDEX IF NOT EXISTS idx_experiments_idempotency
                 ON experiments(idempotency_key_hash)
                 WHERE idempotency_key_hash IS NOT NULL;
             CREATE INDEX IF NOT EXISTS idx_experiments_status
                 ON experiments(status, created_at);
             CREATE TABLE IF NOT EXISTS studies (
                 id TEXT PRIMARY KEY,
                 name TEXT NOT NULL,
                 spec_json TEXT NOT NULL,
                 child_ids_json TEXT NOT NULL,
                 created_at INTEGER NOT NULL,
                 updated_at INTEGER NOT NULL,
                 idempotency_key_hash TEXT,
                 request_hash TEXT
             );
             CREATE UNIQUE INDEX IF NOT EXISTS idx_studies_idempotency
                 ON studies(idempotency_key_hash)
                 WHERE idempotency_key_hash IS NOT NULL;
             CREATE TABLE IF NOT EXISTS audit_log (
                 seq INTEGER PRIMARY KEY,
                 created_at INTEGER NOT NULL,
                 action TEXT NOT NULL,
                 actor TEXT NOT NULL,
                 target TEXT NOT NULL,
                 previous_value REAL,
                 new_value REAL,
                 reason TEXT NOT NULL,
                 previous_hash TEXT NOT NULL,
                 hash TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS decision_cycles (
                 id TEXT PRIMARY KEY,
                 name TEXT NOT NULL,
                 mode TEXT NOT NULL,
                 status TEXT NOT NULL,
                 provider TEXT NOT NULL,
                 model TEXT NOT NULL,
                 degraded INTEGER NOT NULL DEFAULT 0,
                 cycles_requested INTEGER NOT NULL,
                 cycles_completed INTEGER NOT NULL DEFAULT 0,
                 request_json TEXT NOT NULL,
                 summary_json TEXT,
                 error TEXT,
                 created_at INTEGER NOT NULL,
                 updated_at INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_decision_cycles_created
                 ON decision_cycles(created_at DESC);
             CREATE TABLE IF NOT EXISTS decision_steps (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 cycle_id TEXT NOT NULL,
                 cycle_index INTEGER NOT NULL,
                 stage TEXT NOT NULL,
                 status TEXT NOT NULL,
                 action_json TEXT,
                 evidence_json TEXT,
                 reason TEXT,
                 created_at INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_decision_steps_cycle
                 ON decision_steps(cycle_id, id);
             CREATE TABLE IF NOT EXISTS datasets (
                 id TEXT PRIMARY KEY,
                 name TEXT NOT NULL,
                 created_at INTEGER NOT NULL,
                 row_count INTEGER NOT NULL,
                 schema_json TEXT NOT NULL,
                 qc_json TEXT NOT NULL,
                 csv_text TEXT NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_datasets_created
                 ON datasets(created_at DESC);
             CREATE TABLE IF NOT EXISTS ml_datasets (
                 id TEXT PRIMARY KEY,
                 name TEXT NOT NULL,
                 source TEXT NOT NULL,
                 sha256 TEXT NOT NULL,
                 row_count INTEGER NOT NULL,
                 columns_json TEXT NOT NULL,
                 summary_json TEXT NOT NULL,
                 csv_text TEXT NOT NULL,
                 created_at INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_ml_datasets_created
                 ON ml_datasets(created_at DESC, id DESC);
             CREATE TABLE IF NOT EXISTS ml_runs (
                 id TEXT PRIMARY KEY,
                 name TEXT NOT NULL,
                 dataset_id TEXT NOT NULL,
                 model_name TEXT NOT NULL,
                 model_kind TEXT NOT NULL,
                 status TEXT NOT NULL,
                 target TEXT NOT NULL,
                 features_json TEXT NOT NULL,
                 split_json TEXT NOT NULL,
                 params_json TEXT NOT NULL,
                 metrics_json TEXT,
                 curve_json TEXT,
                 predictions_json TEXT,
                 importance_json TEXT,
                 artifact_json TEXT,
                 report_md TEXT,
                 error TEXT,
                 stage TEXT NOT NULL DEFAULT 'candidate',
                 created_at INTEGER NOT NULL,
                 started_at INTEGER,
                 finished_at INTEGER,
                 actor TEXT NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_ml_runs_created
                 ON ml_runs(created_at DESC, id DESC);
             CREATE INDEX IF NOT EXISTS idx_ml_runs_model_name
                 ON ml_runs(model_name, stage);
             CREATE TABLE IF NOT EXISTS workflows (
                 id TEXT PRIMARY KEY,
                 name TEXT NOT NULL,
                 description TEXT NOT NULL DEFAULT '',
                 definition_json TEXT NOT NULL,
                 version INTEGER NOT NULL DEFAULT 1,
                 created_at INTEGER NOT NULL,
                 updated_at INTEGER NOT NULL,
                 actor TEXT NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_workflows_updated
                 ON workflows(updated_at DESC, id DESC);
             CREATE TABLE IF NOT EXISTS workflow_runs (
                 id TEXT PRIMARY KEY,
                 workflow_id TEXT NOT NULL,
                 workflow_name TEXT NOT NULL,
                 status TEXT NOT NULL,
                 definition_json TEXT NOT NULL,
                 params_json TEXT NOT NULL,
                 node_results_json TEXT NOT NULL,
                 result_json TEXT,
                 error TEXT,
                 created_at INTEGER NOT NULL,
                 started_at INTEGER,
                 finished_at INTEGER,
                 actor TEXT NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_workflow_runs_created
                 ON workflow_runs(created_at DESC, id DESC);
             CREATE TABLE IF NOT EXISTS calibration_jobs (
                 id TEXT PRIMARY KEY,
                 name TEXT NOT NULL,
                 status TEXT NOT NULL,
                 dataset_id TEXT NOT NULL,
                 request_json TEXT NOT NULL,
                 result_json TEXT,
                 error TEXT,
                 cancel_requested INTEGER NOT NULL DEFAULT 0,
                 created_at INTEGER NOT NULL,
                 updated_at INTEGER NOT NULL,
                 started_at INTEGER,
                 finished_at INTEGER
             );
             CREATE INDEX IF NOT EXISTS idx_calibration_jobs_created
                 ON calibration_jobs(created_at DESC);
             CREATE TABLE IF NOT EXISTS estimation_runs (
                 id TEXT PRIMARY KEY,
                 name TEXT NOT NULL,
                 scenario TEXT NOT NULL,
                 status TEXT NOT NULL,
                 request_json TEXT NOT NULL,
                 summary_json TEXT NOT NULL,
                 result_json TEXT,
                 created_at INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_estimation_runs_created
                 ON estimation_runs(created_at DESC);
             CREATE TABLE IF NOT EXISTS knowledge_entries (
                 id TEXT PRIMARY KEY,
                 kind TEXT NOT NULL,
                 title TEXT NOT NULL,
                 summary TEXT NOT NULL,
                 evidence_json TEXT NOT NULL,
                 tags_json TEXT NOT NULL,
                 source_id TEXT,
                 created_at INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_knowledge_entries_created
                 ON knowledge_entries(created_at DESC, id DESC);
             CREATE INDEX IF NOT EXISTS idx_knowledge_entries_kind
                 ON knowledge_entries(kind, created_at DESC);
             CREATE TABLE IF NOT EXISTS autolab_runs (
                 id TEXT PRIMARY KEY,
                 name TEXT NOT NULL,
                 status TEXT NOT NULL,
                 request_json TEXT NOT NULL,
                 result_json TEXT,
                 created_at INTEGER NOT NULL,
                 updated_at INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_autolab_runs_created
                 ON autolab_runs(created_at DESC, id DESC);
             CREATE TABLE IF NOT EXISTS strategy_candidates (
                 id TEXT PRIMARY KEY,
                 name TEXT NOT NULL,
                 status TEXT NOT NULL,
                 change_json TEXT NOT NULL,
                 benchmark_json TEXT NOT NULL,
                 regression_json TEXT NOT NULL,
                 source_run_id TEXT,
                 created_at INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_strategy_candidates_created
                 ON strategy_candidates(created_at DESC, id DESC);
             CREATE INDEX IF NOT EXISTS idx_strategy_candidates_status
                 ON strategy_candidates(status, created_at DESC);
             CREATE TABLE IF NOT EXISTS field_state (
                 id INTEGER PRIMARY KEY CHECK (id = 1),
                 emergency_stop INTEGER NOT NULL DEFAULT 0,
                 policy TEXT NOT NULL DEFAULT 'simulation',
                 actor TEXT NOT NULL DEFAULT '',
                 reason TEXT NOT NULL DEFAULT '',
                 updated_at INTEGER NOT NULL DEFAULT 0
             );
             INSERT OR IGNORE INTO field_state (id, emergency_stop, policy, actor, reason, updated_at)
                 VALUES (1, 0, 'simulation', '', '', 0);
             CREATE TABLE IF NOT EXISTS field_confirmations (
                 id TEXT PRIMARY KEY,
                 decision_cycle_id TEXT NOT NULL,
                 cycle_no INTEGER NOT NULL,
                 status TEXT NOT NULL,
                 created_by TEXT NOT NULL,
                 reason TEXT NOT NULL,
                 commands_json TEXT NOT NULL,
                 result_json TEXT,
                 decided_by TEXT,
                 decided_at INTEGER,
                 created_at INTEGER NOT NULL,
                 updated_at INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_field_confirmations_status
                 ON field_confirmations(status, created_at DESC, id DESC);
             CREATE TABLE IF NOT EXISTS field_heartbeat (
                 id INTEGER PRIMARY KEY CHECK (id = 1),
                 armed INTEGER NOT NULL DEFAULT 0,
                 decision_cycle_id TEXT NOT NULL DEFAULT '',
                 last_beat_at INTEGER NOT NULL DEFAULT 0,
                 timeout_seconds INTEGER NOT NULL DEFAULT 600,
                 updated_at INTEGER NOT NULL DEFAULT 0
             );
             INSERT OR IGNORE INTO field_heartbeat (id, armed, decision_cycle_id, last_beat_at, timeout_seconds, updated_at)
                 VALUES (1, 0, '', 0, 600, 0);
             CREATE TABLE IF NOT EXISTS assets (
                 id TEXT PRIMARY KEY,
                 name TEXT NOT NULL,
                 kind TEXT NOT NULL,
                 point_id TEXT NOT NULL DEFAULT '',
                 control TEXT NOT NULL DEFAULT '',
                 status TEXT NOT NULL DEFAULT 'running',
                 health_pct REAL NOT NULL DEFAULT 100.0,
                 runtime_hours REAL NOT NULL DEFAULT 0.0,
                 fault_code TEXT,
                 fault_latched INTEGER NOT NULL DEFAULT 0,
                 maintenance_due_hours REAL NOT NULL DEFAULT 500.0,
                 last_service_runtime_hours REAL NOT NULL DEFAULT 0.0,
                 critical INTEGER NOT NULL DEFAULT 1,
                 backup_for TEXT NOT NULL DEFAULT '',
                 failover_active INTEGER NOT NULL DEFAULT 0,
                 design_life_hours REAL NOT NULL DEFAULT 40000.0,
                 calendar_due_days REAL NOT NULL DEFAULT 90.0,
                 last_service_at INTEGER NOT NULL DEFAULT 0,
                 pre_esd_status TEXT NOT NULL DEFAULT '',
                 pre_esd_failover_active INTEGER NOT NULL DEFAULT 0,
                 created_at INTEGER NOT NULL,
                 updated_at INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_assets_point
                 ON assets(point_id) WHERE point_id != '';
             CREATE INDEX IF NOT EXISTS idx_assets_status
                 ON assets(status, id);
             CREATE TABLE IF NOT EXISTS maintenance_orders (
                 id TEXT PRIMARY KEY,
                 asset_id TEXT NOT NULL,
                 title TEXT NOT NULL,
                 status TEXT NOT NULL DEFAULT 'open',
                 trigger_kind TEXT NOT NULL DEFAULT 'manual',
                 due_runtime_hours REAL,
                 notes TEXT NOT NULL DEFAULT '',
                 created_by TEXT NOT NULL,
                 completed_by TEXT,
                 priority TEXT NOT NULL DEFAULT 'normal',
                 assignee TEXT NOT NULL DEFAULT '',
                 planned_hours REAL NOT NULL DEFAULT 24.0,
                 started_at INTEGER,
                 completed_at INTEGER,
                 cancelled_at INTEGER,
                 cancel_reason TEXT NOT NULL DEFAULT '',
                 created_at INTEGER NOT NULL,
                 updated_at INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_maintenance_orders_asset
                 ON maintenance_orders(asset_id, created_at DESC, id DESC);
             CREATE INDEX IF NOT EXISTS idx_maintenance_orders_status
                 ON maintenance_orders(status, created_at DESC, id DESC);
             CREATE TABLE IF NOT EXISTS asset_events (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 asset_id TEXT NOT NULL,
                 at INTEGER NOT NULL,
                 kind TEXT NOT NULL,
                 from_status TEXT,
                 to_status TEXT,
                 detail TEXT NOT NULL DEFAULT '',
                 actor TEXT NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_asset_events_asset
                 ON asset_events(asset_id, id DESC);
             CREATE TABLE IF NOT EXISTS spare_parts (
                 id TEXT PRIMARY KEY,
                 name TEXT NOT NULL,
                 sku TEXT NOT NULL DEFAULT '',
                 unit TEXT NOT NULL DEFAULT '件',
                 on_hand REAL NOT NULL DEFAULT 0.0,
                 min_quantity REAL NOT NULL DEFAULT 0.0,
                 location TEXT NOT NULL DEFAULT '',
                 asset_id TEXT NOT NULL DEFAULT '',
                 created_at INTEGER NOT NULL,
                 updated_at INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_spare_parts_asset
                 ON spare_parts(asset_id) WHERE asset_id != '';
             CREATE TABLE IF NOT EXISTS spare_movements (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 part_id TEXT NOT NULL,
                 at INTEGER NOT NULL,
                 delta REAL NOT NULL,
                 balance_after REAL NOT NULL,
                 reason TEXT NOT NULL DEFAULT '',
                 order_id TEXT,
                 actor TEXT NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_spare_movements_part
                 ON spare_movements(part_id, id DESC);
             CREATE TABLE IF NOT EXISTS order_part_usage (
                 order_id TEXT NOT NULL,
                 part_id TEXT NOT NULL,
                 quantity REAL NOT NULL,
                 PRIMARY KEY (order_id, part_id)
             );
             CREATE TABLE IF NOT EXISTS users (
                 id TEXT PRIMARY KEY,
                 username TEXT NOT NULL COLLATE NOCASE UNIQUE,
                 email TEXT NOT NULL COLLATE NOCASE UNIQUE,
                 password_hash TEXT NOT NULL,
                 role TEXT NOT NULL DEFAULT 'operator',
                 email_verified INTEGER NOT NULL DEFAULT 0,
                 created_at INTEGER NOT NULL,
                 last_login_at INTEGER
             );
             CREATE TABLE IF NOT EXISTS user_sessions (
                 token_hash TEXT PRIMARY KEY,
                 user_id TEXT NOT NULL,
                 created_at INTEGER NOT NULL,
                 expires_at INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_user_sessions_user
                 ON user_sessions(user_id);
             CREATE INDEX IF NOT EXISTS idx_user_sessions_expires
                 ON user_sessions(expires_at);
",
        )?;
        conn.execute_batch(&format!(
            "PRAGMA synchronous = {};",
            sqlite_synchronous_pragma()
        ))?;
        migrate_asset_columns(&conn)?;
        conn.execute_batch(
            "INSERT OR IGNORE INTO assets (id, name, kind, point_id, control, status, health_pct, runtime_hours, fault_code, fault_latched, maintenance_due_hours, last_service_runtime_hours, critical, backup_for, failover_active, created_at, updated_at)
                 VALUES
                 ('blower-aerobic', '好氧曝气风机（DO 回路）', 'blower', 'aerobic.do', 'do_setpoint', 'running', 100.0, 0.0, NULL, 0, 500.0, 0.0, 1, '', 0, CAST(strftime('%s','now') AS INTEGER), CAST(strftime('%s','now') AS INTEGER)),
                 ('pump-internal-recirc', '内回流泵', 'pump', 'anoxic.recirc', 'internal_recirc', 'running', 100.0, 0.0, NULL, 0, 500.0, 0.0, 1, '', 0, CAST(strftime('%s','now') AS INTEGER), CAST(strftime('%s','now') AS INTEGER)),
                 ('pump-ras', '污泥回流泵（RAS）', 'pump', 'clarifier.ras', 'ras_ratio', 'running', 100.0, 0.0, NULL, 0, 500.0, 0.0, 1, '', 0, CAST(strftime('%s','now') AS INTEGER), CAST(strftime('%s','now') AS INTEGER)),
                 ('pump-was', '剩余污泥泵（WAS）', 'pump', 'clarifier.was', 'was_ratio', 'running', 100.0, 0.0, NULL, 0, 500.0, 0.0, 1, '', 0, CAST(strftime('%s','now') AS INTEGER), CAST(strftime('%s','now') AS INTEGER)),
                 ('dosing-pac', 'PAC 加药泵', 'dosing_pump', 'pac.dose', 'pac_dose', 'running', 100.0, 0.0, NULL, 0, 500.0, 0.0, 1, '', 0, CAST(strftime('%s','now') AS INTEGER), CAST(strftime('%s','now') AS INTEGER));
             INSERT OR IGNORE INTO spare_parts (id, name, sku, unit, on_hand, min_quantity, location, asset_id, created_at, updated_at)
                 VALUES
                 ('sp-bearing-6205', '深沟球轴承 6205', 'SKF-6205', '件', 6.0, 2.0, 'A-01', '', CAST(strftime('%s','now') AS INTEGER), CAST(strftime('%s','now') AS INTEGER)),
                 ('sp-mech-seal-45', '机械密封 45 mm', 'MS-45', '件', 3.0, 2.0, 'A-02', '', CAST(strftime('%s','now') AS INTEGER), CAST(strftime('%s','now') AS INTEGER)),
                 ('sp-dosing-tube', '加药泵软管', 'DT-8', '根', 2.0, 1.0, 'B-03', 'dosing-pac', CAST(strftime('%s','now') AS INTEGER), CAST(strftime('%s','now') AS INTEGER)),
                 ('sp-fuse-10a', '控制回路熔断器 10A', 'FUSE-10A', '只', 1.0, 2.0, 'C-01', '', CAST(strftime('%s','now') AS INTEGER), CAST(strftime('%s','now') AS INTEGER));",
        )?;
        conn.execute(
            "UPDATE assets SET last_service_at = created_at WHERE last_service_at = 0",
            [],
        )?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
            capacity,
        })
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Append an immutable, hash-chained audit record. The chain is persisted in
    /// the same SQLite file as the queue so a write cannot survive without its
    /// audit row.
    #[allow(clippy::too_many_arguments)]
    pub fn append_audit(
        &self,
        action: &str,
        actor: &str,
        target: &str,
        previous_value: Option<f64>,
        new_value: Option<f64>,
        reason: &str,
    ) -> Result<AuditRecord, StoreError> {
        let mut conn = self.locked();
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let seq: i64 = tx.query_row(
            "SELECT COALESCE(MAX(seq), 0) + 1 FROM audit_log",
            [],
            |row| row.get(0),
        )?;
        let previous_hash: Option<String> = tx
            .query_row(
                "SELECT hash FROM audit_log ORDER BY seq DESC LIMIT 1",
                [],
                |row| row.get(0),
            )
            .optional()?;
        let previous_hash = previous_hash.unwrap_or_else(|| "genesis".to_owned());
        let created_at = unix_now();
        let material = format!(
            "{previous_hash}|{seq}|{created_at}|{action}|{actor}|{target}|{}|{}|{reason}",
            option_number(previous_value),
            option_number(new_value),
        );
        let hash = hex::encode(Sha256::digest(material.as_bytes()));
        tx.execute(
            "INSERT INTO audit_log (seq, created_at, action, actor, target, previous_value, new_value, reason, previous_hash, hash)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                seq,
                created_at,
                action,
                actor,
                target,
                previous_value,
                new_value,
                reason,
                previous_hash,
                hash,
            ],
        )?;
        tx.commit()?;
        Ok(AuditRecord {
            seq,
            created_at,
            action: action.to_owned(),
            actor: actor.to_owned(),
            target: target.to_owned(),
            previous_value,
            new_value,
            reason: reason.to_owned(),
            previous_hash,
            hash,
        })
    }

    /// Age in seconds of the least-recently-updated running experiment. `None`
    /// means the worker is idle.
    pub fn oldest_running_age_seconds(&self) -> Result<Option<u64>, StoreError> {
        let conn = self.locked();
        let oldest: Option<i64> = conn.query_row(
            "SELECT MIN(updated_at) FROM experiments WHERE status = 'running'",
            [],
            |row| row.get(0),
        )?;
        Ok(oldest.map(|timestamp| (unix_now() - timestamp).max(0) as u64))
    }

    pub fn list_audit(&self, limit: usize) -> Result<Vec<AuditRecord>, StoreError> {
        let conn = self.locked();
        let mut statement = conn.prepare(
            "SELECT seq, created_at, action, actor, target, previous_value, new_value, reason, previous_hash, hash
             FROM audit_log ORDER BY seq DESC LIMIT ?1",
        )?;
        let rows = statement.query_map([limit as i64], |row| {
            Ok(AuditRecord {
                seq: row.get(0)?,
                created_at: row.get(1)?,
                action: row.get(2)?,
                actor: row.get(3)?,
                target: row.get(4)?,
                previous_value: row.get(5)?,
                new_value: row.get(6)?,
                reason: row.get(7)?,
                previous_hash: row.get(8)?,
                hash: row.get(9)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(StoreError::from)
    }

    pub fn create_decision_cycle(&self, record: &DecisionCycleRecord) -> Result<(), StoreError> {
        let mut conn = self.locked();
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let active: i64 = tx.query_row(
            "SELECT COUNT(*) FROM decision_cycles WHERE status = 'running'",
            [],
            |row| row.get(0),
        )?;
        if active > 0 {
            return Err(StoreError::DecisionCycleBusy);
        }
        tx.execute(
            "INSERT INTO decision_cycles
             (id, name, mode, status, provider, model, degraded, cycles_requested, cycles_completed,
              request_json, summary_json, error, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
            params![
                record.id,
                record.name,
                record.mode,
                record.status,
                record.provider,
                record.model,
                i64::from(record.degraded),
                record.cycles_requested,
                record.cycles_completed,
                record.request_json,
                record.summary_json,
                record.error,
                record.created_at,
                record.updated_at,
            ],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn active_decision_cycle_count(&self) -> Result<usize, StoreError> {
        let conn = self.locked();
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM decision_cycles WHERE status = 'running'",
            [],
            |row| row.get(0),
        )?;
        Ok(count.max(0) as usize)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_decision_cycle(
        &self,
        id: &str,
        status: &str,
        cycles_completed: i64,
        degraded: bool,
        provider: Option<&str>,
        model: Option<&str>,
        summary_json: Option<&str>,
        error: Option<&str>,
    ) -> Result<(), StoreError> {
        let conn = self.locked();
        let updated = conn.execute(
            "UPDATE decision_cycles
             SET status = ?2, cycles_completed = ?3, degraded = ?4,
                 provider = COALESCE(?5, provider), model = COALESCE(?6, model),
                 summary_json = COALESCE(?7, summary_json), error = ?8, updated_at = ?9
             WHERE id = ?1",
            params![
                id,
                status,
                cycles_completed,
                i64::from(degraded),
                provider,
                model,
                summary_json,
                error,
                now_unix(),
            ],
        )?;
        if updated == 0 {
            return Err(StoreError::Corrupt(format!(
                "decision cycle {id} disappeared during update"
            )));
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn append_decision_step(
        &self,
        cycle_id: &str,
        cycle_index: i64,
        stage: &str,
        status: &str,
        action_json: Option<&str>,
        evidence_json: Option<&str>,
        reason: Option<&str>,
    ) -> Result<DecisionStepRecord, StoreError> {
        let conn = self.locked();
        let created_at = now_unix();
        conn.execute(
            "INSERT INTO decision_steps
             (cycle_id, cycle_index, stage, status, action_json, evidence_json, reason, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                cycle_id,
                cycle_index,
                stage,
                status,
                action_json,
                evidence_json,
                reason,
                created_at,
            ],
        )?;
        Ok(DecisionStepRecord {
            id: conn.last_insert_rowid(),
            cycle_id: cycle_id.to_owned(),
            cycle_index,
            stage: stage.to_owned(),
            status: status.to_owned(),
            action_json: action_json.map(str::to_owned),
            evidence_json: evidence_json.map(str::to_owned),
            reason: reason.map(str::to_owned),
            created_at,
        })
    }

    pub fn get_decision_cycle(&self, id: &str) -> Result<Option<DecisionCycleRecord>, StoreError> {
        let conn = self.locked();
        conn.query_row(
            "SELECT id, name, mode, status, provider, model, degraded, cycles_requested,
                    cycles_completed, request_json, summary_json, error, created_at, updated_at
             FROM decision_cycles WHERE id = ?1",
            [id],
            row_to_decision_cycle,
        )
        .optional()
        .map_err(StoreError::from)
    }

    pub fn list_decision_cycles(
        &self,
        limit: usize,
    ) -> Result<Vec<DecisionCycleRecord>, StoreError> {
        let conn = self.locked();
        let mut statement = conn.prepare(
            "SELECT id, name, mode, status, provider, model, degraded, cycles_requested,
                    cycles_completed, request_json, summary_json, error, created_at, updated_at
             FROM decision_cycles ORDER BY created_at DESC, id DESC LIMIT ?1",
        )?;
        let rows = statement.query_map([limit as i64], row_to_decision_cycle)?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(StoreError::from)
    }

    pub fn list_decision_steps(
        &self,
        cycle_id: &str,
    ) -> Result<Vec<DecisionStepRecord>, StoreError> {
        let conn = self.locked();
        let mut statement = conn.prepare(
            "SELECT id, cycle_id, cycle_index, stage, status, action_json, evidence_json, reason, created_at
             FROM decision_steps WHERE cycle_id = ?1 ORDER BY id ASC",
        )?;
        let rows = statement.query_map([cycle_id], |row| {
            Ok(DecisionStepRecord {
                id: row.get(0)?,
                cycle_id: row.get(1)?,
                cycle_index: row.get(2)?,
                stage: row.get(3)?,
                status: row.get(4)?,
                action_json: row.get(5)?,
                evidence_json: row.get(6)?,
                reason: row.get(7)?,
                created_at: row.get(8)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(StoreError::from)
    }

    /// Insert an immutable imported CSV dataset and its computed QC report.
    pub fn insert_dataset(&self, record: &DatasetRecord) -> Result<(), StoreError> {
        let conn = self.locked();
        conn.execute(
            "INSERT INTO datasets (id, name, created_at, row_count, schema_json, qc_json, csv_text)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                record.id,
                record.name,
                record.created_at,
                record.row_count,
                record.schema_json,
                record.qc_json,
                record.csv_text,
            ],
        )?;
        Ok(())
    }

    pub fn list_datasets(&self, limit: usize) -> Result<Vec<DatasetRecord>, StoreError> {
        let conn = self.locked();
        let mut statement = conn.prepare(
            "SELECT id, name, created_at, row_count, schema_json, qc_json, csv_text
             FROM datasets ORDER BY created_at DESC, id DESC LIMIT ?1",
        )?;
        let rows = statement.query_map([limit as i64], |row| {
            Ok(DatasetRecord {
                id: row.get(0)?,
                name: row.get(1)?,
                created_at: row.get(2)?,
                row_count: row.get(3)?,
                schema_json: row.get(4)?,
                qc_json: row.get(5)?,
                csv_text: row.get(6)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(StoreError::from)
    }

    pub fn get_dataset(&self, id: &str) -> Result<Option<DatasetRecord>, StoreError> {
        let conn = self.locked();
        conn.query_row(
            "SELECT id, name, created_at, row_count, schema_json, qc_json, csv_text
             FROM datasets WHERE id = ?1",
            params![id],
            dataset_from_row,
        )
        .optional()
        .map_err(StoreError::from)
    }

    pub fn insert_ml_dataset(&self, record: &MlDatasetRecord) -> Result<(), StoreError> {
        let conn = self.locked();
        conn.execute(
            "INSERT INTO ml_datasets (id, name, source, sha256, row_count, columns_json, summary_json, csv_text, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![record.id, record.name, record.source, record.sha256, record.row_count, record.columns_json, record.summary_json, record.csv_text, record.created_at],
        )?;
        Ok(())
    }

    pub fn list_ml_datasets(&self, limit: usize) -> Result<Vec<MlDatasetRecord>, StoreError> {
        let conn = self.locked();
        let mut stmt = conn.prepare(
            "SELECT id, name, source, sha256, row_count, columns_json, summary_json, csv_text, created_at
             FROM ml_datasets ORDER BY created_at DESC, id DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map([limit as i64], |row| {
            Ok(MlDatasetRecord {
                id: row.get(0)?,
                name: row.get(1)?,
                source: row.get(2)?,
                sha256: row.get(3)?,
                row_count: row.get(4)?,
                columns_json: row.get(5)?,
                summary_json: row.get(6)?,
                csv_text: row.get(7)?,
                created_at: row.get(8)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(StoreError::from)
    }

    pub fn get_ml_dataset(&self, id: &str) -> Result<Option<MlDatasetRecord>, StoreError> {
        let conn = self.locked();
        conn.query_row(
            "SELECT id, name, source, sha256, row_count, columns_json, summary_json, csv_text, created_at
             FROM ml_datasets WHERE id = ?1",
            params![id],
            |row| Ok(MlDatasetRecord {
                id: row.get(0)?, name: row.get(1)?, source: row.get(2)?, sha256: row.get(3)?,
                row_count: row.get(4)?, columns_json: row.get(5)?, summary_json: row.get(6)?,
                csv_text: row.get(7)?, created_at: row.get(8)?,
            }),
        ).optional().map_err(StoreError::from)
    }

    pub fn insert_ml_run(&self, record: &MlRunRecord) -> Result<(), StoreError> {
        let conn = self.locked();
        conn.execute(
            "INSERT INTO ml_runs (id, name, dataset_id, model_name, model_kind, status, target, features_json,
                split_json, params_json, metrics_json, curve_json, predictions_json, importance_json,
                artifact_json, report_md, error, stage, created_at, started_at, finished_at, actor)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22)",
            params![
                record.id, record.name, record.dataset_id, record.model_name, record.model_kind,
                record.status, record.target, record.features_json, record.split_json, record.params_json,
                record.metrics_json, record.curve_json, record.predictions_json, record.importance_json,
                record.artifact_json, record.report_md, record.error, record.stage, record.created_at,
                record.started_at, record.finished_at, record.actor
            ],
        )?;
        Ok(())
    }

    pub fn list_ml_runs(&self, limit: usize) -> Result<Vec<MlRunRecord>, StoreError> {
        let conn = self.locked();
        let mut stmt = conn.prepare(
            "SELECT id, name, dataset_id, model_name, model_kind, status, target, features_json, split_json,
                    params_json, metrics_json, curve_json, predictions_json, importance_json, artifact_json,
                    report_md, error, stage, created_at, started_at, finished_at, actor
             FROM ml_runs ORDER BY created_at DESC, id DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map([limit as i64], ml_run_from_row)?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(StoreError::from)
    }

    pub fn get_ml_run(&self, id: &str) -> Result<Option<MlRunRecord>, StoreError> {
        let conn = self.locked();
        conn.query_row(
            "SELECT id, name, dataset_id, model_name, model_kind, status, target, features_json, split_json,
                    params_json, metrics_json, curve_json, predictions_json, importance_json, artifact_json,
                    report_md, error, stage, created_at, started_at, finished_at, actor
             FROM ml_runs WHERE id = ?1",
            params![id],
            ml_run_from_row,
        ).optional().map_err(StoreError::from)
    }

    pub fn mark_ml_run_running(&self, id: &str) -> Result<(), StoreError> {
        let conn = self.locked();
        let now = unix_now();
        conn.execute(
            "UPDATE ml_runs SET status='running', started_at=?2 WHERE id=?1 AND status IN ('queued','running')",
            params![id, now],
        )?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn finish_ml_run(
        &self,
        id: &str,
        status: &str,
        metrics_json: Option<&str>,
        curve_json: Option<&str>,
        predictions_json: Option<&str>,
        importance_json: Option<&str>,
        artifact_json: Option<&str>,
        report_md: Option<&str>,
        error: Option<&str>,
    ) -> Result<(), StoreError> {
        let conn = self.locked();
        let now = unix_now();
        conn.execute(
            "UPDATE ml_runs SET status=?2, metrics_json=?3, curve_json=?4, predictions_json=?5,
                importance_json=?6, artifact_json=?7, report_md=?8, error=?9, finished_at=?10
             WHERE id=?1",
            params![
                id,
                status,
                metrics_json,
                curve_json,
                predictions_json,
                importance_json,
                artifact_json,
                report_md,
                error,
                now
            ],
        )?;
        Ok(())
    }

    /// Promote a succeeded run to champion for its model name; previous champion becomes archived.
    pub fn promote_ml_run(&self, id: &str) -> Result<Option<MlRunRecord>, StoreError> {
        let mut conn = self.locked();
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let current: Option<MlRunRecord> = tx.query_row(
            "SELECT id, name, dataset_id, model_name, model_kind, status, target, features_json, split_json,
                    params_json, metrics_json, curve_json, predictions_json, importance_json, artifact_json,
                    report_md, error, stage, created_at, started_at, finished_at, actor
             FROM ml_runs WHERE id = ?1",
            params![id], ml_run_from_row,
        ).optional()?;
        let Some(current) = current else {
            return Ok(None);
        };
        if current.status != "succeeded" {
            return Err(StoreError::Corrupt(
                "only succeeded runs can be promoted".to_owned(),
            ));
        }
        tx.execute(
            "UPDATE ml_runs SET stage='archived' WHERE model_name=?1 AND stage='champion' AND id<>?2",
            params![current.model_name, id],
        )?;
        tx.execute(
            "UPDATE ml_runs SET stage='champion' WHERE id=?1",
            params![id],
        )?;
        tx.commit()?;
        drop(conn);
        self.get_ml_run(id)
    }

    pub fn insert_workflow(&self, record: &WorkflowRecord) -> Result<(), StoreError> {
        let conn = self.locked();
        conn.execute(
            "INSERT INTO workflows (id, name, description, definition_json, version, created_at, updated_at, actor)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
            params![record.id, record.name, record.description, record.definition_json, record.version, record.created_at, record.updated_at, record.actor],
        )?;
        Ok(())
    }

    pub fn update_workflow(&self, record: &WorkflowRecord) -> Result<bool, StoreError> {
        let conn = self.locked();
        let changed = conn.execute(
            "UPDATE workflows SET name=?2, description=?3, definition_json=?4, version=?5, updated_at=?6, actor=?7 WHERE id=?1",
            params![record.id, record.name, record.description, record.definition_json, record.version, record.updated_at, record.actor],
        )?;
        Ok(changed > 0)
    }

    pub fn list_workflows(&self, limit: usize) -> Result<Vec<WorkflowRecord>, StoreError> {
        let conn = self.locked();
        let mut stmt = conn.prepare(
            "SELECT id, name, description, definition_json, version, created_at, updated_at, actor
             FROM workflows ORDER BY updated_at DESC, id DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map([limit as i64], |row| {
            Ok(WorkflowRecord {
                id: row.get(0)?,
                name: row.get(1)?,
                description: row.get(2)?,
                definition_json: row.get(3)?,
                version: row.get(4)?,
                created_at: row.get(5)?,
                updated_at: row.get(6)?,
                actor: row.get(7)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(StoreError::from)
    }

    pub fn get_workflow(&self, id: &str) -> Result<Option<WorkflowRecord>, StoreError> {
        let conn = self.locked();
        conn.query_row(
            "SELECT id, name, description, definition_json, version, created_at, updated_at, actor
             FROM workflows WHERE id = ?1",
            params![id],
            |row| {
                Ok(WorkflowRecord {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    description: row.get(2)?,
                    definition_json: row.get(3)?,
                    version: row.get(4)?,
                    created_at: row.get(5)?,
                    updated_at: row.get(6)?,
                    actor: row.get(7)?,
                })
            },
        )
        .optional()
        .map_err(StoreError::from)
    }

    pub fn delete_workflow(&self, id: &str) -> Result<bool, StoreError> {
        let conn = self.locked();
        Ok(conn.execute("DELETE FROM workflows WHERE id=?1", params![id])? > 0)
    }

    pub fn insert_workflow_run(&self, record: &WorkflowRunRecord) -> Result<(), StoreError> {
        let conn = self.locked();
        conn.execute(
            "INSERT INTO workflow_runs (id, workflow_id, workflow_name, status, definition_json, params_json,
                node_results_json, result_json, error, created_at, started_at, finished_at, actor)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)",
            params![record.id, record.workflow_id, record.workflow_name, record.status, record.definition_json,
                record.params_json, record.node_results_json, record.result_json, record.error,
                record.created_at, record.started_at, record.finished_at, record.actor],
        )?;
        Ok(())
    }

    pub fn update_workflow_run(
        &self,
        id: &str,
        status: &str,
        node_results_json: &str,
        result_json: Option<&str>,
        error: Option<&str>,
        finished_at: Option<i64>,
    ) -> Result<(), StoreError> {
        let conn = self.locked();
        conn.execute(
            "UPDATE workflow_runs SET status=?2, node_results_json=?3, result_json=?4, error=?5, finished_at=?6 WHERE id=?1",
            params![id, status, node_results_json, result_json, error, finished_at],
        )?;
        Ok(())
    }

    pub fn list_workflow_runs(&self, limit: usize) -> Result<Vec<WorkflowRunRecord>, StoreError> {
        let conn = self.locked();
        let mut stmt = conn.prepare(
            "SELECT id, workflow_id, workflow_name, status, definition_json, params_json, node_results_json,
                    result_json, error, created_at, started_at, finished_at, actor
             FROM workflow_runs ORDER BY created_at DESC, id DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map([limit as i64], workflow_run_from_row)?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(StoreError::from)
    }

    pub fn get_workflow_run(&self, id: &str) -> Result<Option<WorkflowRunRecord>, StoreError> {
        let conn = self.locked();
        conn.query_row(
            "SELECT id, workflow_id, workflow_name, status, definition_json, params_json, node_results_json,
                    result_json, error, created_at, started_at, finished_at, actor
             FROM workflow_runs WHERE id = ?1",
            params![id], workflow_run_from_row,
        ).optional().map_err(StoreError::from)
    }

    pub fn create_calibration_job(&self, record: &CalibrationJobRecord) -> Result<(), StoreError> {
        let conn = self.locked();
        conn.execute(
            "INSERT INTO calibration_jobs
             (id, name, status, dataset_id, request_json, result_json, error, cancel_requested,
              created_at, updated_at, started_at, finished_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                record.id,
                record.name,
                record.status,
                record.dataset_id,
                record.request_json,
                record.result_json,
                record.error,
                i64::from(record.cancel_requested),
                record.created_at,
                record.updated_at,
                record.started_at,
                record.finished_at,
            ],
        )?;
        Ok(())
    }

    pub fn list_calibration_jobs(
        &self,
        limit: usize,
    ) -> Result<Vec<CalibrationJobRecord>, StoreError> {
        let conn = self.locked();
        let mut statement = conn.prepare(
            "SELECT id, name, status, dataset_id, request_json, result_json, error, cancel_requested,
                    created_at, updated_at, started_at, finished_at
             FROM calibration_jobs ORDER BY created_at DESC, id DESC LIMIT ?1",
        )?;
        let rows = statement.query_map([limit as i64], calibration_from_row)?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(StoreError::from)
    }

    pub fn get_calibration_job(
        &self,
        id: &str,
    ) -> Result<Option<CalibrationJobRecord>, StoreError> {
        let conn = self.locked();
        conn.query_row(
            "SELECT id, name, status, dataset_id, request_json, result_json, error, cancel_requested,
                    created_at, updated_at, started_at, finished_at
             FROM calibration_jobs WHERE id = ?1",
            params![id],
            calibration_from_row,
        )
        .optional()
        .map_err(StoreError::from)
    }

    /// Claim the oldest queued calibration job, marking it running.
    pub fn claim_next_calibration_job(&self) -> Result<Option<CalibrationJobRecord>, StoreError> {
        let mut conn = self.locked();
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let id: Option<String> = tx
            .query_row(
                "SELECT id FROM calibration_jobs WHERE status = 'queued'
                 ORDER BY created_at ASC, id ASC LIMIT 1",
                [],
                |row| row.get(0),
            )
            .optional()?;
        let Some(id) = id else {
            tx.commit()?;
            return Ok(None);
        };
        let now = now_unix();
        tx.execute(
            "UPDATE calibration_jobs
             SET status = 'running', started_at = ?2, updated_at = ?2
             WHERE id = ?1 AND status = 'queued'",
            params![id, now],
        )?;
        let record = tx.query_row(
            "SELECT id, name, status, dataset_id, request_json, result_json, error, cancel_requested,
                    created_at, updated_at, started_at, finished_at
             FROM calibration_jobs WHERE id = ?1",
            params![id],
            calibration_from_row,
        )?;
        tx.commit()?;
        Ok(Some(record))
    }

    pub fn update_calibration_job(
        &self,
        id: &str,
        status: &str,
        result_json: Option<&str>,
        error: Option<&str>,
    ) -> Result<(), StoreError> {
        let conn = self.locked();
        let now = now_unix();
        let finished_at = if is_terminal_job_status(status) {
            Some(now)
        } else {
            None
        };
        let updated = conn.execute(
            "UPDATE calibration_jobs
             SET status = ?2, result_json = COALESCE(?3, result_json), error = ?4,
                 updated_at = ?5, finished_at = COALESCE(?6, finished_at)
             WHERE id = ?1",
            params![id, status, result_json, error, now, finished_at],
        )?;
        if updated == 0 {
            return Err(StoreError::Corrupt(format!(
                "calibration job {id} disappeared during update"
            )));
        }
        Ok(())
    }

    pub fn request_calibration_cancel(&self, id: &str) -> Result<CancelOutcome, StoreError> {
        let conn = self.locked();
        let status: Option<String> = conn
            .query_row(
                "SELECT status FROM calibration_jobs WHERE id = ?1",
                params![id],
                |row| row.get(0),
            )
            .optional()?;
        let Some(status) = status else {
            return Ok(CancelOutcome::NotFound);
        };
        if status == "queued" {
            conn.execute(
                "UPDATE calibration_jobs
                 SET status = 'cancelled', cancel_requested = 1, updated_at = ?2, finished_at = ?2
                 WHERE id = ?1 AND status = 'queued'",
                params![id, now_unix()],
            )?;
            return Ok(CancelOutcome::Cancelled);
        }
        if status == "running" {
            conn.execute(
                "UPDATE calibration_jobs
                 SET cancel_requested = 1, updated_at = ?2
                 WHERE id = ?1",
                params![id, now_unix()],
            )?;
            return Ok(CancelOutcome::CancelRequested);
        }
        Ok(CancelOutcome::Terminal)
    }

    pub fn calibration_cancel_requested(&self, id: &str) -> Result<bool, StoreError> {
        let conn = self.locked();
        let flag: Option<i64> = conn
            .query_row(
                "SELECT cancel_requested FROM calibration_jobs WHERE id = ?1",
                params![id],
                |row| row.get(0),
            )
            .optional()?;
        Ok(flag.unwrap_or(0) != 0)
    }

    /// Persist a completed synchronous state-estimation run. The full series
    /// stays in `result_json`; list queries use only `summary_json`.
    pub fn insert_estimation_run(&self, record: &EstimationRunRecord) -> Result<(), StoreError> {
        let conn = self.locked();
        conn.execute(
            "INSERT INTO estimation_runs
             (id, name, scenario, status, request_json, summary_json, result_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                record.id,
                record.name,
                record.scenario,
                record.status,
                record.request_json,
                record.summary_json,
                record.result_json,
                record.created_at,
            ],
        )?;
        Ok(())
    }

    pub fn list_estimation_runs(
        &self,
        limit: usize,
    ) -> Result<Vec<EstimationRunRecord>, StoreError> {
        let conn = self.locked();
        let mut statement = conn.prepare(
            "SELECT id, name, scenario, status, request_json, summary_json, created_at
             FROM estimation_runs ORDER BY created_at DESC, id DESC LIMIT ?1",
        )?;
        let rows = statement.query_map([limit as i64], |row| {
            Ok(EstimationRunRecord {
                id: row.get(0)?,
                name: row.get(1)?,
                scenario: row.get(2)?,
                status: row.get(3)?,
                request_json: row.get(4)?,
                summary_json: row.get(5)?,
                result_json: None,
                created_at: row.get(6)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(StoreError::from)
    }

    pub fn get_estimation_run(&self, id: &str) -> Result<Option<EstimationRunRecord>, StoreError> {
        let conn = self.locked();
        conn.query_row(
            "SELECT id, name, scenario, status, request_json, summary_json, result_json, created_at
             FROM estimation_runs WHERE id = ?1",
            params![id],
            |row| {
                Ok(EstimationRunRecord {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    scenario: row.get(2)?,
                    status: row.get(3)?,
                    request_json: row.get(4)?,
                    summary_json: row.get(5)?,
                    result_json: row.get(6)?,
                    created_at: row.get(7)?,
                })
            },
        )
        .optional()
        .map_err(StoreError::from)
    }

    pub fn insert_knowledge_entry(&self, record: &KnowledgeEntryRecord) -> Result<(), StoreError> {
        let conn = self.locked();
        conn.execute(
            "INSERT INTO knowledge_entries
             (id, kind, title, summary, evidence_json, tags_json, source_id, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                record.id,
                record.kind,
                record.title,
                record.summary,
                record.evidence_json,
                record.tags_json,
                record.source_id,
                record.created_at,
            ],
        )?;
        Ok(())
    }

    /// Idempotent insert used by historical knowledge backfill; returns true
    /// when a new entry was written and false when the deterministic id already
    /// existed.
    pub fn insert_knowledge_entry_if_absent(
        &self,
        record: &KnowledgeEntryRecord,
    ) -> Result<bool, StoreError> {
        let conn = self.locked();
        let changed = conn.execute(
            "INSERT OR IGNORE INTO knowledge_entries
             (id, kind, title, summary, evidence_json, tags_json, source_id, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                record.id,
                record.kind,
                record.title,
                record.summary,
                record.evidence_json,
                record.tags_json,
                record.source_id,
                record.created_at,
            ],
        )?;
        Ok(changed > 0)
    }

    pub fn list_knowledge_entries(
        &self,
        limit: usize,
        kind: Option<&str>,
        query: Option<&str>,
    ) -> Result<Vec<KnowledgeEntryRecord>, StoreError> {
        let conn = self.locked();
        let query_text = query
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(|value| format!("%{value}%"));
        let mut statement = match (kind, query_text.is_some()) {
            (Some(_), true) => conn.prepare(
                "SELECT id, kind, title, summary, evidence_json, tags_json, source_id, created_at
                 FROM knowledge_entries
                 WHERE kind = ?1 AND (title LIKE ?2 OR summary LIKE ?2 OR tags_json LIKE ?2)
                 ORDER BY created_at DESC, id DESC LIMIT ?3",
            )?,
            (Some(_), false) => conn.prepare(
                "SELECT id, kind, title, summary, evidence_json, tags_json, source_id, created_at
                 FROM knowledge_entries WHERE kind = ?1
                 ORDER BY created_at DESC, id DESC LIMIT ?2",
            )?,
            (None, true) => conn.prepare(
                "SELECT id, kind, title, summary, evidence_json, tags_json, source_id, created_at
                 FROM knowledge_entries
                 WHERE title LIKE ?1 OR summary LIKE ?1 OR tags_json LIKE ?1
                 ORDER BY created_at DESC, id DESC LIMIT ?2",
            )?,
            (None, false) => conn.prepare(
                "SELECT id, kind, title, summary, evidence_json, tags_json, source_id, created_at
                 FROM knowledge_entries ORDER BY created_at DESC, id DESC LIMIT ?1",
            )?,
        };
        let map_row = |row: &rusqlite::Row<'_>| {
            Ok(KnowledgeEntryRecord {
                id: row.get(0)?,
                kind: row.get(1)?,
                title: row.get(2)?,
                summary: row.get(3)?,
                evidence_json: row.get(4)?,
                tags_json: row.get(5)?,
                source_id: row.get(6)?,
                created_at: row.get(7)?,
            })
        };
        let rows = match (kind, query_text.as_deref()) {
            (Some(kind), Some(query)) => statement
                .query_map(params![kind, query, limit as i64], map_row)?
                .collect::<Result<Vec<_>, _>>()?,
            (Some(kind), None) => statement
                .query_map(params![kind, limit as i64], map_row)?
                .collect::<Result<Vec<_>, _>>()?,
            (None, Some(query)) => statement
                .query_map(params![query, limit as i64], map_row)?
                .collect::<Result<Vec<_>, _>>()?,
            (None, None) => statement
                .query_map(params![limit as i64], map_row)?
                .collect::<Result<Vec<_>, _>>()?,
        };
        Ok(rows)
    }

    pub fn get_knowledge_entry(
        &self,
        id: &str,
    ) -> Result<Option<KnowledgeEntryRecord>, StoreError> {
        let conn = self.locked();
        conn.query_row(
            "SELECT id, kind, title, summary, evidence_json, tags_json, source_id, created_at
             FROM knowledge_entries WHERE id = ?1",
            params![id],
            |row| {
                Ok(KnowledgeEntryRecord {
                    id: row.get(0)?,
                    kind: row.get(1)?,
                    title: row.get(2)?,
                    summary: row.get(3)?,
                    evidence_json: row.get(4)?,
                    tags_json: row.get(5)?,
                    source_id: row.get(6)?,
                    created_at: row.get(7)?,
                })
            },
        )
        .optional()
        .map_err(StoreError::from)
    }

    pub fn insert_autolab_run(&self, record: &AutoLabRunRecord) -> Result<(), StoreError> {
        let conn = self.locked();
        conn.execute(
            "INSERT INTO autolab_runs
             (id, name, status, request_json, result_json, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                record.id,
                record.name,
                record.status,
                record.request_json,
                record.result_json,
                record.created_at,
                record.updated_at,
            ],
        )?;
        Ok(())
    }

    pub fn list_autolab_runs(&self, limit: usize) -> Result<Vec<AutoLabRunRecord>, StoreError> {
        let conn = self.locked();
        let mut statement = conn.prepare(
            "SELECT id, name, status, request_json, result_json, created_at, updated_at
             FROM autolab_runs ORDER BY created_at DESC, id DESC LIMIT ?1",
        )?;
        let rows = statement.query_map([limit as i64], |row| {
            Ok(AutoLabRunRecord {
                id: row.get(0)?,
                name: row.get(1)?,
                status: row.get(2)?,
                request_json: row.get(3)?,
                result_json: row.get(4)?,
                created_at: row.get(5)?,
                updated_at: row.get(6)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(StoreError::from)
    }

    pub fn get_autolab_run(&self, id: &str) -> Result<Option<AutoLabRunRecord>, StoreError> {
        let conn = self.locked();
        conn.query_row(
            "SELECT id, name, status, request_json, result_json, created_at, updated_at
             FROM autolab_runs WHERE id = ?1",
            params![id],
            |row| {
                Ok(AutoLabRunRecord {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    status: row.get(2)?,
                    request_json: row.get(3)?,
                    result_json: row.get(4)?,
                    created_at: row.get(5)?,
                    updated_at: row.get(6)?,
                })
            },
        )
        .optional()
        .map_err(StoreError::from)
    }

    pub fn insert_strategy_candidate(
        &self,
        record: &StrategyCandidateRecord,
    ) -> Result<(), StoreError> {
        let conn = self.locked();
        conn.execute(
            "INSERT INTO strategy_candidates
             (id, name, status, change_json, benchmark_json, regression_json, source_run_id, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                record.id,
                record.name,
                record.status,
                record.change_json,
                record.benchmark_json,
                record.regression_json,
                record.source_run_id,
                record.created_at,
            ],
        )?;
        Ok(())
    }

    pub fn list_strategy_candidates(
        &self,
        limit: usize,
    ) -> Result<Vec<StrategyCandidateRecord>, StoreError> {
        let conn = self.locked();
        let mut statement = conn.prepare(
            "SELECT id, name, status, change_json, benchmark_json, regression_json, source_run_id, created_at
             FROM strategy_candidates ORDER BY created_at DESC, id DESC LIMIT ?1",
        )?;
        let rows = statement.query_map([limit as i64], |row| {
            Ok(StrategyCandidateRecord {
                id: row.get(0)?,
                name: row.get(1)?,
                status: row.get(2)?,
                change_json: row.get(3)?,
                benchmark_json: row.get(4)?,
                regression_json: row.get(5)?,
                source_run_id: row.get(6)?,
                created_at: row.get(7)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(StoreError::from)
    }

    pub fn get_strategy_candidate(
        &self,
        id: &str,
    ) -> Result<Option<StrategyCandidateRecord>, StoreError> {
        let conn = self.locked();
        conn.query_row(
            "SELECT id, name, status, change_json, benchmark_json, regression_json, source_run_id, created_at
             FROM strategy_candidates WHERE id = ?1",
            params![id],
            |row| {
                Ok(StrategyCandidateRecord {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    status: row.get(2)?,
                    change_json: row.get(3)?,
                    benchmark_json: row.get(4)?,
                    regression_json: row.get(5)?,
                    source_run_id: row.get(6)?,
                    created_at: row.get(7)?,
                })
            },
        )
        .optional()
        .map_err(StoreError::from)
    }

    pub fn latest_accepted_strategy(&self) -> Result<Option<StrategyCandidateRecord>, StoreError> {
        let conn = self.locked();
        conn.query_row(
            "SELECT id, name, status, change_json, benchmark_json, regression_json, source_run_id, created_at
             FROM strategy_candidates WHERE status = 'accepted'
             ORDER BY created_at DESC, id DESC LIMIT 1",
            [],
            |row| {
                Ok(StrategyCandidateRecord {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    status: row.get(2)?,
                    change_json: row.get(3)?,
                    benchmark_json: row.get(4)?,
                    regression_json: row.get(5)?,
                    source_run_id: row.get(6)?,
                    created_at: row.get(7)?,
                })
            },
        )
        .optional()
        .map_err(StoreError::from)
    }

    /// Runtime field safety state persisted in SQLite so an emergency stop
    /// survives a service restart. Default policy is `simulation` to preserve
    /// the v0.1.0 simulation-only contract until an operator opts into field
    /// execution.
    pub fn field_state(&self) -> Result<FieldStateRecord, StoreError> {
        let conn = self.locked();
        conn.query_row(
            "SELECT emergency_stop, policy, actor, reason, updated_at FROM field_state WHERE id = 1",
            [],
            |row| {
                Ok(FieldStateRecord {
                    emergency_stop: row.get::<_, i64>(0)? != 0,
                    policy: row.get(1)?,
                    actor: row.get(2)?,
                    reason: row.get(3)?,
                    updated_at: row.get(4)?,
                })
            },
        )
        .optional()
        .map(|value| value.unwrap_or_default())
        .map_err(StoreError::from)
    }

    pub fn update_field_state(
        &self,
        emergency_stop: bool,
        policy: &str,
        actor: &str,
        reason: &str,
    ) -> Result<FieldStateRecord, StoreError> {
        let conn = self.locked();
        let updated_at = now_unix();
        conn.execute(
            "INSERT INTO field_state (id, emergency_stop, policy, actor, reason, updated_at)
             VALUES (1, ?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(id) DO UPDATE SET
                 emergency_stop = excluded.emergency_stop,
                 policy = excluded.policy,
                 actor = excluded.actor,
                 reason = excluded.reason,
                 updated_at = excluded.updated_at",
            params![
                if emergency_stop { 1_i64 } else { 0_i64 },
                policy,
                actor,
                reason,
                updated_at
            ],
        )?;
        Ok(FieldStateRecord {
            emergency_stop,
            policy: policy.to_owned(),
            actor: actor.to_owned(),
            reason: reason.to_owned(),
            updated_at,
        })
    }

    pub fn upsert_field_confirmation(
        &self,
        record: &FieldConfirmationRecord,
    ) -> Result<(), StoreError> {
        let conn = self.locked();
        conn.execute(
            "INSERT INTO field_confirmations
             (id, decision_cycle_id, cycle_no, status, created_by, reason, commands_json,
              result_json, decided_by, decided_at, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
             ON CONFLICT(id) DO UPDATE SET
                 status = excluded.status,
                 reason = excluded.reason,
                 commands_json = excluded.commands_json,
                 updated_at = excluded.updated_at",
            params![
                record.id,
                record.decision_cycle_id,
                record.cycle_no,
                record.status,
                record.created_by,
                record.reason,
                record.commands_json,
                record.result_json,
                record.decided_by,
                record.decided_at,
                record.created_at,
                record.updated_at,
            ],
        )?;
        Ok(())
    }

    fn row_to_field_confirmation(
        row: &rusqlite::Row<'_>,
    ) -> Result<FieldConfirmationRecord, rusqlite::Error> {
        Ok(FieldConfirmationRecord {
            id: row.get(0)?,
            decision_cycle_id: row.get(1)?,
            cycle_no: row.get(2)?,
            status: row.get(3)?,
            created_by: row.get(4)?,
            reason: row.get(5)?,
            commands_json: row.get(6)?,
            result_json: row.get(7)?,
            decided_by: row.get(8)?,
            decided_at: row.get(9)?,
            created_at: row.get(10)?,
            updated_at: row.get(11)?,
        })
    }

    pub fn get_field_confirmation(
        &self,
        id: &str,
    ) -> Result<Option<FieldConfirmationRecord>, StoreError> {
        let conn = self.locked();
        conn.query_row(
            "SELECT id, decision_cycle_id, cycle_no, status, created_by, reason, commands_json,
                    result_json, decided_by, decided_at, created_at, updated_at
             FROM field_confirmations WHERE id = ?1",
            params![id],
            Self::row_to_field_confirmation,
        )
        .optional()
        .map_err(StoreError::from)
    }

    pub fn list_field_confirmations(
        &self,
        status: Option<&str>,
        limit: usize,
    ) -> Result<Vec<FieldConfirmationRecord>, StoreError> {
        let conn = self.locked();
        let limit = limit.clamp(1, 100) as i64;
        if let Some(status) = status {
            let mut statement = conn.prepare(
                "SELECT id, decision_cycle_id, cycle_no, status, created_by, reason, commands_json,
                        result_json, decided_by, decided_at, created_at, updated_at
                 FROM field_confirmations WHERE status = ?1
                 ORDER BY created_at DESC, id DESC LIMIT ?2",
            )?;
            let rows =
                statement.query_map(params![status, limit], Self::row_to_field_confirmation)?;
            rows.collect::<Result<Vec<_>, _>>()
                .map_err(StoreError::from)
        } else {
            let mut statement = conn.prepare(
                "SELECT id, decision_cycle_id, cycle_no, status, created_by, reason, commands_json,
                        result_json, decided_by, decided_at, created_at, updated_at
                 FROM field_confirmations ORDER BY created_at DESC, id DESC LIMIT ?1",
            )?;
            let rows = statement.query_map(params![limit], Self::row_to_field_confirmation)?;
            rows.collect::<Result<Vec<_>, _>>()
                .map_err(StoreError::from)
        }
    }

    /// Atomically move a pending confirmation to its terminal decision status.
    /// Returns `None` when the record does not exist or is no longer pending.
    pub fn decide_field_confirmation(
        &self,
        id: &str,
        status: &str,
        decided_by: &str,
        decided_at: i64,
        result_json: &str,
    ) -> Result<Option<FieldConfirmationRecord>, StoreError> {
        let conn = self.locked();
        let changed = conn.execute(
            "UPDATE field_confirmations
             SET status = ?2, decided_by = ?3, decided_at = ?4, result_json = ?5, updated_at = ?4
             WHERE id = ?1 AND status = 'pending'",
            params![id, status, decided_by, decided_at, result_json],
        )?;
        if changed == 0 {
            return Ok(None);
        }
        drop(conn);
        self.get_field_confirmation(id)
    }

    pub fn field_heartbeat(&self) -> Result<FieldHeartbeatRecord, StoreError> {
        let conn = self.locked();
        conn.query_row(
            "SELECT armed, decision_cycle_id, last_beat_at, timeout_seconds, updated_at
             FROM field_heartbeat WHERE id = 1",
            [],
            |row| {
                Ok(FieldHeartbeatRecord {
                    armed: row.get::<_, i64>(0)? != 0,
                    decision_cycle_id: row.get(1)?,
                    last_beat_at: row.get(2)?,
                    timeout_seconds: row.get(3)?,
                    updated_at: row.get(4)?,
                })
            },
        )
        .optional()
        .map(|value| value.unwrap_or_default())
        .map_err(StoreError::from)
    }

    pub fn arm_field_heartbeat(
        &self,
        decision_cycle_id: &str,
        timeout_seconds: i64,
        now: i64,
    ) -> Result<(), StoreError> {
        let conn = self.locked();
        conn.execute(
            "INSERT INTO field_heartbeat
             (id, armed, decision_cycle_id, last_beat_at, timeout_seconds, updated_at)
             VALUES (1, 1, ?1, ?2, ?3, ?2)
             ON CONFLICT(id) DO UPDATE SET
                 armed = 1,
                 decision_cycle_id = excluded.decision_cycle_id,
                 last_beat_at = excluded.last_beat_at,
                 timeout_seconds = excluded.timeout_seconds,
                 updated_at = excluded.updated_at",
            params![decision_cycle_id, now, timeout_seconds.max(1)],
        )?;
        Ok(())
    }

    pub fn touch_field_heartbeat(&self, now: i64) -> Result<bool, StoreError> {
        let conn = self.locked();
        let changed = conn.execute(
            "UPDATE field_heartbeat SET last_beat_at = ?1, updated_at = ?1 WHERE id = 1 AND armed = 1",
            params![now],
        )?;
        Ok(changed > 0)
    }

    pub fn disarm_field_heartbeat(
        &self,
        decision_cycle_id: &str,
        now: i64,
    ) -> Result<(), StoreError> {
        let conn = self.locked();
        conn.execute(
            "UPDATE field_heartbeat
             SET armed = 0, last_beat_at = ?2, updated_at = ?2
             WHERE id = 1 AND decision_cycle_id = ?1",
            params![decision_cycle_id, now],
        )?;
        Ok(())
    }

    /// Requeue experiments that were running when the process stopped. A
    /// cancel requested before the crash is honored instead of requeued.
    pub fn recover(&self) -> Result<(), StoreError> {
        let conn = self.locked();
        let now = now_unix();
        conn.execute(
            "UPDATE experiments
             SET status = 'cancelled', finished_at = ?1, updated_at = ?1
             WHERE status = 'running' AND cancel_requested = 1",
            params![now],
        )?;
        conn.execute(
            "UPDATE experiments
             SET status = 'queued', progress = 0, started_at = NULL, updated_at = ?1
             WHERE status = 'running' AND cancel_requested = 0",
            params![now],
        )?;
        conn.execute(
            "UPDATE decision_cycles
             SET status = 'failed', error = 'service restarted before the decision cycle completed', updated_at = ?1
             WHERE status = 'running'",
            params![now],
        )?;
        conn.execute(
            "UPDATE calibration_jobs
             SET status = 'cancelled', error = 'service restarted before calibration completed', updated_at = ?1, finished_at = ?1
             WHERE status = 'running' AND cancel_requested = 1",
            params![now],
        )?;
        conn.execute(
            "UPDATE calibration_jobs
             SET status = 'queued', started_at = NULL, updated_at = ?1
             WHERE status = 'running' AND cancel_requested = 0",
            params![now],
        )?;
        Ok(())
    }

    pub fn create(
        &self,
        id: &str,
        name: &str,
        model: &str,
        request_json: &str,
        idempotency_key_hash: Option<&str>,
        request_hash: &str,
    ) -> Result<CreateOutcome, StoreError> {
        let mut conn = self.locked();
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        if let Some(key_hash) = idempotency_key_hash {
            if let Some(existing) = find_by_idempotency(&tx, key_hash)? {
                if existing.request_hash.as_deref() == Some(request_hash) {
                    return Ok(CreateOutcome {
                        record: existing,
                        created: false,
                    });
                }
                return Err(StoreError::IdempotencyConflict);
            }
        }
        let active: i64 = tx.query_row(
            "SELECT COUNT(*) FROM experiments WHERE status IN ('queued', 'running')",
            [],
            |row| row.get(0),
        )?;
        if active as usize >= self.capacity {
            return Err(StoreError::QueueFull);
        }
        let now = now_unix();
        tx.execute(
            "INSERT INTO experiments
             (id, name, model, status, progress, cancel_requested, created_at, updated_at,
              request_json, idempotency_key_hash, request_hash)
             VALUES (?1, ?2, ?3, 'queued', 0.0, 0, ?4, ?4, ?5, ?6, ?7)",
            params![
                id,
                name,
                model,
                now,
                request_json,
                idempotency_key_hash,
                request_hash
            ],
        )?;
        let record = get_in_tx(&tx, id)?.expect("inserted experiment must exist");
        tx.commit()?;
        Ok(CreateOutcome {
            record,
            created: true,
        })
    }

    pub fn create_study(
        &self,
        id: &str,
        name: &str,
        spec_json: &str,
        children: &[StudyChildSpec],
        idempotency_key_hash: Option<&str>,
        request_hash: &str,
    ) -> Result<StudyOutcome, StoreError> {
        let mut conn = self.locked();
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        if let Some(key_hash) = idempotency_key_hash {
            if let Some(existing) = find_study_by_idempotency(&tx, key_hash)? {
                if existing.request_hash.as_deref() == Some(request_hash) {
                    let children = study_children_in_conn(&tx, &existing)?;
                    return Ok(StudyOutcome {
                        record: existing,
                        children,
                        created: false,
                    });
                }
                return Err(StoreError::IdempotencyConflict);
            }
        }
        let active: i64 = tx.query_row(
            "SELECT COUNT(*) FROM experiments WHERE status IN ('queued', 'running')",
            [],
            |row| row.get(0),
        )?;
        if (active as usize).saturating_add(children.len()) > self.capacity {
            return Err(StoreError::QueueFull);
        }
        let now = now_unix();
        tx.execute(
            "INSERT INTO studies
             (id, name, spec_json, child_ids_json, created_at, updated_at,
              idempotency_key_hash, request_hash)
             VALUES (?1, ?2, ?3, ?4, ?5, ?5, ?6, ?7)",
            params![
                id,
                name,
                spec_json,
                serde_json::to_string(
                    &children
                        .iter()
                        .map(|child| child.id.as_str())
                        .collect::<Vec<_>>()
                )
                .map_err(|error| StoreError::Sqlite(
                    rusqlite::Error::ToSqlConversionFailure(Box::new(error))
                ))?,
                now,
                idempotency_key_hash,
                request_hash,
            ],
        )?;
        for child in children {
            tx.execute(
                "INSERT INTO experiments
                 (id, name, model, status, progress, cancel_requested, created_at, updated_at,
                  request_json, idempotency_key_hash, request_hash)
                 VALUES (?1, ?2, ?3, 'queued', 0.0, 0, ?4, ?4, ?5, NULL, ?6)",
                params![
                    child.id,
                    child.name,
                    child.model,
                    now,
                    child.request_json,
                    request_hash
                ],
            )?;
        }
        let record = study_in_tx(&tx, id)?.expect("inserted study must exist");
        let children = study_children_in_conn(&tx, &record)?;
        tx.commit()?;
        Ok(StudyOutcome {
            record,
            children,
            created: true,
        })
    }

    pub fn get_study(&self, id: &str) -> Result<Option<StudyRecord>, StoreError> {
        let conn = self.locked();
        study_in_conn(&conn, id)
    }

    /// Keyset page ordered by `(created_at DESC, id DESC)`. Unlike an offset
    /// cursor, inserting a new experiment between pages cannot shift the page
    /// boundary and hide an older row.
    pub fn list_keyset(
        &self,
        status: Option<&str>,
        limit: usize,
        cursor: Option<(i64, &str)>,
    ) -> Result<(Vec<ExperimentRecord>, Option<String>), StoreError> {
        let conn = self.locked();
        let limit = limit.clamp(1, 100) as i64;
        let mut statement = if cursor.is_some() {
            if let Some(_status) = status {
                conn.prepare(
                    "SELECT id, name, model, status, progress, cancel_requested, created_at,
                            updated_at, request_json, error, result_json, samples_json,
                            idempotency_key_hash, request_hash
                     FROM experiments
                     WHERE status = ?1
                       AND (created_at < ?2 OR (created_at = ?2 AND id < ?3))
                     ORDER BY created_at DESC, id DESC LIMIT ?4",
                )?
            } else {
                conn.prepare(
                    "SELECT id, name, model, status, progress, cancel_requested, created_at,
                            updated_at, request_json, error, result_json, samples_json,
                            idempotency_key_hash, request_hash
                     FROM experiments
                     WHERE created_at < ?1 OR (created_at = ?1 AND id < ?2)
                     ORDER BY created_at DESC, id DESC LIMIT ?3",
                )?
            }
        } else if let Some(_status) = status {
            conn.prepare(
                "SELECT id, name, model, status, progress, cancel_requested, created_at,
                        updated_at, request_json, error, result_json, samples_json,
                        idempotency_key_hash, request_hash
                 FROM experiments WHERE status = ?1
                 ORDER BY created_at DESC, id DESC LIMIT ?2",
            )?
        } else {
            conn.prepare(
                "SELECT id, name, model, status, progress, cancel_requested, created_at,
                        updated_at, request_json, error, result_json, samples_json,
                        idempotency_key_hash, request_hash
                 FROM experiments
                 ORDER BY created_at DESC, id DESC LIMIT ?1",
            )?
        };
        let rows = match (status, cursor) {
            (Some(status), Some((created, id))) => statement
                .query_map(params![status, created, id, limit + 1], row_to_record)?
                .collect::<Result<Vec<_>, _>>()?,
            (None, Some((created, id))) => statement
                .query_map(params![created, id, limit + 1], row_to_record)?
                .collect::<Result<Vec<_>, _>>()?,
            (Some(status), None) => statement
                .query_map(params![status, limit + 1], row_to_record)?
                .collect::<Result<Vec<_>, _>>()?,
            (None, None) => statement
                .query_map(params![limit + 1], row_to_record)?
                .collect::<Result<Vec<_>, _>>()?,
        };
        let has_more = rows.len() > limit as usize;
        let records: Vec<_> = rows.into_iter().take(limit as usize).collect();
        let next = if has_more {
            records
                .last()
                .map(|record| format!("{}:{}", record.created_at, record.id))
        } else {
            None
        };
        Ok((records, next))
    }

    pub fn list_studies(&self, limit: usize) -> Result<Vec<StudyRecord>, StoreError> {
        let conn = self.locked();
        let limit = limit.clamp(1, 100) as i64;
        let mut statement = conn.prepare(
            "SELECT id, name, spec_json, child_ids_json, created_at, updated_at,
                    idempotency_key_hash, request_hash
             FROM studies ORDER BY created_at DESC, id DESC LIMIT ?1",
        )?;
        let rows = statement.query_map([limit], row_to_study)?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(StoreError::from)
    }

    pub fn list_studies_filtered(
        &self,
        status: Option<&str>,
        limit: usize,
    ) -> Result<Vec<StudyRecord>, StoreError> {
        let (records, _) = self.list_studies_keyset(status, limit, None)?;
        Ok(records)
    }

    /// Keyset page for studies, ordered by `(created_at DESC, id DESC)`. Status is
    /// derived from children, so the scan must load each candidate study before
    /// deciding whether it belongs to the filtered page.
    pub fn list_studies_keyset(
        &self,
        status: Option<&str>,
        limit: usize,
        cursor: Option<(i64, &str)>,
    ) -> Result<(Vec<StudyRecord>, Option<String>), StoreError> {
        let conn = self.locked();
        let limit = limit.clamp(1, 100);
        let mut statement = conn.prepare(
            "SELECT id, name, spec_json, child_ids_json, created_at, updated_at,
                    idempotency_key_hash, request_hash
             FROM studies ORDER BY created_at DESC, id DESC",
        )?;
        let rows = statement.query_map([], row_to_study)?;
        let mut records = Vec::new();
        let mut after_cursor = cursor.is_none();
        let mut has_more = false;
        for row in rows {
            let record = row?;
            if !after_cursor {
                let (created, id) = cursor.expect("cursor checked");
                if record.created_at < created
                    || (record.created_at == created && record.id.as_str() < id)
                {
                    after_cursor = true;
                } else {
                    continue;
                }
            }
            if let Some(status) = status {
                let children = study_children_in_conn(&conn, &record)?;
                if crate::study::study_status(&children) != status {
                    continue;
                }
            }
            if records.len() >= limit {
                has_more = true;
                break;
            }
            records.push(record);
        }
        let next = if has_more {
            records
                .last()
                .map(|record| format!("{}:{}", record.created_at, record.id))
        } else {
            None
        };
        Ok((records, next))
    }

    pub fn study_children(
        &self,
        record: &StudyRecord,
    ) -> Result<Vec<ExperimentRecord>, StoreError> {
        let conn = self.locked();
        study_children_in_conn(&conn, record)
    }

    /// Write a consistent SQLite snapshot with `VACUUM INTO`. The source
    /// connection is the same one used by the queue; callers should stop
    /// writes only if they need a byte-for-byte frozen file, not for this
    /// transactional snapshot.
    pub fn backup_to(&self, destination: &Path, overwrite: bool) -> Result<(), StoreError> {
        if destination.exists() && !overwrite {
            return Err(StoreError::BackupExists);
        }
        // Write to a sibling temp file first so a failed VACUUM never destroys
        // the previous backup. The rename at the end is atomic on the same
        // filesystem; the store lock is held only while the snapshot is made.
        let parent = destination.parent().unwrap_or_else(|| Path::new("."));
        let file_name = destination
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or(StoreError::InvalidBackupPath)?;
        let temp = parent.join(format!(
            ".{file_name}.aquapilot-backup-{}-{}.tmp",
            std::process::id(),
            uuid::Uuid::new_v4().simple()
        ));
        let path = temp
            .to_str()
            .ok_or(StoreError::InvalidBackupPath)?
            .replace('\'', "''");
        let result = (|| -> Result<(), StoreError> {
            {
                let conn = self.locked();
                conn.execute_batch(&format!("VACUUM INTO '{}';", path))?;
            }
            // Never publish a backup that SQLite itself considers corrupt.
            verify_sqlite_integrity(&temp)?;
            let rename_result = if overwrite {
                std::fs::rename(&temp, destination)
            } else {
                rename_noreplace(&temp, destination)
            };
            rename_result.map_err(|error| {
                if error.kind() == std::io::ErrorKind::AlreadyExists {
                    StoreError::BackupExists
                } else {
                    StoreError::Sqlite(rusqlite::Error::InvalidPath(error.to_string().into()))
                }
            })?;
            Ok(())
        })();
        if result.is_err() && temp.exists() {
            let _ = std::fs::remove_file(&temp);
        }
        result
    }

    pub fn get(&self, id: &str) -> Result<Option<ExperimentRecord>, StoreError> {
        let conn = self.locked();
        get_in_conn(&conn, id)
    }

    pub fn list(
        &self,
        status: Option<&str>,
        limit: usize,
        offset: usize,
    ) -> Result<(Vec<ExperimentRecord>, Option<String>), StoreError> {
        let conn = self.locked();
        let limit = limit.clamp(1, 100) as i64;
        let mut stmt = if let Some(_status) = status {
            conn.prepare(
                "SELECT id, name, model, status, progress, cancel_requested, created_at,
                        updated_at, request_json, error, result_json, samples_json,
                        idempotency_key_hash, request_hash
                 FROM experiments WHERE status = ?1
                 ORDER BY created_at DESC, id DESC LIMIT ?2 OFFSET ?3",
            )?
        } else {
            conn.prepare(
                "SELECT id, name, model, status, progress, cancel_requested, created_at,
                        updated_at, request_json, error, result_json, samples_json,
                        idempotency_key_hash, request_hash
                 FROM experiments
                 ORDER BY created_at DESC, id DESC LIMIT ?1 OFFSET ?2",
            )?
        };
        let rows = if let Some(status) = status {
            stmt.query_map(params![status, limit + 1, offset as i64], row_to_record)?
                .collect::<Result<Vec<_>, _>>()?
        } else {
            stmt.query_map(params![limit + 1, offset as i64], row_to_record)?
                .collect::<Result<Vec<_>, _>>()?
        };
        let has_more = rows.len() > limit as usize;
        let records: Vec<_> = rows.into_iter().take(limit as usize).collect();
        let next = if has_more {
            Some((offset + records.len()).to_string())
        } else {
            None
        };
        Ok((records, next))
    }

    pub fn claim_next(&self) -> Result<Option<ExperimentRecord>, StoreError> {
        let conn = self.locked();
        let now = now_unix();
        let candidate: Option<String> = conn
            .query_row(
                "SELECT id FROM experiments WHERE status = 'queued'
                 ORDER BY created_at ASC, id ASC LIMIT 1",
                [],
                |row| row.get(0),
            )
            .optional()?;
        let Some(id) = candidate else {
            return Ok(None);
        };
        let changed = conn.execute(
            "UPDATE experiments SET status = 'running', started_at = ?1, updated_at = ?1
             WHERE id = ?2 AND status = 'queued'",
            params![now, id],
        )?;
        if changed == 0 {
            return Ok(None);
        }
        get_in_conn(&conn, &id)
    }

    pub fn set_progress(&self, id: &str, progress: f64) -> Result<(), StoreError> {
        let conn = self.locked();
        conn.execute(
            "UPDATE experiments SET progress = ?1, updated_at = ?2
             WHERE id = ?3 AND status = 'running'",
            params![progress.clamp(0.0, 1.0), now_unix(), id],
        )?;
        Ok(())
    }

    /// Refresh the watchdog timestamp for a running experiment without
    /// changing progress. Called periodically from the run's cancel-check
    /// callback so long single-step models (ADM1, sludge line, coupled loop)
    /// are not misreported as stalled by `/api/health`.
    pub fn touch_running(&self, id: &str) -> Result<(), StoreError> {
        let conn = self.locked();
        conn.execute(
            "UPDATE experiments SET updated_at = ?1 WHERE id = ?2 AND status = 'running'",
            params![now_unix(), id],
        )?;
        Ok(())
    }

    /// Returns `true` when the result was committed. A concurrent cancel
    /// request wins over a late success and leaves the experiment `running`
    /// for `finish_cancelled` to close.
    pub fn finish_success(
        &self,
        id: &str,
        result_json: &str,
        samples_json: &str,
    ) -> Result<bool, StoreError> {
        let conn = self.locked();
        let now = now_unix();
        let changed = conn.execute(
            "UPDATE experiments
             SET status = 'succeeded', progress = 1, updated_at = ?1, finished_at = ?1,
                 result_json = ?2, samples_json = ?3, error = NULL
             WHERE id = ?4 AND status = 'running' AND cancel_requested = 0",
            params![now, result_json, samples_json, id],
        )?;
        Ok(changed != 0)
    }

    pub fn finish_failure(&self, id: &str, error: &str) -> Result<(), StoreError> {
        let conn = self.locked();
        let now = now_unix();
        conn.execute(
            "UPDATE experiments
             SET status = 'failed', updated_at = ?1, finished_at = ?1, error = ?2
             WHERE id = ?3 AND status = 'running'",
            params![now, error, id],
        )?;
        Ok(())
    }

    pub fn finish_cancelled(&self, id: &str) -> Result<(), StoreError> {
        let conn = self.locked();
        let now = now_unix();
        conn.execute(
            "UPDATE experiments
             SET status = 'cancelled', updated_at = ?1, finished_at = ?1, error = NULL
             WHERE id = ?2 AND status = 'running'",
            params![now, id],
        )?;
        Ok(())
    }

    pub fn cancel(&self, id: &str) -> Result<CancelOutcome, StoreError> {
        let conn = self.locked();
        let now = now_unix();
        // One conditional UPDATE closes the read-then-write race between a
        // queued experiment being claimed by the worker and a cancel request.
        let changed = conn.execute(
            "UPDATE experiments
             SET cancel_requested = 1,
                 status = CASE WHEN status = 'queued' THEN 'cancelled' ELSE status END,
                 updated_at = ?1,
                 finished_at = CASE WHEN status = 'queued' THEN ?1 ELSE finished_at END
             WHERE id = ?2 AND status IN ('queued', 'running')",
            params![now, id],
        )?;
        if changed == 0 {
            let status: Option<String> = conn
                .query_row(
                    "SELECT status FROM experiments WHERE id = ?1",
                    params![id],
                    |row| row.get(0),
                )
                .optional()?;
            return Ok(match status.as_deref() {
                None => CancelOutcome::NotFound,
                Some("queued") | Some("running") => CancelOutcome::CancelRequested,
                Some(_) => CancelOutcome::Terminal,
            });
        }
        let status: String = conn.query_row(
            "SELECT status FROM experiments WHERE id = ?1",
            params![id],
            |row| row.get(0),
        )?;
        Ok(match status.as_str() {
            "cancelled" => CancelOutcome::Cancelled,
            "running" => CancelOutcome::CancelRequested,
            _ => CancelOutcome::Terminal,
        })
    }

    pub fn is_cancel_requested(&self, id: &str) -> Result<bool, StoreError> {
        let conn = self.locked();
        let value: Option<i64> = conn
            .query_row(
                "SELECT cancel_requested FROM experiments WHERE id = ?1",
                params![id],
                |row| row.get(0),
            )
            .optional()?;
        Ok(value.unwrap_or(0) != 0)
    }

    pub fn study_count(&self) -> Result<usize, StoreError> {
        let conn = self.locked();
        let count: i64 = conn.query_row("SELECT COUNT(*) FROM studies", [], |row| row.get(0))?;
        Ok(count as usize)
    }

    pub fn active_count(&self) -> Result<usize, StoreError> {
        let conn = self.locked();
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM experiments WHERE status IN ('queued', 'running')",
            [],
            |row| row.get(0),
        )?;
        Ok(count as usize)
    }

    // ------------------------------------------------------------------
    // Asset registry / maintenance / operational interlock persistence
    // ------------------------------------------------------------------

    pub fn list_assets(&self) -> Result<Vec<AssetRecord>, StoreError> {
        let conn = self.locked();
        let mut statement = conn.prepare(
            "SELECT id, name, kind, point_id, control, status, health_pct, runtime_hours,
                    fault_code, fault_latched, maintenance_due_hours, last_service_runtime_hours,
                    critical, backup_for, failover_active, created_at, updated_at, design_life_hours, calendar_due_days,
                    last_service_at, pre_esd_status, pre_esd_failover_active
             FROM assets ORDER BY id",
        )?;
        let rows = statement.query_map([], row_to_asset)?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(StoreError::from)
    }

    pub fn get_asset(&self, id: &str) -> Result<Option<AssetRecord>, StoreError> {
        let conn = self.locked();
        conn.query_row(
            "SELECT id, name, kind, point_id, control, status, health_pct, runtime_hours,
                    fault_code, fault_latched, maintenance_due_hours, last_service_runtime_hours,
                    critical, backup_for, failover_active, created_at, updated_at, design_life_hours, calendar_due_days,
                    last_service_at, pre_esd_status, pre_esd_failover_active
             FROM assets WHERE id = ?1",
            params![id],
            row_to_asset,
        )
        .optional()
        .map_err(StoreError::from)
    }

    /// Returns true when a new asset row was inserted; a duplicate id is false.
    pub fn insert_asset(&self, record: &AssetRecord) -> Result<bool, StoreError> {
        let conn = self.locked();
        let changed = conn.execute(
            "INSERT OR IGNORE INTO assets
                (id, name, kind, point_id, control, status, health_pct, runtime_hours,
                 fault_code, fault_latched, maintenance_due_hours, last_service_runtime_hours,
                 critical, backup_for, failover_active, design_life_hours, calendar_due_days,
                 last_service_at, pre_esd_status, pre_esd_failover_active, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22)",
            params![
                record.id,
                record.name,
                record.kind,
                record.point_id,
                record.control,
                record.status,
                record.health_pct,
                record.runtime_hours,
                record.fault_code,
                if record.fault_latched { 1_i64 } else { 0_i64 },
                record.maintenance_due_hours,
                record.last_service_runtime_hours,
                if record.critical { 1_i64 } else { 0_i64 },
                record.backup_for,
                if record.failover_active { 1_i64 } else { 0_i64 },
                record.design_life_hours,
                record.calendar_due_days,
                record.last_service_at,
                record.pre_esd_status,
                if record.pre_esd_failover_active { 1_i64 } else { 0_i64 },
                record.created_at,
                record.updated_at,
            ],
        )?;
        Ok(changed > 0)
    }

    pub fn update_asset(&self, record: &AssetRecord) -> Result<bool, StoreError> {
        let conn = self.locked();
        let changed = conn.execute(
            "UPDATE assets SET
                name = ?2, kind = ?3, point_id = ?4, control = ?5, status = ?6,
                health_pct = ?7, runtime_hours = ?8, fault_code = ?9,
                fault_latched = ?10, maintenance_due_hours = ?11,
                last_service_runtime_hours = ?12, critical = ?13,
                backup_for = ?14, failover_active = ?15,
                design_life_hours = ?16, calendar_due_days = ?17,
                last_service_at = ?18, pre_esd_status = ?19,
                pre_esd_failover_active = ?20, updated_at = ?21
             WHERE id = ?1",
            params![
                record.id,
                record.name,
                record.kind,
                record.point_id,
                record.control,
                record.status,
                record.health_pct,
                record.runtime_hours,
                record.fault_code,
                if record.fault_latched { 1_i64 } else { 0_i64 },
                record.maintenance_due_hours,
                record.last_service_runtime_hours,
                if record.critical { 1_i64 } else { 0_i64 },
                record.backup_for,
                if record.failover_active { 1_i64 } else { 0_i64 },
                record.design_life_hours,
                record.calendar_due_days,
                record.last_service_at,
                record.pre_esd_status,
                if record.pre_esd_failover_active {
                    1_i64
                } else {
                    0_i64
                },
                record.updated_at,
            ],
        )?;
        Ok(changed > 0)
    }

    pub fn list_asset_orders(
        &self,
        asset_id: Option<&str>,
        status: Option<&str>,
        limit: usize,
    ) -> Result<Vec<MaintenanceOrderRecord>, StoreError> {
        let conn = self.locked();
        let mut sql = String::from(
            "SELECT id, asset_id, title, status, trigger_kind, due_runtime_hours, notes,
                    created_by, completed_by, created_at, updated_at,
                    priority, assignee, planned_hours, started_at, completed_at, cancelled_at, cancel_reason
             FROM maintenance_orders WHERE 1 = 1",
        );
        let mut values: Vec<rusqlite::types::Value> = Vec::new();
        if let Some(asset_id) = asset_id.filter(|value| !value.trim().is_empty()) {
            sql.push_str(" AND asset_id = ?");
            values.push(asset_id.to_owned().into());
        }
        if let Some(status) = status.filter(|value| !value.trim().is_empty() && *value != "all") {
            sql.push_str(" AND status = ?");
            values.push(status.to_owned().into());
        }
        sql.push_str(" ORDER BY created_at DESC, id DESC LIMIT ?");
        values.push((limit.clamp(1, 100) as i64).into());
        let mut statement = conn.prepare(&sql)?;
        let rows = statement.query_map(rusqlite::params_from_iter(values.iter()), row_to_order)?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(StoreError::from)
    }

    pub fn open_asset_orders(
        &self,
        asset_id: &str,
    ) -> Result<Vec<MaintenanceOrderRecord>, StoreError> {
        let conn = self.locked();
        let mut statement = conn.prepare(
            "SELECT id, asset_id, title, status, trigger_kind, due_runtime_hours, notes,
                    created_by, completed_by, created_at, updated_at,
                    priority, assignee, planned_hours, started_at, completed_at, cancelled_at, cancel_reason
             FROM maintenance_orders
             WHERE asset_id = ?1 AND status IN ('open', 'in_progress')
             ORDER BY created_at ASC, id ASC",
        )?;
        let rows = statement.query_map(params![asset_id], row_to_order)?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(StoreError::from)
    }

    pub fn get_maintenance_order(
        &self,
        id: &str,
    ) -> Result<Option<MaintenanceOrderRecord>, StoreError> {
        let conn = self.locked();
        conn.query_row(
            "SELECT id, asset_id, title, status, trigger_kind, due_runtime_hours, notes,
                    created_by, completed_by, created_at, updated_at,
                    priority, assignee, planned_hours, started_at, completed_at, cancelled_at, cancel_reason
             FROM maintenance_orders WHERE id = ?1",
            params![id],
            row_to_order,
        )
        .optional()
        .map_err(StoreError::from)
    }

    pub fn insert_maintenance_order(
        &self,
        record: &MaintenanceOrderRecord,
    ) -> Result<(), StoreError> {
        let conn = self.locked();
        conn.execute(
            "INSERT INTO maintenance_orders
                (id, asset_id, title, status, trigger_kind, due_runtime_hours, notes,
                 created_by, completed_by, priority, assignee, planned_hours, started_at,
                 completed_at, cancelled_at, cancel_reason, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)",
            params![
                record.id,
                record.asset_id,
                record.title,
                record.status,
                record.trigger_kind,
                record.due_runtime_hours,
                record.notes,
                record.created_by,
                record.completed_by,
                record.priority,
                record.assignee,
                record.planned_hours,
                record.started_at,
                record.completed_at,
                record.cancelled_at,
                record.cancel_reason,
                record.created_at,
                record.updated_at,
            ],
        )?;
        Ok(())
    }

    pub fn complete_asset_orders(
        &self,
        asset_id: &str,
        actor: &str,
        now: i64,
    ) -> Result<usize, StoreError> {
        let conn = self.locked();
        let changed = conn.execute(
            "UPDATE maintenance_orders
             SET status = 'completed', completed_by = ?1, completed_at = ?2, updated_at = ?2
             WHERE asset_id = ?3 AND status IN ('open', 'in_progress')",
            params![actor, now, asset_id],
        )?;
        Ok(changed)
    }

    /// Move an `open` order to `in_progress`; returns None when it is missing or
    /// was not open. Optional assignee replaces the current assignee when set.
    pub fn start_maintenance_order(
        &self,
        id: &str,
        assignee: Option<&str>,
        now: i64,
    ) -> Result<Option<MaintenanceOrderRecord>, StoreError> {
        let conn = self.locked();
        let changed = conn.execute(
            "UPDATE maintenance_orders
             SET status = 'in_progress', started_at = ?2, updated_at = ?2,
                 assignee = CASE WHEN ?3 != '' THEN ?3 ELSE assignee END
             WHERE id = ?1 AND status = 'open'",
            params![id, now, assignee.unwrap_or("")],
        )?;
        if changed == 0 {
            return Ok(None);
        }
        conn.query_row(
            "SELECT id, asset_id, title, status, trigger_kind, due_runtime_hours, notes,
                    created_by, completed_by, created_at, updated_at,
                    priority, assignee, planned_hours, started_at, completed_at, cancelled_at, cancel_reason
             FROM maintenance_orders WHERE id = ?1",
            params![id],
            row_to_order,
        )
        .optional()
        .map_err(StoreError::from)
    }

    /// Cancel an `open` order; returns None when it is missing or not open.
    pub fn cancel_maintenance_order(
        &self,
        id: &str,
        now: i64,
        reason: &str,
    ) -> Result<Option<MaintenanceOrderRecord>, StoreError> {
        let conn = self.locked();
        let changed = conn.execute(
            "UPDATE maintenance_orders
             SET status = 'cancelled', cancelled_at = ?2, updated_at = ?2, cancel_reason = ?3
             WHERE id = ?1 AND status = 'open'",
            params![id, now, reason],
        )?;
        if changed == 0 {
            return Ok(None);
        }
        conn.query_row(
            "SELECT id, asset_id, title, status, trigger_kind, due_runtime_hours, notes,
                    created_by, completed_by, created_at, updated_at,
                    priority, assignee, planned_hours, started_at, completed_at, cancelled_at, cancel_reason
             FROM maintenance_orders WHERE id = ?1",
            params![id],
            row_to_order,
        )
        .optional()
        .map_err(StoreError::from)
    }

    /// Complete one non-terminal order; returns the updated row or None when it
    /// did not exist / was already terminal.
    pub fn complete_maintenance_order(
        &self,
        id: &str,
        actor: &str,
        now: i64,
        note: &str,
    ) -> Result<Option<MaintenanceOrderRecord>, StoreError> {
        let conn = self.locked();
        let changed = conn.execute(
            "UPDATE maintenance_orders
             SET status = 'completed', completed_by = ?1, completed_at = ?2, updated_at = ?2,
                 notes = CASE WHEN ?3 != '' THEN ?3 ELSE notes END
             WHERE id = ?4 AND status IN ('open', 'in_progress')",
            params![actor, now, note, id],
        )?;
        if changed == 0 {
            return Ok(None);
        }
        conn.query_row(
            "SELECT id, asset_id, title, status, trigger_kind, due_runtime_hours, notes,
                    created_by, completed_by, created_at, updated_at,
                    priority, assignee, planned_hours, started_at, completed_at, cancelled_at, cancel_reason
             FROM maintenance_orders WHERE id = ?1",
            params![id],
            row_to_order,
        )
        .optional()
        .map_err(StoreError::from)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn complete_maintenance_order_with_parts(
        &self,
        id: &str,
        actor: &str,
        now: i64,
        note: &str,
        uses: &[(String, f64)],
        reason: &str,
    ) -> Result<Option<(MaintenanceOrderRecord, SpareConsumption)>, StoreError> {
        if uses.is_empty() {
            let updated = self.complete_maintenance_order(id, actor, now, note)?;
            return Ok(updated.map(|order| (order, Vec::new())));
        }
        let mut conn = self.locked();
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let existing = tx
            .query_row(
                "SELECT id, asset_id, title, status, trigger_kind, due_runtime_hours, notes,
                        created_by, completed_by, created_at, updated_at,
                    priority, assignee, planned_hours, started_at, completed_at, cancelled_at, cancel_reason
                 FROM maintenance_orders WHERE id = ?1",
                params![id],
                row_to_order,
            )
            .optional()?;
        let Some(existing) = existing else {
            return Ok(None);
        };
        if existing.status != "open" && existing.status != "in_progress" {
            return Ok(None);
        }
        let mut consumed = Vec::with_capacity(uses.len());
        for (part_id, quantity) in uses {
            let mut part = tx
                .query_row(
                    "SELECT id, name, sku, unit, on_hand, min_quantity, location, asset_id, created_at, updated_at
                     FROM spare_parts WHERE id = ?1",
                    params![part_id],
                    row_to_spare_part,
                )
                .optional()?
                .ok_or_else(|| StoreError::SparePartNotFound(part_id.clone()))?;
            let next = part.on_hand - quantity;
            if !next.is_finite() || next < 0.0 {
                return Err(StoreError::SparePartInsufficient {
                    part_id: part_id.clone(),
                    requested: *quantity,
                    available: part.on_hand,
                });
            }
            part.on_hand = next;
            part.updated_at = now;
            tx.execute(
                "UPDATE spare_parts SET on_hand = ?2, updated_at = ?3 WHERE id = ?1",
                params![part.id, part.on_hand, part.updated_at],
            )?;
            tx.execute(
                "INSERT INTO spare_movements (part_id, at, delta, balance_after, reason, order_id, actor)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![part.id, now, -quantity, part.on_hand, reason, id, actor],
            )?;
            let movement = SpareMovementRecord {
                id: tx.last_insert_rowid(),
                part_id: part.id.clone(),
                at: now,
                delta: -quantity,
                balance_after: part.on_hand,
                reason: reason.to_owned(),
                order_id: Some(id.to_owned()),
                actor: actor.to_owned(),
            };
            tx.execute(
                "INSERT INTO order_part_usage (order_id, part_id, quantity)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(order_id, part_id) DO UPDATE SET quantity = quantity + excluded.quantity",
                params![id, part.id, quantity],
            )?;
            consumed.push((part, movement));
        }
        let changed = tx.execute(
            "UPDATE maintenance_orders
             SET status = 'completed', completed_by = ?1, completed_at = ?2, updated_at = ?2,
                 notes = CASE WHEN ?3 != '' THEN ?3 ELSE notes END
             WHERE id = ?4 AND status IN ('open', 'in_progress')",
            params![actor, now, note, id],
        )?;
        if changed == 0 {
            return Ok(None);
        }
        let updated = tx
            .query_row(
                "SELECT id, asset_id, title, status, trigger_kind, due_runtime_hours, notes,
                        created_by, completed_by, created_at, updated_at,
                    priority, assignee, planned_hours, started_at, completed_at, cancelled_at, cancel_reason
                 FROM maintenance_orders WHERE id = ?1",
                params![id],
                row_to_order,
            )
            .optional()?;
        tx.commit()?;
        Ok(updated.map(|order| (order, consumed)))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn append_asset_event(
        &self,
        asset_id: &str,
        at: i64,
        kind: &str,
        from_status: Option<&str>,
        to_status: Option<&str>,
        detail: &str,
        actor: &str,
    ) -> Result<AssetEventRecord, StoreError> {
        let conn = self.locked();
        conn.execute(
            "INSERT INTO asset_events (asset_id, at, kind, from_status, to_status, detail, actor)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![asset_id, at, kind, from_status, to_status, detail, actor],
        )?;
        Ok(AssetEventRecord {
            id: conn.last_insert_rowid(),
            asset_id: asset_id.to_owned(),
            at,
            kind: kind.to_owned(),
            from_status: from_status.map(str::to_owned),
            to_status: to_status.map(str::to_owned),
            detail: detail.to_owned(),
            actor: actor.to_owned(),
        })
    }

    pub fn list_asset_events(
        &self,
        asset_id: &str,
        limit: usize,
    ) -> Result<Vec<AssetEventRecord>, StoreError> {
        let conn = self.locked();
        let mut statement = conn.prepare(
            "SELECT id, asset_id, at, kind, from_status, to_status, detail, actor
             FROM asset_events WHERE asset_id = ?1 ORDER BY id DESC LIMIT ?2",
        )?;
        let rows = statement.query_map(params![asset_id, limit.clamp(1, 100) as i64], |row| {
            Ok(AssetEventRecord {
                id: row.get(0)?,
                asset_id: row.get(1)?,
                at: row.get(2)?,
                kind: row.get(3)?,
                from_status: row.get(4)?,
                to_status: row.get(5)?,
                detail: row.get(6)?,
                actor: row.get(7)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(StoreError::from)
    }

    /// Assets whose operational state must block a field write to any of the
    /// supplied gateway points (fault / maintenance / esd_tripped).
    pub fn blocking_assets_for_points(
        &self,
        points: &[String],
    ) -> Result<Vec<BlockingAssetRecord>, StoreError> {
        if points.is_empty() {
            return Ok(Vec::new());
        }
        let conn = self.locked();
        let placeholders = std::iter::repeat_n("?", points.len())
            .collect::<Vec<_>>()
            .join(",");
        let sql = format!(
            "SELECT a.id, a.name, a.status, a.point_id, a.fault_code FROM assets a
             WHERE a.status IN ('fault', 'maintenance', 'esd_tripped')
               AND a.point_id != '' AND a.point_id IN ({placeholders})
               AND (
                   a.status = 'esd_tripped'
                   OR NOT EXISTS (
                       SELECT 1 FROM assets r
                       WHERE r.point_id = a.point_id AND r.id != a.id
                         AND r.status = 'running' AND r.health_pct >= 50.0
                   )
               )
             ORDER BY a.id"
        );
        let mut statement = conn.prepare(&sql)?;
        let rows = statement.query_map(rusqlite::params_from_iter(points.iter()), |row| {
            Ok(BlockingAssetRecord {
                id: row.get(0)?,
                name: row.get(1)?,
                status: row.get(2)?,
                point_id: row.get(3)?,
                fault_code: row.get(4)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(StoreError::from)
    }

    pub fn list_asset_events_ascending(
        &self,
        asset_id: &str,
    ) -> Result<Vec<AssetEventRecord>, StoreError> {
        let conn = self.locked();
        let mut statement = conn.prepare(
            "SELECT id, asset_id, at, kind, from_status, to_status, detail, actor
             FROM asset_events WHERE asset_id = ?1 ORDER BY id ASC",
        )?;
        let rows = statement.query_map(params![asset_id], |row| {
            Ok(AssetEventRecord {
                id: row.get(0)?,
                asset_id: row.get(1)?,
                at: row.get(2)?,
                kind: row.get(3)?,
                from_status: row.get(4)?,
                to_status: row.get(5)?,
                detail: row.get(6)?,
                actor: row.get(7)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(StoreError::from)
    }

    // ------------------------------------------------------------------
    // Spare parts inventory / stock movements
    // ------------------------------------------------------------------

    pub fn list_spare_parts(&self) -> Result<Vec<SparePartRecord>, StoreError> {
        let conn = self.locked();
        let mut statement = conn.prepare(
            "SELECT id, name, sku, unit, on_hand, min_quantity, location, asset_id, created_at, updated_at
             FROM spare_parts ORDER BY id",
        )?;
        let rows = statement.query_map([], row_to_spare_part)?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(StoreError::from)
    }

    pub fn get_spare_part(&self, id: &str) -> Result<Option<SparePartRecord>, StoreError> {
        let conn = self.locked();
        conn.query_row(
            "SELECT id, name, sku, unit, on_hand, min_quantity, location, asset_id, created_at, updated_at
             FROM spare_parts WHERE id = ?1",
            params![id],
            row_to_spare_part,
        )
        .optional()
        .map_err(StoreError::from)
    }

    pub fn insert_spare_part(&self, record: &SparePartRecord) -> Result<bool, StoreError> {
        let conn = self.locked();
        let changed = conn.execute(
            "INSERT OR IGNORE INTO spare_parts
                (id, name, sku, unit, on_hand, min_quantity, location, asset_id, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                record.id,
                record.name,
                record.sku,
                record.unit,
                record.on_hand,
                record.min_quantity,
                record.location,
                record.asset_id,
                record.created_at,
                record.updated_at,
            ],
        )?;
        Ok(changed > 0)
    }

    pub fn update_spare_part(&self, record: &SparePartRecord) -> Result<bool, StoreError> {
        let conn = self.locked();
        let changed = conn.execute(
            "UPDATE spare_parts SET
                name = ?2, sku = ?3, unit = ?4, on_hand = ?5, min_quantity = ?6,
                location = ?7, asset_id = ?8, updated_at = ?9
             WHERE id = ?1",
            params![
                record.id,
                record.name,
                record.sku,
                record.unit,
                record.on_hand,
                record.min_quantity,
                record.location,
                record.asset_id,
                record.updated_at,
            ],
        )?;
        Ok(changed > 0)
    }

    pub fn list_spare_movements(
        &self,
        part_id: &str,
        limit: usize,
    ) -> Result<Vec<SpareMovementRecord>, StoreError> {
        let conn = self.locked();
        let mut statement = conn.prepare(
            "SELECT id, part_id, at, delta, balance_after, reason, order_id, actor
             FROM spare_movements WHERE part_id = ?1 ORDER BY id DESC LIMIT ?2",
        )?;
        let rows = statement.query_map(params![part_id, limit.clamp(1, 100) as i64], |row| {
            Ok(SpareMovementRecord {
                id: row.get(0)?,
                part_id: row.get(1)?,
                at: row.get(2)?,
                delta: row.get(3)?,
                balance_after: row.get(4)?,
                reason: row.get(5)?,
                order_id: row.get(6)?,
                actor: row.get(7)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(StoreError::from)
    }

    /// Atomically adjust stock by `delta` (positive receive, negative issue) and
    /// append a movement row. Rejects negative balances.
    #[allow(clippy::too_many_arguments)]
    pub fn adjust_spare_part(
        &self,
        id: &str,
        delta: f64,
        reason: &str,
        order_id: Option<&str>,
        actor: &str,
        now: i64,
    ) -> Result<(SparePartRecord, SpareMovementRecord), StoreError> {
        let mut conn = self.locked();
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut part = tx
            .query_row(
                "SELECT id, name, sku, unit, on_hand, min_quantity, location, asset_id, created_at, updated_at
                 FROM spare_parts WHERE id = ?1",
                params![id],
                row_to_spare_part,
            )
            .optional()?
            .ok_or_else(|| StoreError::SparePartNotFound(id.to_owned()))?;
        let next = part.on_hand + delta;
        if !next.is_finite() || next < 0.0 {
            return Err(StoreError::SparePartInsufficient {
                part_id: id.to_owned(),
                requested: (-delta).max(0.0),
                available: part.on_hand,
            });
        }
        part.on_hand = next;
        part.updated_at = now;
        tx.execute(
            "UPDATE spare_parts SET on_hand = ?2, updated_at = ?3 WHERE id = ?1",
            params![part.id, part.on_hand, part.updated_at],
        )?;
        tx.execute(
            "INSERT INTO spare_movements (part_id, at, delta, balance_after, reason, order_id, actor)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![part.id, now, delta, part.on_hand, reason, order_id, actor],
        )?;
        let movement = SpareMovementRecord {
            id: tx.last_insert_rowid(),
            part_id: part.id.clone(),
            at: now,
            delta,
            balance_after: part.on_hand,
            reason: reason.to_owned(),
            order_id: order_id.map(str::to_owned),
            actor: actor.to_owned(),
        };
        tx.commit()?;
        Ok((part, movement))
    }

    /// Atomically consume multiple spare parts for a completed maintenance order.
    /// Any missing part or insufficient stock rolls back the whole batch.
    pub fn consume_spare_parts(
        &self,
        order_id: &str,
        uses: &[(String, f64)],
        reason: &str,
        actor: &str,
        now: i64,
    ) -> Result<Vec<(SparePartRecord, SpareMovementRecord)>, StoreError> {
        if uses.is_empty() {
            return Ok(Vec::new());
        }
        let mut conn = self.locked();
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut consumed = Vec::with_capacity(uses.len());
        for (part_id, quantity) in uses {
            let mut part = tx
                .query_row(
                    "SELECT id, name, sku, unit, on_hand, min_quantity, location, asset_id, created_at, updated_at
                     FROM spare_parts WHERE id = ?1",
                    params![part_id],
                    row_to_spare_part,
                )
                .optional()?
                .ok_or_else(|| StoreError::SparePartNotFound(part_id.clone()))?;
            let next = part.on_hand - quantity;
            if !next.is_finite() || next < 0.0 {
                return Err(StoreError::SparePartInsufficient {
                    part_id: part_id.clone(),
                    requested: *quantity,
                    available: part.on_hand,
                });
            }
            part.on_hand = next;
            part.updated_at = now;
            tx.execute(
                "UPDATE spare_parts SET on_hand = ?2, updated_at = ?3 WHERE id = ?1",
                params![part.id, part.on_hand, part.updated_at],
            )?;
            tx.execute(
                "INSERT INTO spare_movements (part_id, at, delta, balance_after, reason, order_id, actor)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![part.id, now, -quantity, part.on_hand, reason, order_id, actor],
            )?;
            let movement = SpareMovementRecord {
                id: tx.last_insert_rowid(),
                part_id: part.id.clone(),
                at: now,
                delta: -quantity,
                balance_after: part.on_hand,
                reason: reason.to_owned(),
                order_id: Some(order_id.to_owned()),
                actor: actor.to_owned(),
            };
            tx.execute(
                "INSERT INTO order_part_usage (order_id, part_id, quantity)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(order_id, part_id) DO UPDATE SET quantity = quantity + excluded.quantity",
                params![order_id, part.id, quantity],
            )?;
            consumed.push((part, movement));
        }
        tx.commit()?;
        Ok(consumed)
    }
}

fn row_to_asset(row: &rusqlite::Row<'_>) -> rusqlite::Result<AssetRecord> {
    Ok(AssetRecord {
        id: row.get(0)?,
        name: row.get(1)?,
        kind: row.get(2)?,
        point_id: row.get(3)?,
        control: row.get(4)?,
        status: row.get(5)?,
        health_pct: row.get(6)?,
        runtime_hours: row.get(7)?,
        fault_code: row.get(8)?,
        fault_latched: row.get::<_, i64>(9)? != 0,
        maintenance_due_hours: row.get(10)?,
        last_service_runtime_hours: row.get(11)?,
        critical: row.get::<_, i64>(12)? != 0,
        backup_for: row.get(13)?,
        failover_active: row.get::<_, i64>(14)? != 0,
        created_at: row.get(15)?,
        updated_at: row.get(16)?,
        design_life_hours: row.get(17)?,
        calendar_due_days: row.get(18)?,
        last_service_at: row.get(19)?,
        pre_esd_status: row.get(20)?,
        pre_esd_failover_active: row.get::<_, i64>(21)? != 0,
    })
}

fn row_to_spare_part(row: &rusqlite::Row<'_>) -> rusqlite::Result<SparePartRecord> {
    Ok(SparePartRecord {
        id: row.get(0)?,
        name: row.get(1)?,
        sku: row.get(2)?,
        unit: row.get(3)?,
        on_hand: row.get(4)?,
        min_quantity: row.get(5)?,
        location: row.get(6)?,
        asset_id: row.get(7)?,
        created_at: row.get(8)?,
        updated_at: row.get(9)?,
    })
}

/// Forward-only SQLite migration for asset tables created by earlier releases.
/// v0.2.15 databases lack `backup_for` / `failover_active`; add them in place
/// without touching existing rows or audit history.
fn ml_run_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<MlRunRecord> {
    Ok(MlRunRecord {
        id: row.get(0)?,
        name: row.get(1)?,
        dataset_id: row.get(2)?,
        model_name: row.get(3)?,
        model_kind: row.get(4)?,
        status: row.get(5)?,
        target: row.get(6)?,
        features_json: row.get(7)?,
        split_json: row.get(8)?,
        params_json: row.get(9)?,
        metrics_json: row.get(10)?,
        curve_json: row.get(11)?,
        predictions_json: row.get(12)?,
        importance_json: row.get(13)?,
        artifact_json: row.get(14)?,
        report_md: row.get(15)?,
        error: row.get(16)?,
        stage: row.get(17)?,
        created_at: row.get(18)?,
        started_at: row.get(19)?,
        finished_at: row.get(20)?,
        actor: row.get(21)?,
    })
}

fn workflow_run_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<WorkflowRunRecord> {
    Ok(WorkflowRunRecord {
        id: row.get(0)?,
        workflow_id: row.get(1)?,
        workflow_name: row.get(2)?,
        status: row.get(3)?,
        definition_json: row.get(4)?,
        params_json: row.get(5)?,
        node_results_json: row.get(6)?,
        result_json: row.get(7)?,
        error: row.get(8)?,
        created_at: row.get(9)?,
        started_at: row.get(10)?,
        finished_at: row.get(11)?,
        actor: row.get(12)?,
    })
}

fn migrate_asset_columns(conn: &Connection) -> Result<(), StoreError> {
    let mut statement = conn.prepare("PRAGMA table_info(assets)")?;
    let existing = statement
        .query_map([], |row| row.get::<_, String>(1))?
        .collect::<Result<Vec<_>, _>>()?;
    drop(statement);
    if !existing.iter().any(|name| name == "backup_for") {
        conn.execute(
            "ALTER TABLE assets ADD COLUMN backup_for TEXT NOT NULL DEFAULT ''",
            [],
        )?;
    }
    if !existing.iter().any(|name| name == "failover_active") {
        conn.execute(
            "ALTER TABLE assets ADD COLUMN failover_active INTEGER NOT NULL DEFAULT 0",
            [],
        )?;
    }
    for (column, ddl) in [
        (
            "design_life_hours",
            "ALTER TABLE assets ADD COLUMN design_life_hours REAL NOT NULL DEFAULT 40000.0",
        ),
        (
            "calendar_due_days",
            "ALTER TABLE assets ADD COLUMN calendar_due_days REAL NOT NULL DEFAULT 90.0",
        ),
        (
            "last_service_at",
            "ALTER TABLE assets ADD COLUMN last_service_at INTEGER NOT NULL DEFAULT 0",
        ),
        (
            "pre_esd_status",
            "ALTER TABLE assets ADD COLUMN pre_esd_status TEXT NOT NULL DEFAULT ''",
        ),
        (
            "pre_esd_failover_active",
            "ALTER TABLE assets ADD COLUMN pre_esd_failover_active INTEGER NOT NULL DEFAULT 0",
        ),
    ] {
        if !existing.iter().any(|name| name == column) {
            conn.execute(ddl, [])?;
        }
    }
    conn.execute(
        "UPDATE assets SET last_service_at = created_at WHERE last_service_at = 0",
        [],
    )?;
    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_assets_backup_for
         ON assets(backup_for) WHERE backup_for != ''",
        [],
    )?;
    let mut order_statement = conn.prepare("PRAGMA table_info(maintenance_orders)")?;
    let order_existing = order_statement
        .query_map([], |row| row.get::<_, String>(1))?
        .collect::<Result<Vec<_>, _>>()?;
    drop(order_statement);
    for (column, ddl) in [
        (
            "priority",
            "ALTER TABLE maintenance_orders ADD COLUMN priority TEXT NOT NULL DEFAULT 'normal'",
        ),
        (
            "assignee",
            "ALTER TABLE maintenance_orders ADD COLUMN assignee TEXT NOT NULL DEFAULT ''",
        ),
        (
            "planned_hours",
            "ALTER TABLE maintenance_orders ADD COLUMN planned_hours REAL NOT NULL DEFAULT 24.0",
        ),
        (
            "started_at",
            "ALTER TABLE maintenance_orders ADD COLUMN started_at INTEGER",
        ),
        (
            "completed_at",
            "ALTER TABLE maintenance_orders ADD COLUMN completed_at INTEGER",
        ),
        (
            "cancelled_at",
            "ALTER TABLE maintenance_orders ADD COLUMN cancelled_at INTEGER",
        ),
        (
            "cancel_reason",
            "ALTER TABLE maintenance_orders ADD COLUMN cancel_reason TEXT NOT NULL DEFAULT ''",
        ),
    ] {
        if !order_existing.iter().any(|name| name == column) {
            conn.execute(ddl, [])?;
        }
    }
    Ok(())
}

fn row_to_order(row: &rusqlite::Row<'_>) -> rusqlite::Result<MaintenanceOrderRecord> {
    Ok(MaintenanceOrderRecord {
        id: row.get(0)?,
        asset_id: row.get(1)?,
        title: row.get(2)?,
        status: row.get(3)?,
        trigger_kind: row.get(4)?,
        due_runtime_hours: row.get(5)?,
        notes: row.get(6)?,
        created_by: row.get(7)?,
        completed_by: row.get(8)?,
        created_at: row.get(9)?,
        updated_at: row.get(10)?,
        priority: row.get(11)?,
        assignee: row.get(12)?,
        planned_hours: row.get(13)?,
        started_at: row.get(14)?,
        completed_at: row.get(15)?,
        cancelled_at: row.get(16)?,
        cancel_reason: row.get(17)?,
    })
}

fn find_by_idempotency(
    tx: &Transaction<'_>,
    key_hash: &str,
) -> Result<Option<ExperimentRecord>, StoreError> {
    tx.query_row(
        "SELECT id, name, model, status, progress, cancel_requested, created_at,
                updated_at, request_json, error, result_json, samples_json,
                idempotency_key_hash, request_hash
         FROM experiments WHERE idempotency_key_hash = ?1",
        params![key_hash],
        row_to_record,
    )
    .optional()
    .map_err(StoreError::from)
}

fn find_study_by_idempotency(
    tx: &Transaction<'_>,
    key_hash: &str,
) -> Result<Option<StudyRecord>, StoreError> {
    let record = tx
        .query_row(
            "SELECT id, name, spec_json, child_ids_json, created_at, updated_at,
                    idempotency_key_hash, request_hash
             FROM studies WHERE idempotency_key_hash = ?1",
            params![key_hash],
            row_to_study,
        )
        .optional()?;
    Ok(record)
}

fn study_in_conn(conn: &Connection, id: &str) -> Result<Option<StudyRecord>, StoreError> {
    let record = conn
        .query_row(
            "SELECT id, name, spec_json, child_ids_json, created_at, updated_at,
                    idempotency_key_hash, request_hash
             FROM studies WHERE id = ?1",
            params![id],
            row_to_study,
        )
        .optional()?;
    Ok(record)
}

fn study_in_tx(tx: &Transaction<'_>, id: &str) -> Result<Option<StudyRecord>, StoreError> {
    let record = tx
        .query_row(
            "SELECT id, name, spec_json, child_ids_json, created_at, updated_at,
                    idempotency_key_hash, request_hash
             FROM studies WHERE id = ?1",
            params![id],
            row_to_study,
        )
        .optional()?;
    Ok(record)
}

fn study_children_in_conn(
    conn: &Connection,
    record: &StudyRecord,
) -> Result<Vec<ExperimentRecord>, StoreError> {
    // A study that references a child row which no longer exists is corrupt.
    // Returning an empty/partial list here would quietly turn data loss into
    // "empty" or "partial" study status and a plausible-looking report.
    let spec: serde_json::Value = serde_json::from_str(&record.spec_json)
        .map_err(|error| StoreError::Corrupt(format!("study spec_json: {error}")))?;
    if !spec.is_object() {
        return Err(StoreError::Corrupt(format!(
            "study {} spec_json is not an object",
            record.id
        )));
    }
    let ids: Vec<String> = serde_json::from_str(&record.child_ids_json)
        .map_err(|error| StoreError::Corrupt(format!("study child_ids_json: {error}")))?;
    if ids.is_empty() {
        return Err(StoreError::Corrupt(format!(
            "study {} has no child experiments",
            record.id
        )));
    }
    let mut children = Vec::with_capacity(ids.len());
    let mut seen = std::collections::HashSet::new();
    for id in ids {
        if !seen.insert(id.clone()) {
            return Err(StoreError::Corrupt(format!(
                "study {} lists child {id} more than once",
                record.id
            )));
        }
        let child = get_in_conn(conn, &id)?.ok_or_else(|| {
            StoreError::Corrupt(format!("study {} references missing child {id}", record.id))
        })?;
        children.push(child);
    }
    Ok(children)
}

fn row_to_study(row: &rusqlite::Row<'_>) -> rusqlite::Result<StudyRecord> {
    Ok(StudyRecord {
        id: row.get(0)?,
        name: row.get(1)?,
        spec_json: row.get(2)?,
        child_ids_json: row.get(3)?,
        created_at: row.get(4)?,
        updated_at: row.get(5)?,
        idempotency_key_hash: row.get(6)?,
        request_hash: row.get(7)?,
    })
}

fn get_in_conn(conn: &Connection, id: &str) -> Result<Option<ExperimentRecord>, StoreError> {
    conn.query_row(
        "SELECT id, name, model, status, progress, cancel_requested, created_at,
                updated_at, request_json, error, result_json, samples_json,
                idempotency_key_hash, request_hash
         FROM experiments WHERE id = ?1",
        params![id],
        row_to_record,
    )
    .optional()
    .map_err(StoreError::from)
}

fn get_in_tx(tx: &Transaction<'_>, id: &str) -> Result<Option<ExperimentRecord>, StoreError> {
    tx.query_row(
        "SELECT id, name, model, status, progress, cancel_requested, created_at,
                updated_at, request_json, error, result_json, samples_json,
                idempotency_key_hash, request_hash
         FROM experiments WHERE id = ?1",
        params![id],
        row_to_record,
    )
    .optional()
    .map_err(StoreError::from)
}

fn row_to_decision_cycle(row: &rusqlite::Row<'_>) -> rusqlite::Result<DecisionCycleRecord> {
    Ok(DecisionCycleRecord {
        id: row.get(0)?,
        name: row.get(1)?,
        mode: row.get(2)?,
        status: row.get(3)?,
        provider: row.get(4)?,
        model: row.get(5)?,
        degraded: row.get::<_, i64>(6)? != 0,
        cycles_requested: row.get(7)?,
        cycles_completed: row.get(8)?,
        request_json: row.get(9)?,
        summary_json: row.get(10)?,
        error: row.get(11)?,
        created_at: row.get(12)?,
        updated_at: row.get(13)?,
    })
}

fn row_to_record(row: &rusqlite::Row<'_>) -> rusqlite::Result<ExperimentRecord> {
    Ok(ExperimentRecord {
        id: row.get(0)?,
        name: row.get(1)?,
        model: row.get(2)?,
        status: row.get(3)?,
        progress: row.get(4)?,
        cancel_requested: row.get::<_, i64>(5)? != 0,
        created_at: row.get(6)?,
        updated_at: row.get(7)?,
        request_json: row.get(8)?,
        error: row.get(9)?,
        result_json: row.get(10)?,
        samples_json: row.get(11)?,
        idempotency_key_hash: row.get(12)?,
        request_hash: row.get(13)?,
    })
}

fn is_terminal_job_status(status: &str) -> bool {
    matches!(status, "succeeded" | "failed" | "cancelled")
}

fn dataset_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<DatasetRecord> {
    Ok(DatasetRecord {
        id: row.get(0)?,
        name: row.get(1)?,
        created_at: row.get(2)?,
        row_count: row.get(3)?,
        schema_json: row.get(4)?,
        qc_json: row.get(5)?,
        csv_text: row.get(6)?,
    })
}

fn calibration_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<CalibrationJobRecord> {
    Ok(CalibrationJobRecord {
        id: row.get(0)?,
        name: row.get(1)?,
        status: row.get(2)?,
        dataset_id: row.get(3)?,
        request_json: row.get(4)?,
        result_json: row.get(5)?,
        error: row.get(6)?,
        cancel_requested: row.get::<_, i64>(7)? != 0,
        created_at: row.get(8)?,
        updated_at: row.get(9)?,
        started_at: row.get(10)?,
        finished_at: row.get(11)?,
    })
}

fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs() as i64)
}

fn user_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<UserRecord> {
    Ok(UserRecord {
        id: row.get(0)?,
        username: row.get(1)?,
        email: row.get(2)?,
        password_hash: row.get(3)?,
        role: row.get(4)?,
        email_verified: row.get::<_, i64>(5)? != 0,
        created_at: row.get(6)?,
        last_login_at: row.get(7)?,
    })
}

impl Store {
    /// Insert a local user account. Uniqueness is checked inside an IMMEDIATE
    /// transaction so two concurrent registrations cannot both win the same
    /// username/email even on a shared SQLite file.
    pub fn create_user(
        &self,
        id: &str,
        username: &str,
        email: &str,
        password_hash: &str,
        role: &str,
    ) -> Result<UserRecord, StoreError> {
        let mut conn = self.locked();
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let existing_username: Option<String> = tx
            .query_row(
                "SELECT id FROM users WHERE username = ?1 COLLATE NOCASE",
                [username],
                |row| row.get(0),
            )
            .optional()?;
        if existing_username.is_some() {
            return Err(StoreError::UsernameTaken);
        }
        let existing_email: Option<String> = tx
            .query_row(
                "SELECT id FROM users WHERE email = ?1 COLLATE NOCASE",
                [email],
                |row| row.get(0),
            )
            .optional()?;
        if existing_email.is_some() {
            return Err(StoreError::EmailTaken);
        }
        let now = unix_now();
        tx.execute(
            "INSERT INTO users (id, username, email, password_hash, role, email_verified, created_at, last_login_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6, NULL)",
            params![id, username, email, password_hash, role, now],
        )?;
        tx.commit()?;
        Ok(UserRecord {
            id: id.to_owned(),
            username: username.to_owned(),
            email: email.to_owned(),
            password_hash: password_hash.to_owned(),
            role: role.to_owned(),
            email_verified: false,
            created_at: now,
            last_login_at: None,
        })
    }

    pub fn find_user_by_identifier(
        &self,
        identifier: &str,
    ) -> Result<Option<UserRecord>, StoreError> {
        let conn = self.locked();
        Ok(conn
            .query_row(
                "SELECT id, username, email, password_hash, role, email_verified, created_at, last_login_at
                 FROM users
                 WHERE username = ?1 COLLATE NOCASE OR email = ?1 COLLATE NOCASE
                 LIMIT 1",
                [identifier],
                user_from_row,
            )
            .optional()?)
    }

    pub fn create_user_session(
        &self,
        token_hash: &str,
        user_id: &str,
        expires_at: i64,
    ) -> Result<(), StoreError> {
        let conn = self.locked();
        let now = unix_now();
        conn.execute("DELETE FROM user_sessions WHERE expires_at <= ?1", [now])?;
        conn.execute(
            "INSERT INTO user_sessions (token_hash, user_id, created_at, expires_at)
             VALUES (?1, ?2, ?3, ?4)",
            params![token_hash, user_id, now, expires_at],
        )?;
        Ok(())
    }

    pub fn user_by_session(
        &self,
        token_hash: &str,
        now: i64,
    ) -> Result<Option<UserRecord>, StoreError> {
        let conn = self.locked();
        Ok(conn
            .query_row(
                "SELECT u.id, u.username, u.email, u.password_hash, u.role, u.email_verified, u.created_at, u.last_login_at
                 FROM user_sessions s
                 JOIN users u ON u.id = s.user_id
                 WHERE s.token_hash = ?1 AND s.expires_at > ?2
                 LIMIT 1",
                params![token_hash, now],
                user_from_row,
            )
            .optional()?)
    }

    pub fn delete_user_session(&self, token_hash: &str) -> Result<bool, StoreError> {
        let conn = self.locked();
        let changed = conn.execute(
            "DELETE FROM user_sessions WHERE token_hash = ?1",
            [token_hash],
        )?;
        Ok(changed > 0)
    }

    pub fn touch_last_login(&self, user_id: &str, now: i64) -> Result<(), StoreError> {
        let conn = self.locked();
        conn.execute(
            "UPDATE users SET last_login_at = ?1 WHERE id = ?2",
            params![now, user_id],
        )?;
        Ok(())
    }
}

pub fn to_api_error(error: StoreError) -> ApiError {
    match error {
        StoreError::QueueFull => ApiError::queue_full(),
        StoreError::IdempotencyConflict => ApiError::idempotency_conflict(),
        StoreError::Sqlite(err) => {
            tracing::error!(error = %err, "sqlite store failure");
            ApiError::internal("SQLITE_ERROR", "persistence failure")
        }
        StoreError::BackupExists | StoreError::InvalidBackupPath => {
            ApiError::internal("BACKUP_ERROR", "backup path is invalid")
        }
        StoreError::BackupIntegrityFailed(detail) => {
            tracing::error!(detail = %detail, "backup failed SQLite integrity check");
            ApiError::internal("BACKUP_INTEGRITY_FAILED", "backup integrity check failed")
        }
        StoreError::Corrupt(detail) => {
            tracing::error!(detail = %detail, "stored data failed integrity check");
            ApiError::internal("STORE_CORRUPT", "stored data failed integrity check")
        }
        StoreError::DecisionCycleBusy => ApiError::conflict(
            "DECISION_CYCLE_BUSY",
            "another AI decision cycle is already running",
        ),
        StoreError::SparePartNotFound(part_id) => ApiError::not_found_with_code(
            "SPARE_PART_NOT_FOUND",
            format!("spare part {part_id} does not exist"),
        ),
        StoreError::SparePartInsufficient {
            part_id,
            requested,
            available,
        } => ApiError::conflict(
            "SPARE_PART_INSUFFICIENT",
            format!(
                "spare part {part_id} has insufficient stock: requested {requested}, available {available}"
            ),
        ),
        StoreError::UsernameTaken => ApiError::conflict(
            "USERNAME_TAKEN",
            "该账号名已被注册，请换一个账号名或直接登录。",
        ),
        StoreError::EmailTaken => ApiError::conflict(
            "EMAIL_TAKEN",
            "该邮箱已注册，请直接登录或更换邮箱。",
        ),
    }
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or_default()
}

fn option_number(value: Option<f64>) -> String {
    value.map_or_else(|| "-".to_owned(), |number| number.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> Store {
        Store::in_memory(2).expect("store")
    }

    #[test]
    fn create_and_get_roundtrip() {
        let store = store();
        let outcome = store
            .create(
                "exp-1",
                "run-1",
                "asm1",
                "{\"model\":\"asm1\"}",
                None,
                "body-hash",
            )
            .expect("create");
        assert!(outcome.created);
        let loaded = store.get("exp-1").expect("get").expect("record");
        assert_eq!(loaded.status, "queued");
        assert_eq!(loaded.name, "run-1");
    }

    #[test]
    fn study_children_fail_closed_when_spec_or_children_are_corrupt() {
        let store = Store::in_memory(4).expect("store");
        store
            .create_study(
                "study-corrupt",
                "corrupt",
                "{}",
                &[StudyChildSpec {
                    id: "child".to_owned(),
                    name: "child".to_owned(),
                    model: "asm1".to_owned(),
                    request_json: "{}".to_owned(),
                }],
                None,
                "hash",
            )
            .expect("study");
        {
            let conn = store.locked();
            conn.execute(
                "UPDATE studies SET spec_json = 'not json' WHERE id = 'study-corrupt'",
                [],
            )
            .expect("corrupt spec");
        }
        let record = store
            .get_study("study-corrupt")
            .expect("get")
            .expect("record");
        assert!(matches!(
            store.study_children(&record),
            Err(StoreError::Corrupt(_))
        ));

        {
            let conn = store.locked();
            conn.execute(
                "UPDATE studies SET spec_json = '{}', child_ids_json = '[]' WHERE id = 'study-corrupt'",
                [],
            )
            .expect("empty children");
        }
        let record = store
            .get_study("study-corrupt")
            .expect("get")
            .expect("record");
        assert!(matches!(
            store.study_children(&record),
            Err(StoreError::Corrupt(_))
        ));

        {
            let conn = store.locked();
            conn.execute(
                "UPDATE studies SET child_ids_json = '[\"missing\"]' WHERE id = 'study-corrupt'",
                [],
            )
            .expect("missing child");
        }
        let record = store
            .get_study("study-corrupt")
            .expect("get")
            .expect("record");
        assert!(matches!(
            store.study_children(&record),
            Err(StoreError::Corrupt(_))
        ));
    }

    #[test]
    fn study_status_filter_scans_past_the_latest_page() {
        let store = Store::in_memory(10).expect("store");
        let child = |id: &str| StudyChildSpec {
            id: id.to_owned(),
            name: id.to_owned(),
            model: "asm1".to_owned(),
            request_json: "{}".to_owned(),
        };
        store
            .create_study(
                "study-a-old",
                "old",
                "{}",
                &[child("old-child")],
                None,
                "hash-old",
            )
            .expect("old study");
        let old = store.claim_next().expect("claim").expect("old child");
        store
            .finish_success(&old.id, "{}", "[]")
            .expect("finish old");
        store
            .create_study(
                "study-b-new",
                "new",
                "{}",
                &[child("new-child")],
                None,
                "hash-new",
            )
            .expect("new study");

        assert_eq!(store.list_studies(1).expect("latest").len(), 1);
        assert_eq!(
            store
                .list_studies(1)
                .expect("latest")
                .first()
                .map(|record| record.id.as_str()),
            Some("study-b-new")
        );
        let succeeded = store
            .list_studies_filtered(Some("succeeded"), 1)
            .expect("succeeded");
        assert_eq!(
            succeeded.first().map(|record| record.id.as_str()),
            Some("study-a-old")
        );
        let queued = store
            .list_studies_filtered(Some("queued"), 1)
            .expect("queued");
        assert_eq!(
            queued.first().map(|record| record.id.as_str()),
            Some("study-b-new")
        );
        let (first, cursor) = store
            .list_studies_keyset(None, 1, None)
            .expect("first study page");
        assert_eq!(
            first.first().map(|record| record.id.as_str()),
            Some("study-b-new")
        );
        let cursor = cursor.expect("second study page exists");
        let (created, id) = cursor.split_once(':').expect("study cursor shape");
        let (second, next) = store
            .list_studies_keyset(None, 1, Some((created.parse().expect("created"), id)))
            .expect("second study page");
        assert_eq!(
            second.first().map(|record| record.id.as_str()),
            Some("study-a-old")
        );
        assert!(next.is_none());
    }

    #[test]
    fn keyset_pagination_does_not_skip_when_new_rows_arrive() {
        let store = Store::in_memory(4).expect("store");
        for id in ["a", "b", "c"] {
            store
                .create(id, id, "asm1", "{}", None, "hash")
                .expect("create");
        }
        let (first, cursor) = store.list_keyset(None, 2, None).expect("first page");
        assert_eq!(first.len(), 2);
        let cursor = cursor.expect("second page exists");
        let (created, id) = cursor.split_once(':').expect("cursor shape");
        // Insert a newer row between pages. Offset pagination would shift and
        // repeat one of the first-page rows; keyset must not.
        store
            .create("d-new", "d-new", "asm1", "{}", None, "hash2")
            .expect("create");
        let (second, next) = store
            .list_keyset(None, 2, Some((created.parse().expect("created"), id)))
            .expect("second page");
        assert_eq!(second.len(), 1);
        assert!(next.is_none());
        assert!(!second
            .iter()
            .any(|record| first.iter().any(|first| first.id == record.id)));
    }

    #[test]
    fn idempotent_replay_and_conflict() {
        let store = store();
        let first = store
            .create(
                "exp-1",
                "run-1",
                "asm1",
                "body-a",
                Some("key-hash"),
                "hash-a",
            )
            .expect("first");
        assert!(first.created);
        let replay = store
            .create(
                "exp-2",
                "run-1",
                "asm1",
                "body-a",
                Some("key-hash"),
                "hash-a",
            )
            .expect("replay");
        assert!(!replay.created);
        assert_eq!(replay.record.id, "exp-1");
        let conflict = store.create(
            "exp-2",
            "run-1",
            "asm1",
            "body-b",
            Some("key-hash"),
            "hash-b",
        );
        assert!(matches!(conflict, Err(StoreError::IdempotencyConflict)));
    }

    #[test]
    fn queue_full_is_explicit() {
        let store = store();
        store
            .create("exp-1", "run-1", "asm1", "body", None, "hash-1")
            .expect("first");
        store
            .create("exp-2", "run-2", "asm1", "body", None, "hash-2")
            .expect("second");
        let full = store.create("exp-3", "run-3", "asm1", "body", None, "hash-3");
        assert!(matches!(full, Err(StoreError::QueueFull)));
    }

    #[test]
    fn queued_cancel_and_claim() {
        let store = store();
        store
            .create("exp-1", "run-1", "asm1", "body", None, "hash-1")
            .expect("create");
        assert_eq!(
            store.cancel("exp-1").expect("cancel"),
            CancelOutcome::Cancelled
        );
        assert!(store.claim_next().expect("claim").is_none());
    }

    #[test]
    fn backup_is_a_consistent_sqlite_snapshot() {
        let dir =
            std::env::temp_dir().join(format!("aquapilot-store-backup-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("dir");
        let source = dir.join("source.sqlite");
        let backup = dir.join("backup.sqlite");
        {
            let store = Store::open(&source, 2).expect("open");
            store
                .create("exp-1", "run-1", "asm1", "body", None, "hash-1")
                .expect("create");
        }
        let read_only = Store::open_read_only(&source).expect("read-only open");
        assert!(read_only.backup_to(&backup, false).is_ok());
        verify_sqlite_integrity(&backup).expect("backup passes integrity_check");
        let restored = Store::open(&backup, 1).expect("open backup");
        let record = restored
            .get("exp-1")
            .expect("get")
            .expect("record in backup");
        assert_eq!(record.name, "run-1");
        assert!(read_only.backup_to(&backup, false).is_err());
        assert!(read_only.backup_to(&backup, true).is_ok());
        for suffix in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(dir.join(format!("source.sqlite{suffix}")));
            let _ = std::fs::remove_file(dir.join(format!("backup.sqlite{suffix}")));
        }
        let _ = std::fs::remove_dir(&dir);
    }

    #[test]
    fn sqlite_connections_use_busy_timeout_and_reject_corrupt_files() {
        let store = Store::in_memory(1).expect("store");
        let conn = store.locked();
        let timeout: i64 = conn
            .query_row("PRAGMA busy_timeout;", [], |row| row.get(0))
            .expect("busy_timeout");
        assert_eq!(timeout, 5_000);
        drop(conn);

        let dir =
            std::env::temp_dir().join(format!("aquapilot-store-corrupt-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("dir");
        let bad = dir.join("bad.sqlite");
        std::fs::write(&bad, b"not a sqlite database").expect("write bad");
        assert!(verify_sqlite_integrity(&bad).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn read_only_backup_does_not_create_service_schema() {
        let dir = std::env::temp_dir().join(format!("aquapilot-store-ro-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("dir");
        let source = dir.join("foreign.sqlite");
        let backup = dir.join("foreign-backup.sqlite");
        {
            let conn = Connection::open(&source).expect("open foreign");
            conn.execute_batch("CREATE TABLE sentinel (id INTEGER PRIMARY KEY);")
                .expect("create sentinel");
        }
        let read_only = Store::open_read_only(&source).expect("read-only open");
        read_only.backup_to(&backup, false).expect("backup");
        let conn = Connection::open(&source).expect("reopen foreign");
        let tables: Vec<String> = conn
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
            .expect("prepare")
            .query_map([], |row| row.get(0))
            .expect("query")
            .collect::<Result<_, _>>()
            .expect("tables");
        assert_eq!(tables, vec!["sentinel".to_owned()]);
        for suffix in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(dir.join(format!("foreign.sqlite{suffix}")));
            let _ = std::fs::remove_file(dir.join(format!("foreign-backup.sqlite{suffix}")));
        }
        let _ = std::fs::remove_dir(&dir);
    }

    #[test]
    fn recover_requeues_interrupted_file_backed_work() {
        let path = std::env::temp_dir().join(format!(
            "aquapilot-store-recovery-{}.sqlite",
            uuid::Uuid::new_v4()
        ));
        {
            let store = Store::open(&path, 2).expect("open");
            store
                .create("exp-1", "run-1", "asm1", "body", None, "hash-1")
                .expect("create");
            let claimed = store.claim_next().expect("claim").expect("running");
            assert_eq!(claimed.status, "running");
        }
        {
            let store = Store::open(&path, 2).expect("reopen");
            store.recover().expect("recover");
            let loaded = store.get("exp-1").expect("get").expect("record");
            assert_eq!(loaded.status, "queued");
            assert_eq!(loaded.progress, 0.0);
        }
        for suffix in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{}", path.display(), suffix));
        }
    }

    #[test]
    fn recover_requeues_running_and_honors_cancel() {
        let store = store();
        store
            .create("exp-1", "run-1", "asm1", "body", None, "hash-1")
            .expect("create");
        let _ = store.claim_next().expect("claim");
        store.cancel("exp-1").expect("cancel running");
        store.recover().expect("recover");
        let loaded = store.get("exp-1").expect("get").expect("record");
        assert_eq!(loaded.status, "cancelled");
    }

    #[test]
    fn decision_cycle_roundtrip_blocks_concurrent_and_recovers_running() {
        let store = store();
        let now = now_unix();
        let record = DecisionCycleRecord {
            id: "cycle-1".to_owned(),
            name: "loop".to_owned(),
            mode: "auto".to_owned(),
            status: "running".to_owned(),
            provider: "local-policy".to_owned(),
            model: "deterministic-v1".to_owned(),
            degraded: false,
            cycles_requested: 24,
            cycles_completed: 0,
            request_json: "{}".to_owned(),
            summary_json: None,
            error: None,
            created_at: now,
            updated_at: now,
        };
        store.create_decision_cycle(&record).expect("create cycle");
        assert!(matches!(
            store.create_decision_cycle(&DecisionCycleRecord {
                id: "cycle-2".to_owned(),
                ..record.clone()
            }),
            Err(StoreError::DecisionCycleBusy)
        ));
        let step = store
            .append_decision_step(
                "cycle-1",
                1,
                "observe",
                "ok",
                None,
                Some("{}"),
                Some("observed"),
            )
            .expect("append step");
        assert_eq!(step.cycle_index, 1);
        store
            .update_decision_cycle(
                "cycle-1",
                "succeeded",
                24,
                true,
                None,
                None,
                Some("{\"cycles_completed\":24}"),
                None,
            )
            .expect("finish");
        let loaded = store
            .get_decision_cycle("cycle-1")
            .expect("get")
            .expect("exists");
        assert_eq!(loaded.status, "succeeded");
        assert_eq!(loaded.cycles_completed, 24);
        assert!(loaded.degraded);
        assert_eq!(store.list_decision_cycles(10).expect("list").len(), 1);
        assert_eq!(
            store.list_decision_steps("cycle-1").expect("steps").len(),
            1
        );

        let running = DecisionCycleRecord {
            id: "cycle-running".to_owned(),
            status: "running".to_owned(),
            cycles_completed: 3,
            ..record
        };
        store
            .create_decision_cycle(&running)
            .expect("running cycle");
        store.recover().expect("recover");
        let recovered = store
            .get_decision_cycle("cycle-running")
            .expect("get")
            .expect("exists");
        assert_eq!(recovered.status, "failed");
        assert!(recovered
            .error
            .as_deref()
            .unwrap_or("")
            .contains("service restarted"));
    }

    #[test]
    fn audit_records_form_a_hash_chain() {
        let store = store();
        let first = store
            .append_audit(
                "industrial.write",
                "op-1",
                "influent.flow",
                Some(1000.0),
                Some(1500.0),
                "test",
            )
            .expect("first audit");
        let second = store
            .append_audit(
                "industrial.write",
                "op-1",
                "aerobic.do",
                Some(2.0),
                Some(3.0),
                "test",
            )
            .expect("second audit");
        assert_eq!(first.seq, 1);
        assert_eq!(second.seq, 2);
        assert_eq!(second.previous_hash, first.hash);
        assert_ne!(first.hash, second.hash);
        let listed = store.list_audit(10).expect("list");
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[0].seq, 2);
        assert_eq!(listed[0].new_value, Some(3.0));
    }

    #[test]
    fn migrates_v0215_asset_table_preserving_existing_rows() {
        let dir = std::env::temp_dir().join(format!("aquapilot-migrate-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        let db = dir.join("old.sqlite");
        {
            let conn = Connection::open(&db).expect("legacy open");
            conn.execute_batch(
                "CREATE TABLE assets (
                    id TEXT PRIMARY KEY, name TEXT NOT NULL, kind TEXT NOT NULL,
                    point_id TEXT NOT NULL DEFAULT '', control TEXT NOT NULL DEFAULT '',
                    status TEXT NOT NULL DEFAULT 'running', health_pct REAL NOT NULL DEFAULT 100.0,
                    runtime_hours REAL NOT NULL DEFAULT 0.0, fault_code TEXT,
                    fault_latched INTEGER NOT NULL DEFAULT 0, maintenance_due_hours REAL NOT NULL DEFAULT 500.0,
                    last_service_runtime_hours REAL NOT NULL DEFAULT 0.0, critical INTEGER NOT NULL DEFAULT 1,
                    created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL
                );
                INSERT INTO assets (id, name, kind, point_id, control, status, health_pct, runtime_hours, critical, created_at, updated_at)
                VALUES ('legacy-pump', '历史泵', 'pump', 'clarifier.ras', 'ras_ratio', 'running', 97.0, 123.5, 1, 1, 1);
                CREATE TABLE maintenance_orders (
                    id TEXT PRIMARY KEY, asset_id TEXT NOT NULL, title TEXT NOT NULL,
                    status TEXT NOT NULL DEFAULT 'open', trigger_kind TEXT NOT NULL DEFAULT 'manual',
                    due_runtime_hours REAL, notes TEXT NOT NULL DEFAULT '', created_by TEXT NOT NULL,
                    completed_by TEXT, created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL
                );
                INSERT INTO maintenance_orders (id, asset_id, title, status, trigger_kind, notes, created_by, created_at, updated_at)
                VALUES ('legacy-order', 'legacy-pump', '历史工单', 'open', 'manual', 'old', 'ops', 1, 1);",
            )
            .expect("legacy schema");
        }
        let store = Store::open(&db, 2).expect("open and migrate");
        let legacy = store.get_asset("legacy-pump").expect("get").expect("row");
        assert_eq!(legacy.name, "历史泵");
        assert_eq!(legacy.runtime_hours, 123.5);
        assert_eq!(legacy.health_pct, 97.0);
        assert_eq!(legacy.backup_for, "");
        assert!(!legacy.failover_active);
        assert_eq!(legacy.design_life_hours, 40000.0);
        assert_eq!(legacy.calendar_due_days, 90.0);
        assert_eq!(legacy.last_service_at, 1);
        assert_eq!(legacy.pre_esd_status, "");
        assert!(!legacy.pre_esd_failover_active);
        let order = store
            .get_maintenance_order("legacy-order")
            .expect("order")
            .expect("legacy order");
        assert_eq!(order.status, "open");
        assert_eq!(order.priority, "normal");
        assert_eq!(order.assignee, "");
        assert_eq!(order.planned_hours, 24.0);
        assert!(order.started_at.is_none());
        assert!(order.completed_at.is_none());
        assert!(order.cancelled_at.is_none());
        assert_eq!(order.cancel_reason, "");
        assert_eq!(store.list_assets().expect("assets").len(), 6);
        assert_eq!(store.list_spare_parts().expect("parts").len(), 4);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod synchronous_config_tests {
    use super::*;

    #[test]
    fn sqlite_synchronous_mode_accepts_full_extra_and_falls_back_to_normal() {
        assert_eq!(sqlite_synchronous_pragma_value(Some("normal")), "NORMAL");
        assert_eq!(sqlite_synchronous_pragma_value(Some(" FULL ")), "FULL");
        assert_eq!(sqlite_synchronous_pragma_value(Some("Extra")), "EXTRA");
        assert_eq!(sqlite_synchronous_pragma_value(Some("bogus")), "NORMAL");
        assert_eq!(sqlite_synchronous_pragma_value(None), "NORMAL");
    }
}
