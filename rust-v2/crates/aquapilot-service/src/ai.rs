//! Experiment explanation and AI planning provider.
//!
//! Three modes, chosen from environment variables:
//! - no model endpoint -> deterministic local evidence rules (`local-evidence`);
//! - `AQUAPILOT_LOCAL_MODEL_URL` (preferred) or a loopback/private
//!   `AQUAPILOT_AI_BASE_URL` -> first-class local OpenAI-compatible model
//!   (`local-openai-compatible`, API key optional, model auto-discoverable from
//!   `/v1/models`; works with Ollama, LM Studio, llama.cpp server, vLLM, SGLang,
//!   Xinference);
//! - public `AQUAPILOT_AI_BASE_URL` -> remote OpenAI-compatible model
//!   (`remote-openai-compatible`).
//!
//! Model errors/timeouts always fall back to the local deterministic answer
//! with an explicit `degraded` flag; they are never silent. The LLM only
//! selects among pre-verified candidates / explains evidence and never changes
//! targets, boundaries or controller outputs.

use std::net::{Ipv4Addr, Ipv6Addr};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{json, Value};
use url::{Host, Url};

use crate::analysis::{analyze, Alarm, DataQuality};
use crate::error::ApiError;
use crate::store::Store;

#[derive(Clone)]
struct RemoteConfig {
    base_url: String,
    api_key: Option<String>,
    timeout: Duration,
}

#[derive(Clone)]
pub struct AiProvider {
    pub id: String,
    pub model: String,
    remote: Option<RemoteConfig>,
    local: bool,
    endpoint_source: String,
    discovered_model: Arc<Mutex<Option<String>>>,
    store: Store,
}

