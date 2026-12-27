//! Real OPC UA client session for read-only telemetry.
//!
//! This module deliberately uses the OPC UA binary protocol through the
//! `async-opcua` client: GetEndpoints, OpenSecureChannel, CreateSession,
//! ActivateSession and Read. A TCP connect alone is never reported as a
//! session.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::str::FromStr;
use std::sync::Arc;
use std::time::Duration;

use opcua::client::transport::TcpConnector;
use opcua::client::{
    ClientBuilder, ClientEndpoint, ClientUserToken, DataChangeCallback, MonitoredItem,
    SessionEventLoop,
};
use opcua::crypto::SecurityPolicy;
use opcua::types::{
    AttributeId, BrowseDescription, BrowseDirection, BrowseResultMask, DataValue, ExtensionObject,
    MessageSecurityMode, MonitoredItemCreateRequest, MonitoringMode, MonitoringParameters, NodeId,
    NumericRange, ReadValueId, ReferenceDescription, StatusCode, TimestampsToReturn, Variant,
    WriteValue,
};
use serde_json::{json, Value};
use tokio::sync::mpsc;

#[derive(Debug, Clone)]
pub enum OpcuaEvent {
    Connected,
    SubscriptionReady {
        items: usize,
        publishing_interval_ms: u64,
    },
    Readings(Vec<Value>),
}

struct Connection {
    session: Arc<opcua::client::Session>,
    event_loop: tokio::task::JoinHandle<StatusCode>,
}

impl Drop for Connection {
    fn drop(&mut self) {
        self.event_loop.abort();
    }
}

#[derive(Debug, Clone)]
struct Mapping {
    point_id: String,
    node_id: NodeId,
    scale: f64,
    offset: f64,
}

#[derive(Debug, Clone)]
struct SubscriptionItem {
    mapping: Mapping,
    sampling_interval_ms: f64,
    queue_size: u32,
}

#[derive(Debug, Clone, Copy)]
struct SubscriptionSettings {
    publishing_interval: Duration,
    lifetime_count: u32,
    max_keep_alive_count: u32,
    max_notifications_per_publish: u32,
    priority: u8,
}

pub fn enabled(config: &Value) -> bool {
    let read = config
        .get("read")
        .and_then(Value::as_array)
        .map(|reads| !reads.is_empty())
        .unwrap_or(false);
    let subscribe = config
        .get("subscribe")
        .and_then(Value::as_array)
        .map(|items| !items.is_empty())
        .unwrap_or(false);
    read || subscribe
}

fn timeout(config: &Value) -> Duration {
    Duration::from_millis(
        (config
            .get("timeout_seconds")
            .and_then(Value::as_f64)
            .unwrap_or(5.0)
            * 1000.0)
            .clamp(300.0, 60_000.0) as u64,
    )
}

fn pki_dir(config: &Value) -> PathBuf {
    config
        .get("pki_dir")
        .and_then(Value::as_str)
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var("AQUAPILOT_OPCUA_PKI_DIR")
                .ok()
                .map(PathBuf::from)
        })
        .unwrap_or_else(|| PathBuf::from("/tmp/aquapilot-opcua-pki"))
}

#[derive(Debug, Clone)]
struct SecurityProfile {
    policy: String,
    mode: String,
    auth: String,
    username: Option<String>,
    password: Option<String>,
    certificate_path: Option<PathBuf>,
    private_key_path: Option<PathBuf>,
    trust_server_certs: bool,
    verify_server_certs: bool,
    create_sample_keypair: bool,
}

impl SecurityProfile {
    fn secure_write_ready(&self) -> bool {
        self.policy != "None"
            && self.mode == "SignAndEncrypt"
            && self.username.is_some()
            && self.certificate_path.is_some()
            && self.verify_server_certs
            && !self.trust_server_certs
    }
}

fn optional_path(config: &Value, key: &str) -> Result<Option<PathBuf>, String> {
    match config.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => {
            let path = value
                .as_str()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .ok_or_else(|| format!("opcua.{key} must be a non-empty path"))?;
            Ok(Some(PathBuf::from(path)))
        }
    }
}

fn security_profile(config: &Value) -> Result<SecurityProfile, String> {
    let policy_text = match config.get("security_policy") {
        None | Some(Value::Null) => "None",
        Some(value) => value
            .as_str()
            .ok_or_else(|| "opcua.security_policy must be a string".to_owned())?,
    }
    .trim();
    let policy = SecurityPolicy::from_str(policy_text)
        .map_err(|_| format!("invalid opcua.security_policy {policy_text}"))?;
    if policy == SecurityPolicy::Unknown {
        return Err(format!("unsupported opcua.security_policy {policy_text}"));
    }
    let policy = policy.to_str().to_owned();
    let default_mode = if policy == "None" {
        "None"
    } else {
        "SignAndEncrypt"
    };
    let mode_text = match config.get("security_mode") {
        None | Some(Value::Null) => default_mode,
        Some(value) => value
            .as_str()
            .ok_or_else(|| "opcua.security_mode must be a string".to_owned())?,
    }
    .trim();
    let mode = match mode_text.to_ascii_lowercase().as_str() {
        "none" => MessageSecurityMode::None,
        "sign" => MessageSecurityMode::Sign,
        "signandencrypt" | "sign_and_encrypt" => MessageSecurityMode::SignAndEncrypt,
        _ => {
            return Err(format!(
                "invalid opcua.security_mode {mode_text}; use None, Sign or SignAndEncrypt"
            ))
        }
    };
    let mode = match mode {
        MessageSecurityMode::None => "None",
        MessageSecurityMode::Sign => "Sign",
        MessageSecurityMode::SignAndEncrypt => "SignAndEncrypt",
        _ => return Err(format!("invalid opcua.security_mode {mode_text}")),
    }
    .to_owned();
    if policy == "None" && mode != "None" {
        return Err("opcua.security_policy None requires security_mode None".to_owned());
    }
    if policy != "None" && mode == "None" {
        return Err(format!(
            "opcua.security_policy {policy} requires security_mode Sign or SignAndEncrypt"
        ));
    }

    let username = match config.get("username") {
        None | Some(Value::Null) => None,
        Some(value) => {
            let value = value
                .as_str()
                .ok_or_else(|| "opcua.username must be a string".to_owned())?
                .trim();
            if value.is_empty() {
                None
            } else {
                Some(value.to_owned())
            }
        }
    };
    let password = if username.is_some() {
        let configured = match config.get("password") {
            None | Some(Value::Null) => None,
            Some(value) => Some(
                value
                    .as_str()
                    .ok_or_else(|| "opcua.password must be a string".to_owned())?
                    .to_owned(),
            ),
        };
        configured
            .or_else(|| std::env::var("AQUAPILOT_OPCUA_PASSWORD").ok())
            .filter(|value| !value.is_empty())
    } else {
        if let Some(value) = config.get("password") {
            if !value.is_null() {
                value
                    .as_str()
                    .ok_or_else(|| "opcua.password must be a string".to_owned())?;
            }
        }
        None
    };
    if username.is_none()
        && config
            .get("password")
            .and_then(Value::as_str)
            .map(str::trim)
            .is_some_and(|value| !value.is_empty())
    {
        return Err("opcua.password is set without opcua.username".to_owned());
    }
    if username.is_some() && password.is_none() {
        return Err(
            "opcua.username is set but no non-empty opcua.password or AQUAPILOT_OPCUA_PASSWORD"
                .to_owned(),
        );
    }
    let auth = if username.is_some() {
        "username"
    } else {
        "anonymous"
    }
    .to_owned();

    let certificate_path = optional_path(config, "certificate_path")?;
    let private_key_path = optional_path(config, "private_key_path")?;
    if certificate_path.is_some() != private_key_path.is_some() {
        return Err(
            "opcua.certificate_path and opcua.private_key_path must be configured together"
                .to_owned(),
        );
    }
    let trust_server_certs = optional_bool(config, "trust_server_certs", policy == "None")?;
    let verify_server_certs = optional_bool(config, "verify_server_certs", policy != "None")?;
    let create_sample_keypair =
        optional_bool(config, "create_sample_keypair", certificate_path.is_none())?;

    Ok(SecurityProfile {
        policy,
        mode,
        auth,
        username,
        password,
        certificate_path,
        private_key_path,
        trust_server_certs,
        verify_server_certs,
        create_sample_keypair,
    })
}

