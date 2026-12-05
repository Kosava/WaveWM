#!/bin/sh
# Opcije komandne linije: --version, --help, --check-config. Ne treba X server.
#   sh tests/cli_smoke.sh            (koristi target/debug/wavewm ili $WAVEWM_BIN)
cd "$(dirname "$0")/.."
BIN=${WAVEWM_BIN:-target/debug/wavewm}
fails=0
ok()   { echo "PASS $1"; }
fail() { echo "FAIL $1 ${2:+($2)}"; fails=$((fails+1)); }
check() { if [ "$2" = 0 ]; then ok "$1"; else fail "$1" "$3"; fi; }

unset DISPLAY
HOME=$(mktemp -d); export HOME
trap 'rm -rf "$HOME"' EXIT
mkdir -p "$HOME/.config/wavewm"
CFG="$HOME/.config/wavewm/config.toml"
APP="$HOME/.config/wavewm/appearance.toml"
cp data/themes.toml "$HOME/.config/wavewm/themes.toml"
rm -f "$CFG" "$APP"

# ---- verzija: jedan izvor (korenski Cargo.toml)
CARGO_V=$(grep -Po '^version\s*=\s*"\K[^"]+' Cargo.toml | head -1)
OUT=$("$BIN" --version); [ "$OUT" = "wavewm $CARGO_V" ]; check "--version = verzija iz Cargo.toml ($CARGO_V)" $? "$OUT"
OUT=$("$BIN" -V);        [ "$OUT" = "wavewm $CARGO_V" ]; check "-V isto" $? "$OUT"
for c in wm-core wm-config wm-theme wm-titlebar; do
    grep -q '^version.workspace = true' crates/$c/Cargo.toml; check "$c koristi verziju radnog prostora" $?
done
"$BIN" --help | grep -q -- '--check-config'; check "--help opisuje --check-config" $?
"$BIN" --bogus >/dev/null 2>&1; [ $? = 2 ]; check "nepoznata opcija vraća 2" $?

# ---- jezik za instalere: --language-code i wavewm-set-default-language (spisak iz po/LINGUAS)
OUT=$("$BIN" --language-code de_AT.UTF-8);       [ "$OUT" = de ];       check "--language-code de_AT.UTF-8 = de" $? "$OUT"
OUT=$("$BIN" --language-code sr_RS.UTF-8@latin); [ "$OUT" = sr@latin ]; check "--language-code sr_RS@latin = sr@latin" $? "$OUT"
OUT=$("$BIN" --language-code pt_PT.UTF-8);       [ "$OUT" = pt_BR ];    check "--language-code pt_PT = pt_BR" $? "$OUT"
"$BIN" --language-code ja_JP.UTF-8 >/dev/null; [ $? = 1 ]; check "--language-code ja_JP: nije preveden (kod 1)" $?
N=$("$BIN" --language-code | wc -l); L=$(grep -v '^#' po/LINGUAS | wc -w)
[ "$N" = $((L + 1)) ]; check "--language-code bez oznake: engleski + svi iz po/LINGUAS ($N)" $? "$N"
ROOT=$(mktemp -d)
WAVEWM_ROOT=$ROOT WAVEWM_BIN=$BIN sh packaging/wavewm-set-default-language uk_UA.UTF-8 >/dev/null
grep -qx 'language = "uk"' "$ROOT/etc/xdg/wavewm/appearance.toml"; check "set-default-language uk_UA → uk" $?
mkdir -p "$ROOT/etc"; echo 'LANG="ja_JP.UTF-8"' > "$ROOT/etc/locale.conf"
WAVEWM_ROOT=$ROOT WAVEWM_BIN=$BIN sh packaging/wavewm-set-default-language >/dev/null
grep -qx 'language = "auto"' "$ROOT/etc/xdg/wavewm/appearance.toml"; check "set-default-language: neprevedeni locale → auto" $?
rm -rf "$ROOT"

# ---- check-config: nema fajlova → u redu, ništa se ne piše
OUT=$("$BIN" --check-config); RC=$?
check "bez fajlova: izlazni kod 0" $RC "$RC"
[ -z "$(find "$HOME" -name '*.toml' ! -name themes.toml)" ]; check "--check-config ne pravi config.toml/appearance.toml" $?
echo "$OUT" | grep -q "does not exist"; check "javlja da fajlovi ne postoje" $?

# ---- ispravan config + appearance
printf '[general]\nfocus_follows_mouse = false\n[workspaces]\ncount = 3\nnames = ["a","b","c"]\n' > "$CFG"
printf 'theme = "dracula"\n[windows]\ntitlebar_height = 40\n' > "$APP"
OUT=$("$BIN" --check-config); RC=$?
check "ispravni fajlovi: kod 0" $RC "$OUT"
echo "$OUT" | grep -q "workspaces:      3 (a, b, c)"; check "prikazuje efektivne radne prostore" $?
echo "$OUT" | grep -q "theme:           dracula"; check "appearance.toml nadjačava temu" $?

