pub mod gemini;
pub mod openai_compat;
pub mod provider;
pub(crate) mod sse;
pub mod types;

use anyhow::{anyhow, Result};
use gemini::GeminiProvider;
use openai_compat::OpenAiCompatProvider;
use provider::AiProvider;
use serde_json::Value;
use std::sync::OnceLock;
use std::time::Duration;

fn build_http_client(read_timeout_secs: u64) -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(concat!("TrueHalo/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(15))
        // Inactivity timeout: SSE responses can legitimately run for minutes,
        // so do not cap the total request duration.
        .read_timeout(Duration::from_secs(read_timeout_secs))
        .build()
        .unwrap_or_default()
}

/// Shared pooled HTTP client for cloud AI providers (120 s inactivity timeout).
pub(crate) fn cloud_http_client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| build_http_client(120))
}

/// Shared pooled HTTP client for local servers (300 s inactivity timeout).
pub(crate) fn local_http_client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| build_http_client(300))
}

/// HTTP statuses that usually represent transient upstream outages.
pub(crate) fn is_transient_status(code: u16) -> bool {
    matches!(code, 500 | 502 | 503 | 504)
}

fn truncate_chars(value: &str, max: usize) -> String {
    if value.chars().count() <= max {
        value.to_string()
    } else {
        let mut out: String = value.chars().take(max).collect();
        out.push('…');
        out
    }
}

/// Turn a provider's HTTP/SSE error payload into one actionable line.
///
/// OpenRouter wraps upstream failures in `error.message` + `metadata.raw`, so
/// the inner provider reason and provider name are surfaced instead of dumping
/// raw JSON (and the user id it carries) into the error banner.
pub(crate) fn format_provider_error(
    provider: &str,
    http_status: Option<u16>,
    body: &str,
) -> String {
    let parsed = serde_json::from_str::<Value>(body).ok();
    let err = parsed.as_ref().and_then(|v| v.get("error"));
    let message = |v: &Value| {
        v.get("message")
            .and_then(|m| m.as_str())
            .map(str::trim)
            .filter(|m| !m.is_empty())
            .map(str::to_string)
    };

    let mut detail = err.and_then(message);
    let mut upstream_provider: Option<String> = None;
    if let Some(meta) = err.and_then(|e| e.get("metadata")) {
        upstream_provider = meta
            .get("provider_name")
            .and_then(|p| p.as_str())
            .map(str::to_string);
        if let Some(raw) = meta.get("raw").and_then(|r| r.as_str()) {
            if let Ok(raw_json) = serde_json::from_str::<Value>(raw) {
                if let Some(inner) = raw_json.get("error").and_then(message) {
                    let generic = detail
                        .as_deref()
                        .map(|d| d.eq_ignore_ascii_case("Provider returned error"))
                        .unwrap_or(true);
                    if generic {
                        detail = Some(inner);
                    } else if detail.as_deref() != Some(inner.as_str()) {
                        detail = Some(format!("{} — {}", detail.unwrap_or_default(), inner));
                    }
                }
            }
        }
    }

    let detail = detail.unwrap_or_else(|| {
        let text = body.split_whitespace().collect::<Vec<_>>().join(" ");
        if text.is_empty() {
            "request failed without a response body".to_string()
        } else {
            truncate_chars(&text, 300)
        }
    });
    let status = http_status.or_else(|| {
        err.and_then(|e| e.get("code"))
            .and_then(|c| c.as_u64())
            .map(|c| c as u16)
    });
    let who = match upstream_provider.as_deref() {
        Some(p) if !p.eq_ignore_ascii_case(provider) => format!("{provider} ({p})"),
        _ => provider.to_string(),
    };
    let hint = match status {
        Some(401) | Some(403) => " Check your API key in Settings.",
        Some(404) => " The selected model may be unavailable — pick another model in Settings.",
        Some(429) => " Rate limit reached — wait a moment or pick another model.",
        Some(500..=599) => {
            " The provider is temporarily unavailable — try again or pick another model."
        }
        _ => "",
    };

    let mut line = match status {
        Some(code) => format!("{who} HTTP {code}: {detail}"),
        None => format!("{who}: {detail}"),
    };
    if !matches!(line.chars().last(), Some('.') | Some('!') | Some('?')) {
        line.push('.');
    }
    line.push_str(hint);
    line
}

pub fn get_provider(provider_id: &str, api_key: String) -> Result<Box<dyn AiProvider>> {
    match provider_id.to_lowercase().as_str() {
        "openrouter" => Ok(Box::new(OpenAiCompatProvider::openrouter(api_key))),
        "gemini" | "google" => Ok(Box::new(GeminiProvider::new(api_key))),
        "openai" => Ok(Box::new(OpenAiCompatProvider::openai(api_key))),
        "opencode" | "opencode-go" => Ok(Box::new(OpenAiCompatProvider::opencode_go(api_key))),
        other => Err(anyhow!("Unsupported AI provider: {}", other)),
    }
}

