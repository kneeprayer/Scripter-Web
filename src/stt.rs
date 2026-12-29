//! Dedicated in-process Metal GPU Whisper (`whisper-rs`) + stdio-pipe Parakeet MLX STT for `scripter-web` (ZERO shared HTTP servers).

use std::collections::{HashMap, VecDeque};
use std::convert::Infallible;
use std::path::PathBuf;
use std::pin::Pin;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, mpsc};
use std::task::{Context, Poll};
use std::time::Duration;

use axum::Json;
use axum::body::{Body, Bytes};
use axum::extract::Path;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use futures_core::Stream;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};
use tokio::sync::Mutex;
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

use crate::loopback::{LoopbackCapture, mix_pcm_chunks};
use crate::translate::{pick_default_model, resolve_auto_target, translate_text};
use crate::{default_whisper_model, whisper_models_dir};

const SAMPLE_RATE: u32 = 16_000;
const BYTES_PER_SAMPLE: usize = 2;

const VAD_MIN_RMS_THRESHOLD: f32 = 0.014;
const VAD_PEAK_MIN_RMS: f32 = 0.018;
const VAD_MIN_VOICED_CHUNKS: u32 = 2;
const PRE_ROLL_CHUNKS: usize = 3; // ~300ms
const SILENCE_HANGOVER_MS: u64 = 600;
const MIN_UTTERANCE_MS: u64 = 350;
const MAX_UTTERANCE_MS: u64 = 18_000;
const INTERIM_INTERVAL_MS: u64 = 750;
const WORKER_INIT_TIMEOUT_SECS: u64 = 120;
const WORKER_REQ_TIMEOUT_SECS: u64 = 30;
const MAX_WS_SESSIONS: usize = 4;
const MAX_WS_FRAME_BYTES: usize = 64 * 1024;
const MAX_CONFIG_STR_LEN: usize = 256;
pub const PARAKEET_MODEL_ID: &str = "parakeet-tdt-0.6b-v2";

const PARAKEET_PIPE_PY: &str = r#"
import json, os, sys, warnings
warnings.filterwarnings("ignore")

# Isolate JSON protocol on duplicated stdout FD so stray library prints go to stderr
_proto_out = os.fdopen(os.dup(1), "w", buffering=1, encoding="utf-8")
sys.stdout = sys.stderr

def emit(obj):
    _proto_out.write(json.dumps(obj, ensure_ascii=False) + "\n")
    _proto_out.flush()

from parakeet_mlx import from_pretrained

repo = os.environ.get("SCRIPTER_PARAKEET_REPO", "mlx-community/parakeet-tdt-0.6b-v2")
try:
    model = from_pretrained(repo)
    emit({"ready": True})
except Exception as exc:
    emit({"ready": False, "error": str(exc)})
    sys.exit(1)

for raw in sys.stdin:
    raw = raw.strip()
    if not raw:
        continue
    try:
        req = json.loads(raw)
        wav = req.get("wav") or ""
        if not wav or not os.path.exists(wav):
            emit({"text": ""})
            continue
        res = model.transcribe(wav)
        raw_text = getattr(res, "text", None)
        if raw_text is None:
            raw_text = "" if res is None else str(res)
        emit({"text": str(raw_text).strip()})
    except Exception as exc:
        emit({"error": str(exc)})
"#;

static TEMP_SEQ: AtomicU64 = AtomicU64::new(1);
static ACTIVE_WS_SESSIONS: AtomicUsize = AtomicUsize::new(0);

struct WsSessionGuard;

impl WsSessionGuard {
    fn try_acquire() -> Option<Self> {
        let mut cur = ACTIVE_WS_SESSIONS.load(Ordering::SeqCst);
        while cur < MAX_WS_SESSIONS {
            match ACTIVE_WS_SESSIONS.compare_exchange(
                cur,
                cur + 1,
                Ordering::SeqCst,
                Ordering::SeqCst,
            ) {
                Ok(_) => return Some(Self),
                Err(next) => cur = next,
            }
        }
        None
    }
}

impl Drop for WsSessionGuard {
    fn drop(&mut self) {
        ACTIVE_WS_SESSIONS.fetch_sub(1, Ordering::SeqCst);
    }
}

struct WhisperHolder {
    model_name: String,
    ctx: Arc<std::sync::Mutex<WhisperContext>>,
}

struct ParakeetPipe {
    _child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

static WHISPER_HOLDER: LazyLock<Mutex<Option<WhisperHolder>>> = LazyLock::new(|| Mutex::new(None));
static PARAKEET_PIPE: LazyLock<Mutex<Option<ParakeetPipe>>> = LazyLock::new(|| Mutex::new(None));
static LIVE_SEQ: AtomicU64 = AtomicU64::new(1);
static LIVE_SESSIONS: LazyLock<std::sync::Mutex<HashMap<String, LiveSession>>> =
    LazyLock::new(|| std::sync::Mutex::new(HashMap::new()));

struct LiveSession {
    cmd_tx: tokio::sync::mpsc::Sender<LiveCmd>,
    event_rx: Option<tokio::sync::mpsc::Receiver<String>>,
}

enum LiveCmd {
    Config(LiveConfigReq),
    Pcm(Vec<u8>),
    Stop,
}

#[derive(Deserialize, Default, Clone)]
pub struct LiveConfigReq {
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    stt_model: Option<String>,
    #[serde(default)]
    stt_lang: Option<String>,
    #[serde(default)]
    target_lang: Option<String>,
    #[serde(default)]
    translate_enabled: Option<bool>,
    #[serde(default)]
    audio_source: Option<String>,
    #[serde(default)]
    loopback_device: Option<String>,
}

#[derive(Clone)]
enum SttBackend {
    Whisper(Arc<std::sync::Mutex<WhisperContext>>),
    Parakeet,
}

#[derive(Clone)]
struct SessionConfig {
    model: String,
    stt_model: String,
    stt_lang: String,
    target_lang: String,
    translate_enabled: bool,
    audio_source: String,
    loopback_device: String,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Control {
    Config {
        model: Option<String>,
        stt_model: Option<String>,
        stt_lang: Option<String>,
        target_lang: Option<String>,
        translate_enabled: Option<bool>,
        audio_source: Option<String>,
        loopback_device: Option<String>,
    },
    Flush,
}

fn parakeet_python_path() -> Option<PathBuf> {
    let base = if let Ok(dir) = std::env::var("SCRIPTER_PARAKEET_DIR") {
        PathBuf::from(dir)
    } else {
        let home = std::env::var_os("HOME")?;
        PathBuf::from(home).join("rea-handson/scripter")
    };
    let py = base.join("parakeet-venv/bin/python");
    py.exists().then_some(py)
}

pub fn list_stt_models() -> Vec<Value> {
    let mut names = Vec::new();
    if let Some(dir) = whisper_models_dir()
        && let Ok(entries) = std::fs::read_dir(dir)
    {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.extension().and_then(|s| s.to_str()) == Some("bin")
                && let Some(name) = p.file_name().and_then(|s| s.to_str())
            {
                names.push(name.to_owned());
            }
        }
    }
    if let Some(def) = default_whisper_model()
        && let Some(name) = def.file_name().and_then(|s| s.to_str())
        && !names.iter().any(|n| n == name)
    {
        names.push(name.to_owned());
    }
    names.sort();

    let mut out: Vec<Value> = names
        .into_iter()
        .map(|name| {
            let lower = name.to_ascii_lowercase();
            let en_only = lower.contains("distil") || lower.contains(".en");
            json!({
                "id": name,
                "label": name,
                "backend": "whisper",
                "english_only": en_only,
            })
        })
        .collect();

