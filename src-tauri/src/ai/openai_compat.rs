//! OpenAI-compatible chat providers.
//!
//! OpenAI, OpenRouter, OpenCode Go and local servers (Ollama, LM Studio,
//! llama.cpp) all speak the same `/models` + `/chat/completions` protocol.
//! They differ only in the base URL, extra headers, read timeout and how their
//! model catalog is shaped, so one client parameterized by [`CompatKind`]
//! serves all of them.

use super::provider::AiProvider;
use super::types::{
    ChatMessage, CompletionRequest, ContentPart, MessageRole, ModelInfo, ModelPricing,
    StreamEventPayload,
};
use anyhow::{anyhow, Context, Result};
use async_trait::async_trait;
use futures_util::StreamExt;
use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION, CONTENT_TYPE};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::{mpsc, oneshot};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CompatKind {
    OpenAi,
    OpenRouter,
    OpenCodeGo,
    Local,
}

pub struct OpenAiCompatProvider {
    kind: CompatKind,
    base_url: String,
    api_key: String,
    client: &'static reqwest::Client,
}

impl OpenAiCompatProvider {
    pub fn openai(api_key: String) -> Self {
        Self::new(CompatKind::OpenAi, "https://api.openai.com/v1", api_key)
    }

    pub fn openrouter(api_key: String) -> Self {
        Self::new(
            CompatKind::OpenRouter,
            "https://openrouter.ai/api/v1",
            api_key,
        )
    }

    /// OpenCode Go subscription endpoint (OpenAI-compatible, requires the
    /// `x-opencode-session` header and an identifying user agent).
    pub fn opencode_go(api_key: String) -> Self {
        Self::new(
            CompatKind::OpenCodeGo,
            "https://opencode.ai/inference/go/openai/v1",
            api_key,
        )
    }

    /// Local servers need an endpoint, not a key; an empty key is sent as-is.
    pub fn local(base_url: String, api_key: String) -> Self {
        Self::new(CompatKind::Local, &base_url, api_key)
    }

    fn new(kind: CompatKind, base_url: &str, api_key: String) -> Self {
        // Local models can take a while to load and stream.
        let client = if kind == CompatKind::Local {
            super::local_http_client()
        } else {
            super::cloud_http_client()
        };
        Self {
            kind,
            base_url: base_url.trim().trim_end_matches('/').to_string(),
            api_key,
            client,
        }
    }

