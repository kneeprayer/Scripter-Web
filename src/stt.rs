//! Dedicated in-process Metal GPU Whisper (`whisper-rs`) + stdio-pipe Parakeet MLX STT for `scripter-web` (ZERO shared HTTP servers).

use std::collections::VecDeque;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, mpsc};
use std::time::{Duration, Instant};

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::response::Response;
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

const VAD_RMS_THRESHOLD: f32 = 0.005;
const PRE_ROLL_CHUNKS: usize = 3; // ~300ms
const SILENCE_HANGOVER_MS: u64 = 600;
const MIN_UTTERANCE_MS: u64 = 350;
const MAX_UTTERANCE_MS: u64 = 18_000;
const INTERIM_INTERVAL_MS: u64 = 750;
pub const PARAKEET_MODEL_ID: &str = "parakeet-tdt-0.6b-v2";

const PARAKEET_PIPE_PY: &str = r#"
import json, os, sys, warnings
warnings.filterwarnings("ignore")
from parakeet_mlx import from_pretrained

repo = os.environ.get("SCRIPTER_PARAKEET_REPO", "mlx-community/parakeet-tdt-0.6b-v2")
try:
    model = from_pretrained(repo)
    print(json.dumps({"ready": True}, ensure_ascii=False), flush=True)
except Exception as exc:
    print(json.dumps({"ready": False, "error": str(exc)}, ensure_ascii=False), flush=True)
    sys.exit(1)

for raw in sys.stdin:
    raw = raw.strip()
    if not raw:
        continue
    try:
        req = json.loads(raw)
        wav = req.get("wav") or ""
        if not wav or not os.path.exists(wav):
            print(json.dumps({"text": ""}, ensure_ascii=False), flush=True)
            continue
        res = model.transcribe(wav)
        raw_text = getattr(res, "text", None)
        if raw_text is None:
            raw_text = "" if res is None else str(res)
        print(json.dumps({"text": str(raw_text).strip()}, ensure_ascii=False), flush=True)
    except Exception as exc:
        print(json.dumps({"error": str(exc)}, ensure_ascii=False), flush=True)
"#;

static TEMP_SEQ: AtomicU64 = AtomicU64::new(1);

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
            let label = if en_only {
                format!("{name} (영어 전용 · 내장 Metal)")
            } else {
                format!("{name} (내장 Metal)")
            };
            json!({
                "id": name,
                "label": label,
                "english_only": en_only,
            })
        })
        .collect();

    if parakeet_python_path().is_some() {
        out.push(json!({
            "id": PARAKEET_MODEL_ID,
            "label": "Parakeet-TDT-0.6B-v2 (영어 전용 · 직접 MLX)",
            "english_only": true,
        }));
    }
    out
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

