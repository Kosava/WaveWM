"""Srpska latinica → ćirilica za prevode WaveWM-a (po/sr@latin.po → po/sr.po).

Prevodi se samo srpski tekst. Ostaje latinicom: putanje i fajlovi (~/.config/…, *.png), komande i opcije
(wavewm --shot, xprop WM_CLASS), oznake za zamenu (%1, %n), tasteri (Super+Enter, Alt+Tab, Ctrl+F),
skraćenice (GTK, DPI, RGB), reči sa slovima kojih nema u srpskoj azbuci (q, w, x, y: Widgeti, WaveWM) i
poznata imena programa (Firefox, qt6ct, picom…).
"""
import re

PAIRS = [("Lj", "Љ"), ("LJ", "Љ"), ("lj", "љ"), ("Nj", "Њ"), ("NJ", "Њ"), ("nj", "њ"),
         ("Dž", "Џ"), ("DŽ", "Џ"), ("dž", "џ")]
SINGLE = dict(zip("ABVGDĐEŽZIJKLMNOPRSTĆUFHCČŠabvgdđežzijklmnoprstćufhcčš",
                  "АБВГДЂЕЖЗИЈКЛМНОПРСТЋУФХЦЧШабвгдђежзијклмнопрстћуфхцчш"))

# imena i tehničke reči koje se ne pišu ćirilicom (poredi se bez obzira na veličinu slova)
KEEP = {
    "wavewm", "wavepanel", "linuxwm", "firefox", "chromium", "vlc", "picom", "dunst", "qt", "gtk", "qt6ct", "kvantum",
    "xprop", "xclip", "ffmpeg", "curl", "inter", "papirus", "openbox", "steam", "kitty", "alacritty", "polkit",
    "pkexec", "xsettings", "xsettingsd", "xinput", "libinput", "setxkbmap", "fontconfig", "xft", "ubuntu", "escape",
    "enter", "esc", "caps", "lock", "print", "shift", "ctrl", "alt", "super", "win", "tab", "open",
    "meteo", "hinting", "antialiasing", "fill", "scale", "max", "center", "tile", "pgup", "pgdown", "linux",
    "manager", "gnome", "lxqt", "policykit", "daemon", "settings", "notify", "send", "status", "blank", "saver",
    "full", "window", "area", "shot", "record", "urgency", "critical", "icon", "nm", "applet", "mimeapps",
    "list", "jpeg", "png", "webp", "bmp", "lcd", "oled", "dpi", "rgb", "bgr", "osd", "dpms", "pam", "mime",
    "touchpad", "to", "do", "word", "of", "the", "day", "clock", "arc", "dark", "classic", "light", "intel",
    "amd", "nvidia", "x11", "xorg", "wayland", "calamares", "systemd", "dbus", "rterm", "dropdown", "thunar",
    "pcmanfm", "dolphin", "nautilus", "rofi", "dmenu", "xdg", "general", "config", "toml", "json", "txt", "en", "sr",
    "screenshots", "screenshot", "screen", "scroll", "share", "appearance", "fullscreen", "tt", "desktop", "widgets",
}
# pozajmljenice koje ipak imaju ćirilični oblik
LOAN = {"widget": "виџет", "widgeti": "виџети", "widgeta": "виџета", "widgete": "виџете", "widgetima": "виџетима",
        "widgetu": "виџету", "widgetom": "виџетом", "sticky": "стики", "runner": "ранер", "runnera": "ранера",
        "runneru": "ранеру", "snap": "снап", "titlebar": "титлбар"}

# delovi teksta koji ostaju netaknuti u celini
_PROTECT = re.compile(
    r"(\b\w+ = \"[^\"]*\"|\b\w+@\w+|(?:(?<=^)|(?<=[\s(„\">]))~?/[\w.\-~*]+(?:/[\w.\-~*]+)*|[\w\-]+\.(?:toml|json|txt|png|jpe?g|webp|bmp|conf|list|desktop|po|md)\b|"
    r"--?[a-z][\w\-]*|%[0-9n]|<[^>]+>|&\w+;|\b[\w]+(?:\+[\w`…\d]+)+|[A-Z]{2,}[\w]*|\$\w+|https?://\S+|\bwavewm[\w\-]*|\[\w+\])")


def _word(w: str) -> str:
    low = w.lower()
    if low in LOAN:
        c = LOAN[low]
        return c[:1].upper() + c[1:] if w[:1].isupper() else c
    if low in KEEP or re.search(r"[qwxyQWXY0-9]", w) or (w.isupper() and len(w) > 1):
        return w
    out, i = "", 0
    while i < len(w):
        two = w[i:i + 2]
        hit = next((c for l, c in PAIRS if two == l), None)
        if hit:
            out += hit
            i += 2
            continue
        out += SINGLE.get(w[i], w[i])
        i += 1
    return out


# ceo tekst koji je srpska skraćenica (oznake smena, msgctxt "shift"), a ne tehnička oznaka kao RGB
WHOLE = {"GO": "ГО"}


def to_cyrillic(text: str) -> str:
    if text in WHOLE:
        return WHOLE[text]
    out, pos = [], 0
    for m in _PROTECT.finditer(text):
        out.append(_plain(text[pos:m.start()]))
        out.append(m.group(0))
        pos = m.end()
    out.append(_plain(text[pos:]))
    return "".join(out)


def _plain(text: str) -> str:
    return re.sub(r"[A-Za-zČĆŠŽĐčćšžđ][A-Za-z0-9ČĆŠŽĐčćšžđ]*", lambda m: _word(m.group(0)), text)


if __name__ == "__main__":
    for t in ["Primeni", "Gore levo", "Prozor za administratorsku lozinku u boji teme (wavewm-polkit)",
              "Upisuje se u ~/.config/mimeapps.list, pa važi za xdg-open i Firefox.", "Super+Enter otvara terminal",
              "uključeno %1 od %2", "Widgeti na radnoj površini", "Nova godina — Njujork, Ljubljana, Džakarta",
              "Tema Qt programa (qt6ct)", "Ctrl+Print = početak/kraj snimanja videa (treba ffmpeg)"]:
        print(t, "→", to_cyrillic(t))
