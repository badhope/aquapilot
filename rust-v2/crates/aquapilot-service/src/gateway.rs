//! Fail-closed real-protocol connection checks.
//!
//! Modbus TCP and MQTT 3.1.1 are implemented directly (no simulator). OPC UA
//! is intentionally reported as unsupported until a real session handshake is
//! implemented; a bare TCP connect is not called an OPC UA connection.

use std::io::{BufReader, Read, Write};
use std::net::{IpAddr, TcpStream, ToSocketAddrs};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use rustls::pki_types::{CertificateDer, PrivateKeyDer, ServerName};
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone)]
pub enum MqttEvent {
    Connected,
    Message { topic: String, payload: Vec<u8> },
}

#[derive(Debug, Clone)]
struct MqttSettings {
    endpoint: String,
    broker: String,
    tls: bool,
    server_name: String,
    ca_cert_path: Option<PathBuf>,
    client_cert_path: Option<PathBuf>,
    client_key_path: Option<PathBuf>,
    server_cert_pins: Vec<[u8; 32]>,
    username: Option<String>,
    password: Option<String>,
    qos: u8,
}

trait MqttStream: Read + Write {}
impl<T: Read + Write> MqttStream for T {}

pub fn check(config_path: &std::path::Path) -> Result<Value, String> {
    let config: Value = serde_json::from_str(
        &std::fs::read_to_string(config_path).map_err(|error| error.to_string())?,
    )
    .map_err(|error| format!("invalid gateway config JSON: {error}"))?;
    Ok(check_config(&config, &config_path.display().to_string()))
}

pub fn check_config(config: &Value, source: &str) -> Value {
    check_config_excluding(config, source, &[])
}

pub fn check_config_excluding(config: &Value, source: &str, skip: &[&str]) -> Value {
    let mut adapters = Vec::new();
    if let Some(modbus) = config.get("modbus") {
        if !skip.contains(&"modbus") {
            adapters.push(check_modbus(modbus));
        }
    }
    if let Some(mqtt) = config.get("mqtt") {
        if !skip.contains(&"mqtt") && mqtt.get("enabled").and_then(Value::as_bool) != Some(false) {
            adapters.push(check_mqtt(mqtt));
        }
    }
    if let Some(opcua) = config.get("opcua") {
        if !skip.contains(&"opcua") {
            adapters.push(check_opcua(opcua));
        }
    }
    let all_connected = !adapters.is_empty()
        && adapters
            .iter()
            .all(|adapter| adapter["connected"].as_bool() == Some(true));
    json!({
        "schema": "aquapilot.gateway.check.v1",
        "service_version": env!("CARGO_PKG_VERSION"),
        "checked_at_unix": unix_now(),
        "config": source,
        "adapters": adapters,
        "all_connected": all_connected,
        "fail_closed": true,
        "excluded": skip,
        "scope": if skip.is_empty() { "all-configured-adapters" } else { "sync-adapters-excluding-async" },
        "note": "Only a completed protocol handshake is reported as connected. Sync checks exclude async OPC UA sessions; use gateway-check or the service runtime for OPC UA.",
    })
}

/// Full gateway check including a real OPC UA SecureChannel/Session/Read probe.
/// Modbus and MQTT remain sync probes; OPC UA is awaited and merged last.
pub async fn check_async(config_path: &std::path::Path) -> Result<Value, String> {
    let config: Value = serde_json::from_str(
        &std::fs::read_to_string(config_path).map_err(|error| error.to_string())?,
    )
    .map_err(|error| format!("invalid gateway config JSON: {error}"))?;
    let source = config_path.display().to_string();
    let mut result = check_config_excluding(&config, &source, &["opcua"]);
    if let Some(opcua) = config.get("opcua") {
        let adapter = crate::opcua::check_config(opcua).await;
        if let Some(list) = result["adapters"].as_array_mut() {
            list.push(adapter);
        }
    }
    let all_connected = result["adapters"]
        .as_array()
        .map(|adapters| {
            !adapters.is_empty()
                && adapters
                    .iter()
                    .all(|adapter| adapter["connected"].as_bool() == Some(true))
        })
        .unwrap_or(false);
    result["all_connected"] = json!(all_connected);
    result["excluded"] = json!([]);
    result["scope"] = json!("all-configured-adapters");
    result["checked_at_unix"] = json!(unix_now());
    result["note"] = json!("Only completed protocol handshakes are reported as connected. OPC UA is a real SecureChannel/Session/Read probe; MQTT is a real TLS or mTLS handshake + authenticated CONNACK.");
    Ok(result)
}

/// Browse a real OPC UA address space from the `opcua` section of a gateway
/// config. Unlike the sync check, this requires a secure session and does not
/// touch Modbus/MQTT.
pub async fn browse_async(
    config_path: &std::path::Path,
    root: &str,
    depth: usize,
    max_nodes: usize,
    max_references: u32,
) -> Result<Value, String> {
    let config: Value = serde_json::from_str(
        &std::fs::read_to_string(config_path).map_err(|error| error.to_string())?,
    )
    .map_err(|error| format!("invalid gateway config JSON: {error}"))?;
    let opcua = config
        .get("opcua")
        .ok_or_else(|| "gateway config has no opcua section".to_owned())?;
    crate::opcua::browse(opcua, root, depth, max_nodes, max_references).await
}

fn check_modbus(config: &Value) -> Value {
    let endpoint = config.get("endpoint").and_then(Value::as_str).unwrap_or("");
    let unit_raw = match config.get("unit") {
        None | Some(Value::Null) => 1,
        Some(value) => match value.as_u64() {
            Some(value) => value,
            None => {
                return json!({
                    "kind": "modbus",
                    "mode": "real-tcp",
                    "endpoint": endpoint,
                    "connected": false,
                    "unit": Value::Null,
                    "values": [],
                    "error": "modbus.unit must be an integer 0..255",
                })
            }
        },
    };
    let Ok(unit) = u8::try_from(unit_raw) else {
        return json!({
            "kind": "modbus",
            "mode": "real-tcp",
            "endpoint": endpoint,
            "connected": false,
            "unit": Value::Null,
            "values": [],
            "error": format!("modbus.unit {unit_raw} is outside 0..255"),
        });
    };
    let timeout = timeout(config);
    let reads = config
        .get("read")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    match modbus_read(endpoint, unit, timeout, &reads) {
        Ok(values) => json!({
            "kind": "modbus",
            "mode": "real-tcp",
            "endpoint": endpoint,
            "connected": true,
            "unit": unit,
            "values": values,
            "error": Value::Null,
        }),
        Err(error) => json!({
            "kind": "modbus",
            "mode": "real-tcp",
            "endpoint": endpoint,
            "connected": false,
            "values": [],
            "error": error,
        }),
    }
}

