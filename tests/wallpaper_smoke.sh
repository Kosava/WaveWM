#!/bin/sh
# Pozadina bez feh-a (wallpaper.rs): jedna slika, načini, folderi i kategorije, redom/nasumično, `--wallpaper next`,
# slajd-šou, različita slika po monitoru, promena monitora, loša slika. Treba python-xlib i python-pillow.
# Sa root-om, Xorg-om i xf86-video-dummy koristi Xorg „dummy“ sa dva monitora (2000x800); inače Xvfb i bez provera po monitoru.
set -e
cd "$(dirname "$0")/.."
BIN=${WAVEWM_BIN:-target/debug/wavewm}
BIN=$(readlink -f "$BIN")
export HOME=$(mktemp -d)
mkdir -p "$HOME/.config/wavewm"
cp data/themes.toml "$HOME/.config/wavewm/themes.toml"
printf '[autostart]\napps = []\n' > "$HOME/.config/wavewm/config.toml"
LOG=/tmp/wavewm-wallpaper.log
D=:79
DUMMY=$(ls /usr/lib/xorg/modules/drivers/dummy_drv.so /usr/lib*/xorg/modules/drivers/dummy_drv.so 2>/dev/null | head -1)
if [ "$(id -u)" = 0 ] && command -v Xorg >/dev/null && [ -n "$DUMMY" ]; then
    Xorg $D -noreset -config "$PWD/tests/xorg-dummy.conf" -logfile /tmp/wavewm-wallpaper-xorg.log >/dev/null 2>&1 &
    XPID=$!; sleep 2
    export DISPLAY=$D
    xrandr --fb 2000x800 2>/dev/null || true
    xrandr --setmonitor left 1000/264x800/211+0+0 none
    xrandr --setmonitor right 1000/264x800/211+1000+0 none
    export WP_MONITORS=2
else
    Xvfb $D -noreset -screen 0 1280x800x24 >/dev/null 2>&1 &
    XPID=$!; sleep 1
    export DISPLAY=$D WP_MONITORS=1
fi
trap 'kill $WM_PID $XPID 2>/dev/null; rm -rf "$HOME"' EXIT
# „minut“ slajd-šoua traje 1 s
WAVEWM_WALLPAPER_MINUTE=1 RUST_LOG=info "$BIN" >"$LOG" 2>&1 &
WM_PID=$!
sleep 1
WAVEWM_BIN_ABS="$BIN" python3 -I tests/wallpaper_smoke.py | tee /tmp/wavewm-wallpaper.out
kill -0 $WM_PID || { echo "FAIL: WM je umro"; exit 1; }
if grep -qE "panicked|Internal error|Interna greška" "$LOG"; then echo "FAIL: panika u WM-u (v. $LOG)"; exit 1; fi
grep -q "REZULTAT: 0 neuspelih" /tmp/wavewm-wallpaper.out || exit 1
echo "ALL OK"
