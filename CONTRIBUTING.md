# Contributing to WaveWM

Thanks for helping! Bug reports, translations, themes and code are all welcome.

## Before you start

- For anything bigger than a small fix, open an issue first so we can agree on the approach.
- WaveWM targets X11 only. Wayland support is out of scope for now.
- Keep the desktop light: no new runtime dependency without a good reason, and anything optional
  must degrade gracefully when it is missing (see how `ffmpeg`, `xclip` or `picom` are handled).

## Building and testing

See the *Development* section of the [README](README.md). Every change should keep these green:

```sh
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
python3 tools/i18n/extract.py --check          # every user-visible string has a Serbian translation
QT_QPA_PLATFORM=offscreen build/settings/settings_tests
QT_QPA_PLATFORM=offscreen build/desktop/desktop_tests
```

Behavior that involves the X server gets a smoke test in `tests/` (they run under Xvfb in CI).

## Code style

- Rust: `rustfmt` defaults with the repository's `clippy.toml`; no `unwrap()` on anything that comes
  from the X server, the file system or the user.
- C++/QML: Qt 6, C++17, the style of the surrounding code.
- Comments explain *why*, not *what*. Existing comments are in Serbian; new ones may be in English or
  Serbian.
- Configuration stays backwards compatible: a new key needs a default, an old key keeps working.

## User-visible text and translations

- Write source strings in **English** and mark them for translation:
  - Rust: `tr!("Text")`, `tr!("Saved to %1", path)`, `trn!("%n windows", n)`; table entries with
    `n_!("Text")` and `wm_i18n::tr(x)` where they are shown.
  - QML: `qsTr("Text")`, `qsTr("%n open", "", n)`.
  - C++: `tr("Text")` in `QObject` classes, `wtr("Text")` elsewhere, `N_("Text")` in tables.
- Placeholders are `%1`, `%2`, … (and `%n` for plurals), never string concatenation, so translators
  can reorder words.
- Then run `python3 tools/i18n/extract.py` and add the translation to `po/sr@latin.po`
  (Serbian, Latin script, **ekavian**; CI requires it to be complete). `po/sr.po` (Cyrillic) is
  generated — do not edit it by hand. Other languages may lag behind: untranslated text is shown in English.
- Very short texts that could mean different things get a context: `NC_("ctx", "Text")` / `wtrc("ctx", s)`.
- Log messages and command-line diagnostics are English and are not translated.

## Adding a language

1. `python3 tools/i18n/extract.py --init <code> "<native name>" "<Plural-Forms>"`, e.g.
   `--init it "Italiano" "nplurals=2; plural=(n != 1);"` (the plural rule for your language is in the
   [gettext manual](https://www.gnu.org/software/gettext/manual/html_node/Plural-forms.html)).
2. Add the code to [`po/LINGUAS`](po/LINGUAS). That is the only list: `wm-i18n` (build script), the Qt
   resources (`cmake/wavewm_i18n.cmake`), the Settings → Language page and `wavewm --language-code` read it.
3. Translate `po/<code>.po` in any gettext editor. Keep `%1`, `%n` and HTML tags; `extract.py --check`
   verifies them and the number of plural forms.
4. Optional: add the English name of the language to `wavei18n::englishName` (`common/i18n.h`) so it is
   shown translated under its native name.

Notes for translators:
- Entries with `msgctxt "shift"` are the short codes of shift types (Day, Night, Morning…) shown on the shift
  widget and typed in Settings; use your language's usual letters and keep them unique.
- Month names are only used in the clock widget's date (`%1, %3 %2` = weekday, day, month), so languages with
  cases translate them in the form the date needs (genitive in Russian, Ukrainian, Polish).
- The quotes of the day are proverbs: prefer an equivalent proverb in your language over a literal
  translation, and keep the ` — author` part.

## Themes

Themes live in `data/themes.toml`. A new theme must pass the title bar contrast test
(`cargo test -p wm-theme`). Please give themes original names.

## Commits and pull requests

- One logical change per pull request; describe what and why, and how you tested it.
- By contributing you agree that your work is licensed under GPL-3.0-or-later.