    if parakeet_python_path().is_some() {
        out.push(json!({
            "id": PARAKEET_MODEL_ID,
            "label": "Parakeet-TDT-0.6B-v2",
            "backend": "parakeet",
            "english_only": true,
        }));
    }
    out
}

pub async fn shutdown_workers() {
    {
        let mut sessions = LIVE_SESSIONS.lock().unwrap_or_else(|e| e.into_inner());
        sessions.clear();
    }
    if let Some(mut pipe) = PARAKEET_PIPE.lock().await.take() {
        let _ = pipe._child.kill().await;
    }
    let _ = WHISPER_HOLDER.lock().await.take();
}

pub async fn active_stt_model_name() -> String {
    let holder = WHISPER_HOLDER.lock().await;
    if let Some(ref h) = *holder {
        return h.model_name.clone();
    }
    default_whisper_model()
        .and_then(|p| p.file_name().and_then(|s| s.to_str()).map(str::to_owned))
        .unwrap_or_default()
}

fn resolve_whisper_model_path(requested: &str) -> Result<(String, PathBuf), String> {
    if !requested.trim().is_empty()
        && !requested.contains('/')
        && !requested.contains('\\')
        && requested.ends_with(".bin")
        && let Some(dir) = whisper_models_dir()
    {
        let p = dir.join(requested);
        if p.exists() {
            return Ok((requested.to_owned(), p));
        }
    }
    let p = default_whisper_model()
        .ok_or_else(|| "Whisper 모델(.bin)을 찾을 수 없습니다".to_owned())?;
    let name = p
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("default.bin")
        .to_owned();
    Ok((name, p))
}

pub fn is_allowed_host(host_header: &str) -> bool {
    let h = host_header.trim();
    let host = if let Some(bracketed) = h.strip_prefix('[') {
        bracketed.split(']').next().unwrap_or("")
    } else {
        h.split(':').next().unwrap_or("")
    };
    matches!(host, "127.0.0.1" | "localhost" | "::1")
}

pub fn is_allowed_origin(origin: &str) -> bool {
    let trimmed = origin.trim();
    let Some(rest) = trimmed
        .strip_prefix("http://")
        .or_else(|| trimmed.strip_prefix("https://"))
    else {
        return false;
    };
    let host_port = rest.split('/').next().unwrap_or("");
    is_allowed_host(host_port)
}

#[derive(Deserialize)]
pub struct HttpSttRequest {
    pcm_b64: String,
    #[serde(default = "default_lang")]
    language: String,
    #[serde(default)]
    stt_model: String,
    #[serde(default)]
    model: String,
    #[serde(default = "default_lang")]
    target_lang: String,
    #[serde(default)]
    translate_enabled: bool,
}

fn default_lang() -> String {
    "auto".to_owned()
}

fn windowed_peak_rms(pcm: &[u8]) -> f32 {
    let chunk_bytes = (SAMPLE_RATE as usize / 10) * BYTES_PER_SAMPLE;
    pcm.chunks(chunk_bytes)
        .map(pcm_rms)
        .fold(0.0_f32, f32::max)
}

async fn run_http_stt_pipeline(
    pcm: &[u8],
    language: &str,
    stt_model: &str,
    llm_model: &str,
    target_lang: &str,
    translate_enabled: bool,
) -> Result<Value, (StatusCode, Json<Value>)> {
    if pcm_duration_ms(pcm.len()) < MIN_UTTERANCE_MS {
        return Ok(json!({ "text": "", "src": "", "dst": "" }));
    }
    let stt_lang = sanitize_lang(language);
    let backend = ensure_backend(stt_model, &stt_lang)
        .await
        .map_err(|e| (StatusCode::SERVICE_UNAVAILABLE, Json(json!({ "error": e }))))?;
    let peak_rms = windowed_peak_rms(pcm).max(pcm_rms(pcm));
    let src = transcribe(&backend, pcm, &stt_lang, peak_rms, 0.004)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e }))))?;
    if src.is_empty() {
        return Ok(json!({ "text": "", "src": "", "dst": "" }));
    }

    let mut dst = String::new();
    let mut warn: Option<String> = None;
    if translate_enabled {
        let target_clean = sanitize_lang(target_lang);
        let effective_target = if target_clean == "auto" {
            resolve_auto_target(&stt_lang, &src)
        } else {
            target_clean.as_str()
        };
        let chosen_model = if !llm_model.trim().is_empty() {
            llm_model.trim().to_owned()
        } else {
            pick_default_model().await.unwrap_or_default()
        };
        if !chosen_model.is_empty() && (stt_lang == "auto" || stt_lang != effective_target) {
            match translate_text(&src, effective_target, &chosen_model).await {
                Ok(t) => dst = t,
                Err(err) => warn = Some(err),
            }
        }
    }
    let mut out = json!({ "text": src, "src": src, "dst": dst });
    if let Some(w) = warn {
        out["warn"] = Value::String(w);
    }
    Ok(out)
}

/// ChatQPT와 동일한 HTTP PCM STT 엔드포인트 (`POST /api/stt`).
/// 16kHz s16le mono PCM base64를 받아 음성인식 및 선택적 번역을 반환한다.
pub async fn transcribe_http(
    headers: HeaderMap,
    Json(req): Json<HttpSttRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    if let Err((code, msg)) = crate::check_host_guard(&headers) {
        return Err((code, Json(json!({ "error": msg }))));
    }
    let pcm = BASE64.decode(&req.pcm_b64).map_err(|_| {
        (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "잘못된 오디오 데이터입니다." })),
        )
    })?;
    let val = run_http_stt_pipeline(
        &pcm,
        &req.language,
        &req.stt_model,
        &req.model,
        &req.target_lang,
        req.translate_enabled,
    )
    .await?;
    Ok(Json(val))
}

#[derive(Deserialize)]
pub struct HttpAudioFileRequest {
    audio_b64: String,
    #[serde(default)]
    name: String,
    #[serde(default = "default_lang")]
    language: String,
    #[serde(default)]
    stt_model: String,
    #[serde(default)]
    model: String,
    #[serde(default = "default_lang")]
    target_lang: String,
    #[serde(default)]
    translate_enabled: bool,
}

/// ChatQPT와 동일한 오디오 파일 STT 엔드포인트 (`POST /api/stt/file`).
pub async fn transcribe_file(
    headers: HeaderMap,
    Json(req): Json<HttpAudioFileRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    if let Err((code, msg)) = crate::check_host_guard(&headers) {
        return Err((code, Json(json!({ "error": msg }))));
    }
    let raw = BASE64.decode(&req.audio_b64).map_err(|_| {
        (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "잘못된 오디오 파일입니다." })),
        )
    })?;
    let ext = std::path::Path::new(&req.name)
        .extension()
        .and_then(|e| e.to_str())
        .filter(|e| !e.is_empty() && e.len() <= 10 && e.chars().all(|c| c.is_ascii_alphanumeric()))
        .unwrap_or("m4a");
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_path = std::env::temp_dir().join(format!(
        "scripter_web_file_{}_{}.{}",
        std::process::id(),
        seq,
        ext
    ));
    {
        let mut opts = tokio::fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            opts.mode(0o600);
        }
        let mut f = opts.open(&tmp_path).await.map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": format!("임시 파일 생성 실패: {e}") })),
            )
        })?;
        f.write_all(&raw).await.map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": format!("임시 파일 쓰기 실패: {e}") })),
            )
        })?;
    }

    let output = Command::new("/opt/homebrew/bin/ffmpeg")
        .args([
            "-y",
            "-i",
            &tmp_path.to_string_lossy(),
            "-ar",
            "16000",
            "-ac",
            "1",
            "-f",
            "s16le",
            "pipe:1",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .await;
    let _ = tokio::fs::remove_file(&tmp_path).await;

    let output = output.map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": format!("ffmpeg 실행 실패: {e}") })),
        )
    })?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": format!("오디오 변환 실패: {}", stderr.lines().last().unwrap_or("unknown")) })),
        ));
    }

    let val = run_http_stt_pipeline(
        &output.stdout,
        &req.language,
        &req.stt_model,
        &req.model,
        &req.target_lang,
        req.translate_enabled,
    )
    .await?;
    Ok(Json(val))
}

struct SseLiveStream {
    id: String,
    rx: tokio::sync::mpsc::Receiver<String>,
}

