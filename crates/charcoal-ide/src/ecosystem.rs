use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use charcoal_pkg::{Manifest, frameworks, plugins};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::api::{ApiError, ApiResult, AppState};

#[derive(Serialize)]
pub struct FrameworkInfo {
    name: &'static str,
    version: &'static str,
    description_ar: &'static str,
    description_en: &'static str,
    dependencies: Vec<&'static str>,
}

#[derive(Serialize)]
pub struct PluginInfo {
    name: &'static str,
    version: &'static str,
    description_ar: &'static str,
    description_en: &'static str,
    hooks: Vec<&'static str>,
    configured: bool,
    enabled: bool,
}

pub async fn list_frameworks() -> Json<Vec<FrameworkInfo>> {
    Json(
        frameworks()
            .iter()
            .map(|framework| FrameworkInfo {
                name: framework.name,
                version: framework.version,
                description_ar: framework.description_ar,
                description_en: framework.description_en,
                dependencies: framework.dependencies.to_vec(),
            })
            .collect(),
    )
}

pub async fn list_plugins(State(state): State<Arc<AppState>>) -> ApiResult<Json<Vec<PluginInfo>>> {
    let manifest =
        Manifest::load(&state.root).map_err(|error| ApiError::internal(error.to_string()))?;
    Ok(Json(
        plugins()
            .iter()
            .map(|plugin| {
                let configured = manifest
                    .plugins
                    .iter()
                    .find(|item| item.name == plugin.name);
                PluginInfo {
                    name: plugin.name,
                    version: plugin.version,
                    description_ar: plugin.description_ar,
                    description_en: plugin.description_en,
                    hooks: plugin.hooks.to_vec(),
                    configured: configured.is_some(),
                    enabled: configured.map(|item| item.enabled).unwrap_or(false),
                }
            })
            .collect(),
    ))
}

#[derive(Deserialize)]
pub struct PluginRequest {
    name: String,
}

pub async fn add_plugin(
    State(state): State<Arc<AppState>>,
    Json(request): Json<PluginRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let spec = charcoal_pkg::plugins::add_to_project(&state.root, &request.name)
        .map_err(|error| ApiError::bad(error.to_string()))?;
    Ok(Json(json!({ "ok": true, "name": spec.name })))
}

pub async fn remove_plugin(
    State(state): State<Arc<AppState>>,
    Json(request): Json<PluginRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let removed = charcoal_pkg::plugins::remove_from_project(&state.root, &request.name)
        .map_err(|error| ApiError::internal(error.to_string()))?;
    Ok(Json(json!({ "ok": true, "removed": removed })))
}
