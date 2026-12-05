#!/bin/sh
# Obavještenja pod Xvfb-om i privatnom D-Bus sesijom: WM pokreće wavewm-notify, kartice se
# slažu gore desno, zamjena, zatvaranje, isticanje, pauza mišem, akcije, red čekanja, DND.
# Treba dbus-run-session, gdbus, python-xlib i xdotool.
set -e
cd "$(dirname "$0")/.."
command -v dbus-run-session >/dev/null || { echo "SKIP: nema dbus-run-session"; exit 0; }
export WAVEWM_BIN=${WAVEWM_BIN:-target/debug/wavewm}
export NOTIFY=${WAVEWM_NOTIFY_BIN:-target/debug/wavewm-notify}
pkill -x wavewm-notify 2>/dev/null || true
export HOME=$(mktemp -d)
mkdir -p "$HOME/.config/wavewm"
cp data/themes.toml "$HOME/.config/wavewm/themes.toml"
printf '[autostart]\napps = []\n' > "$HOME/.config/wavewm/config.toml"
printf '[notifications]\ntimeout = 3\nmax_visible = 3\n' > "$HOME/.config/wavewm/appearance.toml"
Xvfb :87 -noreset -screen 0 1440x900x24 >/dev/null 2>&1 &
XPID=$!
trap 'kill $XPID 2>/dev/null; pkill -x wavewm-notify 2>/dev/null || true; pkill -f "$HOME" 2>/dev/null || true; rm -rf "$HOME"' EXIT
sleep 1
export DISPLAY=:87
dbus-run-session -- sh -c '
  "$WAVEWM_BIN" > /tmp/wavewm-notify-smoke-wm.log 2>&1 &
  WM=$!
  gdbus monitor --session --dest org.freedesktop.Notifications > "$HOME/signals.log" 2>&1 &
  MON=$!
  sleep 1.5
  python3 -I tests/notify_smoke.py; RC=$?
  kill $MON $WM 2>/dev/null
  pkill -x wavewm-notify 2>/dev/null
  exit $RC'
if grep -q "panicked" /tmp/wavewm-notify-smoke-wm.log; then echo "FAIL: panika"; exit 1; fi
echo "ALL OK"