impl Stream for SseLiveStream {
    type Item = Result<Bytes, Infallible>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        match self.rx.poll_recv(cx) {
            Poll::Ready(Some(line)) => {
                let mut frame = String::with_capacity(line.len() + 10);
                frame.push_str("data: ");
                frame.push_str(&line);
                frame.push_str("\n\n");
                Poll::Ready(Some(Ok(Bytes::from(frame))))
            }
            Poll::Ready(None) => Poll::Ready(None),
            Poll::Pending => Poll::Pending,
        }
    }
}

impl Drop for SseLiveStream {
    fn drop(&mut self) {
        let mut sessions = LIVE_SESSIONS.lock().unwrap_or_else(|e| e.into_inner());
        sessions.remove(&self.id);
    }
}

/// RemotePad의 격리된 sealed 브리지에서 루프백/혼합 라이브 세션을 시작한다.
pub async fn live_start(
    headers: HeaderMap,
    Json(initial_cfg): Json<LiveConfigReq>,
) -> impl IntoResponse {
    if let Err((code, msg)) = crate::check_host_guard(&headers) {
        return (code, Json(json!({ "error": msg }))).into_response();
    }
    let Some(guard) = WsSessionGuard::try_acquire() else {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({ "error": "활성 세션이 너무 많습니다." })),
        )
            .into_response();
    };
    let id = format!("s{}-{}", std::process::id(), LIVE_SEQ.fetch_add(1, Ordering::Relaxed));
    let (cmd_tx, cmd_rx) = tokio::sync::mpsc::channel::<LiveCmd>(64);
    let (ev_tx, ev_rx) = tokio::sync::mpsc::channel::<String>(64);
    {
        let mut sessions = LIVE_SESSIONS.lock().unwrap_or_else(|e| e.into_inner());
        sessions.insert(
            id.clone(),
            LiveSession {
                cmd_tx: cmd_tx.clone(),
                event_rx: Some(ev_rx),
            },
        );
    }
    let id_bg = id.clone();
    tokio::spawn(async move {
        let _guard = guard;
        run_live_session(id_bg, initial_cfg, cmd_rx, ev_tx).await;
    });
    (StatusCode::OK, Json(json!({ "id": id }))).into_response()
}

