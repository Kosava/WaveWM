#!/bin/sh
# Widgeti (sat, vrijeme, sistem, Pomodoro, odbrojavanje) i vrijeme u runneru pod Xvfb-om, bez mreže (keš se podmetne).
# WAVEWM_DESKTOP_DIR = folder gdje su izgrađeni wavewm-desktop/wavewm-menu (cmake build desktop/).
set -e
cd "$(dirname "$0")/.."
BIN=${WAVEWM_BIN:-target/debug/wavewm}
DDIR=${WAVEWM_DESKTOP_DIR:-build/desktop}
if [ ! -x "$DDIR/wavewm-desktop" ]; then echo "SKIP: nema $DDIR/wavewm-desktop"; exit 0; fi
export HOME=$(mktemp -d)
mkdir -p "$HOME/.config/wavewm" "$HOME/.cache/wavewm"
cp data/themes.toml "$HOME/.config/wavewm/themes.toml"
printf '[autostart]\napps = []\n' > "$HOME/.config/wavewm/config.toml"
printf 'theme = "nordic-light"\n[desktop]\nicons = false\n[widgets]\nclock = true\nweather = true\nposition = "top-right"\n[weather]\nsource = "own"\ncity = "Novi Sad"\nlatitude = 45.25\nlongitude = 19.84\n' \
  > "$HOME/.config/wavewm/appearance.toml"
NOW=$(date +%s)
cat > "$HOME/.cache/wavewm/weather.json" <<JSON
{"city":"Novi Sad","lat":45.25,"lon":19.84,"units":"C","fetched":$NOW,"temp":7.4,"feels":4.2,"humidity":81,"wind":12.3,
 "code":3,"is_day":true,"description":"Oblačno","icon":"weather-overcast","symbol":"☁",
 "daily":[{"date":"2026-11-19","day":"Čet","code":3,"min":2.2,"max":9.1,"description":"Oblačno","icon":"weather-overcast","symbol":"☁"},
          {"date":"2026-11-20","day":"Pet","code":61,"min":4.9,"max":8.0,"description":"Kiša","icon":"weather-showers","symbol":"🌧"}]}
JSON
Xvfb :88 -noreset -screen 0 1280x800x24 >/dev/null 2>&1 &
XPID=$!
trap 'kill $WM $XPID 2>/dev/null; pkill -x wavewm-notify 2>/dev/null || true; pkill -f "$HOME" 2>/dev/null || true; rm -rf "$HOME"' EXIT
sleep 1
export DISPLAY=:88 PATH="$DDIR:$PATH"
"$BIN" > /tmp/wavewm-widgets-smoke.log 2>&1 &
WM=$!
sleep 3
fail=0
check() { if eval "$2"; then echo "OK   $1"; else echo "FAIL $1"; fail=1; fi; }
check "WM pokreće wavewm-desktop zbog widgeta (ikonice isključene)" "pgrep -x wavewm-desktop >/dev/null"
for i in 1 2 3 4 5 6 7 8 9 10; do xdotool search --name '^wavewm-desktop$' >/dev/null 2>&1 && break; sleep 0.5; done
sleep 1
check "prozor radne površine postoji" "xdotool search --name '^wavewm-desktop$' >/dev/null"
# widget sata/vremena je gore desno: tamo mora biti nešto nacrtano (maska ga ne smije odsjeći)
ffmpeg -loglevel error -y -draw_mouse 0 -f x11grab -video_size 1280x800 -i :88 -frames:v 1 "$HOME/s.png"
check "widgeti su nacrtani gore desno, ostatak ekrana je prazan" "python3 -I -c \"
from PIL import Image
im = Image.open('$HOME/s.png').convert('RGB')
# pozadina kartice sata levo od teksta (cifre sata zavise od trenutnog vremena)
light = [p for p in (im.getpixel((x, y)) for x in range(968, 990, 3) for y in range(40, 110, 5)) if sum(p) > 300]
assert len(light) > 30, len(light)                                     # svijetla kartica (Nordic Light)
assert sum(im.getpixel((300, 400))) < 30, im.getpixel((300, 400))     # nema ikonica ni pozadine
\""
# talas 1: sistem, Pomodoro, odbrojavanje (bez sata i vremena: kolona počinje sistemom)
printf 'theme = "nordic-light"\n[desktop]\nicons = false\n[widgets]\nsystem = true\npomodoro = true\npomodoro_work = 25\ncountdown = true\ncountdown_label = "Rok"\ncountdown_to = "2099-01-01 00:00"\nposition = "top-right"\n' \
  > "$HOME/.config/wavewm/appearance.toml"
xprop -root -f _WAVEWM_RELOAD 32c -set _WAVEWM_RELOAD $(date +%s)
sleep 2.5
ffmpeg -loglevel error -y -draw_mouse 0 -f x11grab -video_size 1280x800 -i :88 -frames:v 1 "$HOME/s2.png"
cp "$HOME/s2.png" /tmp/wavewm-widgets-smoke.png 2>/dev/null || true
check "sistem, Pomodoro i odbrojavanje su nacrtani jedan ispod drugog" "python3 -I -c \"
from PIL import Image
im = Image.open('$HOME/s2.png').convert('RGB')
def light(y0, y1):
    return sum(1 for x in range(966, 1000, 3) for y in range(y0, y1, 4) if sum(im.getpixel((x, y))) > 300)
