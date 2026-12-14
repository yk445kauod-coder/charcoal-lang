use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use axum::Json;
use axum::extract::{Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use charcoal_engine::{LocatedDiagnostic, Project};
use charcoal_syntax::Severity;
use serde::{Deserialize, Serialize};
use serde_json::json;

pub struct AppState {
    pub root: PathBuf,
    pub client: reqwest::Client,
    pub token: String,
    pub running: Arc<AtomicU32>,
}

pub type ApiResult<T> = Result<T, ApiError>;

#[derive(Debug)]
pub struct ApiError {
    pub status: StatusCode,
    pub message: String,
}

impl ApiError {
    pub fn bad(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            message: message.into(),
        }
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            message: message.into(),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, Json(json!({ "error": self.message }))).into_response()
    }
}

pub fn session_token() -> String {
    use std::hash::{BuildHasher, Hasher};
    fn draw() -> u64 {
        let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
        hasher.write_u128(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0),
        );
        hasher.write_u32(std::process::id());
        hasher.finish()
    }
    format!("{:016x}{:016x}", draw(), draw())
}

fn token_matches(provided: Option<&str>, token: &str) -> bool {
    provided.is_some_and(|value| value == token)
}

fn origin_allowed(origin: &str, host: &str, allowlist: Option<&str>) -> bool {
    if origin == format!("http://{host}") || origin == format!("https://{host}") {
        return true;
    }
    allowlist.is_some_and(|list| list.split(',').any(|entry| entry.trim() == origin))
}

pub async fn authorize(
    State(state): State<Arc<AppState>>,
    request: Request,
    next: Next,
) -> Response {
    let path = request.uri().path();
    if !path.starts_with("/api/")
        || path == "/api/token"
        || path == "/api/health"
        || request.method() == Method::OPTIONS
    {
        return next.run(request).await;
    }
    let provided = request
        .headers()
        .get("x-charcoal-token")
        .and_then(|value| value.to_str().ok());
    if token_matches(provided, &state.token) {
        next.run(request).await
    } else {
        (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "missing or invalid CharCoal IDE token" })),
        )
            .into_response()
    }
}

pub async fn token(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    if let Some(origin) = headers
        .get(header::ORIGIN)
        .and_then(|value| value.to_str().ok())
    {
        let host = headers
            .get(header::HOST)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default();
        let allowlist = std::env::var("CHARCOAL_IDE_ORIGINS").ok();
        if !origin_allowed(origin, host, allowlist.as_deref()) {
            return (StatusCode::FORBIDDEN, "cross-origin token request").into_response();
        }
    }
    let mut response = Json(json!({ "token": state.token })).into_response();
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

pub async fn health(State(state): State<Arc<AppState>>) -> Json<serde_json::Value> {
    let project = Project::open(&state.root).ok();
    Json(json!({
        "name": "CharCoal IDE",
        "version": env!("CARGO_PKG_VERSION"),
        "root": state.root.display().to_string(),
        "entry": project.as_ref().map(|project| project.manifest().entry.clone()),
        "project": project.as_ref().map(|project| project.manifest().name.clone()),
        "aiConfigured": std::env::var("OPENAI_API_KEY").is_ok(),
        "model": crate::ai::configured_model(),
    }))
}

#[derive(Deserialize)]
pub struct SourceRequest {
    pub source: String,
    pub name: Option<String>,
}

#[derive(Serialize)]
pub struct DiagnosticDto {
    code: &'static str,
    severity: &'static str,
    message_en: String,
    message_ar: String,
    file: String,
    line: u32,
    column: u32,
    end_column: u32,
    hint: Option<String>,
}

#[derive(Serialize)]
pub struct RunResponse {
    ok: bool,
    output: String,
    value: Option<String>,
    diagnostics: Vec<DiagnosticDto>,
}

static RUN_ID: AtomicU64 = AtomicU64::new(0);

fn charcoal_binary() -> PathBuf {
    if let Ok(path) = std::env::var("CHARCOAL_BIN") {
        return PathBuf::from(path);
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let name = if cfg!(windows) {
                "charcoal.exe"
            } else {
                "charcoal"
            };
            let candidate = dir.join(name);
            if candidate.is_file() {
                return candidate;
            }
        }
    }
    PathBuf::from(if cfg!(windows) {
        "charcoal.exe"
    } else {
        "charcoal"
    })
}

