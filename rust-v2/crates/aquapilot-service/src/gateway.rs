//! Fail-closed real-protocol connection checks and gateway adapters.
//!
//! Modbus TCP uses the mature `tokio-modbus` client (sync read helper and
//! async FC06 write); MQTT 3.1.1 uses `rumqttc` with an injected rustls
//! `ClientConfig` so CA/mTLS and SHA-256 certificate pinning behaviour is
//! preserved; OPC UA uses `async-opcua` in `crate::opcua` (the sync probe
//! reports unsupported rather than faking a TCP-only check). No simulator.

use std::net::{IpAddr, ToSocketAddrs};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use rumqttc::mqttbytes::v4::SubscribeReasonCode;
use rumqttc::{
    Client, ConnectReturnCode, Event, MqttOptions, Packet, QoS, RecvTimeoutError, TlsConfiguration,
    Transport,
};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::client::WebPkiServerVerifier;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, ServerName, UnixTime};
use rustls::{ClientConfig, DigitallySignedStruct, RootCertStore, SignatureScheme};
use rustls_pki_types::pem::{Error as PemError, PemObject};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use tokio_modbus::client::sync::tcp as modbus_sync_tcp;
use tokio_modbus::client::sync::Reader as ModbusSyncReader;
use tokio_modbus::client::tcp as modbus_async_tcp;
use tokio_modbus::client::Writer as ModbusAsyncWriter;
use tokio_modbus::Slave;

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

/// Offline schema validation for a gateway config (no network, no secrets in
/// the returned summary). Used by `aquapilot-v2 doctor` to catch malformed
/// adapter settings before startup.
pub fn validate_config(config: &Value) -> Result<Value, String> {
    let object = config
        .as_object()
        .ok_or_else(|| "gateway config must be a JSON object".to_owned())?;
    let mut adapters = Vec::new();
    if let Some(modbus) = object.get("modbus") {
        validate_modbus_config(modbus)?;
        adapters.push(json!({ "kind": "modbus", "valid": true }));
    }
    if let Some(mqtt) = object.get("mqtt") {
        if !mqtt.is_object() {
            return Err("mqtt section must be a JSON object".to_owned());
        }
        let enabled = match mqtt.get("enabled") {
            None | Some(Value::Null) => true,
            Some(value) => value
                .as_bool()
                .ok_or_else(|| "mqtt.enabled must be a boolean".to_owned())?,
        };
        if enabled {
            let settings = mqtt_settings(mqtt)?;
            if let Some(path) = &settings.ca_cert_path {
                if !path.is_file() {
                    return Err(format!(
                        "mqtt.ca_cert_path {} does not exist",
                        path.display()
                    ));
                }
            }
            if let Some(path) = &settings.client_cert_path {
                if !path.is_file() {
                    return Err(format!(
                        "mqtt.client_cert_path {} does not exist",
                        path.display()
                    ));
                }
            }
            if let Some(path) = &settings.client_key_path {
                if !path.is_file() {
                    return Err(format!(
                        "mqtt.client_key_path {} does not exist",
                        path.display()
                    ));
                }
            }
            adapters.push(json!({
                "kind": "mqtt",
                "valid": true,
                "enabled": true,
                "tls": settings.tls,
                "qos": settings.qos,
                "auth": if settings.username.is_some() { "username" } else { "anonymous" },
                "mtls": settings.client_cert_path.is_some(),
                "cert_pinned": !settings.server_cert_pins.is_empty(),
            }));
        } else {
            adapters.push(json!({ "kind": "mqtt", "valid": true, "enabled": false }));
        }
    }
    if let Some(opcua) = object.get("opcua") {
        crate::opcua::validate_config(opcua)?;
        adapters.push(json!({
            "kind": "opcua",
            "valid": true,
            "active": crate::opcua::enabled(opcua),
        }));
    }
    if adapters.is_empty() {
        return Err("gateway config has no modbus/mqtt/opcua section".to_owned());
    }
    Ok(json!({ "valid": true, "adapters": adapters }))
}