fn security_summary(profile: &SecurityProfile) -> Value {
    json!({
        "security_policy": profile.policy,
        "security_mode": profile.mode,
        "auth": profile.auth,
        "certificate_configured": profile.certificate_path.is_some(),
        "trust_server_certs": profile.trust_server_certs,
        "verify_server_certs": profile.verify_server_certs,
        "secure_write_ready": profile.secure_write_ready(),
    })
}

/// Validate the non-network OPC UA configuration schema (endpoint, security
/// profile, read/subscribe mappings, subscription limits and write mappings)
/// without opening a socket or touching PKI files.
pub fn validate_config(config: &Value) -> Result<(), String> {
    if !config.is_object() {
        return Err("opcua section must be a JSON object".to_owned());
    }
    endpoint(config)?;
    security_profile(config)?;
    mappings(config)?;
    subscription_items(config)?;
    subscription_settings(config)?;
    write_mappings(config)?;
    Ok(())
}

/// Public, non-secret security summary for CLI/API/UI surfaces.
pub fn summary(config: &Value) -> Value {
    match security_profile(config) {
        Ok(profile) => security_summary(&profile),
        Err(error) => json!({
            "security_policy": config.get("security_policy").and_then(Value::as_str).unwrap_or("None"),
            "security_mode": config.get("security_mode").and_then(Value::as_str).unwrap_or("None"),
            "auth": "unknown",
            "error": error,
        }),
    }
}

fn endpoint(config: &Value) -> Result<String, String> {
    let endpoint = config
        .get("endpoint")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    if !endpoint.starts_with("opc.tcp://") {
        return Err("opcua.endpoint must start with opc.tcp://".to_owned());
    }
    Ok(endpoint.to_owned())
}

fn optional_bool(config: &Value, key: &str, default: bool) -> Result<bool, String> {
    match config.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(value) => value
            .as_bool()
            .ok_or_else(|| format!("opcua.{key} must be a boolean")),
    }
}

fn config_u64(value: &Value, key: &str, default: u64) -> Result<u64, String> {
    match value.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(value) => value
            .as_u64()
            .ok_or_else(|| format!("opcua {key} must be a non-negative integer")),
    }
}

fn config_f64(value: &Value, key: &str, default: f64) -> Result<f64, String> {
    match value.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(value) => value
            .as_f64()
            .filter(|value| value.is_finite())
            .ok_or_else(|| format!("opcua {key} must be a finite number")),
    }
}

fn parse_mapping(entry: &Value, field: &str, index: usize) -> Result<Mapping, String> {
    let point_id = entry
        .get("point_id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| format!("opcua.{field}[{index}].point_id is required"))?
        .to_owned();
    let node_text = entry
        .get("node_id")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("opcua.{field}[{index}].node_id is required"))?;
    let node_id = NodeId::from_str(node_text)
        .map_err(|error| format!("invalid OPC UA node_id {node_text}: {error}"))?;
    let scale = config_f64(entry, "scale", 1.0)?;
    let offset = config_f64(entry, "offset", 0.0)?;
    if scale == 0.0 {
        return Err(format!("invalid scale/offset for {point_id}"));
    }
    Ok(Mapping {
        point_id,
        node_id,
        scale,
        offset,
    })
}

fn parse_mappings(config: &Value, field: &str) -> Result<Vec<Mapping>, String> {
    let entries = config
        .get(field)
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    entries
        .iter()
        .enumerate()
        .map(|(index, entry)| parse_mapping(entry, field, index))
        .collect()
}

fn mappings(config: &Value) -> Result<Vec<Mapping>, String> {
    parse_mappings(config, "read")
}

fn subscription_items(config: &Value) -> Result<Vec<SubscriptionItem>, String> {
    let entries = config
        .get("subscribe")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut seen = HashSet::new();
    let mut result = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        let mapping = parse_mapping(entry, "subscribe", index)?;
        if !seen.insert(mapping.point_id.clone()) {
            return Err(format!(
                "duplicate opcua.subscribe point_id {}",
                mapping.point_id
            ));
        }
        let sampling_interval_ms = config_f64(entry, "sampling_interval_ms", 1000.0)?;
        if !(0.0..=3_600_000.0).contains(&sampling_interval_ms) {
            return Err(format!(
                "invalid sampling_interval_ms for {}; expected 0..3600000",
                mapping.point_id
            ));
        }
        let queue_size = config_u64(entry, "queue_size", 10)?;
        if !(1..=1000).contains(&queue_size) {
            return Err(format!(
                "invalid queue_size for {}; expected 1..1000",
                mapping.point_id
            ));
        }
        result.push(SubscriptionItem {
            mapping,
            sampling_interval_ms,
            queue_size: queue_size as u32,
        });
    }
    Ok(result)
}

fn subscription_settings(config: &Value) -> Result<SubscriptionSettings, String> {
    let settings = config.get("subscription").unwrap_or(config);
    let publishing_interval_ms = config_u64(settings, "publishing_interval_ms", 1000)?;
    if !(100..=3_600_000).contains(&publishing_interval_ms) {
        return Err("opcua.subscription.publishing_interval_ms must be 100..3600000".to_owned());
    }
    let lifetime_count = config_u64(settings, "lifetime_count", 10_000)?;
    if lifetime_count == 0 || lifetime_count > u32::MAX as u64 {
        return Err("opcua.subscription.lifetime_count must be 1..4294967295".to_owned());
    }
    let max_keep_alive_count = config_u64(settings, "max_keep_alive_count", 10)?;
    if max_keep_alive_count == 0 || max_keep_alive_count > u32::MAX as u64 {
        return Err("opcua.subscription.max_keep_alive_count must be 1..4294967295".to_owned());
    }
    let max_notifications_per_publish = config_u64(settings, "max_notifications_per_publish", 0)?;
    if max_notifications_per_publish > u32::MAX as u64 {
        return Err("opcua.subscription.max_notifications_per_publish must fit in u32".to_owned());
    }
    let priority = config_u64(settings, "priority", 0)?;
    if priority > u8::MAX as u64 {
        return Err("opcua.subscription.priority must be 0..255".to_owned());
    }
    Ok(SubscriptionSettings {
        publishing_interval: Duration::from_millis(publishing_interval_ms),
        lifetime_count: lifetime_count as u32,
        max_keep_alive_count: max_keep_alive_count as u32,
        max_notifications_per_publish: max_notifications_per_publish as u32,
        priority: priority as u8,
    })
}

