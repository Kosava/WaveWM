#!/bin/sh
# Pri prijavi i pri promeni pozadine ikonice i widgeti ne smeju ni na trenutak da stoje na boji prozora radne
# površine (#1a1b26) umesto na pozadini („treptaj“). Snima se oko 100 kadrova u sekundi pod Xvfb-om.
# WAVEWM_DESKTOP_DIR = folder gde su izgrađeni wavewm-desktop/wavewm-menu (cmake build desktop/).
cd "$(dirname "$0")/.."
ROOT=$(pwd)
BIN=${WAVEWM_BIN:-target/debug/wavewm}
DDIR=${WAVEWM_DESKTOP_DIR:-build/desktop}
if [ ! -x "$DDIR/wavewm-desktop" ]; then echo "SKIP: nema $DDIR/wavewm-desktop"; exit 0; fi
export HOME=$(mktemp -d)
mkdir -p "$HOME/.config/wavewm" "$HOME/Desktop" "$HOME/pics"
cp data/themes.toml "$HOME/.config/wavewm/themes.toml"
printf '[autostart]\napps = []\n' > "$HOME/.config/wavewm/config.toml"
# dve slike 2560×1440 (sa šumom, pa se učitavaju kao prave fotografije: WM i radna površina se utrkuju)
python3 -I -c "
from PIL import Image
for i, c in enumerate([(40, 110, 120), (150, 90, 60)]):
    Image.effect_noise((2560, 1440), 60).convert('RGB').point(lambda v, c=c: (v + c[0]) % 256).save('$HOME/pics/%d.jpg' % i)
"
cat > "$HOME/.config/wavewm/appearance.toml" <<CFG
theme = "nordic-light"
[wallpaper]
source = "folder"
folders = ["$HOME/pics"]
order = "sequential"
mode = "fill"
[desktop]
icons = true
[widgets]
clock = true
CFG
for n in Files Terminal Web; do
    printf '[Desktop Entry]\nType=Application\nName=%s\nExec=true\nIcon=utilities-terminal\n' $n > "$HOME/Desktop/$n.desktop"
    chmod +x "$HOME/Desktop/$n.desktop"
done
Xvfb :87 -noreset -screen 0 1280x800x24 >/dev/null 2>&1 &
XPID=$!
trap 'kill $WM $XPID 2>/dev/null; pkill -f "$HOME" 2>/dev/null; pkill -x wavewm-notify 2>/dev/null; rm -rf "$HOME"' EXIT
sleep 1
export DISPLAY=:87 PATH="$DDIR:$(dirname "$BIN"):$PATH"
fail=0
check() { if eval "$2"; then echo "OK   $1"; else echo "FAIL $1"; fail=1; fi; }

python3 -I tests/frame_probe.py :87 9 "$HOME/frames.txt" &
PROBE=$!
sleep 0.2
"$BIN" > /tmp/wavewm-flicker-smoke.log 2>&1 &
WM=$!
sleep 3
"$BIN" --wallpaper next; sleep 2.5
"$BIN" --wallpaper next
wait $PROBE
DARK=$(awk '$2 > 0 {n++} END {print n+0}' "$HOME/frames.txt")
N=$(wc -l < "$HOME/frames.txt")
SHOWN=$(awk '$4 > 0 {n++} END {print n+0}' "$HOME/frames.txt")
check "snimljeno dovoljno kadrova ($N)" "[ $N -gt 100 ]"
check "pozadina i radna površina su se pojavile ($SHOWN kadrova)" "[ $SHOWN -gt 50 ]"
check "nijedan kadar sa bojom prozora umesto pozadine pri startu i dve promene slike ($DARK)" "[ $DARK = 0 ]"
check "WM je pokrenuo wavewm-desktop" "pgrep -x wavewm-desktop >/dev/null"
check "pozadina je postavljena tri puta (start + 2× sledeća)" "[ \$(grep -c 'Wallpaper:' /tmp/wavewm-flicker-smoke.log) -ge 3 ]"
echo; [ $fail = 0 ] && echo "ALL OK" || echo "IMA GREŠAKA"
exit $fail
