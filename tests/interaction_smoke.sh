#!/bin/sh
# Xvfb + WM, pa tests/interaction_smoke.py. Treba python-xlib i xdotool.
set -e
cd "$(dirname "$0")/.."
BIN=${WAVEWM_BIN:-target/debug/wavewm}
export HOME=$(mktemp -d)
mkdir -p "$HOME/.config/wavewm"
cp data/themes.toml "$HOME/.config/wavewm/themes.toml"
Xvfb :96 -noreset -screen 0 1280x800x24 >/dev/null 2>&1 &
XPID=$!
trap 'kill $WM_PID $XPID 2>/dev/null; rm -rf "$HOME"' EXIT
sleep 1
export DISPLAY=:96
"$BIN" >/tmp/wavewm-interaction.log 2>&1 &
WM_PID=$!
sleep 1
python3 -I tests/interaction_smoke.py
