#!/usr/bin/env python3
"""Pretvara AudioWave Next teme (resources/themes/*.json) u WaveWM themes.toml.

Upotreba:
    python3 tools/convert_audiowave_themes.py /put/do/audiowave-next/resources/themes data/themes.toml

Mapiranje: window→bg, surface→bg_alt, text→fg, text_muted→fg_dim, error→danger, a naslovna
traka dobija gradijent player_top→player_bottom (kao plejer u AudioWave-u).
"""
import json, sys, pathlib

def h2t(h): h = h.lstrip('#'); return tuple(int(h[i:i+2], 16) for i in (0, 2, 4))
def t2h(t): return '#%02x%02x%02x' % tuple(max(0, min(255, round(v))) for v in t)
def mix(a, b, t): return tuple(x + (y - x) * t for x, y in zip(a, b))

HEAD = '''# WaveWM themes.toml — zajednički za WM i WavePanel.
# Teme sa kraja fajla su prevedene iz AudioWave Next (tools/convert_audiowave_themes.py).
# Svoje teme dodaj u ~/.config/wavewm/themes.toml: istoimena tema nadjačava ovu, nove se dodaju.

[meta]
default = "dark"

[themes.dark]
display_name       = "Tokyo Night"
dark_mode          = true
bg                 = "#1a1b26"
bg_alt             = "#24253a"
bg_hover           = "#2e3052"
bg_active          = "#3d4166"
accent             = "#7aa2f7"
accent_dim         = "#5472c4"
fg                 = "#c0caf5"
fg_dim             = "#6272a4"
fg_bright          = "#e0e3f4"
border             = "#2e3052"
success            = "#9ece6a"
warning            = "#e0af68"
danger             = "#f7768e"
taskbar_active     = "#7aa2f7"
titlebar_height    = 32
corner_radius      = 6
border_width       = 1
titlebar_focused   = "#24253a"
titlebar_unfocused = "#1a1b26"
button_close       = "#f7768e"
button_min         = "#e0af68"
button_max         = "#9ece6a"
'''

def convert(d):
    c = {k: h2t(v) for k, v in d['colors'].items()}
    dark = d.get('dark', True)
    tint = 0.08 if dark else 0.06
    g = lambda k, default: c.get(k, default)
    text, surface, raised, window = c['text'], c['surface'], c['raised'], c['window']
    hover = g('hover', mix(surface, text, tint))
    pressed = g('pressed', mix(surface, text, tint * 2))
    top = g('player_top', raised)
    bottom = g('player_bottom', raised)
    ptext = g('player_text', text)
    muted = c['text_muted']
    accent = c['accent']
    out = {
        'display_name': d['name'], 'dark_mode': dark,
        'bg': window, 'bg_alt': surface, 'bg_hover': hover, 'bg_active': pressed,
        'accent': accent, 'accent_dim': mix(accent, window, 0.4),
        'fg': text, 'fg_dim': muted, 'fg_bright': ptext,
        'border': c['border'], 'success': c['success'], 'warning': c['warning'], 'danger': c['error'],
        'taskbar_active': accent,
    }
    lines = [f'[themes.{d["id"].replace("_", "-")}]']
    lines.append(f'display_name       = "{d["name"]}"')
    lines.append(f'dark_mode          = {"true" if dark else "false"}')
    for k, v in out.items():
        if k in ('display_name', 'dark_mode'): continue
        lines.append(f'{k:<18} = "{t2h(v)}"')
    lines += [
        f'titlebar_height    = 32',
        f'corner_radius      = {int(d.get("radius", 6))}',
        f'border_width       = 1',
        f'titlebar_focused   = "{t2h(top)}"',
        f'titlebar_unfocused = "{t2h(surface)}"',
        f'button_close       = "{t2h(c["error"])}"',
        f'button_min         = "{t2h(c["warning"])}"',
        f'button_max         = "{t2h(c["success"])}"',
        f'titlebar_top       = "{t2h(top)}"',
        f'titlebar_bottom    = "{t2h(bottom)}"',
        f'titlebar_text      = "{t2h(ptext)}"',
        f'titlebar_text_inactive = "{t2h(muted)}"',
        'button_style       = "icons"',
        'title_align        = "center"',
    ]
    return '\n'.join(lines)

def main():
    src, dst = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
    parts = [HEAD]
    for f in sorted(src.glob('*.json')):
        parts.append(convert(json.loads(f.read_text(encoding='utf-8'))))
    dst.write_text('\n\n'.join(parts) + '\n', encoding='utf-8')
    print(f'{len(parts) - 1} tema → {dst}')

main()