fn check_mqtt(config: &Value) -> Value {
    let broker = config.get("broker").and_then(Value::as_str).unwrap_or("");
    let client_id = match config.get("client_id") {
        None | Some(Value::Null) => "aquapilot-probe",
        Some(value) => match value.as_str() {
            Some(value) => value,
            None => {
                return json!({
                    "kind": "mqtt",
                    "mode": "real-mqtt-3.1.1",
                    "endpoint": broker,
                    "connected": false,
                    "client_id": Value::Null,
                    "values": [],
                    "error": "mqtt.client_id must be a string",
                })
            }
        },
    };
    let timeout = timeout(config);
    let security = mqtt_summary(config);
    let (connected, error) = match mqtt_connect(config, client_id, timeout) {
        Ok(()) => (true, Value::Null),
        Err(error) => (false, json!(error)),
    };
    let mode = if security["mtls"].as_bool() == Some(true) {
        "real-mqtt-3.1.1-mtls"
    } else if security["tls"].as_bool() == Some(true) {
        "real-mqtt-3.1.1-tls"
    } else {
        "real-mqtt-3.1.1"
    };
    json!({
        "kind": "mqtt",
        "mode": mode,
        "endpoint": broker,
        "connected": connected,
        "client_id": client_id,
        "tls": security["tls"].clone(),
        "tls_server_name": security["tls_server_name"].clone(),
        "tls_ca_configured": security["tls_ca_configured"].clone(),
        "mtls": security["mtls"].clone(),
        "client_cert_configured": security["client_cert_configured"].clone(),
        "tls_server_cert_pinned": security["tls_server_cert_pinned"].clone(),
        "tls_server_cert_pins": security["tls_server_cert_pins"].clone(),
        "auth": security["auth"].clone(),
        "username_configured": security["username_configured"].clone(),
        "qos": security["qos"].clone(),
        "error": error,
    })
}

fn check_opcua(config: &Value) -> Value {
    json!({
        "kind": "opcua",
        "mode": "unsupported",
        "endpoint": config.get("endpoint").and_then(Value::as_str).unwrap_or(""),
        "connected": false,
        "error": "OPC UA session is async; use gateway::check_async or the service runtime. A TCP connect would not be an OPC UA connection.",
    })
}

fn timeout(config: &Value) -> Duration {
    Duration::from_millis(
        (config
            .get("timeout_seconds")
            .and_then(Value::as_f64)
            .unwrap_or(2.0)
            * 1000.0)
            .clamp(200.0, 30_000.0) as u64,
    )
}

fn connect(endpoint: &str, timeout: Duration) -> Result<TcpStream, String> {
    let addresses: Vec<_> = endpoint
        .to_socket_addrs()
        .map_err(|error| format!("resolve {endpoint}: {error}"))?
        .collect();
    if addresses.is_empty() {
        return Err(format!("no address for {endpoint}"));
    }
    let mut last_error = None;
    for address in addresses {
        match TcpStream::connect_timeout(&address, timeout) {
            Ok(stream) => {
                stream
                    .set_read_timeout(Some(timeout))
                    .map_err(|error| error.to_string())?;
                stream
                    .set_write_timeout(Some(timeout))
                    .map_err(|error| error.to_string())?;
                return Ok(stream);
            }
            Err(error) => last_error = Some(format!("connect {endpoint} at {address}: {error}")),
        }
    }
    Err(last_error.unwrap_or_else(|| format!("connect {endpoint}: no usable address")))
}

fn modbus_read_u64(read: &Value, key: &str, index: usize, default: u64) -> Result<u64, String> {
    match read.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(value) => value
            .as_u64()
            .ok_or_else(|| format!("modbus.read[{index}] {key} must be an integer")),
    }
}

fn modbus_read_f64(read: &Value, key: &str, index: usize, default: f64) -> Result<f64, String> {
    match read.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(value) => value
            .as_f64()
            .filter(|value| value.is_finite())
            .ok_or_else(|| format!("modbus.read[{index}] {key} must be a finite number")),
    }
}

fn modbus_read(
    endpoint: &str,
    unit: u8,
    timeout: Duration,
    reads: &[Value],
) -> Result<Vec<Value>, String> {
    if reads.is_empty() {
        return Err("modbus.read is empty; nothing to verify".to_owned());
    }
    for (index, read) in reads.iter().enumerate() {
        let register = read
            .get("register")
            .and_then(Value::as_u64)
            .ok_or_else(|| format!("modbus.read[{index}] must declare register 0..65535"))?;
        if register > u16::MAX as u64 {
            return Err(format!(
                "modbus.read[{index}] register {register} is outside 0..65535"
            ));
        }
        if read
            .get("point_id")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|point| !point.is_empty())
            .is_none()
        {
            return Err(format!(
                "modbus.read[{index}] must declare a non-empty point_id"
            ));
        }
        let count = modbus_read_u64(read, "count", index, 1)?;
        if !(1..=125).contains(&count) {
            return Err(format!(
                "modbus.read[{index}] count {count} is outside 1..125"
            ));
        }
        if register as usize + count as usize > 65_536 {
            return Err(format!(
                "modbus.read[{index}] register window {}..{} exceeds 0..65535",
                register,
                register + count - 1
            ));
        }
        let scale = modbus_read_f64(read, "scale", index, 1.0)?;
        let offset = modbus_read_f64(read, "offset", index, 0.0)?;
        if scale == 0.0 || !scale.is_finite() || !offset.is_finite() {
            return Err(format!(
                "modbus.read[{index}] scale must be finite and non-zero; offset must be finite"
            ));
        }
    }
    let mut stream = connect(endpoint, timeout)?;
    let mut values = Vec::new();
    for (index, read) in reads.iter().enumerate() {
        let register = read
            .get("register")
            .and_then(Value::as_u64)
            .ok_or_else(|| format!("modbus.read[{index}] must declare register 0..65535"))?;
        if register > u16::MAX as u64 {
            return Err(format!(
                "modbus.read[{index}] register {register} is outside 0..65535"
            ));
        }
        let register = register as u16;
        let count = modbus_read_u64(read, "count", index, 1)?;
        if !(1..=125).contains(&count) {
            return Err(format!(
                "modbus.read[{index}] count {count} is outside 1..125"
            ));
        }
        if register as usize + count as usize > 65_536 {
            return Err(format!(
                "modbus.read[{index}] register window {}..{} exceeds 0..65535",
                register,
                register as usize + count as usize - 1
            ));
        }
        let count = count as u16;
        let point = read
            .get("point_id")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|point| !point.is_empty())
            .ok_or_else(|| format!("modbus.read[{index}] must declare a non-empty point_id"))?;
        let scale = modbus_read_f64(read, "scale", index, 1.0)?;
        let offset = modbus_read_f64(read, "offset", index, 0.0)?;
        if scale == 0.0 || !scale.is_finite() || !offset.is_finite() {
            return Err(format!(
                "modbus.read[{index}] scale must be finite and non-zero; offset must be finite"
            ));
        }
        let transaction = (index + 1) as u16;
        let request = [
            transaction.to_be_bytes()[0],
            transaction.to_be_bytes()[1],
            0,
            0,
            0,
            6,
            unit,
            3,
            register.to_be_bytes()[0],
            register.to_be_bytes()[1],
            count.to_be_bytes()[0],
            count.to_be_bytes()[1],
        ];
        stream
            .write_all(&request)
            .map_err(|error| format!("write modbus read: {error}"))?;
        let mut header = [0_u8; 7];
        stream
            .read_exact(&mut header)
            .map_err(|error| format!("read modbus header: {error}"))?;
        let response_transaction = u16::from_be_bytes([header[0], header[1]]);
        let protocol = u16::from_be_bytes([header[2], header[3]]);
        let response_unit = header[6];
        if response_transaction != transaction || protocol != 0 || response_unit != unit {
            return Err(format!(
                "modbus read response transaction/unit mismatch: transaction {response_transaction}, unit {response_unit}"
            ));
        }
        let length = u16::from_be_bytes([header[4], header[5]]) as usize;
        if length == 3 {
            // Exception response: unit + 0x83 + exception code.
            let mut exception = [0_u8; 2];
            stream
                .read_exact(&mut exception)
                .map_err(|error| format!("read modbus exception body: {error}"))?;
            if exception[0] != 0x83 {
                return Err(format!(
                    "modbus read returned a 3-byte non-exception frame: function 0x{:02x}",
                    exception[0]
                ));
            }
            return Err(format!(
                "modbus read exception: function 0x83, code 0x{:02x}",
                exception[1]
            ));
        }
        // FC03 response: unit + function + byte-count + 2*count bytes. Reject
        // an oversized or truncated frame before allocating or reading it.
        let expected = 3 + count as usize * 2;
        if length != expected {
            return Err(format!(
                "modbus read response length {length} does not match expected {expected}"
            ));
        }
        let mut body = vec![0_u8; length.saturating_sub(1)];
        stream
            .read_exact(&mut body)
            .map_err(|error| format!("read modbus body: {error}"))?;
        if body.first() != Some(&3) {
            return Err(format!(
                "modbus exception/function mismatch: {}",
                body.first().copied().unwrap_or(0)
            ));
        }
        let byte_count = *body.get(1).ok_or("modbus response has no byte count")? as usize;
        if byte_count != count as usize * 2 {
            return Err(format!(
                "modbus response byte count {byte_count} does not match requested {} registers",
                count
            ));
        }
        let registers = body
            .get(2..2 + byte_count)
            .ok_or("modbus response byte count exceeds payload")?;
        let raw = u16::from_be_bytes([registers[0], registers[1]]);
        let value = raw as f64 * scale + offset;
        if !value.is_finite() {
            return Err(format!("modbus.read[{index}] decoded value is not finite"));
        }
        values.push(json!({
            "point_id": point,
            "register": register,
            "raw": raw,
            "value": value,
        }));
    }
    Ok(values)
}

