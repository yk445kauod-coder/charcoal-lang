//! OpenAI-style local inference server for Cortex models.

use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use axum::Json;
use axum::Router;
use axum::extract::{DefaultBodyLimit, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio::sync::Semaphore;

use crate::{
    AiError, CortexModel, GenerateOptions, Result, TOKENIZER_FILE, Tokenizer, load_tokenizer,
};

#[derive(Clone, Debug)]
pub struct ServeConfig {
    pub bind: String,
    pub api_key: Option<String>,
    pub max_body_bytes: usize,
    pub max_prompt_bytes: usize,
    pub max_new_tokens: usize,
    pub concurrency: usize,
    pub request_timeout: Duration,
}

impl Default for ServeConfig {
    fn default() -> Self {
        Self {
            bind: "127.0.0.1:8080".into(),
            api_key: None,
            max_body_bytes: 1024 * 1024,
            max_prompt_bytes: 64 * 1024,
            max_new_tokens: 512,
            concurrency: 4,
            request_timeout: Duration::from_secs(120),
        }
    }
}

#[derive(Clone)]
struct AppState {
    model: Arc<CortexModel>,
    tokenizer: Arc<Tokenizer>,
    api_key: Option<Arc<str>>,
    max_body_bytes: usize,
    max_prompt_bytes: usize,
    max_new_tokens: usize,
    permits: Arc<Semaphore>,
    request_timeout: Duration,
    metrics: Arc<Metrics>,
    started: Instant,
}

#[derive(Default)]
struct Metrics {
    requests: AtomicU64,
    completions: AtomicU64,
    generated_tokens: AtomicU64,
    errors: AtomicU64,
}

#[derive(Deserialize)]
struct CompletionRequest {
    prompt: String,
    #[serde(default)]
    max_new_tokens: Option<usize>,
    #[serde(default)]
    temperature: Option<f32>,
    #[serde(default)]
    top_k: Option<usize>,
    #[serde(default)]
    top_p: Option<f32>,
    #[serde(default)]
    seed: Option<u64>,
}

#[derive(Serialize)]
struct CompletionResponse {
    text: String,
    completion: String,
    prompt_tokens: usize,
    completion_tokens: usize,
}

#[derive(Deserialize)]
struct TokenizeRequest {
    text: String,
}

#[derive(Serialize)]
struct TokenizeResponse {
    ids: Vec<u32>,
    tokens: usize,
}

pub fn serve(dir: &Path, config: ServeConfig) -> Result<()> {
    let model = Arc::new(CortexModel::load(dir)?);
    let tokenizer = Arc::new(load_tokenizer(&dir.join(TOKENIZER_FILE))?);
    let addr: SocketAddr = config.bind.parse().map_err(|error| {
        AiError::Invalid(format!("invalid bind address {}: {error}", config.bind))
    })?;
    if !addr.ip().is_loopback() && config.api_key.is_none() {
        return Err(AiError::Invalid(
            "refusing to bind a non-loopback address without --api-key".into(),
        ));
    }
    if config.concurrency == 0 {
        return Err(AiError::Invalid("concurrency must be positive".into()));
    }
    let state = AppState {
        model,
        tokenizer,
        api_key: config.api_key.map(Arc::from),
        max_body_bytes: config.max_body_bytes,
        max_prompt_bytes: config.max_prompt_bytes,
        max_new_tokens: config.max_new_tokens,
        permits: Arc::new(Semaphore::new(config.concurrency)),
        request_timeout: config.request_timeout,
        metrics: Arc::new(Metrics::default()),
        started: Instant::now(),
    };
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async move {
        let listener = TcpListener::bind(addr).await?;
        let local = listener.local_addr()?;
        println!("cortex ai: listening on http://{local}");
        axum::serve(listener, router(state))
            .with_graceful_shutdown(shutdown_signal())
            .await?;
        Ok::<(), AiError>(())
    })
}

fn router(state: AppState) -> Router {
    Router::new()
        .route("/healthz", get(health))
        .route("/metrics", get(metrics))
        .route("/v1/model", get(model_info))
        .route("/v1/completions", post(completions))
        .route("/v1/tokenize", post(tokenize))
        .layer(DefaultBodyLimit::max(state.max_body_bytes))
        .with_state(state)
}

