#!/bin/bash
# Scripter Web을 빌드해 독립 서비스 패키지(CLI + launchd + 메뉴바 앱)로 설치한다.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
ctl_dir="$HOME/local_llm/scripter-web"
meta_dir="$HOME/local_llm/.scripter-web"
servers="$meta_dir/servers"
run_dir="$meta_dir/run"
logs_dir="$ctl_dir/logs"
install_env="$meta_dir/install.env"
export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin"

echo "1) Scripter Web 바이너리 빌드 중..."
(cd "$here" && nice -n 10 cargo build --release)

mkdir -p "$ctl_dir" "$servers" "$run_dir" "$logs_dir" "$HOME/.local/bin"

if [[ ! -f "$install_env" ]]; then
  echo "SCRIPTER_PORT=3100" > "$install_env"
fi

# 실행 중인 파일 위에 직접 덮어쓰지 않고 임시 파일 후 원자적으로 교체한다.
cp "$here/target/release/scripter" "$servers/.new"
chmod 755 "$servers/.new"
codesign --force --sign - "$servers/.new" >/dev/null 2>&1 || true
mv "$servers/.new" "$servers/scripter-web"

cp "$here/scripts/scripter-web" "$ctl_dir/scripter-web"
chmod 755 "$ctl_dir/scripter-web"
ln -sf "$ctl_dir/scripter-web" "$HOME/.local/bin/scripter-web"

# 이미 켜져 있었다면 새 바이너리로 재시작한다.
svc="gui/$(id -u)/local.scripter.web"
if launchctl print "$svc" >/dev/null 2>&1; then
  launchctl kickstart -k "$svc"
fi

echo "2) ScripterWeb 메뉴바 앱 빌드 및 설치 중..."
bundle="/Applications/ScripterWeb.app"
id="local.scripter.web.bar"
if [[ -e "$bundle" && "$(plutil -extract CFBundleIdentifier raw "$bundle/Contents/Info.plist" 2>/dev/null)" != "$id" ]]; then
  echo "ERROR: $bundle 은(는) 다른 앱이라 교체하지 않았습니다." >&2
  exit 1
fi

new="$here/target/ScripterWeb.app"
rm -rf "$new"
mkdir -p "$new/Contents/MacOS" "$new/Contents/Resources"
cp "$here/bar/Info.plist" "$new/Contents/Info.plist"
swiftc -O -framework Cocoa "$here/bar/main.swift" -o "$new/Contents/MacOS/scripter-web-bar"
codesign --force --sign - "$new"
codesign --verify --strict "$new"

opens=
if [[ ! -e "$bundle" ]] || pkill -x scripter-web-bar 2>/dev/null; then opens=1; fi
rm -rf "$bundle"
ditto "$new" "$bundle"
rm -rf "$new"
if [[ -n "$opens" ]]; then
  for _ in {1..20}; do pgrep -x scripter-web-bar >/dev/null || break; sleep 0.2; done
  open "$bundle"
fi

echo "설치 완료:"
echo "  - 제어 스크립트: $ctl_dir/scripter-web (심볼릭 링크: ~/.local/bin/scripter-web)"
echo "  - 서버 바이너리: $servers/scripter-web"
echo "  - 메뉴바 앱:     $bundle"
