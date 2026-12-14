//! Embedded React UI (ui/dist) with SPA fallback to index.html.

use axum::{
    http::{header, StatusCode, Uri},
    response::{IntoResponse, Response},
};

#[derive(rust_embed::RustEmbed)]
#[folder = "../../ui/dist"]
struct UiAssets;

/// Serve a built asset by path; unknown non-API paths fall back to
/// index.html so client-side routes work on refresh.
pub async fn serve_asset(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    let path = if path.is_empty() { "index.html" } else { path };

    match UiAssets::get(path) {
        Some(file) => asset_response(path, file.data),
        None => match UiAssets::get("index.html") {
            Some(file) => asset_response("index.html", file.data),
            None => (StatusCode::NOT_FOUND, "UI not built — run `npm run build` in ui/")
                .into_response(),
        },
    }
}

fn asset_response(path: &str, data: std::borrow::Cow<'static, [u8]>) -> Response {
    (
        [(header::CONTENT_TYPE, mime_for(path))],
        data.into_owned(),
    )
        .into_response()
}

fn mime_for(path: &str) -> &'static str {
    match path.rsplit('.').next() {
        Some("html") => "text/html; charset=utf-8",
        Some("js") | Some("mjs") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("json") | Some("map") => "application/json",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("ico") => "image/x-icon",
        Some("woff") => "font/woff",
        Some("woff2") => "font/woff2",
        Some("txt") => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}