    fn label(&self) -> &'static str {
        match self.kind {
            CompatKind::OpenAi => "OpenAI",
            CompatKind::OpenRouter => "OpenRouter",
            CompatKind::OpenCodeGo => "OpenCode Go",
            CompatKind::Local => "Local server",
        }
    }

    fn models_url(&self) -> String {
        format!("{}/models", self.base_url)
    }

    fn chat_url(&self) -> String {
        format!("{}/chat/completions", self.base_url)
    }

    fn headers(&self, session_id: Option<&str>) -> Result<HeaderMap> {
        let mut headers = HeaderMap::new();
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));

        let key = self.api_key.trim();
        let auth = format!("Bearer {key}");
        if self.kind == CompatKind::Local {
            if !key.is_empty() {
                if let Ok(value) = HeaderValue::from_str(&auth) {
                    headers.insert(AUTHORIZATION, value);
                }
            }
        } else {
            headers.insert(
                AUTHORIZATION,
                HeaderValue::from_str(&auth).context(
                    "API key contains characters that cannot be sent in an HTTP header; paste it again",
                )?,
            );
        }

        if self.kind == CompatKind::OpenRouter {
            headers.insert(
                "HTTP-Referer",
                HeaderValue::from_static("https://github.com/Neksand/TrueHalo"),
            );
            headers.insert("X-Title", HeaderValue::from_static("TrueHalo"));
        }

        if self.kind == CompatKind::OpenCodeGo {
            if let Some(session) = session_id.map(str::trim).filter(|s| !s.is_empty()) {
                headers.insert(
                    "x-opencode-session",
                    HeaderValue::from_str(session).context("Invalid OpenCode session id")?,
                );
            }
        }
        Ok(headers)
    }

    fn model_from_openai(item: CompatModelItem) -> Option<ModelInfo> {
        let lower = item.id.to_ascii_lowercase();
        let is_chat_family = lower.starts_with("gpt-")
            || lower.starts_with("o1")
            || lower.starts_with("o3")
            || lower.starts_with("o4")
            || lower.starts_with("chatgpt");
        if !is_chat_family {
            return None;
        }
        let excluded = [
            "audio",
            "realtime",
            "transcribe",
            "tts",
            "instruct",
            "embedding",
            "moderation",
            "dall-e",
            "whisper",
            "image-",
            "sora",
        ];
        if excluded.iter().any(|token| lower.contains(token)) {
            return None;
        }
        let supports_vision = !lower.starts_with("o1-mini")
            && !lower.starts_with("o3-mini")
            && (lower.contains("4o")
                || lower.contains("4.1")
                || lower.starts_with("gpt-5")
                || lower.contains("vision")
                || lower.starts_with("o1")
                || lower.starts_with("o3")
                || lower.starts_with("o4")
                || lower.starts_with("chatgpt"));
        Some(ModelInfo {
            name: item.id.clone(),
            id: item.id,
            description: None,
            context_length: Some(128_000),
            supports_vision,
            pricing: None,
        })
    }

    fn model_from_openrouter(item: CompatModelItem) -> ModelInfo {
        let supports_vision = item
            .architecture
            .and_then(|a| a.modality)
            .map(|m| m.contains("image"))
            .unwrap_or(false);
        let pricing = item.pricing.map(|p| ModelPricing {
            prompt: p.prompt,
            completion: p.completion,
        });
        ModelInfo {
            name: item.name.unwrap_or_else(|| item.id.clone()),
            id: item.id,
            description: item.description,
            context_length: item.context_length,
            supports_vision,
            pricing,
        }
    }

    fn model_from_opencode_go(item: CompatModelItem) -> ModelInfo {
        let supports_vision = item
            .modalities
            .as_ref()
            .and_then(|m| m.input.as_ref())
            .map(|inputs| inputs.iter().any(|kind| kind.starts_with("image")))
            .unwrap_or(false);
        let pricing = item.cost.and_then(|cost| cost.text).and_then(|text| {
            let per_token = |price: Option<CompatPrice>| {
                price
                    .and_then(|p| p.price)
                    .map(|p| format!("{}", p / 1_000_000.0))
            };
            let prompt = per_token(text.input);
            let completion = per_token(text.output);
            if prompt.is_none() && completion.is_none() {
                None
            } else {
                Some(ModelPricing { prompt, completion })
            }
        });
        ModelInfo {
            name: item.name.unwrap_or_else(|| item.id.clone()),
            id: item.id,
            description: item.description,
            context_length: item.limit.and_then(|limit| limit.context),
            supports_vision,
            pricing,
        }
    }

    fn model_from_local(id: String) -> ModelInfo {
        let supports_vision = looks_like_vision_model(&id);
        ModelInfo {
            name: id.clone(),
            id,
            description: None,
            context_length: None,
            supports_vision,
            pricing: None,
        }
    }

    /// Local servers may not expose the OpenAI catalog, so fall back to
    /// Ollama's native `/api/tags`.
    async fn local_models_fallback(&self) -> Result<Vec<ModelInfo>> {
        let tags_url = format!(
            "{}/api/tags",
            self.base_url.trim_end_matches("/v1").trim_end_matches('/')
        );
        let resp = self
            .client
            .get(&tags_url)
            .send()
            .await
            .context("Failed to connect to the local server")?;
        if !resp.status().is_success() {
            let err_text = resp.text().await.unwrap_or_default();
            return Err(anyhow!("Local server error: {}", err_text));
        }
        let body: OllamaTagsResponse = resp
            .json()
            .await
            .context("Failed to parse the local model list")?;
        Ok(body
            .models
            .unwrap_or_default()
            .into_iter()
            .filter_map(|m| m.name)
            .map(Self::model_from_local)
            .collect())
    }
}

#[derive(Deserialize)]
struct CompatModelsResponse {
    data: Option<Vec<CompatModelItem>>,
}

#[derive(Deserialize)]
struct CompatModelItem {
    id: String,
    name: Option<String>,
    description: Option<String>,
    context_length: Option<u64>,
    architecture: Option<CompatArchitecture>,
    pricing: Option<CompatPricing>,
    modalities: Option<CompatModalities>,
    limit: Option<CompatLimit>,
    cost: Option<CompatCost>,
}

#[derive(Deserialize)]
struct CompatArchitecture {
    modality: Option<String>,
}

#[derive(Deserialize)]
struct CompatPricing {
    prompt: Option<String>,
    completion: Option<String>,
}

#[derive(Deserialize)]
struct CompatModalities {
    input: Option<Vec<String>>,
}

#[derive(Deserialize)]
struct CompatLimit {
    context: Option<u64>,
}

