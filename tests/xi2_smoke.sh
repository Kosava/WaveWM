#!/bin/sh
# Firefox/GTK sa XInput2 (BUG-002/013/014): klik, točkić i prevlačenje u AKTIVNOM prozoru ne smeju
# programu da stignu kao „miš je izašao pa ušao“ (Leave/Enter od grab-a WM-a). Treba python sa
# PyGObject + GTK3 (Arch: python-gobject gtk3), xdotool, Xvfb.
set -e
cd "$(dirname "$0")/.."
BIN=${WAVEWM_BIN:-target/debug/wavewm}
PY=""
for p in python3 python3.12 python3.13 python3.11; do
    command -v $p >/dev/null 2>&1 && $p -I -c "import gi; gi.require_version('Gtk','3.0'); from gi.repository import Gtk" 2>/dev/null && { PY=$p; break; }
done
[ -n "$PY" ] || { echo "SKIP: nema PyGObject/GTK3"; exit 0; }
L=$(mktemp)
export HOME=$(mktemp -d)
mkdir -p "$HOME/.config/wavewm"; cp data/themes.toml "$HOME/.config/wavewm/"
printf '[autostart]\napps = []\n' > "$HOME/.config/wavewm/config.toml"
Xvfb :93 -noreset -screen 0 1280x800x24 >/dev/null 2>&1 & XP=$!
trap 'kill $GP $WP $XP 2>/dev/null || true; cp "$L" /tmp/claude-0/xi2-last.log; rm -rf "$HOME" "$L"' EXIT
sleep 1; export DISPLAY=:93
"$BIN" >/tmp/wavewm-xi2.log 2>&1 & WP=$!; sleep 1
(cd /tmp && $PY -I "$OLDPWD/tests/xi2_probe.py") > "$L" 2>&1 & GP=$!; sleep 2
X() { xdotool "$@"; }
X mousemove 300 250; X click 1; sleep 0.5          # fokus (u neaktivnom prozoru WM sme da „uhvati“ klik)
for i in 1 2 3 4 5 6 7 8 9 10; do X mousemove $((300+i*10)) 260; sleep 0.05; done
X mousemove 160 200; X mousedown 1; for i in 1 2 3 4 5 6 7 8; do X mousemove $((160+i*40)) $((200+i*8)); sleep 0.08; done
sleep 0.3; X mouseup 1; sleep 0.4
X mousemove 400 300; X click 5; sleep 0.2; X click 5; sleep 0.2; X click 5; sleep 0.2; X click 2; sleep 0.6
after=$(sed -n '/^release/,$p' "$L")                # sve posle prvog klika
set +e
fails=0
check() { if [ "$2" = 0 ]; then echo "PASS $1"; else echo "FAIL $1 $3"; fails=$((fails+1)); fi; }
echo "$after" | grep -q "^cross"; [ $? != 0 ]; check "nema Leave/Enter pri kliku, točkiću i prevlačenju u aktivnom prozoru" $? "$(echo "$after" | grep -c '^cross') prelaza"
echo "$after" | grep -q "select_while_drag"; check "selekcija se crta dok se prevlači" $?
[ "$(echo "$after" | grep -c '^scroll')" -ge 3 ]; check "točkić skroluje (3 koraka)" $?
kill -0 $WP; check "WM radi" $?
echo; echo "$fails neuspjelih"; [ $fails = 0 ] && echo "ALL OK"
exit $fails
