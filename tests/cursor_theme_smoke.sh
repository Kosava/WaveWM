#!/bin/sh
# Promena teme kursora u postavkama mora da stigne i do Qt programa koji već rade (WavePanel), i posle
# restarta ili pada WM-a. Qt (>= 6.5) sluša XSETTINGS „Gtk/CursorThemeName“, ali prozor sa podešavanjima
# nađe samo pri svom pokretanju: zato taj prozor mora da preživi restart WM-a (xsettings.rs).
# Treba Qt >= 6.5 za Python (PySide6 ili PyQt6); WAVEWM_PYTHON = python sa njim.
cd "$(dirname "$0")/.."
ROOT=$(pwd)
BIN=${WAVEWM_BIN:-$ROOT/target/debug/wavewm}
PY=${WAVEWM_PYTHON:-python3}
if ! "$PY" -c "
try:
    from PySide6.QtCore import qVersion
except ImportError:
    from PyQt6.QtCore import qVersion
import sys; v = tuple(int(x) for x in qVersion().split('.')[:2]); sys.exit(0 if v >= (6, 5) else 1)
" 2>/dev/null; then echo "SKIP: nema PySide6/PyQt6 sa Qt >= 6.5 ($PY)"; exit 0; fi
export HOME=$(mktemp -d)
mkdir -p "$HOME/.config/wavewm" "$HOME/.icons"
python3 -I tests/cursor_probe.py --theme "$HOME/.icons/TestRed"
cp data/themes.toml "$HOME/.config/wavewm/"
printf '[autostart]\napps = ["%s %s/tests/cursor_panel.py"]\n' "$PY" "$ROOT" > "$HOME/.config/wavewm/config.toml"
theme() { printf '[cursor]\ntheme = "%s"\nsize = 24\n' "$1" > "$HOME/.config/wavewm/appearance.toml"; }
theme Adwaita
Xvfb :84 -noreset -screen 0 1280x800x24 >/dev/null 2>&1 & XP=$!
trap 'kill $WM $XP 2>/dev/null; pkill -f "$ROOT/tests/cursor_panel.py"; rm -rf "$HOME"' EXIT
sleep 1
export DISPLAY=:84
LOG=/tmp/wavewm-cursor-smoke.log
"$BIN" > $LOG 2>&1 & WM=$!
sleep 5
fail=0
check() { if eval "$2"; then echo "OK   $1"; else echo "FAIL $1"; fail=1; fi; }
red() { python3 -I tests/cursor_probe.py :84 "$1" "$2"; }      # 576 = ceo kursor 24×24 crven
all_red() { [ "$(red 100 20)" = 576 ] && [ "$(red 300 20)" = 576 ] && [ "$(red 500 20)" = 576 ] && [ "$(red 700 400)" = 576 ]; }
none_red() { [ "$(red 100 20)" = 0 ] && [ "$(red 300 20)" = 0 ] && [ "$(red 500 20)" = 0 ] && [ "$(red 700 400)" = 0 ]; }
restart() {   # $1 = signal; wavewm-session bi ga pokrenuo ponovo, a autostart (panel) se ne ponavlja
    kill -"$1" $WM; wait $WM 2>/dev/null; sleep 0.5
    WAVEWM_RESTARTED=1 "$BIN" >> $LOG 2>&1 & WM=$!; sleep 3
}

check "panel radi, kursor iz teme Adwaita" "pgrep -f '$ROOT/tests/cursor_panel.py' >/dev/null && none_red"
theme TestRed; kill -HUP $WM; sleep 2
check "Primeni: nova tema nad dugmetom, strelicom, praznim delom panela i rootom" "all_red"
restart TERM
theme Adwaita; kill -HUP $WM; sleep 2
check "posle restarta WM-a panel prati promenu teme" "none_red"
restart KILL
theme TestRed; kill -HUP $WM; sleep 2
check "posle pada WM-a (kill -9) panel prati promenu teme" "all_red"
check "isti XSETTINGS prozor posle oba restarta" "[ \$(grep -c 'XSETTINGS manager active (kept' $LOG) = 2 ]"
echo; [ $fail = 0 ] && echo "ALL OK" || echo "IMA GREŠAKA"
exit $fail
