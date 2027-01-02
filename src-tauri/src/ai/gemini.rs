use super::provider::AiProvider;
use super::types::{
    ChatMessage, CompletionRequest, ContentPart, MessageRole, ModelInfo, StreamEventPayload,
};
use anyhow::{anyhow, Context, Result};
use async_trait::async_trait;
use futures_util::StreamExt;
use reqwest::header::{HeaderMap, HeaderValue, CONTENT_TYPE};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::{mpsc, oneshot};

pub struct GeminiProvider {
    api_key: String,
    client: &'static reqwest::Client,
}

impl GeminiProvider {
    pub fn new(api_key: String) -> Self {
        Self {
            api_key,
            client: super::cloud_http_client(),
        }
    }

    fn headers(&self) -> Result<HeaderMap> {
        let mut headers = HeaderMap::new();
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        let key: HeaderValue = self
            .api_key
            .trim()
            .parse()
            .context("Gemini API key contains invalid characters")?;
        headers.insert("x-goog-api-key", key);
        Ok(headers)
    }
}

#[derive(Deserialize)]
struct GeminiModelsResponse {
    models: Vec<GeminiModelItem>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GeminiModelItem {
    name: String, // e.g. "models/gemini-1.5-flash"
    display_name: Option<String>,
    description: Option<String>,
    input_token_limit: Option<u64>,
    supported_generation_methods: Option<Vec<String>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GeminiChatPayload {
    #[serde(skip_serializing_if = "Option::is_none")]
    system_instruction: Option<GeminiSystemInstruction>,
    contents: Vec<GeminiContent>,
    #[serde(skip_serializing_if = "Option::is_none")]
    generation_config: Option<GeminiGenerationConfig>,
}

#[derive(Serialize)]
struct GeminiSystemInstruction {
    parts: Vec<Value>,
}

#[derive(Serialize)]
struct GeminiGenerationConfig {
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_output_tokens: Option<u32>,
}

#[derive(Serialize)]
struct GeminiContent {
    role: String,
    parts: Vec<Value>,
}

fn convert_gemini_messages(
    messages: Vec<ChatMessage>,
) -> (Option<GeminiSystemInstruction>, Vec<GeminiContent>) {
    let mut system_parts: Vec<Value> = Vec::new();
    let mut contents: Vec<GeminiContent> = Vec::new();

    for msg in messages {
        if msg.role == MessageRole::System {
            for part in msg.content {
                if let ContentPart::Text { text } = part {
                    if !text.trim().is_empty() {
                        system_parts.push(serde_json::json!({ "text": text }));
                    }
                }
            }
            continue;
        }

        let role = match msg.role {
            MessageRole::User => "user",
            MessageRole::Assistant => "model",
            MessageRole::System => unreachable!(),
        }
        .to_string();

        let parts: Vec<Value> = msg
            .content
            .into_iter()
            .map(|part| match part {
                ContentPart::Text { text } => serde_json::json!({
                    "text": text
                }),
                ContentPart::ImageUrl { url } => serde_json::json!({
                    "text": format!("[Attached image URL: {}]", url)
                }),
                ContentPart::ImageBase64 { media_type, data } => serde_json::json!({
                    "inline_data": {
                        "mime_type": media_type,
                        "data": data
                    }
                }),
            })
            .collect();

        contents.push(GeminiContent { role, parts });
    }

    let system_instruction = (!system_parts.is_empty()).then_some(GeminiSystemInstruction {
        parts: system_parts,
    });
    (system_instruction, contents)
}

#[async_trait]
impl AiProvider for GeminiProvider {
    fn provider_id(&self) -> &'static str {
        "gemini"
    }

    async fn list_models(&self) -> Result<Vec<ModelInfo>> {
        let url = "https://generativelanguage.googleapis.com/v1beta/models";

        let resp = self
            .client
            .get(url)
            .headers(self.headers()?)
            .send()
            .await
            .context("Failed to connect to Google Gemini API")?;

        if !resp.status().is_success() {
            let status = resp.status();
            let err_text = resp.text().await.unwrap_or_default();
            return Err(anyhow!(super::format_provider_error(
                "Gemini",
                Some(status.as_u16()),
                &err_text
            )));
        }

        let body: GeminiModelsResponse = resp
            .json()
            .await
            .context("Failed to parse Gemini models response")?;

        let models = body
            .models
            .into_iter()
            .filter(|m| {
                m.supported_generation_methods
                    .as_ref()
                    .map(|methods| methods.iter().any(|method| method == "generateContent"))
                    .unwrap_or(false)
            })
            .map(|item| {
                let id = item.name.trim_start_matches("models/").to_string();
                let name = item.display_name.unwrap_or_else(|| id.clone());
                ModelInfo {
                    id,
                    name,
                    description: item.description,
                    context_length: item.input_token_limit,
                    supports_vision: true, // Modern Gemini models (1.5/2.0) are multimodal natively
                    pricing: None,
                }
            })
            .collect();

        Ok(models)
    }

    async fn stream(
        &self,
        request: CompletionRequest,
        event_tx: mpsc::Sender<StreamEventPayload>,
        mut cancel_rx: oneshot::Receiver<()>,
    ) -> Result<()> {
        let clean_model = request.model.trim_start_matches("models/");
        let url = format!(
            "https://generativelanguage.googleapis.com/v1beta/models/{}:streamGenerateContent?alt=sse",
            clean_model
        );

        let (system_instruction, contents) = convert_gemini_messages(request.messages);
        let payload = GeminiChatPayload {
            system_instruction,
            contents,
            generation_config: if request.temperature.is_some() || request.max_tokens.is_some() {
                Some(GeminiGenerationConfig {
                    temperature: request.temperature,
                    max_output_tokens: request.max_tokens,
                })
            } else {
                None
            },
        };

        let done_payload = || StreamEventPayload::Done {
            prompt_tokens: None,
            completion_tokens: None,
            total_tokens: None,
        };

        let mut attempts = 0;
        let resp = loop {
            attempts += 1;
            let resp = self
                .client
                .post(&url)
                .headers(self.headers()?)
                .json(&payload)
                .send()
                .await
                .context("Failed to send request to Gemini API")?;

            let status = resp.status();
            if status.is_success() {
                break resp;
            }
            if super::is_transient_status(status.as_u16()) && attempts < 3 {
                tracing::warn!("Gemini returned {} — retrying ({}/3)", status, attempts + 1);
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
            let err_msg = super::format_provider_error("Gemini", Some(status.as_u16()), &err_body);
            let _ = event_tx
                .send(StreamEventPayload::Error {
                    message: err_msg.clone(),
                })
                .await;
            return Err(anyhow!(err_msg));
        };

        let stream = super::sse::sse_data_stream(resp.bytes_stream());
        futures_util::pin_mut!(stream);
        // Gemini includes usageMetadata on every SSE chunk; wait until EOF
        // before emitting Done so responses are not truncated after chunk 1.
        let mut final_usage: (Option<u32>, Option<u32>, Option<u32>) = (None, None, None);

        loop {
            tokio::select! {
                _ = &mut cancel_rx => {
                    tracing::info!("Gemini stream cancelled by user");
                    let _ = event_tx.send(done_payload()).await;
                    return Ok(());
                }
                event_opt = stream.next() => {
                    match event_opt {
                        Some(Ok(data)) => {
                            if let Ok(parsed) = serde_json::from_str::<Value>(&data) {
                                if parsed.get("error").is_some() {
                                    let message =
                                        super::format_provider_error("Gemini", None, &data);
                                    let _ = event_tx
                                        .send(StreamEventPayload::Error { message })
                                        .await;
                                    return Ok(());
                                }

                                if let Some(candidates) = parsed.get("candidates").and_then(|c| c.as_array()) {
                                    if let Some(candidate) = candidates.first() {
                                        if let Some(parts) = candidate["content"]["parts"].as_array() {
                                            for part in parts {
                                                if let Some(text) = part["text"].as_str() {
                                                    if !text.is_empty() {
                                                        let _ = event_tx.send(StreamEventPayload::Delta {
                                                            text: text.to_string(),
                                                        }).await;
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }

                                if let Some(usage) = parsed.get("usageMetadata") {
                                    let prompt_tokens = usage["promptTokenCount"].as_u64().map(|v| v as u32);
                                    let completion_tokens = usage["candidatesTokenCount"].as_u64().map(|v| v as u32);
                                    let total_tokens = usage["totalTokenCount"].as_u64().map(|v| v as u32);

                                    if prompt_tokens.is_some() || completion_tokens.is_some() {
                                        final_usage = (prompt_tokens, completion_tokens, total_tokens);
                                    }
                                }
                            }
                        }
                        Some(Err(err)) => {
                            let _ = event_tx.send(StreamEventPayload::Error {
                                message: format!("Gemini stream parsing error: {}", err),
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
    fn extracts_system_instructions_separately_from_contents() {
        let messages = vec![
            ChatMessage {
                role: MessageRole::System,
                content: vec![ContentPart::Text {
                    text: "Be concise.".to_string(),
                }],
            },
            ChatMessage {
                role: MessageRole::User,
                content: vec![ContentPart::Text {
                    text: "Hello".to_string(),
                }],
            },
            ChatMessage {
                role: MessageRole::Assistant,
                content: vec![ContentPart::Text {
                    text: "Hi!".to_string(),
                }],
            },
        ];

        let (system_instruction, contents) = convert_gemini_messages(messages);
        let sys = system_instruction.expect("expected system_instruction");
        assert_eq!(sys.parts.len(), 1);
        assert_eq!(sys.parts[0]["text"], "Be concise.");
        assert_eq!(contents.len(), 2);
        assert_eq!(contents[0].role, "user");
        assert_eq!(contents[1].role, "model");
    }
}
