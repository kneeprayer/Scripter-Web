# Scripter Web

[English](README.md) | **한국어** | [日本語](README-jp.md)

실시간 음성인식(STT) 및 실시간 다국어 자막 번역 웹 애플리케이션입니다.
별도의 외부 HTTP 추론 서버 없이 **Apple Silicon Metal GPU 내장 Whisper(`whisper-rs`)**, **Parakeet-TDT-0.6B-v2(MLX)**, **로컬 MLX LLM 번역**을 직접 호출하며, macOS 내장 **CoreAudio Process Tap 루프백**으로 화상회의·동영상 재생 음성을 바로 인식합니다.

## 주요 기능

- **PC 재생음 루프백 기본 지원 (macOS 14.2+)**
  - 가상 오디오 드라이버(BlackHole 등) 설치 없이 화상회의(Zoom/Meet/Teams)·유튜브·스트리밍 음성을 실시간 캡처
  - 입력 소스 3종: `PC 재생음 (루프백)`(기본값), `PC 재생음 + 마이크`, `마이크만`
  - 루프백 장비 선택: 전체 시스템 오디오, 개별 출력 장치별 루프백, 가상/하드웨어 입력 장치
- **실시간 음성인식 (직접 추론, HTTP 경유 없음)**
  - 언어: `자동`, `한국어`, `일본어`, `영어`
  - 자동 모델 선택: 한국어·일본어·자동은 내장 Metal GPU `Whisper (large-v3-turbo-q5_0)`, 영어는 초고속 `Parakeet-TDT-0.6B-v2 (MLX)` 자동 전환 (설정에서 수동 선택 가능)
- **실시간 로컬 MLX 번역**
  - 번역 언어: `자동 (한→일 / 일·영→한)`, `한국어`, `일본어`, `영어`
  - 로컬 디스크의 MLX 모델(기본 `gemma-3-12b-it-4bit` 등)을 파이프로 직접 호출
- **자막 디자인 및 레이아웃 커스터마이징**
  - `[디자인]` 통합 설정: 배경 색상(블랙/화이트/크로마 그린/크로마 블루), 자막 박스 배경 불투명도(기본 20%), 원문·번역 각각의 폰트/크기/색상 및 **개별 최대 줄 수(1~6줄, 기본 2줄 · 초과 시 자동 초기화)**
  - `[자막 영역]`: 5가지 위치 프리셋(아래/위/중앙/왼쪽/오른쪽) 및 마우스 드래그·모서리 리사이즈 직접 편집
  - 전체화면 시 상단 HUD 자동 숨김(상단 마우스 호버/터치 시 표시)
- **앱 UI 다국어 지원**
  - 시스템 설정 언어 자동 감지 + `한국어` / `日本語` / `English` 즉시 전환
- **단축키 지원**
  - 라이브 시작/중지(`⌘⇧L`), 번역 켜기/끄기(`⌘⇧T`), 자막 지우기(`⌘⇧K`), 음성/번역 언어 전환(`⌘⇧S`, `⌘⇧D`) 및 설정 내 커스텀 변경

## 요구 사항

- **macOS 14.2+** (Apple Silicon 권장, CoreAudio Process Tap 루프백 및 Metal GPU 가속)
- **Rust** (Edition 2024 지원 최신 stable toolchain) 및 **CMake / Xcode Command Line Tools**
- **Whisper GGML 모델** (`~/local_llm/models/whisper/`):
  - 예: `ggml-large-v3-turbo-q5_0.bin` (기본 다국어), `ggml-distil-large-v3.bin` (영어 선택)
- **로컬 MLX 번역 환경** (선택 · 번역 기능 사용 시):
  - `mlx-lm`이 설치된 Python 환경 (`SCRIPTER_MLX_PYTHON` 또는 `~/ltx-2-mlx-venv/bin/python`)
  - 로컬 MLX 모델 (예: HuggingFace 캐시 `mlx-community/gemma-3-12b-it-4bit` 또는 `~/local_llm/models/`)
- **Parakeet-TDT-0.6B-v2 (선택 · 영어 초고속 STT)**:
  - `parakeet-mlx`가 설치된 Python 환경 (`SCRIPTER_PARAKEET_DIR/parakeet-venv/bin/python` 또는 `~/rea-handson/scripter/parakeet-venv/bin/python`)

## 설치 및 실행 방법

### 1. 저장소 클론 및 빌드

```bash
git clone https://github.com/kneeprayer/Scripter-Web.git
cd Scripter-Web
cargo build --release
```

### 2. 패키징 설치 및 ON/OFF 제어 (권장)

```bash
./install.sh
```

설치 후 터미널 또는 메뉴바 앱(`/Applications/ScripterWeb.app`)에서 켜고 끌 수 있습니다.

```bash
scripter-web on       # 시작 (http://127.0.0.1:3100)
scripter-web status   # 상태 확인
scripter-web off      # 종료
scripter-web logs     # 로그 보기
```

직접 실행하려면 `./target/release/scripter`를 실행합니다. 기본 주소는 `http://127.0.0.1:3100`이며, 브라우저 또는 RemotePad의 `Scripter` 페이지에서 접속해 `라이브 시작하기`를 클릭하면 됩니다.

### 3. 환경 변수 (선택)

| 환경 변수 | 설명 | 기본값 |
| --- | --- | --- |
| `SCRIPTER_ADDR` | 바인드 주소 및 포트 | `127.0.0.1:3100` |
| `SCRIPTER_WHISPER_MODEL` | 기본 Whisper `.bin` 모델 경로 | `~/local_llm/models/whisper/ggml-large-v3-turbo-q5_0.bin` |
| `SCRIPTER_LLM_MODEL` | 기본 MLX 번역 모델 ID | `gemma-3-12b-it-4bit` |
| `SCRIPTER_MLX_PYTHON` | `mlx-lm` 실행용 Python 경로 | `~/ltx-2-mlx-venv/bin/python` |
| `SCRIPTER_PARAKEET_DIR` | `parakeet-venv`가 위치한 상위 디렉토리 | `~/rea-handson/scripter` |

## 권한 안내

- PC 재생음 루프백을 처음 사용할 때 macOS가 **화면 및 시스템 오디오 녹음** 권한을 요청할 수 있습니다. 터미널(또는 실행 앱)에 권한을 허용해 주세요.
- 마이크 모드를 사용할 경우 브라우저의 마이크 권한을 허용해 주세요.