pub fn modbus_write(
    endpoint: &str,
    unit: u8,
    timeout: Duration,
    register: u16,
    value: u16,
) -> Result<(), String> {
    let mut stream = connect(endpoint, timeout)?;
    let transaction: u16 = 1;
    let request = [
        transaction.to_be_bytes()[0],
        transaction.to_be_bytes()[1],
        0,
        0,
        0,
        6,
        unit,
        6,
        register.to_be_bytes()[0],
        register.to_be_bytes()[1],
        value.to_be_bytes()[0],
        value.to_be_bytes()[1],
    ];
    stream
        .write_all(&request)
        .map_err(|error| format!("write modbus request: {error}"))?;
    let mut header = [0_u8; 7];
    stream
        .read_exact(&mut header)
        .map_err(|error| format!("read modbus header: {error}"))?;
    let response_transaction = u16::from_be_bytes([header[0], header[1]]);
    let protocol = u16::from_be_bytes([header[2], header[3]]);
    let response_unit = header[6];
    if response_transaction != transaction || protocol != 0 || response_unit != unit {
        return Err(format!(
            "modbus write response transaction/unit mismatch: transaction {response_transaction}, unit {response_unit}"
        ));
    }
    let length = u16::from_be_bytes([header[4], header[5]]) as usize;
    if length == 3 {
        // Exception response: unit + 0x86 + exception code.
        let mut exception = [0_u8; 2];
        stream
            .read_exact(&mut exception)
            .map_err(|error| format!("read modbus exception body: {error}"))?;
        if exception[0] != 0x86 {
            return Err(format!(
                "modbus write returned a 3-byte non-exception frame: function 0x{:02x}",
                exception[0]
            ));
        }
        return Err(format!(
            "modbus write exception: function 0x86, code 0x{:02x}",
            exception[1]
        ));
    }
    // FC06 response echoes unit + function + register + value.
    if length != 6 {
        return Err(format!(
            "modbus write response length {length} does not match expected 6"
        ));
    }
    let mut body = vec![0_u8; length.saturating_sub(1)];
    stream
        .read_exact(&mut body)
        .map_err(|error| format!("read modbus body: {error}"))?;
    if body.first() != Some(&6) {
        return Err(format!(
            "modbus write exception/function mismatch: {}",
            body.first().copied().unwrap_or(0)
        ));
    }
    let echoed_register = u16::from_be_bytes([
        *body.get(1).ok_or("modbus write echo missing register")?,
        *body.get(2).ok_or("modbus write echo missing register")?,
    ]);
    let echoed_value = u16::from_be_bytes([
        *body.get(3).ok_or("modbus write echo missing value")?,
        *body.get(4).ok_or("modbus write echo missing value")?,
    ]);
    if echoed_register != register || echoed_value != value {
        return Err("modbus write echo does not match request".to_owned());
    }
    Ok(())
}

fn mqtt_broker_host(broker: &str) -> String {
    if let Some(rest) = broker.strip_prefix('[') {
        return rest.split(']').next().unwrap_or(rest).to_owned();
    }
    broker
        .rsplit_once(':')
        .map(|(host, _)| host)
        .unwrap_or(broker)
        .to_owned()
}

fn mqtt_optional_path(config: &Value, key: &str) -> Result<Option<PathBuf>, String> {
    match config.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => {
            let path = value
                .as_str()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .ok_or_else(|| format!("mqtt.{key} must be a non-empty path"))?;
            Ok(Some(PathBuf::from(path)))
        }
    }
}

fn mqtt_pin_bytes(value: &str) -> Result<[u8; 32], String> {
    let compact: String = value
        .chars()
        .filter(|character| !matches!(character, ':' | ' ' | '\t' | '\n' | '\r'))
        .collect();
    if compact.len() != 64 || !compact.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("mqtt.server_cert_sha256 must contain 64 hex characters".to_owned());
    }
    let mut pin = [0_u8; 32];
    for (index, slot) in pin.iter_mut().enumerate() {
        *slot = u8::from_str_radix(&compact[index * 2..index * 2 + 2], 16)
            .map_err(|error| format!("parse mqtt.server_cert_sha256: {error}"))?;
    }
    Ok(pin)
}

fn mqtt_server_cert_pins(config: &Value) -> Result<Vec<[u8; 32]>, String> {
    let Some(value) = config.get("server_cert_sha256") else {
        return Ok(Vec::new());
    };
    match value {
        Value::Null => Ok(Vec::new()),
        Value::String(value) => Ok(vec![mqtt_pin_bytes(value)?]),
        Value::Array(values) => {
            if values.is_empty() {
                return Err("mqtt.server_cert_sha256 array must not be empty".to_owned());
            }
            if values.len() > 4 {
                return Err("mqtt.server_cert_sha256 supports at most 4 pins".to_owned());
            }
            values
                .iter()
                .map(|value| {
                    let value = value.as_str().ok_or_else(|| {
                        "mqtt.server_cert_sha256 array values must be strings".to_owned()
                    })?;
                    mqtt_pin_bytes(value)
                })
                .collect()
        }
        _ => Err("mqtt.server_cert_sha256 must be a hex string or non-empty array".to_owned()),
    }
}

fn into_nonempty(value: String) -> Option<String> {
    if value.is_empty() {
        None
    } else {
        Some(value)
    }
}

fn mqtt_default_port(broker: String, tls: bool) -> String {
    let default_port = if tls { 8883 } else { 1883 };
    let has_port = if broker.starts_with('[') {
        broker
            .rfind(']')
            .map(|end| broker[end + 1..].starts_with(':'))
            .unwrap_or(false)
    } else {
        broker.matches(':').count() == 1
    };
    if has_port {
        broker
    } else {
        format!("{broker}:{default_port}")
    }
}

