# Changelog

All notable changes to WaveWM are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow
[Semantic Versioning](https://semver.org/) (pre-1.0: minor versions may change behavior).

## [Unreleased]

### Fixed
- After the window manager was restarted (or crashed and was restarted by the session), applications that were
  already running — e.g. the WavePanel panel — kept the old cursor theme. The XSETTINGS window now survives WM
  restarts, so Qt (≥ 6.5) and GTK applications follow cursor, font and icon changes live
  (`tests/cursor_theme_smoke.sh`).
- **Settings → Wallpaper** (BUG-015): the page scrolls in a small window; clicking a picture now selects it
  ("Single image": it becomes the wallpaper; "From folders": the slideshow starts from it) and "Apply" puts it on
  screen; the Order and Fit boxes show the saved value instead of always the first item.

### Changed
- Settings → Wallpaper redesigned: a preview on a miniature monitor that shows the fit mode and background color,
  a source toggle, color presets, a folders card, and a gallery that fills the width with "On screen" and
  "selected" marks. In "Single image" mode the gallery offers pictures from your folders and the bundled
  wallpapers.
- The wallpaper folders are one row with a drop-down: switch folders on and off (they stay on the list,
  `[wallpaper] folders_off`), see how many pictures each has, remove them, add new ones.
- Folder and image choosers are now part of the settings app and follow the theme (places, clickable path,
  thumbnails, picture count), instead of Qt's fallback dialog painted in the accent color.

### Added
- `wavewm --wallpaper set IMAGE`: show this picture now and continue the slideshow from it.

## [0.3.0] — 2026-12-05 — first public release

### Added
- **Languages.** English is now the source and default language; Serbian is available in Latin
  (`sr@latin`, ekavian) and Cyrillic (`sr`) script. One set of gettext catalogs (`po/`) serves the Rust
  programs (new `wm-i18n` crate) and the Qt programs (`common/i18n.h`). The language follows the
  system locale or is chosen in **Settings → System → Language**; the settings window switches live.
- **Seven more languages:** German, Spanish, French, Polish, Portuguese (Brazil), Russian and Ukrainian
  (complete first translations; corrections from native speakers are welcome).
- One list of languages, `po/LINGUAS`: the Rust programs, the Qt programs, the Settings → Language page and
  `wavewm --language-code` all read it, so a new language is a new `.po` file plus one line. Plural forms come
  from each catalog's `Plural-Forms` header; `msgctxt` is supported.
- Shift codes follow the language: the configuration keeps internal codes, the widget, calendar and the
  "Cycle" field show and accept the letters of the current language (English `D, N, M, A, R, O, V, SL`).
- The launcher understands the weather keyword and "20% of 150" in all supported languages.
- `wavewm --language-code [TAG]`; `wavewm-set-default-language` uses it, so installers can pin any language.
- System-wide default language for installers and images: `/etc/xdg/wavewm/appearance.toml`,
  `wavewm-set-default-language` and a ready-made Calamares `shellprocess` module.
- **Settings redesign.** Twenty pages are grouped into five sections (Appearance, Windows,
  Keyboard & Mouse, Desktop, System) with tabs, a search box (`Ctrl+F`, matches keywords and ignores
  diacritics) and `Ctrl+Tab` / `Ctrl+PgUp/PgDn` navigation.
- **Artwork.** Logo, four 4K wallpapers (Dusk, Dawn, Lagoon, Lines) installed to
  `/usr/share/backgrounds/wavewm`, a social preview image, and the scripts that generate them.
- Widgets: system monitor, Pomodoro, countdown, note, to-do, world clock, shift rotation (with presets,
  a cycle editor, working hours and per-day changes), tea timer and quote of the day; a widget gallery
  in settings; free placement of widgets by dragging.
- 12 new themes (several light ones), 56 in total; a title bar contrast test for every theme.
- `wavewm --check-config` reports the effective language.
- **Arch packages:** `packaging/aur/wavewm` (release tarball) and `packaging/aur/wavewm-git`, next to the root
  `PKGBUILD` for building a clone. Dependencies are derived from the libraries the programs link against and the
  tools they call (now including `qt6-svg` for SVG icon themes); `check()` runs the Rust and Qt tests.
  `tests/packaging_check.sh` keeps the three PKGBUILDs, `.SRCINFO` and `depends` in sync.

### Changed
- **Renamed from LinuxWM to WaveWM.** Binaries, X atoms (`_WAVEWM_*`), environment variables
  (`WAVEWM_*`), the PAM service (`wavewm-lock`) and the configuration directory (`~/.config/wavewm`)
  use the new name. Existing `linuxwm` folders are moved automatically on first start (a symlink is
  left behind) and old command names in the configuration are updated. The package replaces `linuxwm`
  and keeps a `linuxwm-lock` compatibility link.
- License: GPL-3.0-or-later.
- Log messages, `--check-config` and other command-line output are in English.
- Weather descriptions are cached in English and translated when shown.
- Default tea and menu names are stored in English and translated when shown, so the configuration
  is language-neutral.

### Fixed
- A window title containing a NUL byte could crash the window manager and end the session
  (pre-release audit, `docs/AUDIT-0.3.md`). Titles and any drawn text are now sanitized.
- WavePanel's "Log out" button kept calling `pkill -x linuxwm` after the rename; the migration now updates
  WavePanel's `lock_command`/`logout_command` (with a backup).
- Control characters in a notification could crash `wavewm-notify`.
- `wavewm-notify` now follows a language change without a restart; `--help` works for every program
  without an X server.
- Widgets no longer run under the panel when many are enabled: the column wraps.
- Inactive title bar buttons blend with the title bar instead of turning too dark.
- Desktop icons and widgets no longer flash on the dark window color at login or when the wallpaper changes:
  the WM starts the desktop after the wallpaper is set, the desktop follows root wallpaper changes immediately
  and keeps the old picture until the new one is loaded.
- The window manager's memory no longer grows by ~40 MB per wallpaper change (glibc kept the large picture buffers
  in per-thread arenas; up to 266 MB after a few changes, now ~20 MB).
- Reloading the settings no longer leaks ten cursors in the X server each time.
- The screen-recording PID file and the desktop's control socket are private to the user (`$XDG_RUNTIME_DIR`;
  a UID-specific name and no symlink following when it is not set).
- `url` updated to 2.5.9 (RUSTSEC-2026-0592; build-time only).

[0.3.0]: https://github.com/Kosava/WaveWM/releases/tag/v0.3.0
