use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::api::{ApiError, ApiResult, AppState};

pub fn configured_model() -> String {
    std::env::var("CHARCOAL_AI_MODEL").unwrap_or_else(|_| "gpt-4o-mini".into())
}

pub async fn models() -> Json<serde_json::Value> {
    let configured = configured_model();
    let ai = std::env::var("OPENAI_API_KEY").is_ok();
    Json(json!({
        "configured": ai,
        "models": [
            {
                "id": configured,
                "label": configured,
                "provider": if ai { "openai" } else { "unconfigured" }
            },
            {
                "id": "local",
                "label": "Local guide (no API key)",
                "provider": "local"
            }
        ]
    }))
}

#[derive(Deserialize, Serialize, Clone)]
pub struct ChatMessage {
    role: String,
    content: String,
}

#[derive(Deserialize)]
pub struct ChatRequest {
    messages: Vec<ChatMessage>,
    model: Option<String>,
}

#[derive(Serialize)]
pub struct ChatResponse {
    content: String,
    model: String,
    provider: String,
}

pub async fn chat(
    State(state): State<Arc<AppState>>,
    Json(request): Json<ChatRequest>,
) -> ApiResult<Json<ChatResponse>> {
    let model = request.model.unwrap_or_else(configured_model);
    let key = match std::env::var("OPENAI_API_KEY") {
        Ok(key) if !key.trim().is_empty() => key,
        _ => return Ok(Json(local_reply(&request.messages, &model))),
    };
    let base =
        std::env::var("OPENAI_BASE_URL").unwrap_or_else(|_| "https://api.openai.com/v1".into());
    let url = format!("{}/chat/completions", base.trim_end_matches('/'));
    let mut messages = vec![ChatMessage {
        role: "system".into(),
        content: "You are the CharCoal Studio assistant. Help the user write CharCoal code. CharCoal uses English keywords, braces or indentation, and bilingual English/Arabic diagnostics. Be concise and return code in fenced blocks.".into(),
    }];
    messages.extend(request.messages);
    let response = state
        .client
        .post(url)
        .bearer_auth(key)
        .json(&json!({
            "model": model,
            "messages": messages,
            "temperature": 0.2
        }))
        .send()
        .await
        .map_err(|error| ApiError::internal(format!("model request failed: {error}")))?;
    if !response.status().is_success() {
        let status = response.status();
        let text = response.text().await.unwrap_or_default();
        return Err(ApiError {
            status: StatusCode::BAD_GATEWAY,
            message: format!("model provider returned {status}: {text}"),
        });
    }
    let payload: serde_json::Value = response
        .json()
        .await
        .map_err(|error| ApiError::internal(format!("invalid model response: {error}")))?;
    let content = payload["choices"][0]["message"]["content"]
        .as_str()
        .unwrap_or("The model returned no text.")
        .to_string();
    Ok(Json(ChatResponse {
        content,
        model,
        provider: "openai".into(),
    }))
}

fn local_reply(messages: &[ChatMessage], model: &str) -> ChatResponse {
    let last = messages
        .iter()
        .rev()
        .find(|message| message.role == "user")
        .map(|message| message.content.trim())
        .unwrap_or("")
        .chars()
        .take(600)
        .collect::<String>();
    let content = format!(
        "المساعد المحلي شغّال، لكن مفيش مفتاح موديل متظبط على السيرفر.\n\n\
         آخر رسالة وصلت: {last}\n\n\
         علشان تفعّل الموديلات: شغّل السيرفر بمتغيرات OPENAI_API_KEY و اختياري OPENAI_BASE_URL و CHARCOAL_AI_MODEL.\n\n\
         في الوقت الحالي تقدر تستخدم: زر «فحص» لقراءة الأخطاء، و«تشغيل» لتنفيذ الملف، ولوحة الحزم لإدارة charcoal.toml."
    );
    ChatResponse {
        content,
        model: format!("{model} (local)"),
        provider: "local".into(),
    }
}
