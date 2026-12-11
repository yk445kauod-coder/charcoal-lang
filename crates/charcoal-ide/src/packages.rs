use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use charcoal_pkg::PackageManager;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::api::{ApiError, ApiResult, AppState};

#[derive(Serialize, Clone)]
pub struct PackageInfo {
    name: &'static str,
    version: &'static str,
    description: &'static str,
    category: &'static str,
    installed: bool,
    installed_version: Option<String>,
}

pub async fn list(State(state): State<Arc<AppState>>) -> ApiResult<Json<Vec<PackageInfo>>> {
    let manager =
        PackageManager::open(&state.root).map_err(|error| ApiError::internal(error.to_string()))?;
    let installed = manager.installed();
    Ok(Json(
        manager
            .available()
            .into_iter()
            .map(|record| PackageInfo {
                name: record.name,
                version: record.version,
                description: record.description_ar,
                category: record.category,
                installed: installed.contains_key(record.name),
                installed_version: installed.get(record.name).cloned(),
            })
            .collect(),
    ))
}

#[derive(Deserialize)]
pub struct PackageRequest {
    name: String,
    version: Option<String>,
}

pub async fn install(
    State(state): State<Arc<AppState>>,
    Json(request): Json<PackageRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let mut manager =
        PackageManager::open(&state.root).map_err(|error| ApiError::internal(error.to_string()))?;
    let result = manager
        .install(&request.name)
        .map_err(|error| ApiError::bad(error.to_string()))?;
    Ok(Json(json!({
        "ok": true,
        "name": result.name,
        "version": request.version.unwrap_or(result.version),
        "path": result.path,
    })))
}

pub async fn remove(
    State(state): State<Arc<AppState>>,
    Json(request): Json<PackageRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let mut manager =
        PackageManager::open(&state.root).map_err(|error| ApiError::internal(error.to_string()))?;
    let removed = manager
        .remove(&request.name)
        .map_err(|error| ApiError::internal(error.to_string()))?;
    Ok(Json(json!({ "ok": true, "removed": removed })))
}
