#!/bin/sh
# Memorija i X resursi u dužem radu: 10 krugova (30 prozora sa ikonom otvori/zatvori, Alt+Tab, runner, sledeća
# pozadina, SIGHUP reload, obaveštenja). RSS WM-a ne sme da raste (ranije: +40 MB po promeni pozadine zbog
# glibc arena), a broj X resursa WM-a i broj otvorenih fajlova moraju ostati isti.
cd "$(dirname "$0")/.."
ROOT=$(pwd)
BIN=${WAVEWM_BIN:-target/debug/wavewm}
NOTIFY=$(dirname "$BIN")/wavewm-notify
export HOME=$(mktemp -d)
mkdir -p "$HOME/.config/wavewm" "$HOME/pics"
cp data/themes.toml "$HOME/.config/wavewm/themes.toml"
printf '[autostart]\napps = []\n' > "$HOME/.config/wavewm/config.toml"
python3 -I -c "
from PIL import Image
for i in range(3):
    Image.effect_noise((1920, 1080), 60).convert('RGB').save('$HOME/pics/%d.jpg' % i)
"
cat > "$HOME/.config/wavewm/appearance.toml" <<CFG
[wallpaper]
source = "folder"
folders = ["$HOME/pics"]
order = "sequential"
mode = "fill"
CFG
Xvfb :86 -noreset -screen 0 1280x800x24 >/dev/null 2>&1 &
XPID=$!
trap 'kill $WM $XPID 2>/dev/null; pkill -f "$HOME" 2>/dev/null; rm -rf "$HOME"' EXIT
sleep 1
export DISPLAY=:86
"$BIN" > /tmp/wavewm-memory-smoke.log 2>&1 &
WM=$!
sleep 3
rss() { awk '/VmRSS/{print $2}' /proc/$WM/status; }
fds() { ls /proc/$WM/fd | wc -l; }
xres() { python3 -I -c "
import sys
from Xlib import display
from Xlib.ext import res
d = display.Display(sys.argv[1])
ids = d.res_query_client_ids([{'client': c.resource_base, 'mask': res.LocalClientPIDMask} for c in d.res_query_clients().clients]).ids
n = {}
for v in ids:
    if v.value and v.value[0] == int(sys.argv[2]):
        for t in d.res_query_client_resources(v.spec.client).types:
            k = d.get_atom_name(t.resource_type); n[k] = n.get(k, 0) + t.count
print(sum(n.values()), file=sys.stdout); print(n, file=sys.stderr)
" :86 $WM; }
round() {
    python3 -I tests/leak_windows.py :86 30
    xdotool keydown alt key Tab key Tab keyup alt; sleep 0.2
    xdotool key alt+F2; sleep 0.4; xdotool key Escape; sleep 0.2
    "$BIN" --wallpaper next; sleep 0.8
    kill -HUP $WM; sleep 0.8
    [ -x "$NOTIFY" ] && "$NOTIFY" --send "Test" "telo" --timeout 200 >/dev/null 2>&1
    sleep 0.5
}
round; round; round
R0=$(rss); F0=$(fds); X0=$(xres)
for i in 1 2 3 4 5 6 7; do round; done
R1=$(rss); F1=$(fds); X1=$(xres)
echo "RSS $R0 → $R1 kB, fd $F0 → $F1, X resursi $X0 → $X1"
fail=0
check() { if eval "$2"; then echo "OK   $1"; else echo "FAIL $1"; fail=1; fi; }
check "WM radi posle 10 krugova" "kill -0 $WM"
check "RSS WM-a ne raste (+$((R1 - R0)) kB u 7 krugova, dozvoljeno 4 MB)" "[ $((R1 - R0)) -lt 4096 ]"
check "isti broj otvorenih fajlova" "[ $F1 -le $F0 ]"
check "isti broj X resursa" "[ $X1 -le $X0 ]"
echo; [ $fail = 0 ] && echo "ALL OK" || echo "IMA GREŠAKA"
exit $fail