pub async fn live_events(headers: HeaderMap, Path(id): Path<String>) -> Response {
    if let Err((code, msg)) = crate::check_host_guard(&headers) {
        return (code, msg).into_response();
    }
    let rx = {
        let mut sessions = LIVE_SESSIONS.lock().unwrap_or_else(|e| e.into_inner());
        sessions.get_mut(&id).and_then(|s| s.event_rx.take())
    };
    let Some(rx) = rx else {
        return (StatusCode::NOT_FOUND, "세션을 찾을 수 없습니다").into_response();
    };
    let stream = SseLiveStream { id, rx };
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, HeaderValue::from_static("text/event-stream; charset=utf-8"))
        .header(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"))
        .body(Body::from_stream(stream))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

pub async fn live_config(
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(cfg): Json<LiveConfigReq>,
) -> impl IntoResponse {
    if let Err((code, msg)) = crate::check_host_guard(&headers) {
        return (code, Json(json!({ "error": msg }))).into_response();
    }
    let tx = {
        let sessions = LIVE_SESSIONS.lock().unwrap_or_else(|e| e.into_inner());
        sessions.get(&id).map(|s| s.cmd_tx.clone())
    };
    let Some(tx) = tx else {
        return (StatusCode::NOT_FOUND, Json(json!({ "error": "세션을 찾을 수 없습니다" }))).into_response();
    };
    let _ = tx.send(LiveCmd::Config(cfg)).await;
    (StatusCode::OK, Json(json!({ "ok": true }))).into_response()
}

#[derive(Deserialize)]
pub struct LivePcmReq {
    pcm_b64: String,
}

pub async fn live_pcm(
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(req): Json<LivePcmReq>,
) -> impl IntoResponse {
    if let Err((code, msg)) = crate::check_host_guard(&headers) {
        return (code, Json(json!({ "error": msg }))).into_response();
    }
    let Ok(pcm) = BASE64.decode(&req.pcm_b64) else {
        return (StatusCode::BAD_REQUEST, Json(json!({ "error": "잘못된 PCM 데이터" }))).into_response();
    };
    let tx = {
        let sessions = LIVE_SESSIONS.lock().unwrap_or_else(|e| e.into_inner());
        sessions.get(&id).map(|s| s.cmd_tx.clone())
    };
    let Some(tx) = tx else {
        return (StatusCode::NOT_FOUND, Json(json!({ "error": "세션을 찾을 수 없습니다" }))).into_response();
    };
    let _ = tx.try_send(LiveCmd::Pcm(pcm));
    (StatusCode::OK, Json(json!({ "ok": true }))).into_response()
}

pub async fn live_stop(headers: HeaderMap, Path(id): Path<String>) -> impl IntoResponse {
    if let Err((code, msg)) = crate::check_host_guard(&headers) {
        return (code, Json(json!({ "error": msg }))).into_response();
    }
    let tx = {
        let mut sessions = LIVE_SESSIONS.lock().unwrap_or_else(|e| e.into_inner());
        sessions.remove(&id).map(|s| s.cmd_tx)
    };
    if let Some(tx) = tx {
        let _ = tx.try_send(LiveCmd::Stop);
    }
    (StatusCode::OK, Json(json!({ "ok": true }))).into_response()
}

async fn emit_pcm_events(
    bytes: &[u8],
    vad: &mut VadState,
    backend: &Option<SttBackend>,
    cfg: &SessionConfig,
    ev_tx: &tokio::sync::mpsc::Sender<String>,
) {
    let events = vad.push_chunk(bytes, backend.is_some());
    for ev in events {
        match ev {
            VadEvent::Level { rms, speaking } => {
                let _ = ev_tx.try_send(json!({ "type": "level", "rms": rms, "speaking": speaking }).to_string());
            }
            VadEvent::Speaking { speaking, rms } => {
                let _ = ev_tx.try_send(json!({ "type": "vad", "speaking": speaking, "rms": rms }).to_string());
            }
            VadEvent::Emit {
                pcm,
                seq,
                is_final,
                peak_rms,
                noise_floor,
                busy_guard,
            } => {
                if let Some(b) = backend.clone() {
                    spawn_stt_and_translate(
                        b,
                        pcm,
                        cfg.clone(),
                        seq,
                        is_final,
                        peak_rms,
                        noise_floor,
                        ev_tx.clone(),
                        busy_guard,
                    );
                } else if let Some(guard) = busy_guard {
                    guard.store(false, Ordering::SeqCst);
                }
            }
        }
    }
}

async fn apply_live_config(
    req: LiveConfigReq,
    cfg: &mut SessionConfig,
    backend: &mut Option<SttBackend>,
    loopback_cap: &mut Option<LoopbackCapture>,
    loopback_rx: &mut Option<mpsc::Receiver<Vec<u8>>>,
    loopback_initialized: &mut bool,
    latest_browser_mic: &mut VecDeque<Vec<u8>>,
    ev_tx: &tokio::sync::mpsc::Sender<String>,
) {
    if let Some(m) = req.model
        && !m.trim().is_empty()
        && m.len() <= MAX_CONFIG_STR_LEN
    {
        cfg.model = m;
    }
    let mut needs_backend_refresh = false;
    if let Some(l) = req.stt_lang {
        let next_lang = sanitize_lang(&l);
        if next_lang != cfg.stt_lang {
            cfg.stt_lang = next_lang;
            needs_backend_refresh = true;
        }
    }
    if let Some(sm) = req.stt_model
        && !sm.trim().is_empty()
        && sm.len() <= MAX_CONFIG_STR_LEN
        && sm != cfg.stt_model
    {
        cfg.stt_model = sm;
        needs_backend_refresh = true;
    }
    if needs_backend_refresh {
        match ensure_backend(&cfg.stt_model, &cfg.stt_lang).await {
            Ok(handle) => *backend = Some(handle),
            Err(err) => {
                let _ = ev_tx.try_send(json!({ "type": "error", "message": err }).to_string());
            }
        }
        if let Some(ref lrx) = *loopback_rx {
            while lrx.try_recv().is_ok() {}
        }
        latest_browser_mic.clear();
    }
    if let Some(t) = req.target_lang {
        cfg.target_lang = sanitize_lang(&t);
    }
    if let Some(en) = req.translate_enabled {
        cfg.translate_enabled = en;
    }

    let mut needs_lb_sync =
        !*loopback_initialized && (cfg.audio_source == "loopback" || cfg.audio_source == "both");
    if let Some(src) = req.audio_source {
        let next_src = sanitize_audio_source(&src);
        if next_src != cfg.audio_source {
            cfg.audio_source = next_src;
            needs_lb_sync = true;
        }
    }
    if let Some(dev) = req.loopback_device
        && dev.len() <= MAX_CONFIG_STR_LEN
    {
        let next_dev = if dev.trim().is_empty() {
            "system".to_owned()
        } else {
            dev.trim().to_owned()
        };
        if next_dev != cfg.loopback_device {
            cfg.loopback_device = next_dev;
            needs_lb_sync = true;
        }
    }

    if needs_lb_sync {
        *loopback_initialized = true;
        if let Some(old) = loopback_cap.take() {
            let _ = tokio::task::spawn_blocking(move || drop(old)).await;
        }
        loopback_rx.take();
        latest_browser_mic.clear();
        if cfg.audio_source == "loopback" || cfg.audio_source == "both" {
            let (ltx, lrx) = mpsc::sync_channel(64);
            let dev_owned = cfg.loopback_device.clone();
            let started =
                tokio::task::spawn_blocking(move || LoopbackCapture::start(&dev_owned, ltx)).await;
            match started {
                Ok(Ok(cap)) => {
                    *loopback_cap = Some(cap);
                    *loopback_rx = Some(lrx);
                }
                Ok(Err(err)) => {
                    let _ = ev_tx.try_send(json!({ "type": "error", "message": err }).to_string());
                }
                Err(err) => {
                    let _ = ev_tx.try_send(
                        json!({ "type": "error", "message": format!("루프백 시작 오류: {err}") })
                            .to_string(),
                    );
                }
            }
        }
    }
}

async fn run_live_session(
    id: String,
    initial_cfg: LiveConfigReq,
    mut cmd_rx: tokio::sync::mpsc::Receiver<LiveCmd>,
    ev_tx: tokio::sync::mpsc::Sender<String>,
) {
    let mut backend = match ensure_whisper_direct("").await {
        Ok(b) => Some(b),
        Err(err) => {
            let _ = ev_tx.send(json!({ "type": "error", "message": err }).to_string()).await;
            None
        }
    };
    let mut cfg = SessionConfig {
        model: pick_default_model().await.unwrap_or_default(),
        stt_model: "auto".to_owned(),
        stt_lang: "auto".to_owned(),
        target_lang: "auto".to_owned(),
        translate_enabled: true,
        audio_source: "loopback".to_owned(),
        loopback_device: "system".to_owned(),
    };
    let mut vad = VadState::new();
    let mut loopback_cap: Option<LoopbackCapture> = None;
    let mut loopback_rx: Option<mpsc::Receiver<Vec<u8>>> = None;
    let mut loopback_initialized = false;
    let mut latest_browser_mic: VecDeque<Vec<u8>> = VecDeque::with_capacity(8);
    let mut idle_lb_ticks: u32 = 0;

    apply_live_config(
        initial_cfg,
        &mut cfg,
        &mut backend,
        &mut loopback_cap,
        &mut loopback_rx,
        &mut loopback_initialized,
        &mut latest_browser_mic,
        &ev_tx,
    )
    .await;

    let _ = ev_tx
        .send(
            json!({
                "type": "ready",
                "stt_ready": backend.is_some(),
                "model": cfg.model,
                "stt_model": cfg.stt_model,
            })
            .to_string(),
        )
        .await;

    let mut lb_tick = tokio::time::interval(Duration::from_millis(25));
    loop {
        if ev_tx.is_closed() {
            break;
        }
        tokio::select! {
            _ = lb_tick.tick() => {
                let mut drained = Vec::new();
                if let Some(ref lrx) = loopback_rx {
                    while let Ok(chunk) = lrx.try_recv() {
                        drained.push(chunk);
                    }
                }
                if !drained.is_empty() {
                    idle_lb_ticks = 0;
                    for lb_chunk in drained {
                        let effective = if cfg.audio_source == "both"
                            && let Some(mic_chunk) = latest_browser_mic.pop_front()
                        {
                            mix_pcm_chunks(&lb_chunk, &mic_chunk)
                        } else {
                            lb_chunk
                        };
                        emit_pcm_events(&effective, &mut vad, &backend, &cfg, &ev_tx).await;
                    }
                } else if cfg.audio_source == "both" && !latest_browser_mic.is_empty() {
                    idle_lb_ticks = idle_lb_ticks.saturating_add(1);
                    if idle_lb_ticks >= 6 {
                        while let Some(mic_chunk) = latest_browser_mic.pop_front() {
                            emit_pcm_events(&mic_chunk, &mut vad, &backend, &cfg, &ev_tx).await;
                        }
                    }
                }
            }
            cmd = cmd_rx.recv() => {
                match cmd {
                    Some(LiveCmd::Config(req)) => {
                        apply_live_config(
                            req,
                            &mut cfg,
                            &mut backend,
                            &mut loopback_cap,
                            &mut loopback_rx,
                            &mut loopback_initialized,
                            &mut latest_browser_mic,
                            &ev_tx,
                        ).await;
                    }
                    Some(LiveCmd::Pcm(bytes)) => {
                        for chunk in bytes.chunks(3200) {
                            if cfg.audio_source == "mic" {
                                emit_pcm_events(chunk, &mut vad, &backend, &cfg, &ev_tx).await;
                            } else if cfg.audio_source == "both" {
                                if loopback_cap.is_some() {
                                    if latest_browser_mic.len() >= 8 {
                                        latest_browser_mic.pop_front();
                                    }
                                    latest_browser_mic.push_back(chunk.to_vec());
                                } else {
                                    emit_pcm_events(chunk, &mut vad, &backend, &cfg, &ev_tx).await;
                                }
                            }
                        }
                    }
                    Some(LiveCmd::Stop) | None => break,
                }
            }
        }
    }
    if let Some(old) = loopback_cap.take() {
        let _ = tokio::task::spawn_blocking(move || drop(old)).await;
    }
    let mut sessions = LIVE_SESSIONS.lock().unwrap_or_else(|e| e.into_inner());
    sessions.remove(&id);
}

pub async fn ws(headers: HeaderMap, upgrade: WebSocketUpgrade) -> Response {
    // Prevent DNS rebinding: validate Host header is strictly loopback
    if let Some(host) = headers.get(axum::http::header::HOST) {
        let ok = host.to_str().ok().is_some_and(is_allowed_host);
        if !ok {
            return (StatusCode::FORBIDDEN, "Forbidden Host header").into_response();
        }
    }
    // Prevent Cross-Site WebSocket Hijacking (CSWSH): reject non-local Origin headers
    if let Some(origin) = headers.get(axum::http::header::ORIGIN) {
        let allowed = origin.to_str().ok().is_some_and(is_allowed_origin);
        if !allowed {
            return (StatusCode::FORBIDDEN, "Forbidden WebSocket origin").into_response();
        }
    }
    let Some(session_guard) = WsSessionGuard::try_acquire() else {
        return (StatusCode::TOO_MANY_REQUESTS, "Too many active WebSocket sessions").into_response();
    };
    upgrade
        .max_frame_size(MAX_WS_FRAME_BYTES)
        .max_message_size(MAX_WS_FRAME_BYTES)
        .on_upgrade(move |socket| async move {
            let _guard = session_guard;
            handle_socket(socket).await;
        })
}

async fn ensure_backend(requested_model: &str, stt_lang: &str) -> Result<SttBackend, String> {
    let effective = if requested_model.is_empty() || requested_model == "auto" {
        if stt_lang == "en" && parakeet_python_path().is_some() {
            PARAKEET_MODEL_ID
        } else {
            ""
        }
    } else {
        requested_model
    };

    if effective == PARAKEET_MODEL_ID && stt_lang == "en" {
        let mut guard = PARAKEET_PIPE.lock().await;
        ensure_parakeet_pipe_locked(&mut guard).await?;
        return Ok(SttBackend::Parakeet);
    }
    let whisper_req = if effective == PARAKEET_MODEL_ID {
        ""
    } else {
        effective
    };
    ensure_whisper_direct(whisper_req).await
}

async fn ensure_whisper_direct(requested_model: &str) -> Result<SttBackend, String> {
    let (model_name, model_path) = resolve_whisper_model_path(requested_model)?;
    let mut holder = WHISPER_HOLDER.lock().await;
    if let Some(ref h) = *holder
        && h.model_name == model_name
    {
        return Ok(SttBackend::Whisper(Arc::clone(&h.ctx)));
    }

    let path_str = model_path.to_string_lossy().into_owned();
    let loaded = tokio::task::spawn_blocking(move || {
        let mut params = WhisperContextParameters::default();
        params.use_gpu(true);
        WhisperContext::new_with_params(&path_str, params)
            .map_err(|e| format!("Whisper 모델 직접 로드 실패: {e}"))
    })
    .await
    .map_err(|e| format!("Whisper 로드 태스크 오류: {e}"))??;

    let ctx = Arc::new(std::sync::Mutex::new(loaded));
    *holder = Some(WhisperHolder {
        model_name,
        ctx: Arc::clone(&ctx),
    });
    Ok(SttBackend::Whisper(ctx))
}

#[derive(Deserialize)]
struct PipeReady {
    ready: bool,
    #[serde(default)]
    error: Option<String>,
}

#[derive(Deserialize)]
struct PipeResp {
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    error: Option<String>,
}

async fn ensure_parakeet_pipe_locked<'a>(
    guard: &'a mut Option<ParakeetPipe>,
) -> Result<&'a mut ParakeetPipe, String> {
    if guard.is_some() {
        return Ok(guard.as_mut().expect("checked Some"));
    }
    let py = parakeet_python_path()
        .ok_or_else(|| "Parakeet Python 환경(parakeet-venv)을 찾을 수 없습니다".to_owned())?;

    let mut child = Command::new(&py)
        .args(["-u", "-c", PARAKEET_PIPE_PY])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| format!("Parakeet 워커 실행 실패: {e}"))?;

    let stdin = child
        .stdin
        .take()
        .ok_or_else(|| "Parakeet stdin 열기 실패".to_owned())?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "Parakeet stdout 열기 실패".to_owned())?;
    let mut reader = BufReader::new(stdout);

    let mut line = String::new();
    let n = tokio::time::timeout(
        Duration::from_secs(WORKER_INIT_TIMEOUT_SECS),
        reader.read_line(&mut line),
    )
    .await
    .map_err(|_| "Parakeet 워커 초기화 타임아웃".to_owned())?
    .map_err(|e| format!("Parakeet 초기화 응답 실패: {e}"))?;
    if n == 0 {
        return Err("Parakeet 워커가 초기화 중 종료되었습니다".to_owned());
    }
    let ready: PipeReady =
        serde_json::from_str(&line).map_err(|e| format!("Parakeet 초기화 파싱 실패: {e}"))?;
    if !ready.ready {
        return Err(format!(
            "Parakeet 로딩 실패: {}",
            ready.error.unwrap_or_else(|| "알 수 없는 오류".to_owned())
        ));
    }

    *guard = Some(ParakeetPipe {
        _child: child,
        stdin,
        stdout: reader,
    });
    Ok(guard.as_mut().expect("just inserted"))
}

