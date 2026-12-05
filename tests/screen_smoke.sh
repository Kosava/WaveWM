#!/bin/sh
# Gašenje ekrana, zaključavanje i čuvar ekrana posle neaktivnosti (screen.rs) i „ne gasi dok ide video“
# (org.freedesktop.ScreenSaver u wavewm-notify), pod Xvfb-om i privatnom D-Bus sesijom. „Minut“ traje 1 s.
# WM se kopira u privremeni folder sa lažnim wavewm-lock-om (samo upiše da je pokrenut), pa se pravo
# zaključavanje ne pokreće. Treba dbus-run-session, python-xlib, xdotool, xset; python sa gi (PyGObject).
set -e
cd "$(dirname "$0")/.."
command -v dbus-run-session >/dev/null || { echo "SKIP: nema dbus-run-session"; exit 0; }
GIPY=""
for p in python3 /usr/bin/python3 /usr/bin/python3.12 /usr/bin/python3.13; do
    "$p" -c "from gi.repository import Gio" 2>/dev/null && { GIPY=$p; break; }
done
[ -n "$GIPY" ] || { echo "SKIP: nema PyGObject (python-gobject)"; exit 0; }
BIN=${WAVEWM_BIN:-target/debug/wavewm}
export T=$(mktemp -d)
cp "$BIN" "$T/wavewm"
cp "$(dirname "$BIN")/wavewm-notify" "$T/wavewm-notify"
cat > "$T/wavewm-lock" <<EOF
#!/bin/sh
echo \$\$ >> "$T/lock.log"
sleep 3
EOF
chmod +x "$T/wavewm-lock"
export HOME="$T/home" GIPY
mkdir -p "$HOME/.config/wavewm"
cp data/themes.toml "$HOME/.config/wavewm/themes.toml"
printf '[autostart]\napps = []\n' > "$HOME/.config/wavewm/config.toml"
Xvfb :86 -noreset -screen 0 1024x768x24 >/dev/null 2>&1 &
XPID=$!
trap 'kill $XPID 2>/dev/null; pkill -f "$T/" 2>/dev/null || true; rm -rf "$T"' EXIT
sleep 1
export DISPLAY=:86 WAVEWM_SCREEN_MINUTE=1 WAVEWM_INHIBIT_HEARTBEAT_MS=300
dbus-run-session -- sh -c '
  RUST_LOG=info "$T/wavewm" > /tmp/wavewm-screen-smoke.log 2>&1 &
  WM=$!
  sleep 1.5
  python3 -I tests/screen_smoke.py; RC=$?
  kill -0 $WM || { echo "FAIL: WM je umro"; RC=1; }
  kill $WM 2>/dev/null
  exit $RC'
if grep -q "panicked" /tmp/wavewm-screen-smoke.log; then echo "FAIL: panika (v. /tmp/wavewm-screen-smoke.log)"; exit 1; fi
echo "ALL OK"