async fn health(State(state): State<AppState>) -> Json<Value> {
    Json(json!({
        "status": "ok",
        "uptime_seconds": state.started.elapsed().as_secs(),
        "parameters": state.model.parameter_count(),
    }))
}

async fn metrics(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if let Err(response) = authorize(&state, &headers) {
        return response;
    }
    let body = format!(
        "cortex_ai_requests_total {}\ncortex_ai_completions_total {}\ncortex_ai_generated_tokens_total {}\ncortex_ai_errors_total {}\n",
        state.metrics.requests.load(Ordering::Relaxed),
        state.metrics.completions.load(Ordering::Relaxed),
        state.metrics.generated_tokens.load(Ordering::Relaxed),
        state.metrics.errors.load(Ordering::Relaxed),
    );
    ([(header::CONTENT_TYPE, "text/plain; version=0.0.4")], body).into_response()
}

async fn model_info(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if let Err(response) = authorize(&state, &headers) {
        return response;
    }
    Json(json!({
        "config": state.model.config(),
        "parameters": state.model.parameter_count(),
        "vocab_size": state.model.config().vocab_size,
    }))
    .into_response()
}

async fn completions(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<CompletionRequest>,
) -> Response {
    if let Err(response) = authorize(&state, &headers) {
        return response;
    }
    if request.prompt.len() > state.max_prompt_bytes {
        return api_error(
            StatusCode::PAYLOAD_TOO_LARGE,
            "prompt exceeds the configured limit",
        );
    }
    let options = GenerateOptions {
        max_new_tokens: request
            .max_new_tokens
            .unwrap_or(64)
            .min(state.max_new_tokens),
        temperature: request.temperature.unwrap_or(0.8),
        top_k: request.top_k.unwrap_or(40),
        top_p: request.top_p.unwrap_or(0.95),
        seed: request.seed.unwrap_or(42),
    };
    if options.temperature <= 0.0 || !options.temperature.is_finite() {
        return api_error(StatusCode::BAD_REQUEST, "temperature must be positive");
    }
    if !(0.0..=1.0).contains(&options.top_p) {
        return api_error(StatusCode::BAD_REQUEST, "top_p must be in [0, 1]");
    }
    let permit = match state.permits.clone().acquire_owned().await {
        Ok(permit) => permit,
        Err(_) => {
            return api_error(StatusCode::SERVICE_UNAVAILABLE, "inference queue is closed");
        }
    };
    let task_state = state.clone();
    let prompt = request.prompt;
    let task = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        task_state
            .model
            .generate_result(&task_state.tokenizer, &prompt, &options)
    });
    let result = match tokio::time::timeout(state.request_timeout, task).await {
        Ok(Ok(result)) => result,
        Ok(Err(error)) => {
            state.metrics.errors.fetch_add(1, Ordering::Relaxed);
            return api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                &format!("inference task failed: {error}"),
            );
        }
        Err(_) => {
            state.metrics.errors.fetch_add(1, Ordering::Relaxed);
            return api_error(StatusCode::GATEWAY_TIMEOUT, "inference timed out");
        }
    };
    match result {
        Ok(generation) => {
            state.metrics.requests.fetch_add(1, Ordering::Relaxed);
            state.metrics.completions.fetch_add(1, Ordering::Relaxed);
            state
                .metrics
                .generated_tokens
                .fetch_add(generation.generated_tokens as u64, Ordering::Relaxed);
            Json(CompletionResponse {
                text: generation.text,
                completion: generation.completion,
                prompt_tokens: generation.prompt_tokens,
                completion_tokens: generation.generated_tokens,
            })
            .into_response()
        }
        Err(error) => {
            state.metrics.errors.fetch_add(1, Ordering::Relaxed);
            api_error(StatusCode::BAD_REQUEST, &error.to_string())
        }
    }
}

