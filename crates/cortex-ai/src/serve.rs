//! OpenAI-style local inference server for Cortex models.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use axum::Json;
use axum::Router;
use axum::extract::{DefaultBodyLimit, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio::sync::Semaphore;
use tower_http::cors::{Any, CorsLayer};

use crate::chat::{ChatTemplate, format_prompt, trim_completion};
use crate::embedding::{Embedder, load_embedder};
use crate::hf_generate::HfCausalModel;
use crate::rag::{RagIndex, SearchHit, SearchOptions, build_prompt};
use crate::{
    AiError, CortexModel, GenerateOptions, Generation, Result, TOKENIZER_FILE, Tokenizer,
    load_tokenizer,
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
    pub embedding_dir: Option<PathBuf>,
    pub rag_index: Option<PathBuf>,
    pub cors_origin: Option<String>,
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
            embedding_dir: None,
            rag_index: None,
            cors_origin: None,
        }
    }
}

enum ServedModel {
    Cortex(CortexModel),
    Hf(Box<HfCausalModel>),
}

impl ServedModel {
    fn generate_result(
        &self,
        tokenizer: &Tokenizer,
        prompt: &str,
        options: &GenerateOptions,
    ) -> Result<Generation> {
        match self {
            Self::Cortex(model) => model.generate_result(tokenizer, prompt, options),
            Self::Hf(model) => model.generate(prompt, options),
        }
    }

    fn parameter_count(&self) -> usize {
        match self {
            Self::Cortex(model) => model.parameter_count(),
            Self::Hf(model) => model.parameter_count(),
        }
    }

    fn info(&self) -> Value {
        match self {
            Self::Cortex(model) => json!({
                "config": model.config(),
                "parameters": model.parameter_count(),
                "vocab_size": model.config().vocab_size,
            }),
            Self::Hf(model) => json!({
                "backend": "hugging-face-causal",
                "parameters": model.parameter_count(),
                "max_position_embeddings": model.config().max_position_embeddings,
                "vocab_size": model.config().vocab_size,
            }),
        }
    }
}

struct EmbeddingState {
    model: Box<dyn Embedder + Send + Sync>,
    tokenizer: Tokenizer,
}

#[derive(Clone)]
struct AppState {
    model_name: Arc<str>,
    model: Arc<ServedModel>,
    tokenizer: Arc<Tokenizer>,
    chat_template: ChatTemplate,
    embedding: Option<Arc<EmbeddingState>>,
    rag: Option<Arc<RagIndex>>,
    api_key: Option<Arc<str>>,
    max_body_bytes: usize,
    max_prompt_bytes: usize,
    max_new_tokens: usize,
    permits: Arc<Semaphore>,
    request_timeout: Duration,
    cors_origin: Option<String>,
    metrics: Arc<Metrics>,
    started: Instant,
}

#[derive(Default)]
struct Metrics {
    requests: AtomicU64,
    completions: AtomicU64,
    generated_tokens: AtomicU64,
    embeddings: AtomicU64,
    rag_queries: AtomicU64,
    errors: AtomicU64,
}

