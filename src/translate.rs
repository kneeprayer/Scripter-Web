//! Direct local MLX subtitle translator over dedicated stdin/stdout pipes for `scripter-web` (ZERO HTTP / ZERO oMLX).

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::LazyLock;

use serde::Deserialize;
use serde_json::json;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};
use tokio::sync::Mutex;

const MLX_TRANSLATE_WORKER_PY: &str = r#"
import json, sys, warnings
warnings.filterwarnings("ignore")
from mlx_lm import load, generate

model_path = sys.argv[1]
try:
    model, tok = load(model_path)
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
        text = (req.get("text") or "").strip()
        target = req.get("target") or "Korean"
        if not text:
            print(json.dumps({"text": ""}, ensure_ascii=False), flush=True)
            continue
        system = (
            f"You are a real-time subtitle translator. Translate the user's speech into natural, concise {target}. "
            f"If the input is already in {target}, return it naturally in {target}. "
            f"Output ONLY the translated subtitle text with no quotes, notes, or explanations."
        )
        msgs = [
            {"role": "system", "content": system},
            {"role": "user", "content": text},
        ]
        try:
            prompt = tok.apply_chat_template(
                msgs, tokenize=False, add_generation_prompt=True, enable_thinking=False
            )
        except TypeError:
            prompt = tok.apply_chat_template(
                msgs, tokenize=False, add_generation_prompt=True
            )
        out = generate(model, tok, prompt=prompt, max_tokens=160, verbose=False)
        print(json.dumps({"text": (out or "").strip()}, ensure_ascii=False), flush=True)
    except Exception as exc:
        print(json.dumps({"error": str(exc)}, ensure_ascii=False), flush=True)
"#;

#[derive(Debug, Clone)]
pub struct LocalLlmModel {
    pub id: String,
    pub path: PathBuf,
}

struct MlxWorker {
    model_id: String,
    _child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

static WORKER: LazyLock<Mutex<Option<MlxWorker>>> = LazyLock::new(|| Mutex::new(None));

pub fn discover_local_models() -> Vec<LocalLlmModel> {
    let mut out = Vec::new();
    let Some(home) = std::env::var_os("HOME") else {
        return out;
    };
    let home = PathBuf::from(home);

    let hf_hub = home.join(".cache/huggingface/hub");
    if let Ok(entries) = std::fs::read_dir(&hf_hub) {
        for entry in entries.flatten() {
            let dir_name = entry.file_name().to_string_lossy().into_owned();
            if !dir_name.starts_with("models--") {
                continue;
            }
            let lower = dir_name.to_ascii_lowercase();
            if lower.contains("parakeet") || lower.contains("dflash") || lower.contains("whisper") {
                continue;
            }
            let snaps = entry.path().join("snapshots");
            if let Ok(mut snap_entries) = std::fs::read_dir(&snaps)
                && let Some(Ok(snap)) = snap_entries.next()
                && is_valid_mlx_lm_dir(&snap.path())
            {
                let short_id = dir_name
                    .rsplit("--")
                    .next()
                    .unwrap_or(&dir_name)
                    .to_owned();
                if !out.iter().any(|m: &LocalLlmModel| m.id == short_id) {
                    out.push(LocalLlmModel {
                        id: short_id,
                        path: snap.path(),
                    });
                }
            }
        }
    }

    let local_dir = home.join("local_llm/models");
    if let Ok(entries) = std::fs::read_dir(&local_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let id = entry.file_name().to_string_lossy().into_owned();
            let lower = id.to_ascii_lowercase();
            if lower == "whisper" || lower.contains("dflash") || lower.contains("holo2") {
                continue;
            }
            if is_valid_mlx_lm_dir(&path) && !out.iter().any(|m| m.id == id) {
                out.push(LocalLlmModel { id, path });
            }
        }
    }

    out.sort_by_key(|m| {
        let l = m.id.to_ascii_lowercase();
        if l.contains("gemma-3-12b") {
            (0, m.id.clone())
        } else if l.contains("gemma") || l.contains("qwen") {
            (1, m.id.clone())
        } else {
            (2, m.id.clone())
        }
    });
    out
}