fn mqtt_settings(config: &Value) -> Result<MqttSettings, String> {
    let endpoint = config
        .get("broker")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| "mqtt.broker is required".to_owned())?
        .to_owned();
    let (broker, scheme_tls) = if let Some(rest) = endpoint.strip_prefix("mqtts://") {
        (rest.to_owned(), true)
    } else if let Some(rest) = endpoint.strip_prefix("mqtt://") {
        (rest.to_owned(), false)
    } else {
        (endpoint.clone(), false)
    };
    if broker.is_empty() {
        return Err("mqtt.broker has an empty host".to_owned());
    }
    if broker.contains('/') || broker.chars().any(char::is_whitespace) {
        return Err("mqtt.broker must be host[:port] (or mqtt(s)://host[:port]) without a path or whitespace".to_owned());
    }
    let tls_flag = match config.get("tls") {
        None | Some(Value::Null) => None,
        Some(value) => Some(
            value
                .as_bool()
                .ok_or_else(|| "mqtt.tls must be a boolean".to_owned())?,
        ),
    };
    if scheme_tls && tls_flag == Some(false) {
        return Err("mqtts:// requires mqtt.tls=true".to_owned());
    }
    let tls = scheme_tls || tls_flag.unwrap_or(false);
    let broker = mqtt_default_port(broker, tls);
    let ca_cert_path = mqtt_optional_path(config, "ca_cert_path")?;
    if !tls && ca_cert_path.is_some() {
        return Err("mqtt.ca_cert_path requires mqtt.tls=true".to_owned());
    }
    let client_cert_path = mqtt_optional_path(config, "client_cert_path")?;
    let client_key_path = mqtt_optional_path(config, "client_key_path")?;
    match (&client_cert_path, &client_key_path) {
        (None, None) => {}
        (Some(_), Some(_)) => {}
        (Some(_), None) => {
            return Err(
                "mqtt.client_cert_path is configured without mqtt.client_key_path".to_owned(),
            )
        }
        (None, Some(_)) => {
            return Err(
                "mqtt.client_key_path is configured without mqtt.client_cert_path".to_owned(),
            )
        }
    }
    if !tls && (client_cert_path.is_some() || client_key_path.is_some()) {
        return Err("mqtt client certificate requires mqtt.tls=true".to_owned());
    }
    let server_cert_pins = mqtt_server_cert_pins(config)?;
    if !tls && !server_cert_pins.is_empty() {
        return Err("mqtt.server_cert_sha256 requires mqtt.tls=true".to_owned());
    }
    let host = mqtt_broker_host(&broker);
    let server_name = match config.get("server_name") {
        None | Some(Value::Null) => host.clone(),
        Some(value) => value
            .as_str()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .ok_or_else(|| "mqtt.server_name must be a non-empty string".to_owned())?
            .to_owned(),
    };
    if !tls
        && config
            .get("server_name")
            .map(|value| !value.is_null())
            .unwrap_or(false)
    {
        return Err("mqtt.server_name requires mqtt.tls=true".to_owned());
    }
    let username = match config.get("username") {
        None | Some(Value::Null) => None,
        Some(value) => {
            let username = value
                .as_str()
                .ok_or_else(|| "mqtt.username must be a string".to_owned())?
                .trim()
                .to_owned();
            into_nonempty(username)
        }
    };
    let password = match config.get("password") {
        None | Some(Value::Null) => None,
        Some(value) => {
            let password = value
                .as_str()
                .ok_or_else(|| "mqtt.password must be a string".to_owned())?
                .to_owned();
            into_nonempty(password)
        }
    };
    let credentials = match (username, password) {
        (None, None) => (None, None),
        (Some(username), Some(password)) => (Some(username), Some(password)),
        (Some(_), None) => {
            return Err("mqtt.username is configured without mqtt.password".to_owned())
        }
        (None, Some(_)) => {
            return Err("mqtt.password is configured without mqtt.username".to_owned())
        }
    };
    let qos = match config.get("qos") {
        None | Some(Value::Null) => 1,
        Some(value) => value
            .as_u64()
            .filter(|value| *value <= 1)
            .ok_or_else(|| "mqtt.qos must be the integer 0 or 1".to_owned())?,
    };
    Ok(MqttSettings {
        endpoint,
        broker,
        tls,
        server_name,
        ca_cert_path,
        client_cert_path,
        client_key_path,
        server_cert_pins,
        username: credentials.0,
        password: credentials.1,
        qos: qos as u8,
    })
}

/// Public, non-secret MQTT transport/auth summary for CLI/API/UI surfaces.
pub fn mqtt_summary(config: &Value) -> Value {
    match mqtt_settings(config) {
        Ok(settings) => json!({
            "endpoint": settings.endpoint,
            "tls": settings.tls,
            "tls_server_name": if settings.tls { json!(settings.server_name) } else { Value::Null },
            "tls_ca_configured": settings.ca_cert_path.is_some(),
            "mtls": settings.client_cert_path.is_some(),
            "client_cert_configured": settings.client_cert_path.is_some(),
            "client_key_configured": settings.client_key_path.is_some(),
            "tls_server_cert_pinned": !settings.server_cert_pins.is_empty(),
            "tls_server_cert_pins": settings.server_cert_pins.len(),
            "auth": if settings.username.is_some() { "username" } else { "anonymous" },
            "username_configured": settings.username.is_some(),
            "qos": settings.qos,
        }),
        Err(error) => json!({
            "endpoint": config.get("broker").and_then(Value::as_str).unwrap_or(""),
            "tls": config.get("tls").and_then(Value::as_bool).unwrap_or(false),
            "mtls": false,
            "tls_server_cert_pinned": false,
            "tls_server_cert_pins": 0,
            "auth": "unknown",
            "qos": config.get("qos").and_then(Value::as_u64).unwrap_or(0),
            "error": error,
        }),
    }
}

fn mqtt_server_name(settings: &MqttSettings) -> Result<ServerName<'static>, String> {
    if let Ok(ip) = settings.server_name.parse::<IpAddr>() {
        return Ok(ServerName::from(ip));
    }
    ServerName::try_from(settings.server_name.clone()).map_err(|error| {
        format!(
            "invalid mqtt.server_name {:?}: {error}",
            settings.server_name
        )
    })
}

fn mqtt_client_auth(
    settings: &MqttSettings,
) -> Result<Option<(Vec<CertificateDer<'static>>, PrivateKeyDer<'static>)>, String> {
    let (Some(cert_path), Some(key_path)) = (&settings.client_cert_path, &settings.client_key_path)
    else {
        return Ok(None);
    };
    let cert_file = std::fs::File::open(cert_path).map_err(|error| {
        format!(
            "read mqtt.client_cert_path {}: {error}",
            cert_path.display()
        )
    })?;
    let certs: Vec<CertificateDer<'static>> = rustls_pemfile::certs(&mut BufReader::new(cert_file))
        .collect::<Result<_, _>>()
        .map_err(|error| {
            format!(
                "parse mqtt.client_cert_path {}: {error}",
                cert_path.display()
            )
        })?;
    if certs.is_empty() {
        return Err(format!(
            "mqtt.client_cert_path {} has no CERTIFICATE blocks",
            cert_path.display()
        ));
    }
    let key_file = std::fs::File::open(key_path)
        .map_err(|error| format!("read mqtt.client_key_path {}: {error}", key_path.display()))?;
    let key = rustls_pemfile::private_key(&mut BufReader::new(key_file))
        .map_err(|error| format!("parse mqtt.client_key_path {}: {error}", key_path.display()))?
        .ok_or_else(|| {
            format!(
                "mqtt.client_key_path {} has no private key block",
                key_path.display()
            )
        })?;
    Ok(Some((certs, key)))
}

