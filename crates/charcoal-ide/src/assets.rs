use axum::http::{StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};

pub struct Asset {
    pub path: &'static str,
    pub bytes: &'static [u8],
    pub content_type: &'static str,
}

include!(concat!(env!("OUT_DIR"), "/assets.rs"));

pub async fn serve(uri: Uri) -> Response {
    let requested = uri.path().trim_start_matches('/');
    let requested = if requested.is_empty() {
        "index.html"
    } else {
        requested
    };
    let asset = ASSETS
        .iter()
        .find(|asset| asset.path == requested)
        .or_else(|| ASSETS.iter().find(|asset| asset.path == "index.html"));
    match asset {
        Some(asset) => ([(header::CONTENT_TYPE, asset.content_type)], asset.bytes).into_response(),
        None => (
            StatusCode::SERVICE_UNAVAILABLE,
            "CharCoal Studio assets were not built. Run `npm --prefix ide run build`.",
        )
            .into_response(),
    }
}