assert light(25, 150) > 40, ('sistem', light(25, 150))
assert light(175, 290) > 40, ('pomodoro', light(175, 290))
assert light(320, 390) > 30, ('odbrojavanje', light(320, 390))
assert light(440, 700) == 0, ('ispod kolone', light(440, 700))
\""
# „Kreni“ (prvo dugme Pomodoro kartice): stanje se upisuje u ~/.local/state/wavewm/pomodoro.json
BTN=$(python3 -I -c "
from PIL import Image
im = Image.open('$HOME/s2.png').convert('RGB')
# dugme u boji akcenta (tamnije od kartice) u levom delu Pomodoro kartice
for y in range(170, 320):
    row = [x for x in range(975, 1070) if sum(im.getpixel((x, y))) < 400 and im.getpixel((x, y))[2] > im.getpixel((x, y))[0] + 25]
    if len(row) > 60: print(sum(row) // len(row), y + 6); break
")
check "dugme „Kreni“ je pronađeno ($BTN)" "[ -n '$BTN' ]"
xdotool mousemove $BTN click 1
sleep 1.5
check "klik na „Kreni“ pokreće Pomodoro (stanje u pomodoro.json)" "grep -q '\"endsAt\":1[0-9]' '$HOME/.local/state/wavewm/pomodoro.json'"

# redosled ([widgets] order): Pomodoro na vrh → dugme „Kreni“ je više nego pre; maska prati nove položaje
sed -i 's|^position = .*|position = "top-right"\norder = ["pomodoro", "system", "countdown"]|' "$HOME/.config/wavewm/appearance.toml"
xprop -root -f _WAVEWM_RELOAD 32c -set _WAVEWM_RELOAD $(date +%s)
sleep 2.5
ffmpeg -loglevel error -y -draw_mouse 0 -f x11grab -video_size 1280x800 -i :88 -frames:v 1 "$HOME/s3.png"
BTN2=$(python3 -I -c "
from PIL import Image
im = Image.open('$HOME/s3.png').convert('RGB')
for y in range(20, 320):
    row = [x for x in range(975, 1070) if sum(im.getpixel((x, y))) < 400 and im.getpixel((x, y))[2] > im.getpixel((x, y))[0] + 25]
    if len(row) > 60: print(y + 6); break
")
Y1=$(echo $BTN | cut -d' ' -f2)
check "redosled iz postavki: Pomodoro na vrhu kolone (dugme na y=$BTN2, ranije $Y1)" "[ -n '$BTN2' ] && [ '$BTN2' -lt '$Y1' ]"
check "posle promene redosleda nema rupa u koloni" "python3 -I -c \"
from PIL import Image
im = Image.open('$HOME/s3.png').convert('RGB')
light = lambda y0, y1: sum(1 for x in range(966, 1000, 3) for y in range(y0, y1, 4) if sum(im.getpixel((x, y))) > 300)
assert light(25, 150) > 40 and light(175, 290) > 40 and light(320, 390) > 30, (light(25, 150), light(175, 290), light(320, 390))
\""

# talas 2: beleška i To-Do (kolona: beleška 18–214, zadaci od 226; polje „Novi zadatak“ ~71 px niže)
printf 'theme = "nordic-light"\n[desktop]\nicons = false\n[widgets]\nnote = true\ntodo = true\nposition = "top-right"\n' \
  > "$HOME/.config/wavewm/appearance.toml"
xprop -root -f _WAVEWM_RELOAD 32c -set _WAVEWM_RELOAD $(date +%s)
sleep 2.5
xdotool mousemove 1100 120 click 1; sleep 0.5
xdotool type --delay 15 "Kupiti hleb"; sleep 1.2
check "klik na belešku i kucanje: tekst je u ~/.local/share/wavewm/note.txt" "grep -qx 'Kupiti hleb' '$HOME/.local/share/wavewm/note.txt'"
xdotool key Escape
xdotool mousemove 1100 297 click 1; sleep 0.5
xdotool type --delay 15 "Prvi zadatak"; xdotool key Return; sleep 0.3
xdotool type --delay 15 "Drugi zadatak"; xdotool key Return; sleep 0.8
check "To-Do: Enter dodaje zadatke (todo.json)" "python3 -I -c \"import json; i = json.load(open('$HOME/.local/share/wavewm/todo.json'))['items']; assert [x['text'] for x in i] == ['Prvi zadatak', 'Drugi zadatak'], i\""
printf 'Iz editora\n' > "$HOME/.local/share/wavewm/note.txt"; sleep 1.2
ffmpeg -loglevel error -y -draw_mouse 0 -f x11grab -video_size 1280x800 -i :88 -frames:v 1 "$HOME/s4.png"
cp "$HOME/s4.png" /tmp/wavewm-widgets-smoke-2.png 2>/dev/null || true
check "beleška i zadaci su nacrtani (beleška žuta)" "python3 -I -c \"
from PIL import Image
im = Image.open('$HOME/s4.png').convert('RGB')
r, g, b = im.getpixel((1200, 190))
assert r > 230 and g > 220 and b < 200, (r, g, b)
assert sum(1 for x in range(966, 1000, 3) for y in range(240, 330, 4) if sum(im.getpixel((x, y))) > 300) > 30
\""

# talas 3: čaj (prvi u koloni), svetski sat, smene, citat
printf 'theme = "nordic-light"\n[desktop]\nicons = false\n[widgets]\ntea = true\nworld_clock = true\nworld_zones = ["Asia/Tokyo", "America/New_York"]\nshifts = true\nshift_pattern = "D, N, O"\nshift_start = "2026-01-01"\nquote = true\norder = ["tea", "world", "shifts", "quote"]\nposition = "top-right"\n' \
  > "$HOME/.config/wavewm/appearance.toml"
xprop -root -f _WAVEWM_RELOAD 32c -set _WAVEWM_RELOAD $(date +%s)
sleep 2.5
ffmpeg -loglevel error -y -draw_mouse 0 -f x11grab -video_size 1280x800 -i :88 -frames:v 1 "$HOME/s5.png"
cp "$HOME/s5.png" /tmp/wavewm-widgets-smoke-3.png 2>/dev/null || true
check "čaj, svetski sat, smene i citat su nacrtani jedan ispod drugog" "python3 -I -c \"
from PIL import Image
im = Image.open('$HOME/s5.png').convert('RGB')
col = [y for y in range(10, 790, 2) if sum(im.getpixel((970, y))) > 300]
assert len(col) > 200, len(col)          # četiri kartice (oko 540 px visine, bez razmaka)
assert sum(im.getpixel((500, 400))) < 30  # ostatak ekrana prazan
\""
# prvo dugme čaja (Zeleni · 3 min): kartica od y=18, dugmad ~38 px niže
xdotool mousemove 1040 73 click 1; sleep 1
check "klik na vrstu čaja pokreće tajmer (tea.json)" "python3 -I -c \"import json; t = json.load(open('$HOME/.local/state/wavewm/tea.json')); assert t['endsAt'] > 0 and t['total'] == 180 and t['name'] == 'Green', t\""

# mnogo widgeta: kolona se prelama u sledeću, ništa ne ide ispod donje ivice radne površine
printf 'theme = "nordic-light"\n[desktop]\nicons = false\n[widgets]\nclock = true\nsystem = true\npomodoro = true\ncountdown = true\nnote = true\ntodo = true\nworld_clock = true\nshifts = true\ntea = true\nquote = true\nposition = "top-right"\n' \
  > "$HOME/.config/wavewm/appearance.toml"
xprop -root -f _WAVEWM_RELOAD 32c -set _WAVEWM_RELOAD $(date +%s)
sleep 2.5
ffmpeg -loglevel error -y -draw_mouse 0 -f x11grab -video_size 1280x800 -i :88 -frames:v 1 "$HOME/s6.png"
check "mnogo widgeta: druga kolona, ništa ispod donje ivice" "python3 -I -c \"
from PIL import Image
im = Image.open('$HOME/s6.png').convert('RGB')
second = sum(1 for y in range(20, 780, 4) if sum(im.getpixel((800, y))) > 300)
bottom = sum(1 for x in range(600, 1270, 4) if sum(im.getpixel((x, 795))) > 300)
assert second > 30, ('druga kolona', second)
assert bottom == 0, ('ispod ivice', bottom)
\""
# slobodno: ručica ⠿ (vidi se kad je miš na kartici) prevlači sat; položaj se pamti
sed -i 's/^position = .*/position = "top-right"\nlayout = "free"/' "$HOME/.config/wavewm/appearance.toml"
xprop -root -f _WAVEWM_RELOAD 32c -set _WAVEWM_RELOAD $(date +%s)
sleep 2.5
xdotool mousemove 1150 60; sleep 0.4; xdotool mousemove 1245 33; sleep 0.4
xdotool mousedown 1; for i in $(seq 1 15); do xdotool mousemove_relative -- -40 20; sleep 0.03; done; sleep 0.2; xdotool mouseup 1; sleep 1
check "slobodno: prevučen widget pamti položaj (widget-positions.json)" "python3 -I -c \"import json; p = json.load(open('$HOME/.config/wavewm/widget-positions.json')); assert 'clock' in p and p['clock'][0] < 700 and p['clock'][1] > 200, p\""

# isključeni widgeti: program se gasi
printf 'theme = "nordic-light"\n[desktop]\nicons = false\n' > "$HOME/.config/wavewm/appearance.toml"
xprop -root -f _WAVEWM_RELOAD 32c -set _WAVEWM_RELOAD $(date +%s)
sleep 2
check "bez ikonica i widgeta wavewm-desktop se gasi" "! pgrep -x wavewm-desktop >/dev/null"
check "WM radi" "kill -0 $WM"
grep -q panicked /tmp/wavewm-widgets-smoke.log && { echo "FAIL panika"; fail=1; }
[ $fail = 0 ] && echo "ALL OK"
exit $fail