pub async fn run(
    State(state): State<Arc<AppState>>,
    Json(request): Json<SourceRequest>,
) -> Json<RunResponse> {
    let name = request.name.unwrap_or_else(|| "main.coal".into());
    let run_id = RUN_ID.fetch_add(1, Ordering::Relaxed);
    let file = state.root.join(format!(
        ".charcoal-ide-run-{}-{run_id}.coal",
        std::process::id()
    ));
    if let Err(error) = tokio::fs::write(&file, &request.source).await {
        return Json(project_error_response(
            &name,
            format!("cannot stage source: {error}"),
        ));
    }
    let binary = charcoal_binary();
    let mut command = tokio::process::Command::new(&binary);
    command
        .arg("run")
        .arg(&file)
        .current_dir(&state.root)
        .env("CHARCOAL_SANDBOX_ROOT", &state.root)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true);
    let child = match command.spawn() {
        Ok(child) => child,
        Err(error) => {
            let _ = tokio::fs::remove_file(&file).await;
            return Json(project_error_response(
                &name,
                format!("cannot start {}: {error}", binary.display()),
            ));
        }
    };
    let pid = child.id().unwrap_or(0);
    state.running.store(pid, Ordering::SeqCst);
    let outcome =
        tokio::time::timeout(std::time::Duration::from_secs(10), child.wait_with_output()).await;
    state.running.store(0, Ordering::SeqCst);
    let _ = tokio::fs::remove_file(&file).await;
    match outcome {
        Ok(Ok(output)) => {
            let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
            let stderr = String::from_utf8_lossy(&output.stderr);
            if !stderr.is_empty() {
                if !text.is_empty() && !text.ends_with('\n') {
                    text.push('\n');
                }
                text.push_str(&stderr);
            }
            let ok = output.status.success();
            let diagnostics = if ok {
                Vec::new()
            } else {
                vec![DiagnosticDto {
                    code: "CHC100",
                    severity: "error",
                    message_en: "the program exited with a non-zero status".into(),
                    message_ar: "انتهى البرنامج بحالة خطأ".into(),
                    file: name,
                    line: 1,
                    column: 1,
                    end_column: 2,
                    hint: None,
                }]
            };
            Json(RunResponse {
                ok,
                output: text,
                value: None,
                diagnostics,
            })
        }
        Ok(Err(error)) => Json(project_error_response(
            &name,
            format!("run failed: {error}"),
        )),
        Err(_) => Json(project_error_response(
            &name,
            "run timed out after 10s".into(),
        )),
    }
}

pub async fn stop(State(state): State<Arc<AppState>>) -> Json<serde_json::Value> {
    let pid = state.running.swap(0, Ordering::SeqCst);
    if pid == 0 {
        return Json(json!({ "stopped": false }));
    }
    #[cfg(unix)]
    {
        let _ = tokio::process::Command::new("kill")
            .arg("-9")
            .arg(pid.to_string())
            .status()
            .await;
    }
    #[cfg(windows)]
    {
        let _ = tokio::process::Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .status()
            .await;
    }
    Json(json!({ "stopped": true }))
}

pub async fn check(
    State(state): State<Arc<AppState>>,
    Json(request): Json<SourceRequest>,
) -> Json<RunResponse> {
    let name = request.name.unwrap_or_else(|| "<editor>".into());
    let project = match Project::open(&state.root) {
        Ok(project) => project,
        Err(error) => return Json(project_error_response(&name, error.to_string())),
    };
    match project.check_source(&request.source, &name) {
        Ok(diagnostics) => Json(RunResponse {
            ok: diagnostics.is_empty(),
            output: String::new(),
            value: None,
            diagnostics: diagnostics.iter().map(diagnostic_dto).collect(),
        }),
        Err(error) => Json(project_error_response(&name, error.to_string())),
    }
}

fn project_error_response(name: &str, message: String) -> RunResponse {
    RunResponse {
        ok: false,
        output: String::new(),
        value: None,
        diagnostics: vec![DiagnosticDto {
            code: "CHC100",
            severity: "error",
            message_ar: "تعذر تحميل المشروع أو إحدى الحزم".into(),
            message_en: message,
            file: name.into(),
            line: 1,
            column: 1,
            end_column: 2,
            hint: Some("ثبّت الحزمة من لوحة الحزم أو راجع charcoal.toml".into()),
        }],
    }
}

fn diagnostic_dto(diagnostic: &LocatedDiagnostic) -> DiagnosticDto {
    DiagnosticDto {
        code: diagnostic.diagnostic.code,
        severity: match diagnostic.diagnostic.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        },
        message_en: diagnostic.diagnostic.message_en.clone(),
        message_ar: diagnostic.diagnostic.message_ar.clone(),
        file: diagnostic.file.clone(),
        line: diagnostic.line,
        column: diagnostic.column,
        end_column: diagnostic.end_column,
        hint: diagnostic.diagnostic.hint.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::{origin_allowed, session_token, token_matches};

    #[test]
    fn tokens_must_match_exactly() {
        assert!(token_matches(Some("abc"), "abc"));
        assert!(!token_matches(Some("abd"), "abc"));
        assert!(!token_matches(None, "abc"));
    }

    #[test]
    fn session_tokens_are_not_repeated() {
        assert_ne!(session_token(), session_token());
    }

    #[test]
    fn origin_checks_allow_same_origin_and_allowlist() {
        assert!(origin_allowed(
            "http://localhost:12001",
            "localhost:12001",
            None
        ));
        assert!(!origin_allowed(
            "http://evil.example",
            "localhost:12001",
            None
        ));
        assert!(origin_allowed(
            "http://localhost:12000",
            "localhost:12001",
            Some("http://localhost:12000")
        ));
    }
}
