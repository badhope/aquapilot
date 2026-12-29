//! Simulated industrial adapter layer (OPC UA / Modbus TCP / MQTT).
//!
//! The V2 service deliberately does not open real fieldbus sockets in tests. This
//! module exposes the same point/write/audit shape an adapter gateway would use:
//! a read-only telemetry mirror, a small writable setpoint surface, adapter
//! health, and a hash-chained write audit persisted in SQLite.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::error::ApiError;
use crate::gateway;
use crate::store::{AuditRecord, Store};

#[derive(Clone)]
pub struct IndustrialHub {
    points: Arc<Mutex<Vec<Point>>>,
    store: Store,
    real: Option<Arc<RealGateway>>,
    last_check: Arc<Mutex<Option<Value>>>,
    mqtt_runtime: Arc<Mutex<Value>>,
    opcua_runtime: Arc<Mutex<Value>>,
    write_lock: Arc<tokio::sync::Mutex<()>>,
}

#[derive(Debug, Clone)]
struct RealGateway {
    config: Value,
    source: String,
    error: Option<String>,
    interval: Duration,
}

#[derive(Debug, Clone, Serialize)]
pub struct Point {
    pub id: String,
    pub label: String,
    pub unit: String,
    pub kind: String,
    pub adapter: String,
    pub value: f64,
    pub min: f64,
    pub max: f64,
    pub writable: bool,
    pub quality: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WriteRequest {
    pub point_id: String,
    pub value: f64,
    #[serde(default)]
    pub client_id: String,
    #[serde(default)]
    pub reason: String,
}

fn bounded_audit_reason(reason: &str, suffix: &str) -> String {
    let mut text = if suffix.is_empty() {
        reason.to_owned()
    } else {
        format!("{reason}; {suffix}")
    };
    if text.chars().count() > 500 {
        text = text.chars().take(499).collect::<String>();
        text.push('…');
    }
    text
}

fn mark_adapter_points_bad(points: &mut [Point], adapter: &str) {
    for point in points.iter_mut().filter(|point| point.adapter == adapter) {
        point.quality = "bad".to_owned();
    }
}

fn apply_point_reading(point: &mut Point, value: f64, adapter_ok: bool) -> bool {
    let finite = value.is_finite();
    let in_range = finite && value >= point.min && value <= point.max;
    // A NaN/Inf reading is not a measurement. Keep the last known numeric
    // value and mark it bad instead of poisoning the point image with a
    // non-serializable number.
    if finite {
        point.value = value;
    }
    point.quality = if adapter_ok && in_range {
        "good".to_owned()
    } else {
        "bad".to_owned()
    };
    in_range
}

/// Rejected MQTT payload. `offending_point` is set when the payload named a
/// `point_id` it was not allowed to write (for example on the wrong topic).
struct MqttDecodeError {
    message: String,
    offending_point: Option<String>,
}

impl MqttDecodeError {
    fn other(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            offending_point: None,
        }
    }

    fn offending(message: impl Into<String>, point_id: &str) -> Self {
        Self {
            message: message.into(),
            offending_point: Some(point_id.to_owned()),
        }
    }
}

fn mqtt_mapping_number(mapping: &Value, key: &str, default: f64) -> Result<f64, String> {
    match mapping.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(value) => value
            .as_f64()
            .filter(|value| value.is_finite())
            .ok_or_else(|| format!("mqtt mapping {key} must be a finite number")),
    }
}

impl IndustrialHub {
    pub fn new(store: Store) -> Self {
        let real = std::env::var("AQUAPILOT_GATEWAY_CONFIG")
            .ok()
            .map(Self::load_real);
        Self::with_real(store, real)
    }

    fn load_real(source: String) -> RealGateway {
        let interval = Duration::from_secs(
            std::env::var("AQUAPILOT_GATEWAY_POLL_SECONDS")
                .ok()
                .and_then(|value| value.parse::<u64>().ok())
                .unwrap_or(15)
                .clamp(2, 3600),
        );
        match std::fs::read_to_string(&source)
            .map_err(|error| error.to_string())
            .and_then(|text| {
                serde_json::from_str::<Value>(&text)
                    .map_err(|error| format!("invalid gateway config JSON: {error}"))
            }) {
            Ok(config) => RealGateway {
                config,
                source,
                error: None,
                interval,
            },
            Err(error) => RealGateway {
                config: Value::Null,
                source,
                error: Some(error),
                interval,
            },
        }
    }

    fn with_real(store: Store, real: Option<RealGateway>) -> Self {
        let mqtt_runtime = real
            .as_ref()
            .map(|gateway| mqtt_runtime_config(&gateway.config))
            .unwrap_or_else(|| json!({"state": "disabled", "connected": false, "messages": 0, "bad_payloads": 0}));
        let opcua_runtime = real
            .as_ref()
            .map(|gateway| opcua_runtime_config(&gateway.config))
            .unwrap_or_else(
                || json!({"state": "disabled", "connected": false, "polls": 0, "bad_values": 0}),
            );
        Self {
            points: Arc::new(Mutex::new(default_points())),
            store,
            real: real.map(Arc::new),
            last_check: Arc::new(Mutex::new(None)),
            mqtt_runtime: Arc::new(Mutex::new(mqtt_runtime)),
            opcua_runtime: Arc::new(Mutex::new(opcua_runtime)),
            write_lock: Arc::new(tokio::sync::Mutex::new(())),
        }
    }

    #[cfg(test)]
    pub(crate) fn simulated(store: Store) -> Self {
        Self::with_real(store, None)
    }

    #[cfg(test)]
    fn with_real_config(store: Store, config: Value) -> Self {
        Self::with_real(
            store,
            Some(RealGateway {
                config,
                source: "test-config".to_owned(),
                error: None,
                interval: Duration::from_secs(2),
            }),
        )
    }

    pub fn real_configured(&self) -> bool {
        self.real.is_some()
    }

    pub fn spawn_poller(&self) {
        let Some(real) = &self.real else {
            return;
        };
        if real.error.is_some() {
            return;
        }
        if real.config.get("modbus").is_none() {
            self.spawn_mqtt_consumer();
            self.spawn_opcua_consumer();
            return;
        }
        if tokio::runtime::Handle::try_current().is_err() {
            return;
        }
        let hub = self.clone();
        let interval = real.interval;
        tokio::spawn(async move {
            loop {
                let probe = hub.clone();
                let result = tokio::task::spawn_blocking(move || probe.poll_once()).await;
                if let Ok(Err(error)) = result {
                    tracing::warn!("industrial gateway poll failed: {error:?}");
                }
                tokio::time::sleep(interval).await;
            }
        });
        self.spawn_mqtt_consumer();
        self.spawn_opcua_consumer();
    }

    pub fn spawn_opcua_consumer(&self) {
        let Some(real) = &self.real else {
            return;
        };
        if real.error.is_some() {
            return;
        }
        let Some(opcua) = real.config.get("opcua").cloned() else {
            return;
        };
        if !crate::opcua::enabled(&opcua) {
            return;
        }
        if tokio::runtime::Handle::try_current().is_err() {
            return;
        }
        let hub = self.clone();
        let interval = Duration::from_secs(
            std::env::var("AQUAPILOT_OPCUA_POLL_SECONDS")
                .ok()
                .and_then(|value| value.parse::<u64>().ok())
                .unwrap_or(10)
                .clamp(2, 3600),
        );
        tokio::spawn(async move {
            hub.opcua_loop(opcua, interval).await;
        });
    }

    async fn opcua_loop(&self, opcua: Value, interval: Duration) {
        loop {
            self.set_opcua_state(json!({"state": "connecting", "connected": false, "error": null, "last_values": []}));
            let hub = self.clone();
            let result = crate::opcua::run(&opcua, interval, None, move |event| match event {
                crate::opcua::OpcuaEvent::Connected => hub.set_opcua_state(json!({
                    "state": "connected",
                    "connected": true,
                    "transport": "poll",
                    "error": null,
                    "connected_at_unix": unix_now(),
                })),
                crate::opcua::OpcuaEvent::SubscriptionReady {
                    items,
                    publishing_interval_ms,
                } => hub.set_opcua_state(json!({
                    "state": "connected",
                    "connected": true,
                    "transport": "subscription",
                    "subscription_items": items,
                    "publishing_interval_ms": publishing_interval_ms,
                    "error": null,
                })),
                crate::opcua::OpcuaEvent::Readings(values) => hub.apply_opcua_values(values),
            })
            .await;
            match result {
                Ok(()) => self.set_opcua_state(json!({"state": "disconnected", "connected": false, "error": "session stopped", "last_values": []})),
                Err(error) => {
                    tracing::warn!("OPC UA runtime disconnected: {error}");
                    self.set_opcua_state(json!({"state": "error", "connected": false, "error": error, "last_values": []}));
                }
            }
            tokio::time::sleep(Duration::from_secs(5)).await;
        }
    }

