//! HTTP API routes over the shared pipeline payload.

use axum::{extract::State, routing::get, Json, Router};
use serde_json::{json, Value};

use crate::{static_files, SharedPayload};

pub fn router(dev: bool, payload: SharedPayload) -> Router {
    let mut app = Router::new()
        .route("/api/health", get(health))
        .route("/api/dashboard", get(dashboard))
        .with_state(payload);
    if !dev {
        app = app.fallback(static_files::serve_asset);
    }
    app
}

/// Liveness + pipeline metadata.
async fn health(State(payload): State<SharedPayload>) -> Json<Value> {
    let p = payload.read();
    let meta = &p["meta"];
    Json(json!({
        "status": "ok",
        "version": engine::VERSION,
        "data_start": meta["data_start"],
        "data_end": meta["data_end"],
        "months": meta["months"],
    }))
}

/// The full dashboard payload (same shape as dashboard_data.json).
async fn dashboard(State(payload): State<SharedPayload>) -> Json<Value> {
    let p = payload.read();
    Json(p.clone())
}