fn validate_modbus_config(config: &Value) -> Result<(), String> {
    if !config.is_object() {
        return Err("modbus section must be a JSON object".to_owned());
    }
    let endpoint = config
        .get("endpoint")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| "modbus.endpoint is required (host:port)".to_owned())?;
    let (host, port_text) = endpoint
        .rsplit_once(':')
        .ok_or_else(|| "modbus.endpoint must be host:port".to_owned())?;
    if host.is_empty() || host.chars().any(char::is_whitespace) || host.ends_with(':') {
        return Err("modbus.endpoint host is invalid".to_owned());
    }
    let port: u16 = port_text
        .parse()
        .map_err(|_| "modbus.endpoint port must be 1..65535".to_owned())?;
    if port == 0 {
        return Err("modbus.endpoint port must be 1..65535".to_owned());
    }
    if let Some(unit) = config.get("unit").filter(|value| !value.is_null()) {
        let unit = unit
            .as_u64()
            .ok_or_else(|| "modbus.unit must be an integer 0..255".to_owned())?;
        if unit > 255 {
            return Err(format!("modbus.unit {unit} is outside 0..255"));
        }
    }
    if let Some(timeout) = config
        .get("timeout_seconds")
        .filter(|value| !value.is_null())
    {
        let timeout = timeout
            .as_f64()
            .filter(|value| value.is_finite() && *value > 0.0)
            .ok_or_else(|| "modbus.timeout_seconds must be a positive finite number".to_owned())?;
        if timeout > 300.0 {
            return Err("modbus.timeout_seconds must be <= 300".to_owned());
        }
    }
    let reads = config
        .get("read")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    parse_modbus_reads(&reads)?;
    Ok(())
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

#[derive(Debug, Clone)]
struct ModbusReadSpec {
    register: u16,
    count: u16,
    point: String,
    scale: f64,
    offset: f64,
}

fn parse_modbus_reads(reads: &[Value]) -> Result<Vec<ModbusReadSpec>, String> {
    if reads.is_empty() {
        return Err("modbus.read is empty; nothing to verify".to_owned());
    }
    let mut specs = Vec::with_capacity(reads.len());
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
        let point = read
            .get("point_id")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|point| !point.is_empty())
            .ok_or_else(|| format!("modbus.read[{index}] must declare a non-empty point_id"))?
            .to_owned();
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
        specs.push(ModbusReadSpec {
            register: register as u16,
            count: count as u16,
            point,
            scale,
            offset,
        });
    }
    Ok(specs)
}

fn resolve_socket_addrs(endpoint: &str) -> Result<Vec<std::net::SocketAddr>, String> {
    let addresses: Vec<_> = endpoint
        .to_socket_addrs()
        .map_err(|error| format!("resolve {endpoint}: {error}"))?
        .collect();
    if addresses.is_empty() {
        return Err(format!("no address for {endpoint}"));
    }
    Ok(addresses)
}

fn modbus_read(
    endpoint: &str,
    unit: u8,
    timeout: Duration,
    reads: &[Value],
) -> Result<Vec<Value>, String> {
    let specs = parse_modbus_reads(reads)?;
    // tokio-modbus's synchronous adapter owns a Tokio runtime internally, so
    // run it on a fresh thread even when the caller (e.g. gateway-check or a
    // spawn_blocking poller) already sits inside a Tokio runtime context.
    let endpoint = endpoint.to_owned();
    std::thread::Builder::new()
        .name("aquapilot-modbus-read".to_owned())
        .spawn(move || {
            let addresses = resolve_socket_addrs(&endpoint)?;
            let mut last_error = None;
            for address in addresses {
                match modbus_sync_tcp::connect_slave_with_timeout(
                    address,
                    Slave(unit),
                    Some(timeout),
                ) {
                    Ok(mut context) => {
                        let mut values = Vec::with_capacity(specs.len());
                        for spec in &specs {
                            let words = context
                                .read_holding_registers(spec.register, spec.count)
                                .map_err(|error| {
                                    format!(
                                        "modbus read register {} ({}): {error}",
                                        spec.register, spec.point
                                    )
                                })?
                                .map_err(|exception| {
                                    format!(
                                        "modbus read register {} ({}): exception {exception}",
                                        spec.register, spec.point
                                    )
                                })?;
                            let raw = *words.first().ok_or_else(|| {
                                format!(
                                    "modbus read register {} returned no registers",
                                    spec.register
                                )
                            })?;
                            let value = raw as f64 * spec.scale + spec.offset;
                            if !value.is_finite() {
                                return Err(format!(
                                    "modbus.read register {} decoded value is not finite",
                                    spec.register
                                ));
                            }
                            values.push(json!({
                                "point_id": spec.point,
                                "register": spec.register,
                                "raw": raw,
                                "value": value,
                            }));
                        }
                        return Ok(values);
                    }
                    Err(error) => {
                        last_error = Some(format!("connect {endpoint} at {address}: {error}"));
                    }
                }
            }
            Err(last_error.unwrap_or_else(|| format!("connect {endpoint}: no usable address")))
        })
        .map_err(|error| format!("spawn modbus reader: {error}"))?
        .join()
        .map_err(|_| "modbus reader thread panicked".to_owned())?
}