fn is_valid_mlx_lm_dir(dir: &Path) -> bool {
    dir.join("config.json").exists()
        && (dir.join("model.safetensors").exists()
            || dir.join("model.safetensors.index.json").exists()
            || std::fs::read_dir(dir).ok().is_some_and(|mut it| {
                it.any(|e| {
                    e.ok()
                        .and_then(|e| e.path().extension().map(|ext| ext == "safetensors"))
                        .unwrap_or(false)
                })
            }))
}

pub async fn list_models() -> Result<Vec<String>, String> {
    Ok(discover_local_models().into_iter().map(|m| m.id).collect())
}

pub async fn pick_default_model() -> Option<String> {
    if let Ok(m) = std::env::var("SCRIPTER_LLM_MODEL")
        && !m.trim().is_empty()
    {
        return Some(m);
    }
    let models = discover_local_models();
    if let Some(gemma) = models
        .iter()
        .find(|m| m.id.to_ascii_lowercase().contains("gemma-3-12b"))
    {
        return Some(gemma.id.clone());
    }
    models.into_iter().next().map(|m| m.id)
}

fn find_mlx_python() -> Result<(PathBuf, Vec<(String, String)>), String> {
    if let Ok(py) = std::env::var("SCRIPTER_MLX_PYTHON") {
        let p = PathBuf::from(py);
        if p.exists() {
            return Ok((p, Vec::new()));
        }
    }
    if let Some(home) = std::env::var_os("HOME") {
        let venv_py = PathBuf::from(home).join("ltx-2-mlx-venv/bin/python");
        if venv_py.exists() {
            return Ok((venv_py, Vec::new()));
        }
    }
    let omlx_res = PathBuf::from("/Applications/oMLX.app/Contents/Resources");
    let omlx_py_home = omlx_res.join("Python/cpython-3.11");
    let omlx_py = omlx_py_home.join("bin/python3");
    let omlx_site = omlx_res.join("Python/framework-mlx-base/lib/python3.11/site-packages");
    if omlx_py.exists() && omlx_site.exists() {
        return Ok((
            omlx_py,
            vec![
                (
                    "PYTHONHOME".to_owned(),
                    omlx_py_home.to_string_lossy().into_owned(),
                ),
                (
                    "PYTHONPATH".to_owned(),
                    format!("{}:{}", omlx_res.display(), omlx_site.display()),
                ),
                ("PYTHONNOUSERSITE".to_owned(), "1".to_owned()),
            ],
        ));
    }
    Err("로컬 MLX Python(mlx_lm) 환경을 찾을 수 없습니다".to_owned())
}

fn resolve_model_path(model_id: &str) -> Result<(String, PathBuf), String> {
    let models = discover_local_models();
    if !model_id.trim().is_empty() {
        if let Some(found) = models.iter().find(|m| m.id == model_id) {
            return Ok((found.id.clone(), found.path.clone()));
        }
        let as_path = PathBuf::from(model_id);
        if as_path.is_dir() && is_valid_mlx_lm_dir(&as_path) {
            return Ok((model_id.to_owned(), as_path));
        }
    }
    let fallback = models
        .into_iter()
        .next()
        .ok_or_else(|| "로컬 MLX 번역 모델을 찾을 수 없습니다".to_owned())?;
    Ok((fallback.id, fallback.path))
}

#[derive(Deserialize)]
struct ReadyMsg {
    ready: bool,
    #[serde(default)]
    error: Option<String>,
}

#[derive(Deserialize)]
struct RespMsg {
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    error: Option<String>,
}