#[derive(Deserialize)]
struct CompletionRequest {
    prompt: String,
    #[serde(default)]
    max_tokens: Option<usize>,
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
struct ChatMessage {
    role: String,
    content: String,
}

#[derive(Deserialize)]
struct ChatCompletionRequest {
    messages: Vec<ChatMessage>,
    #[serde(default)]
    max_tokens: Option<usize>,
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

#[derive(Deserialize)]
struct TokenizeRequest {
    text: String,
}

#[derive(Serialize)]
struct TokenizeResponse {
    ids: Vec<u32>,
    tokens: usize,
}

#[derive(Deserialize)]
struct EmbeddingRequest {
    input: EmbeddingInput,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum EmbeddingInput {
    One(String),
    Many(Vec<String>),
}

#[derive(Serialize)]
struct EmbeddingItem {
    index: usize,
    embedding: Vec<f32>,
}

#[derive(Serialize)]
struct EmbeddingResponse {
    model: String,
    dimension: usize,
    data: Vec<EmbeddingItem>,
}

#[derive(Deserialize)]
struct RagRequest {
    question: String,
    #[serde(default)]
    top_k: Option<usize>,
    #[serde(default)]
    min_score: Option<f32>,
    #[serde(default)]
    lexical_weight: Option<f32>,
    #[serde(default)]
    max_context_chars: Option<usize>,
    #[serde(default)]
    generate: Option<bool>,
    #[serde(default)]
    max_new_tokens: Option<usize>,
}

#[derive(Serialize)]
struct RagResponse {
    question: String,
    hits: Vec<SearchHit>,
    answer: Option<String>,
}

pub fn serve(dir: &Path, config: ServeConfig) -> Result<()> {
    let (model, tokenizer) = if crate::hf_generate::is_causal_lm(dir) {
        let model = HfCausalModel::load(dir)?;
        let tokenizer = model.tokenizer().clone();
        (ServedModel::Hf(Box::new(model)), tokenizer)
    } else {
        (
            ServedModel::Cortex(CortexModel::load(dir)?),
            load_tokenizer(&dir.join(TOKENIZER_FILE))?,
        )
    };
    let model = Arc::new(model);
    let tokenizer = Arc::new(tokenizer);
    let embedding = match &config.embedding_dir {
        Some(path) => {
            let model = load_embedder(path)?;
            let tokenizer = load_tokenizer(&path.join(TOKENIZER_FILE))?;
            Some(Arc::new(EmbeddingState { model, tokenizer }))
        }
        None => None,
    };
    let rag = match &config.rag_index {
        Some(path) => {
            if embedding.is_none() {
                return Err(AiError::Invalid(
                    "--rag-index requires --embedding-model".into(),
                ));
            }
            Some(Arc::new(RagIndex::load(path)?))
        }
        None => None,
    };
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
    if let Some(origin) = config.cors_origin.as_deref()
        && origin != "*"
    {
        HeaderValue::from_str(origin).map_err(|error| {
            AiError::Invalid(format!("invalid --cors-origin '{origin}': {error}"))
        })?;
    }
    let state = AppState {
        model_name: Arc::from(
            dir.file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("cortex"),
        ),
        model,
        tokenizer,
        chat_template: ChatTemplate::detect(dir),
        embedding,
        rag,
        api_key: config.api_key.map(Arc::from),
        max_body_bytes: config.max_body_bytes,
        max_prompt_bytes: config.max_prompt_bytes,
        max_new_tokens: config.max_new_tokens,
        permits: Arc::new(Semaphore::new(config.concurrency)),
        request_timeout: config.request_timeout,
        cors_origin: config.cors_origin.clone(),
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

const CHAT_UI: &str = include_str!("chat_ui.html");

fn router(state: AppState) -> Router {
    let router = Router::new()
        .route("/", get(chat_ui))
        .route("/healthz", get(health))
        .route("/metrics", get(metrics))
        .route("/v1/model", get(model_info))
        .route("/v1/models", get(models))
        .route("/v1/completions", post(completions))
        .route("/v1/chat/completions", post(chat_completions))
        .route("/v1/embeddings", post(embeddings))
        .route("/v1/rag", post(rag_query))
        .route("/v1/tokenize", post(tokenize));
    let router = match state.cors_origin.as_deref() {
        Some("*") => router.layer(CorsLayer::permissive()),
        Some(origin) => {
            let origin = HeaderValue::from_str(origin)
                .expect("cors_origin is validated before the server starts");
            router.layer(
                CorsLayer::new()
                    .allow_origin(origin)
                    .allow_methods(Any)
                    .allow_headers(Any),
            )
        }
        None => router,
    };
    router
        .layer(DefaultBodyLimit::max(state.max_body_bytes))
        .with_state(state)
}

async fn chat_ui() -> Html<&'static str> {
    Html(CHAT_UI)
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
        "cortex_ai_requests_total {}\ncortex_ai_completions_total {}\ncortex_ai_generated_tokens_total {}\ncortex_ai_embeddings_total {}\ncortex_ai_rag_queries_total {}\ncortex_ai_errors_total {}\n",
        state.metrics.requests.load(Ordering::Relaxed),
        state.metrics.completions.load(Ordering::Relaxed),
        state.metrics.generated_tokens.load(Ordering::Relaxed),
        state.metrics.embeddings.load(Ordering::Relaxed),
        state.metrics.rag_queries.load(Ordering::Relaxed),
        state.metrics.errors.load(Ordering::Relaxed),
    );
    ([(header::CONTENT_TYPE, "text/plain; version=0.0.4")], body).into_response()
}

fn chat_stops(template: ChatTemplate) -> Vec<String> {
    match template {
        ChatTemplate::ChatMl => vec!["<|im_end|>".into(), "<|im_start|>".into()],
        ChatTemplate::Llama2 => vec!["[INST]".into(), "</s>".into()],
        ChatTemplate::Simple => vec![
            "<|user|>".into(),
            "<|system|>".into(),
            "<|assistant|>".into(),
            "</s>".into(),
        ],
    }
}

async fn models(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if let Err(response) = authorize(&state, &headers) {
        return response;
    }
    Json(json!({
        "object": "list",
        "data": [{
            "id": state.model_name.as_ref(),
            "object": "model",
            "created": 0,
            "owned_by": "cortex",
        }],
    }))
    .into_response()
}

async fn model_info(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if let Err(response) = authorize(&state, &headers) {
        return response;
    }
    Json(state.model.info()).into_response()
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
            .or(request.max_tokens)
            .unwrap_or(64)
            .min(state.max_new_tokens),
        temperature: request.temperature.unwrap_or(0.8),
        top_k: request.top_k.unwrap_or(40),
        top_p: request.top_p.unwrap_or(0.95),
        seed: request.seed.unwrap_or(42),
        deadline: Some(Instant::now() + state.request_timeout),
        ..GenerateOptions::default()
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
        Err(AiError::Timeout) => {
            state.metrics.errors.fetch_add(1, Ordering::Relaxed);
            api_error(StatusCode::GATEWAY_TIMEOUT, "inference timed out")
        }
        Err(error) => {
            state.metrics.errors.fetch_add(1, Ordering::Relaxed);
            api_error(StatusCode::BAD_REQUEST, &error.to_string())
        }
    }
}

async fn chat_completions(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<ChatCompletionRequest>,
) -> Response {
    if let Err(response) = authorize(&state, &headers) {
        return response;
    }
    if request.messages.is_empty() || request.messages.len() > 128 {
        return api_error(
            StatusCode::BAD_REQUEST,
            "messages must contain between 1 and 128 entries",
        );
    }
    let mut system = None;
    let mut history = Vec::new();
    for message in request.messages {
        if !matches!(message.role.as_str(), "system" | "user" | "assistant") {
            return api_error(StatusCode::BAD_REQUEST, "unsupported message role");
        }
        if message.content.len() > state.max_prompt_bytes {
            return api_error(StatusCode::PAYLOAD_TOO_LARGE, "message exceeds the limit");
        }
        if message.role == "system" {
            system = Some(message.content);
        } else {
            history.push((message.role, message.content));
        }
    }
    if history.is_empty() {
        return api_error(
            StatusCode::BAD_REQUEST,
            "at least one user message is required",
        );
    }
    let prompt = format_prompt(&history, system.as_deref(), state.chat_template);
    if prompt.len() > state.max_prompt_bytes {
        return api_error(
            StatusCode::PAYLOAD_TOO_LARGE,
            "chat prompt exceeds the limit",
        );
    }
    let options = GenerateOptions {
        max_new_tokens: request
            .max_new_tokens
            .or(request.max_tokens)
            .unwrap_or(128)
            .min(state.max_new_tokens),
        temperature: request.temperature.unwrap_or(0.7),
        top_k: request.top_k.unwrap_or(40),
        top_p: request.top_p.unwrap_or(0.95),
        seed: request.seed.unwrap_or(42),
        stop_sequences: chat_stops(state.chat_template),
        deadline: Some(Instant::now() + state.request_timeout),
        ..GenerateOptions::default()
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
                &format!("chat task failed: {error}"),
            );
        }
        Err(_) => {
            state.metrics.errors.fetch_add(1, Ordering::Relaxed);
            return api_error(StatusCode::GATEWAY_TIMEOUT, "chat timed out");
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
            let answer = trim_completion(&generation.completion);
            Json(json!({
                "id": format!("chatcmpl-{}", state.metrics.requests.load(Ordering::Relaxed)),
                "object": "chat.completion",
                "choices": [{
                    "index": 0,
                    "message": {"role": "assistant", "content": answer},
                    "finish_reason": "stop"
                }],
                "usage": {
                    "prompt_tokens": generation.prompt_tokens,
                    "completion_tokens": generation.generated_tokens,
                    "total_tokens": generation.prompt_tokens + generation.generated_tokens
                }
            }))
            .into_response()
        }
        Err(AiError::Timeout) => {
            state.metrics.errors.fetch_add(1, Ordering::Relaxed);
            api_error(StatusCode::GATEWAY_TIMEOUT, "chat timed out")
        }
        Err(error) => {
            state.metrics.errors.fetch_add(1, Ordering::Relaxed);
            api_error(StatusCode::BAD_REQUEST, &error.to_string())
        }
    }
}

