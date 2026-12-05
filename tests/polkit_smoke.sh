#!/bin/sh
# wavewm-polkit sa PRAVIM polkitd-om i pkexec-om: korisnik `lwmtest` (član admin grupe) pokreće pkexec,
# naš prozor pita lozinku, a proveru radi polkit-agent-helper-1 (root) preko PAM-a.
# Treba root, polkitd, pkexec, dbus-daemon, Xvfb, python-xlib, xdotool.
#   WAVEWM_DESKTOP_DIR=/tmp/db sh tests/polkit_smoke.sh
set -e
cd "$(dirname "$0")/.."
BIN=${WAVEWM_BIN:-target/debug/wavewm}
AGENT=${WAVEWM_DESKTOP_DIR:-build/desktop}/wavewm-polkit
skip() { echo "SKIP: $1"; exit 0; }
[ "$(id -u)" = 0 ] || skip "treba root (korisnik za test, sistemski D-Bus, polkitd)"
POLKITD=$(ls /usr/lib/polkit-1/polkitd /usr/libexec/polkitd 2>/dev/null | head -1)
[ -n "$POLKITD" ] || skip "nema polkitd"
command -v pkexec >/dev/null || skip "nema pkexec"
[ -x "$AGENT" ] || { echo "FAIL: nema $AGENT (WAVEWM_DESKTOP_DIR)"; exit 1; }

# admin grupa po distribuciji (Arch: wheel, Debian/Ubuntu: sudo)
ADMIN=wheel; getent group wheel >/dev/null || ADMIN=sudo
TUSER=lwmtest; TPASS=tajna-lozinka-42
id "$TUSER" >/dev/null 2>&1 || useradd -m -s /bin/sh -c "WaveWM Test" "$TUSER"
echo "$TUSER:$TPASS" | chpasswd
usermod -aG "$ADMIN" "$TUSER"

STARTED=""
# sistemski D-Bus mora stvarno odgovarati (ostatak socketa posle pada nije dovoljan)
if ! dbus-send --system --dest=org.freedesktop.DBus --print-reply / org.freedesktop.DBus.GetId >/dev/null 2>&1; then
    rm -f /run/dbus/system_bus_socket /run/dbus/pid
    mkdir -p /run/dbus; dbus-daemon --system --fork; STARTED="$STARTED dbus"; sleep 0.5
    pkill -x polkitd 2>/dev/null || true       # stari polkitd je bio na mrtvom busu
fi
if ! pgrep -x polkitd >/dev/null; then
    "$POLKITD" --no-debug >/tmp/wavewm-polkit-smoke-polkitd.log 2>&1 & STARTED="$STARTED polkitd"; sleep 1.5
fi

P=$(mktemp -d /tmp/lwm-polkit.XXXXXX); chmod 777 "$P"
export HOME=$(mktemp -d)
mkdir -p "$HOME/.config/wavewm"
cp data/themes.toml "$HOME/.config/wavewm/themes.toml"
printf '[autostart]\napps = []\n' > "$HOME/.config/wavewm/config.toml"
Xvfb :88 -ac -noreset -screen 0 1280x800x24 >/dev/null 2>&1 &
XPID=$!
cleanup() {
    touch "$P/stop"; pkill -u "$TUSER" -x wavewm-polkit 2>/dev/null || true
    kill $WM_PID $XPID 2>/dev/null || true
    case "$STARTED" in *polkitd*) pkill -x polkitd || true;; esac
    rm -rf "$P" "$HOME"
}
trap cleanup EXIT
sleep 1
export DISPLAY=:88
"$BIN" >/tmp/wavewm-polkit-smoke-wm.log 2>&1 &
WM_PID=$!
sleep 1

# „vozač“ (kao lwmtest): pokreće pkexec za svaki zahtev $P/req.N i upisuje izlazni kod u $P/rc.N.
# Agent je prijavljen baš za njega (bez logind-a nema sesije), a pkexec traži dozvolu za roditelja.
cat > "$P/driver.sh" <<EOF
echo \$\$ > $P/shpid
while :; do
    for f in $P/req.*; do
        [ -f "\$f" ] || continue
        n=\${f##*.}; rm -f "\$f"
        pkexec /usr/bin/touch $P/out.\$n & echo \$! > $P/pid.\$n
    done
    for pf in $P/pid.*; do
        [ -f "\$pf" ] || continue
        n=\${pf##*.}; p=\$(cat "\$pf")
        if [ ! -d /proc/\$p ] || grep -q '^State:.*Z' /proc/\$p/status 2>/dev/null; then
            wait \$p; echo \$? > $P/rc.\$n; rm -f "\$pf"
        fi
    done
    [ -f $P/stop ] && exit 0
    sleep 0.1
done
EOF
su "$TUSER" -s /bin/sh -c "sh $P/driver.sh" &
for i in 1 2 3 4 5 6 7 8 9 10; do [ -s "$P/shpid" ] && break; sleep 0.2; done
SH=$(cat "$P/shpid")

P="$P" SH="$SH" AGENT="$AGENT" TUSER="$TUSER" TPASS="$TPASS" python3 -I tests/polkit_smoke.py
kill -0 $WM_PID || { echo "FAIL: WM je umro"; exit 1; }
echo "ALL OK"
