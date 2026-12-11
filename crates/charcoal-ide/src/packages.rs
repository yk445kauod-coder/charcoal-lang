use std::collections::BTreeMap;
use std::fs;
use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use charcoal_engine::Project;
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

const CATALOG: &[(&str, &str, &str, &str)] = &[
    (
        "std",
        "0.1.0",
        "Core strings, lists, dicts and assertions",
        "core",
    ),
    (
        "mathx",
        "0.1.0",
        "Vectors, matrices, statistics and number theory",
        "math",
    ),
    (
        "json",
        "0.1.0",
        "JSON parsing and serialization helpers",
        "data",
    ),
    (
        "http",
        "0.1.0",
        "HTTP client and server building blocks",
        "network",
    ),
    (
        "robotics",
        "0.1.0",
        "Kinematics, sensors and robot control",
        "hardware",
    ),
    (
        "testkit",
        "0.1.0",
        "Fluent assertions and test fixtures",
        "tooling",
    ),
];

pub async fn list(State(state): State<Arc<AppState>>) -> ApiResult<Json<Vec<PackageInfo>>> {
    let project =
        Project::open(&state.root).map_err(|error| ApiError::internal(error.to_string()))?;
    let installed: BTreeMap<_, _> = project.dependencies().clone();
    Ok(Json(
        CATALOG
            .iter()
            .map(|(name, version, description, category)| PackageInfo {
                name,
                version,
                description,
                category,
                installed: installed.contains_key(*name),
                installed_version: installed.get(*name).cloned(),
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
    let entry = CATALOG
        .iter()
        .find(|(name, _, _, _)| *name == request.name)
        .ok_or_else(|| ApiError::bad("unknown package"))?;
    let mut project =
        Project::open(&state.root).map_err(|error| ApiError::internal(error.to_string()))?;
    let version = request.version.unwrap_or_else(|| entry.1.to_string());
    let source = package_source(entry.0).ok_or_else(|| ApiError::bad("package source missing"))?;
    project
        .install(entry.0, &version)
        .map_err(|error| ApiError::internal(error.to_string()))?;
    let packages = state.root.join("packages");
    fs::create_dir_all(&packages).map_err(|error| ApiError::internal(error.to_string()))?;
    fs::write(packages.join(format!("{}.coal", entry.0)), source)
        .map_err(|error| ApiError::internal(error.to_string()))?;
    Ok(Json(
        json!({ "ok": true, "name": entry.0, "version": version }),
    ))
}

pub async fn remove(
    State(state): State<Arc<AppState>>,
    Json(request): Json<PackageRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let mut project =
        Project::open(&state.root).map_err(|error| ApiError::internal(error.to_string()))?;
    let removed = project
        .remove(&request.name)
        .map_err(|error| ApiError::internal(error.to_string()))?;
    if removed {
        let path = state
            .root
            .join("packages")
            .join(format!("{}.coal", request.name));
        let _ = fs::remove_file(path);
    }
    Ok(Json(json!({ "ok": true, "removed": removed })))
}

fn package_source(name: &str) -> Option<&'static str> {
    Some(match name {
        "std" => include_str!("../../../packages/std.coal"),
        "mathx" => include_str!("../../../packages/mathx.coal"),
        "json" => include_str!("../../../packages/json.coal"),
        "http" => include_str!("../../../packages/http.coal"),
        "robotics" => include_str!("../../../packages/robotics.coal"),
        "testkit" => include_str!("../../../packages/testkit.coal"),
        _ => return None,
    })
}
