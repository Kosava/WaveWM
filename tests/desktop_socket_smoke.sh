#!/bin/sh
# Socket radne površine (`wavewm-desktop --rename/--properties`) je u $XDG_RUNTIME_DIR, samo za vlasnika;
# veliki unos bez kraja reda se odbacuje, a radna površina radi dalje.
cd "$(dirname "$0")/.."
DDIR=${WAVEWM_DESKTOP_DIR:-build/desktop}
if [ ! -x "$DDIR/wavewm-desktop" ]; then echo "SKIP: nema $DDIR/wavewm-desktop"; exit 0; fi
export HOME=$(mktemp -d)
export XDG_RUNTIME_DIR="$HOME/run"
mkdir -p "$XDG_RUNTIME_DIR" "$HOME/.config/wavewm" "$HOME/Desktop"
chmod 700 "$XDG_RUNTIME_DIR"
printf '[desktop]\nicons = true\n' > "$HOME/.config/wavewm/appearance.toml"
Xvfb :88 -noreset -screen 0 1024x700x24 >/dev/null 2>&1 &
XPID=$!
trap 'kill $D $XPID 2>/dev/null; rm -rf "$HOME"' EXIT
sleep 1
export DISPLAY=:88
touch "$HOME/start"
"$DDIR/wavewm-desktop" >/dev/null 2>&1 &
D=$!
sleep 2.5
fail=0
check() { if eval "$2"; then echo "OK   $1"; else echo "FAIL $1"; fail=1; fi; }
SOCK="$XDG_RUNTIME_DIR/wavewm-desktop.sock"
check "socket je u \$XDG_RUNTIME_DIR" "[ -S '$SOCK' ]"
check "nema novog socketa radne površine u /tmp" "[ -z \"\$(find /tmp -maxdepth 1 -name 'wavewm-desktop-*' -newer '$HOME/start' 2>/dev/null)\" ]"
check "--rename stiže do radne površine" "'$DDIR/wavewm-desktop' --rename nepostojeci"
python3 -I -c "
import socket, sys
s = socket.socket(socket.AF_UNIX); s.connect(sys.argv[1]); s.sendall(b'x' * 100000)
s.settimeout(3)
try:
    while s.recv(4096): pass
except OSError: pass
" "$SOCK"
check "posle 100 kB smeća proces i dalje radi" "kill -0 $D"
check "i dalje prima komande" "'$DDIR/wavewm-desktop' --properties nepostojeci"
echo; [ $fail = 0 ] && echo "ALL OK" || echo "IMA GREŠAKA"
exit $fail