fn sanitize_lang(lang: &str) -> String {
    match lang {
        "auto" | "ko" | "ja" | "en" => lang.to_owned(),
        _ => "auto".to_owned(),
    }
}

fn sanitize_audio_source(src: &str) -> String {
    match src {
        "loopback" | "both" | "mic" => src.to_owned(),
        _ => "loopback".to_owned(),
    }
}

fn sanitize_config_token(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > MAX_CONFIG_STR_LEN
        || trimmed.chars().any(|c| c.is_control())
    {
        return None;
    }
    Some(trimmed.to_owned())
}

struct VadState {
    pre_roll: VecDeque<Vec<u8>>,
    utterance: Vec<u8>,
    in_speech: bool,
    noise_floor: f32,
    utterance_peak_rms: f32,
    utterance_voiced_chunks: u32,
    silence_ms: u64,
    since_interim_ms: u64,
    chunks: u64,
    seq: u64,
    interim_busy: Arc<AtomicBool>,
}

enum VadEvent {
    Level { rms: f32, speaking: bool },
    Speaking { speaking: bool, rms: f32 },
    Emit {
        pcm: Vec<u8>,
        seq: u64,
        is_final: bool,
        peak_rms: f32,
        noise_floor: f32,
        busy_guard: Option<Arc<AtomicBool>>,
    },
}

impl VadState {
    fn new() -> Self {
        Self {
            pre_roll: VecDeque::with_capacity(PRE_ROLL_CHUNKS + 1),
            utterance: Vec::new(),
            in_speech: false,
            noise_floor: 0.004,
            utterance_peak_rms: 0.0,
            utterance_voiced_chunks: 0,
            silence_ms: 0,
            since_interim_ms: 0,
            chunks: 0,
            seq: 0,
            interim_busy: Arc::new(AtomicBool::new(false)),
        }
    }

    fn effective_threshold(&self) -> f32 {
        (self.noise_floor * 3.0).max(VAD_MIN_RMS_THRESHOLD)
    }

    /// Pure sample-clock VAD step: deterministic and unit-testable without wall-clock drift.
    fn push_chunk(&mut self, bytes: &[u8], has_backend: bool) -> Vec<VadEvent> {
        let mut events = Vec::new();
        self.chunks += 1;
        let chunk_ms = pcm_duration_ms(bytes.len()).max(1);
        let rms = pcm_rms(bytes);
        let thr = self.effective_threshold();

        if self.chunks % 2 == 0 {
            events.push(VadEvent::Level {
                rms,
                speaking: self.in_speech,
            });
        }

        if rms >= thr {
            if !self.in_speech {
                self.in_speech = true;
                self.utterance_peak_rms = rms;
                self.utterance_voiced_chunks = 1;
                self.silence_ms = 0;
                self.since_interim_ms = 0;
                for prev in self.pre_roll.drain(..) {
                    self.utterance.extend_from_slice(&prev);
                }
                events.push(VadEvent::Speaking {
                    speaking: true,
                    rms,
                });
            } else {
                self.utterance_peak_rms = self.utterance_peak_rms.max(rms);
                self.utterance_voiced_chunks = self.utterance_voiced_chunks.saturating_add(1);
                self.silence_ms = 0;
                self.since_interim_ms = self.since_interim_ms.saturating_add(chunk_ms);
            }
            self.utterance.extend_from_slice(bytes);
        } else if self.in_speech {
            self.utterance.extend_from_slice(bytes);
            self.silence_ms = self.silence_ms.saturating_add(chunk_ms);
            self.since_interim_ms = self.since_interim_ms.saturating_add(chunk_ms);
        } else {
            // Slowly track ambient floor while silent so mic hum doesn't trigger Whisper hallucinations
            self.noise_floor = (self.noise_floor * 0.94 + rms * 0.06).clamp(0.001, 0.03);
            if self.pre_roll.len() >= PRE_ROLL_CHUNKS {
                self.pre_roll.pop_front();
            }
            self.pre_roll.push_back(bytes.to_vec());
        }

        if self.in_speech {
            let utt_ms = pcm_duration_ms(self.utterance.len());
            let peak_thr = (self.noise_floor * 3.5).max(VAD_PEAK_MIN_RMS);
            let has_real_voice = self.utterance_voiced_chunks >= VAD_MIN_VOICED_CHUNKS
                && self.utterance_peak_rms >= peak_thr;

            if self.silence_ms >= SILENCE_HANGOVER_MS || utt_ms >= MAX_UTTERANCE_MS {
                self.in_speech = false;
                events.push(VadEvent::Speaking {
                    speaking: false,
                    rms,
                });
                let pcm = std::mem::take(&mut self.utterance);
                let peak_rms = self.utterance_peak_rms;
                let floor = self.noise_floor;
                self.utterance_peak_rms = 0.0;
                self.utterance_voiced_chunks = 0;
                self.silence_ms = 0;
                self.since_interim_ms = 0;
                if has_backend && has_real_voice && pcm_duration_ms(pcm.len()) >= MIN_UTTERANCE_MS {
                    self.seq += 1;
                    events.push(VadEvent::Emit {
                        pcm,
                        seq: self.seq,
                        is_final: true,
                        peak_rms,
                        noise_floor: floor,
                        busy_guard: None,
                    });
                }
            } else if has_backend
                && has_real_voice
                && self.since_interim_ms >= INTERIM_INTERVAL_MS
                && utt_ms >= MIN_UTTERANCE_MS
                && !self.interim_busy.swap(true, Ordering::SeqCst)
            {
                self.since_interim_ms = 0;
                self.seq += 1;
                events.push(VadEvent::Emit {
                    pcm: self.utterance.clone(),
                    seq: self.seq,
                    is_final: false,
                    peak_rms: self.utterance_peak_rms,
                    noise_floor: self.noise_floor,
                    busy_guard: Some(Arc::clone(&self.interim_busy)),
                });
            }
        }
        events
    }
}

