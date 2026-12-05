#!/bin/sh
# Zaključavanje ekrana pod Xvfb-om: pogrešna lozinka, otključavanje, jedna instanca, ostaje na vrhu,
# prečice WM-a ne rade dok je zaključano, i bez zaključavanja kad tastaturu drži drugi program.
# Treba root (PAM test servisi u /etc/pam.d), python-xlib i xdotool.
set -e
cd "$(dirname "$0")/.."
BIN=${WAVEWM_BIN:-target/debug/wavewm}
LOCK=${WAVEWM_LOCK_BIN:-target/debug/wavewm-lock}
if [ ! -w /etc/pam.d ]; then echo "SKIP: /etc/pam.d nije upisiv (treba root)"; exit 0; fi
printf 'auth required pam_permit.so\n' > /etc/pam.d/wavewm-lock-test-permit
printf 'auth required pam_deny.so\n' > /etc/pam.d/wavewm-lock-test-deny
printf 'auth optional pam_echo.so Nalog je privremeno zaključan\nauth required pam_deny.so\n' > /etc/pam.d/wavewm-lock-test-msg
export HOME=$(mktemp -d)
mkdir -p "$HOME/.config/wavewm"
cp data/themes.toml "$HOME/.config/wavewm/themes.toml"
printf '[autostart]\napps = []\n' > "$HOME/.config/wavewm/config.toml"
export XDG_RUNTIME_DIR="$HOME"
Xvfb :86 -noreset -screen 0 1280x800x24 >/dev/null 2>&1 &
XPID=$!
trap 'kill $WM_PID $XPID 2>/dev/null; rm -f /etc/pam.d/wavewm-lock-test-*; rm -rf "$HOME"' EXIT
sleep 1
export DISPLAY=:86
"$BIN" >/tmp/wavewm-lock-smoke-wm.log 2>&1 &
WM_PID=$!
sleep 1
LOCK="$LOCK" python3 -I tests/lock_smoke.py
kill -0 $WM_PID || { echo "FAIL: WM je umro"; exit 1; }
echo "ALL OK"