# ---- greška u config.toml
printf '[general\nfocus_follows_mouse = true\n' > "$CFG"
OUT=$("$BIN" --check-config); RC=$?
[ "$RC" = 1 ]; check "pokvaren config.toml: kod 1" $? "$RC"
echo "$OUT" | grep -q "ERRORS" && echo "$OUT" | grep -q "line 1"; check "greška pokazuje liniju" $?

# ---- greška u appearance.toml (tip vrednosti)
printf '' > "$CFG"
printf '[windows]\ntitlebar_height = "velika"\n' > "$APP"
OUT=$("$BIN" --check-config); RC=$?
[ "$RC" = 1 ]; check "pokvaren appearance.toml: kod 1" $? "$RC"

# ---- upozorenja (kod ostaje 0)
printf '[genral]\nx = 1\n[keybinds]\n"super+x" = "exec:definitivno-ne-postoji-xyz"\n"super+y" = "leti"\n' > "$CFG"
printf '[wallpaper]\npath = "/nema/slike.png"\n' > "$APP"
OUT=$("$BIN" --check-config); RC=$?
check "upozorenja ne menjaju izlazni kod (0)" $RC "$RC"
for needle in "\[genral\]" "definitivno-ne-postoji-xyz" "unknown action 'leti'" "/nema/slike.png"; do
    echo "$OUT" | grep -q -- "$needle"; check "upozorenje: $needle" $?
done

# ---- podrazumevani programi (wavewm --launch ULOGA --print)
A="$HOME/.local/share/applications"; mkdir -p "$A" "$HOME/bin"
printf '[Desktop Entry]\nType=Application\nName=Chromium\nExec=chromium %%U\n' > "$A/chromium.desktop"
printf '[Desktop Entry]\nType=Application\nName=kitty\nExec=kitty\nCategories=TerminalEmulator;\n' > "$A/kitty.desktop"
printf '# moje\n[Default Applications]\nx-scheme-handler/https=nema.desktop;chromium.desktop;\n' > "$HOME/.config/mimeapps.list"
printf '[apps]\nterminal = "kitty.desktop"\n' > "$APP"
: > "$CFG"
touch "$HOME/bin/thunar"; chmod +x "$HOME/bin/thunar"
L() { XDG_DATA_DIRS=/nema XDG_CONFIG_DIRS=/nema PATH="$HOME/bin:/usr/bin:/bin" "$BIN" --launch "$@" 2>&1; }
[ "$(L browser --print)" = chromium ]; check "--launch browser: iz mimeapps.list (preskače neinstaliran)" $? "$(L browser --print)"
[ "$(L terminal --print)" = kitty ]; check "--launch terminal: iz [apps] terminal" $? "$(L terminal --print)"
[ "$(L files --print)" = thunar ]; check "--launch files: poznati program iz PATH-a kad nije podešen" $? "$(L files --print)"
printf '[apps]\n' > "$APP"; printf 'foot.desktop\n' > "$HOME/.config/xdg-terminals.list"
printf '[Desktop Entry]\nType=Application\nName=foot\nExec=foot\n' > "$A/foot.desktop"
[ "$(L terminal --print)" = foot ]; check "--launch terminal: iz xdg-terminals.list" $? "$(L terminal --print)"
L torrent >/dev/null; [ $? = 2 ]; check "--launch nepoznata uloga: kod 2" $?
printf '[keybinds]\n"super+Return" = "app:terminal"\n"super+b" = "app:browser"\n' > "$CFG"; : > "$APP"
OUT=$("$BIN" --check-config 2>&1)
echo "$OUT" | grep -q "unknown action"; [ $? != 0 ]; check "--check-config prihvata app:terminal / app:browser" $? "$OUT"

# ---- prelazak sa LinuxWM (stari folderi → novi, veza na starom mestu, stare komande u config.toml)
M=$(mktemp -d)
mkdir -p "$M/.config/linuxwm" "$M/.local/share/linuxwm" "$M/.local/state/wavewm"
printf 'root_menu_command = "linuxwm-menu"\n[wallpaper]\npath = "/home/x/linuxwm/a.jpg"\n' > "$M/.config/linuxwm/config.toml"
printf 'moja beleška' > "$M/.local/share/linuxwm/note.txt"
OUT=$(env -u XDG_CONFIG_HOME -u XDG_STATE_HOME -u XDG_DATA_HOME -u XDG_CACHE_HOME HOME="$M" "$BIN" --migrate)
[ -f "$M/.config/wavewm/config.toml" ] && [ -L "$M/.config/linuxwm" ]; check "migracija: ~/.config/linuxwm → ~/.config/wavewm (+ veza)" $? "$OUT"
grep -q '"wavewm-menu"' "$M/.config/wavewm/config.toml" && grep -q '/home/x/linuxwm/a.jpg' "$M/.config/wavewm/config.toml"
check "migracija: komande zamenjene, putanje netaknute" $?
[ "$(cat "$M/.local/share/wavewm/note.txt")" = "moja beleška" ]; check "migracija: beleška i zadaci (~/.local/share)" $?
OUT2=$(HOME="$M" "$BIN" --migrate); [ -z "$OUT2" ]; check "migracija: drugi put ništa ne radi" $? "$OUT2"
rm -rf "$M"

echo; echo "$fails neuspjelih"
[ "$fails" = 0 ]