async fn process_pcm_chunk(
    bytes: &[u8],
    vad: &mut VadState,
    backend: &Option<SttBackend>,
    cfg: &SessionConfig,
    socket: &mut WebSocket,
    tx: &tokio::sync::mpsc::Sender<String>,
) {
    let events = vad.push_chunk(bytes, backend.is_some());
    for ev in events {
        match ev {
            VadEvent::Level { rms, speaking } => {
                let _ = socket
                    .send(Message::Text(
                        json!({ "type": "level", "rms": rms, "speaking": speaking })
                            .to_string()
                            .into(),
                    ))
                    .await;
            }
            VadEvent::Speaking { speaking, rms } => {
                let _ = socket
                    .send(Message::Text(
                        json!({ "type": "vad", "speaking": speaking, "rms": rms })
                            .to_string()
                            .into(),
                    ))
                    .await;
            }
            VadEvent::Emit {
                pcm,
                seq,
                is_final,
                peak_rms,
                noise_floor,
                busy_guard,
            } => {
                if let Some(b) = backend.clone() {
                    spawn_stt_and_translate(
                        b,
                        pcm,
                        cfg.clone(),
                        seq,
                        is_final,
                        peak_rms,
                        noise_floor,
                        tx.clone(),
                        busy_guard,
                    );
                } else if let Some(guard) = busy_guard {
                    guard.store(false, Ordering::SeqCst);
                }
            }
        }
    }
}

async fn handle_socket(mut socket: WebSocket) {
    eprintln!("scripter-web: ws client connected");
    let mut backend = match ensure_whisper_direct("").await {
        Ok(b) => Some(b),
        Err(err) => {
            let _ = socket
                .send(Message::Text(
                    json!({ "type": "error", "message": err }).to_string().into(),
                ))
                .await;
            None
        }
    };

    let mut cfg = SessionConfig {
        model: pick_default_model().await.unwrap_or_default(),
        stt_model: "auto".to_owned(),
        stt_lang: "auto".to_owned(),
        target_lang: "auto".to_owned(),
        translate_enabled: true,
        audio_source: "loopback".to_owned(),
        loopback_device: "system".to_owned(),
    };

    let _ = socket
        .send(Message::Text(
            json!({
                "type": "ready",
                "stt_ready": backend.is_some(),
                "model": cfg.model,
                "stt_model": cfg.stt_model,
            })
            .to_string()
            .into(),
        ))
        .await;

    let mut vad = VadState::new();
    let (tx, mut rx) = tokio::sync::mpsc::channel::<String>(32);

    let mut loopback_cap: Option<LoopbackCapture> = None;
    let mut loopback_rx: Option<mpsc::Receiver<Vec<u8>>> = None;
    let mut loopback_initialized = false;
    let mut latest_browser_mic: VecDeque<Vec<u8>> = VecDeque::with_capacity(8);
    let mut idle_lb_ticks: u32 = 0;
    let mut lb_tick = tokio::time::interval(Duration::from_millis(25));

    loop {
        tokio::select! {
            Some(out_json) = rx.recv() => {
                if socket.send(Message::Text(out_json.into())).await.is_err() {
                    break;
                }
            }
            _ = lb_tick.tick() => {
                let mut drained = Vec::new();
                if let Some(ref lrx) = loopback_rx {
                    while let Ok(chunk) = lrx.try_recv() {
                        drained.push(chunk);
                    }
                }
                if !drained.is_empty() {
                    idle_lb_ticks = 0;
                    for lb_chunk in drained {
                        let effective = if cfg.audio_source == "both"
                            && let Some(mic_chunk) = latest_browser_mic.pop_front()
                        {
                            mix_pcm_chunks(&lb_chunk, &mic_chunk)
                        } else {
                            lb_chunk
                        };
                        process_pcm_chunk(&effective, &mut vad, &backend, &cfg, &mut socket, &tx).await;
                    }
                } else if cfg.audio_source == "both" && !latest_browser_mic.is_empty() {
                    // Fallback flush if loopback yields no frames for >= 150ms so browser mic never stalls
                    idle_lb_ticks = idle_lb_ticks.saturating_add(1);
                    if idle_lb_ticks >= 6 {
                        while let Some(mic_chunk) = latest_browser_mic.pop_front() {
                            process_pcm_chunk(&mic_chunk, &mut vad, &backend, &cfg, &mut socket, &tx).await;
                        }
                    }
                }
            }
            incoming = socket.recv() => {
                let Some(Ok(msg)) = incoming else { break };
                match msg {
                    Message::Binary(bytes) => {
                        if cfg.audio_source == "mic" {
                            process_pcm_chunk(&bytes, &mut vad, &backend, &cfg, &mut socket, &tx).await;
                        } else if cfg.audio_source == "both" {
                            if loopback_cap.is_some() {
                                if latest_browser_mic.len() >= 8 {
                                    latest_browser_mic.pop_front();
                                }
                                latest_browser_mic.push_back(bytes.to_vec());
                            } else {
                                process_pcm_chunk(&bytes, &mut vad, &backend, &cfg, &mut socket, &tx).await;
                            }
                        }
                    }
                    Message::Text(text) => {
                        if let Ok(ctrl) = serde_json::from_str::<Control>(&text) {
                            match ctrl {
                                Control::Config {
                                    model,
                                    stt_model,
                                    stt_lang,
                                    target_lang,
                                    translate_enabled,
                                    audio_source,
                                    loopback_device,
                                } => {
                                    if let Some(m) = model
                                        && let Some(clean_m) = sanitize_config_token(&m)
                                    {
                                        cfg.model = clean_m;
                                    }
                                    let mut needs_backend_refresh = false;
                                    if let Some(l) = stt_lang {
                                        let next_lang = sanitize_lang(&l);
                                        if next_lang != cfg.stt_lang {
                                            cfg.stt_lang = next_lang;
                                            needs_backend_refresh = true;
                                        }
                                    }
                                    if let Some(sm) = stt_model
                                        && let Some(clean_sm) = sanitize_config_token(&sm)
                                        && clean_sm != cfg.stt_model
                                    {
                                        cfg.stt_model = clean_sm;
                                        needs_backend_refresh = true;
                                    }
                                    if needs_backend_refresh {
                                        match ensure_backend(&cfg.stt_model, &cfg.stt_lang).await {
                                            Ok(handle) => backend = Some(handle),
                                            Err(err) => {
                                                let _ = socket
                                                    .send(Message::Text(json!({ "type": "error", "message": err }).to_string().into()))
                                                    .await;
                                            }
                                        }
                                        // Discard stale audio buffered during backend initialization
                                        if let Some(ref lrx) = loopback_rx {
                                            while lrx.try_recv().is_ok() {}
                                        }
                                        latest_browser_mic.clear();
                                    }
                                    if let Some(t) = target_lang {
                                        cfg.target_lang = sanitize_lang(&t);
                                    }
                                    if let Some(en) = translate_enabled {
                                        cfg.translate_enabled = en;
                                    }

                                    let mut needs_lb_sync = !loopback_initialized
                                        && (cfg.audio_source == "loopback" || cfg.audio_source == "both");
                                    if let Some(src) = audio_source {
                                        let next_src = sanitize_audio_source(&src);
                                        if next_src != cfg.audio_source {
                                            cfg.audio_source = next_src;
                                            needs_lb_sync = true;
                                        }
                                    }
                                    if let Some(dev) = loopback_device {
                                        let next_dev = sanitize_config_token(&dev)
                                            .unwrap_or_else(|| "system".to_owned());
                                        if next_dev != cfg.loopback_device {
                                            cfg.loopback_device = next_dev;
                                            needs_lb_sync = true;
                                        }
                                    }

                                    if needs_lb_sync {
                                        loopback_initialized = true;
                                        if let Some(old) = loopback_cap.take() {
                                            let _ = tokio::task::spawn_blocking(move || drop(old)).await;
                                        }
                                        loopback_rx.take();
                                        latest_browser_mic.clear();
                                        if cfg.audio_source == "loopback" || cfg.audio_source == "both" {
                                            let (ltx, lrx) = mpsc::sync_channel(64);
                                            let dev_owned = cfg.loopback_device.clone();
                                            let started = tokio::task::spawn_blocking(move || {
                                                LoopbackCapture::start(&dev_owned, ltx)
                                            })
                                            .await;
                                            match started {
                                                Ok(Ok(cap)) => {
                                                    loopback_cap = Some(cap);
                                                    loopback_rx = Some(lrx);
                                                }
                                                Ok(Err(err)) => {
                                                    let _ = socket
                                                        .send(Message::Text(json!({ "type": "error", "message": err }).to_string().into()))
                                                        .await;
                                                }
                                                Err(err) => {
                                                    let _ = socket
                                                        .send(Message::Text(json!({ "type": "error", "message": format!("루프백 시작 오류: {err}") }).to_string().into()))
                                                        .await;
                                                }
                                            }
                                        }
                                    }
                                }
                                Control::Flush => {
                                    vad.in_speech = false;
                                    let pcm = std::mem::take(&mut vad.utterance);
                                    let peak_rms = vad.utterance_peak_rms;
                                    let floor = vad.noise_floor;
                                    vad.utterance_peak_rms = 0.0;
                                    vad.utterance_voiced_chunks = 0;
                                    if pcm_duration_ms(pcm.len()) >= MIN_UTTERANCE_MS
                                        && let Some(b) = backend.clone()
                                    {
                                        vad.seq += 1;
                                        spawn_stt_and_translate(
                                            b,
                                            pcm,
                                            cfg.clone(),
                                            vad.seq,
                                            true,
                                            peak_rms,
                                            floor,
                                            tx.clone(),
                                            None,
                                        );
                                    }
                                }
                            }
                        }
                    }
                    Message::Close(_) => break,
                    _ => {}
                }
            }
        }
    }
    if let Some(old) = loopback_cap.take() {
        let _ = tokio::task::spawn_blocking(move || drop(old)).await;
    }
}

