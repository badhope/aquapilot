//! Real OPC UA client session for read-only telemetry.
//!
//! This module deliberately uses the OPC UA binary protocol through the
//! `async-opcua` client: GetEndpoints, OpenSecureChannel, CreateSession,
//! ActivateSession and Read. A TCP connect alone is never reported as a
//! session.

use std::path::PathBuf;
use std::str::FromStr;
use std::sync::Arc;
use std::time::Duration;

use opcua::client::transport::TcpConnector;
use opcua::client::{ClientBuilder, ClientEndpoint, ClientUserToken, SessionEventLoop};
use opcua::crypto::SecurityPolicy;
use opcua::types::{
    AttributeId, DataValue, MessageSecurityMode, NodeId, NumericRange, ReadValueId, StatusCode,
    TimestampsToReturn, Variant, WriteValue,
};
use serde_json::{json, Value};

#[derive(Debug, Clone)]
pub enum OpcuaEvent {
    Connected,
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

pub fn enabled(config: &Value) -> bool {
    config
        .get("read")
        .and_then(Value::as_array)
        .map(|reads| !reads.is_empty())
        .unwrap_or(false)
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

fn security_profile(config: &Value) -> Result<SecurityProfile, String> {
    let policy_text = config
        .get("security_policy")
        .and_then(Value::as_str)
        .unwrap_or("None")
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
    let mode_text = config
        .get("security_mode")
        .and_then(Value::as_str)
        .unwrap_or(default_mode)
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

    let username = config
        .get("username")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned);
    let password = if username.is_some() {
        config
            .get("password")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned)
            .or_else(|| std::env::var("AQUAPILOT_OPCUA_PASSWORD").ok())
            .filter(|value| !value.is_empty())
    } else {
        None
    };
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

    let certificate_path = config
        .get("certificate_path")
        .and_then(Value::as_str)
        .map(PathBuf::from);
    let private_key_path = config
        .get("private_key_path")
        .and_then(Value::as_str)
        .map(PathBuf::from);
    if certificate_path.is_some() != private_key_path.is_some() {
        return Err(
            "opcua.certificate_path and opcua.private_key_path must be configured together"
                .to_owned(),
        );
    }
    let trust_server_certs = config
        .get("trust_server_certs")
        .and_then(Value::as_bool)
        .unwrap_or(policy == "None");
    let verify_server_certs = config
        .get("verify_server_certs")
        .and_then(Value::as_bool)
        .unwrap_or(policy != "None");
    let create_sample_keypair = config
        .get("create_sample_keypair")
        .and_then(Value::as_bool)
        .unwrap_or(certificate_path.is_none());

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

fn mappings(config: &Value) -> Result<Vec<Mapping>, String> {
    let reads = config
        .get("read")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut result = Vec::new();
    for read in reads {
        let point_id = read
            .get("point_id")
            .and_then(Value::as_str)
            .ok_or("opcua.read[].point_id is required")?
            .to_owned();
        let node_text = read
            .get("node_id")
            .and_then(Value::as_str)
            .ok_or("opcua.read[].node_id is required")?;
        let node_id = NodeId::from_str(node_text)
            .map_err(|error| format!("invalid OPC UA node_id {node_text}: {error}"))?;
        let scale = read.get("scale").and_then(Value::as_f64).unwrap_or(1.0);
        let offset = read.get("offset").and_then(Value::as_f64).unwrap_or(0.0);
        if !scale.is_finite() || scale == 0.0 || !offset.is_finite() {
            return Err(format!("invalid scale/offset for {point_id}"));
        }
        result.push(Mapping {
            point_id,
            node_id,
            scale,
            offset,
        });
    }
    Ok(result)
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
    let mut result = Vec::with_capacity(values.len());
    for (mapping, value) in mappings.iter().zip(values) {
        if let Some(status) = value.status {
            if status != StatusCode::Good {
                return Err(format!(
                    "OPC UA node {} returned status {status}",
                    mapping.point_id
                ));
            }
        }
        let raw = value
            .value
            .as_ref()
            .and_then(Variant::as_f64)
            .ok_or_else(|| format!("OPC UA node {} is not numeric", mapping.point_id))?;
        let converted = raw * mapping.scale + mapping.offset;
        if !converted.is_finite() {
            return Err(format!(
                "OPC UA node {} decoded to a non-finite value",
                mapping.point_id
            ));
        }
        result.push(json!({
            "point_id": mapping.point_id,
            "node_id": format!("{}", mapping.node_id),
            "raw": raw,
            "value": converted,
            "status": "Good",
        }));
    }
    Ok(result)
}

/// One connect/read/disconnect probe for CLI and acceptance checks.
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
            "error": "opcua.read is empty; no nodes to read",
        });
        merge_security(&mut result, &security);
        return result;
    }
    let result = match check_inner(config).await {
        Ok(values) => json!({
            "kind": "opcua",
            "mode": "real-opcua-session",
            "endpoint": endpoint,
            "connected": true,
            "values": values,
            "error": Value::Null,
        }),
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

async fn check_inner(config: &Value) -> Result<Vec<Value>, String> {
    let mappings = mappings(config)?;
    let timeout = timeout(config);
    let connection = connect(config).await?;
    let values = read_once(&connection.session, &mappings, timeout).await?;
    let _ = connection.session.disconnect().await;
    Ok(values)
}

/// Run a persistent OPC UA session, read all configured nodes every interval,
/// and reconnect only when the session fails. `max_polls` is for tests.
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
    if mappings.is_empty() {
        return Err("opcua.read is empty; runtime polling is disabled".to_owned());
    }
    let timeout = timeout(config);
    let connection = connect(config).await?;
    on_event(OpcuaEvent::Connected);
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
            .ok_or("opcua.write[].point_id is required")?
            .to_owned();
        let node_text = write
            .get("node_id")
            .and_then(Value::as_str)
            .ok_or("opcua.write[].node_id is required")?;
        let node_id = NodeId::from_str(node_text)
            .map_err(|error| format!("invalid OPC UA write node_id {node_text}: {error}"))?;
        let scale = write.get("scale").and_then(Value::as_f64).unwrap_or(1.0);
        let offset = write.get("offset").and_then(Value::as_f64).unwrap_or(0.0);
        if !scale.is_finite() || scale == 0.0 || !offset.is_finite() {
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
}