fn mqtt_ca_certs(path: &std::path::Path) -> Result<Vec<CertificateDer<'static>>, String> {
    let bytes = std::fs::read(path)
        .map_err(|error| format!("read mqtt.ca_cert_path {}: {error}", path.display()))?;
    if bytes
        .windows(27)
        .any(|window| window == b"-----BEGIN CERTIFICATE-----")
    {
        let certs = rustls_pemfile::certs(&mut BufReader::new(bytes.as_slice()))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| format!("parse mqtt.ca_cert_path {}: {error}", path.display()))?;
        if certs.is_empty() {
            return Err(format!(
                "mqtt.ca_cert_path {} has no CERTIFICATE blocks",
                path.display()
            ));
        }
        Ok(certs)
    } else {
        Ok(vec![CertificateDer::from(bytes)])
    }
}

fn mqtt_stream(
    settings: &MqttSettings,
    connect_timeout: Duration,
    read_timeout: Duration,
) -> Result<Box<dyn MqttStream>, String> {
    let client_auth = if settings.tls {
        mqtt_client_auth(settings)?
    } else {
        None
    };
    let tcp = connect(&settings.broker, connect_timeout)?;
    if !settings.tls {
        tcp.set_read_timeout(Some(read_timeout))
            .map_err(|error| error.to_string())?;
        return Ok(Box::new(tcp));
    }

    let mut roots = RootCertStore::empty();
    if let Some(path) = &settings.ca_cert_path {
        for cert in mqtt_ca_certs(path)? {
            roots
                .add(cert)
                .map_err(|error| format!("parse mqtt.ca_cert_path {}: {error}", path.display()))?;
        }
    } else {
        roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    }
    let builder = ClientConfig::builder().with_root_certificates(roots);
    let config = match client_auth {
        Some((certs, key)) => builder
            .with_client_auth_cert(certs, key)
            .map_err(|error| format!("configure MQTT client certificate: {error}"))?,
        None => builder.with_no_client_auth(),
    };
    let server_name = mqtt_server_name(settings)?;
    let connection = ClientConnection::new(Arc::new(config), server_name)
        .map_err(|error| format!("init MQTT TLS: {error}"))?;
    let mut tls = StreamOwned::new(connection, tcp);
    while tls.conn.is_handshaking() {
        tls.conn
            .complete_io(&mut tls.sock)
            .map_err(|error| format!("MQTT TLS handshake: {error}"))?;
    }
    if !settings.server_cert_pins.is_empty() {
        let cert = tls
            .conn
            .peer_certificates()
            .and_then(|certs| certs.first())
            .ok_or_else(|| "MQTT TLS handshake returned no server certificate".to_owned())?;
        let digest = Sha256::digest(cert.as_ref());
        if !settings
            .server_cert_pins
            .iter()
            .any(|pin| pin.as_slice() == digest.as_slice())
        {
            return Err(format!(
                "MQTT TLS server certificate pin mismatch: got {}",
                hex::encode(digest)
            ));
        }
    }
    tls.sock
        .set_read_timeout(Some(read_timeout))
        .map_err(|error| error.to_string())?;
    Ok(Box::new(tls))
}

fn mqtt_push_string(packet: &mut Vec<u8>, value: &str) -> Result<(), String> {
    if value.len() > u16::MAX as usize {
        return Err("MQTT string exceeds 65535 bytes".to_owned());
    }
    packet.extend_from_slice(&(value.len() as u16).to_be_bytes());
    packet.extend_from_slice(value.as_bytes());
    Ok(())
}

fn mqtt_connect(config: &Value, client_id: &str, timeout: Duration) -> Result<(), String> {
    if mqtt_topics(config).is_empty() {
        return Err("mqtt topics/read[].topic is empty; nothing to subscribe".to_owned());
    }
    let settings = mqtt_settings(config)?;
    let mut stream = mqtt_stream(&settings, timeout, timeout)?;
    mqtt_send_connect(&mut *stream, client_id, 30, &settings)?;
    mqtt_read_connack(&mut *stream)
}

fn mqtt_send_connect(
    stream: &mut dyn MqttStream,
    client_id: &str,
    keepalive: u16,
    settings: &MqttSettings,
) -> Result<(), String> {
    let mut flags = 0x02_u8; // clean session
    if settings.username.is_some() {
        flags |= 0x80;
    }
    if settings.password.is_some() {
        flags |= 0x40;
    }
    let mut packet = vec![
        0x10,
        0, // CONNECT, remaining length placeholder
        0,
        4,
        b'M',
        b'T',
        b'T',
        b'Q', // protocol name
        4,    // MQTT 3.1.1
        flags,
        keepalive.to_be_bytes()[0],
        keepalive.to_be_bytes()[1],
    ];
    mqtt_push_string(&mut packet, client_id)?;
    if let Some(username) = &settings.username {
        mqtt_push_string(&mut packet, username)?;
    }
    if let Some(password) = &settings.password {
        mqtt_push_string(&mut packet, password)?;
    }
    let remaining = packet.len() - 2;
    let length = mqtt_length_bytes(remaining)?;
    packet.splice(1..2, length);
    stream
        .write_all(&packet)
        .map_err(|error| format!("write MQTT CONNECT: {error}"))
}

fn mqtt_read_connack(stream: &mut dyn MqttStream) -> Result<(), String> {
    let mut connack = [0_u8; 4];
    stream
        .read_exact(&mut connack)
        .map_err(|error| format!("read MQTT CONNACK: {error}"))?;
    if connack[0] != 0x20 || connack[1] != 0x02 || connack[2] != 0x00 {
        return Err(format!(
            "invalid MQTT CONNACK header 0x{:02x}/{}/{}",
            connack[0], connack[1], connack[2]
        ));
    }
    let code = connack[3];
    if code != 0 {
        let reason = match code {
            1 => "unacceptable protocol version",
            2 => "identifier rejected",
            3 => "server unavailable",
            4 => "bad username or password",
            5 => "not authorized",
            _ => "unknown refusal",
        };
        return Err(format!("MQTT CONNACK refused with code {code} ({reason})"));
    }
    Ok(())
}

fn mqtt_length_bytes(value: usize) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::with_capacity(4);
    let mut remaining = value;
    loop {
        let mut byte = (remaining % 128) as u8;
        remaining /= 128;
        if remaining > 0 {
            byte |= 0x80;
        }
        bytes.push(byte);
        if remaining == 0 {
            break;
        }
        if bytes.len() == 4 {
            return Err("MQTT remaining length exceeds 4 bytes".to_owned());
        }
    }
    Ok(bytes)
}

pub(crate) fn mqtt_topics(config: &Value) -> Vec<String> {
    let mut topics: Vec<String> = Vec::new();
    let mut push = |topic: &str| {
        let topic = topic.trim();
        if !topic.is_empty() && !topics.iter().any(|value| value == topic) {
            topics.push(topic.to_owned());
        }
    };
    if let Some(list) = config.get("topics").and_then(Value::as_array) {
        for topic in list.iter().filter_map(Value::as_str) {
            push(topic);
        }
    }
    if let Some(topic) = config.get("topic").and_then(Value::as_str) {
        push(topic);
    }
    for read in config
        .get("read")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        if let Some(topic) = read.get("topic").and_then(Value::as_str) {
            push(topic);
        }
    }
    topics
}

