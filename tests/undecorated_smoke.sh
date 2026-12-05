#!/bin/sh
# Xvfb + WM sa praznim HOME-om, pa tests/undecorated_smoke.py. Treba python-xlib.
set -e
cd "$(dirname "$0")/.."
BIN=${WAVEWM_BIN:-target/debug/wavewm}
export HOME=$(mktemp -d)
mkdir -p "$HOME/.config/wavewm"
cp data/themes.toml "$HOME/.config/wavewm/themes.toml"
Xvfb :97 -noreset -screen 0 1280x800x24 >/dev/null 2>&1 &
XPID=$!
trap 'kill $WM_PID $XPID 2>/dev/null; rm -rf "$HOME"' EXIT
sleep 1
export DISPLAY=:97
"$BIN" >/tmp/wavewm-undec.log 2>&1 &
WM_PID=$!
sleep 1
python3 -I tests/undecorated_smoke.py