    fn set_opcua_state(&self, patch: Value) {
        let disconnected = patch.get("connected") == Some(&Value::Bool(false));
        {
            let mut runtime = self
                .opcua_runtime
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let (Some(target), Some(source)) = (runtime.as_object_mut(), patch.as_object()) {
                for (key, value) in source {
                    target.insert(key.clone(), value.clone());
                }
            } else {
                *runtime = patch;
            }
        }
        if disconnected {
            let mut points = self
                .points
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            mark_adapter_points_bad(&mut points, "opcua");
        }
    }

    fn apply_opcua_values(&self, values: Vec<Value>) {
        let mut accepted = Vec::new();
        let mut bad = 0_u64;
        {
            let mut points = self
                .points
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            for value in values {
                let Some(point_id) = value["point_id"].as_str() else {
                    bad += 1;
                    continue;
                };
                let reading = value["value"].as_f64();
                if let Some(point) = points.iter_mut().find(|point| point.id == point_id) {
                    if let Some(reading) = reading {
                        let good = apply_point_reading(point, reading, true);
                        if !good {
                            bad += 1;
                        }
                        accepted.push(json!({
                            "point_id": point_id,
                            "value": reading,
                            "quality": if good { "good" } else { "bad" },
                        }));
                    } else {
                        // A subscription item with Bad status has no numeric
                        // value. Keep the last finite image but do not leave it
                        // labelled good.
                        point.quality = "bad".to_owned();
                        bad += 1;
                        accepted.push(json!({
                            "point_id": point_id,
                            "value": null,
                            "quality": "bad",
                        }));
                    }
                } else {
                    bad += 1;
                }
            }
        }
        let mut runtime = self
            .opcua_runtime
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let counter = if runtime["transport"] == "subscription" {
            "notifications"
        } else {
            "polls"
        };
        let count = runtime[counter].as_u64().unwrap_or(0) + 1;
        let bad_values = runtime["bad_values"].as_u64().unwrap_or(0) + bad;
        let mut last_values = runtime["last_values"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        for reading in accepted {
            if let Some(existing) = last_values
                .iter_mut()
                .find(|existing| existing["point_id"] == reading["point_id"])
            {
                *existing = reading;
            } else {
                last_values.push(reading);
            }
        }
        runtime[counter] = json!(count);
        runtime["bad_values"] = json!(bad_values);
        runtime["last_values"] = json!(last_values);
        runtime["last_read_at_unix"] = json!(unix_now());
        runtime["connected"] = json!(true);
        runtime["state"] = json!("connected");
        runtime["error"] = Value::Null;
    }

    pub fn opcua_runtime(&self) -> Value {
        self.opcua_runtime
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    pub fn spawn_mqtt_consumer(&self) {
        let Some(real) = &self.real else {
            return;
        };
        if real.error.is_some() {
            return;
        }
        let Some(mqtt) = real.config.get("mqtt").cloned() else {
            return;
        };
        let runtime_state = mqtt_runtime_config(&real.config)["state"].clone();
        if runtime_state == "disabled" || runtime_state == "error" {
            return;
        }
        if tokio::runtime::Handle::try_current().is_err() {
            return;
        }
        let hub = self.clone();
        tokio::task::spawn_blocking(move || hub.mqtt_loop(mqtt));
    }

    fn mqtt_loop(&self, mqtt: Value) {
        loop {
            self.set_mqtt_state(json!({"state": "connecting", "connected": false, "error": null}));
            let result = gateway::mqtt_consume(&mqtt, None, |event| match event {
                gateway::MqttEvent::Connected => self.set_mqtt_state(json!({
                    "state": "connected",
                    "connected": true,
                    "error": null,
                    "connected_at_unix": unix_now(),
                })),
                gateway::MqttEvent::Message { topic, payload } => {
                    self.apply_mqtt_message(&mqtt, &topic, &payload)
                }
            });
            match result {
                Ok(()) => self.set_mqtt_state(json!({"state": "disconnected", "connected": false, "error": "subscriber stopped"})),
                Err(error) => {
                    tracing::warn!("MQTT runtime disconnected: {error}");
                    self.set_mqtt_state(json!({"state": "error", "connected": false, "error": error}));
                }
            }
            std::thread::sleep(Duration::from_secs(5));
        }
    }

    fn set_mqtt_state(&self, patch: Value) {
        let disconnected = patch.get("connected") == Some(&Value::Bool(false));
        {
            let mut runtime = self
                .mqtt_runtime
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let (Some(target), Some(source)) = (runtime.as_object_mut(), patch.as_object()) {
                for (key, value) in source {
                    target.insert(key.clone(), value.clone());
                }
            } else {
                *runtime = patch;
            }
        }
        if disconnected {
            let mut points = self
                .points
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            mark_adapter_points_bad(&mut points, "mqtt");
        }
    }

    fn apply_mqtt_message(&self, mqtt: &Value, topic: &str, payload: &[u8]) {
        match self.decode_mqtt_reading(mqtt, topic, payload) {
            Ok((point_id, value)) => {
                let (updated, in_range) = {
                    let mut points = self
                        .points
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    if let Some(point) = points.iter_mut().find(|point| point.id == point_id) {
                        let in_range = apply_point_reading(point, value, true);
                        (true, in_range)
                    } else {
                        (false, false)
                    }
                };
                if updated {
                    self.set_mqtt_state(json!({
                        "state": "connected",
                        "connected": true,
                        "error": null,
                        "last_topic": topic,
                        "last_point_id": point_id,
                        "last_value": value,
                        "last_message_at_unix": unix_now(),
                    }));
                    let mut runtime = self
                        .mqtt_runtime
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    let messages = runtime["messages"].as_u64().unwrap_or(0) + 1;
                    runtime["messages"] = json!(messages);
                    if !in_range {
                        runtime["bad_values"] =
                            json!(runtime["bad_values"].as_u64().unwrap_or(0) + 1);
                        runtime["last_error"] = json!("decoded value is outside the point range");
                        runtime["last_error_topic"] = json!(topic);
                        runtime["last_error_at_unix"] = json!(unix_now());
                    }
                } else {
                    self.mqtt_bad_payload(
                        mqtt,
                        topic,
                        format!("point {point_id} is not in the adapter image"),
                        None,
                    );
                }
            }
            Err(error) => {
                self.mqtt_bad_payload(mqtt, topic, error.message, error.offending_point.as_deref())
            }
        }
    }

    /// Mark every point whose value could not be trusted as `bad`.
    ///
    /// `offending_point` carries a `point_id` that the rejected payload named
    /// explicitly (for example a point that is mapped to a different topic).
    /// That point is marked bad as well, even though it is not mapped to the
    /// topic the payload arrived on — otherwise a forged or misrouted payload
    /// would silently leave a stale `good` value in the point image.
    fn mqtt_bad_payload(
        &self,
        mqtt: &Value,
        topic: &str,
        error: String,
        offending_point: Option<&str>,
    ) {
        tracing::warn!("MQTT payload rejected on {topic}: {error}");
        let mut targets: Vec<String> = mqtt
            .get("read")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|read| {
                let read_topic = read["topic"].as_str().map(str::trim).unwrap_or("");
                read_topic == topic || topic_matches(read_topic, topic)
            })
            .filter_map(|read| read["point_id"].as_str().map(str::trim))
            .map(str::to_owned)
            .collect();
        if let Some(point_id) = offending_point {
            if !targets.iter().any(|id| id == point_id) {
                targets.push(point_id.to_owned());
            }
        }
        if !targets.is_empty() {
            let mut points = self
                .points
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            for point in points
                .iter_mut()
                .filter(|point| targets.iter().any(|id| id == &point.id))
            {
                point.quality = "bad".to_owned();
            }
        }
        let mut runtime = self
            .mqtt_runtime
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        runtime["bad_payloads"] = json!(runtime["bad_payloads"].as_u64().unwrap_or(0) + 1);
        runtime["last_error"] = json!(error);
        runtime["last_error_topic"] = json!(topic);
        runtime["last_error_at_unix"] = json!(unix_now());
    }

    fn decode_mqtt_reading(
        &self,
        mqtt: &Value,
        topic: &str,
        payload: &[u8],
    ) -> Result<(String, f64), MqttDecodeError> {
        let body: Value = serde_json::from_slice(payload)
            .map_err(|error| MqttDecodeError::other(format!("payload is not JSON: {error}")))?;
        let reads = mqtt
            .get("read")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let topic_mappings: Vec<&Value> = reads
            .iter()
            .filter(|read| {
                let read_topic = read["topic"].as_str().map(str::trim).unwrap_or("");
                read_topic == topic || topic_matches(read_topic, topic)
            })
            .collect();
        let body_point_id = body.get("point_id").and_then(Value::as_str).map(str::trim);
        let mapping = match body_point_id {
            Some(point_id) => topic_mappings
                .iter()
                .copied()
                .find(|mapping| mapping["point_id"].as_str().map(str::trim) == Some(point_id))
                .ok_or_else(|| {
                    MqttDecodeError::offending(
                        format!("point_id {point_id} is not authorized on topic {topic}"),
                        point_id,
                    )
                })?,
            None if topic_mappings.len() == 1 => topic_mappings[0],
            None => {
                return Err(MqttDecodeError::other(format!(
                    "topic {topic} maps {} points; payload must include point_id",
                    topic_mappings.len()
                )))
            }
        };
        let point_id = mapping["point_id"]
            .as_str()
            .ok_or_else(|| MqttDecodeError::other("mapping has no point_id"))?
            .trim()
            .to_owned();
        let path = mapping
            .get("value_path")
            .or_else(|| mapping.get("path"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|path| !path.is_empty());
        let raw = match path {
            Some(path) => body
                .pointer(&format!(
                    "/{}",
                    path.trim_start_matches('/').replace('.', "/")
                ))
                .and_then(Value::as_f64),
            None => body
                .get("value")
                .and_then(Value::as_f64)
                .or_else(|| body.as_f64()),
        }
        .ok_or_else(|| {
            MqttDecodeError::other(format!(
                "payload has no numeric value{}",
                path.map(|path| format!(" at {path}")).unwrap_or_default()
            ))
        })?;
        let scale = mqtt_mapping_number(mapping, "scale", 1.0).map_err(MqttDecodeError::other)?;
        if scale == 0.0 {
            return Err(MqttDecodeError::other(
                "MQTT mapping scale must be non-zero",
            ));
        }
        let offset = mqtt_mapping_number(mapping, "offset", 0.0).map_err(MqttDecodeError::other)?;
        let value = raw * scale + offset;
        if !value.is_finite() {
            return Err(MqttDecodeError::other("decoded MQTT value is not finite"));
        }
        Ok((point_id, value))
    }

    pub fn mqtt_runtime(&self) -> Value {
        self.mqtt_runtime
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    pub fn poll_once(&self) -> Result<Value, ApiError> {
        let real = self.real.as_ref().ok_or_else(|| {
            ApiError::conflict(
                "GATEWAY_NOT_CONFIGURED",
                "no AQUAPILOT_GATEWAY_CONFIG is active",
            )
        })?;
        if let Some(error) = &real.error {
            return Err(ApiError::new(
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                "GATEWAY_CONFIG_ERROR",
                "Gateway config is invalid",
                error.clone(),
            ));
        }
        let check = gateway::check_config_excluding(&real.config, &real.source, &["opcua", "mqtt"]);
        let failed: Vec<&str> = check["adapters"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|adapter| adapter["connected"].as_bool() != Some(true))
            .filter_map(|adapter| adapter["kind"].as_str())
            .collect();
        let mut points = self
            .points
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for adapter in check["adapters"].as_array().into_iter().flatten() {
            let adapter_kind = adapter["kind"].as_str().unwrap_or("");
            let adapter_ok = adapter["connected"].as_bool() == Some(true);
            for value in adapter["values"].as_array().into_iter().flatten() {
                let Some(id) = value["point_id"].as_str() else {
                    continue;
                };
                let Some(reading) = value["value"].as_f64() else {
                    continue;
                };
                if let Some(point) = points.iter_mut().find(|point| point.id == id) {
                    apply_point_reading(point, reading, adapter_ok);
                }
            }
            if !adapter_ok {
                for point in points
                    .iter_mut()
                    .filter(|point| point.adapter == adapter_kind)
                {
                    point.quality = "bad".to_owned();
                }
            }
        }
        for kind in failed {
            for point in points.iter_mut().filter(|point| point.adapter == kind) {
                point.quality = "bad".to_owned();
            }
        }
        drop(points);
        *self
            .last_check
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(check.clone());
        Ok(check)
    }

    pub fn last_check(&self) -> Option<Value> {
        self.last_check
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    pub fn points(&self) -> Vec<Point> {
        self.points
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    pub fn adapters(&self) -> Value {
        let points = self.points();
        if let Some(real) = &self.real {
            let check = self.last_check();
            let mqtt_runtime = self.mqtt_runtime();
            let opcua_runtime = self.opcua_runtime();
            let adapters = if let Some(error) = &real.error {
                json!([{
                    "kind": "gateway",
                    "endpoint": real.source,
                    "state": "config_error",
                    "simulated": false,
                    "error": error,
                }])
            } else if let Some(check) = &check {
                let mut merged = check["adapters"].clone();
                if let Some(list) = merged.as_array_mut() {
                    for adapter in &mut *list {
                        adapter["points"] = json!(points
                            .iter()
                            .filter(|point| point.adapter == adapter["kind"].as_str().unwrap_or(""))
                            .count());
                        if adapter["kind"] == "mqtt" && mqtt_runtime["state"] != "disabled" {
                            adapter["connected"] =
                                json!(mqtt_runtime["connected"].as_bool() == Some(true));
                            adapter["runtime"] = mqtt_runtime.clone();
                        }
                    }
                    if real.config.get("mqtt").is_some()
                        && mqtt_runtime["state"] != "disabled"
                        && !list.iter().any(|adapter| adapter["kind"] == "mqtt")
                    {
                        let mqtt = real.config.get("mqtt").unwrap_or(&Value::Null);
                        let mut adapter = json!({
                            "kind": "mqtt",
                            "mode": "real-mqtt-runtime",
                            "endpoint": mqtt.get("broker").and_then(Value::as_str).unwrap_or(""),
                            "connected": mqtt_runtime["connected"].as_bool() == Some(true),
                            "points": points.iter().filter(|point| point.adapter == "mqtt").count(),
                            "runtime": mqtt_runtime.clone(),
                            "error": mqtt_runtime["error"].clone(),
                        });
                        if let (Some(target), Some(security)) = (
                            adapter.as_object_mut(),
                            crate::gateway::mqtt_summary(mqtt).as_object(),
                        ) {
                            for (key, value) in security {
                                target.insert(key.clone(), value.clone());
                            }
                        }
                        list.push(adapter);
                    }
                    if real.config.get("opcua").is_some()
                        && !list.iter().any(|adapter| adapter["kind"] == "opcua")
                    {
                        let opcua = real.config.get("opcua").unwrap_or(&Value::Null);
                        let mut adapter = json!({
                            "kind": "opcua",
                            "mode": "real-opcua-session",
                            "endpoint": opcua.get("endpoint").and_then(Value::as_str).unwrap_or(""),
                            "connected": opcua_runtime["connected"].as_bool() == Some(true),
                            "points": points.iter().filter(|point| point.adapter == "opcua").count(),
                            "runtime": opcua_runtime.clone(),
                            "error": opcua_runtime["error"].clone(),
                        });
                        if let (Some(target), Some(security)) = (
                            adapter.as_object_mut(),
                            crate::opcua::summary(opcua).as_object(),
                        ) {
                            for (key, value) in security {
                                target.insert(key.clone(), value.clone());
                            }
                        }
                        list.push(adapter);
                    }
                }
                merged
            } else {
                let mut list = Vec::new();
                for kind in ["opcua", "modbus", "mqtt"] {
                    if let Some(config) = real.config.get(kind) {
                        let mut adapter = json!({
                            "kind": kind,
                            "endpoint": config.get("endpoint").or_else(|| config.get("broker")).and_then(Value::as_str).unwrap_or(""),
                            "state": "configured",
                            "simulated": false,
                            "points": points.iter().filter(|point| point.adapter == kind).count(),
                        });
                        if kind == "mqtt" {
                            adapter["connected"] =
                                json!(mqtt_runtime["connected"].as_bool() == Some(true));
                            adapter["runtime"] = mqtt_runtime.clone();
                            adapter["error"] = mqtt_runtime["error"].clone();
                            if let (Some(target), Some(security)) = (
                                adapter.as_object_mut(),
                                crate::gateway::mqtt_summary(config).as_object(),
                            ) {
                                for (key, value) in security {
                                    target.insert(key.clone(), value.clone());
                                }
                            }
                        }
                        if kind == "opcua" {
                            adapter["connected"] =
                                json!(opcua_runtime["connected"].as_bool() == Some(true));
                            adapter["runtime"] = opcua_runtime.clone();
                            adapter["error"] = opcua_runtime["error"].clone();
                            if let (Some(target), Some(security)) = (
                                adapter.as_object_mut(),
                                crate::opcua::summary(config).as_object(),
                            ) {
                                for (key, value) in security {
                                    target.insert(key.clone(), value.clone());
                                }
                            }
                        }
                        list.push(adapter);
                    }
                }
                Value::Array(list)
            };
            let mqtt_required = mqtt_runtime["state"] != "disabled";
            let mqtt_connected =
                !mqtt_required || mqtt_runtime["connected"].as_bool() == Some(true);
            let opcua_required = opcua_runtime["state"] != "disabled";
            let opcua_connected =
                !opcua_required || opcua_runtime["connected"].as_bool() == Some(true);
            let config_error = real.error.is_some();
            let sync_required = real.config.get("modbus").is_some();
            let any_active = real.config.get("modbus").is_some() || mqtt_required || opcua_required;
            let protocol_connected = if config_error {
                false
            } else if sync_required {
                check
                    .as_ref()
                    .and_then(|value| value["adapters"].as_array())
                    .map(|adapters| {
                        !adapters.is_empty()
                            && adapters
                                .iter()
                                .all(|adapter| adapter["connected"].as_bool() == Some(true))
                    })
                    .unwrap_or(false)
            } else {
                true
            };
            return json!({
                "adapters": adapters,
                "real": true,
                "source": real.source,
                "config_error": config_error,
                "all_connected": any_active && !config_error && protocol_connected && mqtt_connected && opcua_connected,
                "last_check": check,
                "mqtt_runtime": mqtt_runtime,
                "opcua_runtime": opcua_runtime,
                "note": "Real gateway: polling is fail-closed; MQTT and OPC UA telemetry are consumed by service runtime sessions. Only configured endpoints are contacted. Writes require an opcua.write or modbus.write mapping; OPC UA writes additionally require secure+authenticated transport or an explicit local allow_insecure_write flag.",
            });
        }
        let adapters = ["opcua", "modbus", "mqtt"].map(|kind| {
            let count = points.iter().filter(|point| point.adapter == kind).count();
            json!({
                "kind": kind,
                "endpoint": match kind {
                    "opcua" => "opc.tcp://127.0.0.1:4840/aquapilot",
                    "modbus" => "tcp://127.0.0.1:502",
                    _ => "mqtt://127.0.0.1:1883/aquapilot",
                },
                "state": "connected",
                "simulated": true,
                "points": count,
            })
        });
        json!({ "adapters": adapters, "note": "模拟适配层：不连接真实 PLC；写入只更新网关镜像并进入审计链。" })
    }

    pub async fn write(&self, request: WriteRequest, actor: &str) -> Result<Value, ApiError> {
        if request.point_id.trim().is_empty() {
            return Err(ApiError::new(
                axum::http::StatusCode::BAD_REQUEST,
                "POINT_REQUIRED",
                "Point is required",
                "point_id must not be empty",
            ));
        }
        if !request.value.is_finite() {
            return Err(ApiError::new(
                axum::http::StatusCode::BAD_REQUEST,
                "VALUE_NOT_FINITE",
                "Value must be finite",
                "value must be a finite number",
            ));
        }
        let client_id = request.client_id.trim();
        if client_id.chars().count() > 64 || client_id.chars().any(char::is_control) {
            return Err(ApiError::new(
                axum::http::StatusCode::UNPROCESSABLE_ENTITY,
                "INVALID_CLIENT_ID",
                "Invalid client id",
                "client_id must be at most 64 characters without control characters",
            ));
        }
        if request.reason.chars().count() > 400 || request.reason.chars().any(char::is_control) {
            return Err(ApiError::new(
                axum::http::StatusCode::UNPROCESSABLE_ENTITY,
                "INVALID_REASON",
                "Invalid write reason",
                "reason must be at most 400 characters without control characters",
            ));
        }
        let requested_point_id = request.point_id.trim().to_owned();
        let (point_id, min, max, writable) = {
            let points = self
                .points
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let point = points
                .iter()
                .find(|point| point.id == requested_point_id)
                .ok_or_else(|| {
                    ApiError::new(
                        axum::http::StatusCode::NOT_FOUND,
                        "POINT_NOT_FOUND",
                        "Unknown industrial point",
                        "point_id is not present in the adapter image",
                    )
                })?;
            (point.id.clone(), point.min, point.max, point.writable)
        };
        if !writable {
            return Err(ApiError::new(
                axum::http::StatusCode::CONFLICT,
                "POINT_READ_ONLY",
                "Point is read-only",
                "telemetry mirror points cannot be written",
            ));
        }
        if request.value < min || request.value > max {
            return Err(ApiError::new(
                axum::http::StatusCode::UNPROCESSABLE_ENTITY,
                "POINT_RANGE",
                "Value outside point range",
                format!("{point_id} must be between {min} and {max}"),
            ));
        }

        // One field write at a time. The points mutex is not held across the
        // network await, so OPC UA/Modbus latency cannot stall the telemetry
        // read path or the HTTP worker.
        let _write_guard = self.write_lock.lock().await;
        let initial_value = {
            let points = self
                .points
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            points
                .iter()
                .find(|point| point.id == point_id)
                .map(|point| point.value)
                .unwrap_or(request.value)
        };
        let mut reason = if request.reason.trim().is_empty() {
            "operator write".to_owned()
        } else {
            request.reason.trim().to_owned()
        };
        // `client_id` is caller-supplied correlation metadata, not an identity:
        // keep the authenticated actor as the audit subject and record client_id
        // in the reason instead of silently dropping the field.
        if !client_id.is_empty() {
            reason.push_str(&format!("; client_id={client_id}"));
        }
        // Phase 1: record the intent in the hash chain BEFORE any physical side
        // effect. If the intent cannot be persisted, fail closed and leave the
        // device untouched: an unaudited field write must never happen.
        let intent = self
            .store
            .append_audit(
                "industrial.write.intent",
                actor,
                &point_id,
                Some(initial_value),
                Some(request.value),
                &reason,
            )
            .map_err(|error| {
                tracing::error!(
                    point = %point_id,
                    error = %error,
                    "write audit intent failed; physical write not attempted"
                );
                ApiError::new(
                    axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                    "AUDIT_WRITE_FAILED",
                    "Write audit failed",
                    format!(
                        "{error}; audit intent could not be recorded, so no field write was attempted"
                    ),
                )
            })?;
        let field_write = if let Some(real) = &self.real {
            match self.write_real(real, &point_id, request.value).await {
                Ok(value) => value,
                Err(error) => {
                    // Best-effort outcome record so the chain does not end on an
                    // unmatched intent. The original field error is returned
                    // whether or not this second append succeeds.
                    let failed_reason = bounded_audit_reason(
                        &reason,
                        &format!("not applied: {} {}", error.code, error.detail),
                    );
                    if let Err(audit_error) = self.store.append_audit(
                        "industrial.write.failed",
                        actor,
                        &point_id,
                        Some(initial_value),
                        None,
                        &failed_reason,
                    ) {
                        tracing::error!(
                            point = %point_id,
                            intent_seq = intent.seq,
                            error = %audit_error,
                            "field write failed and its outcome audit also failed; intent record remains"
                        );
                    }
                    return Err(error);
                }
            }
        } else {
            Value::Null
        };
        // A Modbus register stores a quantized integer. Mirror and audit the
        // value that was actually encoded, not the floating-point request.
        let applied_value = field_write
            .get("applied_value")
            .and_then(Value::as_f64)
            .filter(|value| value.is_finite())
            .unwrap_or(request.value);
        let (updated, old_value) = {
            let mut points = self
                .points
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let Some(point) = points.iter_mut().find(|point| point.id == point_id) else {
                return Err(ApiError::internal(
                    "POINT_DISAPPEARED",
                    format!(
                        "point {point_id} disappeared from the adapter image after the field write; verify the field state before retrying; intent audit record #{} is already in the chain",
                        intent.seq
                    ),
                ));
            };
            let old_value = point.value;
            point.value = applied_value;
            (point.clone(), old_value)
        };
        let record = match self.store.append_audit(
            "industrial.write",
            actor,
            &point_id,
            Some(old_value),
            Some(applied_value),
            &reason,
        ) {
            Ok(record) => record,
            Err(error) => {
                let physical_applied = !field_write.is_null();
                let mut points = self
                    .points
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                if let Some(point) = points.iter_mut().find(|point| point.id == point_id) {
                    if point.value == applied_value && !physical_applied {
                        point.value = old_value;
                    }
                }
                tracing::error!(
                    point = %point_id,
                    intent_seq = intent.seq,
                    physical_applied,
                    error = %error,
                    "write outcome audit failed; intent record already anchors this attempt"
                );
                let detail = if physical_applied {
                    format!(
                        "{error}; intent audit record #{} is already in the chain; physical field write already applied; mirror keeps the written value; do not blindly retry",
                        intent.seq
                    )
                } else {
                    format!(
                        "{error}; intent audit record #{} is already in the chain; mirror rolled back; verify before retrying",
                        intent.seq
                    )
                };
                return Err(ApiError::new(
                    axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                    if physical_applied {
                        "AUDIT_WRITE_FAILED_PHYSICAL_APPLIED"
                    } else {
                        "AUDIT_WRITE_FAILED"
                    },
                    if physical_applied {
                        "Physical write applied but audit failed"
                    } else {
                        "Write audit failed"
                    },
                    detail,
                ));
            }
        };
        Ok(json!({
            "point": updated,
            "previous_value": old_value,
            "requested_value": request.value,
            "applied_value": applied_value,
            "field_write": field_write,
            "audit_intent": intent,
            "audit": record,
        }))
    }

    async fn write_real(
        &self,
        real: &RealGateway,
        point_id: &str,
        value: f64,
    ) -> Result<Value, ApiError> {
        if let Some(error) = &real.error {
            return Err(ApiError::new(
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                "GATEWAY_CONFIG_ERROR",
                "Gateway config is invalid",
                error.clone(),
            ));
        }
        let opcua_mapped = real
            .config
            .get("opcua")
            .and_then(|opcua| opcua.get("write"))
            .and_then(Value::as_array)
            .map(|writes| {
                writes
                    .iter()
                    .any(|write| write["point_id"].as_str().map(str::trim) == Some(point_id))
            })
            .unwrap_or(false);
        let modbus_mapped = real
            .config
            .get("modbus")
            .and_then(|modbus| modbus.get("write"))
            .and_then(Value::as_array)
            .map(|writes| {
                writes
                    .iter()
                    .any(|write| write["point_id"].as_str().map(str::trim) == Some(point_id))
            })
            .unwrap_or(false);
        if opcua_mapped && modbus_mapped {
            return Err(ApiError::conflict(
                "WRITE_MAPPING_CONFLICT",
                format!(
                    "{point_id} is mapped in both opcua.write and modbus.write; refusing an ambiguous field write"
                ),
            ));
        }
        if opcua_mapped {
            let opcua = real.config.get("opcua").ok_or_else(|| {
                ApiError::conflict("NO_WRITE_MAPPING", "opcua.write mapping is unavailable")
            })?;
            let detail = crate::opcua::write_once(opcua, point_id, value)
                .await
                .map_err(|error| {
                    ApiError::new(
                        axum::http::StatusCode::BAD_GATEWAY,
                        "GATEWAY_WRITE_FAILED",
                        "Real OPC UA write failed",
                        error,
                    )
                })?;
            return Ok(json!({"protocol": "opcua", "detail": detail, "applied_value": value}));
        }
        if !modbus_mapped {
            return Err(ApiError::conflict(
                "NO_WRITE_MAPPING",
                format!("{point_id} has no opcua.write or modbus.write mapping"),
            ));
        }
        let modbus = real.config.get("modbus").ok_or_else(|| {
            ApiError::conflict(
                "NO_WRITE_MAPPING",
                "no modbus adapter is configured for this write",
            )
        })?;
        let writes = modbus
            .get("write")
            .and_then(Value::as_array)
            .ok_or_else(|| {
                ApiError::conflict(
                    "NO_WRITE_MAPPING",
                    "modbus.write mapping is not configured; refusing to mirror a field write",
                )
            })?;
        let mapping = writes
            .iter()
            .find(|mapping| {
                mapping
                    .get("point_id")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    == Some(point_id)
            })
            .ok_or_else(|| {
                ApiError::conflict(
                    "POINT_NOT_MAPPED",
                    format!("{point_id} has no modbus.write mapping"),
                )
            })?;
        let register = mapping
            .get("register")
            .and_then(Value::as_u64)
            .ok_or_else(|| {
                ApiError::new(
                    axum::http::StatusCode::SERVICE_UNAVAILABLE,
                    "GATEWAY_WRITE_MAPPING",
                    "Invalid modbus.write mapping",
                    format!("{point_id} mapping must declare register 0..65535"),
                )
            })?;
        if register > u16::MAX as u64 {
            return Err(ApiError::new(
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                "GATEWAY_WRITE_MAPPING",
                "Invalid modbus.write mapping",
                format!("{point_id} register {register} is outside 0..65535"),
            ));
        }
        let unit_raw = match modbus.get("unit") {
            None | Some(Value::Null) => 1,
            Some(value) => value.as_u64().ok_or_else(|| {
                ApiError::new(
                    axum::http::StatusCode::SERVICE_UNAVAILABLE,
                    "GATEWAY_WRITE_MAPPING",
                    "Invalid modbus.unit",
                    "modbus.unit must be the integer 0..255",
                )
            })?,
        };
        if unit_raw > u8::MAX as u64 {
            return Err(ApiError::new(
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                "GATEWAY_WRITE_MAPPING",
                "Invalid modbus.unit",
                format!("modbus.unit {unit_raw} is outside 0..255"),
            ));
        }
        let scale = match mapping.get("scale") {
            None | Some(Value::Null) => 1.0,
            Some(value) => value
                .as_f64()
                .filter(|value| value.is_finite())
                .ok_or_else(|| {
                    ApiError::new(
                        axum::http::StatusCode::SERVICE_UNAVAILABLE,
                        "GATEWAY_WRITE_MAPPING",
                        "Invalid modbus.write scale",
                        "scale must be a finite number",
                    )
                })?,
        };
        let offset = match mapping.get("offset") {
            None | Some(Value::Null) => 0.0,
            Some(value) => value
                .as_f64()
                .filter(|value| value.is_finite())
                .ok_or_else(|| {
                    ApiError::new(
                        axum::http::StatusCode::SERVICE_UNAVAILABLE,
                        "GATEWAY_WRITE_MAPPING",
                        "Invalid modbus.write offset",
                        "offset must be a finite number",
                    )
                })?,
        };
        if scale == 0.0 {
            return Err(ApiError::new(
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                "GATEWAY_WRITE_MAPPING",
                "Invalid modbus.write scale/offset",
                "scale must be finite and non-zero; offset must be finite",
            ));
        }
        let raw = ((value - offset) / scale).round();
        if !(0.0..=65535.0).contains(&raw) {
            return Err(ApiError::new(
                axum::http::StatusCode::UNPROCESSABLE_ENTITY,
                "GATEWAY_WRITE_RANGE",
                "Value cannot be encoded as a 16-bit register",
                format!("raw={raw} from value={value}"),
            ));
        }
        let endpoint = modbus
            .get("endpoint")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        if endpoint.is_empty() {
            return Err(ApiError::new(
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                "GATEWAY_WRITE_MAPPING",
                "Invalid modbus.endpoint",
                "modbus.endpoint must not be empty",
            ));
        }
        let unit = unit_raw as u8;
        let timeout_seconds = match modbus.get("timeout_seconds") {
            None | Some(Value::Null) => 2.0,
            Some(value) => value
                .as_f64()
                .filter(|value| value.is_finite() && *value > 0.0)
                .ok_or_else(|| {
                    ApiError::new(
                        axum::http::StatusCode::SERVICE_UNAVAILABLE,
                        "GATEWAY_WRITE_MAPPING",
                        "Invalid modbus.timeout_seconds",
                        "timeout_seconds must be a finite positive number",
                    )
                })?,
        };
        let timeout =
            Duration::from_millis((timeout_seconds * 1000.0).clamp(200.0, 30_000.0) as u64);
        gateway::modbus_write(endpoint, unit, timeout, register as u16, raw as u16)
            .await
            .map_err(|error| {
                ApiError::new(
                    axum::http::StatusCode::BAD_GATEWAY,
                    "GATEWAY_WRITE_FAILED",
                    "Real Modbus write failed",
                    error,
                )
            })?;
        let applied_value = raw * scale + offset;
        Ok(json!({
            "protocol": "modbus",
            "register": register,
            "raw": raw,
            "applied_value": applied_value
        }))
    }

    pub fn audit(&self, limit: usize) -> Result<Vec<AuditRecord>, ApiError> {
        self.store.list_audit(limit).map_err(|error| {
            ApiError::new(
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                "AUDIT_READ_FAILED",
                "Audit read failed",
                error.to_string(),
            )
        })
    }
}

fn opcua_runtime_config(config: &Value) -> Value {
    let enabled = config
        .get("opcua")
        .map(crate::opcua::enabled)
        .unwrap_or(false);
    if !enabled {
        return json!({"state": "disabled", "connected": false, "transport": "disabled", "polls": 0, "notifications": 0, "subscription_items": 0, "bad_values": 0, "last_values": []});
    }
    let opcua = config.get("opcua").unwrap_or(&Value::Null);
    let subscribe = opcua
        .get("subscribe")
        .and_then(Value::as_array)
        .map(|items| items.len())
        .unwrap_or(0);
    let transport = if subscribe > 0 {
        "subscription"
    } else {
        "poll"
    };
    let publishing_interval_ms = opcua
        .get("subscription")
        .unwrap_or(opcua)
        .get("publishing_interval_ms")
        .and_then(Value::as_u64)
        .unwrap_or(1000);
    let mut runtime = json!({
        "state": "starting",
        "connected": false,
        "transport": transport,
        "polls": 0,
        "notifications": 0,
        "subscription_items": subscribe,
        "publishing_interval_ms": publishing_interval_ms,
        "bad_values": 0,
        "last_values": [],
        "error": Value::Null,
    });
    if let (Some(target), Some(security)) = (
        runtime.as_object_mut(),
        crate::opcua::summary(config.get("opcua").unwrap_or(&Value::Null)).as_object(),
    ) {
        for (key, value) in security {
            target.insert(key.clone(), value.clone());
        }
    }
    runtime
}

fn mqtt_runtime_config(config: &Value) -> Value {
    let Some(mqtt) = config.get("mqtt") else {
        return json!({"state": "disabled", "connected": false, "messages": 0, "bad_payloads": 0, "bad_values": 0, "topics": []});
    };
    if mqtt.get("enabled").and_then(Value::as_bool) == Some(false) {
        return json!({"state": "disabled", "connected": false, "messages": 0, "bad_payloads": 0, "bad_values": 0, "topics": []});
    }
    let topics = gateway::mqtt_topics(mqtt);
    if topics.is_empty() {
        return json!({
            "state": "error",
            "connected": false,
            "messages": 0,
            "bad_payloads": 0,
            "bad_values": 0,
            "topics": [],
            "error": "mqtt topics/read[].topic is empty; nothing to subscribe"
        });
    }
    let mut runtime = json!({
        "state": "starting",
        "connected": false,
        "messages": 0,
        "bad_payloads": 0,
        "bad_values": 0,
        "topics": topics,
        "last_topic": Value::Null,
        "last_point_id": Value::Null,
        "last_value": Value::Null,
        "error": Value::Null,
    });
    if let (Some(target), Some(security)) = (
        runtime.as_object_mut(),
        gateway::mqtt_summary(config.get("mqtt").unwrap_or(&Value::Null)).as_object(),
    ) {
        for (key, value) in security {
            target.insert(key.clone(), value.clone());
        }
    }
    runtime
}

/// MQTT 3.1.1/5 topic-filter matching without slicing bytes.
///
/// Rules: `+` matches exactly one level (including an empty level); `#` must
/// be the last level and matches zero or more remaining levels, so `a/#` also
/// matches `a`; wildcard filters starting with `#` or `+` never match `$`
/// system topics such as `$SYS/...`.
fn topic_matches(filter: &str, topic: &str) -> bool {
    if filter.is_empty() || topic.is_empty() {
        return false;
    }
    if topic.starts_with('$') && (filter.starts_with('#') || filter.starts_with('+')) {
        return false;
    }
    let filter_parts: Vec<&str> = filter.split('/').collect();
    let topic_parts: Vec<&str> = topic.split('/').collect();
    let mut index = 0;
    for (position, part) in filter_parts.iter().enumerate() {
        if *part == "#" {
            return position == filter_parts.len() - 1;
        }
        let Some(topic_part) = topic_parts.get(index) else {
            return false;
        };
        if *part != "+" && *part != *topic_part {
            return false;
        }
        index += 1;
    }
    index == topic_parts.len()
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

#[allow(clippy::too_many_arguments)]
fn point(
    id: &str,
    label: &str,
    unit: &str,
    kind: &str,
    adapter: &str,
    value: f64,
    min: f64,
    max: f64,
    writable: bool,
) -> Point {
    Point {
        id: id.to_owned(),
        label: label.to_owned(),
        unit: unit.to_owned(),
        kind: kind.to_owned(),
        adapter: adapter.to_owned(),
        value,
        min,
        max,
        writable,
        quality: "good".to_owned(),
    }
}

fn default_points() -> Vec<Point> {
    vec![
        point(
            "influent.flow",
            "进水流量",
            "m³/h",
            "setpoint",
            "modbus",
            1000.0,
            200.0,
            3000.0,
            true,
        ),
        point(
            "aerobic.do",
            "好氧 DO 设定",
            "mg/L",
            "setpoint",
            "opcua",
            2.0,
            0.0,
            10.0,
            true,
        ),
        point(
            "anoxic.recirc",
            "内回流比",
            "ratio",
            "setpoint",
            "modbus",
            2.0,
            0.0,
            5.0,
            true,
        ),
        point(
            "aerobic.kla",
            "好氧 KLa",
            "1/h",
            "setpoint",
            "opcua",
            8.0,
            0.0,
            600.0,
            true,
        ),
        point(
            "clarifier.ras",
            "RAS 流量",
            "m³/h",
            "setpoint",
            "modbus",
            500.0,
            0.0,
            2000.0,
            true,
        ),
        point(
            "clarifier.was",
            "WAS 流量",
            "m³/h",
            "setpoint",
            "modbus",
            20.0,
            0.0,
            200.0,
            true,
        ),
        point(
            "pac.dose",
            "PAC 剂量",
            "mg/L",
            "setpoint",
            "opcua",
            20.0,
            0.0,
            200.0,
            true,
        ),
        point(
            "reactor.temperature",
            "反应器温度",
            "°C",
            "setpoint",
            "modbus",
            20.0,
            5.0,
            40.0,
            true,
        ),
        point(
            "effluent.cod",
            "出水 COD",
            "mg/L",
            "measurement",
            "mqtt",
            32.5,
            0.0,
            1000.0,
            false,
        ),
        point(
            "effluent.nh4",
            "出水 NH4-N",
            "mg/L",
            "measurement",
            "mqtt",
            0.75,
            0.0,
            100.0,
            false,
        ),
        point(
            "effluent.tp",
            "出水 TP",
            "mg/L",
            "measurement",
            "mqtt",
            0.15,
            0.0,
            50.0,
            false,
        ),
    ]
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    use super::*;

    fn store() -> Store {
        Store::in_memory(4).expect("store")
    }

    fn assert_failed_write_audited(hub: &IndustrialHub, code: &str) {
        let records = hub.audit(5).expect("audit");
        assert_eq!(
            records.len(),
            2,
            "a failed write leaves an intent and a failed outcome record"
        );
        assert_eq!(records[0].action, "industrial.write.failed");
        assert_eq!(records[1].action, "industrial.write.intent");
        assert_eq!(records[0].previous_hash, records[1].hash);
        assert_eq!(records[0].new_value, None);
        assert!(
            records[0].reason.contains(code),
            "failed audit reason should carry {code}: {}",
            records[0].reason
        );
    }

    #[test]
    fn poll_once_reads_real_modbus_value() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
        let endpoint = listener.local_addr().expect("addr").to_string();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            let mut request = [0_u8; 12];
            stream.read_exact(&mut request).expect("read");
            let mut response = request[0..2].to_vec();
            response.extend_from_slice(&[0, 0, 0, 5, 1, 3, 2, 0, 100]);
            stream.write_all(&response).expect("write");
        });
        let hub = IndustrialHub::with_real_config(
            store(),
            json!({"modbus":{"endpoint":endpoint,"unit":1,"timeout_seconds":2,"read":[{"point_id":"influent.flow","register":0,"scale":10}]}}),
        );
        let check = hub.poll_once().expect("poll");
        assert_eq!(check["all_connected"], true);
        let point = hub
            .points()
            .into_iter()
            .find(|point| point.id == "influent.flow")
            .expect("point");
        assert_eq!(point.value, 1000.0);
        assert_eq!(point.quality, "good");
        server.join().expect("server");
    }

    #[tokio::test]
    async fn real_modbus_write_is_forwarded_before_audit() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
        let endpoint = listener.local_addr().expect("addr").to_string();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            let mut request = [0_u8; 12];
            stream.read_exact(&mut request).expect("read");
            assert_eq!(&request[7..], &[6, 0, 10, 0, 100]);
            let mut response = request[0..2].to_vec();
            response.extend_from_slice(&[0, 0, 0, 6, 1, 6, 0, 10, 0, 100]);
            stream.write_all(&response).expect("write");
        });
        let hub = IndustrialHub::with_real_config(
            store(),
            json!({"modbus":{"endpoint":endpoint,"unit":1,"timeout_seconds":2,"write":[{"point_id":"influent.flow","register":10,"scale":15}]}}),
        );
        let result = hub
            .write(
                WriteRequest {
                    point_id: "influent.flow".to_owned(),
                    value: 1500.0,
                    client_id: "test".to_owned(),
                    reason: "test write".to_owned(),
                },
                "tester",
            )
            .await
            .expect("write");
        assert_eq!(result["point"]["value"], 1500.0);
        assert_eq!(result["audit_intent"]["seq"], 1);
        assert_eq!(result["audit_intent"]["action"], "industrial.write.intent");
        assert_eq!(result["audit"]["seq"], 2);
        assert_eq!(result["audit"]["action"], "industrial.write");
        assert_eq!(
            result["audit"]["previous_hash"],
            result["audit_intent"]["hash"]
        );
        server.join().expect("server");
    }

