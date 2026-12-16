mod ai;
mod api;
mod assets;
mod build;
mod ecosystem;
mod files;
mod packages;

use std::fs;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicU32;

use axum::Router;
use axum::http::{HeaderValue, Method, header};
use axum::middleware;
use axum::routing::{get, post};
use cortex_engine::Project;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::trace::TraceLayer;

use api::AppState;

#[tokio::main]
async fn main() {
    let root = std::env::var("CORTEX_IDE_PROJECT")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("examples/ide-project"));
    if let Err(error) = ensure_project(&root) {
        eprintln!(
            "cortex-ide: cannot prepare project {}: {error}",
            root.display()
        );
        std::process::exit(1);
    }
    let root = fs::canonicalize(&root).unwrap_or(root);
    let state = Arc::new(AppState {
        root: root.clone(),
        client: reqwest::Client::new(),
        token: api::session_token(),
        running: Arc::new(AtomicU32::new(0)),
        run_timeout: std::time::Duration::from_secs(10),
    });

    let app = Router::new()
        .route("/api/health", get(api::health))
        .route("/api/token", get(api::token))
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
        .route("/api/build/targets", get(build::list_targets))
        .route("/api/build", post(build::build))
        .route("/api/run", post(api::run))
        .route("/api/run/stop", post(api::stop))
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
        .with_state(state.clone())
        .layer(TraceLayer::new_for_http())
        .layer(middleware::from_fn_with_state(
            state.clone(),
            api::authorize,
        ))
        .fallback(get(assets::serve));
    let cors = std::env::var("CORTEX_IDE_ORIGINS")
        .ok()
        .and_then(|origins| {
            let values: Vec<HeaderValue> = origins
                .split(',')
                .filter_map(|origin| origin.trim().parse().ok())
                .collect();
            if values.is_empty() {
                None
            } else {
                Some(
                    CorsLayer::new()
                        .allow_origin(AllowOrigin::list(values))
                        .allow_methods([Method::GET, Method::POST, Method::PUT, Method::DELETE])
                        .allow_headers([
                            header::CONTENT_TYPE,
                            axum::http::HeaderName::from_static("x-cortex-token"),
                        ]),
                )
            }
        });
    let app = if let Some(cors) = cors {
        app.layer(cors)
    } else {
        app
    };

    let port: u16 = std::env::var("CORTEX_IDE_PORT")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(12001);
    let host = std::env::var("CORTEX_IDE_HOST")
        .ok()
        .and_then(|value| value.parse::<IpAddr>().ok())
        .unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST));
    let address = SocketAddr::new(host, port);
    let listener = match tokio::net::TcpListener::bind(address).await {
        Ok(listener) => listener,
        Err(error) => {
            eprintln!("cortex-ide: cannot bind {address}: {error}");
            std::process::exit(1);
        }
    };
    println!(
        "Cortex IDE API on http://{address} (project {})",
        root.display()
    );
    if let Err(error) = axum::serve(listener, app).await {
        eprintln!("cortex-ide: server failed: {error}");
        std::process::exit(1);
    }
}

fn ensure_project(root: &Path) -> Result<(), Box<dyn std::error::Error>> {
    if root.join("cortex.toml").is_file() {
        return Ok(());
    }
    Project::create(root, "cortex-demo")?;
    fs::create_dir_all(root.join("tests"))?;
    fs::write(
        root.join("main.cortex"),
        "show \"Hello from Cortex!\"\n\nfunc greet name {\n  show \"Welcome, \" + name\n}\n\ngreet(\"Youssef\")\n",
    )?;
    fs::write(
        root.join("tests/demo_test.cortex"),
        "assert_eq(1 + 1, 2)\nassert(2 * 3 is 6)\n",
    )?;
    Ok(())
}
