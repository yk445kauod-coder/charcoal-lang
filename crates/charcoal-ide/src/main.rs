mod ai;
mod api;
mod ecosystem;
mod files;
mod packages;

use std::fs;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::Router;
use axum::routing::{get, post};
use charcoal_engine::Project;
use tower_http::cors::CorsLayer;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::trace::TraceLayer;

use api::AppState;

#[tokio::main]
async fn main() {
    let root = std::env::var("CHARCOAL_IDE_PROJECT")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("examples/ide-project"));
    if let Err(error) = ensure_project(&root) {
        eprintln!(
            "charcoal-ide: cannot prepare project {}: {error}",
            root.display()
        );
        std::process::exit(1);
    }
    let root = fs::canonicalize(&root).unwrap_or(root);
    let dist = std::env::var("CHARCOAL_IDE_DIST")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("ide/dist"));
    let index = dist.join("index.html");
    let state = Arc::new(AppState {
        root: root.clone(),
        client: reqwest::Client::new(),
    });

    let app = Router::new()
        .route("/api/health", get(api::health))
        .route("/api/tree", get(files::tree))
        .route(
            "/api/file",
            get(files::read_file)
                .put(files::write_file)
                .delete(files::delete_file),
        )
        .route("/api/file/create", post(files::create_file))
        .route(
            "/api/manifest",
            get(files::read_manifest).put(files::write_manifest),
        )
        .route("/api/run", post(api::run))
        .route("/api/check", post(api::check))
        .route("/api/packages", get(packages::list))
        .route("/api/packages/install", post(packages::install))
        .route("/api/packages/remove", post(packages::remove))
        .route("/api/frameworks", get(ecosystem::list_frameworks))
        .route("/api/plugins", get(ecosystem::list_plugins))
        .route("/api/plugins/add", post(ecosystem::add_plugin))
        .route("/api/plugins/remove", post(ecosystem::remove_plugin))
        .route("/api/ai/models", get(ai::models))
        .route("/api/ai/chat", post(ai::chat))
        .with_state(state)
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http())
        .fallback_service(ServeDir::new(&dist).not_found_service(ServeFile::new(index)));

    let port: u16 = std::env::var("CHARCOAL_IDE_PORT")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(12001);
    let address = SocketAddr::from(([0, 0, 0, 0], port));
    let listener = tokio::net::TcpListener::bind(address)
        .await
        .expect("bind IDE server");
    println!(
        "CharCoal Studio API on http://{address} (project {})",
        root.display()
    );
    axum::serve(listener, app).await.expect("serve IDE");
}

fn ensure_project(root: &Path) -> Result<(), Box<dyn std::error::Error>> {
    if root.join("charcoal.toml").is_file() {
        return Ok(());
    }
    Project::create(root, "charcoal-studio-demo")?;
    fs::create_dir_all(root.join("tests"))?;
    fs::write(
        root.join("main.coal"),
        "show \"Hello from CharCoal Studio!\"\n\nfunc greet name {\n  show \"Welcome, \" + name\n}\n\ngreet(\"Youssef\")\n",
    )?;
    fs::write(
        root.join("tests/demo_test.coal"),
        "assert_eq(1 + 1, 2)\nassert(2 * 3 is 6)\n",
    )?;
    Ok(())
}