#[allow(clippy::too_many_arguments)]
fn spawn_stt_and_translate(
    backend: SttBackend,
    pcm: Vec<u8>,
    cfg: SessionConfig,
    seq: u64,
    is_final: bool,
    peak_rms: f32,
    noise_floor: f32,
    tx: tokio::sync::mpsc::Sender<String>,
    busy_guard: Option<Arc<AtomicBool>>,
) {
    tokio::spawn(async move {
        match transcribe(&backend, &pcm, &cfg.stt_lang, peak_rms, noise_floor).await {
            Ok(src) if !src.is_empty() => {
                let effective_target = if cfg.target_lang == "auto" {
                    resolve_auto_target(&cfg.stt_lang, &src)
                } else {
                    cfg.target_lang.as_str()
                };
                let should_translate = cfg.translate_enabled
                    && !cfg.model.is_empty()
                    && (cfg.stt_lang == "auto" || cfg.stt_lang != effective_target);

                let _ = tx
                    .send(
                        json!({
                            "type": "subtitle",
                            "seq": seq,
                            "is_final": is_final,
                            "src": src,
                            "dst": if should_translate { Value::Null } else { Value::String(String::new()) },
                            "dst_pending": should_translate,
                        })
                        .to_string(),
                    )
                    .await;

                if should_translate {
                    match translate_text(&src, effective_target, &cfg.model).await {
                        Ok(dst) => {
                            let _ = tx
                                .send(
                                    json!({
                                        "type": "subtitle",
                                        "seq": seq,
                                        "is_final": is_final,
                                        "src": src,
                                        "dst": dst,
                                        "dst_pending": false,
                                    })
                                    .to_string(),
                                )
                                .await;
                        }
                        Err(err) => {
                            eprintln!("scripter-web translate error: {err}");
                            // Always complete pending final so source caption is never lost
                            if is_final {
                                let _ = tx
                                    .send(
                                        json!({
                                            "type": "subtitle",
                                            "seq": seq,
                                            "is_final": true,
                                            "src": src,
                                            "dst": "",
                                            "dst_pending": false,
                                        })
                                        .to_string(),
                                    )
                                    .await;
                            }
                            let _ = tx
                                .send(json!({ "type": "warn", "message": err }).to_string())
                                .await;
                        }
                    }
                }
            }
            Err(err) => {
                eprintln!("scripter-web stt error: {err}");
                let _ = tx
                    .send(json!({ "type": "error", "message": err }).to_string())
                    .await;
            }
            _ => {}
        }
        if let Some(guard) = busy_guard {
            guard.store(false, Ordering::SeqCst);
        }
    });
}

