# Scripter Web

**English** | [한국어](README-kr.md) | [日本語](README-jp.md)

A standalone live speech-to-text (STT) and real-time multilingual subtitle translation web application for macOS.
It runs **in-process Apple Silicon Metal GPU Whisper (`whisper-rs`)**, **Parakeet-TDT-0.6B-v2 (MLX)**, and **local MLX LLM translation** directly without any external HTTP inference servers, and captures PC playback audio (video meetings, streams, videos) natively via **macOS CoreAudio Process Tap loopback**.

## Features

- **Built-in PC Audio Loopback (macOS 14.2+)**
  - Captures system playback audio (Zoom, Google Meet, Teams, YouTube, streaming) directly with **zero virtual audio drivers** (no BlackHole required)
  - 3 input modes: `PC Audio (Loopback)` (default), `PC Audio + Mic` (real-time mixed), `Mic Only`
  - Selectable loopback targets: All System Audio, individual CoreAudio output devices, or virtual/hardware input devices
- **Direct Local Speech Recognition (No HTTP Server Hop)**
  - Languages: `Auto`, `Korean`, `Japanese`, `English`
  - Auto model switching: in-process Metal GPU `Whisper (large-v3-turbo-q5_0)` for Korean/Japanese/Auto, and ultra-fast `Parakeet-TDT-0.6B-v2 (MLX)` for English (manual override available in Settings)
- **Direct Local MLX Translation**
  - Target languages: `Auto (KO→JA / JA·EN→KO)`, `Korean`, `Japanese`, `English`
  - Runs local MLX models (default: `gemma-3-12b-it-4bit`) directly over dedicated stdin/stdout pipes
- **Design & Layout Customization**
  - Unified **Design** tab: background color presets (Black, White, Chroma Green, Chroma Blue), caption box opacity (default `20%`), independent font/size/color, and **independent max lines (1–6 lines, default `2` each)** for both speech and translation captions (auto-cuts & restarts on overflow)
  - **Caption Area**: 5 position presets (Bottom, Top, Center, Left, Right) plus direct drag & corner-resize box editing
  - Auto-hiding HUD in fullscreen (reappears on top hover or touch)
- **Multilingual App UI**
  - Automatically follows browser/system language with instant switching between `System Default`, `한국어`, `日本語`, and `English`
- **Customizable Keyboard Shortcuts**
  - Start/Stop Live (`⌘⇧L`), Toggle Translation (`⌘⇧T`), Clear Captions (`⌘⇧K`), Cycle Speech/Target Languages (`⌘⇧S`, `⌘⇧D`)

## Requirements

- **macOS 14.2+** (Apple Silicon recommended for Metal GPU & CoreAudio Process Tap loopback)
- **Rust** (stable toolchain supporting Edition 2024), **CMake**, and **Xcode Command Line Tools**
- **Whisper GGML models** in `~/local_llm/models/whisper/`:
  - e.g. `ggml-large-v3-turbo-q5_0.bin` (default multilingual), `ggml-distil-large-v3.bin` (optional English)
- **Local MLX translation environment** (optional, for real-time translation):
  - Python environment with `mlx-lm` installed (`SCRIPTER_MLX_PYTHON` or `~/ltx-2-mlx-venv/bin/python`)
  - Local MLX model (e.g. HuggingFace cache `mlx-community/gemma-3-12b-it-4bit` or `~/local_llm/models/`)
- **Parakeet-TDT-0.6B-v2** (optional, for ultra-fast English STT):
  - Python environment with `parakeet-mlx` installed (`SCRIPTER_PARAKEET_DIR/parakeet-venv/bin/python` or `~/rea-handson/scripter/parakeet-venv/bin/python`)

## Installation & Usage

### 1. Clone and Build

```bash
git clone https://github.com/kneeprayer/Scripter-Web.git
cd Scripter-Web
cargo build --release
```

### 2. Run the Web Server

```bash
./target/release/scripter
```

Open `http://127.0.0.1:3100` in your browser and click **Start Live**.

### 3. Environment Variables (Optional)

| Variable | Description | Default |
| --- | --- | --- |
| `SCRIPTER_ADDR` | Bind address and port | `127.0.0.1:3100` |
| `SCRIPTER_WHISPER_MODEL` | Default Whisper `.bin` model path | `~/local_llm/models/whisper/ggml-large-v3-turbo-q5_0.bin` |
| `SCRIPTER_LLM_MODEL` | Default local MLX translation model ID | `gemma-3-12b-it-4bit` |
| `SCRIPTER_MLX_PYTHON` | Python binary with `mlx-lm` installed | `~/ltx-2-mlx-venv/bin/python` |
| `SCRIPTER_PARAKEET_DIR` | Parent directory containing `parakeet-venv` | `~/rea-handson/scripter` |

## Permissions

- On first loopback capture, macOS will request **Screen & System Audio Recording** permission for your terminal/host app.
- For microphone modes, allow microphone access in your browser.