async fn connect(config: &Value) -> Result<Connection, String> {
    let endpoint = endpoint(config)?;
    let timeout = timeout(config);
    let pki = pki_dir(config);
    let profile = security_profile(config)?;
    let mut endpoint_config = ClientEndpoint::new(endpoint.clone());
    endpoint_config.security_policy = profile.policy.clone();
    endpoint_config.security_mode = profile.mode.clone();
    let mut builder = ClientBuilder::new()
        .application_name("AquaPilot V2")
        .application_uri(
            config
                .get("application_uri")
                .and_then(Value::as_str)
                .unwrap_or("urn:aquapilot:v2")
                .to_owned(),
        )
        .pki_dir(pki)
        .create_sample_keypair(profile.create_sample_keypair)
        .trust_server_certs(profile.trust_server_certs)
        .verify_server_certs(profile.verify_server_certs)
        .session_retry_limit(0);
    if let Some(certificate_path) = &profile.certificate_path {
        builder = builder.certificate_path(certificate_path);
    }
    if let Some(private_key_path) = &profile.private_key_path {
        builder = builder.private_key_path(private_key_path);
    }
    if let (Some(username), Some(password)) = (&profile.username, &profile.password) {
        builder = builder.user_token(
            "configured-user",
            ClientUserToken::user_pass(username.clone(), password.clone()),
        );
        endpoint_config.user_token_id = "configured-user".to_owned();
    }
    let mut client = builder
        .endpoint("configured", endpoint_config)
        .default_endpoint("configured")
        .client()
        .map_err(|errors| format!("OPC UA client config: {errors:?}"))?;
    let (session, event_loop): (Arc<opcua::client::Session>, SessionEventLoop<TcpConnector>) =
        tokio::time::timeout(timeout, client.connect_to_default_endpoint())
            .await
            .map_err(|_| {
                format!(
                    "OPC UA GetEndpoints/SecureChannel timed out after {:?}",
                    timeout
                )
            })?
            .map_err(|error| format!("OPC UA SecureChannel/session failed: {error}"))?;
    let event_loop = event_loop.spawn();
    let connected = match tokio::time::timeout(timeout, session.wait_for_connection()).await {
        Ok(value) => value,
        Err(_) if event_loop.is_finished() => {
            let status = event_loop.await;
            return Err(match status {
                Ok(status) => format!("OPC UA ActivateSession failed: {status}"),
                Err(error) => format!("OPC UA session event loop failed: {error}"),
            });
        }
        Err(_) => {
            event_loop.abort();
            return Err(format!(
                "OPC UA ActivateSession timed out after {:?}",
                timeout
            ));
        }
    };
    if !connected {
        event_loop.abort();
        return Err("OPC UA session did not activate".to_owned());
    }
    Ok(Connection {
        session,
        event_loop,
    })
}

async fn read_once(
    session: &opcua::client::Session,
    mappings: &[Mapping],
    timeout: Duration,
) -> Result<Vec<Value>, String> {
    if mappings.is_empty() {
        return Ok(Vec::new());
    }
    let ids: Vec<ReadValueId> = mappings
        .iter()
        .map(|mapping| ReadValueId::new_value(mapping.node_id.clone()))
        .collect();
    let values = tokio::time::timeout(timeout, session.read(&ids, TimestampsToReturn::Both, 0.0))
        .await
        .map_err(|_| format!("OPC UA Read timed out after {timeout:?}"))?
        .map_err(|error| format!("OPC UA Read failed: {error}"))?;
    if values.len() != mappings.len() {
        return Err("OPC UA Read returned a different number of values".to_owned());
    }
    Ok(read_values(mappings, values))
}

/// Turn one Read response into one reading per mapping.
///
/// A node that answers with a non-Good status (or with a non-numeric /
/// non-finite value) only affects that node: the other nodes in the same batch
/// keep their own good readings, and the failed node is reported with
/// `quality: "bad"` and `value: null` so the runtime marks the point bad
/// without erasing its last finite value. Before this, a single Bad node made
/// the whole poll fail and froze every other point in the batch.
fn read_values(mappings: &[Mapping], values: Vec<DataValue>) -> Vec<Value> {
    mappings
        .iter()
        .zip(values)
        .map(|(mapping, value)| {
            let status = value.status.unwrap_or(StatusCode::Good);
            let raw = value.value.as_ref().and_then(Variant::as_f64);
            let converted = raw.map(|raw| raw * mapping.scale + mapping.offset);
            let (status_text, quality, numeric) = if status != StatusCode::Good {
                (format!("{status}"), "bad", None)
            } else {
                match (raw, converted) {
                    (Some(_), Some(converted)) if converted.is_finite() => {
                        ("Good".to_owned(), "good", Some(converted))
                    }
                    (Some(_), _) => ("NonFinite".to_owned(), "bad", None),
                    (None, _) => ("NonNumeric".to_owned(), "bad", None),
                }
            };
            json!({
                "point_id": mapping.point_id,
                "node_id": format!("{}", mapping.node_id),
                "raw": raw,
                "value": numeric,
                "status": status_text,
                "quality": quality,
            })
        })
        .collect()
}

fn subscription_value(item: &SubscriptionItem, value: DataValue) -> Value {
    let status = value.status.unwrap_or(StatusCode::Good);
    let raw = value.value.as_ref().and_then(Variant::as_f64);
    let (numeric, status_text, quality) = if status == StatusCode::Good {
        match raw {
            Some(raw) => {
                let converted = raw * item.mapping.scale + item.mapping.offset;
                if converted.is_finite() {
                    (Some(converted), "Good".to_owned(), "good")
                } else {
                    (None, "NonFinite".to_owned(), "bad")
                }
            }
            None => (None, "NonNumeric".to_owned(), "bad"),
        }
    } else {
        (None, format!("{status}"), "bad")
    };
    let mut reading = json!({
        "point_id": item.mapping.point_id,
        "node_id": format!("{}", item.mapping.node_id),
        "raw": raw,
        "value": numeric,
        "status": status_text,
        "quality": quality,
    });
    if let Some(timestamp) = value.source_timestamp {
        reading["source_timestamp"] = json!(timestamp.to_rfc3339());
    }
    if let Some(timestamp) = value.server_timestamp {
        reading["server_timestamp"] = json!(timestamp.to_rfc3339());
    }
    reading
}

async fn create_value_subscription(
    session: &Arc<opcua::client::Session>,
    items: &[SubscriptionItem],
    config: &Value,
    sender: mpsc::UnboundedSender<Value>,
) -> Result<u32, String> {
    let settings = subscription_settings(config)?;
    let timeout = timeout(config);
    let table = Arc::new(items.to_vec());
    let callback_table = table.clone();
    let callback = DataChangeCallback::new(move |value, monitored: &MonitoredItem| {
        let Some(index) = (monitored.client_handle() as usize).checked_sub(1) else {
            return;
        };
        let Some(item) = callback_table.get(index) else {
            return;
        };
        let _ = sender.send(subscription_value(item, value));
    });
    let subscription_id = tokio::time::timeout(
        timeout,
        session.create_subscription(
            settings.publishing_interval,
            settings.lifetime_count,
            settings.max_keep_alive_count,
            settings.max_notifications_per_publish,
            settings.priority,
            true,
            callback,
        ),
    )
    .await
    .map_err(|_| format!("OPC UA CreateSubscription timed out after {timeout:?}"))?
    .map_err(|error| format!("OPC UA CreateSubscription failed: {error}"))?;

    let requests: Vec<MonitoredItemCreateRequest> = items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            MonitoredItemCreateRequest::new(
                ReadValueId::from(item.mapping.node_id.clone()),
                MonitoringMode::Reporting,
                MonitoringParameters {
                    client_handle: index as u32 + 1,
                    sampling_interval: item.sampling_interval_ms,
                    filter: ExtensionObject::null(),
                    queue_size: item.queue_size,
                    discard_oldest: true,
                },
            )
        })
        .collect();
    let created = tokio::time::timeout(
        timeout,
        session.create_monitored_items(subscription_id, TimestampsToReturn::Both, requests),
    )
    .await
    .map_err(|_| format!("OPC UA CreateMonitoredItems timed out after {timeout:?}"))?
    .map_err(|error| format!("OPC UA CreateMonitoredItems failed: {error}"))?;
    if created.len() != items.len() {
        return Err(format!(
            "OPC UA CreateMonitoredItems returned {} results for {} items",
            created.len(),
            items.len()
        ));
    }
    for (item, created) in items.iter().zip(created) {
        if created.result.status_code != StatusCode::Good {
            return Err(format!(
                "OPC UA node {} CreateMonitoredItem returned {}",
                item.mapping.point_id, created.result.status_code
            ));
        }
    }
    Ok(subscription_id)
}