async fn embeddings(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<EmbeddingRequest>,
) -> Response {
    if let Err(response) = authorize(&state, &headers) {
        return response;
    }
    let Some(embedding) = state.embedding.clone() else {
        return api_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "no embedding model is configured; start with --embedding-model",
        );
    };
    let texts = match request.input {
        EmbeddingInput::One(text) => vec![text],
        EmbeddingInput::Many(texts) => texts,
    };
    if texts.is_empty() || texts.len() > 64 {
        return api_error(
            StatusCode::BAD_REQUEST,
            "input must contain between 1 and 64 strings",
        );
    }
    let bytes: usize = texts.iter().map(String::len).sum();
    if bytes > state.max_prompt_bytes {
        return api_error(
            StatusCode::PAYLOAD_TOO_LARGE,
            "embedding input exceeds the configured limit",
        );
    }
    let permit = match state.permits.clone().acquire_owned().await {
        Ok(permit) => permit,
        Err(_) => {
            return api_error(StatusCode::SERVICE_UNAVAILABLE, "inference queue is closed");
        }
    };
    let task = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        embedding
            .model
            .embed_texts(&embedding.tokenizer, &texts)
            .map(|vectors| {
                (
                    embedding.model.spec().kind.clone(),
                    embedding.model.embedding_dim(),
                    vectors,
                )
            })
    });
    let result = match tokio::time::timeout(state.request_timeout, task).await {
        Ok(Ok(result)) => result,
        Ok(Err(error)) => {
            state.metrics.errors.fetch_add(1, Ordering::Relaxed);
            return api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                &format!("embedding task failed: {error}"),
            );
        }
        Err(_) => {
            state.metrics.errors.fetch_add(1, Ordering::Relaxed);
            return api_error(StatusCode::GATEWAY_TIMEOUT, "embedding timed out");
        }
    };
    match result {
        Ok((model, dimension, vectors)) => {
            state.metrics.embeddings.fetch_add(1, Ordering::Relaxed);
            Json(EmbeddingResponse {
                model,
                dimension,
                data: vectors
                    .into_iter()
                    .enumerate()
                    .map(|(index, embedding)| EmbeddingItem { index, embedding })
                    .collect(),
            })
            .into_response()
        }
        Err(error) => {
            state.metrics.errors.fetch_add(1, Ordering::Relaxed);
            api_error(StatusCode::BAD_REQUEST, &error.to_string())
        }
    }
}