async fn tokenize(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<TokenizeRequest>,
) -> Response {
    if let Err(response) = authorize(&state, &headers) {
        return response;
    }
    if request.text.len() > state.max_prompt_bytes {
        return api_error(
            StatusCode::PAYLOAD_TOO_LARGE,
            "text exceeds the configured limit",
        );
    }
    match state.tokenizer.encode(request.text, false) {
        Ok(encoding) => {
            let ids = encoding.get_ids().to_vec();
            Json(TokenizeResponse {
                tokens: ids.len(),
                ids,
            })
            .into_response()
        }
        Err(error) => {
            state.metrics.errors.fetch_add(1, Ordering::Relaxed);
            api_error(StatusCode::BAD_REQUEST, &error.to_string())
        }
    }
}

fn authorize(state: &AppState, headers: &HeaderMap) -> std::result::Result<(), Response> {
    let Some(expected) = &state.api_key else {
        return Ok(());
    };
    let provided = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "));
    if provided.is_some_and(|value| constant_time_eq(value.as_bytes(), expected.as_bytes())) {
        Ok(())
    } else {
        let mut response = api_error(StatusCode::UNAUTHORIZED, "missing or invalid API key");
        response
            .headers_mut()
            .insert(header::WWW_AUTHENTICATE, "Bearer".parse().unwrap());
        Err(response)
    }
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut difference = 0u8;
    for (left, right) in left.iter().zip(right) {
        difference |= left ^ right;
    }
    difference == 0
}

fn api_error(status: StatusCode, message: &str) -> Response {
    (status, Json(json!({ "error": message }))).into_response()
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
}

#[cfg(test)]
mod tests {
    use axum::body::{Body, to_bytes};
    use axum::http::Request;
    use tower::ServiceExt;

    use super::*;
    use crate::{ModelConfig, TrainConfig, train_text};

    fn app() -> (Router, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let text = "cortex serves language models over HTTP. ".repeat(40);
        let config = ModelConfig {
            vocab_size: 300,
            hidden_size: 16,
            num_layers: 1,
            num_heads: 2,
            max_seq_len: 16,
            intermediate_size: 32,
            layer_norm_eps: 1e-5,
        };
        train_text(
            &text,
            dir.path(),
            config,
            &TrainConfig {
                steps: 1,
                batch_size: 1,
                seq_len: 4,
                ..TrainConfig::default()
            },
        )
        .unwrap();
        let model = Arc::new(CortexModel::load(dir.path()).unwrap());
        let tokenizer = Arc::new(load_tokenizer(&dir.path().join(TOKENIZER_FILE)).unwrap());
        let state = AppState {
            model,
            tokenizer,
            api_key: Some(Arc::from("test-key")),
            max_body_bytes: 1024 * 1024,
            max_prompt_bytes: 1024,
            max_new_tokens: 4,
            permits: Arc::new(Semaphore::new(1)),
            request_timeout: Duration::from_secs(30),
            metrics: Arc::new(Metrics::default()),
            started: Instant::now(),
        };
        (router(state), dir)
    }

    async fn body_json(response: axum::response::Response) -> Value {
        let bytes = to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
        serde_json::from_slice(&bytes).unwrap()
    }

    #[tokio::test]
    async fn rejects_missing_api_key() {
        let (app, _dir) = app();
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/v1/model")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn completion_uses_the_real_model() {
        let (app, _dir) = app();
        let response = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/v1/completions")
                    .header(header::AUTHORIZATION, "Bearer test-key")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        r#"{"prompt":"cortex","max_new_tokens":2,"temperature":0.8}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = body_json(response).await;
        assert!(body["text"].as_str().unwrap().len() >= "cortex".len());
        assert!(body["completion"].is_string());
        assert!(body["completion_tokens"].as_u64().unwrap() <= 2);
    }

    #[tokio::test]
    async fn tokenize_and_metrics_work() {
        let (app, _dir) = app();
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/v1/tokenize")
                    .header(header::AUTHORIZATION, "Bearer test-key")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"text":"cortex"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = body_json(response).await;
        assert!(body["tokens"].as_u64().unwrap() > 0);
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/metrics")
                    .header(header::AUTHORIZATION, "Bearer test-key")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
    }
}