async fn check_subscription(config: &Value) -> Result<Vec<Value>, String> {
    let items = subscription_items(config)?;
    let timeout = timeout(config);
    let connection = connect(config).await?;
    let (sender, mut receiver) = mpsc::unbounded_channel();
    let subscription_id =
        create_value_subscription(&connection.session, &items, config, sender).await?;
    let deadline = tokio::time::Instant::now() + timeout;
    let mut collected: HashMap<String, Value> = HashMap::new();
    while collected.len() < items.len() {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        let reading = tokio::time::timeout(remaining, receiver.recv())
            .await
            .map_err(|_| {
                format!("OPC UA subscription did not deliver all initial values within {timeout:?}")
            })?
            .ok_or_else(|| "OPC UA subscription callback channel closed".to_owned())?;
        let point_id = reading["point_id"]
            .as_str()
            .ok_or_else(|| "OPC UA subscription reading is missing point_id".to_owned())?
            .to_owned();
        if reading["status"] != "Good" {
            return Err(format!(
                "OPC UA node {point_id} subscription status {}",
                reading["status"]
            ));
        }
        collected.insert(point_id, reading);
    }
    let _ = connection
        .session
        .delete_subscription(subscription_id)
        .await;
    let _ = connection.session.disconnect().await;
    Ok(items
        .iter()
        .filter_map(|item| collected.remove(&item.mapping.point_id))
        .collect())
}

async fn check_any(config: &Value) -> Result<Vec<Value>, String> {
    let subscriptions = subscription_items(config)?;
    if !subscriptions.is_empty() {
        return check_subscription(config).await;
    }
    let reads = mappings(config)?;
    if reads.is_empty() {
        return Err("opcua.read and opcua.subscribe are both empty".to_owned());
    }
    check_inner(config).await
}

/// One connect/read-or-subscription/disconnect probe for CLI and acceptance checks.
pub async fn check_config(config: &Value) -> Value {
    let endpoint = config.get("endpoint").and_then(Value::as_str).unwrap_or("");
    let security = summary(config);
    if !enabled(config) {
        let mut result = json!({
            "kind": "opcua",
            "mode": "real-opcua-session",
            "endpoint": endpoint,
            "connected": false,
            "values": [],
            "error": "opcua.read and opcua.subscribe are both empty",
        });
        merge_security(&mut result, &security);
        return result;
    }
    let result = match check_any(config).await {
        Ok(values) => {
            let total = values.len();
            let bad_count = values
                .iter()
                .filter(|reading| reading["quality"] == "bad")
                .count();
            json!({
                "kind": "opcua",
                "mode": "real-opcua-session",
                "endpoint": endpoint,
                "connected": true,
                "values": values,
                "bad_count": bad_count,
                "error": if bad_count == 0 {
                    Value::Null
                } else {
                    json!(format!(
                        "{bad_count} of {total} OPC UA nodes returned a bad status or a non-numeric value; the other nodes are still valid"
                    ))
                },
            })
        }
        Err(error) => json!({
            "kind": "opcua",
            "mode": "real-opcua-session",
            "endpoint": endpoint,
            "connected": false,
            "values": [],
            "error": error,
        }),
    };
    let mut result = result;
    merge_security(&mut result, &security);
    result
}

fn merge_security(result: &mut Value, security: &Value) {
    if let (Some(target), Some(source)) = (result.as_object_mut(), security.as_object()) {
        for (key, value) in source {
            target.insert(key.clone(), value.clone());
        }
    }
}

/// Browse one level/page of hierarchical references, following
/// continuation points until exhaustion or a safety page limit.
async fn browse_page(
    session: &opcua::client::Session,
    description: &BrowseDescription,
    max_references: u32,
    timeout: Duration,
) -> Result<(Vec<ReferenceDescription>, bool), String> {
    let results = tokio::time::timeout(
        timeout,
        session.browse(std::slice::from_ref(description), max_references, None),
    )
    .await
    .map_err(|_| format!("OPC UA Browse timed out after {timeout:?}"))?
    .map_err(|error| format!("OPC UA Browse failed: {error}"))?;
    let first = results
        .into_iter()
        .next()
        .ok_or_else(|| "OPC UA Browse returned no result".to_owned())?;
    if first.status_code != StatusCode::Good {
        return Err(format!(
            "OPC UA Browse {} returned status {}",
            description.node_id, first.status_code
        ));
    }
    let mut references = first.references.unwrap_or_default();
    let mut continuation = first.continuation_point;
    let mut pages = 1usize;
    while !continuation.is_null() {
        if pages >= 20 {
            return Ok((references, true));
        }
        let results = tokio::time::timeout(
            timeout,
            session.browse_next(false, std::slice::from_ref(&continuation)),
        )
        .await
        .map_err(|_| format!("OPC UA BrowseNext timed out after {timeout:?}"))?
        .map_err(|error| format!("OPC UA BrowseNext failed: {error}"))?;
        let page = results
            .into_iter()
            .next()
            .ok_or_else(|| "OPC UA BrowseNext returned no result".to_owned())?;
        if page.status_code != StatusCode::Good {
            return Err(format!(
                "OPC UA BrowseNext {} returned status {}",
                description.node_id, page.status_code
            ));
        }
        references.extend(page.references.unwrap_or_default());
        continuation = page.continuation_point;
        pages += 1;
    }
    Ok((references, false))
}

fn access_level_value(value: &DataValue) -> Option<u8> {
    if value.status.unwrap_or(StatusCode::Good) != StatusCode::Good {
        return None;
    }
    match value.value.as_ref()? {
        Variant::Byte(level) => Some(*level),
        Variant::SByte(level) => u8::try_from(*level).ok(),
        Variant::UInt16(level) => u8::try_from(*level).ok(),
        Variant::UInt32(level) => u8::try_from(*level).ok(),
        _ => None,
    }
}

fn access_level_flags(level: u8) -> Vec<&'static str> {
    let mut flags = Vec::new();
    if level & 0x01 != 0 {
        flags.push("CurrentRead");
    }
    if level & 0x02 != 0 {
        flags.push("CurrentWrite");
    }
    if level & 0x04 != 0 {
        flags.push("HistoryRead");
    }
    if level & 0x08 != 0 {
        flags.push("HistoryWrite");
    }
    if level & 0x10 != 0 {
        flags.push("SemanticChange");
    }
    if level & 0x20 != 0 {
        flags.push("StatusWrite");
    }
    if level & 0x40 != 0 {
        flags.push("TimestampWrite");
    }
    flags
}