async fn rag_query(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<RagRequest>,
) -> Response {
    if let Err(response) = authorize(&state, &headers) {
        return response;
    }
    let (Some(embedding), Some(rag)) = (state.embedding.clone(), state.rag.clone()) else {
        return api_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "RAG is not configured; start with --embedding-model and --rag-index",
        );
    };
    if request.question.trim().is_empty() || request.question.len() > state.max_prompt_bytes {
        return api_error(StatusCode::BAD_REQUEST, "question is empty or too large");
    }
    let search = SearchOptions {
        top_k: request.top_k.unwrap_or(4),
        min_score: request.min_score.unwrap_or(0.0),
        lexical_weight: request.lexical_weight.unwrap_or(0.4),
    };
    if search.top_k == 0 || search.top_k > 1000 {
        return api_error(StatusCode::BAD_REQUEST, "top_k must be in 1..=1000");
    }
    if !search.min_score.is_finite() {
        return api_error(StatusCode::BAD_REQUEST, "min_score must be finite");
    }
    if !(0.0..=1.0).contains(&search.lexical_weight) {
        return api_error(
            StatusCode::BAD_REQUEST,
            "lexical_weight must be between 0 and 1",
        );
    }
    let generate = request.generate.unwrap_or(false);
    let max_context_chars = request.max_context_chars.unwrap_or(4000);
    if generate && max_context_chars < 128 {
        return api_error(
            StatusCode::BAD_REQUEST,
            "max_context_chars must be at least 128",
        );
    }
    let generate_options = GenerateOptions {
        max_new_tokens: request
            .max_new_tokens
            .unwrap_or(64)
            .min(state.max_new_tokens),
        deadline: Some(Instant::now() + state.request_timeout),
        ..GenerateOptions::default()
    };
    let question = request.question;
    let task_state = state.clone();
    let permit = match state.permits.clone().acquire_owned().await {
        Ok(permit) => permit,
        Err(_) => {
            return api_error(StatusCode::SERVICE_UNAVAILABLE, "inference queue is closed");
        }
    };
    let task_question = question.clone();
    let task = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let hits = rag.search_with_options(
            embedding.model.as_ref(),
            &embedding.tokenizer,
            &task_question,
            &search,
        )?;
        let answer = if generate {
            let prompt = build_prompt(&task_question, &hits, max_context_chars)?;
            Some(
                task_state
                    .model
                    .generate_result(&task_state.tokenizer, &prompt, &generate_options)?
                    .completion,
            )
        } else {
            None
        };
        Ok::<_, AiError>((hits, answer))
    });
    let result = match tokio::time::timeout(state.request_timeout, task).await {
        Ok(Ok(result)) => result,
        Ok(Err(error)) => {
            state.metrics.errors.fetch_add(1, Ordering::Relaxed);
            return api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                &format!("RAG task failed: {error}"),
            );
        }
        Err(_) => {
            state.metrics.errors.fetch_add(1, Ordering::Relaxed);
            return api_error(StatusCode::GATEWAY_TIMEOUT, "RAG query timed out");
        }
    };
    match result {
        Ok((hits, answer)) => {
            state.metrics.rag_queries.fetch_add(1, Ordering::Relaxed);
            Json(RagResponse {
                question,
                hits,
                answer,
            })
            .into_response()
        }
        Err(AiError::Timeout) => {
            state.metrics.errors.fetch_add(1, Ordering::Relaxed);
            api_error(StatusCode::GATEWAY_TIMEOUT, "RAG timed out")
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
    use crate::embedding::{EmbeddingConfig, EmbeddingTrainConfig, train_embeddings};
    use crate::rag::{ChunkOptions, Document};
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
        let model = Arc::new(ServedModel::Cortex(CortexModel::load(dir.path()).unwrap()));
        let tokenizer = Arc::new(load_tokenizer(&dir.path().join(TOKENIZER_FILE)).unwrap());
        let state = AppState {
            model_name: Arc::from("cortex-test"),
            model,
            tokenizer,
            chat_template: ChatTemplate::Simple,
            embedding: None,
            rag: None,
            api_key: Some(Arc::from("test-key")),
            max_body_bytes: 1024 * 1024,
            max_prompt_bytes: 1024,
            max_new_tokens: 4,
            permits: Arc::new(Semaphore::new(1)),
            request_timeout: Duration::from_secs(30),
            cors_origin: None,
            metrics: Arc::new(Metrics::default()),
            started: Instant::now(),
        };
        (router(state), dir)
    }

    fn app_with_embedding() -> (Router, tempfile::TempDir) {
        let root = tempfile::tempdir().unwrap();
        let embedding_dir = root.path().join("embedding");
        std::fs::create_dir_all(&embedding_dir).unwrap();
        let pairs = crate::parse_embedding_pairs(
            "query\tpositive\ncapital of Egypt\tCairo is the capital of Egypt.\nNile river\tThe Nile flows through Egypt.\n",
        )
        .unwrap();
        let embedding_config = EmbeddingConfig::new(ModelConfig {
            vocab_size: 300,
            hidden_size: 16,
            num_layers: 1,
            num_heads: 2,
            max_seq_len: 16,
            intermediate_size: 32,
            layer_norm_eps: 1e-5,
        });
        train_embeddings(
            &pairs,
            &embedding_dir,
            embedding_config,
            &EmbeddingTrainConfig {
                steps: 1,
                batch_size: 2,
                validation_fraction: 0.0,
                ..EmbeddingTrainConfig::default()
            },
        )
        .unwrap();
        let embedder = load_embedder(&embedding_dir).unwrap();
        let embedding_tokenizer = load_tokenizer(&embedding_dir.join(TOKENIZER_FILE)).unwrap();
        let documents = vec![Document {
            source: "facts.md".into(),
            text: "Cairo is the capital of Egypt and lies on the Nile. The Nile flows through Egypt and Sudan.".into(),
        }];
        let index = RagIndex::build(
            embedder.as_ref(),
            &embedding_tokenizer,
            &documents,
            &ChunkOptions::default(),
        )
        .unwrap();
        let index_path = root.path().join("corpus.rag");
        index.save(&index_path).unwrap();
        let rag = Arc::new(RagIndex::load(&index_path).unwrap());

        let generator_dir = root.path().join("generator");
        std::fs::create_dir_all(&generator_dir).unwrap();
        let text = "cortex serves language models over HTTP. ".repeat(40);
        train_text(
            &text,
            &generator_dir,
            ModelConfig {
                vocab_size: 300,
                hidden_size: 16,
                num_layers: 1,
                num_heads: 2,
                max_seq_len: 16,
                intermediate_size: 32,
                layer_norm_eps: 1e-5,
            },
            &TrainConfig {
                steps: 1,
                batch_size: 1,
                seq_len: 4,
                ..TrainConfig::default()
            },
        )
        .unwrap();
        let model = Arc::new(ServedModel::Cortex(
            CortexModel::load(&generator_dir).unwrap(),
        ));
        let tokenizer = Arc::new(load_tokenizer(&generator_dir.join(TOKENIZER_FILE)).unwrap());
        let state = AppState {
            model_name: Arc::from("cortex-test"),
            model,
            tokenizer,
            chat_template: ChatTemplate::Simple,
            embedding: Some(Arc::new(EmbeddingState {
                model: embedder,
                tokenizer: embedding_tokenizer,
            })),
            rag: Some(rag),
            api_key: Some(Arc::from("test-key")),
            max_body_bytes: 1024 * 1024,
            max_prompt_bytes: 4096,
            max_new_tokens: 4,
            permits: Arc::new(Semaphore::new(1)),
            request_timeout: Duration::from_secs(30),
            cors_origin: None,
            metrics: Arc::new(Metrics::default()),
            started: Instant::now(),
        };
        (router(state), root)
    }

    async fn body_json(response: axum::response::Response) -> Value {
        let bytes = to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
        serde_json::from_slice(&bytes).unwrap()
    }

    #[tokio::test]
    async fn serves_the_chat_ui_without_a_key() {
        let (app, _dir) = app();
        let response = app
            .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = axum::body::to_bytes(response.into_body(), 64 * 1024)
            .await
            .unwrap();
        let html = String::from_utf8(body.to_vec()).unwrap();
        assert!(html.contains("<title>Cortex Chat</title>"));
        assert!(html.contains("/v1/chat/completions"));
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
    async fn completion_honours_max_tokens() {
        let (app, _dir) = app();
        let response = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/v1/completions")
                    .header(header::AUTHORIZATION, "Bearer test-key")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        r#"{"prompt":"cortex","max_tokens":2,"temperature":0.8}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = body_json(response).await;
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

    #[tokio::test]
    async fn models_endpoint_lists_the_served_model() {
        let (app, _dir) = app();
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/v1/models")
                    .header(header::AUTHORIZATION, "Bearer test-key")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = body_json(response).await;
        assert_eq!(body["object"], "list");
        assert_eq!(body["data"][0]["id"], "cortex-test");
    }

    #[tokio::test]
    async fn embeddings_endpoint_returns_vectors() {
        let (app, _dir) = app_with_embedding();
        let response = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/v1/embeddings")
                    .header(header::AUTHORIZATION, "Bearer test-key")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"input":["Cairo","Nile"]}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = body_json(response).await;
        assert_eq!(body["dimension"].as_u64().unwrap(), 16);
        let data = body["data"].as_array().unwrap();
        assert_eq!(data.len(), 2);
        assert_eq!(data[0]["embedding"].as_array().unwrap().len(), 16);
    }

    #[tokio::test]
    async fn rag_endpoint_returns_sources() {
        let (app, _dir) = app_with_embedding();
        let response = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/v1/rag")
                    .header(header::AUTHORIZATION, "Bearer test-key")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        r#"{"question":"capital of Egypt","top_k":1,"generate":false}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = body_json(response).await;
        let hits = body["hits"].as_array().unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0]["source"].as_str().unwrap(), "facts.md");
        assert!(body["answer"].is_null());
    }
}
