//! Visual workflow orchestration: DAG definitions, validation and execution.
//!
//! The browser editor (Cytoscape.js) stores nodes/edges + node params as JSON.
//! The server re-validates the DAG (known node types, unique ids, edge
//! endpoints, acyclicity) and executes it in topological order, calling the
//! same ML training/evaluation/registry code as the manual ML lab. Every node
//! result, audit record and produced model run is persisted.

use std::collections::{HashMap, HashSet, VecDeque};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::error::FieldError;
use crate::ml::{self, MlRunRequest, ModelParams, SplitSpec};
use crate::store::{Store, WorkflowRecord, WorkflowRunRecord};

pub const NODE_TYPES: &[&str] = &[
    "data.load",
    "data.split",
    "model.train",
    "model.evaluate",
    "control.gate",
    "model.register",
    "audit.log",
];

pub const NODE_LABELS: &[(&str, &str)] = &[
    ("data.load", "数据加载"),
    ("data.split", "训练/验证/测试划分"),
    ("model.train", "模型训练（Ridge / MLP / 随机森林）"),
    ("model.evaluate", "测试集评估"),
    ("control.gate", "指标门禁"),
    ("model.register", "模型注册 / 冠军晋级"),
    ("audit.log", "审计记录"),
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeDef {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub x: f64,
    #[serde(default)]
    pub y: f64,
    #[serde(default)]
    pub params: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EdgeDef {
    #[serde(alias = "source")]
    pub from: String,
    #[serde(alias = "target")]
    pub to: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkflowDefinition {
    #[serde(default)]
    pub nodes: Vec<NodeDef>,
    #[serde(default)]
    pub edges: Vec<EdgeDef>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkflowRequest {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub definition: Value,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WorkflowRunParams {
    #[serde(default)]
    pub dataset_id: Option<String>,
    #[serde(default)]
    pub target: Option<String>,
    #[serde(default)]
    pub features: Option<Vec<String>>,
    #[serde(default)]
    pub model_kind: Option<String>,
    #[serde(default)]
    pub model_name: Option<String>,
    #[serde(default)]
    pub split: Option<SplitSpec>,
    #[serde(default)]
    pub params: Option<ModelParams>,
}

pub fn node_label(kind: &str) -> &'static str {
    NODE_LABELS
        .iter()
        .find(|(k, _)| *k == kind)
        .map(|(_, label)| *label)
        .unwrap_or("未知节点")
}

pub fn parse_definition(raw: &Value) -> Result<WorkflowDefinition, Vec<FieldError>> {
    let mut errors = Vec::new();
    let nodes_value = raw.get("nodes").and_then(Value::as_array);
    let edges_value = raw.get("edges").and_then(Value::as_array);
    let Some(nodes_arr) = nodes_value else {
        errors.push(FieldError {
            field: "definition.nodes".to_owned(),
            code: "required".to_owned(),
            detail: "definition.nodes must be an array".to_owned(),
        });
        return Err(errors);
    };
    let edges_arr = edges_value.map(Vec::as_slice).unwrap_or(&[]);
    if nodes_arr.is_empty() {
        errors.push(FieldError {
            field: "definition.nodes".to_owned(),
            code: "empty".to_owned(),
            detail: "workflow needs at least one node".to_owned(),
        });
    }
    if nodes_arr.len() > 40 {
        errors.push(FieldError {
            field: "definition.nodes".to_owned(),
            code: "too_many".to_owned(),
            detail: "workflow supports at most 40 nodes".to_owned(),
        });
    }
    let mut nodes = Vec::new();
    let mut ids = HashSet::new();
    for (i, raw_node) in nodes_arr.iter().enumerate() {
        let Ok(node) = serde_json::from_value::<NodeDef>(raw_node.clone()) else {
            errors.push(FieldError {
                field: format!("definition.nodes[{i}]"),
                code: "schema".to_owned(),
                detail: "node must be {id,type,label,x,y,params}".to_owned(),
            });
            continue;
        };
        let id = node.id.trim().to_owned();
        if id.is_empty() || id.len() > 48 {
            errors.push(FieldError {
                field: format!("definition.nodes[{i}].id"),
                code: "invalid".to_owned(),
                detail: "node id must be 1-48 chars".to_owned(),
            });
        }
        if !ids.insert(id.clone()) {
            errors.push(FieldError {
                field: format!("definition.nodes[{i}].id"),
                code: "duplicate".to_owned(),
                detail: format!("duplicate node id `{id}`"),
            });
        }
        if !NODE_TYPES.contains(&node.kind.as_str()) {
            errors.push(FieldError {
                field: format!("definition.nodes[{i}].type"),
                code: "enum".to_owned(),
                detail: format!("unknown node type `{}`", node.kind),
            });
        }
        if !node.x.is_finite() || !node.y.is_finite() {
            errors.push(FieldError {
                field: format!("definition.nodes[{i}]"),
                code: "position".to_owned(),
                detail: "node x/y must be finite numbers".to_owned(),
            });
        }
        if !node.params.is_object() && !node.params.is_null() {
            errors.push(FieldError {
                field: format!("definition.nodes[{i}].params"),
                code: "schema".to_owned(),
                detail: "node params must be an object".to_owned(),
            });
        }
        let label = if node.label.trim().is_empty() {
            node_label(&node.kind).to_owned()
        } else {
            node.label.trim().chars().take(60).collect()
        };
        nodes.push(NodeDef {
            id,
            kind: node.kind,
            label,
            x: node.x,
            y: node.y,
            params: node.params,
        });
    }
    let mut edges = Vec::new();
    let mut edge_set = HashSet::new();
    for (i, raw_edge) in edges_arr.iter().enumerate() {
        let Ok(edge) = serde_json::from_value::<EdgeDef>(raw_edge.clone()) else {
            errors.push(FieldError {
                field: format!("definition.edges[{i}]"),
                code: "schema".to_owned(),
                detail: "edge must be {from,to}".to_owned(),
            });
            continue;
        };
        let from = edge.from.trim().to_owned();
        let to = edge.to.trim().to_owned();
        if from == to {
            errors.push(FieldError {
                field: format!("definition.edges[{i}]"),
                code: "self_loop".to_owned(),
                detail: "self-loop edges are not allowed".to_owned(),
            });
            continue;
        }
        if !ids.contains(&from) || !ids.contains(&to) {
            errors.push(FieldError {
                field: format!("definition.edges[{i}]"),
                code: "endpoint".to_owned(),
                detail: format!("edge `{from}` → `{to}` references an unknown node"),
            });
            continue;
        }
        if !edge_set.insert((from.clone(), to.clone())) {
            errors.push(FieldError {
                field: format!("definition.edges[{i}]"),
                code: "duplicate".to_owned(),
                detail: format!("duplicate edge `{from}` → `{to}`"),
            });
            continue;
        }
        edges.push(EdgeDef { from, to });
    }
    if edges_arr.len() > 120 {
        errors.push(FieldError {
            field: "definition.edges".to_owned(),
            code: "too_many".to_owned(),
            detail: "workflow supports at most 120 edges".to_owned(),
        });
    }
    // Must contain at least one data.load node.
    if !nodes.is_empty() && !nodes.iter().any(|n| n.kind == "data.load") {
        errors.push(FieldError {
            field: "definition.nodes".to_owned(),
            code: "missing_source".to_owned(),
            detail: "workflow needs at least one data.load source node".to_owned(),
        });
    }
    if errors.is_empty() {
        if let Err(cycle_error) = topological_order(&nodes, &edges) {
            errors.push(FieldError {
                field: "definition.edges".to_owned(),
                code: "cycle".to_owned(),
                detail: cycle_error,
            });
        }
    }
    if errors.is_empty() {
        Ok(WorkflowDefinition { nodes, edges })
    } else {
        Err(errors)
    }
}

pub fn topological_order(nodes: &[NodeDef], edges: &[EdgeDef]) -> Result<Vec<String>, String> {
    let mut indegree: HashMap<&str, usize> = nodes.iter().map(|n| (n.id.as_str(), 0)).collect();
    let mut adj: HashMap<&str, Vec<&str>> =
        nodes.iter().map(|n| (n.id.as_str(), Vec::new())).collect();
    for edge in edges {
        if let Some(list) = adj.get_mut(edge.from.as_str()) {
            list.push(edge.to.as_str());
        }
        if let Some(d) = indegree.get_mut(edge.to.as_str()) {
            *d += 1;
        }
    }
    let mut queue: VecDeque<&str> = nodes
        .iter()
        .filter(|n| indegree.get(n.id.as_str()).copied().unwrap_or(0) == 0)
        .map(|n| n.id.as_str())
        .collect();
    let mut order = Vec::with_capacity(nodes.len());
    while let Some(id) = queue.pop_front() {
        order.push(id.to_owned());
        if let Some(next) = adj.get(id) {
            for target in next {
                if let Some(d) = indegree.get_mut(target) {
                    *d -= 1;
                    if *d == 0 {
                        queue.push_back(target);
                    }
                }
            }
        }
    }
    if order.len() != nodes.len() {
        return Err("workflow graph contains a cycle".to_owned());
    }
    Ok(order)
}

pub fn workflow_view(record: &WorkflowRecord) -> Value {
    let definition: Value = serde_json::from_str(&record.definition_json)
        .unwrap_or_else(|_| json!({"nodes":[],"edges":[]}));
    let node_count = definition
        .get("nodes")
        .and_then(Value::as_array)
        .map(Vec::len)
        .unwrap_or(0);
    let edge_count = definition
        .get("edges")
        .and_then(Value::as_array)
        .map(Vec::len)
        .unwrap_or(0);
    json!({
        "id": record.id,
        "name": record.name,
        "description": record.description,
        "definition": definition,
        "node_count": node_count,
        "edge_count": edge_count,
        "version": record.version,
        "created_at": record.created_at,
        "updated_at": record.updated_at,
        "actor": record.actor,
    })
}

pub fn workflow_run_view(record: &WorkflowRunRecord) -> Value {
    let parse = |raw: &str| serde_json::from_str::<Value>(raw).unwrap_or(Value::Null);
    json!({
        "id": record.id,
        "workflow_id": record.workflow_id,
        "workflow_name": record.workflow_name,
        "status": record.status,
        "definition": parse(&record.definition_json),
        "params": parse(&record.params_json),
        "nodes": parse(&record.node_results_json),
        "result": record.result_json.as_deref().and_then(|s| serde_json::from_str::<Value>(s).ok()),
        "error": record.error,
        "created_at": record.created_at,
        "started_at": record.started_at,
        "finished_at": record.finished_at,
        "actor": record.actor,
    })
}

fn param_str(params: &Value, key: &str) -> Option<String> {
    params
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}
fn param_f64(params: &Value, key: &str) -> Option<f64> {
    params.get(key).and_then(Value::as_f64)
}
fn param_usize(params: &Value, key: &str) -> Option<usize> {
    params.get(key).and_then(Value::as_u64).map(|v| v as usize)
}

pub fn create_workflow_record(
    store: &Store,
    request: &WorkflowRequest,
    actor: &str,
) -> Result<WorkflowRecord, Vec<FieldError>> {
    let name = request.name.trim();
    let mut errors = Vec::new();
    if name.is_empty() || name.chars().count() > 96 {
        errors.push(FieldError {
            field: "name".to_owned(),
            code: if name.is_empty() { "empty" } else { "too_long" }.to_owned(),
            detail: "workflow name must be 1-96 characters".to_owned(),
        });
    }
    if request.description.chars().count() > 400 {
        errors.push(FieldError {
            field: "description".to_owned(),
            code: "too_long".to_owned(),
            detail: "description must be <= 400 characters".to_owned(),
        });
    }
    match parse_definition(&request.definition) {
        Ok(_) => {}
        Err(mut parse_errors) => errors.append(&mut parse_errors),
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let now = now_seconds();
    let record = WorkflowRecord {
        id: format!("wf-{}", uuid::Uuid::new_v4().simple()),
        name: name.chars().take(96).collect(),
        description: request.description.trim().chars().take(400).collect(),
        definition_json: request.definition.to_string(),
        version: 1,
        created_at: now,
        updated_at: now,
        actor: actor.to_owned(),
    };
    store.insert_workflow(&record).map_err(|error| {
        vec![FieldError {
            field: "store".to_owned(),
            code: "store_error".to_owned(),
            detail: error.to_string(),
        }]
    })?;
    Ok(record)
}

pub fn update_workflow_record(
    store: &Store,
    existing: &WorkflowRecord,
    request: &WorkflowRequest,
    actor: &str,
) -> Result<WorkflowRecord, Vec<FieldError>> {
    let name = request.name.trim();
    let mut errors = Vec::new();
    if name.is_empty() || name.chars().count() > 96 {
        errors.push(FieldError {
            field: "name".to_owned(),
            code: if name.is_empty() { "empty" } else { "too_long" }.to_owned(),
            detail: "workflow name must be 1-96 characters".to_owned(),
        });
    }
    if request.description.chars().count() > 400 {
        errors.push(FieldError {
            field: "description".to_owned(),
            code: "too_long".to_owned(),
            detail: "description must be <= 400 characters".to_owned(),
        });
    }
    match parse_definition(&request.definition) {
        Ok(_) => {}
        Err(mut parse_errors) => errors.append(&mut parse_errors),
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let updated = WorkflowRecord {
        id: existing.id.clone(),
        name: name.chars().take(96).collect(),
        description: request.description.trim().chars().take(400).collect(),
        definition_json: request.definition.to_string(),
        version: existing.version + 1,
        created_at: existing.created_at,
        updated_at: now_seconds(),
        actor: actor.to_owned(),
    };
    store.update_workflow(&updated).map_err(|error| {
        vec![FieldError {
            field: "store".to_owned(),
            code: "store_error".to_owned(),
            detail: error.to_string(),
        }]
    })?;
    Ok(updated)
}

pub fn start_workflow_run(
    store: &Store,
    workflow: &WorkflowRecord,
    params: &WorkflowRunParams,
    actor: &str,
) -> Result<WorkflowRunRecord, Vec<FieldError>> {
    let definition_value: Value =
        serde_json::from_str(&workflow.definition_json).unwrap_or_else(|_| json!({}));
    parse_definition(&definition_value)?;
    let record = WorkflowRunRecord {
        id: format!("wfr-{}", uuid::Uuid::new_v4().simple()),
        workflow_id: workflow.id.clone(),
        workflow_name: workflow.name.clone(),
        status: "queued".to_owned(),
        definition_json: workflow.definition_json.clone(),
        params_json: serde_json::to_string(params).unwrap_or_else(|_| "{}".to_owned()),
        node_results_json: "[]".to_owned(),
        result_json: None,
        error: None,
        created_at: now_seconds(),
        started_at: None,
        finished_at: None,
        actor: actor.to_owned(),
    };
    store.insert_workflow_run(&record).map_err(|error| {
        vec![FieldError {
            field: "store".to_owned(),
            code: "store_error".to_owned(),
            detail: error.to_string(),
        }]
    })?;
    let run_id = record.id.clone();
    let store_clone = store.clone();
    let spawned = std::thread::Builder::new()
        .name(format!("wf-run-{}", &run_id[..10.min(run_id.len())]))
        .spawn(move || {
            if let Err(error) = execute_workflow_run(&store_clone, &run_id) {
                let _ = store_clone.update_workflow_run(
                    &run_id,
                    "failed",
                    "[]",
                    None,
                    Some(&error),
                    Some(now_seconds()),
                );
            }
        });
    if let Err(error) = spawned {
        let _ = store.update_workflow_run(
            &record.id,
            "failed",
            "[]",
            None,
            Some(&format!("failed to spawn workflow runner: {error}")),
            Some(now_seconds()),
        );
        return Err(vec![FieldError {
            field: "worker".to_owned(),
            code: "spawn_failed".to_owned(),
            detail: error.to_string(),
        }]);
    }
    Ok(record)
}

struct ExecContext {
    dataset_id: Option<String>,
    target: Option<String>,
    features: Option<Vec<String>>,
    model_kind: Option<String>,
    model_name: Option<String>,
    split: SplitSpec,
    params: ModelParams,
    last_run_id: Option<String>,
    last_model_name: Option<String>,
    last_model_kind: Option<String>,
    champion_run_id: Option<String>,
}

fn resolve_dataset_defaults(
    store: &Store,
    dataset_id: &str,
) -> Result<(String, Vec<String>, Vec<String>), String> {
    let record = store
        .get_ml_dataset(dataset_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("ML dataset `{dataset_id}` not found"))?;
    let table = ml::table_from_record(&record)
        .map_err(|e| format!("dataset `{dataset_id}` invalid: {e}"))?;
    let target = if table.columns.iter().any(|c| c == "effluent_nh4") {
        "effluent_nh4".to_owned()
    } else if table.columns.iter().any(|c| c == "cod") {
        "cod".to_owned()
    } else {
        table.columns.last().cloned().unwrap_or_default()
    };
    let base: Vec<String> = table
        .columns
        .iter()
        .filter(|c| **c != target && c.as_str() != "time_min" && c.as_str() != "minute")
        .cloned()
        .collect();
    // Avoid target leakage from other effluent outputs when process/influent inputs exist.
    let non_effluent: Vec<String> = base
        .iter()
        .filter(|c| !c.starts_with("effluent_"))
        .cloned()
        .collect();
    let features = if non_effluent.len() >= 2 {
        non_effluent
    } else {
        base
    };
    Ok((target, features, table.columns))
}

pub fn execute_workflow_run(store: &Store, run_id: &str) -> Result<(), String> {
    let run = store
        .get_workflow_run(run_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("workflow run `{run_id}` not found"))?;
    let definition_value: Value =
        serde_json::from_str(&run.definition_json).map_err(|e| e.to_string())?;
    let definition = parse_definition(&definition_value).map_err(|errors| {
        errors
            .into_iter()
            .map(|e| e.detail)
            .collect::<Vec<_>>()
            .join("; ")
    })?;
    let params: WorkflowRunParams = serde_json::from_str(&run.params_json).unwrap_or_default();
    let order = topological_order(&definition.nodes, &definition.edges)?;
    let node_map: HashMap<&str, &NodeDef> = definition
        .nodes
        .iter()
        .map(|n| (n.id.as_str(), n))
        .collect();
    let mut ctx = ExecContext {
        dataset_id: params.dataset_id.clone(),
        target: params.target.clone(),
        features: params.features.clone(),
        model_kind: params.model_kind.clone(),
        model_name: params.model_name.clone(),
        split: params.split.clone().unwrap_or_default(),
        params: params.params.clone().unwrap_or_default(),
        last_run_id: None,
        last_model_name: None,
        last_model_kind: None,
        champion_run_id: None,
    };
    let mut results: Vec<Value> = Vec::new();
    store
        .update_workflow_run(run_id, "running", "[]", None, None, None)
        .map_err(|e| e.to_string())?;
    // Seed started_at directly is not exposed; created_at is enough for UI ordering.
    for node_id in &order {
        let Some(node) = node_map.get(node_id.as_str()).copied() else {
            continue;
        };
        let started = now_seconds();
        let node_params = if node.params.is_object() {
            node.params.clone()
        } else {
            json!({})
        };
        let outcome: Result<Value, String> = (|| match node.kind.as_str() {
            "data.load" => {
                if let Some(id) = param_str(&node_params, "dataset_id") {
                    ctx.dataset_id = Some(id);
                }
                let dataset_id = ctx.dataset_id.clone().ok_or_else(|| {
                    "data.load needs dataset_id in node params or run params".to_owned()
                })?;
                let record = store
                    .get_ml_dataset(&dataset_id)
                    .map_err(|e| e.to_string())?
                    .ok_or_else(|| format!("ML dataset `{dataset_id}` not found"))?;
                let table = ml::table_from_record(&record).map_err(|e| e.to_string())?;
                let (default_target, default_features, columns) =
                    resolve_dataset_defaults(store, &dataset_id)?;
                if ctx.target.is_none() {
                    ctx.target = Some(param_str(&node_params, "target").unwrap_or(default_target));
                }
                if ctx.features.is_none() {
                    ctx.features = Some(default_features);
                }
                Ok(
                    json!({"dataset_id": dataset_id, "name": record.name, "rows": table.rows.len(), "columns": columns, "target": ctx.target, "features": ctx.features}),
                )
            }
            "data.split" => {
                let split = SplitSpec {
                    train: param_f64(&node_params, "train").unwrap_or(ctx.split.train),
                    val: param_f64(&node_params, "val").unwrap_or(ctx.split.val),
                    test: param_f64(&node_params, "test").unwrap_or(ctx.split.test),
                    seed: param_usize(&node_params, "seed")
                        .map(|v| v as u64)
                        .unwrap_or(ctx.split.seed),
                    order: param_str(&node_params, "order")
                        .unwrap_or_else(|| ctx.split.order.clone()),
                };
                ml::validate_split(&split).map_err(|errors| {
                    errors
                        .into_iter()
                        .map(|e| e.detail)
                        .collect::<Vec<_>>()
                        .join("; ")
                })?;
                ctx.split = split.clone();
                let dataset_id = ctx
                    .dataset_id
                    .clone()
                    .ok_or_else(|| "data.split needs a preceding data.load node".to_owned())?;
                let record = store
                    .get_ml_dataset(&dataset_id)
                    .map_err(|e| e.to_string())?
                    .ok_or_else(|| format!("ML dataset `{dataset_id}` not found"))?;
                let table = ml::table_from_record(&record).map_err(|e| e.to_string())?;
                let target_idx = ctx
                    .target
                    .as_ref()
                    .and_then(|t| table.columns.iter().position(|c| c == t));
                let feature_idx: Vec<usize> = ctx
                    .features
                    .as_ref()
                    .map(|fs| {
                        fs.iter()
                            .filter_map(|f| table.columns.iter().position(|c| c == f))
                            .collect()
                    })
                    .unwrap_or_default();
                let mut complete = 0usize;
                if let Some(ti) = target_idx {
                    for row in &table.rows {
                        if row.get(ti).copied().is_some_and(f64::is_finite)
                            && feature_idx
                                .iter()
                                .all(|fi| row.get(*fi).copied().is_some_and(f64::is_finite))
                        {
                            complete += 1;
                        }
                    }
                }
                let split_counts =
                    ml::split_indices(complete, &split).map_err(|e| e.to_string())?;
                Ok(json!({
                    "train_ratio": split.train, "val_ratio": split.val, "test_ratio": split.test,
                    "seed": split.seed, "order": split.order,
                    "n_complete": complete, "n_train": split_counts.train.len(),
                    "n_val": split_counts.val.len(), "n_test": split_counts.test.len(),
                }))
            }
            "model.train" => {
                let dataset_id = ctx
                    .dataset_id
                    .clone()
                    .ok_or_else(|| "model.train needs a preceding data.load node".to_owned())?;
                let (default_target, default_features, _) =
                    resolve_dataset_defaults(store, &dataset_id)?;
                let target = param_str(&node_params, "target")
                    .or(ctx.target.clone())
                    .unwrap_or(default_target);
                let features = node_params
                    .get("features")
                    .and_then(Value::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(|v| v.as_str().map(str::to_owned))
                            .collect::<Vec<_>>()
                    })
                    .or(ctx.features.clone())
                    .unwrap_or(default_features);
                let model_kind = param_str(&node_params, "model_kind")
                    .or(ctx.model_kind.clone())
                    .unwrap_or_else(|| "mlp".to_owned());
                let model_name = param_str(&node_params, "model_name")
                    .or(ctx.model_name.clone())
                    .unwrap_or_else(|| format!("{}-{}", target, model_kind));
                let mut mp = ctx.params.clone();
                if let Some(alpha) = param_f64(&node_params, "alpha") {
                    mp.alpha = Some(alpha);
                }
                if let Some(epochs) = param_usize(&node_params, "epochs") {
                    mp.epochs = Some(epochs);
                }
                if let Some(lr) = param_f64(&node_params, "learning_rate") {
                    mp.learning_rate = Some(lr);
                }
                if let Some(l2) = param_f64(&node_params, "l2") {
                    mp.l2 = Some(l2);
                }
                if let Some(trees) = param_usize(&node_params, "n_trees") {
                    mp.n_trees = Some(trees);
                }
                if let Some(depth) = param_usize(&node_params, "max_depth") {
                    mp.max_depth = Some(depth);
                }
                if let Some(device) = param_str(&node_params, "device") {
                    mp.device = Some(device);
                }
                if let Some(layers) = node_params.get("hidden_layers").and_then(Value::as_array) {
                    let parsed: Vec<usize> = layers
                        .iter()
                        .filter_map(Value::as_u64)
                        .map(|v| v as usize)
                        .collect();
                    if !parsed.is_empty() {
                        mp.hidden_layers = Some(parsed);
                    }
                }
                let request = MlRunRequest {
                    name: format!("{} · {}", run.workflow_name, node.label),
                    dataset_id: dataset_id.clone(),
                    target: target.clone(),
                    features: features.clone(),
                    model_kind: model_kind.clone(),
                    model_name: model_name.clone(),
                    params: mp,
                    split: ctx.split.clone(),
                };
                let trained = ml::train_sync(store, &request, &run.actor)?;
                let metrics: Value = trained
                    .metrics_json
                    .as_deref()
                    .and_then(|s| serde_json::from_str(s).ok())
                    .unwrap_or_else(|| json!({}));
                ctx.target = Some(target.clone());
                ctx.features = Some(features);
                ctx.model_kind = Some(model_kind.clone());
                ctx.model_name = Some(model_name.clone());
                ctx.last_run_id = Some(trained.id.clone());
                ctx.last_model_name = Some(model_name.clone());
                ctx.last_model_kind = Some(model_kind.clone());
                Ok(json!({
                    "run_id": trained.id, "model_name": model_name, "model_kind": model_kind,
                    "status": trained.status,
                    "test_metrics": metrics.get("test").cloned().unwrap_or(Value::Null),
                    "val_metrics": metrics.get("val").cloned().unwrap_or(Value::Null),
                    "device": metrics.get("device").cloned().unwrap_or(Value::Null),
                    "target": target.clone(),
                }))
            }
            "model.evaluate" => {
                let run_id_value = param_str(&node_params, "run_id")
                    .or(ctx.last_run_id.clone())
                    .ok_or_else(|| {
                        "model.evaluate needs a preceding model.train node".to_owned()
                    })?;
                let rec = store
                    .get_ml_run(&run_id_value)
                    .map_err(|e| e.to_string())?
                    .ok_or_else(|| format!("ML run `{run_id_value}` not found"))?;
                if rec.status != "succeeded" {
                    return Err(format!("ML run `{run_id_value}` is {}", rec.status));
                }
                let metrics: Value = rec
                    .metrics_json
                    .as_deref()
                    .and_then(|s| serde_json::from_str(s).ok())
                    .unwrap_or_else(|| json!({}));
                let importance: Value = rec
                    .importance_json
                    .as_deref()
                    .and_then(|s| serde_json::from_str(s).ok())
                    .unwrap_or(Value::Null);
                Ok(json!({
                    "run_id": rec.id, "model_name": rec.model_name, "model_kind": rec.model_kind,
                    "metrics": {"train": metrics.get("train"), "val": metrics.get("val"), "test": metrics.get("test")},
                    "importance_top5": importance.as_array().map(|a| a.iter().take(5).cloned().collect::<Vec<_>>()),
                }))
            }
            "control.gate" => {
                let run_id_value = ctx
                    .last_run_id
                    .clone()
                    .ok_or_else(|| "control.gate needs a preceding model.train node".to_owned())?;
                let rec = store
                    .get_ml_run(&run_id_value)
                    .map_err(|e| e.to_string())?
                    .ok_or_else(|| format!("ML run `{run_id_value}` not found"))?;
                let metrics: Value = rec
                    .metrics_json
                    .as_deref()
                    .and_then(|s| serde_json::from_str(s).ok())
                    .unwrap_or_else(|| json!({}));
                let test = &metrics["test"];
                let rmse = test["rmse"].as_f64();
                let r2 = test["r2"].as_f64();
                let max_rmse = param_f64(&node_params, "max_rmse");
                let min_r2 = param_f64(&node_params, "min_r2");
                let mut checks = Vec::new();
                if let Some(limit) = max_rmse {
                    let passed = rmse.is_some_and(|v| v <= limit);
                    checks.push(json!({"metric": "rmse", "value": rmse, "op": "<=", "threshold": limit, "passed": passed}));
                }
                if let Some(limit) = min_r2 {
                    let passed = r2.is_some_and(|v| v >= limit);
                    checks.push(json!({"metric": "r2", "value": r2, "op": ">=", "threshold": limit, "passed": passed}));
                }
                if checks.is_empty() {
                    checks.push(json!({"metric": "always", "passed": true, "note": "no threshold configured"}));
                }
                let passed = checks
                    .iter()
                    .all(|c| c["passed"].as_bool().unwrap_or(false));
                let report = json!({"passed": passed, "checks": checks, "run_id": run_id_value});
                if !passed {
                    return Err(format!("gate failed: {}", report));
                }
                Ok(report)
            }
            "model.register" => {
                let run_id_value = param_str(&node_params, "run_id")
                    .or(ctx.last_run_id.clone())
                    .ok_or_else(|| {
                        "model.register needs a preceding model.train node".to_owned()
                    })?;
                let promoted = store
                    .promote_ml_run(&run_id_value)
                    .map_err(|e| e.to_string())?
                    .ok_or_else(|| format!("ML run `{run_id_value}` not found"))?;
                ctx.champion_run_id = Some(promoted.id.clone());
                Ok(
                    json!({"run_id": promoted.id, "model_name": promoted.model_name, "stage": promoted.stage, "model_kind": promoted.model_kind}),
                )
            }
            "audit.log" => {
                let message = param_str(&node_params, "message").unwrap_or_else(|| {
                    format!(
                        "workflow `{}` run `{}` checkpoint",
                        run.workflow_name, run.id
                    )
                });
                store
                    .append_audit(
                        "workflow.audit",
                        &run.actor,
                        &run.workflow_id,
                        None,
                        None,
                        &message,
                    )
                    .map_err(|e| e.to_string())?;
                Ok(json!({"message": message}))
            }
            other => Err(format!("unsupported node type `{other}`")),
        })();
        let finished = now_seconds();
        match outcome {
            Ok(output) => {
                results.push(json!({"node_id": node.id, "type": node.kind, "label": node.label, "status": "succeeded", "started_at": started, "finished_at": finished, "output": output, "error": null}));
            }
            Err(error) => {
                results.push(json!({"node_id": node.id, "type": node.kind, "label": node.label, "status": "failed", "started_at": started, "finished_at": finished, "output": null, "error": error}));
                let results_json =
                    serde_json::to_string(&results).unwrap_or_else(|_| "[]".to_owned());
                let error_summary =
                    format!("node `{}` ({}) failed: {}", node.label, node.kind, error);
                store
                    .update_workflow_run(
                        run_id,
                        "failed",
                        &results_json,
                        None,
                        Some(&error_summary),
                        Some(finished),
                    )
                    .map_err(|e| e.to_string())?;
                let _ = store.append_audit(
                    "workflow.run.failed",
                    &run.actor,
                    run_id,
                    None,
                    None,
                    &error_summary,
                );
                return Ok(());
            }
        }
        let partial = serde_json::to_string(&results).unwrap_or_else(|_| "[]".to_owned());
        store
            .update_workflow_run(run_id, "running", &partial, None, None, None)
            .map_err(|e| e.to_string())?;
    }
    let result = json!({
        "dataset_id": ctx.dataset_id,
        "target": ctx.target,
        "features": ctx.features,
        "model_kind": ctx.last_model_kind,
        "model_name": ctx.last_model_name,
        "last_run_id": ctx.last_run_id,
        "champion_run_id": ctx.champion_run_id,
        "champion_model_name": ctx.last_model_name,
        "nodes_total": results.len(),
        "nodes_succeeded": results.len(),
    });
    let results_json = serde_json::to_string(&results).unwrap_or_else(|_| "[]".to_owned());
    store
        .update_workflow_run(
            run_id,
            "succeeded",
            &results_json,
            Some(&result.to_string()),
            None,
            Some(now_seconds()),
        )
        .map_err(|e| e.to_string())?;
    let _ = store.append_audit(
        "workflow.run.succeeded",
        &run.actor,
        run_id,
        None,
        None,
        &format!(
            "workflow={} nodes={} last_run={}",
            run.workflow_name,
            results.len(),
            ctx.last_run_id.unwrap_or_default()
        ),
    );
    Ok(())
}

fn now_seconds() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn template_node(id: &str, kind: &str, x: f64, y: f64, params: Value) -> Value {
    let short = match kind {
        "data.load" => "数据加载",
        "data.split" => "划分训练/测试",
        "model.train" => "模型训练",
        "model.evaluate" => "测试集评估",
        "control.gate" => "指标门禁",
        "model.register" => "模型注册",
        "audit.log" => "审计记录",
        _ => node_label(kind),
    };
    json!({"id": id, "type": kind, "label": short, "x": x, "y": y, "params": params})
}

fn template_edge(from: &str, to: &str) -> Value {
    json!({"from": from, "to": to})
}

/// Built-in workflow templates returned to the visual editor. Coordinates are
/// chosen to fit the ~700x540 canvas at a readable zoom.
pub fn workflow_templates() -> Value {
    let load = template_node("load", "data.load", 50.0, 40.0, json!({}));
    let split = template_node(
        "split",
        "data.split",
        50.0,
        120.0,
        json!({"train": 0.7, "val": 0.15, "test": 0.15, "seed": 42, "order": "chronological"}),
    );
    let train_mlp = template_node(
        "train",
        "model.train",
        50.0,
        200.0,
        json!({"model_kind": "mlp", "epochs": 160, "learning_rate": 0.01, "l2": 0.0001, "hidden_layers": [24, 12]}),
    );
    let evaluate = template_node("evaluate", "model.evaluate", 50.0, 280.0, json!({}));
    let register = template_node("register", "model.register", 275.0, 280.0, json!({}));
    let gate = template_node(
        "gate",
        "control.gate",
        275.0,
        200.0,
        json!({"max_rmse": 3.0}),
    );
    let audit = template_node(
        "audit",
        "audit.log",
        275.0,
        355.0,
        json!({"message": "workflow gate passed"}),
    );
    let mut ridge_edges = vec![
        template_edge("load", "split"),
        template_edge("split", "train"),
        template_edge("train", "evaluate"),
        template_edge("train", "register"),
    ];
    let mut mlp_edges = vec![
        template_edge("load", "split"),
        template_edge("split", "train"),
        template_edge("train", "evaluate"),
        template_edge("evaluate", "register"),
    ];
    let mut ridge_nodes = vec![
        load.clone(),
        split.clone(),
        template_node(
            "train",
            "model.train",
            275.0,
            120.0,
            json!({"model_kind": "ridge", "alpha": 1.0}),
        ),
        template_node("evaluate", "model.evaluate", 275.0, 200.0, json!({})),
        template_node("register", "model.register", 275.0, 300.0, json!({})),
    ];
    let mut mlp_nodes = vec![
        load.clone(),
        split.clone(),
        train_mlp.clone(),
        evaluate.clone(),
        register.clone(),
    ];
    let mut gated_nodes = vec![
        load.clone(),
        split.clone(),
        train_mlp.clone(),
        evaluate.clone(),
        gate.clone(),
        register.clone(),
        audit.clone(),
    ];
    // Arrange the 7-node gated template in two tidy columns.
    if let Some(n) = gated_nodes[4].as_object_mut() {
        n.insert("x".to_owned(), json!(275.0));
        n.insert("y".to_owned(), json!(200.0));
    }
    if let Some(n) = gated_nodes[5].as_object_mut() {
        n.insert("x".to_owned(), json!(275.0));
        n.insert("y".to_owned(), json!(280.0));
    }
    if let Some(n) = gated_nodes[6].as_object_mut() {
        n.insert("x".to_owned(), json!(275.0));
        n.insert("y".to_owned(), json!(355.0));
    }
    let gated_edges = vec![
        template_edge("load", "split"),
        template_edge("split", "train"),
        template_edge("train", "evaluate"),
        template_edge("evaluate", "gate"),
        template_edge("gate", "register"),
        template_edge("register", "audit"),
    ];
    let forest_edges = vec![
        template_edge("load", "split"),
        template_edge("split", "train"),
        template_edge("train", "evaluate"),
        template_edge("train", "register"),
    ];
    let _ = (
        &mut ridge_edges,
        &mut ridge_nodes,
        &mut mlp_edges,
        &mut mlp_nodes,
        &mut gated_nodes,
    );
    json!({
        "node_types": NODE_LABELS,
        "templates": [
            {
                "id": "mlp_gated",
                "name": "MLP 训练 + 指标门禁 + 发布",
                "description": "加载数据集 → 划分训练/验证/测试 → MLP 神经网络训练 → 测试集评估 → 指标门禁 → 模型注册 → 审计",
                "definition": {"nodes": gated_nodes, "edges": gated_edges}
            },
            {
                "id": "ridge_baseline",
                "name": "Ridge 基线快速训练",
                "description": "加载数据集 → 划分 → Ridge 线性基线训练 → 评估 → 注册",
                "definition": {"nodes": ridge_nodes, "edges": ridge_edges}
            },
            {
                "id": "forest_compare",
                "name": "随机森林对照训练",
                "description": "加载数据集 → 划分 → 随机森林训练（32 棵树）→ 评估 → 注册",
                "definition": {"nodes": vec![load.clone(), split.clone(), template_node("train", "model.train", 275.0, 120.0, json!({"model_kind": "random_forest", "n_trees": 32, "max_depth": 8, "min_samples_leaf": 2})), template_node("evaluate", "model.evaluate", 275.0, 200.0, json!({})), template_node("register", "model.register", 275.0, 300.0, json!({}))], "edges": forest_edges}
            }
        ]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_valid_templates_and_rejects_cycles_and_unknown_types() {
        let templates = workflow_templates();
        for t in templates["templates"].as_array().unwrap() {
            let def = parse_definition(&t["definition"])
                .unwrap_or_else(|e| panic!("template invalid: {e:?}"));
            assert!(!def.nodes.is_empty());
            assert!(topological_order(&def.nodes, &def.edges).is_ok());
        }
        let cyclic = json!({
            "nodes": [
                {"id":"a","type":"data.load","x":0,"y":0,"params":{}},
                {"id":"b","type":"model.train","x":1,"y":0,"params":{}}
            ],
            "edges": [{"from":"a","to":"b"},{"from":"b","to":"a"}]
        });
        assert!(parse_definition(&cyclic).is_err());
        let unknown = json!({
            "nodes": [{"id":"a","type":"data.load","x":0,"y":0,"params":{}}, {"id":"b","type":"bogus","x":1,"y":0,"params":{}}],
            "edges": [{"from":"a","to":"b"}]
        });
        assert!(parse_definition(&unknown).is_err());
    }

    #[test]
    fn workflow_executes_synthetic_pipeline_end_to_end() {
        let store = Store::in_memory(4).unwrap();
        let table = ml::synthetic_plant_table(150, 7).unwrap();
        let ds = ml::make_ml_dataset_record(
            "wf-synth",
            ml::SOURCE_SYNTHETIC,
            &table,
            "wf test".to_owned(),
        );
        store.insert_ml_dataset(&ds).unwrap();
        let templates = workflow_templates();
        let mut def = templates["templates"][0]["definition"].clone();
        // Use lightweight MLP so the test is fast.
        if let Some(nodes) = def["nodes"].as_array_mut() {
            for n in nodes {
                if n["type"] == "model.train" {
                    n["params"]["epochs"] = json!(30);
                    n["params"]["hidden_layers"] = json!([8, 4]);
                }
                if n["type"] == "control.gate" {
                    n["params"]["max_rmse"] = json!(1000.0);
                }
            }
        }
        let req = WorkflowRequest {
            name: "test wf".to_owned(),
            description: String::new(),
            definition: def,
        };
        let wf = create_workflow_record(&store, &req, "test").unwrap();
        let run = start_workflow_run(
            &store,
            &wf,
            &WorkflowRunParams {
                dataset_id: Some(ds.id.clone()),
                ..Default::default()
            },
            "test",
        )
        .unwrap();
        let mut current = run.clone();
        for _ in 0..100 {
            current = store.get_workflow_run(&run.id).unwrap().unwrap();
            if current.status == "succeeded" || current.status == "failed" {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert_eq!(
            current.status, "succeeded",
            "workflow run: {:?} {}",
            current.error, current.node_results_json
        );
        let result: Value = serde_json::from_str(current.result_json.as_deref().unwrap()).unwrap();
        assert!(result["last_run_id"]
            .as_str()
            .unwrap()
            .starts_with("mlrun-"));
        let run_rec = store
            .get_ml_run(result["last_run_id"].as_str().unwrap())
            .unwrap()
            .unwrap();
        assert_eq!(run_rec.stage, "champion");
    }
}

/// B5-D5: export a validated workflow definition as canonical pretty JSON.
pub fn export_workflow_definition(def: &WorkflowDefinition) -> Result<String, String> {
    let raw = serde_json::to_value(def).map_err(|e| e.to_string())?;
    let parsed = parse_definition(&raw).map_err(|errs| {
        errs.iter()
            .map(|e| format!("{}: {}", e.field, e.detail))
            .collect::<Vec<_>>()
            .join("; ")
    })?;
    topological_order(&parsed.nodes, &parsed.edges)?;
    serde_json::to_string_pretty(&parsed).map_err(|e| e.to_string())
}

/// B5-D5: import a workflow definition from JSON text (template round-trip).
pub fn import_workflow_definition(raw: &str) -> Result<WorkflowDefinition, Vec<FieldError>> {
    let value: Value = serde_json::from_str(raw).map_err(|e| {
        vec![FieldError {
            field: "definition".to_owned(),
            code: "invalid_json".to_owned(),
            detail: e.to_string(),
        }]
    })?;
    let def = parse_definition(&value)?;
    topological_order(&def.nodes, &def.edges).map_err(|e| {
        vec![FieldError {
            field: "definition.edges".to_owned(),
            code: "cycle".to_owned(),
            detail: e,
        }]
    })?;
    Ok(def)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WorkflowDiff {
    pub added_nodes: Vec<String>,
    pub removed_nodes: Vec<String>,
    pub changed_nodes: Vec<String>,
    pub added_edges: Vec<String>,
    pub removed_edges: Vec<String>,
}

/// B5-D5: structural diff between two workflow versions.
pub fn diff_workflow_definitions(
    old: &WorkflowDefinition,
    new: &WorkflowDefinition,
) -> WorkflowDiff {
    use std::collections::BTreeMap;
    let old_nodes: BTreeMap<&str, &NodeDef> =
        old.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
    let new_nodes: BTreeMap<&str, &NodeDef> =
        new.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
    let mut added_nodes = Vec::new();
    let mut removed_nodes = Vec::new();
    let mut changed_nodes = Vec::new();
    for (id, node) in &new_nodes {
        match old_nodes.get(id) {
            None => added_nodes.push((*id).to_owned()),
            Some(prev) => {
                let same = prev.kind == node.kind
                    && prev.label == node.label
                    && (prev.x - node.x).abs() < 1e-9
                    && (prev.y - node.y).abs() < 1e-9
                    && prev.params == node.params;
                if !same {
                    changed_nodes.push((*id).to_owned());
                }
            }
        }
    }
    for id in old_nodes.keys() {
        if !new_nodes.contains_key(id) {
            removed_nodes.push((*id).to_owned());
        }
    }
    let edge_key = |e: &EdgeDef| format!("{}->{}", e.from, e.to);
    let old_edges: std::collections::BTreeSet<String> = old.edges.iter().map(edge_key).collect();
    let new_edges: std::collections::BTreeSet<String> = new.edges.iter().map(edge_key).collect();
    WorkflowDiff {
        added_nodes,
        removed_nodes,
        changed_nodes,
        added_edges: new_edges.difference(&old_edges).cloned().collect(),
        removed_edges: old_edges.difference(&new_edges).cloned().collect(),
    }
}

#[cfg(test)]
mod definition_roundtrip_tests {
    use super::*;

    fn sample() -> WorkflowDefinition {
        WorkflowDefinition {
            nodes: vec![
                NodeDef {
                    id: "load".to_owned(),
                    kind: "data.load".to_owned(),
                    label: "加载".to_owned(),
                    x: 1.0,
                    y: 2.0,
                    params: json!({"days": 30}),
                },
                NodeDef {
                    id: "audit".to_owned(),
                    kind: "audit.log".to_owned(),
                    label: "审计".to_owned(),
                    x: 3.0,
                    y: 4.0,
                    params: json!({}),
                },
            ],
            edges: vec![EdgeDef {
                from: "load".to_owned(),
                to: "audit".to_owned(),
            }],
        }
    }

    #[test]
    fn export_import_roundtrip_and_diff() {
        let def = sample();
        let text = export_workflow_definition(&def).expect("export");
        let back = import_workflow_definition(&text).expect("import");
        assert_eq!(back.nodes.len(), 2);
        assert_eq!(back.edges.len(), 1);
        assert_eq!(back.nodes[0].params, json!({"days": 30}));

        let mut next = sample();
        next.nodes[0].params = json!({"days": 60});
        next.nodes.push(NodeDef {
            id: "train".to_owned(),
            kind: "model.train".to_owned(),
            label: "训练".to_owned(),
            x: 5.0,
            y: 6.0,
            params: json!({}),
        });
        let diff = diff_workflow_definitions(&def, &next);
        assert_eq!(diff.changed_nodes, vec!["load".to_owned()]);
        assert_eq!(diff.added_nodes, vec!["train".to_owned()]);
        assert!(diff.removed_nodes.is_empty());

        let cycle = r#"{"nodes":[{"id":"a","type":"data.load","x":0,"y":0,"params":{}},{"id":"b","type":"audit.log","x":1,"y":0,"params":{}}],"edges":[{"from":"a","to":"b"},{"from":"b","to":"a"}]}"#;
        assert!(import_workflow_definition(cycle).is_err());
        assert!(import_workflow_definition("not json").is_err());
    }
}

/// B5-D1: bounded exponential retry policy for workflow nodes.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RetryPolicy {
    pub max_attempts: usize,
    pub base_delay_ms: u64,
    pub max_delay_ms: u64,
    pub multiplier: f64,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self {
            max_attempts: 3,
            base_delay_ms: 250,
            max_delay_ms: 10_000,
            multiplier: 2.0,
        }
    }
}

/// Delay before retry number `attempt` (1-based) with deterministic cap.
pub fn retry_delay_ms(policy: &RetryPolicy, attempt: usize) -> Result<u64, String> {
    if policy.max_attempts == 0
        || policy.max_attempts > 20
        || !policy.multiplier.is_finite()
        || policy.multiplier < 1.0
        || policy.base_delay_ms > policy.max_delay_ms
    {
        return Err("invalid retry policy".to_owned());
    }
    if attempt == 0 {
        return Err("retry attempt is 1-based".to_owned());
    }
    let scaled = policy.base_delay_ms as f64 * policy.multiplier.powi((attempt - 1) as i32);
    Ok((scaled.min(policy.max_delay_ms as f64)) as u64)
}

#[derive(Debug, Clone, PartialEq)]
pub struct RetryOutcome<T> {
    pub value: T,
    pub attempts: usize,
    pub errors: Vec<String>,
}

/// B5-D1: run an idempotent node closure with bounded retries. `should_retry`
/// decides whether an error is transient; permanent errors stop immediately.
pub fn run_with_retries<T, F, R>(
    policy: &RetryPolicy,
    mut op: F,
    mut should_retry: R,
) -> Result<RetryOutcome<T>, String>
where
    F: FnMut(usize) -> Result<T, String>,
    R: FnMut(&str) -> bool,
{
    retry_delay_ms(policy, 1)?;
    let mut errors = Vec::new();
    for attempt in 1..=policy.max_attempts {
        match op(attempt) {
            Ok(value) => {
                return Ok(RetryOutcome {
                    value,
                    attempts: attempt,
                    errors,
                })
            }
            Err(err) => {
                let retry = attempt < policy.max_attempts && should_retry(&err);
                errors.push(err);
                if !retry {
                    return Err(errors.join(" | "));
                }
            }
        }
    }
    Err(errors.join(" | "))
}

/// B5-D3: non-overlapping interval windows for backfill; deterministic keys
/// (`start-step`) make re-running the same range idempotent.
pub fn backfill_windows(
    start_step: u64,
    end_step: u64,
    interval_steps: u64,
) -> Result<Vec<(u64, u64, String)>, String> {
    if interval_steps == 0 || start_step >= end_step {
        return Err("backfill requires interval > 0 and start < end".to_owned());
    }
    let mut windows = Vec::new();
    let mut cur = start_step;
    while cur < end_step {
        let next = cur.saturating_add(interval_steps).min(end_step);
        windows.push((cur, next, format!("{cur}-{next}")));
        cur = next;
    }
    Ok(windows)
}

#[cfg(test)]
mod policy_tests {
    use super::*;

    #[test]
    fn retry_policy_stops_on_permanent_error_and_retries_transient() {
        let policy = RetryPolicy {
            max_attempts: 4,
            base_delay_ms: 100,
            max_delay_ms: 250,
            multiplier: 2.0,
        };
        assert_eq!(retry_delay_ms(&policy, 1).unwrap(), 100);
        assert_eq!(retry_delay_ms(&policy, 2).unwrap(), 200);
        assert_eq!(retry_delay_ms(&policy, 3).unwrap(), 250);
        assert!(retry_delay_ms(&policy, 0).is_err());

        let mut calls = 0;
        let out = run_with_retries(
            &policy,
            |attempt| {
                calls += 1;
                if attempt < 3 {
                    Err("timeout".to_owned())
                } else {
                    Ok(42)
                }
            },
            |e| e == "timeout",
        )
        .expect("retry");
        assert_eq!(out.value, 42);
        assert_eq!(out.attempts, 3);
        assert_eq!(calls, 3);
        assert_eq!(out.errors.len(), 2);

        let mut permanent_calls = 0;
        let err = run_with_retries(
            &policy,
            |_| -> Result<(), String> {
                permanent_calls += 1;
                Err("bad config".to_owned())
            },
            |e| e != "bad config",
        )
        .expect_err("permanent");
        assert!(err.contains("bad config"));
        assert_eq!(permanent_calls, 1);
    }

    #[test]
    fn backfill_windows_cover_range_without_overlap() {
        let windows = backfill_windows(0, 100, 30).expect("backfill");
        assert_eq!(windows.len(), 4);
        assert_eq!(windows[0], (0, 30, "0-30".to_owned()));
        assert_eq!(windows[3], (90, 100, "90-100".to_owned()));
        for pair in windows.windows(2) {
            assert_eq!(pair[0].1, pair[1].0);
        }
        let again = backfill_windows(0, 100, 30).expect("backfill");
        assert_eq!(windows, again);
        assert!(backfill_windows(5, 5, 10).is_err());
        assert!(backfill_windows(0, 10, 0).is_err());
    }
}

/// B5-D2: static port types for each node kind. A node accepts only the
/// listed input payloads and emits its output payload(s). `audit.log` is
/// polymorphic and accepts any single payload.
pub fn node_ports(kind: &str) -> Option<(&'static [&'static str], &'static [&'static str])> {
    match kind {
        "data.load" => Some((&[], &["dataset"])),
        "data.split" => Some((&["dataset"], &["split"])),
        "model.train" => Some((&["split"], &["model"])),
        "model.evaluate" => Some((&["model"], &["metrics"])),
        "control.gate" => Some((&["metrics"], &["metrics"])),
        "model.register" => Some((&["model", "metrics"], &["registered_model"])),
        "audit.log" => Some((
            &["dataset", "split", "model", "metrics", "registered_model"],
            &["audit"],
        )),
        _ => None,
    }
}

/// B5-D2: validate that every edge connects an output payload type to a
/// compatible input payload type and that each non-source node's required
/// inputs are present. Returns human-readable violations (empty = valid).
pub fn validate_typed_ports(nodes: &[NodeDef], edges: &[EdgeDef]) -> Vec<String> {
    use std::collections::HashMap;
    let kinds: HashMap<&str, &str> = nodes
        .iter()
        .map(|n| (n.id.as_str(), n.kind.as_str()))
        .collect();
    let mut violations = Vec::new();
    for n in nodes {
        if node_ports(&n.kind).is_none() {
            violations.push(format!("node {}: unknown node type {}", n.id, n.kind));
        }
    }
    for e in edges {
        let Some(&from_kind) = kinds.get(e.from.as_str()) else {
            violations.push(format!(
                "edge {}->{}: references a missing node",
                e.from, e.to
            ));
            continue;
        };
        let Some(&to_kind) = kinds.get(e.to.as_str()) else {
            violations.push(format!(
                "edge {}->{}: references a missing node",
                e.from, e.to
            ));
            continue;
        };
        let Some((_, outs)) = node_ports(from_kind) else {
            continue;
        };
        let Some((ins, _)) = node_ports(to_kind) else {
            continue;
        };
        let compatible = outs.iter().any(|out| ins.contains(out));
        if !compatible {
            violations.push(format!(
                "edge {}->{}: {} output {:?} incompatible with {} input {:?}",
                e.from, e.to, from_kind, outs, to_kind, ins
            ));
        }
    }
    for n in nodes {
        let Some((required, _)) = node_ports(&n.kind) else {
            continue;
        };
        if required.is_empty() {
            continue;
        }
        let mut available: Vec<&str> = Vec::new();
        for e in edges.iter().filter(|e| e.to == n.id) {
            if let Some(kind) = kinds.get(e.from.as_str()) {
                if let Some((_, outs)) = node_ports(kind) {
                    available.extend(outs.iter().copied());
                }
            }
        }
        if !required.iter().any(|req| available.contains(req)) {
            violations.push(format!(
                "node {}: missing compatible input (needs one of {:?})",
                n.id, required
            ));
        }
    }
    violations
}

#[cfg(test)]
mod typed_port_tests {
    use super::*;

    fn node(id: &str, kind: &str) -> NodeDef {
        NodeDef {
            id: id.to_owned(),
            kind: kind.to_owned(),
            label: String::new(),
            x: 0.0,
            y: 0.0,
            params: json!({}),
        }
    }
    fn edge(from: &str, to: &str) -> EdgeDef {
        EdgeDef {
            from: from.to_owned(),
            to: to.to_owned(),
        }
    }

    #[test]
    fn typed_ports_accept_valid_chain_and_reject_mismatch() {
        let nodes = vec![
            node("load", "data.load"),
            node("split", "data.split"),
            node("train", "model.train"),
            node("eval", "model.evaluate"),
            node("register", "model.register"),
            node("audit", "audit.log"),
        ];
        let edges = vec![
            edge("load", "split"),
            edge("split", "train"),
            edge("train", "eval"),
            edge("eval", "register"),
            edge("train", "register"),
            edge("register", "audit"),
        ];
        assert_eq!(validate_typed_ports(&nodes, &edges), Vec::<String>::new());

        // data.load emits dataset; model.train only accepts split -> reject.
        let bad = vec![edge("load", "train")];
        let violations = validate_typed_ports(&nodes[..3].to_vec(), &bad);
        assert!(violations.iter().any(|v| v.contains("incompatible")));
        assert!(violations
            .iter()
            .any(|v| v.contains("missing compatible input")));

        // Missing edge target and unknown node kind are reported.
        let v2 = validate_typed_ports(&[node("x", "bogus")], &[edge("x", "ghost")]);
        assert_eq!(v2.len(), 2);
        assert!(v2.iter().any(|e| e.contains("unknown node type")));
        assert!(v2.iter().any(|e| e.contains("missing node")));
    }
}

/// B5-D1: deterministic step-result cache keyed by workflow/node/attempt digest;
/// re-running a node with the same cache key returns the cached output.
#[derive(Debug, Clone, Default)]
pub struct StepCache {
    entries: std::collections::BTreeMap<String, Value>,
}

impl StepCache {
    pub fn key(workflow_id: &str, node_id: &str, definition_hash: &str) -> String {
        format!("{workflow_id}:{node_id}:{definition_hash}")
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        self.entries.get(key)
    }

    pub fn insert(&mut self, key: impl Into<String>, value: Value) {
        self.entries.insert(key.into(), value);
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// B5-D1: plan a resumed run — already-completed node ids are skipped and the
/// remaining nodes are returned in the original topological order. Completed
/// ids not present in the definition are ignored.
pub fn resume_remaining(
    order: &[String],
    completed: &std::collections::BTreeSet<String>,
) -> Vec<String> {
    order
        .iter()
        .filter(|id| !completed.contains(*id))
        .cloned()
        .collect()
}

#[cfg(test)]
mod cache_resume_tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn step_cache_reuses_result_and_resume_skips_completed() {
        let mut cache = StepCache::default();
        let key = StepCache::key("wf1", "train", "abc123");
        assert!(cache.get(&key).is_none());
        cache.insert(key.clone(), json!({"model_id": "m-1"}));
        assert_eq!(
            cache.get(&key).expect("cached"),
            &json!({"model_id": "m-1"})
        );
        assert_eq!(cache.len(), 1);
        assert_ne!(key, StepCache::key("wf1", "train", "def456"));

        let order: Vec<String> = ["load", "split", "train", "eval", "register"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let mut completed = BTreeSet::new();
        completed.insert("load".to_string());
        completed.insert("split".to_string());
        completed.insert("ghost".to_string());
        assert_eq!(
            resume_remaining(&order, &completed),
            vec![
                "train".to_string(),
                "eval".to_string(),
                "register".to_string()
            ]
        );
        let all: BTreeSet<String> = order.iter().cloned().collect();
        assert!(resume_remaining(&order, &all).is_empty());
    }
}
