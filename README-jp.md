# Scripter Web

[English](README.md) | [한국어](README-kr.md) | **日本語**

macOS向けのリアルタイム音声認識（STT）およびリアルタイム多言語字幕翻訳 Web アプリケーションです。
外部 HTTP 推論サーバーを経由せず、**Apple Silicon Metal GPU 内蔵 Whisper（`whisper-rs`）**・**Parakeet-TDT-0.6B-v2（MLX）**・**ローカル MLX LLM 翻訳**を直接実行し、macOS 内蔵の **CoreAudio Process Tap ループバック**で Web 会議や動画配信の音声をそのまま字幕化します。

## 主な機能

- **PC 再生音ループバックを標準搭載（macOS 14.2+）**
  - 仮想オーディオドライバ（BlackHole 等）不要で、Zoom・Google Meet・Teams・YouTube・動画配信の音声をリアルタイム取得
  - 3種類の入力ソース：`PC再生音 (ループバック)`（デフォルト）、`PC再生音 + マイク`、`マイクのみ`
  - ループバック機器選択：システム音声全体、個別の出力デバイス別ループバック、仮想／ハードウェア入力デバイス
- **直接推論によるリアルタイム音声認識（HTTP 経由なし）**
  - 対応言語：`自動`、`韓国語`、`日本語`、`英語`
  - 自動モデル切替：韓国語・日本語・自動は内蔵 Metal GPU `Whisper (large-v3-turbo-q5_0)`、英語は超高速 `Parakeet-TDT-0.6B-v2 (MLX)` を自動選択（設定で手動変更可能）
- **ローカル MLX によるリアルタイム翻訳**
  - 翻訳先言語：`自動 (韓→日 / 日・英→韓)`、`韓国語`、`日本語`、`英語`
  - ローカルの MLX モデル（デフォルト `gemma-3-12b-it-4bit` 等）を専用パイプで直接呼び出し
- **デザインおよびレイアウトのカスタマイズ**
  - `[デザイン]` 統合設定：背景色プリセット（ブラック／ホワイト／クロマグリーン／クロマブルー）、字幕ボックス背景の不透明度（デフォルト 20%）、原文・翻訳それぞれのフォント／サイズ／色、**個別の最大行数（1〜6行、デフォルト 2行・超過時に自動リセット）**
  - `[字幕エリア]`：5種類の配置プリセット（下／上／中央／左／右）およびドラッグ・四隅リサイズによる直接編集
  - 全画面時に上部 HUD を自動非表示（画面上部ホバー／タッチで再表示）
- **アプリ UI の多言語対応**
  - システム言語を自動検出し、`システム設定` / `한국어` / `日本語` / `English` を即時切替
- **ショートカットキー設定**
  - ライブ開始／停止（`⌘⇧L`）、翻訳オン／オフ（`⌘⇧T`）、字幕消去（`⌘⇧K`）、音声／翻訳言語切替（`⌘⇧S`, `⌘⇧D`）を設定画面から自由にカスタマイズ可能

## 動作要件

- **macOS 14.2+**（Metal GPU および CoreAudio Process Tap 対応の Apple Silicon 推奨）
- **Rust**（Edition 2024 対応 stable ツールチェーン）、**CMake**、**Xcode Command Line Tools**
- **Whisper GGML モデル**（`~/local_llm/models/whisper/`）：
  - 例：`ggml-large-v3-turbo-q5_0.bin`（多言語デフォルト）、`ggml-distil-large-v3.bin`（英語向け・任意）
- **ローカル MLX 翻訳環境**（任意・翻訳機能利用時）：
  - `mlx-lm` 導入済みの Python 環境（`SCRIPTER_MLX_PYTHON` または `~/ltx-2-mlx-venv/bin/python`）
  - ローカル MLX モデル（例：HuggingFace キャッシュ `mlx-community/gemma-3-12b-it-4bit` または `~/local_llm/models/`）
- **Parakeet-TDT-0.6B-v2**（任意・英語高速 STT）：
  - `parakeet-mlx` 導入済みの Python 環境（`SCRIPTER_PARAKEET_DIR/parakeet-venv/bin/python` または `~/rea-handson/scripter/parakeet-venv/bin/python`）

## インストールと起動方法

### 1. クローンとビルド

```bash
git clone https://github.com/kneeprayer/Scripter-Web.git
cd Scripter-Web
cargo build --release
```

### 2. Web サーバーの起動

```bash
./target/release/scripter
```

デフォルトでは `http://127.0.0.1:3100` で起動します。ブラウザでアクセスし、**ライブ開始**をクリックしてください。

### 3. 環境変数（任意）

| 環境変数 | 説明 | デフォルト値 |
| --- | --- | --- |
| `SCRIPTER_ADDR` | バインドアドレスとポート | `127.0.0.1:3100` |
| `SCRIPTER_WHISPER_MODEL` | デフォルトの Whisper `.bin` モデルパス | `~/local_llm/models/whisper/ggml-large-v3-turbo-q5_0.bin` |
| `SCRIPTER_LLM_MODEL` | デフォルトの MLX 翻訳モデル ID | `gemma-3-12b-it-4bit` |
| `SCRIPTER_MLX_PYTHON` | `mlx-lm` 実行用 Python パス | `~/ltx-2-mlx-venv/bin/python` |
| `SCRIPTER_PARAKEET_DIR` | `parakeet-venv` がある親ディレクトリ | `~/rea-handson/scripter` |

## 権限について

- PC 再生音ループバックの初回利用時に、macOS から **画面収録とシステムオーディオ録音** の許可が求められる場合があります。実行元アプリ（ターミナル等）を許可してください。
- マイクモードを利用する場合はブラウザのマイク権限を許可してください。
