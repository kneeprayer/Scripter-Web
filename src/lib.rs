//! Standalone Scripter web application router & STT/translation engine.

pub mod loopback;
pub mod stt;
pub mod translate;

use std::path::PathBuf;

use axum::Json;
use axum::Router;
use axum::http::{HeaderValue, header};
use axum::response::IntoResponse;
use axum::routing::get;
use serde_json::json;

pub fn router() -> Router {
    Router::new()
        .route(
            "/",
            get(|| async { asset("text/html; charset=utf-8", include_str!("../ui/index.html")) }),
        )
        .route(
            "/style.css",
            get(|| async { asset("text/css; charset=utf-8", include_str!("../ui/style.css")) }),
        )
        .route(
            "/app.js",
            get(|| async { asset("text/javascript; charset=utf-8", include_str!("../ui/app.js")) }),
        )
        .route(
            "/worklet.js",
            get(|| async { asset("text/javascript; charset=utf-8", include_str!("../ui/worklet.js")) }),
        )
        .route("/api/models", get(list_models))
        .route("/api/stt-models", get(list_stt_models))
        .route("/api/loopback-devices", get(list_loopback_devices_endpoint))
        .route("/api/ws", get(stt::ws))
        .route("/health", get(|| async { Json(json!({ "status": "ok" })) }))
}

async fn list_loopback_devices_endpoint() -> impl IntoResponse {
    Json(json!({ "devices": loopback::list_loopback_devices() }))
}

async fn list_models() -> impl IntoResponse {
    match translate::list_models().await {
        Ok(models) => Json(json!({ "models": models })),
        Err(err) => Json(json!({ "models": [], "error": err })),
    }
}

async fn list_stt_models() -> impl IntoResponse {
    let models = stt::list_stt_models();
    let active = stt::active_stt_model_name().await;
    Json(json!({ "models": models, "active": active }))
}

fn asset(content_type: &'static str, body: &'static str) -> impl IntoResponse {
    (
        [
            (header::CONTENT_TYPE, HeaderValue::from_static(content_type)),
            (header::CACHE_CONTROL, HeaderValue::from_static("no-store")),
        ],
        body,
    )
}

pub(crate) fn whisper_models_dir() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    Some(PathBuf::from(home).join("local_llm/models/whisper"))
}

pub(crate) fn default_whisper_model() -> Option<PathBuf> {
    if let Ok(path) = std::env::var("SCRIPTER_WHISPER_MODEL") {
        let p = PathBuf::from(path);
        if p.exists() {
            return Some(p);
        }
    }
    let dir = whisper_models_dir()?;
    let preferred = dir.join("ggml-large-v3-turbo-q5_0.bin");
    if preferred.exists() {
        return Some(preferred);
    }
    std::fs::read_dir(&dir)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .find(|p| p.extension().and_then(|s| s.to_str()) == Some("bin"))
}