    #[tokio::test]
    async fn failed_field_write_leaves_intent_and_failed_audit_without_touching_mirror() {
        let store = store();
        let hub = IndustrialHub::with_real_config(
            store.clone(),
            json!({
                "opcua": {"endpoint": "opc.tcp://127.0.0.1:1", "write": [{"point_id": "influent.flow", "node_id": "ns=2;s=flow"}]},
                "modbus": {"endpoint": "127.0.0.1:1", "unit": 1, "write": [{"point_id": "influent.flow", "register": 10, "scale": 1}]}
            }),
        );
        let before = hub
            .points()
            .into_iter()
            .find(|point| point.id == "influent.flow")
            .expect("point")
            .value;
        let error = hub
            .write(
                WriteRequest {
                    point_id: "influent.flow".to_owned(),
                    value: 1500.0,
                    client_id: "test".to_owned(),
                    reason: "conflict test".to_owned(),
                },
                "tester",
            )
            .await
            .expect_err("mapping conflict must fail the write");
        assert_eq!(error.code, "WRITE_MAPPING_CONFLICT");
        let after = hub
            .points()
            .into_iter()
            .find(|point| point.id == "influent.flow")
            .expect("point")
            .value;
        assert_eq!(before, after);
        let records = store.list_audit(10).expect("audit");
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].action, "industrial.write.failed");
        assert_eq!(records[0].new_value, None);
        assert_eq!(records[0].previous_hash, records[1].hash);
        assert!(records[0].reason.contains("WRITE_MAPPING_CONFLICT"));
        assert_eq!(records[1].action, "industrial.write.intent");
        assert_eq!(records[1].previous_value, Some(before));
        assert_eq!(records[1].new_value, Some(1500.0));
        assert!(records[1].reason.contains("client_id=test"));
        assert_eq!(records[1].previous_hash, "genesis");
    }

    #[test]
    fn runtime_mqtt_message_updates_measurement_point() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
        let endpoint = listener.local_addr().expect("addr").to_string();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            let mut header = [0_u8; 2];
            stream.read_exact(&mut header).expect("connect header");
            let mut body = vec![0_u8; header[1] as usize];
            stream.read_exact(&mut body).expect("connect body");
            stream
                .write_all(&[0x20, 0x02, 0x00, 0x00])
                .expect("connack");
            let mut subscribe = [0_u8; 1];
            stream.read_exact(&mut subscribe).expect("subscribe header");
            assert_eq!(subscribe[0], 0x82);
            let mut remaining = [0_u8; 1];
            stream.read_exact(&mut remaining).expect("subscribe length");
            let mut body = vec![0_u8; remaining[0] as usize];
            stream.read_exact(&mut body).expect("subscribe body");
            stream
                .write_all(&[0x90, 0x03, 0x00, 0x01, 0x01])
                .expect("suback-qos1");
            let topic = b"aquapilot/telemetry/effluent/cod";
            let payload = b"{\"value\":42.5}";
            let mut publish = vec![0x32, 0];
            publish[1] = (4 + topic.len() + payload.len()) as u8;
            publish.extend_from_slice(&(topic.len() as u16).to_be_bytes());
            publish.extend_from_slice(topic);
            publish.extend_from_slice(&[0x00, 0x02]);
            publish.extend_from_slice(payload);
            stream.write_all(&publish).expect("publish");
            let mut ack = [0_u8; 4];
            stream.read_exact(&mut ack).expect("puback");
            assert_eq!(ack, [0x40, 0x02, 0x00, 0x02]);
        });
        let config = json!({"mqtt":{"broker":endpoint,"client_id":"aquapilot-test","read":[{"topic":"aquapilot/telemetry/effluent/cod","point_id":"effluent.cod"}]}});
        let hub = IndustrialHub::with_real_config(store(), config.clone());
        gateway::mqtt_consume(&config["mqtt"], Some(1), |event| match event {
            gateway::MqttEvent::Connected => {
                hub.set_mqtt_state(json!({"state":"connected","connected":true}))
            }
            gateway::MqttEvent::Message { topic, payload } => {
                hub.apply_mqtt_message(&config["mqtt"], &topic, &payload)
            }
        })
        .expect("consume");
        let point = hub
            .points()
            .into_iter()
            .find(|point| point.id == "effluent.cod")
            .expect("point");
        assert_eq!(point.value, 42.5);
        assert_eq!(point.quality, "good");
        assert_eq!(hub.mqtt_runtime()["messages"], 1);
        assert_eq!(hub.mqtt_runtime()["last_point_id"], "effluent.cod");
        server.join().expect("server");
    }

    #[test]
    fn mqtt_payload_with_bad_topic_mapping_is_counted_not_written() {
        let hub = IndustrialHub::with_real_config(
            store(),
            json!({"mqtt":{"broker":"127.0.0.1:1","read":[{"topic":"expected/topic","point_id":"effluent.cod"}]}}),
        );
        hub.apply_mqtt_message(
            &json!({"read":[{"topic":"expected/topic","point_id":"effluent.cod"}]}),
            "wrong/topic",
            b"{\"value\":1.0}",
        );
        assert_eq!(hub.mqtt_runtime()["bad_payloads"], 1);
        let point = hub
            .points()
            .into_iter()
            .find(|point| point.id == "effluent.cod")
            .expect("point");
        assert_eq!(point.value, 32.5);
    }

    #[test]
    fn mqtt_single_level_wildcard_does_not_match_deeper_topics() {
        assert!(topic_matches("telemetry/+", "telemetry/cod"));
        assert!(!topic_matches("telemetry/+", "telemetry/cod/extra"));
        assert!(!topic_matches("telemetry/cod", "telemetry/cod/extra"));
        assert!(topic_matches("telemetry/#", "telemetry/cod/extra"));
    }

    #[test]
    fn mqtt_wildcards_follow_multilevel_empty_level_and_dollar_topic_rules() {
        assert!(topic_matches("telemetry/#", "telemetry"));
        assert!(topic_matches("telemetry/#", "telemetry/"));
        assert!(topic_matches("telemetry/+", "telemetry/"));
        assert!(topic_matches("#", "telemetry/cod"));
        assert!(topic_matches("telemetry/+/cod", "telemetry/unit1/cod"));
        assert!(!topic_matches(
            "telemetry/+/cod",
            "telemetry/unit1/extra/cod"
        ));
        assert!(!topic_matches("telemetry/#/x", "telemetry/cod"));
        assert!(!topic_matches("#", "$SYS/broker/uptime"));
        assert!(!topic_matches("+/broker", "$SYS/broker"));
        assert!(topic_matches("$SYS/#", "$SYS/broker/uptime"));
        assert!(!topic_matches("", "telemetry"));
        assert!(!topic_matches("telemetry", ""));
    }

    #[test]
    fn mqtt_point_id_cannot_cross_topic() {
        let hub = IndustrialHub::with_real_config(
            store(),
            json!({"mqtt":{"broker":"127.0.0.1:1","read":[{"topic":"telemetry/cod","point_id":"effluent.cod"}]}}),
        );
        hub.apply_mqtt_message(
            &json!({"read":[{"topic":"telemetry/cod","point_id":"effluent.cod"}]}),
            "telemetry/cod",
            b"{\"point_id\":\"effluent.tp\",\"value\":9.0}",
        );
        assert_eq!(hub.mqtt_runtime()["bad_payloads"], 1);
        let cod = hub
            .points()
            .into_iter()
            .find(|point| point.id == "effluent.cod")
            .expect("cod");
        assert_eq!(cod.value, 32.5);
        let tp = hub
            .points()
            .into_iter()
            .find(|point| point.id == "effluent.tp")
            .expect("tp");
        assert_eq!(tp.value, 0.15);
        // The cross-topic point named in the rejected payload must not keep a
        // stale `good` label: it was not measured, it was spoofed.
        assert_eq!(tp.quality, "bad");
        assert_eq!(cod.quality, "bad");
    }

    #[test]
    fn mqtt_multi_point_topic_routes_by_point_id() {
        let config = json!({"read":[
            {"topic":" telemetry/effluent ","point_id":"effluent.cod"},
            {"topic":" telemetry/effluent ","point_id":"effluent.tp"}
        ]});
        let hub = IndustrialHub::with_real_config(
            store(),
            json!({"mqtt":{"broker":"127.0.0.1:1","read":config["read"].clone()}}),
        );
        hub.apply_mqtt_message(&config, "telemetry/effluent", b"{\"value\":0.99}");
        assert_eq!(hub.mqtt_runtime()["bad_payloads"], 1);
        hub.apply_mqtt_message(
            &config,
            "telemetry/effluent",
            b"{\"point_id\":\" effluent.tp \",\"value\":0.22}",
        );
        let tp = hub
            .points()
            .into_iter()
            .find(|point| point.id == "effluent.tp")
            .expect("tp");
        assert_eq!(tp.value, 0.22);
        assert_eq!(tp.quality, "good");
    }

    #[test]
    fn mqtt_out_of_range_value_is_marked_bad() {
        let hub = IndustrialHub::with_real_config(
            store(),
            json!({"mqtt":{"broker":"127.0.0.1:1","read":[{"topic":"telemetry/cod","point_id":"effluent.cod"}]}}),
        );
        hub.apply_mqtt_message(
            &json!({"read":[{"topic":"telemetry/cod","point_id":"effluent.cod"}]}),
            "telemetry/cod",
            b"{\"value\":9999.0}",
        );
        let cod = hub
            .points()
            .into_iter()
            .find(|point| point.id == "effluent.cod")
            .expect("cod");
        assert_eq!(cod.value, 9999.0);
        assert_eq!(cod.quality, "bad");
        assert_eq!(hub.mqtt_runtime()["bad_values"], 1);
        assert_eq!(hub.mqtt_runtime()["messages"], 1);
    }

    #[test]
    fn disconnect_marks_live_points_bad_instead_of_leaving_stale_good() {
        let hub = IndustrialHub::with_real_config(
            store(),
            json!({"mqtt":{"broker":"127.0.0.1:1","read":[{"topic":"telemetry/cod","point_id":"effluent.cod"}]}}),
        );
        hub.apply_mqtt_message(
            &json!({"read":[{"topic":"telemetry/cod","point_id":"effluent.cod"}]}),
            "telemetry/cod",
            b"{\"value\":33.0}",
        );
        let cod = hub
            .points()
            .into_iter()
            .find(|point| point.id == "effluent.cod")
            .expect("cod");
        assert_eq!(cod.quality, "good");
        hub.set_mqtt_state(json!({"state":"error","connected":false,"error":"broker lost"}));
        let cod = hub
            .points()
            .into_iter()
            .find(|point| point.id == "effluent.cod")
            .expect("cod");
        assert_eq!(cod.quality, "bad");
    }

    #[test]
    fn opcua_bad_subscription_marks_point_bad_without_erasing_last_value() {
        let hub = IndustrialHub::with_real_config(
            store(),
            json!({"opcua":{"endpoint":"opc.tcp://127.0.0.1:4841","read":[{"point_id":"aerobic.do","node_id":"ns=2;s=DO"}]}}),
        );
        hub.apply_opcua_values(vec![json!({"point_id":"aerobic.do","value":2.5})]);
        let do_point = hub
            .points()
            .into_iter()
            .find(|point| point.id == "aerobic.do")
            .expect("do point");
        assert_eq!(do_point.value, 2.5);
        assert_eq!(do_point.quality, "good");

        // A Bad subscription status arrives with value=null. The last finite
        // image may stay for context, but its quality must not stay good.
        hub.apply_opcua_values(vec![json!({
            "point_id":"aerobic.do",
            "value":null,
            "quality":"bad",
            "status":"BadCommunicationError"
        })]);
        let do_point = hub
            .points()
            .into_iter()
            .find(|point| point.id == "aerobic.do")
            .expect("do point");
        assert_eq!(do_point.value, 2.5);
        assert_eq!(do_point.quality, "bad");
        assert_eq!(hub.opcua_runtime()["bad_values"], 1);
        assert_eq!(hub.opcua_runtime()["last_values"][0]["quality"], "bad");
    }

    #[test]
    fn adapters_are_not_healthy_before_a_check_or_after_a_config_error() {
        let hub = IndustrialHub::with_real_config(
            store(),
            json!({"modbus":{"endpoint":"127.0.0.1:1","unit":1,"read":[]}}),
        );
        let adapters = hub.adapters();
        assert_eq!(adapters["all_connected"], false);

        let hub = IndustrialHub::with_real(
            store(),
            Some(RealGateway {
                config: Value::Null,
                source: "broken.json".to_owned(),
                error: Some("config parse failed".to_owned()),
                interval: Duration::from_secs(2),
            }),
        );
        let adapters = hub.adapters();
        assert_eq!(adapters["config_error"], true);
        assert_eq!(adapters["all_connected"], false);
    }

    #[test]
    fn empty_or_disabled_gateway_config_is_not_healthy() {
        let hub = IndustrialHub::with_real_config(store(), json!({}));
        assert_eq!(hub.adapters()["all_connected"], false);
        let hub = IndustrialHub::with_real_config(store(), json!({"mqtt":{"enabled":false}}));
        assert_eq!(hub.adapters()["all_connected"], false);
        let hub = IndustrialHub::with_real_config(store(), json!({"opcua":{"enabled":false}}));
        assert_eq!(hub.adapters()["all_connected"], false);
    }

    #[test]
    fn adapters_are_not_all_connected_until_mqtt_runtime_is_live() {
        let hub = IndustrialHub::with_real_config(
            store(),
            json!({"mqtt":{"broker":"127.0.0.1:1","read":[{"topic":"telemetry/cod","point_id":"effluent.cod"}]}}),
        );
        *hub.last_check
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(json!({
            "adapters":[{"kind":"mqtt","connected":true}],
            "all_connected": true
        }));
        assert_eq!(hub.adapters()["all_connected"], false);
        hub.set_mqtt_state(json!({"state":"connected","connected":true}));
        assert_eq!(hub.adapters()["all_connected"], true);
    }

    #[test]
    fn adapters_require_opcua_session_when_configured() {
        let hub = IndustrialHub::with_real_config(
            store(),
            json!({"opcua":{"endpoint":"opc.tcp://127.0.0.1:4841","read":[{"point_id":"aerobic.do","node_id":"ns=2;s=DO"}]}}),
        );
        *hub.last_check
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) =
            Some(json!({"adapters":[],"all_connected":false}));
        assert_eq!(hub.adapters()["all_connected"], false);
        hub.set_opcua_state(json!({"state":"connected","connected":true,"polls":1}));
        assert_eq!(hub.adapters()["all_connected"], true);
    }

    #[tokio::test]
    async fn conflicting_write_mappings_fail_closed() {
        let hub = IndustrialHub::with_real_config(
            store(),
            json!({
                "opcua": {"endpoint":"opc.tcp://127.0.0.1:1","write":[{"point_id":"influent.flow","node_id":"ns=2;s=Flow_SP"}]},
                "modbus": {"endpoint":"127.0.0.1:1","write":[{"point_id":"influent.flow","register":10}]}
            }),
        );
        let error = hub
            .write(
                WriteRequest {
                    point_id: "influent.flow".to_owned(),
                    value: 1500.0,
                    client_id: "test".to_owned(),
                    reason: "test".to_owned(),
                },
                "tester",
            )
            .await
            .expect_err("conflicting mappings");
        assert_eq!(error.code, "WRITE_MAPPING_CONFLICT");
        assert_failed_write_audited(&hub, "WRITE_MAPPING_CONFLICT");
        let point = hub
            .points()
            .into_iter()
            .find(|point| point.id == "influent.flow")
            .expect("point");
        assert_eq!(point.value, 1000.0);
    }

    #[tokio::test]
    async fn unmapped_real_write_fails_closed_with_audited_failure() {
        let hub = IndustrialHub::with_real_config(
            store(),
            json!({"modbus":{"endpoint":"127.0.0.1:1","unit":1,"timeout_seconds":0.2,"read":[]}}),
        );
        let error = hub
            .write(
                WriteRequest {
                    point_id: "influent.flow".to_owned(),
                    value: 1500.0,
                    client_id: "test".to_owned(),
                    reason: "test".to_owned(),
                },
                "tester",
            )
            .await
            .expect_err("unmapped write");
        assert_eq!(error.code, "NO_WRITE_MAPPING");
        assert_failed_write_audited(&hub, "NO_WRITE_MAPPING");
    }

    #[tokio::test]
    async fn modbus_write_without_register_fails_closed() {
        let hub = IndustrialHub::with_real_config(
            store(),
            json!({"modbus":{"endpoint":"127.0.0.1:1","unit":1,"timeout_seconds":0.2,"write":[{"point_id":"influent.flow","scale":15}]}}),
        );
        let error = hub
            .write(
                WriteRequest {
                    point_id: " influent.flow ".to_owned(),
                    value: 1500.0,
                    client_id: "test".to_owned(),
                    reason: "missing register".to_owned(),
                },
                "tester",
            )
            .await
            .expect_err("missing register");
        assert_eq!(error.code, "GATEWAY_WRITE_MAPPING");
        assert_failed_write_audited(&hub, "GATEWAY_WRITE_MAPPING");
        let point = hub
            .points()
            .into_iter()
            .find(|point| point.id == "influent.flow")
            .expect("point");
        assert_eq!(point.value, 1000.0);
    }

    #[tokio::test]
    async fn unreachable_real_write_keeps_value_and_records_failed_audit() {
        let hub = IndustrialHub::with_real_config(
            store(),
            json!({"modbus":{"endpoint":"127.0.0.1:1","unit":1,"timeout_seconds":0.2,"write":[{"point_id":"influent.flow","register":10}]}}),
        );
        let error = hub
            .write(
                WriteRequest {
                    point_id: "influent.flow".to_owned(),
                    value: 1500.0,
                    client_id: "test".to_owned(),
                    reason: "test".to_owned(),
                },
                "tester",
            )
            .await
            .expect_err("unreachable write");
        assert_eq!(error.code, "GATEWAY_WRITE_FAILED");
        assert_failed_write_audited(&hub, "GATEWAY_WRITE_FAILED");
        let point = hub
            .points()
            .into_iter()
            .find(|point| point.id == "influent.flow")
            .expect("point");
        assert_eq!(point.value, 1000.0);
    }
}