fn env_nonempty(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

fn local_ipv4(ip: Ipv4Addr) -> bool {
    ip.is_loopback() || ip.is_private() || ip.is_unspecified() || ip.is_link_local()
}

fn local_ipv6(ip: Ipv6Addr) -> bool {
    if ip.is_loopback() || ip.is_unspecified() {
        return true;
    }
    if let Some(mapped) = ip.to_ipv4_mapped() {
        return local_ipv4(mapped);
    }
    let first = ip.segments()[0];
    (first & 0xfe00) == 0xfc00 || (first & 0xffc0) == 0xfe80
}

/// True for loopback / link-local / RFC1918 / container-host names. A local
/// model server on the same machine or LAN is reached without a cloud key.
/// Parsing goes through the WHATWG `url` crate so lookalikes such as
/// `127.0.0.1.evil.example` or userinfo tricks cannot be classified as local.
fn is_local_endpoint(base_url: &str) -> bool {
    let Ok(parsed) = Url::parse(base_url.trim()) else {
        return false;
    };
    match parsed.host() {
        Some(Host::Ipv4(ip)) => local_ipv4(ip),
        Some(Host::Ipv6(ip)) => local_ipv6(ip),
        Some(Host::Domain(domain)) => {
            let domain = domain.trim_end_matches('.').to_ascii_lowercase();
            matches!(domain.as_str(), "localhost" | "host.docker.internal")
                || domain.ends_with(".localhost")
                || domain.ends_with(".local")
        }
        None => false,
    }
}

/// Strip credentials/query/fragment before exposing an endpoint in status or API responses.
fn public_endpoint(base_url: &str) -> String {
    match Url::parse(base_url.trim()) {
        Ok(mut parsed) => {
            let _ = parsed.set_username("");
            let _ = parsed.set_password(None);
            parsed.set_query(None);
            parsed.set_fragment(None);
            let mut text = parsed.to_string();
            if parsed.path() == "/" && text.ends_with('/') {
                text.pop();
            }
            text
        }
        Err(_) => base_url
            .trim()
            .split(['?', '#'])
            .next()
            .unwrap_or(base_url)
            .to_owned(),
    }
}

/// Local runtimes usually expose OpenAI under `/v1`; accept a bare
/// `http://127.0.0.1:11434` (Ollama) or `http://127.0.0.1:1234` (LM Studio)
/// and normalize it to `.../v1` so users do not have to remember the suffix.
fn normalize_base_url(raw: &str, local: bool) -> String {
    let trimmed = raw.trim().trim_end_matches('/');
    if !local {
        return trimmed.to_owned();
    }
    if let Ok(mut parsed) = Url::parse(trimmed) {
        if parsed.path().is_empty() || parsed.path() == "/" {
            parsed.set_path("/v1");
            return parsed.to_string().trim_end_matches('/').to_owned();
        }
    }
    trimmed.to_owned()
}

fn max_tokens() -> u32 {
    env_nonempty("AQUAPILOT_AI_MAX_TOKENS")
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(512)
        .clamp(32, 4096)
}

/// True for model ids that are clearly not chat models (embedding, rerank,
/// speech, image generation). Auto-discovery should not select these when a
/// chat model is also listed by `/models`.
fn is_probably_non_chat_model(id: &str) -> bool {
    let lower = id.to_ascii_lowercase();
    const NON_CHAT_MARKERS: &[&str] = &[
        "embed",
        "embedding",
        "bge-",
        "nomic-embed",
        "text-embedding",
        "rerank",
        "whisper",
        "tts",
        "dall-e",
        "stable-diffusion",
        "flux",
    ];
    NON_CHAT_MARKERS.iter().any(|marker| lower.contains(marker))
}

/// Choose the model used when `AQUAPILOT_LOCAL_MODEL_NAME` is `auto`.
/// Prefer well-known chat/instruct families and skip obvious non-chat models;
/// fall back to the first listed model if every entry looks non-chat.
fn choose_auto_model(models: &[String]) -> Option<String> {
    if models.is_empty() {
        return None;
    }
    let chat_models: Vec<&String> = models
        .iter()
        .filter(|model| !is_probably_non_chat_model(model))
        .collect();
    let pool: Vec<&String> = if chat_models.is_empty() {
        models.iter().collect()
    } else {
        chat_models
    };
    const PREFERRED_FAMILIES: &[&str] = &[
        "qwen", "llama", "mistral", "deepseek", "gemma", "phi", "chat", "instruct",
    ];
    for family in PREFERRED_FAMILIES {
        if let Some(model) = pool
            .iter()
            .find(|model| model.to_ascii_lowercase().contains(family))
        {
            return Some((*model).clone());
        }
    }
    pool.first().map(|model| (*model).clone())
}

impl AiProvider {
    pub fn new(store: Store) -> Self {
        let local_url = env_nonempty("AQUAPILOT_LOCAL_MODEL_URL");
        let ai_url = env_nonempty("AQUAPILOT_AI_BASE_URL");
        let (raw_url, endpoint_source, explicit_local) = if let Some(url) = local_url {
            (Some(url), "AQUAPILOT_LOCAL_MODEL_URL", true)
        } else if let Some(url) = ai_url {
            let local = is_local_endpoint(&url);
            (Some(url), "AQUAPILOT_AI_BASE_URL", local)
        } else {
            (None, "", false)
        };
        let local = raw_url.is_some()
            && (explicit_local || raw_url.as_deref().map(is_local_endpoint).unwrap_or(false));
        let base_url = raw_url.map(|url| normalize_base_url(&url, local));
        let timeout_raw = if local {
            env_nonempty("AQUAPILOT_LOCAL_MODEL_TIMEOUT_SECONDS")
                .or_else(|| env_nonempty("AQUAPILOT_AI_TIMEOUT_SECONDS"))
        } else {
            env_nonempty("AQUAPILOT_AI_TIMEOUT_SECONDS")
        };
        let timeout_secs = timeout_raw
            .and_then(|value| value.parse::<u64>().ok())
            .unwrap_or(if local { 60 } else { 20 })
            .clamp(2, if local { 300 } else { 120 });
        let api_key = if local {
            env_nonempty("AQUAPILOT_LOCAL_MODEL_API_KEY")
                .or_else(|| env_nonempty("AQUAPILOT_AI_API_KEY"))
        } else {
            env_nonempty("AQUAPILOT_AI_API_KEY")
        };
        let remote = base_url.map(|base_url| RemoteConfig {
            base_url,
            api_key,
            timeout: Duration::from_secs(timeout_secs),
        });
        let model = if remote.is_some() {
            if local {
                env_nonempty("AQUAPILOT_LOCAL_MODEL_NAME")
                    .or_else(|| env_nonempty("AQUAPILOT_AI_MODEL"))
                    .unwrap_or_else(|| "auto".to_owned())
            } else {
                env_nonempty("AQUAPILOT_AI_MODEL").unwrap_or_else(|| "gpt-4o-mini".to_owned())
            }
        } else {
            "rules-v1".to_owned()
        };
        let id = if remote.is_some() {
            if local {
                "local-openai-compatible".to_owned()
            } else {
                "remote-openai-compatible".to_owned()
            }
        } else {
            "local-evidence".to_owned()
        };
        Self {
            id,
            model,
            remote,
            local,
            endpoint_source: endpoint_source.to_owned(),
            discovered_model: Arc::new(Mutex::new(None)),
            store,
        }
    }

    pub fn status(&self) -> Value {
        let kind = if self.remote.is_none() {
            "rules"
        } else if self.local {
            "local_model"
        } else {
            "remote_model"
        };
        let mode = if self.remote.is_none() {
            "local"
        } else if self.local {
            "local-model"
        } else {
            "remote"
        };
        let endpoint = self
            .remote
            .as_ref()
            .map(|remote| public_endpoint(&remote.base_url));
        let api_key_configured = self
            .remote
            .as_ref()
            .and_then(|remote| remote.api_key.as_ref())
            .is_some();
        let note = if self.remote.is_none() {
            "未配置模型端点：使用确定性本地规则解释；可选设置 AQUAPILOT_LOCAL_MODEL_URL 接入本地模型（Ollama / LM Studio / llama.cpp / vLLM），失败时自动回退本地规则并标记 degraded。"
        } else if self.local {
            "本地模型优先：OpenAI 兼容 /chat/completions，本地端点不要求 API Key；模型名留空时自动从 /models 选择首个可用模型，失败/超时回退本地确定性规则并标记 degraded。"
        } else {
            "远端 OpenAI 兼容 /chat/completions；API Key 从 AQUAPILOT_AI_API_KEY 读取且永不返回；失败/超时回退本地确定性规则并标记 degraded。"
        };
        json!({
            "provider": self.id,
            "provider_kind": kind,
            "display_name": match kind {
                "rules" => "本地确定性规则",
                "local_model" => "本地模型（OpenAI 兼容）",
                _ => "远端模型（OpenAI 兼容）",
            },
            "model": self.display_model(),
            "configured_model": self.model,
            "model_auto": self.model == "auto",
            "mode": mode,
            "local": self.remote.is_none() || self.local,
            "remote_configured": self.remote.is_some(),
            "local_model_configured": self.remote.is_some() && self.local,
            "endpoint_source": self.endpoint_source,
            "endpoint": endpoint,
            "api_key_configured": api_key_configured,
            "api_key_required": self.remote.is_some() && !self.local,
            "max_tokens": max_tokens(),
            "fallback": "local-evidence on error/timeout (degraded=true)",
            "local_runtimes": ["Ollama", "LM Studio", "llama.cpp server", "vLLM", "SGLang", "Xinference"],
            "local_setup": [
                {"runtime": "Ollama", "base_url": "http://127.0.0.1:11434/v1", "model_hint": "qwen2.5:7b / qwen2.5:3b / llama3.2:3b", "env": "AQUAPILOT_LOCAL_MODEL_URL=http://127.0.0.1:11434/v1"},
                {"runtime": "LM Studio", "base_url": "http://127.0.0.1:1234/v1", "model_hint": "服务内已加载模型名", "env": "AQUAPILOT_LOCAL_MODEL_URL=http://127.0.0.1:1234/v1"},
                {"runtime": "llama.cpp server", "base_url": "http://127.0.0.1:8080/v1", "model_hint": "llama-server -m <gguf>", "env": "AQUAPILOT_LOCAL_MODEL_URL=http://127.0.0.1:8080/v1"},
                {"runtime": "vLLM / SGLang / Xinference", "base_url": "http://127.0.0.1:8000/v1", "model_hint": "服务加载的模型 id", "env": "AQUAPILOT_LOCAL_MODEL_URL=http://127.0.0.1:8000/v1"}
            ],
            "note": note,
        })
    }

    pub fn remote_configured(&self) -> bool {
        self.remote.is_some()
    }

    pub fn is_local_model(&self) -> bool {
        self.remote.is_some() && self.local
    }

    pub fn display_model(&self) -> String {
        if self.model == "auto" {
            self.discovered_model
                .lock()
                .ok()
                .and_then(|guard| guard.clone())
                .unwrap_or_else(|| "auto".to_owned())
        } else {
            self.model.clone()
        }
    }

    fn effective_model(&self, remote: &RemoteConfig) -> Result<String, String> {
        if self.model != "auto" {
            return Ok(self.model.clone());
        }
        if let Some(cached) = self
            .discovered_model
            .lock()
            .ok()
            .and_then(|guard| guard.clone())
        {
            return Ok(cached);
        }
        let models = fetch_models(remote)?;
        let selected = choose_auto_model(&models).ok_or_else(|| {
            "模型端点 /models 返回空列表；请先加载模型，或设置 AQUAPILOT_LOCAL_MODEL_NAME"
                .to_owned()
        })?;
        if let Ok(mut guard) = self.discovered_model.lock() {
            *guard = Some(selected.clone());
        }
        Ok(selected)
    }

    /// Probe the configured OpenAI-compatible endpoint for its model list.
    /// Never leaks API keys; probe timeout is capped at 5 seconds.
    pub fn models_payload(&self) -> Value {
        let Some(remote) = self.remote.as_ref() else {
            return json!({
                "configured": false,
                "local": true,
                "provider": self.id,
                "provider_kind": "rules",
                "model": self.model,
                "model_auto": false,
                "endpoint": null,
                "reachable": false,
                "models": [],
                "recommended_model": null,
                "error": null,
                "note": "未配置模型端点；当前使用本地确定性规则。设置 AQUAPILOT_LOCAL_MODEL_URL 接入本地模型。",
            });
        };
        let display_model = self.display_model();
        match fetch_models(remote) {
            Ok(models) => {
                let recommended_model = choose_auto_model(&models);
                let note = if models.is_empty() {
                    "端点可达但 /models 返回空列表；请先加载模型或设置模型名。"
                } else {
                    "端点可达。"
                };
                json!({
                    "configured": true,
                    "local": self.local,
                    "provider": self.id,
                    "provider_kind": if self.local { "local_model" } else { "remote_model" },
                    "model": display_model,
                    "configured_model": self.model,
                    "model_auto": self.model == "auto",
                    "endpoint": public_endpoint(&remote.base_url),
                    "reachable": true,
                    "models": models,
                    "recommended_model": recommended_model,
                    "error": null,
                    "note": note,
                })
            }
            Err(error) => json!({
                "configured": true,
                "local": self.local,
                "provider": self.id,
                "provider_kind": if self.local { "local_model" } else { "remote_model" },
                "model": display_model,
                "configured_model": self.model,
                "model_auto": self.model == "auto",
                "endpoint": public_endpoint(&remote.base_url),
                "reachable": false,
                "models": [],
                "recommended_model": null,
                "error": error,
                "note": "模型端点不可达；运行时将自动回退本地确定性规则并标记 degraded。",
            }),
        }
    }

    /// Ask the configured OpenAI-compatible endpoint for a plan choice or review.
    /// Blocking; callers offload it from async workers and fall back on error.
    pub fn consult(&self, system: &str, user: &str) -> Result<String, String> {
        let remote = self.remote.as_ref().ok_or_else(|| {
            "remote LLM is not configured (AQUAPILOT_LOCAL_MODEL_URL / AQUAPILOT_AI_BASE_URL is unset)".to_owned()
        })?;
        let model = self.effective_model(remote)?;
        call_remote_chat(remote, &model, system, user)
    }

    pub fn explain(
        &self,
        experiment_id: &str,
        question: &str,
        actor: &str,
    ) -> Result<Value, ApiError> {
        let record = self
            .store
            .get(experiment_id)
            .map_err(|error| {
                ApiError::new(
                    axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                    "AI_STORE_ERROR",
                    "Could not load experiment",
                    error.to_string(),
                )
            })?
            .ok_or_else(|| {
                ApiError::not_found(format!("experiment {experiment_id} does not exist"))
            })?;
        if record.status != "succeeded" {
            return Err(ApiError::conflict(
                "AI_RESULT_NOT_READY",
                format!(
                    "experiment {experiment_id} is {}; wait for a succeeded result",
                    record.status
                ),
            ));
        }
        let analysis = analyze(&record).ok_or_else(|| {
            ApiError::conflict(
                "AI_RESULT_NOT_READY",
                "experiment has no decodable result to explain",
            )
        })?;
        let local_answer = build_answer(
            &analysis.scorecard,
            &analysis.alarms,
            &analysis.data_quality,
            question,
        );
        let mut remote_error = None;
        let answer = if let Some(remote) = &self.remote {
            match self.effective_model(remote) {
                Ok(model) => match call_remote(
                    remote,
                    &model,
                    &analysis.scorecard,
                    &analysis.alarms,
                    &analysis.data_quality,
                    question,
                ) {
                    Ok(answer) => answer,
                    Err(error) => {
                        remote_error = Some(error);
                        local_answer
                    }
                },
                Err(error) => {
                    remote_error = Some(error);
                    local_answer
                }
            }
        } else {
            local_answer
        };
        let audit = self
            .store
            .append_audit("ai.explain", actor, experiment_id, None, None, question)
            .map_err(|error| {
                ApiError::new(
                    axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                    "AUDIT_WRITE_FAILED",
                    "AI audit failed",
                    error.to_string(),
                )
            })?;
        Ok(json!({
            "provider": self.id,
            "provider_kind": if self.remote.is_none() { "rules" } else if self.local { "local_model" } else { "remote_model" },
            "local": self.remote.is_none() || self.local,
            "model": self.display_model(),
            "experiment_id": experiment_id,
            "answer": answer,
            "degraded": remote_error.is_some(),
            "provider_error": remote_error,
            "scorecard": analysis.scorecard,
            "alarms": analysis.alarms,
            "audit": audit,
        }))
    }
}

fn fetch_models(remote: &RemoteConfig) -> Result<Vec<String>, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(5).min(remote.timeout))
        .build();
    let mut request = agent.get(&format!("{}/models", remote.base_url));
    if let Some(key) = &remote.api_key {
        request = request.set("Authorization", &format!("Bearer {key}"));
    }
    let response = request.call().map_err(|error| match error {
        ureq::Error::Status(status, response) => {
            let body = response.into_string().unwrap_or_default();
            format!(
                "GET /models HTTP {status}: {}",
                body.chars().take(300).collect::<String>()
            )
        }
        other => format!("GET /models failed: {other}"),
    })?;
    let value: Value = response
        .into_json()
        .map_err(|error| format!("GET /models invalid JSON: {error}"))?;
    let mut models = Vec::new();
    if let Some(data) = value.get("data").and_then(Value::as_array) {
        for item in data {
            if let Some(id) = item.get("id").and_then(Value::as_str) {
                if !id.trim().is_empty() {
                    models.push(id.trim().to_owned());
                }
            }
        }
    }
    Ok(models)
}

