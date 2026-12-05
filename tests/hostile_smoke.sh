#!/bin/sh
# Xvfb + WM (debug build: prelivanje brojeva bi srušilo WM), pa tests/hostile_smoke.py.
# Treba python-xlib. Pada ako WM umre ili u logu ima "panicked"/"Interna greška".
set -e
cd "$(dirname "$0")/.."
BIN=${WAVEWM_BIN:-target/debug/wavewm}
export HOME=$(mktemp -d)
mkdir -p "$HOME/.config/wavewm"
cp data/themes.toml "$HOME/.config/wavewm/themes.toml"
printf '[autostart]\napps = []\n' > "$HOME/.config/wavewm/config.toml"
LOG=/tmp/wavewm-hostile.log
Xvfb :89 -noreset -screen 0 1280x800x24 >/dev/null 2>&1 &
XPID=$!
trap 'kill $WM_PID $XPID 2>/dev/null; rm -rf "$HOME"' EXIT
sleep 1
export DISPLAY=:89
"$BIN" >"$LOG" 2>&1 &
WM_PID=$!
sleep 1
python3 -I tests/hostile_smoke.py | tee /tmp/wavewm-hostile.out
kill -0 $WM_PID || { echo "FAIL: WM je umro"; exit 1; }
if grep -qE "panicked|Internal error|Interna greška" "$LOG"; then echo "FAIL: panika u WM-u (v. $LOG)"; exit 1; fi
grep -q "REZULTAT: 0 neuspjelih" /tmp/wavewm-hostile.out || exit 1
echo "ALL OK"
