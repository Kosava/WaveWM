<p align="center">
  <img src="data/branding/wavewm.svg" width="112" alt="WaveWM logo">
</p>

<h1 align="center">WaveWM</h1>

<p align="center">
  A lightweight, good-looking X11 window manager written in Rust —<br>
  with a real settings app, desktop widgets, a launcher, a lock screen and notifications built in.
</p>

<p align="center">
  <a href="LICENSE"><img alt="License: GPL-3.0-or-later" src="https://img.shields.io/badge/license-GPL--3.0--or--later-blue"></a>
  <img alt="Status: alpha" src="https://img.shields.io/badge/status-alpha-orange">
  <img alt="X11" src="https://img.shields.io/badge/display-X11-lightgrey">
  <img alt="Rust" src="https://img.shields.io/badge/rust-stable-b7410e">
  <img alt="Qt 6" src="https://img.shields.io/badge/Qt-6-41cd52">
</p>

<p align="center">
  <b>English</b> · <a href="README.sr.md">Srpski</a>
</p>

<p align="center">
  <img src="docs/screenshots/desktop.png" alt="WaveWM desktop with widgets and the settings app" width="900">
</p>

> **Alpha software.** WaveWM is used daily by its author, but it has not been tested on many machines
> yet. Expect rough edges and please [report what you find](#reporting-bugs).

## Why WaveWM

Most lightweight window managers stop at managing windows and leave the rest — wallpaper, a launcher,
notifications, a lock screen, a way to change settings — to a pile of separate tools and hand-edited
config files. WaveWM ships those pieces as one coherent, themed desktop that still starts in a fraction
of a second and stays out of your way.

- **Fast and small.** The core is a single Rust binary talking to X11 directly (x11rb), drawing its own
  title bars with Cairo/Pango. No compositor required.
- **Everything has a GUI.** A Qt 6 settings app covers themes, wallpaper, fonts, cursor, keyboard,
  mouse/touchpad, shortcuts, window rules, workspaces, widgets, default apps, notifications, screen
  blanking, language and more. Changes apply live — no restart.
- **Plain text underneath.** Everything the settings app writes is readable TOML in `~/.config/wavewm/`,
  and `wavewm --check-config` validates it.
- **Standards-friendly.** EWMH/ICCCM, `_NET_WM_PING`, RandR multi-monitor, XDG autostart, freedesktop
  notifications, polkit, `mimeapps.list`, XSETTINGS for GTK apps.

## Features

| | |
|---|---|
| **Windows** | Reparenting with themed title bars, snapping (edges, corners, `Super+arrows`), maximize/fullscreen, sticky windows, focus-stealing prevention, per-application rules (workspace, size, always-on-top, no title bar…) |
| **Workspaces & monitors** | Named workspaces, per-monitor wallpaper, RandR 1.5 hot-plugging with window rescue |
| **Themes** | 56 built-in themes (dark and light) shared with the WavePanel panel; your own themes in `themes.toml` |
| **Launcher** (`Alt+F2`) | Fuzzy app search (typo- and diacritics-tolerant), open windows, files, calculator, shell commands, weather, system actions; learns what you use |
| **Alt+Tab** | Live window thumbnails (XComposite), per-application switching (``Alt+` ``) |
| **Desktop** | Icons (grid or free placement), right-click menu, and 11 widgets: clock, weather, system monitor, Pomodoro, countdown, note, to-do, world clock, shift rotation, tea timer, quote of the day |
| **Wallpaper** | Single picture or folders with categories, slideshow, different picture per monitor — no `feh` needed |
| **Screenshots** | `Print` opens a capture dialog (screen / window / area, picture or video, delay) |
| **Lock screen** | `wavewm-lock` (PAM), idle locking, screensaver hook, `xss-lock` compatible |
| **Notifications** | `wavewm-notify`, a themed freedesktop notification daemon with do-not-disturb |
| **Polkit agent** | `wavewm-polkit`, a themed administrator password dialog |
| **Languages** | English, German, Spanish, French, Polish, Portuguese (Brazil), Russian, Ukrainian and Serbian (Latin and Cyrillic); follows the system locale, switchable in Settings |

<p align="center">
  <img src="docs/screenshots/settings.png" alt="Settings app" width="440">
  <img src="docs/screenshots/runner.png" alt="Launcher" width="440">
</p>

## Installation

### Arch Linux (and derivatives)

```sh
git clone https://github.com/Kosava/WaveWM.git
cd WaveWM
makepkg -si
```

`makepkg` installs everything needed to build and run it (`-s`), runs the test suite and builds a normal
pacman package, so `pacman -R wavewm` removes it cleanly. Then pick the **WaveWM** session in your login
manager, or add `exec wavewm-session` to `~/.xinitrc`. The Arch `rustup` package also provides `cargo`; with
a rustup installed by its own script, use `makepkg -si --nodeps` (and install the other dependencies yourself).
Add `--nocheck` to skip the tests.

From the AUR (once published): `wavewm` builds the latest release, `wavewm-git` the latest `main`
(`yay -S wavewm` or `paru -S wavewm`). The AUR files live in [`packaging/aur/`](packaging/aur/).
The panel, `wavepanel-qt` (also from the AUR), is installed with it and starts from the default autostart.

Useful optional packages (see `PKGBUILD` for the full list): `picom`
(transparency and shadows), `xss-lock`, `ffmpeg` (screen recording), `qt6ct`/`kvantum`,
`papirus-icon-theme`, `inter-font`.

### Other distributions (from source)

Build requirements: Rust (stable), CMake ≥ 3.21, pkg-config, Qt 6 (base, declarative, svg), Cairo, Pango,
GLib, fontconfig, libxcb, libX11, PAM, D-Bus and polkit development files. At run time WaveWM also uses
`xprop`, `xinput`, `setxkbmap`, `curl`, `xdg-open` and `pgrep` (the `depends` array in `PKGBUILD` is the
complete list, with the reason for each package).

```sh
cargo build --release -p wm-core -p wm-capture -p wm-lock -p wm-notify
cmake -S settings -B build/settings -DCMAKE_BUILD_TYPE=Release && cmake --build build/settings
cmake -S desktop  -B build/desktop  -DCMAKE_BUILD_TYPE=Release && cmake --build build/desktop
```

The `package()` function in [`PKGBUILD`](PKGBUILD) is the reference for where each file is installed.

## Getting started

| Shortcut | Action |
|---|---|
| `Super+Enter` | Terminal (choose it in Settings → System → Applications) |
| `Alt+F2` | Launcher |
| `Alt+Tab` / ``Alt+` `` | Switch windows / windows of the same application |
| `Super+1…4`, `Super+Shift+1…4` | Go to / move a window to a workspace |
| `Super+←/→/↑/↓` | Snap left/right, maximize, restore |
| `Super+D` | Show the desktop |
| `Super+L` | Lock the screen |
| `Print` | Screenshot dialog |
| `Super+Q`, `Alt+F4` | Close the window |
| `Super+Shift+Q` | Log out |

Every shortcut can be changed or recorded in **Settings → Keyboard & Mouse → Shortcuts**.
Open the settings with `wavewm-settings`, from the launcher, or from the desktop right-click menu.

## Configuration

| File | Contents |
|---|---|
| `~/.config/wavewm/appearance.toml` | Everything the settings app manages (theme, wallpaper, fonts, widgets, shortcuts, language…) |
| `~/.config/wavewm/config.toml` | Base key bindings, autostart, workspaces, focus behavior |
| `~/.config/wavewm/themes.toml` | Your own themes; they extend `/usr/share/wavewm/themes.toml` |
| `/etc/xdg/wavewm/appearance.toml` | System-wide defaults (e.g. the default language set by an installer) |

```sh
wavewm --check-config      # validate the configuration without starting the WM
wavewm --help              # all command-line options (screenshots, wallpaper, launcher, …)
```

The full manual (in Serbian for now) is in [`docs/WaveWM.md`](docs/WaveWM.md).

## Languages

WaveWM is translated with standard gettext catalogs in [`po/`](po/), shared by the Rust and the Qt
parts. The language is chosen in this order: `WAVEWM_LANG`, Settings → System → Language,
the system-wide default in `/etc/xdg/wavewm/appearance.toml`, then the locale (`LANG`). English is the
fallback.

| Code | Language |
|---|---|
| `en` | English (source language) |
| `de` | Deutsch — German |
| `es` | Español — Spanish |
| `fr` | Français — French |
| `pl` | Polski — Polish |
| `pt_BR` | Português (Brasil) — Portuguese (Brazil) |
| `ru` | Русский — Russian |
| `sr@latin` | Srpski (latinica) — Serbian, Latin script |
| `sr` | Српски (ћирилица) — Serbian, Cyrillic script (generated from the Latin catalog) |
| `uk` | Українська — Ukrainian |

Locale names map automatically (`de_AT.UTF-8` → `de`, `pt_PT` → `pt_BR`, `sr_RS.UTF-8@latin` → `sr@latin`);
`wavewm --language-code` lists the codes. The German, Spanish, French, Polish, Portuguese, Russian and
Ukrainian translations are new in this release — corrections from native speakers are very welcome.

**Installers and distributions:** with the default “Automatic” setting WaveWM simply follows the
locale written by the installer (e.g. Calamares). To pin the desktop language explicitly, run
`wavewm-set-default-language` in the target system — see
[`packaging/calamares/`](packaging/calamares/README.md) for a ready-made Calamares module.

**Translating:** every language is one file, `po/<code>.po`, plus its code in
[`po/LINGUAS`](po/LINGUAS) — the Rust programs, the Qt programs and the settings page all take the list from
there, and plural rules come from each catalog's `Plural-Forms` header. Start a new language with
`tools/i18n/extract.py --init <code> "<native name>" "<Plural-Forms>"`, translate it in any gettext editor
(Poedit, Lokalize, Weblate…), and check it with `tools/i18n/extract.py --check` (placeholders, tags, plural
forms). See [CONTRIBUTING.md](CONTRIBUTING.md#adding-a-language).

## Project layout

```
crates/wm-core      the window manager (wavewm): events, frames, launcher, Alt+Tab, wallpaper, screen
crates/wm-config    config.toml / appearance.toml model shared with the settings app
crates/wm-theme     theme loading; wm-titlebar draws title bars; wm-ui shared drawing helpers
crates/wm-lock      wavewm-lock          crates/wm-notify   wavewm-notify
crates/wm-capture   wavewm-capture (Slint) crates/wm-i18n   translations for the Rust parts
settings/           wavewm-settings (Qt 6 / QML)
desktop/            wavewm-desktop (icons + widgets), wavewm-menu, wavewm-polkit (Qt 6 / QML)
common/             headers shared by the Qt programs (i18n, shifts, world clock, widget order)
po/                 translations          data/   themes, wallpapers, branding
tests/              X11 smoke tests (Xvfb) tools/  i18n and artwork generators
```

## Development

```sh
cargo test && cargo clippy --all-targets     # Rust unit tests (≈200)
cmake --build build/settings && build/settings/settings_tests
cmake --build build/desktop  && build/desktop/desktop_tests
sh tests/cli_smoke.sh                        # plus the other tests/*_smoke.sh (need Xvfb, xdotool, python-xlib)
```

Try it without logging out: `Xephyr :2 -screen 1600x900 & DISPLAY=:2 target/debug/wavewm`.

See [CONTRIBUTING.md](CONTRIBUTING.md) for code style and how to send changes.

## Reporting bugs

Please open an issue with:
- what you did, what you expected and what happened,
- `wavewm --version` and `wavewm --check-config` output,
- the log: `~/.local/state/wavewm/wavewm.log` (run with `RUST_LOG=debug` for more detail).

## License

WaveWM is free software: you can redistribute it and/or modify it under the terms of the
[GNU General Public License](LICENSE), version 3 or (at your option) any later version.

The wallpapers and logo in `data/` are generated by the scripts in `tools/artwork/` and are released
under the same license.