async fn ensure_worker<'a>(
    guard: &'a mut Option<MlxWorker>,
    requested_model: &str,
) -> Result<&'a mut MlxWorker, String> {
    let (model_id, model_path) = resolve_model_path(requested_model)?;
    if let Some(w) = guard.as_ref()
        && w.model_id == model_id
    {
        return Ok(guard.as_mut().expect("checked Some"));
    }

    *guard = None;

    let (py, envs) = find_mlx_python()?;
    let mut cmd = Command::new(&py);
    cmd.args([
        "-u",
        "-c",
        MLX_TRANSLATE_WORKER_PY,
        model_path.to_string_lossy().as_ref(),
    ])
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .stderr(Stdio::null())
    .kill_on_drop(true);
    for (k, v) in envs {
        cmd.env(k, v);
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("로컬 MLX 번역 워커 실행 실패: {e}"))?;
    let stdin = child
        .stdin
        .take()
        .ok_or_else(|| "번역 워커 stdin 열기 실패".to_owned())?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "번역 워커 stdout 열기 실패".to_owned())?;
    let mut reader = BufReader::new(stdout);

    let mut line = String::new();
    let n = reader
        .read_line(&mut line)
        .await
        .map_err(|e| format!("번역 모델 로딩 응답 실패: {e}"))?;
    if n == 0 {
        return Err(format!("번역 모델({model_id}) 로딩 중 워커가 종료되었습니다"));
    }
    let ready: ReadyMsg = serde_json::from_str(&line)
        .map_err(|e| format!("번역 워커 초기화 응답 파싱 실패: {e}"))?;
    if !ready.ready {
        return Err(format!(
            "번역 모델({model_id}) 로딩 실패: {}",
            ready.error.unwrap_or_else(|| "알 수 없는 오류".to_owned())
        ));
    }

    *guard = Some(MlxWorker {
        model_id,
        _child: child,
        stdin,
        stdout: reader,
    });
    Ok(guard.as_mut().expect("just inserted"))
}

fn lang_name(code: &str) -> &'static str {
    match code {
        "ja" => "Japanese",
        "en" => "English",
        _ => "Korean",
    }
}

pub fn resolve_auto_target(stt_lang: &str, text: &str) -> &'static str {
    match stt_lang {
        "ko" => "ja",
        "ja" | "en" => "ko",
        _ => {
            let mut hangul = 0usize;
            let mut kana = 0usize;
            for ch in text.chars() {
                match ch {
                    '\u{AC00}'..='\u{D7A3}' | '\u{1100}'..='\u{11FF}' | '\u{3130}'..='\u{318F}' => {
                        hangul += 1;
                    }
                    '\u{3040}'..='\u{309F}' | '\u{30A0}'..='\u{30FF}' => {
                        kana += 1;
                    }
                    _ => {}
                }
            }
            if hangul > 0 && hangul >= kana {
                "ja"
            } else {
                "ko"
            }
        }
    }
}

pub async fn translate_text(text: &str, target_lang: &str, model: &str) -> Result<String, String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }

    let mut guard = WORKER.lock().await;
    let worker = ensure_worker(&mut guard, model).await?;

    let req = json!({
        "text": trimmed,
        "target": lang_name(target_lang),
    })
    .to_string();

    if let Err(e) = worker.stdin.write_all(format!("{req}\n").as_bytes()).await {
        *guard = None;
        return Err(format!("번역 요청 전송 실패: {e}"));
    }
    if let Err(e) = worker.stdin.flush().await {
        *guard = None;
        return Err(format!("번역 요청 플러시 실패: {e}"));
    }

    let mut resp_line = String::new();
    match worker.stdout.read_line(&mut resp_line).await {
        Ok(0) => {
            *guard = None;
            return Err("로컬 번역 워커가 예기치 않게 종료되었습니다".to_owned());
        }
        Err(e) => {
            *guard = None;
            return Err(format!("번역 응답 수신 실패: {e}"));
        }
        Ok(_) => {}
    }

    let parsed: RespMsg = serde_json::from_str(&resp_line)
        .map_err(|e| format!("번역 응답 파싱 실패: {e}"))?;
    if let Some(err) = parsed.error {
        return Err(format!("번역 오류: {err}"));
    }
    Ok(strip_thinking(&parsed.text.unwrap_or_default()))
}

fn strip_thinking(raw: &str) -> String {
    let mut s = raw.trim();
    if let Some(end) = s.find("</think>") {
        s = s[end + "</think>".len()..].trim();
    }
    s.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}
