use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use axum::Json;
use axum::extract::{Query, State};
use cortex_engine::Project;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::api::{ApiError, ApiResult, AppState};

#[derive(Serialize)]
pub struct Node {
    name: String,
    path: String,
    kind: &'static str,
    children: Option<Vec<Node>>,
}

pub async fn tree(State(state): State<Arc<AppState>>) -> ApiResult<Json<Vec<Node>>> {
    let nodes = build_tree(&state.root, &state.root, 0)
        .map_err(|error| ApiError::internal(error.to_string()))?;
    Ok(Json(nodes))
}

fn build_tree(root: &Path, dir: &Path, depth: usize) -> std::io::Result<Vec<Node>> {
    if depth > 16 {
        return Ok(Vec::new());
    }
    let mut entries = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || matches!(name.as_str(), "target" | "node_modules" | "dist") {
            continue;
        }
        let path = entry.path();
        let relative = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        if path.is_dir() {
            entries.push(Node {
                name,
                path: relative,
                kind: "dir",
                children: Some(build_tree(root, &path, depth + 1)?),
            });
        } else {
            entries.push(Node {
                name,
                path: relative,
                kind: "file",
                children: None,
            });
        }
    }
    entries.sort_by(|left, right| {
        let left_key = (left.kind != "dir", left.name.to_lowercase());
        let right_key = (right.kind != "dir", right.name.to_lowercase());
        left_key.cmp(&right_key)
    });
    Ok(entries)
}

pub fn safe_path(root: &Path, relative: &str) -> ApiResult<PathBuf> {
    let relative = relative.trim();
    if relative.is_empty() {
        return Err(ApiError::bad("path is required"));
    }
    let path = Path::new(relative);
    if path.is_absolute()
        || path.components().any(|component| {
            matches!(
                component,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return Err(ApiError::bad("path must stay inside the project"));
    }
    let root = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let path = root.join(path);
    let mut ancestor = path.as_path();
    while !ancestor.exists() {
        ancestor = ancestor
            .parent()
            .ok_or_else(|| ApiError::bad("path must stay inside the project"))?;
    }
    let canonical = fs::canonicalize(ancestor)
        .map_err(|error| ApiError::bad(format!("cannot resolve path: {error}")))?;
    if !canonical.starts_with(&root) {
        return Err(ApiError::bad("path must stay inside the project"));
    }
    if fs::symlink_metadata(&path).is_ok() {
        let canonical = fs::canonicalize(&path)
            .map_err(|error| ApiError::bad(format!("cannot resolve path: {error}")))?;
        if !canonical.starts_with(&root) {
            return Err(ApiError::bad("path must stay inside the project"));
        }
    }
    Ok(path)
}

#[derive(Deserialize)]
pub struct FileQuery {
    path: String,
}

#[derive(Serialize)]
pub struct FileResponse {
    path: String,
    content: String,
}

pub async fn read_file(
    State(state): State<Arc<AppState>>,
    Query(query): Query<FileQuery>,
) -> ApiResult<Json<FileResponse>> {
    let path = safe_path(&state.root, &query.path)?;
    let content = fs::read_to_string(&path)
        .map_err(|error| ApiError::bad(format!("cannot read {}: {error}", query.path)))?;
    Ok(Json(FileResponse {
        path: query.path,
        content,
    }))
}

#[derive(Deserialize)]
pub struct WriteFileRequest {
    path: String,
    content: String,
}

pub async fn write_file(
    State(state): State<Arc<AppState>>,
    Json(request): Json<WriteFileRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let path = safe_path(&state.root, &request.path)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| ApiError::internal(error.to_string()))?;
    }
    fs::write(&path, request.content).map_err(|error| ApiError::internal(error.to_string()))?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn delete_file(
    State(state): State<Arc<AppState>>,
    Query(query): Query<FileQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let path = safe_path(&state.root, &query.path)?;
    if path == state.root {
        return Err(ApiError::bad("cannot delete the project root"));
    }
    if path.is_dir() {
        fs::remove_dir_all(&path).map_err(|error| ApiError::internal(error.to_string()))?;
    } else {
        fs::remove_file(&path).map_err(|error| ApiError::internal(error.to_string()))?;
    }
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
pub struct CreateFileRequest {
    path: String,
    kind: Option<String>,
}

pub async fn create_file(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateFileRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let path = safe_path(&state.root, &request.path)?;
    if request.kind.as_deref() == Some("dir") {
        fs::create_dir_all(&path).map_err(|error| ApiError::internal(error.to_string()))?;
    } else {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|error| ApiError::internal(error.to_string()))?;
        }
        if path.exists() {
            return Err(ApiError::bad("file already exists"));
        }
        fs::write(&path, "").map_err(|error| ApiError::internal(error.to_string()))?;
    }
    Ok(Json(json!({ "ok": true })))
}

pub async fn read_manifest(
    State(state): State<Arc<AppState>>,
) -> ApiResult<Json<serde_json::Value>> {
    let project =
        Project::open(&state.root).map_err(|error| ApiError::internal(error.to_string()))?;
    let content = project
        .manifest_text()
        .map_err(|error| ApiError::internal(error.to_string()))?;
    Ok(Json(json!({
        "path": "cortex.toml",
        "content": content,
        "manifest": {
            "name": project.manifest().name,
            "version": project.manifest().version,
            "entry": project.manifest().entry,
            "dependencies": project.dependencies(),
        }
    })))
}

#[derive(Deserialize)]
pub struct ManifestRequest {
    content: String,
}

pub async fn write_manifest(
    State(state): State<Arc<AppState>>,
    Json(request): Json<ManifestRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let mut project =
        Project::open(&state.root).map_err(|error| ApiError::internal(error.to_string()))?;
    project
        .save_manifest_text(&request.content)
        .map_err(|error| ApiError::bad(error.to_string()))?;
    Ok(Json(json!({ "ok": true })))
}


#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn safe_path_rejects_parent_components() {
        let dir = TempDir::new().unwrap();
        assert!(safe_path(dir.path(), "../escape.cortex").is_err());
        assert!(safe_path(dir.path(), "/etc/passwd").is_err());
    }

    #[cfg(unix)]
    #[test]
    fn safe_path_rejects_symlinks_outside_the_project() {
        use std::os::unix::fs::symlink;
        let dir = TempDir::new().unwrap();
        let outside = dir.path().parent().unwrap().join("outside-ide.cortex");
        fs::write(
            &outside, "secret
",
        )
        .unwrap();
        symlink(&outside, dir.path().join("link.cortex")).unwrap();
        assert!(safe_path(dir.path(), "link.cortex").is_err());
        let _ = fs::remove_file(outside);
    }

    #[cfg(unix)]
    #[test]
    fn safe_path_rejects_new_files_under_symlinked_directories() {
        use std::os::unix::fs::symlink;
        let dir = TempDir::new().unwrap();
        let outside = dir.path().parent().unwrap().join("outside-dir-ide");
        fs::create_dir_all(&outside).unwrap();
        symlink(&outside, dir.path().join("linked")).unwrap();
        assert!(safe_path(dir.path(), "linked/new.cortex").is_err());
        let _ = fs::remove_dir_all(outside);
    }
}
