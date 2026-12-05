#!/bin/sh
# Xvfb + WM sa [[rules]] u appearance.toml, pa tests/rules_smoke.py. Treba python-xlib.
set -e
cd "$(dirname "$0")/.."
BIN=${WAVEWM_BIN:-target/debug/wavewm}
export HOME=$(mktemp -d)
mkdir -p "$HOME/.config/wavewm"
cp data/themes.toml "$HOME/.config/wavewm/themes.toml"
cat > "$HOME/.config/wavewm/appearance.toml" <<'TOML'
[workspaces]
count = 3

[[rules]]
class = "ruleapp"
workspace = 2
width = 500
height = 350
above = true
titlebar = false

[[rules]]
title = "Plutajuci"
sticky = true
skip_taskbar = true

[[rules]]
class = "bigapp"
maximized = true

[[rules]]
class = "forced"
titlebar = true
TOML
Xvfb :98 -noreset -screen 0 1280x800x24 >/dev/null 2>&1 &
XPID=$!
trap 'kill $WM_PID $XPID 2>/dev/null; rm -rf "$HOME"' EXIT
sleep 1
export DISPLAY=:98
"$BIN" >/tmp/wavewm-rules.log 2>&1 &
WM_PID=$!
sleep 1
python3 -I tests/rules_smoke.py