fn mqtt_subscribe(stream: &mut dyn MqttStream, topics: &[String], qos: u8) -> Result<(), String> {
    if topics.is_empty() {
        return Err("mqtt topics/read[].topic is empty; nothing to subscribe".to_owned());
    }
    let mut packet = vec![0x82, 0, 0, 1]; // SUBSCRIBE, packet id 1
    for topic in topics {
        mqtt_push_string(&mut packet, topic)?;
        packet.push(qos);
    }
    let remaining = packet.len() - 2;
    let length = mqtt_length_bytes(remaining)?;
    packet.splice(1..2, length);
    stream
        .write_all(&packet)
        .map_err(|error| format!("write MQTT SUBSCRIBE: {error}"))?;
    let mut header = [0_u8; 1];
    stream
        .read_exact(&mut header)
        .map_err(|error| format!("read MQTT SUBACK header: {error}"))?;
    if header[0] != 0x90 {
        return Err(format!("expected SUBACK 0x90, got 0x{:02x}", header[0]));
    }
    let remaining = mqtt_read_remaining_length(stream)?;
    let expected = 2 + topics.len();
    if remaining != expected {
        return Err(format!(
            "MQTT SUBACK length {remaining} does not match requested {expected}"
        ));
    }
    let mut body = vec![0_u8; remaining];
    stream
        .read_exact(&mut body)
        .map_err(|error| format!("read MQTT SUBACK body: {error}"))?;
    if body.len() != expected || body[0..2] != [0, 1] {
        return Err("MQTT SUBACK packet id/length mismatch".to_owned());
    }
    let codes = &body[2..];
    if codes.contains(&0x80) {
        return Err("MQTT broker rejected a subscription".to_owned());
    }
    if codes.iter().any(|code| *code != qos) {
        return Err(format!(
            "MQTT broker granted QoS {codes:?}, requested QoS {qos}"
        ));
    }
    Ok(())
}

fn mqtt_read_remaining_length(stream: &mut dyn MqttStream) -> Result<usize, String> {
    let mut value = 0_usize;
    let mut multiplier = 1_usize;
    for _ in 0..4 {
        let mut byte = [0_u8; 1];
        stream
            .read_exact(&mut byte)
            .map_err(|error| format!("read MQTT remaining length: {error}"))?;
        value += ((byte[0] & 0x7f) as usize) * multiplier;
        if byte[0] & 0x80 == 0 {
            return Ok(value);
        }
        multiplier *= 128;
    }
    Err("MQTT remaining length exceeds 4 bytes".to_owned())
}

fn mqtt_packet(buffer: &mut Vec<u8>) -> Option<Result<(u8, Vec<u8>), String>> {
    if buffer.len() < 2 {
        return None;
    }
    let mut remaining = 0_usize;
    let mut multiplier = 1_usize;
    let mut length_bytes = 0_usize;
    for (index, byte) in buffer.iter().enumerate().take(5).skip(1) {
        remaining += ((*byte & 0x7f) as usize) * multiplier;
        if *byte & 0x80 == 0 {
            length_bytes = index;
            break;
        }
        multiplier *= 128;
    }
    if length_bytes == 0 {
        if buffer.len() >= 5 {
            return Some(Err("MQTT remaining length exceeds 4 bytes".to_owned()));
        }
        return None;
    }
    const MAX_MQTT_PACKET: usize = 1024 * 1024;
    if remaining > MAX_MQTT_PACKET {
        return Some(Err(format!(
            "MQTT packet remaining length {remaining} exceeds the {MAX_MQTT_PACKET}-byte limit"
        )));
    }
    let total = 1 + length_bytes + remaining;
    if buffer.len() < total {
        return None;
    }
    let header = buffer[0];
    let payload = buffer[1 + length_bytes..total].to_vec();
    buffer.drain(..total);
    Some(Ok((header, payload)))
}

fn mqtt_publish(header: u8, payload: &[u8]) -> Result<(String, u16, Vec<u8>), String> {
    if payload.len() < 2 {
        return Err("MQTT PUBLISH has no topic length".to_owned());
    }
    let topic_len = u16::from_be_bytes([payload[0], payload[1]]) as usize;
    if payload.len() < 2 + topic_len {
        return Err("MQTT PUBLISH topic is truncated".to_owned());
    }
    let topic = String::from_utf8(payload[2..2 + topic_len].to_vec())
        .map_err(|error| format!("MQTT PUBLISH topic is not UTF-8: {error}"))?;
    // MQTT topic names must not contain wildcard characters (wildcards are
    // only valid in subscriptions) or NUL, and the name may not be empty.
    if topic.is_empty() || topic.contains(['+', '#']) || topic.contains('\0') {
        return Err(format!(
            "MQTT PUBLISH topic {topic:?} is not a valid topic name"
        ));
    }
    let qos = (header >> 1) & 0x03;
    let mut position = 2 + topic_len;
    let packet_id = if qos > 0 {
        if payload.len() < position + 2 {
            return Err("MQTT PUBLISH packet id is missing".to_owned());
        }
        let id = u16::from_be_bytes([payload[position], payload[position + 1]]);
        if id == 0 {
            return Err("MQTT QoS PUBLISH packet id must not be zero".to_owned());
        }
        position += 2;
        id
    } else {
        0
    };
    if qos == 2 {
        return Err("MQTT QoS 2 PUBLISH is not supported by this subscriber".to_owned());
    }
    if qos == 3 {
        return Err("MQTT PUBLISH uses reserved QoS 3".to_owned());
    }
    Ok((topic, packet_id, payload[position..].to_vec()))
}