/// Browse a real OPC UA address space from a configured secure session.
///
/// The root row is synthetic (the service does not invent attributes it has
/// not read); all child rows come from Browse/BrowseNext. Variable rows also
/// carry AccessLevel/UserAccessLevel metadata so commissioning can distinguish
/// read-only tags from writable setpoints before mapping them.
pub async fn browse(
    config: &Value,
    root: &str,
    depth: usize,
    max_nodes: usize,
    max_references: u32,
) -> Result<Value, String> {
    let root_text = root.trim();
    if root_text.is_empty() {
        return Err("browse root node_id is required".to_owned());
    }
    if depth > 6 {
        return Err("browse depth must be 0..6".to_owned());
    }
    if !(1..=2000).contains(&max_nodes) {
        return Err("browse max_nodes must be 1..2000".to_owned());
    }
    if max_references == 0 || max_references > 1000 {
        return Err("browse max_references must be 1..1000".to_owned());
    }
    let root_id = NodeId::from_str(root_text)
        .map_err(|error| format!("invalid browse root node_id {root_text:?}: {error}"))?;
    let endpoint = endpoint(config)?;
    let timeout = timeout(config);
    let connection = connect(config).await?;
    let session = connection.session.clone();

    let mut nodes = vec![json!({
        "node_id": root_text,
        "parent_node_id": Value::Null,
        "depth": 0,
        "browse_name": Value::Null,
        "display_name": Value::Null,
        "node_class": "Root",
        "type_definition": Value::Null,
        "reference_type_id": Value::Null,
        "is_forward": Value::Null,
        "access_level": Value::Null,
        "access_level_flags": [],
        "user_access_level": Value::Null,
        "user_access_level_flags": [],
        "writable": false,
    })];
    let mut edges = Vec::new();
    let mut variable_entries: Vec<(NodeId, usize)> = Vec::new();
    let mut visited = HashSet::new();
    visited.insert(format!("{root_id}"));
    let mut queue = VecDeque::new();
    if depth > 0 {
        queue.push_back((root_id.clone(), 0usize, None::<String>));
    }
    let mut truncated = false;

    while let Some((parent_id, parent_depth, parent_text)) = queue.pop_front() {
        if nodes.len() >= max_nodes {
            truncated = true;
            break;
        }
        let description = BrowseDescription {
            node_id: parent_id.clone(),
            browse_direction: BrowseDirection::Forward,
            reference_type_id: NodeId::from_str("i=33")
                .map_err(|error| format!("OPC UA HierarchicalReferences id: {error}"))?,
            include_subtypes: true,
            node_class_mask: 0,
            result_mask: BrowseResultMask::All as u32,
        };
        let (references, page_truncated) =
            match browse_page(&session, &description, max_references, timeout).await {
                Ok(result) => result,
                Err(error) => {
                    if parent_depth == 0 {
                        return Err(error);
                    }
                    continue;
                }
            };
        truncated |= page_truncated;
        for reference in references {
            let child_id = reference.node_id.node_id;
            if child_id.is_null() {
                continue;
            }
            let child_text = format!("{child_id}");
            if !visited.insert(child_text.clone()) {
                continue;
            }
            if nodes.len() >= max_nodes {
                truncated = true;
                break;
            }
            let next_depth = parent_depth + 1;
            let index = nodes.len();
            let node_class = format!("{:?}", reference.node_class);
            nodes.push(json!({
                "node_id": child_text,
                "parent_node_id": parent_text,
                "depth": next_depth,
                "browse_name": format!("{}:{}", reference.browse_name.namespace_index, reference.browse_name.name),
                "display_name": format!("{}", reference.display_name),
                "node_class": node_class,
                "type_definition": format!("{}", reference.type_definition.node_id),
                "reference_type_id": format!("{}", reference.reference_type_id),
                "is_forward": reference.is_forward,
                "access_level": Value::Null,
                "access_level_flags": [],
                "user_access_level": Value::Null,
                "user_access_level_flags": [],
                "writable": false,
            }));
            edges.push(json!({
                "from": parent_id.to_string(),
                "to": child_text,
                "reference_type_id": format!("{}", reference.reference_type_id),
                "is_forward": reference.is_forward,
            }));
            if reference.node_class == opcua::types::NodeClass::Variable {
                variable_entries.push((child_id.clone(), index));
            }
            if next_depth < depth {
                queue.push_back((child_id, next_depth, Some(child_text)));
            }
        }
    }

    let mut metadata_error: Option<String> = None;
    if !variable_entries.is_empty() {
        let mut requests = Vec::with_capacity(variable_entries.len() * 2);
        for (node_id, _) in &variable_entries {
            requests.push(ReadValueId::new(node_id.clone(), AttributeId::AccessLevel));
            requests.push(ReadValueId::new(
                node_id.clone(),
                AttributeId::UserAccessLevel,
            ));
        }
        match tokio::time::timeout(
            timeout,
            session.read(&requests, TimestampsToReturn::Neither, 0.0),
        )
        .await
        {
            Ok(Ok(values)) if values.len() == requests.len() => {
                for (offset, (_, index)) in variable_entries.iter().enumerate() {
                    let access = access_level_value(&values[offset * 2]);
                    let user = access_level_value(&values[offset * 2 + 1]);
                    nodes[*index]["access_level"] = access.map_or(Value::Null, |v| json!(v));
                    nodes[*index]["access_level_flags"] =
                        json!(access.map(access_level_flags).unwrap_or_default());
                    nodes[*index]["user_access_level"] = user.map_or(Value::Null, |v| json!(v));
                    nodes[*index]["user_access_level_flags"] =
                        json!(user.map(access_level_flags).unwrap_or_default());
                    nodes[*index]["writable"] =
                        json!(user.map(|level| level & 0x02 != 0).unwrap_or(false));
                }
            }
            Ok(Ok(values)) => {
                metadata_error = Some(format!(
                    "OPC UA attribute read returned {} values for {} requests",
                    values.len(),
                    requests.len()
                ));
            }
            Ok(Err(error)) => {
                metadata_error = Some(format!("OPC UA attribute read failed: {error}"));
            }
            Err(_) => {
                metadata_error = Some(format!("OPC UA attribute read timed out after {timeout:?}"));
            }
        }
    }
    let _ = session.disconnect().await;

    let security = summary(config);
    let mut result = json!({
        "schema": "aquapilot.opcua.browse.v1",
        "service_version": env!("CARGO_PKG_VERSION"),
        "mode": "real-opcua-browse",
        "endpoint": endpoint,
        "root_node_id": root_text,
        "depth": depth,
        "max_nodes": max_nodes,
        "max_references_per_node": max_references,
        "nodes": nodes,
        "edges": edges,
        "truncated": truncated,
        "metadata_error": metadata_error,
        "connected": true,
        "error": Value::Null,
        "scope": "hierarchical-references-forward",
        "note": "Root node is a synthetic row. Child rows come from Browse/BrowseNext; Variable rows include AccessLevel/UserAccessLevel, and writable means UserAccessLevel has CurrentWrite.",
    });
    merge_security(&mut result, &security);
    Ok(result)
}

async fn check_inner(config: &Value) -> Result<Vec<Value>, String> {
    let mappings = mappings(config)?;
    let timeout = timeout(config);
    let connection = connect(config).await?;
    let values = read_once(&connection.session, &mappings, timeout).await?;
    let _ = connection.session.disconnect().await;
    Ok(values)
}