async fn transcribe(
    backend: &SttBackend,
    pcm: &[u8],
    lang: &str,
    peak_rms: f32,
    noise_floor: f32,
) -> Result<String, String> {
    match backend {
        SttBackend::Whisper(ctx) => {
            let ctx = Arc::clone(ctx);
            let samples: Vec<f32> = pcm
                .chunks_exact(2)
                .map(|pair| i16::from_le_bytes([pair[0], pair[1]]) as f32 / 32768.0)
                .collect();
            let lang_owned = lang.to_owned();

            tokio::task::spawn_blocking(move || {
                let guard = ctx
                    .lock()
                    .map_err(|_| "Whisper 컨텍스트 락 오류".to_owned())?;
                let mut state = guard
                    .create_state()
                    .map_err(|e| format!("Whisper 상태 생성 실패: {e}"))?;
                let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
                params.set_translate(false);
                params.set_temperature(0.0);
                params.set_no_context(true);
                params.set_suppress_blank(true);
                params.set_suppress_nst(true);
                params.set_no_speech_thold(0.6);
                params.set_logprob_thold(-1.0);
                params.set_entropy_thold(2.4);
                params.set_print_special(false);
                params.set_print_progress(false);
                params.set_print_realtime(false);
                params.set_print_timestamps(false);
                if lang_owned != "auto" && !lang_owned.is_empty() {
                    params.set_language(Some(&lang_owned));
                } else {
                    params.set_language(None);
                }

                state
                    .full(params, &samples)
                    .map_err(|e| format!("Whisper 추론 실패: {e}"))?;

                let mut text = String::new();
                let mut max_no_speech: f32 = 0.0;
                for seg in state.as_iter() {
                    let nsp = seg.no_speech_probability();
                    if nsp >= 0.45 {
                        continue;
                    }
                    max_no_speech = max_no_speech.max(nsp);
                    if let Ok(s) = seg.to_str() {
                        text.push_str(s);
                    }
                }
                let cleaned = clean_transcript(&text);
                if is_whisper_hallucination(&cleaned, max_no_speech, peak_rms, noise_floor) {
                    return Ok(String::new());
                }
                Ok(cleaned)
            })
            .await
            .map_err(|e| format!("Whisper 태스크 오류: {e}"))?
        }
        SttBackend::Parakeet => {
            let wav = encode_wav(pcm, SAMPLE_RATE);
            let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
            let tmp_path = std::env::temp_dir().join(format!(
                "scripter_web_pk_{}_{}.wav",
                std::process::id(),
                seq
            ));
            {
                let mut opts = tokio::fs::OpenOptions::new();
                opts.write(true).create_new(true);
                #[cfg(unix)]
                {
                    opts.mode(0o600);
                }
                let mut f = opts
                    .open(&tmp_path)
                    .await
                    .map_err(|e| format!("임시 WAV 생성 실패: {e}"))?;
                f.write_all(&wav)
                    .await
                    .map_err(|e| format!("임시 WAV 쓰기 실패: {e}"))?;
            }

            let res = async {
                let mut guard = PARAKEET_PIPE.lock().await;
                let pipe = ensure_parakeet_pipe_locked(&mut guard).await?;
                let req = json!({ "wav": tmp_path.to_string_lossy() }).to_string();
                if let Err(e) = pipe.stdin.write_all(format!("{req}\n").as_bytes()).await {
                    *guard = None;
                    return Err(format!("Parakeet 요청 전송 실패: {e}"));
                }
                if let Err(e) = pipe.stdin.flush().await {
                    *guard = None;
                    return Err(format!("Parakeet 플러시 실패: {e}"));
                }
                let mut line = String::new();
                let read = tokio::time::timeout(
                    Duration::from_secs(WORKER_REQ_TIMEOUT_SECS),
                    pipe.stdout.read_line(&mut line),
                )
                .await;
                match read {
                    Err(_) => {
                        *guard = None;
                        Err("Parakeet 응답 타임아웃".to_owned())
                    }
                    Ok(Ok(0)) => {
                        *guard = None;
                        Err("Parakeet 워커가 종료되었습니다".to_owned())
                    }
                    Ok(Err(e)) => {
                        *guard = None;
                        Err(format!("Parakeet 응답 실패: {e}"))
                    }
                    Ok(Ok(_)) => match serde_json::from_str::<PipeResp>(&line) {
                        Ok(parsed) => {
                            if let Some(err) = parsed.error {
                                Err(format!("Parakeet 오류: {err}"))
                            } else {
                                Ok(clean_transcript(&parsed.text.unwrap_or_default()))
                            }
                        }
                        Err(e) => {
                            *guard = None;
                            Err(format!("Parakeet 응답 파싱 실패: {e}"))
                        }
                    },
                }
            }
            .await;
            let _ = tokio::fs::remove_file(&tmp_path).await;
            res
        }
    }
}

fn is_whisper_hallucination(text: &str, no_speech_prob: f32, peak_rms: f32, noise_floor: f32) -> bool {
    if text.is_empty() {
        return true;
    }
    let norm = text
        .trim()
        .to_ascii_lowercase()
        .trim_matches(|c: char| !c.is_alphanumeric() && !('\u{AC00}'..='\u{D7A3}').contains(&c) && !('\u{3040}'..='\u{30FF}').contains(&c))
        .to_owned();
    let snr = peak_rms / noise_floor.max(0.001);
    let weak_signal = no_speech_prob >= 0.25 || snr < 6.0 || peak_rms < 0.04;
    let always_phantom = matches!(
        norm.as_str(),
        "thanks for watching"
            | "thank you for watching"
            | "please subscribe"
            | "subtitles by"
            | "mbc 뉴스"
            | "구독과 좋아요"
            | "시청해주셔서 감사합니다"
            | "ご視聴ありがとうございました"
            | "字幕"
    );
    if always_phantom {
        return true;
    }
    let weak_phantom = matches!(
        norm.as_str(),
        "thank you"
            | "thanks"
            | "thank you very much"
            | "okay"
            | "ok"
            | "yeah"
            | "yes"
            | "bye"
            | "you"
            | "uh"
            | "um"
            | "hmm"
            | "네"
            | "예"
            | "음"
            | "아"
            | "はい"
            | "ええ"
            | "うん"
            | "ありがとうございます"
    );
    weak_phantom && weak_signal
}

fn clean_transcript(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed == "[BLANK_AUDIO]"
        || trimmed == "(자막)"
        || trimmed.starts_with("AlignedResult(")
        || (trimmed.starts_with('[') && trimmed.ends_with(']'))
    {
        return String::new();
    }
    trimmed.to_owned()
}

fn encode_wav(pcm: &[u8], sample_rate: u32) -> Vec<u8> {
    let data_len = pcm.len() as u32;
    let riff_len = 36 + data_len;
    let byte_rate = sample_rate * 2;
    let mut out = Vec::with_capacity(44 + pcm.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_len.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16_u32.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&2_u16.to_le_bytes());
    out.extend_from_slice(&16_u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    out.extend_from_slice(pcm);
    out
}

fn pcm_duration_ms(byte_len: usize) -> u64 {
    let samples = (byte_len / BYTES_PER_SAMPLE) as u64;
    samples * 1000 / u64::from(SAMPLE_RATE)
}

fn pcm_rms(bytes: &[u8]) -> f32 {
    let mut sum_sq = 0.0_f64;
    let mut count = 0_usize;
    for pair in bytes.chunks_exact(2) {
        let sample = i16::from_le_bytes([pair[0], pair[1]]) as f64 / 32768.0;
        sum_sq += sample * sample;
        count += 1;
    }
    if count == 0 {
        0.0
    } else {
        (sum_sq / count as f64).sqrt() as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_pcm_chunk(amplitude: i16, samples: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(samples * 2);
        for _ in 0..samples {
            out.extend_from_slice(&amplitude.to_le_bytes());
        }
        out
    }

    #[test]
    fn origin_check_allows_only_localhost() {
        assert!(is_allowed_origin("http://127.0.0.1:3100"));
        assert!(is_allowed_origin("http://localhost:3100"));
        assert!(is_allowed_origin("http://[::1]:3100"));
        assert!(!is_allowed_origin("https://evil.example.com"));
        assert!(!is_allowed_origin("http://127.0.0.1.evil.com"));
        assert!(!is_allowed_origin("null"));
    }

    #[test]
    fn cleans_artifacts_and_hallucinations() {
        assert_eq!(clean_transcript("[BLANK_AUDIO]"), "");
        assert_eq!(clean_transcript("AlignedResult(text='hi')"), "");
        assert_eq!(clean_transcript("  Hello world  "), "Hello world");
        assert!(is_whisper_hallucination("Thank you.", 0.30, 0.02, 0.005));
        assert!(is_whisper_hallucination("Okay.", 0.10, 0.02, 0.005));
        assert!(!is_whisper_hallucination("Hello everyone", 0.05, 0.12, 0.005));
    }

    #[test]
    fn vad_emits_final_after_speech_and_hangover_without_latching_busy() {
        let mut vad = VadState::new();
        let loud = make_pcm_chunk(6000, 1600); // 100ms loud
        let quiet = make_pcm_chunk(10, 1600); // 100ms quiet

        // Without backend, interim_busy must stay false
        for _ in 0..10 {
            let _ = vad.push_chunk(&loud, false);
        }
        assert!(!vad.interim_busy.load(Ordering::SeqCst));

        // Fresh VAD with backend: 500ms voice + 700ms silence -> emits 1 final
        let mut vad2 = VadState::new();
        let mut finals = 0usize;
        for _ in 0..5 {
            for ev in vad2.push_chunk(&loud, true) {
                if matches!(ev, VadEvent::Emit { is_final: true, .. }) {
                    finals += 1;
                }
            }
        }
        for _ in 0..7 {
            for ev in vad2.push_chunk(&quiet, true) {
                if matches!(ev, VadEvent::Emit { is_final: true, .. }) {
                    finals += 1;
                }
            }
        }
        assert_eq!(finals, 1);
    }

    #[test]
    fn encode_wav_writes_valid_header_and_payload() {
        let pcm = make_pcm_chunk(1000, 160);
        let wav = encode_wav(&pcm, 16_000);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(wav.len(), 44 + pcm.len());
    }
}
