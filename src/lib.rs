//! Standalone Scripter web application router & STT/translation engine.

pub mod loopback;
pub mod stt;
pub mod translate;

use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use axum::Json;
use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::IntoResponse;
use axum::routing::{get, post};
use serde_json::json;

const API_RATE_WINDOW: Duration = Duration::from_secs(10);
const API_RATE_MAX_REQUESTS: usize = 40;

static API_RATE_BUCKETS: LazyLock<Mutex<Vec<Instant>>> = LazyLock::new(|| Mutex::new(Vec::new()));

pub(crate) fn check_host_guard(headers: &HeaderMap) -> Result<(), (StatusCode, &'static str)> {
    // Reject DNS rebinding attempts via non-loopback Host headers
    if let Some(host) = headers.get(header::HOST) {
        let ok = host.to_str().ok().is_some_and(stt::is_allowed_host);
        if !ok {
            return Err((StatusCode::FORBIDDEN, "Forbidden Host header"));
        }
    }
    Ok(())
}

fn check_api_guard(headers: &HeaderMap) -> Result<(), (StatusCode, &'static str)> {
    check_host_guard(headers)?;
    // Simple sliding-window rate limit for local discovery endpoints
    let now = Instant::now();
    let mut hits = API_RATE_BUCKETS.lock().unwrap_or_else(|e| e.into_inner());
    hits.retain(|t| now.duration_since(*t) < API_RATE_WINDOW);
    if hits.len() >= API_RATE_MAX_REQUESTS {
        return Err((StatusCode::TOO_MANY_REQUESTS, "Too many requests"));
    }
    hits.push(now);
    Ok(())
}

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
        .route("/api/stt", post(stt::transcribe_http).layer(DefaultBodyLimit::max(16 * 1024 * 1024)))
        .route("/api/stt/file", post(stt::transcribe_file).layer(DefaultBodyLimit::max(16 * 1024 * 1024)))
        .route("/api/live/start", post(stt::live_start))
        .route("/api/live/{id}/events", get(stt::live_events))
        .route("/api/live/{id}/config", post(stt::live_config))
        .route("/api/live/{id}/pcm", post(stt::live_pcm).layer(DefaultBodyLimit::max(2 * 1024 * 1024)))
        .route("/api/live/{id}/stop", post(stt::live_stop))
        .route("/api/ws", get(stt::ws))
        .route("/health", get(|| async { Json(json!({ "status": "ok" })) }))
}

pub async fn shutdown() {
    stt::shutdown_workers().await;
    translate::shutdown_worker().await;
}

async fn list_loopback_devices_endpoint(headers: HeaderMap) -> impl IntoResponse {
    if let Err(err) = check_api_guard(&headers) {
        return err.into_response();
    }
    let devices = tokio::task::spawn_blocking(loopback::list_loopback_devices)
        .await
        .unwrap_or_default();
    json_with_security_headers(json!({ "devices": devices })).into_response()
}

async fn list_models(headers: HeaderMap) -> impl IntoResponse {
    if let Err(err) = check_api_guard(&headers) {
        return err.into_response();
    }
    match tokio::task::spawn_blocking(translate::discover_local_models).await {
        Ok(models) => {
            let ids: Vec<String> = models.into_iter().map(|m| m.id).collect();
            json_with_security_headers(json!({ "models": ids })).into_response()
        }
        Err(_) => json_with_security_headers(json!({ "models": [] })).into_response(),
    }
}

async fn list_stt_models(headers: HeaderMap) -> impl IntoResponse {
    if let Err(err) = check_api_guard(&headers) {
        return err.into_response();
    }
    let models = tokio::task::spawn_blocking(stt::list_stt_models)
        .await
        .unwrap_or_default();
    let active = stt::active_stt_model_name().await;
    json_with_security_headers(json!({ "models": models, "active": active })).into_response()
}

fn json_with_security_headers(val: serde_json::Value) -> impl IntoResponse {
    (
        [
            (header::CACHE_CONTROL, HeaderValue::from_static("no-store")),
            (
                header::X_CONTENT_TYPE_OPTIONS,
                HeaderValue::from_static("nosniff"),
            ),
            (header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY")),
            (
                header::REFERRER_POLICY,
                HeaderValue::from_static("no-referrer"),
            ),
        ],
        Json(val),
    )
}

fn asset(content_type: &'static str, body: &'static str) -> impl IntoResponse {
    (
        [
            (header::CONTENT_TYPE, HeaderValue::from_static(content_type)),
            (header::CACHE_CONTROL, HeaderValue::from_static("no-store")),
            (
                header::X_CONTENT_TYPE_OPTIONS,
                HeaderValue::from_static("nosniff"),
            ),
            (header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY")),
            (
                header::REFERRER_POLICY,
                HeaderValue::from_static("no-referrer"),
            ),
            (
                header::CONTENT_SECURITY_POLICY,
                HeaderValue::from_static(
                    "default-src 'self'; script-src 'self'; style-src 'self'; connect-src 'self' ws: wss:; img-src 'self' data:; object-src 'none'; frame-ancestors 'none'; base-uri 'self'",
                ),
            ),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_guard_blocks_dns_rebinding_hosts() {
        let mut ok_headers = HeaderMap::new();
        ok_headers.insert(header::HOST, HeaderValue::from_static("127.0.0.1:3100"));
        assert!(check_api_guard(&ok_headers).is_ok());

        let mut bad_headers = HeaderMap::new();
        bad_headers.insert(header::HOST, HeaderValue::from_static("evil.example.com:3100"));
        assert_eq!(
            check_api_guard(&bad_headers).unwrap_err().0,
            StatusCode::FORBIDDEN
        );
    }
}