async fn run_subscription<F>(
    mut connection: Connection,
    items: Vec<SubscriptionItem>,
    config: &Value,
    mut on_event: F,
) -> Result<(), String>
where
    F: FnMut(OpcuaEvent),
{
    let settings = subscription_settings(config)?;
    let (sender, mut receiver) = mpsc::unbounded_channel();
    create_value_subscription(&connection.session, &items, config, sender).await?;
    on_event(OpcuaEvent::SubscriptionReady {
        items: items.len(),
        publishing_interval_ms: settings.publishing_interval.as_millis() as u64,
    });
    loop {
        tokio::select! {
            reading = receiver.recv() => {
                match reading {
                    Some(reading) => on_event(OpcuaEvent::Readings(vec![reading])),
                    None => return Err("OPC UA subscription callback channel closed".to_owned()),
                }
            }
            status = &mut connection.event_loop => {
                return Err(match status {
                    Ok(status) => format!("OPC UA subscription ended: {status}"),
                    Err(error) => format!("OPC UA subscription event loop failed: {error}"),
                });
            }
        }
    }
}

/// Run a persistent OPC UA session. When `opcua.subscribe` is configured it
/// consumes real subscription notifications; otherwise it polls `opcua.read`
/// every interval and reconnects only when the session fails.
pub async fn run<F>(
    config: &Value,
    interval: Duration,
    max_polls: Option<usize>,
    mut on_event: F,
) -> Result<(), String>
where
    F: FnMut(OpcuaEvent),
{
    let mappings = mappings(config)?;
    let subscriptions = subscription_items(config)?;
    if mappings.is_empty() && subscriptions.is_empty() {
        return Err(
            "opcua.read and opcua.subscribe are both empty; runtime is disabled".to_owned(),
        );
    }
    let timeout = timeout(config);
    let connection = connect(config).await?;
    on_event(OpcuaEvent::Connected);
    if !subscriptions.is_empty() {
        return run_subscription(connection, subscriptions, config, on_event).await;
    }
    let mut polls = 0_usize;
    loop {
        if let Some(limit) = max_polls {
            if polls >= limit {
                break;
            }
        }
        let values = read_once(&connection.session, &mappings, timeout).await?;
        on_event(OpcuaEvent::Readings(values));
        polls += 1;
        if let Some(limit) = max_polls {
            if polls >= limit {
                break;
            }
        }
        tokio::time::sleep(interval).await;
    }
    let _ = connection.session.disconnect().await;
    Ok(())
}

#[derive(Debug, Clone)]
struct WriteMapping {
    point_id: String,
    node_id: NodeId,
    scale: f64,
    offset: f64,
    value_type: String,
}

fn write_mappings(config: &Value) -> Result<Vec<WriteMapping>, String> {
    let writes = config
        .get("write")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut result = Vec::new();
    for write in writes {
        let point_id = write
            .get("point_id")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .ok_or("opcua.write[].point_id is required")?
            .to_owned();
        let node_text = write
            .get("node_id")
            .and_then(Value::as_str)
            .ok_or("opcua.write[].node_id is required")?;
        let node_id = NodeId::from_str(node_text)
            .map_err(|error| format!("invalid OPC UA write node_id {node_text}: {error}"))?;
        let scale = config_f64(&write, "scale", 1.0)?;
        let offset = config_f64(&write, "offset", 0.0)?;
        if scale == 0.0 {
            return Err(format!("invalid write scale/offset for {point_id}"));
        }
        let value_type = write
            .get("value_type")
            .and_then(Value::as_str)
            .unwrap_or("double")
            .to_ascii_lowercase();
        if !matches!(value_type.as_str(), "double" | "float" | "int32" | "uint16") {
            return Err(format!(
                "unsupported opcua.write value_type for {point_id}: {value_type}"
            ));
        }
        if result
            .iter()
            .any(|mapping: &WriteMapping| mapping.point_id == point_id)
        {
            return Err(format!("duplicate opcua.write mapping for {point_id}"));
        }
        result.push(WriteMapping {
            point_id,
            node_id,
            scale,
            offset,
            value_type,
        });
    }
    Ok(result)
}

fn encode_write_value(mapping: &WriteMapping, value: f64) -> Result<(f64, Variant), String> {
    if !value.is_finite() {
        return Err("write value is not finite".to_owned());
    }
    let mut raw = (value - mapping.offset) / mapping.scale;
    if !raw.is_finite() {
        return Err(format!(
            "{} encoded to a non-finite raw value",
            mapping.point_id
        ));
    }
    let variant = match mapping.value_type.as_str() {
        "float" => {
            let raw = raw as f32;
            if !raw.is_finite() {
                return Err(format!("{} float value is not finite", mapping.point_id));
            }
            Variant::Float(raw)
        }
        "int32" => {
            raw = raw.round();
            if !((i32::MIN as f64)..=(i32::MAX as f64)).contains(&raw) {
                return Err(format!(
                    "{} raw value {raw} cannot be encoded as int32",
                    mapping.point_id
                ));
            }
            Variant::Int32(raw as i32)
        }
        "uint16" => {
            raw = raw.round();
            if !(0.0..=65535.0).contains(&raw) {
                return Err(format!(
                    "{} raw value {raw} cannot be encoded as uint16",
                    mapping.point_id
                ));
            }
            Variant::UInt16(raw as u16)
        }
        _ => Variant::Double(raw),
    };
    Ok((raw, variant))
}

