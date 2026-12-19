use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::Duration;

use axum::Json;
use axum::extract::{Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use cortex_engine::{LocatedDiagnostic, Project};
use cortex_syntax::Severity;
use serde::{Deserialize, Serialize};
use serde_json::json;

pub struct AppState {
    pub root: PathBuf,
    pub client: reqwest::Client,
    pub token: String,
    pub running: Arc<AtomicU32>,
    pub run_timeout: Duration,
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

fn host_name(host: &str) -> &str {
    if let Some(rest) = host.strip_prefix('[')
        && let Some(end) = rest.find(']')
    {
        return &rest[..end];
    }
    host.rsplit_once(':').map(|(name, _)| name).unwrap_or(host)
}

fn configured_hosts() -> Vec<String> {
    std::env::var("CORTEX_IDE_HOSTS")
        .ok()
        .map(|list| {
            list.split(',')
                .map(|entry| entry.trim().to_string())
                .filter(|entry| !entry.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

fn host_allowed(host: &str) -> bool {
    let name = host_name(host);
    if matches!(name, "localhost" | "127.0.0.1" | "::1") {
        return true;
    }
    configured_hosts()
        .iter()
        .any(|allowed| allowed == host || allowed == name)
}

fn explicitly_allowlisted(origin: &str, allowlist: Option<&str>) -> bool {
    allowlist.is_some_and(|list| list.split(',').any(|entry| entry.trim() == origin))
}

fn origin_allowed(origin: &str, host: &str, allowlist: Option<&str>) -> bool {
    if host_allowed(host)
        && (origin == format!("http://{host}") || origin == format!("https://{host}"))
    {
        return true;
    }
    explicitly_allowlisted(origin, allowlist)
}

fn header_str<'a>(headers: &'a HeaderMap, name: &header::HeaderName) -> Option<&'a str> {
    headers.get(name).and_then(|value| value.to_str().ok())
}

fn request_trusted(headers: &HeaderMap) -> bool {
    let host = header_str(headers, &header::HOST).unwrap_or_default();
    let allowlist = std::env::var("CORTEX_IDE_ORIGINS").ok();
    let origin = header_str(headers, &header::ORIGIN);
    if origin.is_some_and(|origin| explicitly_allowlisted(origin, allowlist.as_deref())) {
        return true;
    }
    if header_str(headers, &header::HeaderName::from_static("sec-fetch-site")) == Some("cross-site")
    {
        return false;
    }
    match origin {
        Some(origin) => origin_allowed(origin, host, allowlist.as_deref()),
        None => host_allowed(host),
    }
}

pub async fn authorize(
    State(state): State<Arc<AppState>>,
    request: Request,
    next: Next,
) -> Response {
    let path = request.uri().path();
    if !path.starts_with("/api/") || path == "/api/token" || request.method() == Method::OPTIONS {
        return next.run(request).await;
    }
    if !request_trusted(request.headers()) {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({ "error": "cross-origin request rejected" })),
        )
            .into_response();
    }
    if path == "/api/health" {
        return next.run(request).await;
    }
    let provided = request
        .headers()
        .get("x-cortex-token")
        .and_then(|value| value.to_str().ok());
    if token_matches(provided, &state.token) {
        next.run(request).await
    } else {
        (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "missing or invalid Cortex IDE token" })),
        )
            .into_response()
    }
}

pub async fn token(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    if !request_trusted(&headers) {
        return (StatusCode::FORBIDDEN, "untrusted origin or host").into_response();
    }
    let mut response = Json(json!({ "token": state.token })).into_response();
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response.headers_mut().insert(
        header::HeaderName::from_static("x-content-type-options"),
        HeaderValue::from_static("nosniff"),
    );
    response
}

