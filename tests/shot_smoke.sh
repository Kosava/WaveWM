#!/bin/sh
# Xvfb + WM: wavewm --shot (full, window, area bez miša -> otkazano) i --record (start/stop, treba ffmpeg).
set -e
cd "$(dirname "$0")/.."
BIN=${WAVEWM_BIN:-target/debug/wavewm}
export HOME=$(mktemp -d)
mkdir -p "$HOME/.config/wavewm"
cp data/themes.toml "$HOME/.config/wavewm/themes.toml"
printf '[screenshot]\ndir = "%s/snimci"\nnotify = false\nfps = 10\n' "$HOME" > "$HOME/.config/wavewm/appearance.toml"
Xvfb :97 -noreset -screen 0 800x600x24 >/dev/null 2>&1 &
XPID=$!
trap 'kill $WM_PID $XPID 2>/dev/null; rm -rf "$HOME"' EXIT
sleep 1
export DISPLAY=:97
"$BIN" >/tmp/wavewm-shot.log 2>&1 &
WM_PID=$!
sleep 1
fail() { echo "FAIL: $1"; exit 1; }
png_size() { python3 -c "import struct,sys;d=open(sys.argv[1],'rb').read();assert d[:8]==b'\x89PNG\r\n\x1a\n';print(*struct.unpack('>II',d[16:24]))" "$1"; }

"$BIN" --shot full --out "$HOME/full.png" >/dev/null || fail "shot full"
[ "$(png_size "$HOME/full.png")" = "800 600" ] || fail "full dimenzije"
echo "ok shot full 800x600"

"$BIN" --shot full >/dev/null || fail "shot default dir"
ls "$HOME"/snimci/Screenshot_*.png >/dev/null 2>&1 || fail "default folder iz postavki"
echo "ok shot u folder iz postavki"

python3 -I - <<'PY' &
import time
from Xlib import X, display
d=display.Display(); s=d.screen()
w=s.root.create_window(100,100,300,200,0,s.root_depth,X.InputOutput,background_pixel=0xff0000,event_mask=X.StructureNotifyMask)
w.set_wm_name("shotwin"); w.map(); d.sync(); time.sleep(6)
PY
sleep 1
xdotool search --name shotwin windowfocus >/dev/null 2>&1 || true
sleep 0.5
"$BIN" --shot window --out "$HOME/win.png" >/dev/null || fail "shot window"
set -- $(png_size "$HOME/win.png")
[ "$1" -ge 300 ] && [ "$1" -lt 800 ] && [ "$2" -ge 200 ] && [ "$2" -lt 600 ] || fail "window dimenzije $1x$2"
echo "ok shot window ${1}x${2}"

"$BIN" --shot area --delay 0 --out "$HOME/area.png" >/dev/null 2>&1 &
APID=$!
sleep 1
xdotool mousemove 50 60 mousedown 1 mousemove 150 160 mouseup 1
wait $APID || fail "shot area"
[ "$(png_size "$HOME/area.png")" = "100 100" ] || fail "area dimenzije $(png_size "$HOME/area.png")"
echo "ok shot area 100x100"

if command -v ffmpeg >/dev/null; then
  "$BIN" --record full --out "$HOME/v.mp4" >/dev/null 2>&1 || fail "record start"
  sleep 2
  "$BIN" --record full >/dev/null 2>&1 || fail "record stop"
  sleep 1
  [ -s "$HOME/v.mp4" ] || fail "mp4 prazan"
  echo "ok record start/stop"
else
  echo "skip record (nema ffmpeg)"
fi
echo "SVE OK"