/// One fresh OPC UA session for an operator write. A write is never retried by
/// this function: a failed write is returned to the caller and the audit chain
/// is untouched by the industrial hub until the status is Good.
pub async fn write_once(config: &Value, point_id: &str, value: f64) -> Result<Value, String> {
    let profile = security_profile(config)?;
    if !profile.secure_write_ready()
        && config.get("allow_insecure_write").and_then(Value::as_bool) != Some(true)
    {
        return Err(format!(
            "OPC UA write refused: policy {} / mode {} / auth {} / cert {} / verify {} is not a verified encrypted+authenticated write path; configure security_policy + security_mode=SignAndEncrypt + username/password + certificate_path/private_key_path + verify_server_certs=true (trust_server_certs=false), or set allow_insecure_write=true only for local acceptance",
            profile.policy,
            profile.mode,
            profile.auth,
            profile.certificate_path.is_some(),
            profile.verify_server_certs
        ));
    }
    let mappings = write_mappings(config)?;
    let mapping = mappings
        .iter()
        .find(|mapping| mapping.point_id == point_id)
        .ok_or_else(|| format!("{point_id} has no opcua.write mapping"))?;
    let (raw, variant) = encode_write_value(mapping, value)?;
    let timeout = timeout(config);
    let connection = connect(config).await?;
    let write = WriteValue {
        node_id: mapping.node_id.clone(),
        attribute_id: AttributeId::Value as u32,
        index_range: NumericRange::None,
        value: DataValue::value_only(variant),
    };
    let statuses = tokio::time::timeout(timeout, connection.session.write(&[write]))
        .await
        .map_err(|_| format!("OPC UA Write timed out after {timeout:?}"))?
        .map_err(|error| format!("OPC UA Write failed: {error}"))?;
    if statuses.len() != 1 {
        return Err("OPC UA Write returned a different number of statuses".to_owned());
    }
    if statuses[0] != StatusCode::Good {
        return Err(format!("OPC UA Write returned status {}", statuses[0]));
    }
    let _ = connection.session.disconnect().await;
    Ok(json!({
        "point_id": point_id,
        "node_id": format!("{}", mapping.node_id),
        "raw": raw,
        "value": value,
        "value_type": mapping.value_type,
        "status": "Good",
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn node_id_and_mapping_parse() {
        let config = json!({"endpoint":"opc.tcp://127.0.0.1:4841","read":[{"point_id":"aerobic.do","node_id":"ns=2;s=DO","scale":1.0}]});
        let mappings = mappings(&config).expect("mappings");
        assert_eq!(mappings.len(), 1);
        assert_eq!(mappings[0].point_id, "aerobic.do");
        assert!(enabled(&config));
    }

    #[test]
    fn subscription_items_parse_defaults_and_validate() {
        let config = json!({
            "endpoint":"opc.tcp://127.0.0.1:4842",
            "subscribe":[
                {"point_id":"aerobic.do","node_id":"ns=2;s=DO","scale":1.0,"sampling_interval_ms":250,"queue_size":5},
                {"point_id":"aerobic.kla","node_id":"ns=2;s=KLa"}
            ]
        });
        let items = subscription_items(&config).expect("subscribe items");
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].sampling_interval_ms, 250.0);
        assert_eq!(items[0].queue_size, 5);
        assert_eq!(items[1].sampling_interval_ms, 1000.0);
        assert_eq!(items[1].queue_size, 10);
        assert!(enabled(&config));
        assert!(subscription_items(&json!({
            "subscribe":[
                {"point_id":"x","node_id":"ns=2;s=A"},
                {"point_id":"x","node_id":"ns=2;s=B"}
            ]
        }))
        .is_err());
        assert!(subscription_items(&json!({
            "subscribe":[{"point_id":"x","node_id":"ns=2;s=A","sampling_interval_ms":-1}]
        }))
        .is_err());
        assert!(subscription_items(&json!({
            "subscribe":[{"point_id":"x","node_id":"ns=2;s=A","queue_size":0}]
        }))
        .is_err());
    }

    #[test]
    fn security_settings_reject_wrong_types_instead_of_silently_defaulting() {
        assert!(security_profile(&json!({"security_policy": true})).is_err());
        assert!(security_profile(&json!({"security_mode": 1})).is_err());
        assert!(security_profile(&json!({"trust_server_certs": "true"})).is_err());
        assert!(security_profile(&json!({"verify_server_certs": "false"})).is_err());
        assert!(security_profile(&json!({"create_sample_keypair": "yes"})).is_err());
        assert!(security_profile(&json!({"username": 5})).is_err());
        assert!(security_profile(&json!({"username": "operator", "password": 5})).is_err());
        assert!(security_profile(&json!({"security_policy": "None"})).is_ok());
    }

    #[test]
    fn subscription_settings_parse_and_validate() {
        let settings = subscription_settings(&json!({
            "subscription":{
                "publishing_interval_ms":500,
                "lifetime_count":20000,
                "max_keep_alive_count":20,
                "max_notifications_per_publish":100,
                "priority":3
            }
        }))
        .expect("settings");
        assert_eq!(settings.publishing_interval, Duration::from_millis(500));
        assert_eq!(settings.lifetime_count, 20000);
        assert_eq!(settings.max_keep_alive_count, 20);
        assert_eq!(settings.max_notifications_per_publish, 100);
        assert_eq!(settings.priority, 3);
        assert!(subscription_settings(&json!({"publishing_interval_ms":0})).is_err());
        assert!(subscription_settings(&json!({"lifetime_count":0})).is_err());
        assert!(subscription_settings(&json!({"priority":300})).is_err());
    }

    #[test]
    fn subscription_value_keeps_numeric_value_and_status() {
        let item = SubscriptionItem {
            mapping: Mapping {
                point_id: "aerobic.do".to_owned(),
                node_id: NodeId::from_str("ns=2;s=DO").expect("node"),
                scale: 1.0,
                offset: 0.0,
            },
            sampling_interval_ms: 1000.0,
            queue_size: 10,
        };
        let value = DataValue::new_now_status(2.8_f64, StatusCode::Good);
        let reading = subscription_value(&item, value);
        assert_eq!(reading["point_id"], "aerobic.do");
        assert!((reading["value"].as_f64().unwrap() - 2.8).abs() < 1e-9);
        assert_eq!(reading["status"], "Good");
        assert_eq!(reading["quality"], "good");
        assert!(reading["source_timestamp"].as_str().is_some());

        let bad = DataValue::new_now_status(2.8_f64, StatusCode::BadNotConnected);
        let reading = subscription_value(&item, bad);
        assert!(reading["value"].is_null());
        assert_eq!(reading["quality"], "bad");
        assert!(reading["status"].as_str().unwrap().contains("Bad"));
    }

    #[test]
    fn read_values_marks_only_the_bad_node() {
        let mappings: Vec<Mapping> = vec![
            Mapping {
                point_id: "aerobic.do".to_owned(),
                node_id: NodeId::from_str("ns=2;s=DO").expect("node"),
                scale: 2.0,
                offset: 0.5,
            },
            Mapping {
                point_id: "aerobic.kla".to_owned(),
                node_id: NodeId::from_str("ns=2;s=KLa").expect("node"),
                scale: 1.0,
                offset: 0.0,
            },
            Mapping {
                point_id: "aerobic.note".to_owned(),
                node_id: NodeId::from_str("ns=2;s=Note").expect("node"),
                scale: 1.0,
                offset: 0.0,
            },
        ];
        let values = vec![
            DataValue::new_now_status(2.0_f64, StatusCode::Good),
            DataValue::new_now_status(7.0_f64, StatusCode::BadNotConnected),
            DataValue::new_now_status("not-a-number", StatusCode::Good),
        ];
        let readings = read_values(&mappings, values);
        assert_eq!(readings.len(), 3);

        assert_eq!(readings[0]["point_id"], "aerobic.do");
        assert_eq!(readings[0]["quality"], "good");
        assert_eq!(readings[0]["status"], "Good");
        assert!((readings[0]["value"].as_f64().unwrap() - 4.5).abs() < 1e-9);

        assert_eq!(readings[1]["point_id"], "aerobic.kla");
        assert_eq!(readings[1]["quality"], "bad");
        assert!(readings[1]["value"].is_null());
        assert!(readings[1]["status"].as_str().unwrap().contains("Bad"));

        assert_eq!(readings[2]["point_id"], "aerobic.note");
        assert_eq!(readings[2]["quality"], "bad");
        assert_eq!(readings[2]["status"], "NonNumeric");
        assert!(readings[2]["value"].is_null());
    }

    #[test]
    fn subscribe_only_enables_runtime() {
        let config = json!({
            "endpoint":"opc.tcp://127.0.0.1:4842",
            "subscribe":[{"point_id":"aerobic.do","node_id":"ns=2;s=DO"}]
        });
        assert!(enabled(&config));
        assert!(mappings(&config).expect("reads").is_empty());
        assert_eq!(subscription_items(&config).expect("subscribes").len(), 1);
    }

    #[test]
    fn endpoint_requires_opc_tcp_scheme() {
        assert!(endpoint(&json!({"endpoint":"http://127.0.0.1:4841"})).is_err());
        assert!(endpoint(&json!({"endpoint":"opc.tcp://127.0.0.1:4841"})).is_ok());
    }

    #[test]
    fn empty_read_is_not_enabled() {
        assert!(!enabled(
            &json!({"endpoint":"opc.tcp://127.0.0.1:4841","read":[]})
        ));
    }

    #[test]
    fn write_mapping_and_value_encoding_are_checked() {
        let config = json!({"write":[{"point_id":"aerobic.do","node_id":"ns=2;s=DO_SP","scale":0.1,"value_type":"float"}]});
        let mappings = write_mappings(&config).expect("writes");
        assert_eq!(mappings.len(), 1);
        let (raw, variant) = encode_write_value(&mappings[0], 2.0).expect("encode");
        assert!((raw - 20.0).abs() < 1e-9);
        assert!(matches!(variant, Variant::Float(value) if (value - 20.0).abs() < 1e-5));
        assert!(write_mappings(
            &json!({"write":[{"point_id":"x","node_id":"ns=2;s=X","value_type":"boolean"}]})
        )
        .is_err());
        assert!(write_mappings(
            &json!({"write":[{"point_id":"x","node_id":"ns=2;s=X"},{"point_id":"x","node_id":"ns=2;s=Y"}]})
        )
        .is_err());
        assert!(encode_write_value(&mappings[0], f64::NAN).is_err());
    }

    #[tokio::test]
    async fn opcua_write_requires_insecure_opt_in() {
        let config = json!({
            "endpoint":"opc.tcp://127.0.0.1:1",
            "allow_insecure_write": false,
            "write":[{"point_id":"aerobic.do","node_id":"ns=2;s=DO_SP"}]
        });
        let error = write_once(&config, "aerobic.do", 1.0)
            .await
            .expect_err("insecure write must be refused");
        assert!(error.contains("allow_insecure_write=true"));
    }

    #[test]
    fn security_profile_requires_policy_and_mode_consistency() {
        let none = security_profile(&json!({"security_policy":"None"})).expect("none");
        assert_eq!(none.policy, "None");
        assert_eq!(none.mode, "None");
        assert_eq!(none.auth, "anonymous");
        assert!(!none.secure_write_ready());

        let secure = security_profile(&json!({
            "security_policy":"Basic256Sha256",
            "security_mode":"SignAndEncrypt",
            "username":"operator",
            "password":"secret",
            "certificate_path":"/tmp/client.der",
            "private_key_path":"/tmp/client.key",
            "trust_server_certs":false,
            "verify_server_certs":true
        }))
        .expect("secure");
        assert_eq!(secure.policy, "Basic256Sha256");
        assert_eq!(secure.mode, "SignAndEncrypt");
        assert_eq!(secure.auth, "username");
        assert!(secure.secure_write_ready());
        assert!(secure.verify_server_certs);
        assert!(!secure.trust_server_certs);
        let sample = security_profile(&json!({
            "security_policy":"Basic256Sha256",
            "security_mode":"SignAndEncrypt",
            "username":"operator",
            "password":"secret"
        }))
        .expect("sample");
        assert!(!sample.secure_write_ready());
        let relaxed = security_profile(&json!({
            "security_policy":"Basic256Sha256",
            "security_mode":"SignAndEncrypt",
            "username":"operator",
            "password":"secret",
            "certificate_path":"/tmp/client.der",
            "private_key_path":"/tmp/client.key",
            "trust_server_certs":true,
            "verify_server_certs":false
        }))
        .expect("relaxed");
        assert!(!relaxed.secure_write_ready());
        let signed = security_profile(&json!({
            "security_policy":"Basic256Sha256",
            "security_mode":"Sign",
            "username":"operator",
            "password":"secret",
            "certificate_path":"/tmp/client.der",
            "private_key_path":"/tmp/client.key",
            "trust_server_certs":false,
            "verify_server_certs":true
        }))
        .expect("signed");
        assert!(!signed.secure_write_ready());

        assert!(security_profile(&json!({
            "security_policy":"None","security_mode":"Sign"
        }))
        .is_err());
        assert!(security_profile(&json!({
            "security_policy":"Basic256Sha256","security_mode":"None"
        }))
        .is_err());
        assert!(security_profile(&json!({
            "security_policy":"Basic256Sha256","username":"operator"
        }))
        .is_err());
        assert!(security_profile(&json!({
            "security_policy":"Basic256Sha256","certificate_path":"/tmp/client.der"
        }))
        .is_err());
    }

    #[test]
    fn secure_profile_is_visible_without_secrets() {
        let summary = summary(&json!({
            "security_policy":"Basic256Sha256",
            "security_mode":"SignAndEncrypt",
            "username":"operator",
            "password":"secret",
            "certificate_path":"/tmp/client.der",
            "private_key_path":"/tmp/client.key",
            "trust_server_certs":false,
            "verify_server_certs":true
        }));
        assert_eq!(summary["security_policy"], "Basic256Sha256");
        assert_eq!(summary["security_mode"], "SignAndEncrypt");
        assert_eq!(summary["auth"], "username");
        assert_eq!(summary["certificate_configured"], true);
        assert_eq!(summary["secure_write_ready"], true);
        let text = summary.to_string();
        assert!(!text.contains("secret"));
        assert!(!text.contains("operator"));
    }

    #[tokio::test]
    async fn empty_read_is_not_connected() {
        let result = check_config(&json!({
            "endpoint":"opc.tcp://127.0.0.1:4841",
            "read":[]
        }))
        .await;
        assert_eq!(result["connected"], false);
        assert_eq!(result["values"], json!([]));
    }

    #[test]
    fn access_level_flags_are_explicit() {
        assert_eq!(access_level_flags(0), Vec::<&str>::new());
        assert_eq!(
            access_level_flags(0x03),
            vec!["CurrentRead", "CurrentWrite"]
        );
        assert_eq!(
            access_level_flags(0x7f),
            vec![
                "CurrentRead",
                "CurrentWrite",
                "HistoryRead",
                "HistoryWrite",
                "SemanticChange",
                "StatusWrite",
                "TimestampWrite"
            ]
        );
    }

    #[test]
    fn access_level_value_rejects_bad_status_and_non_byte() {
        assert_eq!(
            access_level_value(&DataValue::value_only(Variant::Byte(3))),
            Some(3)
        );
        assert_eq!(
            access_level_value(&DataValue::new_now_status(
                Variant::Byte(3),
                StatusCode::Bad
            )),
            None
        );
        assert_eq!(
            access_level_value(&DataValue::value_only(Variant::Double(3.0))),
            None
        );
    }

    #[tokio::test]
    async fn browse_rejects_invalid_limits_before_connecting() {
        let config = json!({"endpoint":"opc.tcp://127.0.0.1:1"});
        let error = browse(&config, "i=abc", 1, 200, 100)
            .await
            .expect_err("invalid node id");
        assert!(error.contains("invalid browse root"), "{error}");
        let error = browse(&config, "i=85", 7, 200, 100)
            .await
            .expect_err("invalid depth");
        assert!(error.contains("depth"), "{error}");
        let error = browse(&config, "i=85", 1, 0, 100)
            .await
            .expect_err("invalid max_nodes");
        assert!(error.contains("max_nodes"), "{error}");
        let error = browse(&config, "i=85", 1, 200, 0)
            .await
            .expect_err("invalid max_references");
        assert!(error.contains("max_references"), "{error}");
    }
}

#[cfg(test)]
mod validate_config_tests {
    use super::*;

    #[test]
    fn validate_config_accepts_reads_and_writes_and_rejects_bad_mappings() {
        let valid = serde_json::json!({
            "endpoint": "opc.tcp://127.0.0.1:4840",
            "read": [{"point_id": "aerobic.do", "node_id": "ns=2;s=DO"}],
            "write": [{"point_id": "aerobic.do", "node_id": "ns=2;s=DO", "value_type": "double"}]
        });
        validate_config(&valid).expect("valid opcua schema");
        let duplicate = serde_json::json!({
            "endpoint": "opc.tcp://127.0.0.1:4840",
            "write": [
                {"point_id": "aerobic.do", "node_id": "ns=2;s=DO"},
                {"point_id": "aerobic.do", "node_id": "ns=2;s=DO2"}
            ]
        });
        assert!(validate_config(&duplicate).is_err());
        let bad_write_type = serde_json::json!({
            "endpoint": "opc.tcp://127.0.0.1:4840",
            "write": [{"point_id": "aerobic.do", "node_id": "ns=2;s=DO", "value_type": "string"}]
        });
        assert!(validate_config(&bad_write_type).is_err());
        assert!(validate_config(&serde_json::json!([])).is_err());
    }
}