/// Local servers need an endpoint, not just a key.
pub fn get_local_provider(base_url: String, api_key: String) -> Box<dyn AiProvider> {
    Box::new(OpenAiCompatProvider::local(base_url, api_key))
}

#[cfg(test)]
mod tests {
    use super::*;
    use types::{ChatMessage, CompletionRequest, ContentPart, MessageRole, StreamEventPayload};

    #[test]
    fn test_provider_factory() {
        let p1 = get_provider("openrouter", "test-key".into()).unwrap();
        assert_eq!(p1.provider_id(), "openrouter");

        let p2 = get_provider("gemini", "test-key".into()).unwrap();
        assert_eq!(p2.provider_id(), "gemini");

        let p3 = get_provider("openai", "test-key".into()).unwrap();
        assert_eq!(p3.provider_id(), "openai");

        let p4 = get_provider("opencode", "test-key".into()).unwrap();
        assert_eq!(p4.provider_id(), "opencode");

        assert!(get_provider("unknown_provider", "key".into()).is_err());
    }

    #[test]
    fn test_stream_event_payload_serialization() {
        let delta = StreamEventPayload::Delta {
            text: "Hello from TrueHalo".to_string(),
        };
        let serialized = serde_json::to_string(&delta).unwrap();
        assert!(serialized.contains(r#""type":"delta""#));
        assert!(serialized.contains("Hello from TrueHalo"));

        let done = StreamEventPayload::Done {
            prompt_tokens: Some(10),
            completion_tokens: Some(25),
            total_tokens: Some(35),
        };
        let done_serialized = serde_json::to_string(&done).unwrap();
        assert!(done_serialized.contains(r#""type":"done""#));
        assert!(done_serialized.contains(r#""total_tokens":35"#));
    }

    #[test]
    fn test_formats_openrouter_upstream_error() {
        let body = r#"{"error":{"message":"Provider returned error","code":503,"metadata":{"raw":"{\"error\":{\"message\":\"content safety screening is temporarily unavailable\"}}","provider_name":"Nvidia","is_byok":false}},"user_id":"user_secret"}"#;
        let message = format_provider_error("OpenRouter", Some(503), body);
        assert!(message.contains("OpenRouter (Nvidia) HTTP 503"));
        assert!(message.contains("content safety screening is temporarily unavailable"));
        assert!(message.contains("try again or pick another model"));
        assert!(!message.contains("user_secret"));
        assert!(!message.contains("Provider returned error"));
    }

    #[test]
    fn test_formats_plain_and_non_json_errors() {
        let body =
            r#"{"error":{"message":"Incorrect API key provided","type":"invalid_request_error"}}"#;
        assert_eq!(
            format_provider_error("OpenAI", Some(401), body),
            "OpenAI HTTP 401: Incorrect API key provided. Check your API key in Settings."
        );

        let message = format_provider_error("Gemini", Some(502), "<html>Bad Gateway</html>");
        assert!(message.starts_with("Gemini HTTP 502: <html>Bad Gateway</html>."));
        assert!(message.contains("temporarily unavailable"));
    }

    #[test]
    fn test_chat_message_creation() {
        let user_msg = ChatMessage {
            role: MessageRole::User,
            content: vec![ContentPart::Text {
                text: "What is TrueHalo?".to_string(),
            }],
        };
        assert_eq!(user_msg.role, MessageRole::User);
        assert_eq!(user_msg.content.len(), 1);

        let assistant_msg = ChatMessage {
            role: MessageRole::Assistant,
            content: vec![ContentPart::Text {
                text: "TrueHalo is an AI overlay.".to_string(),
            }],
        };
        assert_eq!(assistant_msg.role, MessageRole::Assistant);
        assert_eq!(assistant_msg.content.len(), 1);
    }

    #[test]
    fn test_multimodal_message_support() {
        let multimodal = ChatMessage {
            role: MessageRole::User,
            content: vec![
                ContentPart::Text {
                    text: "Analyze this screen".to_string(),
                },
                ContentPart::ImageBase64 {
                    media_type: "image/png".to_string(),
                    data: "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=".to_string(),
                },
            ],
        };
        assert_eq!(multimodal.content.len(), 2);

        let req = CompletionRequest {
            stream_id: "req-123".into(),
            session_id: None,
            provider: "openrouter".into(),
            model: "anthropic/claude-3.5-sonnet".into(),
            messages: vec![multimodal],
            temperature: Some(0.7),
            max_tokens: Some(1024),
        };

        let req_json = serde_json::to_string(&req).unwrap();
        assert!(req_json.contains("anthropic/claude-3.5-sonnet"));
        assert!(req_json.contains("Analyze this screen"));
    }
}