/// Write one holding register (FC06) using tokio-modbus's async TCP client.
pub async fn modbus_write(
    endpoint: &str,
    unit: u8,
    timeout: Duration,
    register: u16,
    value: u16,
) -> Result<(), String> {
    let addresses = resolve_socket_addrs(endpoint)?;
    let mut last_error = None;
    for address in addresses {
        let connected = tokio::time::timeout(
            timeout,
            modbus_async_tcp::connect_slave(address, Slave(unit)),
        )
        .await;
        let mut context = match connected {
            Ok(Ok(context)) => context,
            Ok(Err(error)) => {
                last_error = Some(format!("connect {endpoint} at {address}: {error}"));
                continue;
            }
            Err(_) => {
                last_error = Some(format!("connect {endpoint} at {address}: timed out"));
                continue;
            }
        };
        tokio::time::timeout(timeout, context.write_single_register(register, value))
            .await
            .map_err(|_| format!("modbus write register {register}: timed out"))?
            .map_err(|error| format!("modbus write register {register}: {error}"))?
            .map_err(|exception| {
                format!("modbus write register {register}: exception {exception}")
            })?;
        return Ok(());
    }
    Err(last_error.unwrap_or_else(|| format!("connect {endpoint}: no usable address")))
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
    let decoded = hex::decode(compact.as_bytes())
        .map_err(|_| "mqtt.server_cert_sha256 must contain 64 hex characters".to_owned())?;
    if decoded.len() != 32 {
        return Err("mqtt.server_cert_sha256 must contain 64 hex characters".to_owned());
    }
    let mut pin = [0_u8; 32];
    pin.copy_from_slice(&decoded);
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
    let certs: Vec<CertificateDer<'static>> = CertificateDer::pem_file_iter(cert_path)
        .map_err(|error| {
            format!(
                "read mqtt.client_cert_path {}: {error}",
                cert_path.display()
            )
        })?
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
    let key = PrivateKeyDer::from_pem_file(key_path).map_err(|error| match error {
        PemError::Io(error) => format!("read mqtt.client_key_path {}: {error}", key_path.display()),
        PemError::NoItemsFound => format!(
            "mqtt.client_key_path {} has no private key block",
            key_path.display()
        ),
        other => format!("parse mqtt.client_key_path {}: {other}", key_path.display()),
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
        let certs = CertificateDer::pem_slice_iter(&bytes)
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

#[derive(Debug)]
struct PinnedServerCertVerifier {
    inner: Arc<WebPkiServerVerifier>,
    pins: Vec<[u8; 32]>,
    server_name: ServerName<'static>,
}

impl ServerCertVerifier for PinnedServerCertVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        ocsp_response: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        let verified = self.inner.verify_server_cert(
            end_entity,
            intermediates,
            &self.server_name,
            ocsp_response,
            now,
        )?;
        if !self.pins.is_empty() {
            let digest = Sha256::digest(end_entity.as_ref());
            if !self
                .pins
                .iter()
                .any(|pin| pin.as_slice() == digest.as_slice())
            {
                return Err(rustls::Error::General(format!(
                    "MQTT TLS server certificate pin mismatch: got {}",
                    hex::encode(digest)
                )));
            }
        }
        Ok(verified)
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        self.inner.verify_tls12_signature(message, cert, dss)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        self.inner.verify_tls13_signature(message, cert, dss)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.inner.supported_verify_schemes()
    }
}

fn mqtt_broker_host_port(settings: &MqttSettings) -> Result<(String, u16), String> {
    let broker = settings.broker.as_str();
    if let Some(rest) = broker.strip_prefix('[') {
        let end = rest
            .find(']')
            .ok_or_else(|| "mqtt.broker has an invalid IPv6 address".to_owned())?;
        let host = rest[..end].to_owned();
        let port_text = rest[end + 1..]
            .strip_prefix(':')
            .ok_or_else(|| "mqtt.broker is missing a port".to_owned())?;
        let port = port_text
            .parse::<u16>()
            .map_err(|_| format!("mqtt.broker has an invalid port `{port_text}`"))?;
        return Ok((host, port));
    }
    let (host, port_text) = broker
        .rsplit_once(':')
        .ok_or_else(|| "mqtt.broker is missing a port".to_owned())?;
    let port = port_text
        .parse::<u16>()
        .map_err(|_| format!("mqtt.broker has an invalid port `{port_text}`"))?;
    Ok((host.to_owned(), port))
}

fn mqtt_tls_config(settings: &MqttSettings) -> Result<ClientConfig, String> {
    let client_auth = mqtt_client_auth(settings)?;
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
    let configured_server_name = mqtt_server_name(settings)?;
    let connect_host = mqtt_broker_host_port(settings)?.0;
    let use_custom_verifier =
        !settings.server_cert_pins.is_empty() || settings.server_name != connect_host;
    // Explicit ring provider: avoid rustls' process-default provider lookup
    // and keep behavior deterministic across embedders/tests. `ring` is the
    // only crypto provider enabled in Cargo.toml; post-quantum key exchange is
    // intentionally not required for these local industrial gateways.
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    if use_custom_verifier {
        let verifier =
            WebPkiServerVerifier::builder_with_provider(Arc::new(roots), provider.clone())
                .build()
                .map_err(|error| format!("configure MQTT certificate verifier: {error}"))?;
        let verifier = Arc::new(PinnedServerCertVerifier {
            inner: verifier,
            pins: settings.server_cert_pins.clone(),
            server_name: configured_server_name,
        });
        let builder = ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .map_err(|error| format!("configure MQTT TLS versions: {error}"))?
            .dangerous()
            .with_custom_certificate_verifier(verifier);
        match client_auth {
            Some((certs, key)) => builder
                .with_client_auth_cert(certs, key)
                .map_err(|error| format!("configure MQTT client certificate: {error}")),
            None => Ok(builder.with_no_client_auth()),
        }
    } else {
        let builder = ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .map_err(|error| format!("configure MQTT TLS versions: {error}"))?
            .with_root_certificates(roots);
        match client_auth {
            Some((certs, key)) => builder
                .with_client_auth_cert(certs, key)
                .map_err(|error| format!("configure MQTT client certificate: {error}")),
            None => Ok(builder.with_no_client_auth()),
        }
    }
}

fn mqtt_client_options(settings: &MqttSettings, client_id: &str) -> Result<MqttOptions, String> {
    let (host, port) = mqtt_broker_host_port(settings)?;
    let mut options = MqttOptions::new(client_id, host, port);
    options.set_keep_alive(Duration::from_secs(30));
    options.set_clean_session(true);
    options.set_manual_acks(true);
    options.set_max_packet_size(1024 * 1024, 1024 * 1024);
    if let (Some(username), Some(password)) = (&settings.username, &settings.password) {
        options.set_credentials(username.clone(), password.clone());
    }
    if settings.tls {
        let config = mqtt_tls_config(settings)?;
        options.set_transport(Transport::tls_with_config(TlsConfiguration::Rustls(
            Arc::new(config),
        )));
    }
    Ok(options)
}

fn mqtt_qos(qos: u8) -> QoS {
    if qos == 0 {
        QoS::AtMostOnce
    } else {
        QoS::AtLeastOnce
    }
}

fn mqtt_connack_result(ack: &rumqttc::mqttbytes::v4::ConnAck) -> Result<(), String> {
    if ack.code == ConnectReturnCode::Success {
        return Ok(());
    }
    let reason = match ack.code {
        ConnectReturnCode::RefusedProtocolVersion => "unacceptable protocol version",
        ConnectReturnCode::BadClientId => "identifier rejected",
        ConnectReturnCode::ServiceUnavailable => "server unavailable",
        ConnectReturnCode::BadUserNamePassword => "bad username or password",
        ConnectReturnCode::NotAuthorized => "not authorized",
        ConnectReturnCode::Success => "success",
    };
    Err(format!(
        "MQTT CONNACK refused with code {} ({reason})",
        ack.code as u8
    ))
}

fn mqtt_connect_inner(
    settings: &MqttSettings,
    client_id: &str,
    timeout: Duration,
) -> Result<(), String> {
    let options = mqtt_client_options(settings, client_id)?;
    let (_client, mut connection) = Client::new(options, 10);
    let deadline = Instant::now() + timeout;
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(format!("read MQTT CONNACK: timed out after {timeout:?}"));
        }
        match connection.recv_timeout(remaining) {
            Ok(Ok(Event::Incoming(Packet::ConnAck(ack)))) => return mqtt_connack_result(&ack),
            Ok(Ok(_)) => {}
            Ok(Err(error)) => return Err(format!("MQTT connect: {error}")),
            Err(RecvTimeoutError::Timeout) => {
                return Err(format!("read MQTT CONNACK: timed out after {timeout:?}"));
            }
            Err(RecvTimeoutError::Disconnected) => {
                return Err("MQTT connect: event loop disconnected".to_owned());
            }
        }
    }
}