pub async fn ws(upgrade: WebSocketUpgrade) -> Response {
    upgrade.on_upgrade(handle_socket)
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
        ensure_parakeet_pipe().await?;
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

async fn ensure_parakeet_pipe() -> Result<(), String> {
    let mut guard = PARAKEET_PIPE.lock().await;
    if guard.is_some() {
        return Ok(());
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
    let n = reader
        .read_line(&mut line)
        .await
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
    Ok(())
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

struct VadState {
    pre_roll: VecDeque<Vec<u8>>,
    utterance: Vec<u8>,
    in_speech: bool,
    last_voice_at: Instant,
    last_interim_at: Instant,
    chunks: u64,
    seq: u64,
    interim_busy: Arc<AtomicBool>,
}

impl VadState {
    fn new() -> Self {
        Self {
            pre_roll: VecDeque::with_capacity(PRE_ROLL_CHUNKS + 1),
            utterance: Vec::new(),
            in_speech: false,
            last_voice_at: Instant::now(),
            last_interim_at: Instant::now(),
            chunks: 0,
            seq: 0,
            interim_busy: Arc::new(AtomicBool::new(false)),
        }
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
    vad.chunks += 1;
    let rms = pcm_rms(bytes);
    let now = Instant::now();

    if vad.chunks % 2 == 0 {
        let _ = socket
            .send(Message::Text(
                json!({ "type": "level", "rms": rms, "speaking": vad.in_speech })
                    .to_string()
                    .into(),
            ))
            .await;
    }

    if rms >= VAD_RMS_THRESHOLD {
        if !vad.in_speech {
            vad.in_speech = true;
            vad.last_interim_at = now;
            for prev in vad.pre_roll.drain(..) {
                vad.utterance.extend_from_slice(&prev);
            }
            let _ = socket
                .send(Message::Text(
                    json!({ "type": "vad", "speaking": true, "rms": rms })
                        .to_string()
                        .into(),
                ))
                .await;
        }
        vad.last_voice_at = now;
        vad.utterance.extend_from_slice(bytes);
    } else if vad.in_speech {
        vad.utterance.extend_from_slice(bytes);
    } else {
        if vad.pre_roll.len() >= PRE_ROLL_CHUNKS {
            vad.pre_roll.pop_front();
        }
        vad.pre_roll.push_back(bytes.to_vec());
    }

    if vad.in_speech {
        let utt_ms = pcm_duration_ms(vad.utterance.len());
        let silence_ms = now.duration_since(vad.last_voice_at).as_millis() as u64;

        if silence_ms >= SILENCE_HANGOVER_MS || utt_ms >= MAX_UTTERANCE_MS {
            vad.in_speech = false;
            let _ = socket
                .send(Message::Text(
                    json!({ "type": "vad", "speaking": false, "rms": rms })
                        .to_string()
                        .into(),
                ))
                .await;
            let pcm = std::mem::take(&mut vad.utterance);
            if pcm_duration_ms(pcm.len()) >= MIN_UTTERANCE_MS
                && let Some(b) = backend.clone()
            {
                vad.seq += 1;
                spawn_stt_and_translate(b, pcm, cfg.clone(), vad.seq, true, tx.clone(), None);
            }
        } else if now.duration_since(vad.last_interim_at).as_millis() as u64 >= INTERIM_INTERVAL_MS
            && utt_ms >= MIN_UTTERANCE_MS
            && !vad.interim_busy.swap(true, Ordering::SeqCst)
            && let Some(b) = backend.clone()
        {
            vad.last_interim_at = now;
            vad.seq += 1;
            spawn_stt_and_translate(
                b,
                vad.utterance.clone(),
                cfg.clone(),
                vad.seq,
                false,
                tx.clone(),
                Some(Arc::clone(&vad.interim_busy)),
            );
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
    let mut latest_browser_mic: VecDeque<Vec<u8>> = VecDeque::with_capacity(8);
    let mut lb_tick = tokio::time::interval(Duration::from_millis(25));

    loop {
        tokio::select! {
            Some(out_json) = rx.recv() => {
                if socket.send(Message::Text(out_json.into())).await.is_err() {
                    break;
                }
            }
            _ = lb_tick.tick() => {
                if let Some(ref lrx) = loopback_rx {
                    let mut drained = Vec::new();
                    while let Ok(chunk) = lrx.try_recv() {
                        drained.push(chunk);
                    }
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
                                        && !m.trim().is_empty()
                                    {
                                        cfg.model = m;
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
                                        && !sm.trim().is_empty()
                                        && sm != cfg.stt_model
                                    {
                                        cfg.stt_model = sm;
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
                                    }
                                    if let Some(t) = target_lang {
                                        cfg.target_lang = sanitize_lang(&t);
                                    }
                                    if let Some(en) = translate_enabled {
                                        cfg.translate_enabled = en;
                                    }

                                    let mut needs_lb_sync = loopback_cap.is_none()
                                        && (cfg.audio_source == "loopback" || cfg.audio_source == "both");
                                    if let Some(src) = audio_source {
                                        let next_src = sanitize_audio_source(&src);
                                        if next_src != cfg.audio_source {
                                            cfg.audio_source = next_src;
                                            needs_lb_sync = true;
                                        }
                                    }
                                    if let Some(dev) = loopback_device {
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
                                        loopback_cap.take();
                                        loopback_rx.take();
                                        latest_browser_mic.clear();
                                        if cfg.audio_source == "loopback" || cfg.audio_source == "both" {
                                            let (ltx, lrx) = mpsc::channel();
                                            match LoopbackCapture::start(&cfg.loopback_device, ltx) {
                                                Ok(cap) => {
                                                    loopback_cap = Some(cap);
                                                    loopback_rx = Some(lrx);
                                                }
                                                Err(err) => {
                                                    let _ = socket
                                                        .send(Message::Text(json!({ "type": "error", "message": err }).to_string().into()))
                                                        .await;
                                                }
                                            }
                                        }
                                    }
                                }
                                Control::Flush => {
                                    vad.in_speech = false;
                                    let pcm = std::mem::take(&mut vad.utterance);
                                    if pcm_duration_ms(pcm.len()) >= MIN_UTTERANCE_MS
                                        && let Some(b) = backend.clone()
                                    {
                                        vad.seq += 1;
                                        spawn_stt_and_translate(b, pcm, cfg.clone(), vad.seq, true, tx.clone(), None);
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
    drop(loopback_cap);
}

fn spawn_stt_and_translate(
    backend: SttBackend,
    pcm: Vec<u8>,
    cfg: SessionConfig,
    seq: u64,
    is_final: bool,
    tx: tokio::sync::mpsc::Sender<String>,
    busy_guard: Option<Arc<AtomicBool>>,
) {
    tokio::spawn(async move {
        match transcribe(&backend, &pcm, &cfg.stt_lang).await {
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

async fn transcribe(backend: &SttBackend, pcm: &[u8], lang: &str) -> Result<String, String> {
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
                for seg in state.as_iter() {
                    if let Ok(s) = seg.to_str() {
                        text.push_str(s);
                    }
                }
                Ok(clean_transcript(&text))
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
            tokio::fs::write(&tmp_path, wav)
                .await
                .map_err(|e| format!("임시 WAV 쓰기 실패: {e}"))?;

            ensure_parakeet_pipe().await?;
            let res = {
                let mut guard = PARAKEET_PIPE.lock().await;
                let pipe = guard
                    .as_mut()
                    .ok_or_else(|| "Parakeet 워커 미초기화".to_owned())?;
                let req = json!({ "wav": tmp_path.to_string_lossy() }).to_string();
                if let Err(e) = pipe.stdin.write_all(format!("{req}\n").as_bytes()).await {
                    *guard = None;
                    Err(format!("Parakeet 요청 전송 실패: {e}"))
                } else if let Err(e) = pipe.stdin.flush().await {
                    *guard = None;
                    Err(format!("Parakeet 플러시 실패: {e}"))
                } else {
                    let mut line = String::new();
                    match pipe.stdout.read_line(&mut line).await {
                        Ok(0) => {
                            *guard = None;
                            Err("Parakeet 워커가 종료되었습니다".to_owned())
                        }
                        Err(e) => {
                            *guard = None;
                            Err(format!("Parakeet 응답 실패: {e}"))
                        }
                        Ok(_) => {
                            let parsed: PipeResp = serde_json::from_str(&line)
                                .map_err(|e| format!("Parakeet 응답 파싱 실패: {e}"))?;
                            if let Some(err) = parsed.error {
                                Err(format!("Parakeet 오류: {err}"))
                            } else {
                                Ok(clean_transcript(&parsed.text.unwrap_or_default()))
                            }
                        }
                    }
                }
            };
            let _ = tokio::fs::remove_file(&tmp_path).await;
            res
        }
    }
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