pub async fn health(State(state): State<Arc<AppState>>) -> Json<serde_json::Value> {
    let project = Project::open(&state.root).ok();
    Json(json!({
        "name": "Cortex IDE",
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
    code: String,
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

fn cortex_binary() -> PathBuf {
    if let Ok(path) = std::env::var("CORTEX_BIN") {
        return PathBuf::from(path);
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let name = if cfg!(windows) {
            "cortex.exe"
        } else {
            "cortex"
        };
        let candidate = dir.join(name);
        if candidate.is_file() {
            return candidate;
        }
    }
    PathBuf::from(if cfg!(windows) {
        "cortex.exe"
    } else {
        "cortex"
    })
}

pub async fn run(
    State(state): State<Arc<AppState>>,
    Json(request): Json<SourceRequest>,
) -> Json<RunResponse> {
    let name = request.name.unwrap_or_else(|| "main.cortex".into());
    let run_id = RUN_ID.fetch_add(1, Ordering::Relaxed);
    let file = state.root.join(format!(
        ".cortex-ide-run-{}-{run_id}.cortex",
        std::process::id()
    ));
    if let Err(error) = tokio::fs::write(&file, &request.source).await {
        return Json(error_response(
            &name,
            format!("cannot stage source: {error}"),
            "تعذر تجهيز الشيفرة للتشغيل",
            None,
        ));
    }
    let binary = cortex_binary();
    let mut command = tokio::process::Command::new(&binary);
    command
        .arg("run")
        .arg("--timeout")
        .arg("10")
        .arg(&file)
        .current_dir(&state.root)
        .env("CORTEX_SANDBOX_ROOT", &state.root)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true);
    let child = match command.spawn() {
        Ok(child) => child,
        Err(error) => {
            let _ = tokio::fs::remove_file(&file).await;
            return Json(error_response(
                &name,
                format!("cannot start {}: {error}", binary.display()),
                "تعذر تشغيل البرنامج",
                None,
            ));
        }
    };
    let pid = child.id().unwrap_or(0);
    state.running.store(pid, Ordering::SeqCst);
    let outcome = tokio::time::timeout(state.run_timeout, child.wait_with_output()).await;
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
                child_diagnostics(&name, &stderr)
            };
            Json(RunResponse {
                ok,
                output: text,
                value: None,
                diagnostics,
            })
        }
        Ok(Err(error)) => Json(error_response(
            &name,
            format!("run failed: {error}"),
            "تعذر تشغيل البرنامج",
            None,
        )),
        Err(_) => Json(error_response(
            &name,
            format!("run timed out after {}s", state.run_timeout.as_secs()),
            &format!(
                "انتهت مهلة التشغيل بعد {} ثوانٍ",
                state.run_timeout.as_secs()
            ),
            None,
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

fn error_response(
    name: &str,
    message_en: String,
    message_ar: &str,
    hint: Option<&str>,
) -> RunResponse {
    RunResponse {
        ok: false,
        output: String::new(),
        value: None,
        diagnostics: vec![DiagnosticDto {
            code: "CTX100".into(),
            severity: "error",
            message_ar: message_ar.into(),
            message_en,
            file: name.into(),
            line: 1,
            column: 1,
            end_column: 2,
            hint: hint.map(str::to_string),
        }],
    }
}

fn child_diagnostics(name: &str, stderr: &str) -> Vec<DiagnosticDto> {
    let mut diagnostics = Vec::new();
    let mut lines = stderr.lines();
    while let Some(line) = lines.next() {
        let Some(rest) = line.trim().strip_prefix("error[") else {
            continue;
        };
        let Some((code, message)) = rest.split_once("]: ") else {
            continue;
        };
        let mut file = name.to_string();
        let (mut line_number, mut column) = (1, 1);
        let mut message_ar = "انتهى البرنامج بحالة خطأ".to_string();
        for detail in lines.by_ref() {
            let detail = detail.trim();
            if let Some(location) = detail.strip_prefix("--> ") {
                let mut parts = location.rsplitn(3, ':');
                if let (Some(col), Some(row), Some(path)) =
                    (parts.next(), parts.next(), parts.next())
                {
                    file = path.to_string();
                    line_number = row.parse().unwrap_or(1);
                    column = col.parse().unwrap_or(1);
                }
            } else if let Some(arabic) = detail.strip_prefix("= Arabic: ") {
                message_ar = arabic.to_string();
            } else if !detail.starts_with('|') && !detail.starts_with('=') && !detail.is_empty() {
                break;
            }
        }
        diagnostics.push(DiagnosticDto {
            code: code.to_string(),
            severity: "error",
            message_en: message.to_string(),
            message_ar,
            file,
            line: line_number,
            column,
            end_column: column + 1,
            hint: None,
        });
    }
    if diagnostics.is_empty() {
        diagnostics.push(DiagnosticDto {
            code: "CTX100".into(),
            severity: "error",
            message_en: "the program exited with a non-zero status".into(),
            message_ar: "انتهى البرنامج بحالة خطأ".into(),
            file: name.into(),
            line: 1,
            column: 1,
            end_column: 2,
            hint: None,
        });
    }
    diagnostics
}

fn project_error_response(name: &str, message: String) -> RunResponse {
    error_response(
        name,
        message,
        "تعذر تحميل المشروع أو إحدى الحزم",
        Some("ثبّت الحزمة من لوحة الحزم أو راجع cortex.toml"),
    )
}

fn diagnostic_dto(diagnostic: &LocatedDiagnostic) -> DiagnosticDto {
    DiagnosticDto {
        code: diagnostic.diagnostic.code.to_string(),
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
    use super::{
        AppState, SourceRequest, child_diagnostics, error_response, host_allowed, host_name,
        origin_allowed, run, session_token, token_matches,
    };
    use axum::Json;
    use axum::extract::State;
    use std::sync::Arc;
    use std::sync::atomic::AtomicU32;
    use std::time::Duration;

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

    #[test]
    fn host_names_strip_ports_and_ipv6_brackets() {
        assert_eq!(host_name("localhost:12001"), "localhost");
        assert_eq!(host_name("127.0.0.1:12001"), "127.0.0.1");
        assert_eq!(host_name("[::1]:12001"), "::1");
        assert_eq!(host_name("localhost"), "localhost");
    }

    #[test]
    fn only_loopback_hosts_are_trusted() {
        assert!(host_allowed("localhost:12001"));
        assert!(host_allowed("127.0.0.1:12001"));
        assert!(host_allowed("[::1]:12001"));
        assert!(!host_allowed("evil.example:12001"));
    }

    #[test]
    fn dns_rebinding_hosts_are_rejected_even_when_origin_matches() {
        assert!(!origin_allowed(
            "http://evil.example:12001",
            "evil.example:12001",
            None
        ));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn run_api_enforces_the_configured_timeout() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let slow = dir.path().join("slow.sh");
        std::fs::write(&slow, "#!/bin/sh\nsleep 30\n").unwrap();
        let mut permissions = std::fs::metadata(&slow).unwrap().permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(&slow, permissions).unwrap();
        // SAFETY: no other test reads CORTEX_BIN concurrently.
        unsafe { std::env::set_var("CORTEX_BIN", &slow) };
        let state = Arc::new(AppState {
            root: dir.path().to_path_buf(),
            client: reqwest::Client::new(),
            token: "test".into(),
            running: Arc::new(AtomicU32::new(0)),
            run_timeout: Duration::from_secs(1),
        });
        let Json(response) = run(
            State(state),
            Json(SourceRequest {
                source: "show 1".into(),
                name: Some("main.cortex".into()),
            }),
        )
        .await;
        // SAFETY: see above.
        unsafe { std::env::remove_var("CORTEX_BIN") };
        assert!(!response.ok);
        assert!(
            response.diagnostics[0].message_en.contains("timed out"),
            "{:?}",
            response.diagnostics[0].message_en
        );
    }

    #[test]
    fn child_errors_keep_the_real_code_and_location() {
        let diagnostics = child_diagnostics(
            "main.cortex",
            "error[CTX003]: undefined name 'x'\n  --> /tmp/main.cortex:3:4\n   |\n  = Arabic: اسم غير معرّف\n",
        );
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].code, "CTX003");
        assert_eq!(diagnostics[0].file, "/tmp/main.cortex");
        assert_eq!(diagnostics[0].line, 3);
        assert_eq!(diagnostics[0].column, 4);
        assert_eq!(diagnostics[0].message_ar, "اسم غير معرّف");
    }

    #[test]
    fn timeout_reports_a_timeout_in_arabic() {
        let response = error_response(
            "<test>",
            "run timed out after 10s".into(),
            "انتهت مهلة التشغيل بعد 10 ثوانٍ",
            None,
        );
        assert_eq!(
            response.diagnostics[0].message_ar,
            "انتهت مهلة التشغيل بعد 10 ثوانٍ"
        );
    }
}