fn mqtt_connect(config: &Value, client_id: &str, timeout: Duration) -> Result<(), String> {
    if mqtt_topics(config).is_empty() {
        return Err("mqtt topics/read[].topic is empty; nothing to subscribe".to_owned());
    }
    let settings = mqtt_settings(config)?;
    let client_id = client_id.to_owned();
    std::thread::Builder::new()
        .name("aquapilot-mqtt-check".to_owned())
        .spawn(move || mqtt_connect_inner(&settings, &client_id, timeout))
        .map_err(|error| format!("spawn MQTT check: {error}"))?
        .join()
        .map_err(|_| "MQTT check thread panicked".to_owned())?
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

fn validate_publish_topic(topic: &str) -> Result<(), String> {
    if topic.is_empty() || topic.contains(['+', '#']) || topic.contains('\0') {
        Err(format!(
            "MQTT PUBLISH topic {topic:?} is not a valid topic name"
        ))
    } else {
        Ok(())
    }
}

fn mqtt_consume_inner<F>(
    settings: &MqttSettings,
    client_id: &str,
    topics: &[String],
    poll_wait: Duration,
    max_messages: Option<usize>,
    on_event: &mut F,
) -> Result<(), String>
where
    F: FnMut(MqttEvent),
{
    let options = mqtt_client_options(settings, client_id)?;
    let expected_qos = mqtt_qos(settings.qos);
    let (client, mut connection) = Client::new(options, 10);
    for topic in topics {
        client
            .subscribe(topic.clone(), expected_qos)
            .map_err(|error| format!("write MQTT SUBSCRIBE: {error}"))?;
    }
    let mut connected = false;
    let mut messages = 0_usize;
    let mut finish_after_ack = false;
    loop {
        match connection.recv_timeout(poll_wait) {
            Ok(Ok(Event::Incoming(Packet::ConnAck(ack)))) => {
                mqtt_connack_result(&ack)?;
            }
            Ok(Ok(Event::Incoming(Packet::SubAck(ack)))) => {
                if ack.return_codes.len() != topics.len() {
                    return Err(format!(
                        "MQTT SUBACK length {} does not match requested {}",
                        ack.return_codes.len(),
                        topics.len()
                    ));
                }
                for code in &ack.return_codes {
                    match code {
                        SubscribeReasonCode::Failure => {
                            return Err("MQTT broker rejected a subscription".to_owned());
                        }
                        SubscribeReasonCode::Success(granted) if *granted != expected_qos => {
                            return Err(format!(
                                "MQTT broker granted QoS {granted:?}, requested QoS {}",
                                settings.qos
                            ));
                        }
                        SubscribeReasonCode::Success(_) => {}
                    }
                }
                if !connected {
                    on_event(MqttEvent::Connected);
                    connected = true;
                }
            }
            Ok(Ok(Event::Incoming(Packet::Publish(publish)))) => {
                if publish.qos == QoS::ExactlyOnce {
                    return Err("MQTT QoS 2 PUBLISH is not supported by this subscriber".to_owned());
                }
                validate_publish_topic(&publish.topic)?;
                let topic = publish.topic.clone();
                let payload = publish.payload.to_vec();
                // Deliver before ACK: a panic or process death before this
                // point lets the broker redeliver a QoS 1 message.
                on_event(MqttEvent::Message { topic, payload });
                if publish.qos == QoS::AtLeastOnce {
                    client
                        .ack(&publish)
                        .map_err(|error| format!("write MQTT PUBACK: {error}"))?;
                }
                messages += 1;
                if max_messages.is_some_and(|limit| messages >= limit) {
                    if publish.qos == QoS::AtLeastOnce {
                        // rumqttc flushes the manual PUBACK on the next
                        // event-loop poll; stay until it is on the wire.
                        finish_after_ack = true;
                    } else {
                        return Ok(());
                    }
                }
            }
            Ok(Ok(Event::Outgoing(rumqttc::Outgoing::PubAck(_)))) if finish_after_ack => {
                return Ok(());
            }
            Ok(Ok(Event::Incoming(Packet::Disconnect))) => {
                return Err("MQTT broker sent DISCONNECT".to_owned());
            }
            Ok(Ok(_)) => {}
            Ok(Err(error)) => return Err(format!("MQTT event loop: {error}")),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                return Err("MQTT event loop disconnected".to_owned());
            }
        }
    }
}