#[derive(Deserialize)]
struct CompatCost {
    text: Option<CompatTextCost>,
}

#[derive(Deserialize)]
struct CompatTextCost {
    input: Option<CompatPrice>,
    output: Option<CompatPrice>,
}

#[derive(Deserialize)]
struct CompatPrice {
    price: Option<f64>,
}

#[derive(Deserialize)]
struct OllamaTagsResponse {
    models: Option<Vec<OllamaTagItem>>,
}

#[derive(Deserialize)]
struct OllamaTagItem {
    name: Option<String>,
}

#[derive(Serialize)]
struct CompatChatPayload {
    model: String,
    messages: Vec<CompatMessage>,
    stream: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    stream_options: Option<CompatStreamOptions>,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_tokens: Option<u32>,
}

#[derive(Serialize)]
struct CompatStreamOptions {
    include_usage: bool,
}

#[derive(Serialize)]
struct CompatMessage {
    role: String,
    content: Value,
}

fn convert_messages(messages: Vec<ChatMessage>) -> Vec<CompatMessage> {
    messages
        .into_iter()
        .map(|msg| {
            let role = match msg.role {
                MessageRole::System => "system",
                MessageRole::User => "user",
                MessageRole::Assistant => "assistant",
            }
            .to_string();

            let has_images = msg
                .content
                .iter()
                .any(|p| !matches!(p, ContentPart::Text { .. }));

            let content = if has_images {
                Value::Array(
                    msg.content
                        .into_iter()
                        .map(|part| match part {
                            ContentPart::Text { text } => {
                                serde_json::json!({ "type": "text", "text": text })
                            }
                            ContentPart::ImageUrl { url } => serde_json::json!({
                                "type": "image_url", "image_url": { "url": url }
                            }),
                            ContentPart::ImageBase64 { media_type, data } => serde_json::json!({
                                "type": "image_url",
                                "image_url": { "url": format!("data:{media_type};base64,{data}") }
                            }),
                        })
                        .collect(),
                )
            } else {
                let text = msg
                    .content
                    .into_iter()
                    .filter_map(|p| match p {
                        ContentPart::Text { text } => Some(text),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                Value::String(text)
            };

            CompatMessage { role, content }
        })
        .collect()
}

fn looks_like_vision_model(id: &str) -> bool {
    let lower = id.to_lowercase();
    [
        "vision",
        "llava",
        "moondream",
        "minicpm",
        "qwen2-vl",
        "qwen2.5-vl",
        "qwen3-vl",
        "qwen-vl",
        "bakllava",
        "obsidian",
        "gemma3",
        "gemma-3",
        "llama4",
        "pixtral",
        "internvl",
        "smolvlm",
        "molmo",
        "multimodal",
        "mistral-small3.1",
    ]
    .iter()
    .any(|hint| lower.contains(hint))
}

#[async_trait]
impl AiProvider for OpenAiCompatProvider {
    fn provider_id(&self) -> &'static str {
        match self.kind {
            CompatKind::OpenAi => "openai",
            CompatKind::OpenRouter => "openrouter",
            CompatKind::OpenCodeGo => "opencode",
            CompatKind::Local => "local",
        }
    }

    async fn list_models(&self) -> Result<Vec<ModelInfo>> {
        let resp = self
            .client
            .get(self.models_url())
            .headers(self.headers(None)?)
            .send()
            .await
            .with_context(|| format!("Failed to connect to {}", self.label()))?;

        if resp.status().is_success() {
            if self.kind == CompatKind::Local {
                // A 200 with an unusable body still means "try Ollama's tags".
                if let Ok(body) = resp.json::<CompatModelsResponse>().await {
                    let models: Vec<ModelInfo> = body
                        .data
                        .unwrap_or_default()
                        .into_iter()
                        .map(|item| Self::model_from_local(item.id))
                        .collect();
                    if !models.is_empty() {
                        return Ok(models);
                    }
                }
                return self.local_models_fallback().await;
            }

            let body: CompatModelsResponse = resp
                .json()
                .await
                .with_context(|| format!("Failed to parse {} models response", self.label()))?;
            let models: Vec<ModelInfo> = match self.kind {
                CompatKind::OpenAi => body
                    .data
                    .unwrap_or_default()
                    .into_iter()
                    .filter_map(Self::model_from_openai)
                    .collect(),
                CompatKind::OpenCodeGo => body
                    .data
                    .unwrap_or_default()
                    .into_iter()
                    .map(Self::model_from_opencode_go)
                    .collect(),
                _ => body
                    .data
                    .unwrap_or_default()
                    .into_iter()
                    .map(Self::model_from_openrouter)
                    .collect(),
            };
            return Ok(models);
        }

        let status = resp.status();
        let err_text = resp.text().await.unwrap_or_default();
        if self.kind == CompatKind::Local {
            return self.local_models_fallback().await;
        }
        Err(anyhow!(super::format_provider_error(
            self.label(),
            Some(status.as_u16()),
            &err_text
        )))
    }

    async fn stream(
        &self,
        request: CompletionRequest,
        event_tx: mpsc::Sender<StreamEventPayload>,
        mut cancel_rx: oneshot::Receiver<()>,
    ) -> Result<()> {
        // OpenCode Go wants a stable session id per conversation for routing
        // and prompt caching; fall back to the per-request stream id.
        let session_id = request
            .session_id
            .clone()
            .unwrap_or_else(|| request.stream_id.clone());
        let payload = CompatChatPayload {
            model: request.model,
            messages: convert_messages(request.messages),
            stream: true,
            // Only OpenAI reliably reports usage inside the stream.
            stream_options: (self.kind == CompatKind::OpenAi).then_some(CompatStreamOptions {
                include_usage: true,
            }),
            temperature: request.temperature,
            max_tokens: request.max_tokens,
        };

        let done_payload = || StreamEventPayload::Done {
            prompt_tokens: None,
            completion_tokens: None,
            total_tokens: None,
        };

        // Transient provider outages (503 from an upstream host behind
        // OpenRouter, 502/504 gateways, 500) usually clear within seconds and
        // fail before any token is streamed, so retry the initial request.
        let mut attempts = 0;
        let resp = loop {
            attempts += 1;
            let resp = self
                .client
                .post(self.chat_url())
                .headers(self.headers(Some(&session_id))?)
                .json(&payload)
                .send()
                .await
                .with_context(|| format!("Failed to connect to {}", self.label()))?;

            let status = resp.status();
            if status.is_success() {
                break resp;
            }
            if super::is_transient_status(status.as_u16()) && attempts < 3 {
                tracing::warn!(
                    "{} returned {} — retrying ({}/3)",
                    self.label(),
                    status,
                    attempts + 1
                );
                tokio::select! {
                    _ = &mut cancel_rx => {
                        let _ = event_tx.send(done_payload()).await;
                        return Ok(());
                    }
                    _ = tokio::time::sleep(std::time::Duration::from_millis(700 * attempts)) => {}
                }
                continue;
            }

            let err_body = resp.text().await.unwrap_or_default();
            let err_msg =
                super::format_provider_error(self.label(), Some(status.as_u16()), &err_body);
            let _ = event_tx
                .send(StreamEventPayload::Error {
                    message: err_msg.clone(),
                })
                .await;
            return Err(anyhow!(err_msg));
        };

        let stream = super::sse::sse_data_stream(resp.bytes_stream());
        futures_util::pin_mut!(stream);
        let mut final_usage: (Option<u32>, Option<u32>, Option<u32>) = (None, None, None);

        loop {
            tokio::select! {
                _ = &mut cancel_rx => {
                    tracing::info!("{} generation cancelled", self.label());
                    let _ = event_tx.send(done_payload()).await;
                    return Ok(());
                }
                event_opt = stream.next() => {
                    match event_opt {
                        Some(Ok(data)) => {
                            if data == "[DONE]" {
                                let _ = event_tx.send(StreamEventPayload::Done {
                                    prompt_tokens: final_usage.0,
                                    completion_tokens: final_usage.1,
                                    total_tokens: final_usage.2,
                                }).await;
                                break;
                            }

                            if let Ok(parsed) = serde_json::from_str::<Value>(&data) {
                                // Some providers report mid-stream failures as an
                                // SSE data event with HTTP 200, e.g. OpenRouter.
                                if parsed.get("error").is_some() {
                                    let message = super::format_provider_error(
                                        self.label(),
                                        None,
                                        &data,
                                    );
                                    let _ = event_tx
                                        .send(StreamEventPayload::Error { message })
                                        .await;
                                    return Ok(());
                                }

                                if let Some(content) = parsed["choices"][0]["delta"]["content"].as_str() {
                                    if !content.is_empty() {
                                        let _ = event_tx.send(StreamEventPayload::Delta {
                                            text: content.to_string(),
                                        }).await;
                                    }
                                }

                                if let Some(usage) = parsed.get("usage") {
                                    let prompt_tokens = usage["prompt_tokens"].as_u64().map(|v| v as u32);
                                    let completion_tokens = usage["completion_tokens"].as_u64().map(|v| v as u32);
                                    let total_tokens = usage["total_tokens"].as_u64().map(|v| v as u32);

                                    if prompt_tokens.is_some() || completion_tokens.is_some() {
                                        final_usage = (prompt_tokens, completion_tokens, total_tokens);
                                    }
                                }
                            }
                        }
                        Some(Err(err)) => {
                            let _ = event_tx.send(StreamEventPayload::Error {
                                message: format!("{} stream error: {}", self.label(), err),
                            }).await;
                            break;
                        }
                        None => {
                            let _ = event_tx.send(StreamEventPayload::Done {
                                prompt_tokens: final_usage.0,
                                completion_tokens: final_usage.1,
                                total_tokens: final_usage.2,
                            }).await;
                            break;
                        }
                    }
                }
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_opencode_go_model_catalog_entry() {
        let item: CompatModelItem = serde_json::from_str(
            r#"{
                "id": "muse-ember-1.1",
                "name": "Muse Ember 1.1",
                "description": "Meta reasoning model",
                "modalities": { "input": ["text", "image/png"], "output": ["text"] },
                "limit": { "context": 1048576, "output": 270000 },
                "cost": {
                    "text": {
                        "input": { "price": 0.07 },
                        "output": { "price": 0.35 }
                    }
                }
            }"#,
        )
        .unwrap();
        let model = OpenAiCompatProvider::model_from_opencode_go(item);
        assert_eq!(model.id, "muse-ember-1.1");
        assert_eq!(model.name, "Muse Ember 1.1");
        assert_eq!(model.context_length, Some(1_048_576));
        assert!(model.supports_vision);
        let pricing = model.pricing.unwrap();
        assert_eq!(pricing.prompt.as_deref(), Some("0.00000007"));
        assert_eq!(pricing.completion.as_deref(), Some("0.00000035"));

        let text_only: CompatModelItem =
            serde_json::from_str(r#"{"id":"kimi-k3","modalities":{"input":["text"]}}"#).unwrap();
        let model = OpenAiCompatProvider::model_from_opencode_go(text_only);
        assert!(!model.supports_vision);
        assert!(model.pricing.is_none());
    }

    #[test]
    fn filters_openai_chat_models_and_detects_vision() {
        let make = |id: &str| {
            serde_json::from_str::<CompatModelItem>(&format!(r#"{{"id":"{id}"}}"#)).unwrap()
        };

        let gpt4o = OpenAiCompatProvider::model_from_openai(make("gpt-4o")).unwrap();
        assert!(gpt4o.supports_vision);
        let gpt41 = OpenAiCompatProvider::model_from_openai(make("gpt-4.1-mini")).unwrap();
        assert!(gpt41.supports_vision);
        let gpt5 = OpenAiCompatProvider::model_from_openai(make("gpt-5")).unwrap();
        assert!(gpt5.supports_vision);
        let o3 = OpenAiCompatProvider::model_from_openai(make("o3")).unwrap();
        assert!(o3.supports_vision);
        let o4_mini = OpenAiCompatProvider::model_from_openai(make("o4-mini")).unwrap();
        assert!(o4_mini.supports_vision);
        let o3_mini = OpenAiCompatProvider::model_from_openai(make("o3-mini")).unwrap();
        assert!(!o3_mini.supports_vision);

        assert!(OpenAiCompatProvider::model_from_openai(make("gpt-4o-realtime-preview")).is_none());
        assert!(OpenAiCompatProvider::model_from_openai(make("gpt-4o-transcribe")).is_none());
        assert!(OpenAiCompatProvider::model_from_openai(make("gpt-4o-mini-tts")).is_none());
        assert!(OpenAiCompatProvider::model_from_openai(make("gpt-image-1")).is_none());
        assert!(OpenAiCompatProvider::model_from_openai(make("text-embedding-3-large")).is_none());
    }

    #[test]
    fn detects_modern_local_vision_models() {
        assert!(looks_like_vision_model("gemma3:12b"));
        assert!(looks_like_vision_model("qwen2.5-vl:7b"));
        assert!(looks_like_vision_model("qwen3-vl:8b"));
        assert!(looks_like_vision_model("mistral-small3.1:24b"));
        assert!(looks_like_vision_model("llava:latest"));
        assert!(!looks_like_vision_model("llama3.2:3b"));
        assert!(!looks_like_vision_model("deepseek-r1:14b"));
    }
}
