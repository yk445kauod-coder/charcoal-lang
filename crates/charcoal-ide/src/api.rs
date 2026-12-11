use std::path::PathBuf;
use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use charcoal_engine::{LocatedDiagnostic, Project, RunFailureOrProjectError};
use charcoal_syntax::Severity;
use serde::{Deserialize, Serialize};
use serde_json::json;

pub struct AppState {
    pub root: PathBuf,
    pub client: reqwest::Client,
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

pub async fn health(State(state): State<Arc<AppState>>) -> Json<serde_json::Value> {
    let project = Project::open(&state.root).ok();
    Json(json!({
        "name": "CharCoal Studio",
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

pub async fn run(
    State(state): State<Arc<AppState>>,
    Json(request): Json<SourceRequest>,
) -> Json<RunResponse> {
    let name = request.name.unwrap_or_else(|| "<editor>".into());
    let project = match Project::open(&state.root) {
        Ok(project) => project,
        Err(error) => return Json(project_error_response(&name, error.to_string())),
    };
    match project.run_source(&request.source, &name) {
        Ok(result) => Json(RunResponse {
            ok: true,
            output: result.output,
            value: Some(format!("{:?}", result.value)),
            diagnostics: Vec::new(),
        }),
        Err(RunFailureOrProjectError::Project(error)) => {
            Json(project_error_response(&name, error.to_string()))
        }
        Err(RunFailureOrProjectError::Run(failure)) => Json(RunResponse {
            ok: false,
            output: failure.output,
            value: None,
            diagnostics: failure.diagnostics.iter().map(diagnostic_dto).collect(),
        }),
    }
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
