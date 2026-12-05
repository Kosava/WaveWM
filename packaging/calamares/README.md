# WaveWM in installers and distribution images

WaveWM picks its language in this order:

1. `WAVEWM_LANG` (environment; for testing)
2. `language = "…"` at the top of the user's `~/.config/wavewm/appearance.toml`
   (Settings → System → Language; anything other than `auto`)
3. the same key in the system-wide default `$XDG_CONFIG_DIRS/wavewm/appearance.toml`
   (normally `/etc/xdg/wavewm/appearance.toml`)
4. the locale: `LANGUAGE`, `LC_ALL`, `LC_MESSAGES`, `LANG`
5. English

Supported values: `auto` and the codes in [`po/LINGUAS`](../../po/LINGUAS) — currently `en`, `de`, `es`, `fr`,
`pl`, `pt_BR`, `ru`, `sr@latin` (Serbian, Latin script), `sr` (Serbian, Cyrillic script) and `uk`
(`wavewm --language-code` prints the list). Locale names are mapped automatically: `de_AT.UTF-8` → `de`,
`pt_PT.UTF-8` → `pt_BR`, `sr_RS.UTF-8@latin` → `sr@latin`, `sr_RS.UTF-8` → `sr`, `en_US.UTF-8` → `en`
(`wavewm --language-code <locale>` shows the result). A locale WaveWM is not translated into yet falls back
to English.

## Calamares

Calamares' `locale` module writes `LANG` to `/etc/locale.conf`, and with the default (`auto`) WaveWM
follows it — no extra step is needed.

To pin the desktop language explicitly (for example an image with English system messages and a
Serbian desktop), run `wavewm-set-default-language` in the target system after `locale`. The ready-made
module instance is [`shellprocess@wavewm-language.conf`](shellprocess@wavewm-language.conf); copy it to
`/etc/calamares/modules/` and add it to `settings.conf` as shown in the file.

## Other installers and images

```sh
# derive from /etc/locale.conf
wavewm-set-default-language
# or set it directly
wavewm-set-default-language sr@latin
# for a mounted target that is not chrooted
WAVEWM_ROOT=/mnt wavewm-set-default-language en
```

The script only touches the `language` key; other keys in `/etc/xdg/wavewm/appearance.toml` stay.