fn call_remote(
    remote: &RemoteConfig,
    model: &str,
    score: &crate::analysis::Scorecard,
    alarms: &[Alarm],
    quality: &DataQuality,
    question: &str,
) -> Result<String, String> {
    let evidence = json!({
        "scorecard": score,
        "alarms": alarms.iter().take(8).collect::<Vec<_>>(),
        "data_quality": quality,
        "question": question,
    });
    let system = "你是污水处理厂的运行分析助手。只依据给出的评分卡与告警证据回答，不编造未给出的指标、BOD、能耗或设备状态。先给结论，再给证据、可能原因和下一步；中文，简洁。";
    let user = format!("实验证据（JSON）：\n{}", evidence);
    call_remote_chat(remote, model, system, &user)
}

fn call_remote_chat(
    remote: &RemoteConfig,
    model: &str,
    system: &str,
    user: &str,
) -> Result<String, String> {
    let body = json!({
        "model": model,
        "temperature": 0.2,
        "stream": false,
        "max_tokens": max_tokens(),
        "messages": [
            {"role":"system","content":system},
            {"role":"user","content":user},
        ],
    });
    let agent = ureq::AgentBuilder::new().timeout(remote.timeout).build();
    let mut request = agent.post(&format!("{}/chat/completions", remote.base_url));
    if let Some(key) = &remote.api_key {
        request = request.set("Authorization", &format!("Bearer {key}"));
    }
    let response = request.send_json(body).map_err(|error| match error {
        ureq::Error::Status(status, response) => {
            let body = response.into_string().unwrap_or_default();
            format!(
                "HTTP {status}: {}",
                body.chars().take(300).collect::<String>()
            )
        }
        other => other.to_string(),
    })?;
    let value: Value = response
        .into_json()
        .map_err(|error| format!("invalid JSON: {error}"))?;
    let content = value["choices"][0]["message"]["content"]
        .as_str()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| "response has no choices[0].message.content".to_owned())?;
    Ok(content.to_owned())
}

