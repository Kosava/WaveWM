#!/bin/sh
# Podiže Xvfb + WM sa praznim XDG_CONFIG_HOME i pokreće live_settings_smoke.py. Treba python-xlib.
set -e
cd "$(dirname "$0")/.."
BIN=${WAVEWM_BIN:-target/debug/wavewm}
export HOME=$(mktemp -d)
export XDG_CONFIG_HOME="$HOME/.config"
mkdir -p "$XDG_CONFIG_HOME/wavewm"
: > "$XDG_CONFIG_HOME/wavewm/appearance.toml"
cp data/themes.toml "$XDG_CONFIG_HOME/wavewm/themes.toml"
Xvfb :97 -noreset -screen 0 1280x800x24 >/dev/null 2>&1 &
XPID=$!
trap 'kill $WM_PID $XPID 2>/dev/null; rm -rf "$HOME"' EXIT
sleep 1
export DISPLAY=:97
"$BIN" >/tmp/wavewm-live.log 2>&1 &
WM_PID=$!
export WM_PID
sleep 1
python3 -I tests/live_settings_smoke.py