/// Open a real MQTT 3.1.1 session, subscribe to the configured topic filters,
/// and forward each PUBLISH payload. `max_messages` exists for deterministic tests;
/// production passes `None` and keeps consuming until the socket fails.
pub fn mqtt_consume<F>(
    config: &Value,
    max_messages: Option<usize>,
    mut on_event: F,
) -> Result<(), String>
where
    F: FnMut(MqttEvent),
{
    let base_client_id = config
        .get("client_id")
        .and_then(Value::as_str)
        .unwrap_or("aquapilot-service");
    let client_id = format!("{base_client_id}-runtime");
    let timeout = timeout(config);
    let topics = mqtt_topics(config);
    let settings = mqtt_settings(config)?;
    let mut stream = mqtt_stream(&settings, timeout, Duration::from_secs(1))?;
    mqtt_send_connect(&mut *stream, &client_id, 30, &settings)?;
    mqtt_read_connack(&mut *stream)?;
    mqtt_subscribe(&mut *stream, &topics, settings.qos)?;
    on_event(MqttEvent::Connected);
    let mut buffer = Vec::new();
    let mut messages = 0_usize;
    let mut last_ping = std::time::Instant::now();
    loop {
        if let Some(limit) = max_messages {
            if messages >= limit {
                return Ok(());
            }
        }
        let mut chunk = [0_u8; 4096];
        match stream.read(&mut chunk) {
            Ok(0) => return Err("MQTT broker closed the connection".to_owned()),
            Ok(size) => {
                buffer.extend_from_slice(&chunk[..size]);
            }
            Err(error)
                if error.kind() == std::io::ErrorKind::WouldBlock
                    || error.kind() == std::io::ErrorKind::TimedOut =>
            {
                if last_ping.elapsed() >= Duration::from_secs(15) {
                    stream
                        .write_all(&[0xc0, 0x00])
                        .map_err(|error| format!("write MQTT PINGREQ: {error}"))?;
                    last_ping = std::time::Instant::now();
                }
                continue;
            }
            Err(error) => return Err(format!("read MQTT packet: {error}")),
        }
        while let Some(packet) = mqtt_packet(&mut buffer) {
            let (header, payload) = packet?;
            match header >> 4 {
                3 => {
                    let (topic, packet_id, body) = mqtt_publish(header, &payload)?;
                    on_event(MqttEvent::Message {
                        topic,
                        payload: body,
                    });
                    // PUBACK after the consumer ran: a panic or process death
                    // before this point lets the broker redeliver at QoS 1
                    // instead of silently losing the message.
                    if (header >> 1) & 0x03 == 1 {
                        let ack = [
                            0x40,
                            0x02,
                            packet_id.to_be_bytes()[0],
                            packet_id.to_be_bytes()[1],
                        ];
                        stream
                            .write_all(&ack)
                            .map_err(|error| format!("write MQTT PUBACK: {error}"))?;
                    }
                    messages += 1;
                }
                13 => {}
                14 => return Err("MQTT broker sent DISCONNECT".to_owned()),
                other => {
                    tracing::debug!("ignoring MQTT packet type {other}");
                }
            }
        }
    }
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn modbus_read_uses_real_function_three_frames() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
        let endpoint = listener.local_addr().expect("addr").to_string();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            let mut request = [0_u8; 12];
            stream.read_exact(&mut request).expect("read request");
            assert_eq!(&request[7..], &[3, 0, 0, 0, 1]);
            let response = [0_u8, 1, 0, 0, 0, 5, 1, 3, 2, 0, 100];
            stream.write_all(&response).expect("write response");
        });
        let values = modbus_read(
            &endpoint,
            1,
            Duration::from_secs(2),
            &[json!({"point_id":"flow","register":0,"scale":0.1})],
        )
        .expect("modbus read");
        assert_eq!(values[0]["value"], 10.0);
        server.join().expect("server");
    }

    #[test]
    fn modbus_read_rejects_missing_point_without_connecting() {
        let error = modbus_read(
            "127.0.0.1:1",
            1,
            Duration::from_secs(2),
            &[json!({"register":0})],
        )
        .expect_err("missing point must fail");
        assert!(error.contains("point_id"), "{error}");
    }

    #[test]
    fn mqtt_connect_waits_for_connack() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
        let endpoint = listener.local_addr().expect("addr").to_string();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            let mut header = [0_u8; 2];
            stream.read_exact(&mut header).expect("header");
            assert_eq!(header[0], 0x10);
            let mut body = vec![0_u8; header[1] as usize];
            stream.read_exact(&mut body).expect("body");
            assert_eq!(body[7], 0xc2, "clean-session + username + password flags");
            assert!(body.windows(9).any(|window| window == b"aquapilot"));
            assert!(body.windows(6).any(|window| window == b"secret"));
            stream
                .write_all(&[0x20, 0x02, 0x00, 0x00])
                .expect("connack");
        });
        let config = json!({
            "broker": endpoint,
            "client_id": "aquapilot-test",
            "username": "aquapilot",
            "password": "secret",
            "read": [{"topic": "aquapilot/telemetry/effluent/cod", "point_id": "effluent.cod"}]
        });
        mqtt_connect(&config, "aquapilot-test", Duration::from_secs(2)).expect("mqtt");
        server.join().expect("server");
    }

    #[test]
    fn mqtt_consume_subscribes_and_forwards_publish() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
        let endpoint = listener.local_addr().expect("addr").to_string();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            let mut header = [0_u8; 2];
            stream.read_exact(&mut header).expect("connect header");
            assert_eq!(header[0], 0x10);
            let mut body = vec![0_u8; header[1] as usize];
            stream.read_exact(&mut body).expect("connect body");
            stream
                .write_all(&[0x20, 0x02, 0x00, 0x00])
                .expect("connack");
            let mut subscribe = [0_u8; 1];
            stream.read_exact(&mut subscribe).expect("subscribe header");
            assert_eq!(subscribe[0], 0x82);
            let remaining = mqtt_read_remaining_length(&mut stream).expect("subscribe length");
            let mut body = vec![0_u8; remaining];
            stream.read_exact(&mut body).expect("subscribe body");
            stream
                .write_all(&[0x90, 0x03, 0x00, 0x01, 0x01])
                .expect("suback");
            let payload = b"{\"value\":42.5}";
            let topic = b"aquapilot/telemetry/effluent/cod";
            let mut publish = vec![0x32, 0];
            let remaining = (4 + topic.len() + payload.len()) as u8;
            publish[1] = remaining;
            publish.extend_from_slice(&(topic.len() as u16).to_be_bytes());
            publish.extend_from_slice(topic);
            publish.extend_from_slice(&[0x00, 0x02]);
            publish.extend_from_slice(payload);
            stream.write_all(&publish).expect("publish");
            let mut ack = [0_u8; 4];
            stream.read_exact(&mut ack).expect("puback");
            assert_eq!(ack, [0x40, 0x02, 0x00, 0x02]);
        });
        let mut events = Vec::new();
        let config = json!({"broker": endpoint, "client_id": "aquapilot-test", "read":[{"topic":"aquapilot/telemetry/effluent/cod","point_id":"effluent.cod"}]});
        mqtt_consume(&config, Some(1), |event| events.push(event)).expect("consume");
        assert!(matches!(events.first(), Some(MqttEvent::Connected)));
        assert!(
            matches!(events.get(1), Some(MqttEvent::Message { topic, payload }) if topic == "aquapilot/telemetry/effluent/cod" && payload == b"{\"value\":42.5}")
        );
        server.join().expect("server");
    }

    #[test]
    fn mqtt_settings_require_tls_auth_and_qos_boundaries() {
        let valid = json!({
            "broker": "mqtts://broker.example.com:8883",
            "username": "aquapilot",
            "password": "secret",
            "qos": 1
        });
        let settings = mqtt_settings(&valid).expect("valid settings");
        assert!(settings.tls);
        assert_eq!(settings.broker, "broker.example.com:8883");
        assert_eq!(settings.server_name, "broker.example.com");
        assert_eq!(settings.username.as_deref(), Some("aquapilot"));
        assert_eq!(settings.qos, 1);

        assert!(mqtt_settings(
            &json!({"broker":"127.0.0.1:1883", "tls": true, "ca_cert_path": ""})
        )
        .is_err());
        assert!(mqtt_settings(
            &json!({"broker":"127.0.0.1:1883", "tls": false, "ca_cert_path": "/tmp/ca.der"})
        )
        .is_err());
        assert!(
            mqtt_settings(&json!({"broker":"127.0.0.1:1883", "username": "aquapilot"})).is_err()
        );
        assert!(mqtt_settings(&json!({"broker":"127.0.0.1:1883", "password": "secret"})).is_err());
        assert!(mqtt_settings(&json!({"broker":"127.0.0.1:1883", "qos": 2})).is_err());
        assert!(mqtt_settings(&json!({"broker":"127.0.0.1:1883", "qos": -1})).is_err());
        assert!(mqtt_settings(&json!({"broker":"mqtts://127.0.0.1:8883", "tls": false})).is_err());
        assert!(mqtt_settings(&json!({"broker":"mqtts://127.0.0.1:8883", "tls": "true"})).is_err());
        assert!(mqtt_settings(&json!({"broker":"mqtts://broker.example.com/mqtt"})).is_err());
        assert!(mqtt_settings(&json!({"broker":"127.0.0.1:1883", "username": 7})).is_err());
        let default_port =
            mqtt_settings(&json!({"broker":"mqtts://broker.example.com"})).expect("default port");
        assert_eq!(default_port.broker, "broker.example.com:8883");
        assert!(default_port.tls);

        let mtls = json!({
            "broker": "mqtts://broker.example.com:8883",
            "client_cert_path": "/tmp/aquapilot-client.pem",
            "client_key_path": "/tmp/aquapilot-client.key"
        });
        let mtls_settings = mqtt_settings(&mtls).expect("mtls settings");
        assert_eq!(
            mtls_settings.client_cert_path.as_deref(),
            Some(std::path::Path::new("/tmp/aquapilot-client.pem"))
        );
        assert_eq!(
            mtls_settings.client_key_path.as_deref(),
            Some(std::path::Path::new("/tmp/aquapilot-client.key"))
        );
        assert!(mqtt_settings(
            &json!({"broker":"mqtts://broker.example.com:8883", "client_cert_path": "/tmp/client.pem"})
        )
        .is_err());
        assert!(mqtt_settings(
            &json!({"broker":"mqtts://broker.example.com:8883", "client_key_path": "/tmp/client.key"})
        )
        .is_err());
        assert!(mqtt_settings(
            &json!({"broker":"127.0.0.1:1883", "client_cert_path": "/tmp/client.pem", "client_key_path": "/tmp/client.key"})
        )
        .is_err());

        let pinned = json!({
            "broker": "mqtts://broker.example.com:8883",
            "server_cert_sha256": "ab".repeat(32)
        });
        let pinned_settings = mqtt_settings(&pinned).expect("pinned settings");
        assert_eq!(pinned_settings.server_cert_pins.len(), 1);
        let two_pins = json!({
            "broker": "mqtts://broker.example.com:8883",
            "server_cert_sha256": ["ab".repeat(32), "cd".repeat(32)]
        });
        let two_pin_settings = mqtt_settings(&two_pins).expect("two pins");
        assert_eq!(two_pin_settings.server_cert_pins.len(), 2);
        let five_pins = vec!["ab".repeat(32); 5];
        assert!(mqtt_settings(
            &json!({"broker":"mqtts://broker.example.com:8883", "server_cert_sha256": five_pins})
        )
        .is_err());
        assert!(mqtt_settings(
            &json!({"broker":"mqtts://broker.example.com:8883", "server_cert_sha256": "xyz"})
        )
        .is_err());
        assert!(mqtt_settings(
            &json!({"broker":"mqtts://broker.example.com:8883", "server_cert_sha256": []})
        )
        .is_err());
        assert!(mqtt_settings(
            &json!({"broker":"mqtts://broker.example.com:8883", "server_cert_sha256": [1]})
        )
        .is_err());
        assert!(mqtt_settings(
            &json!({"broker":"127.0.0.1:1883", "server_cert_sha256": "ab".repeat(32)})
        )
        .is_err());

        let summary = mqtt_summary(&valid);
        assert_eq!(summary["tls"], true);
        assert_eq!(summary["mtls"], false);
        assert_eq!(summary["auth"], "username");
        assert_eq!(summary["qos"], 1);
        assert!(!summary.to_string().contains("secret"));
        let mtls_summary = mqtt_summary(&mtls);
        assert_eq!(mtls_summary["tls"], true);
        assert_eq!(mtls_summary["mtls"], true);
        assert_eq!(mtls_summary["client_cert_configured"], true);
        assert_eq!(mtls_summary["client_key_configured"], true);
        assert_eq!(mtls_summary["auth"], "anonymous");
        let pinned_summary = mqtt_summary(&pinned);
        assert_eq!(pinned_summary["tls_server_cert_pinned"], true);
        assert_eq!(pinned_summary["tls_server_cert_pins"], 1);
        let anonymous = mqtt_summary(&json!({"broker":"127.0.0.1:1883"}));
        assert_eq!(anonymous["tls_server_cert_pinned"], false);
        assert_eq!(anonymous["tls_server_cert_pins"], 0);
        assert_eq!(anonymous["tls"], false);
        assert_eq!(anonymous["mtls"], false);
        assert_eq!(anonymous["auth"], "anonymous");
        assert_eq!(anonymous["qos"], 1);
    }

    #[test]
    fn mqtt_subscribe_fails_closed_when_broker_downgrades_qos() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
        let endpoint = listener.local_addr().expect("addr").to_string();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            stream
                .write_all(&[0x20, 0x02, 0x00, 0x00])
                .expect("connack");
            let mut header = [0_u8; 1];
            stream.read_exact(&mut header).expect("subscribe header");
            assert_eq!(header[0], 0x82);
            let remaining = mqtt_read_remaining_length(&mut stream).expect("length");
            let mut body = vec![0_u8; remaining];
            stream.read_exact(&mut body).expect("body");
            stream
                .write_all(&[0x90, 0x03, 0x00, 0x01, 0x00])
                .expect("suback-qos0");
        });
        let mut stream = connect(&endpoint, Duration::from_secs(2)).expect("connect");
        mqtt_read_connack(&mut stream).expect("connack");
        let error = mqtt_subscribe(&mut stream, &["aquapilot/telemetry/#".to_owned()], 1)
            .expect_err("QoS downgrade must be refused");
        assert!(error.contains("granted QoS"), "{error}");
        server.join().expect("server");
    }

    #[test]
    fn mqtt_topic_filter_matches_wildcards() {
        let config = json!({"topics":["aquapilot/telemetry/#"],"read":[{"topic":"aquapilot/telemetry/effluent/cod","point_id":"effluent.cod"}]});
        assert_eq!(
            mqtt_topics(&config),
            vec![
                "aquapilot/telemetry/#".to_owned(),
                "aquapilot/telemetry/effluent/cod".to_owned()
            ]
        );
    }

    #[test]
    fn mqtt_publish_rejects_wildcard_or_empty_topic_names() {
        // QoS 0 PUBLISH with an empty topic name.
        assert!(mqtt_publish(0x30, &[0, 0]).is_err());
        // Topic names cannot contain subscription wildcards.
        for topic in ["+", "telemetry/+", "telemetry/#"] {
            let mut payload = vec![0, topic.len() as u8];
            payload.extend_from_slice(topic.as_bytes());
            assert!(mqtt_publish(0x30, &payload).is_err(), "{topic}");
        }
        let mut payload = vec![0, 9];
        payload.extend_from_slice(b"telemetry");
        assert!(mqtt_publish(0x30, &payload).is_ok());
    }

    #[test]
    fn opcua_is_never_reported_as_connected() {
        let value = check_opcua(&json!({"endpoint":"opc.tcp://127.0.0.1:4840"}));
        assert_eq!(value["connected"], false);
        assert_eq!(value["mode"], "unsupported");
    }

    #[test]
    fn timeout_is_clamped() {
        assert_eq!(
            timeout(&json!({"timeout_seconds":0.01})),
            Duration::from_millis(200)
        );
        assert_eq!(
            timeout(&json!({"timeout_seconds":99})),
            Duration::from_secs(30)
        );
    }
}