fn build_answer(
    score: &crate::analysis::Scorecard,
    alarms: &[Alarm],
    quality: &DataQuality,
    question: &str,
) -> String {
    let balance = score
        .max_balance_residual_pct
        .map_or_else(|| "未计算".to_owned(), |value| format!("{value:.2}%"));
    let mut lines = vec![format!(
        "评分 {}，{}/{} 项达标；最大三本账残差 {}。",
        score.grade, score.passed, score.total, balance
    )];
    if quality.finite_sample_count < quality.sample_count {
        lines.push(format!(
            "数据缺口：{}/{} 个采样点含非有限值；评分只使用可解码结果，不能把缺失点当作 0。",
            quality.sample_count - quality.finite_sample_count,
            quality.sample_count
        ));
    }
    if !quality.missing_optional_fields.is_empty() {
        lines.push(format!(
            "未提供的字段：{}；这些指标不参与评分，也不能从现有结果推断。",
            quality.missing_optional_fields.join("、")
        ));
    }
    if alarms.is_empty() {
        lines.push("已检查的出水限值与账本没有触发告警。".to_owned());
    } else {
        lines.push(format!("共 {} 条告警：", alarms.len()));
        for alarm in alarms.iter().take(4) {
            lines.push(format!("- {}：{}", alarm.code, alarm.message));
            if let Some(cause) = alarm.possible_causes.first() {
                lines.push(format!("  可能原因：{cause}"));
            }
            if let Some(action) = alarm.recommended_actions.first() {
                lines.push(format!("  建议：{action}"));
            }
        }
    }
    let question = question.trim();
    if question.is_empty() {
        lines.push("建议先处理达标数最少的指标，再看三本账是否在 30 d 闭环。".to_owned());
    } else {
        lines.push(format!(
            "针对“{question}”：上面列出的告警和证据就是当前可复核的答案；短时实验的账本残差先看库存变化，不要当成模型错误。"
        ));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    use super::*;
    #[test]
    fn queued_experiment_cannot_be_explained() {
        let store = Store::in_memory(2).expect("store");
        store
            .create("exp-queued", "queued-ai", "asm2d", "{}", None, "hash")
            .expect("create");
        let provider = AiProvider {
            id: "local-evidence".to_owned(),
            model: "rules-v1".to_owned(),
            remote: None,
            local: false,
            endpoint_source: String::new(),
            discovered_model: Arc::new(Mutex::new(None)),
            store,
        };
        let error = provider
            .explain("exp-queued", "why?", "tester")
            .expect_err("queued experiment");
        assert_eq!(error.status, axum::http::StatusCode::CONFLICT);
        assert_eq!(error.code, "AI_RESULT_NOT_READY");
    }

    #[test]
    fn remote_openai_compatible_answer_is_used() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
        let base = format!("http://{}", listener.local_addr().expect("addr"));
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            let mut buffer = Vec::new();
            let mut chunk = [0_u8; 4096];
            loop {
                let read = stream.read(&mut chunk).expect("read");
                if read == 0 {
                    break;
                }
                buffer.extend_from_slice(&chunk[..read]);
                if buffer.windows(4).any(|window| window == b"\r\n\r\n") {
                    let head = String::from_utf8_lossy(&buffer);
                    let length = head
                        .lines()
                        .find_map(|line| {
                            line.strip_prefix("content-length:")
                                .and_then(|value| value.trim().parse::<usize>().ok())
                        })
                        .unwrap_or(0);
                    let header_end = buffer
                        .windows(4)
                        .position(|window| window == b"\r\n\r\n")
                        .map(|index| index + 4)
                        .unwrap_or(buffer.len());
                    if buffer.len() >= header_end + length {
                        break;
                    }
                }
            }
            let body = r#"{"choices":[{"message":{"content":"远端回答：先处理 TP。"}}]}"#;
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            stream.write_all(response.as_bytes()).expect("write");
        });

        let store = Store::in_memory(4).expect("store");
        store
            .create("exp-ai", "remote-ai", "asm2d", "{}", None, "hash")
            .expect("create");
        store.claim_next().expect("claim").expect("queued");
        let samples = serde_json::json!([{
            "minute": 60.0,
            "flow_m3_h": 100.0,
            "cod": 10.0,
            "ss": 2.0,
            "nh4_n": 1.0,
            "tn": 3.0,
            "tp": 0.1,
            "po4_p": 0.05,
            "do_mg_l": 2.0
        }])
        .to_string();
        store
            .finish_success("exp-ai", r#"{"reactors":[]}"#, &samples)
            .expect("finish");
        let provider = AiProvider {
            id: "remote-openai-compatible".to_owned(),
            model: "mock-model".to_owned(),
            remote: Some(RemoteConfig {
                base_url: base,
                api_key: Some("test-key".to_owned()),
                timeout: Duration::from_secs(5),
            }),
            local: false,
            endpoint_source: "AQUAPILOT_AI_BASE_URL".to_owned(),
            discovered_model: Arc::new(Mutex::new(None)),
            store,
        };
        let result = provider
            .explain("exp-ai", "先看什么？", "tester")
            .expect("explain");
        assert_eq!(result["answer"], "远端回答：先处理 TP。");
        assert_eq!(result["degraded"], false);
        server.join().expect("server");
    }

    #[test]
    fn endpoint_classification_and_public_endpoint_redaction() {
        for local in [
            "http://127.0.0.1:11434/v1",
            "http://localhost:1234/v1",
            "http://[::1]:8080/v1",
            "http://192.168.1.20:8000/v1",
            "http://10.0.0.5:8000/v1",
            "http://172.20.1.8:8000/v1",
            "http://host.docker.internal:11434/v1",
            "http://ws-01.local:11434/v1",
        ] {
            assert!(is_local_endpoint(local), "{local} should be local");
        }
        assert!(!is_local_endpoint("https://api.deepseek.com/v1"));
        assert!(!is_local_endpoint("https://172.32.0.1/v1"));
        for spoof in [
            "http://127.0.0.1.evil.example/v1",
            "http://10.0.0.5.evil.example/v1",
            "http://192.168.1.20.evil.example/v1",
            "http://localhost@evil.example/v1",
            "not a url",
        ] {
            assert!(!is_local_endpoint(spoof), "{spoof} must not be local");
        }
        for local in [
            "http://[::ffff:127.0.0.1]:8080/v1",
            "http://[fd00::1]:8080/v1",
            "http://[fe80::1]:8080/v1",
            "http://api.localhost:8080/v1",
            "http://localhost.:8080/v1",
        ] {
            assert!(is_local_endpoint(local), "{local} should be local");
        }
        assert_eq!(
            normalize_base_url("http://127.0.0.1:11434", true),
            "http://127.0.0.1:11434/v1"
        );
        assert_eq!(
            normalize_base_url("http://127.0.0.1:11434/v1", true),
            "http://127.0.0.1:11434/v1"
        );
        assert_eq!(
            normalize_base_url("http://127.0.0.1:11434/api/v1", true),
            "http://127.0.0.1:11434/api/v1"
        );
        assert_eq!(
            normalize_base_url("https://api.deepseek.com/v1", false),
            "https://api.deepseek.com/v1"
        );
        assert_eq!(
            public_endpoint("http://user:secret@127.0.0.1:11434/v1?token=abc#x"),
            "http://127.0.0.1:11434/v1"
        );
        assert_eq!(
            public_endpoint("http://127.0.0.1:11434"),
            "http://127.0.0.1:11434"
        );
    }

    fn one_shot_models_server(body: &'static str) -> (String, std::thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
        let base = format!("http://{}", listener.local_addr().expect("addr"));
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .expect("timeout");
            let mut buffer = Vec::new();
            let mut chunk = [0_u8; 4096];
            loop {
                let read = stream.read(&mut chunk).expect("read");
                if read == 0 {
                    break;
                }
                buffer.extend_from_slice(&chunk[..read]);
                if let Some(header_end) = buffer.windows(4).position(|w| w == b"\r\n\r\n") {
                    let head = String::from_utf8_lossy(&buffer[..header_end]).to_string();
                    let length = head
                        .lines()
                        .find_map(|line| {
                            line.strip_prefix("content-length:")
                                .and_then(|value| value.trim().parse::<usize>().ok())
                        })
                        .unwrap_or(0);
                    if buffer.len() >= header_end + 4 + length {
                        break;
                    }
                }
            }
            let request = String::from_utf8_lossy(&buffer).to_string();
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            stream.write_all(response.as_bytes()).expect("write");
            request
        });
        (base, handle)
    }

    #[test]
    fn local_model_probe_lists_models_without_api_key() {
        let (base, server) = one_shot_models_server(
            r#"{"object":"list","data":[{"id":"qwen2.5:7b"},{"id":"llama3.2:3b"}]}"#,
        );
        let store = Store::in_memory(2).expect("store");
        let provider = AiProvider {
            id: "local-openai-compatible".to_owned(),
            model: "auto".to_owned(),
            remote: Some(RemoteConfig {
                base_url: base.clone(),
                api_key: None,
                timeout: Duration::from_secs(5),
            }),
            local: true,
            endpoint_source: "AQUAPILOT_LOCAL_MODEL_URL".to_owned(),
            discovered_model: Arc::new(Mutex::new(None)),
            store,
        };
        let payload = provider.models_payload();
        assert_eq!(payload["configured"], true);
        assert_eq!(payload["local"], true);
        assert_eq!(payload["provider_kind"], "local_model");
        assert_eq!(payload["reachable"], true);
        assert_eq!(payload["models"].as_array().expect("models").len(), 2);
        assert_eq!(payload["recommended_model"], "qwen2.5:7b");
        assert_eq!(payload["model_auto"], true);
        assert_eq!(payload["endpoint"], base);
        let request = server.join().expect("server");
        let lower = request.to_ascii_lowercase();
        assert!(lower.starts_with("get /models "));
        assert!(!lower.contains("authorization:"));
        let status = provider.status();
        assert_eq!(status["provider_kind"], "local_model");
        assert_eq!(status["local_model_configured"], true);
        assert_eq!(status["api_key_configured"], false);
        assert_eq!(status["api_key_required"], false);
        assert_eq!(status["endpoint_source"], "AQUAPILOT_LOCAL_MODEL_URL");
    }

    #[test]
    fn local_model_explain_auto_discovers_model_and_omits_auth_header() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
        let base = format!("http://{}", listener.local_addr().expect("addr"));
        let server = std::thread::spawn(move || {
            let mut seen = Vec::new();
            for index in 0..2 {
                let (mut stream, _) = listener.accept().expect("accept");
                stream
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .expect("timeout");
                let mut buffer = Vec::new();
                let mut chunk = [0_u8; 4096];
                loop {
                    let read = stream.read(&mut chunk).expect("read");
                    if read == 0 {
                        break;
                    }
                    buffer.extend_from_slice(&chunk[..read]);
                    if let Some(header_end) = buffer.windows(4).position(|w| w == b"\r\n\r\n") {
                        let head = String::from_utf8_lossy(&buffer[..header_end]).to_string();
                        let length = head
                            .lines()
                            .find_map(|line| {
                                let (name, value) = line.split_once(':')?;
                                if name.trim().eq_ignore_ascii_case("content-length") {
                                    value.trim().parse::<usize>().ok()
                                } else {
                                    None
                                }
                            })
                            .unwrap_or(0);
                        if buffer.len() >= header_end + 4 + length {
                            break;
                        }
                    }
                }
                let request = String::from_utf8_lossy(&buffer).to_string();
                seen.push(request);
                let body = if index == 0 {
                    r#"{"data":[{"id":"qwen2.5:7b"},{"id":"llama3.2:3b"}]}"#
                } else {
                    r#"{"choices":[{"message":{"content":"本地模型回答：先查 TP。"}}]}"#
                };
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                stream.write_all(response.as_bytes()).expect("write");
            }
            seen
        });
        let store = Store::in_memory(4).expect("store");
        store
            .create("exp-local", "local-ai", "asm2d", "{}", None, "hash")
            .expect("create");
        store.claim_next().expect("claim").expect("queued");
        let samples = serde_json::json!([{
            "minute": 60.0,
            "flow_m3_h": 100.0,
            "cod": 10.0,
            "ss": 2.0,
            "nh4_n": 1.0,
            "tn": 3.0,
            "tp": 0.1,
            "po4_p": 0.05,
            "do_mg_l": 2.0
        }])
        .to_string();
        store
            .finish_success("exp-local", r#"{"reactors":[]}"#, &samples)
            .expect("finish");
        let provider = AiProvider {
            id: "local-openai-compatible".to_owned(),
            model: "auto".to_owned(),
            remote: Some(RemoteConfig {
                base_url: base,
                api_key: None,
                timeout: Duration::from_secs(5),
            }),
            local: true,
            endpoint_source: "AQUAPILOT_LOCAL_MODEL_URL".to_owned(),
            discovered_model: Arc::new(Mutex::new(None)),
            store,
        };
        let result = provider
            .explain("exp-local", "先看什么？", "tester")
            .expect("explain");
        assert_eq!(result["answer"], "本地模型回答：先查 TP。");
        assert_eq!(result["degraded"], false);
        assert_eq!(result["provider"], "local-openai-compatible");
        assert_eq!(result["provider_kind"], "local_model");
        assert_eq!(result["local"], true);
        assert_eq!(result["model"], "qwen2.5:7b");
        assert_eq!(provider.display_model(), "qwen2.5:7b");
        let seen = server.join().expect("server");
        assert_eq!(seen.len(), 2);
        assert!(seen[0].to_ascii_lowercase().starts_with("get /models "));
        assert!(seen[1]
            .to_ascii_lowercase()
            .starts_with("post /chat/completions "));
        assert!(seen[1].contains(r#""model":"qwen2.5:7b""#));
        for request in &seen {
            assert!(!request.to_ascii_lowercase().contains("authorization:"));
        }
    }

    #[test]
    fn local_model_unreachable_degrades_to_local_evidence() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
        let addr = listener.local_addr().expect("addr");
        drop(listener);
        let store = Store::in_memory(4).expect("store");
        store
            .create("exp-down", "local-ai-down", "asm2d", "{}", None, "hash")
            .expect("create");
        store.claim_next().expect("claim").expect("queued");
        let samples = serde_json::json!([{
            "minute": 60.0,
            "flow_m3_h": 100.0,
            "cod": 10.0,
            "ss": 2.0,
            "nh4_n": 1.0,
            "tn": 3.0,
            "tp": 0.1,
            "po4_p": 0.05,
            "do_mg_l": 2.0
        }])
        .to_string();
        store
            .finish_success("exp-down", r#"{"reactors":[]}"#, &samples)
            .expect("finish");
        let provider = AiProvider {
            id: "local-openai-compatible".to_owned(),
            model: "auto".to_owned(),
            remote: Some(RemoteConfig {
                base_url: format!("http://{addr}/v1"),
                api_key: None,
                timeout: Duration::from_secs(2),
            }),
            local: true,
            endpoint_source: "AQUAPILOT_LOCAL_MODEL_URL".to_owned(),
            discovered_model: Arc::new(Mutex::new(None)),
            store,
        };
        let result = provider
            .explain("exp-down", "为什么？", "tester")
            .expect("explain falls back");
        assert_eq!(result["degraded"], true);
        assert_eq!(result["provider_kind"], "local_model");
        assert_eq!(result["local"], true);
        assert!(result["answer"].as_str().expect("answer").contains("评分"));
        assert!(result["provider_error"]
            .as_str()
            .expect("error")
            .contains("GET /models"));
    }
}

#[cfg(test)]
mod auto_model_tests {
    use super::*;

    fn ids(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    #[test]
    fn auto_model_prefers_chat_family_over_embedding_models() {
        let models = ids(&[
            "nomic-embed-text:latest",
            "bge-m3",
            "llama3.2:3b",
            "qwen2.5:7b",
        ]);
        assert_eq!(choose_auto_model(&models).as_deref(), Some("qwen2.5:7b"));
        assert!(is_probably_non_chat_model("text-embedding-3-small"));
        assert!(is_probably_non_chat_model("whisper-large-v3"));
        assert!(!is_probably_non_chat_model("qwen2.5:7b"));
    }

    #[test]
    fn auto_model_falls_back_to_first_model_for_unknown_or_all_embedding_lists() {
        assert_eq!(choose_auto_model(&[]), None);
        let unknown = ids(&["custom-model-a", "custom-model-b"]);
        assert_eq!(
            choose_auto_model(&unknown).as_deref(),
            Some("custom-model-a")
        );
        let embeddings = ids(&["bge-m3", "nomic-embed-text"]);
        assert_eq!(choose_auto_model(&embeddings).as_deref(), Some("bge-m3"));
    }
}
