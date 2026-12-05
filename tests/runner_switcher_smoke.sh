#!/bin/sh
# Xvfb + WM + 4 prozora; runner i Alt+Tab preko xdotool-a. Treba python-xlib i xdotool.
set -e
cd "$(dirname "$0")/.."
BIN=${WAVEWM_BIN:-target/debug/wavewm}
export HOME=$(mktemp -d)
mkdir -p "$HOME/.config/wavewm"
cp data/themes.toml "$HOME/.config/wavewm/themes.toml"
printf '[autostart]\napps = []\n' > "$HOME/.config/wavewm/config.toml"
Xvfb :84 -noreset -screen 0 1600x900x24 >/dev/null 2>&1 &
XPID=$!
trap 'kill $WINS $WM_PID $XPID 2>/dev/null; rm -rf "$HOME"' EXIT
sleep 1
export DISPLAY=:84
"$BIN" >/tmp/wavewm-runner-smoke.log 2>&1 &
WM_PID=$!
sleep 1
python3 -I tests/runner_switcher_wins.py > /tmp/wavewm-runner-wins.log 2>&1 &
WINS=$!
sleep 2
python3 -I tests/runner_switcher_smoke.py
kill -0 $WM_PID || { echo "FAIL: WM je umro"; exit 1; }
if grep -qE "panicked|Internal error|Interna greška" /tmp/wavewm-runner-smoke.log; then echo "FAIL: panika"; exit 1; fi
echo "ALL OK"
