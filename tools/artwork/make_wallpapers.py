#!/usr/bin/env python3
"""WaveWM pozadine (procedurально, ponovljivo): tools/artwork/make_wallpapers.py [izlazni folder] [širina visina]

Slojevi talasa preko gradijenta, sa mekim ivicama i blagim šumom protiv „stepenica“ u gradijentu.
Treba numpy i Pillow. Podrazumevano 3840×2160 (4K) JPEG u data/wallpapers/.
"""
import os
import sys

import numpy as np
from PIL import Image

OUT = sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(__file__), "..", "..", "data", "wallpapers")
W, H = (int(sys.argv[2]), int(sys.argv[3])) if len(sys.argv) > 3 else (3840, 2160)


def hex2rgb(h):
    h = h.lstrip("#")
    return np.array([int(h[i:i + 2], 16) / 255.0 for i in (0, 2, 4)], dtype=np.float32)


def lerp(a, b, t):
    return a + (b - a) * t


def smoothstep(e0, e1, x):
    t = np.clip((x - e0) / (e1 - e0), 0.0, 1.0)
    return t * t * (3 - 2 * t)


def canvas(top, bottom, glow=None):
    y = np.linspace(0, 1, H, dtype=np.float32)[:, None, None]
    img = lerp(hex2rgb(top), hex2rgb(bottom), y) * np.ones((1, W, 1), np.float32)
    if glow:
        (gx, gy, r, color, strength) = glow
        xs = np.linspace(0, W / H, W, dtype=np.float32)[None, :]
        ys = np.linspace(0, 1, H, dtype=np.float32)[:, None]
        d = np.sqrt((xs - gx * W / H) ** 2 + (ys - gy) ** 2)
        g = (np.exp(-(d / r) ** 2) * strength)[:, :, None]
        img = img + (hex2rgb(color) - img) * g
    return img


def curve(xs, base, waves, slope=0.0):
    y = base + slope * (xs - 0.5)
    for amp, freq, phase in waves:
        y += amp * np.sin(2 * np.pi * (freq * xs + phase))
    return y


SCALE = H / 1080.0          # debljine su zadate za 1080p


def wave(img, base, waves, color, alpha, edge_px=1.2, line=None, fade=None, slope=-0.10):
    """Popuni ispod krive bojom (alpha), opciono sa svetlom linijom na ivici i bledenjem ka dnu."""
    edge_px *= SCALE
    xs = np.linspace(0, 1, W, dtype=np.float32)
    cy = curve(xs, base, waves, slope)[None, :] * H           # y krive u pikselima
    ys = np.arange(H, dtype=np.float32)[:, None]
    d = ys - cy                                                # >0 ispod krive
    fill = smoothstep(-edge_px, edge_px, d) * alpha
    if fade:
        fill = fill * (1 - fade * smoothstep(0, H * 0.6, d))
    c = hex2rgb(color)
    img[:] = img + (c - img) * fill[:, :, None]
    if line:
        lc, la, lw = line
        lw *= SCALE
        glow = np.exp(-(d / lw) ** 2) * la
        img[:] = img + (hex2rgb(lc) - img) * glow[:, :, None]


def finish(img, name, seed):
    rng = np.random.default_rng(seed)
    img = img + (rng.random(img.shape[:2], dtype=np.float32)[:, :, None] - 0.5) / 255.0 * 1.5   # dither
    arr = (np.clip(img, 0, 1) * 255 + 0.5).astype(np.uint8)
    os.makedirs(OUT, exist_ok=True)
    path = os.path.join(OUT, name)
    Image.fromarray(arr, "RGB").save(path, quality=93, optimize=True, progressive=True, subsampling=0)
    print(path)


def dusk():
    img = canvas("#141626", "#2a1f45", glow=(0.78, 0.30, 0.55, "#4b3b8f", 0.55))
    wave(img, 0.58, [(0.054, 0.9, 0.10), (0.012, 2.6, 0.4)], "#24345e", 0.55, line=("#7aa2f7", 0.35, 3.0))
    wave(img, 0.66, [(0.067, 0.7, 0.55), (0.015, 2.1, 0.2)], "#1f2b52", 0.75, line=("#89b4fa", 0.30, 2.5))
    wave(img, 0.75, [(0.047, 1.1, 0.80), (0.010, 3.2, 0.7)], "#1a2242", 0.85, line=("#bb9af7", 0.25, 2.0))
    wave(img, 0.85, [(0.040, 0.8, 0.30), (0.008, 2.9, 0.1)], "#151a33", 0.95, line=("#7dcfff", 0.18, 2.0))
    finish(img, "wavewm-dusk.jpg", 1)


def dawn():
    img = canvas("#fbe9dc", "#dfe9f7", glow=(0.22, 0.18, 0.60, "#fff6e8", 0.70))
    wave(img, 0.56, [(0.051, 0.8, 0.15), (0.010, 2.4, 0.3)], "#f4c9b3", 0.55, line=("#ffffff", 0.55, 3.0))
    wave(img, 0.65, [(0.060, 0.65, 0.60), (0.014, 2.0, 0.1)], "#c9d8f2", 0.65, line=("#ffffff", 0.50, 2.5))
    wave(img, 0.74, [(0.043, 1.05, 0.85), (0.009, 3.0, 0.5)], "#a9c1ea", 0.75, line=("#ffffff", 0.40, 2.0))
    wave(img, 0.84, [(0.037, 0.75, 0.35), (0.008, 2.7, 0.9)], "#8eabe0", 0.85, line=("#f6f9ff", 0.35, 2.0))
    finish(img, "wavewm-dawn.jpg", 2)


def lagoon():
    img = canvas("#0c2a33", "#0f4b52", glow=(0.30, 0.25, 0.65, "#1f7a7a", 0.45))
    wave(img, 0.55, [(0.060, 0.75, 0.05), (0.012, 2.3, 0.6)], "#11606a", 0.45, line=("#7ee0d2", 0.35, 3.0))
    wave(img, 0.64, [(0.054, 0.95, 0.40), (0.013, 2.8, 0.2)], "#0e535c", 0.65, line=("#9ff2e3", 0.28, 2.5))
    wave(img, 0.73, [(0.048, 0.70, 0.75), (0.009, 3.3, 0.8)], "#0b444c", 0.80, line=("#5fd1c5", 0.25, 2.0))
    wave(img, 0.83, [(0.040, 1.00, 0.20), (0.008, 2.6, 0.4)], "#08353c", 0.92, line=("#b8fff2", 0.16, 2.0))
    finish(img, "wavewm-lagoon.jpg", 3)


def lines():
    """Minimalna tamna: samo tanke svetle linije talasa"""
    img = canvas("#111318", "#1a1d26", glow=(0.5, 1.1, 0.9, "#232a3b", 0.8))
    for i in range(14):
        t = i / 13
        base = 0.42 + 0.36 * t
        waves = [(0.030 + 0.012 * np.sin(i), 0.8 + 0.05 * i, 0.07 * i), (0.008, 2.4, 0.13 * i)]
        col = "#7aa2f7" if i % 4 else "#bb9af7"
        wave(img, base, waves, "#000000", 0.0, line=(col, 0.10 + 0.22 * (1 - abs(t - 0.5) * 2), 1.6))
    finish(img, "wavewm-lines.jpg", 4)


if __name__ == "__main__":
    for f in (dusk, dawn, lagoon, lines):
        f()