/// Open a real MQTT 3.1.1 session with rumqttc, subscribe to the configured
/// topic filters, and forward each PUBLISH payload. `max_messages` exists for
/// deterministic tests; production passes `None` and keeps consuming until
/// the event loop fails.
pub fn mqtt_consume<F>(
    config: &Value,
    max_messages: Option<usize>,
    mut on_event: F,
) -> Result<(), String>
where
    F: FnMut(MqttEvent) + Send,
{
    let base_client_id = config
        .get("client_id")
        .and_then(Value::as_str)
        .unwrap_or("aquapilot-service");
    let client_id = format!("{base_client_id}-runtime");
    let timeout = timeout(config);
    let topics = mqtt_topics(config);
    if topics.is_empty() {
        return Err("mqtt topics/read[].topic is empty; nothing to subscribe".to_owned());
    }
    let settings = mqtt_settings(config)?;
    let poll_wait = timeout.clamp(Duration::from_millis(100), Duration::from_secs(1));
    std::thread::scope(|scope| {
        let handle = scope.spawn(|| {
            mqtt_consume_inner(
                &settings,
                &client_id,
                &topics,
                poll_wait,
                max_messages,
                &mut on_event,
            )
        });
        handle
            .join()
            .map_err(|_| "MQTT consumer thread panicked".to_owned())?
    })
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
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};

    fn read_mqtt_packet(stream: &mut TcpStream) -> (u8, Vec<u8>) {
        let mut header = [0_u8; 1];
        stream.read_exact(&mut header).expect("mqtt header");
        let mut remaining = 0_usize;
        let mut multiplier = 1_usize;
        for _ in 0..4 {
            let mut byte = [0_u8; 1];
            stream.read_exact(&mut byte).expect("mqtt length");
            remaining += (byte[0] & 0x7f) as usize * multiplier;
            if byte[0] & 0x80 == 0 {
                break;
            }
            multiplier *= 128;
        }
        let mut body = vec![0_u8; remaining];
        stream.read_exact(&mut body).expect("mqtt body");
        (header[0], body)
    }

    #[test]
    fn modbus_read_uses_real_function_three_frames() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
        let endpoint = listener.local_addr().expect("addr").to_string();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            let mut request = [0_u8; 12];
            stream.read_exact(&mut request).expect("read request");
            assert_eq!(&request[7..], &[3, 0, 0, 0, 1]);
            let mut response = request[0..2].to_vec();
            response.extend_from_slice(&[0, 0, 0, 5, 1, 3, 2, 0, 100]);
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
            let (connect_header, _) = read_mqtt_packet(&mut stream);
            assert_eq!(connect_header, 0x10);
            stream
                .write_all(&[0x20, 0x02, 0x00, 0x00])
                .expect("connack");
            let (subscribe_header, _) = read_mqtt_packet(&mut stream);
            assert_eq!(subscribe_header, 0x82);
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
            let (connect_header, _) = read_mqtt_packet(&mut stream);
            assert_eq!(connect_header, 0x10);
            stream
                .write_all(&[0x20, 0x02, 0x00, 0x00])
                .expect("connack");
            let (subscribe_header, _) = read_mqtt_packet(&mut stream);
            assert_eq!(subscribe_header, 0x82);
            stream
                .write_all(&[0x90, 0x03, 0x00, 0x01, 0x00])
                .expect("suback-qos0");
            let mut wait = [0_u8; 1];
            assert_eq!(stream.read(&mut wait).expect("wait close"), 0);
        });
        let config = json!({
            "broker": endpoint,
            "client_id": "aquapilot-test",
            "qos": 1,
            "read": [{"topic": "aquapilot/telemetry/#", "point_id": "effluent.cod"}]
        });
        let error =
            mqtt_consume(&config, Some(1), |_| {}).expect_err("QoS downgrade must be refused");
        assert!(error.contains("granted QoS"), "{error}");
        server.join().expect("server");
    }

    #[test]
    fn mqtt_client_options_build_for_tls_pins_and_ipv6() {
        for config in [
            json!({"broker": "mqtts://broker.example.com:8883", "server_cert_sha256": "ab".repeat(32)}),
            json!({"broker": "mqtts://127.0.0.1:8883", "server_name": "broker.example.com"}),
            json!({"broker": "mqtts://[::1]:8883"}),
        ] {
            let settings = mqtt_settings(&config).expect("valid MQTT settings");
            mqtt_client_options(&settings, "aquapilot-test").expect("build MQTT options");
        }
        let ipv6 = mqtt_settings(&json!({"broker": "mqtts://[::1]:8883"})).expect("ipv6 settings");
        assert_eq!(
            mqtt_broker_host_port(&ipv6).expect("host/port"),
            ("::1".to_owned(), 8883)
        );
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
        assert!(validate_publish_topic("").is_err());
        for topic in ["+", "telemetry/+", "telemetry/#", "tele\0metry"] {
            assert!(validate_publish_topic(topic).is_err(), "{topic}");
        }
        assert!(validate_publish_topic("telemetry").is_ok());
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

#[cfg(test)]
mod validate_config_tests {
    use super::*;

    #[test]
    fn validate_config_accepts_modbus_mqtt_and_opcua_schemas() {
        let modbus = json!({
            "modbus": {
                "endpoint": "127.0.0.1:502",
                "unit": 1,
                "read": [{"register": 1, "point_id": "aerobic.do"}]
            }
        });
        let validated = validate_config(&modbus).expect("valid modbus");
        assert_eq!(validated["adapters"][0]["kind"], "modbus");
        assert_eq!(validated["adapters"][0]["valid"], true);

        let mqtt = json!({
            "mqtt": {
                "broker": "mqtts://broker.example.com:8883",
                "username": "operator",
                "password": "secret",
                "qos": 1
            }
        });
        let validated = validate_config(&mqtt).expect("valid mqtt");
        assert_eq!(validated["adapters"][0]["kind"], "mqtt");
        assert_eq!(validated["adapters"][0]["tls"], true);
        assert_eq!(validated["adapters"][0]["qos"], 1);
        assert_eq!(validated["adapters"][0]["auth"], "username");
        assert!(!validated.to_string().contains("secret"));

        let disabled = json!({"mqtt": {"broker": "127.0.0.1:1883", "enabled": false}});
        let validated = validate_config(&disabled).expect("disabled mqtt");
        assert_eq!(validated["adapters"][0]["enabled"], false);

        let opcua = json!({
            "opcua": {
                "endpoint": "opc.tcp://127.0.0.1:4840",
                "read": [{"point_id": "aerobic.do", "node_id": "ns=2;s=DO"}]
            }
        });
        let validated = validate_config(&opcua).expect("valid opcua");
        assert_eq!(validated["adapters"][0]["kind"], "opcua");
        assert_eq!(validated["adapters"][0]["active"], true);
    }

    #[test]
    fn validate_config_rejects_bad_gateway_schemas() {
        assert!(validate_config(&json!({})).is_err());
        assert!(validate_config(&json!({"gateways": []})).is_err());
        assert!(validate_config(&json!({"modbus": {"endpoint": "127.0.0.1:502"}})).is_err());
        assert!(validate_config(&json!({"modbus": {
            "endpoint": "127.0.0.1:0",
            "read": [{"register": 1, "point_id": "aerobic.do"}]
        }}))
        .is_err());
        assert!(validate_config(&json!({"modbus": {
            "endpoint": "127.0.0.1:502",
            "unit": 256,
            "read": [{"register": 1, "point_id": "aerobic.do"}]
        }}))
        .is_err());
        assert!(validate_config(&json!({"modbus": {
            "endpoint": "127.0.0.1:502",
            "timeout_seconds": -1,
            "read": [{"register": 1, "point_id": "aerobic.do"}]
        }}))
        .is_err());
        assert!(
            validate_config(&json!({"mqtt": {"broker": "127.0.0.1:1883", "username": "x"}}))
                .is_err()
        );
        assert!(
            validate_config(&json!({"mqtt": {"broker": "127.0.0.1:1883", "enabled": "yes"}}))
                .is_err()
        );
        assert!(validate_config(&json!({"mqtt": {"broker": "mqtts://broker.example:8883", "ca_cert_path": "/nonexistent/ca.der"}})).is_err());
        assert!(validate_config(&json!({"opcua": {"endpoint": "tcp://bad"}})).is_err());
        assert!(validate_config(&json!({"opcua": {
            "endpoint": "opc.tcp://127.0.0.1:4840",
            "security_policy": "None",
            "security_mode": "SignAndEncrypt"
        }}))
        .is_err());
    }

    #[test]
    fn mqtt_pem_files_are_parsed_by_rustls_pki_types() {
        let dir = std::env::temp_dir().join(format!(
            "aquapilot-pem-test-{}-{}",
            std::process::id(),
            std::thread::current().name().unwrap_or("t")
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let cert_path = dir.join("client.pem");
        let key_path = dir.join("client.key");
        let empty_path = dir.join("empty.pem");
        std::fs::write(
            &cert_path,
            "-----BEGIN CERTIFICATE-----\nAQID\n-----END CERTIFICATE-----\n",
        )
        .expect("write cert");
        std::fs::write(
            &key_path,
            "-----BEGIN PRIVATE KEY-----\nAQID\n-----END PRIVATE KEY-----\n",
        )
        .expect("write key");
        std::fs::write(&empty_path, "").expect("write empty");
        let settings = mqtt_settings(&json!({
            "broker": "mqtts://broker.example:8883",
            "client_cert_path": cert_path.to_string_lossy(),
            "client_key_path": key_path.to_string_lossy()
        }))
        .expect("mtls settings");
        let (certs, key) = mqtt_client_auth(&settings)
            .expect("parse mTLS PEM")
            .expect("client auth");
        assert_eq!(certs.len(), 1);
        assert_eq!(certs[0].as_ref(), &[1, 2, 3]);
        assert!(key.secret_der().len() == 3);
        let ca = mqtt_ca_certs(&cert_path).expect("CA PEM");
        assert_eq!(ca.len(), 1);
        assert_eq!(ca[0].as_ref(), &[1, 2, 3]);
        let empty_settings = mqtt_settings(&json!({
            "broker": "mqtts://broker.example:8883",
            "client_cert_path": empty_path.to_string_lossy(),
            "client_key_path": key_path.to_string_lossy()
        }))
        .expect("empty cert settings");
        let error = mqtt_client_auth(&empty_settings).expect_err("empty cert must fail");
        assert!(error.contains("no CERTIFICATE blocks"), "{error}");
        std::fs::remove_dir_all(&dir).ok();
    }
}
