<p align="center">
  <img src="data/branding/wavewm.svg" width="112" alt="WaveWM logo">
</p>

<h1 align="center">WaveWM</h1>

<p align="center">
  Lagan i lep X11 menadžer prozora napisan u Rustu —<br>
  sa pravom aplikacijom za postavke, widgetima, pokretačem, zaključavanjem ekrana i obaveštenjima.
</p>

<p align="center">
  <a href="README.md">English</a> · <b>Srpski</b>
</p>

<p align="center">
  <img src="docs/screenshots/desktop.png" alt="WaveWM radna površina sa widgetima i postavkama" width="900">
</p>

> **Alfa verzija.** Autor WaveWM svakodnevno koristi, ali program još nije isproban na mnogo računara.
> Očekuj sitne greške i [javi šta nađeš](#prijava-grešaka).

## Zašto WaveWM

Većina laganih menadžera prozora upravlja samo prozorima, a ostalo — pozadinu, pokretač programa,
obaveštenja, zaključavanje, menjanje podešavanja — prepušta gomili posebnih alata i ručno pisanim
konfiguracionim fajlovima. WaveWM sve to donosi kao jednu usklađenu radnu površinu u boji izabrane teme,
koja se i dalje pokreće za delić sekunde i ne smeta u radu.

- **Brz i mali.** Jezgro je jedan Rust program koji direktno priča sa X serverom (x11rb) i sam crta
  naslovne trake (Cairo/Pango). Kompozitor nije potreban.
- **Sve ima grafičko podešavanje.** Qt 6 aplikacija za postavke: teme, pozadina, fontovi, kursor,
  tastatura, miš i touchpad, prečice, pravila za prozore, radni prostori, widgeti, podrazumevani
  programi, obaveštenja, gašenje ekrana, jezik i drugo. Izmene važe odmah, bez restarta.
- **Ispod je običan tekst.** Sve što postavke upišu je čitljiv TOML u `~/.config/wavewm/`, a
  `wavewm --check-config` ga proverava.
- **Poštuje standarde.** EWMH/ICCCM, `_NET_WM_PING`, RandR za više monitora, XDG autostart, freedesktop
  obaveštenja, polkit, `mimeapps.list`, XSETTINGS za GTK programe.

## Mogućnosti

| | |
|---|---|
| **Prozori** | Naslovne trake u boji teme, lepljenje uz ivice i uglove (`Super+strelice`), maksimizacija, preko celog ekrana, „na svim radnim prostorima“, zaštita fokusa, pravila po programu (radni prostor, veličina, uvek iznad, bez naslovne trake…) |
| **Radni prostori i monitori** | Imenovani radni prostori, različita pozadina po monitoru, RandR 1.5 (uključivanje i isključivanje monitora bez gubljenja prozora) |
| **Teme** | 56 ugrađenih tema (tamnih i svetlih), zajedničkih sa panelom WavePanel; svoje teme u `themes.toml` |
| **Pokretač** (`Alt+F2`) | Pretraga programa koja prašta greške u kucanju i kvačice, otvoreni prozori, fajlovi, račun, komande, vremenska prognoza, sistemske akcije; pamti šta koristiš |
| **Alt+Tab** | Sličice sadržaja prozora (XComposite), prozori istog programa (``Alt+` ``) |
| **Radna površina** | Ikonice (mreža ili slobodno), meni desnog klika i 11 widgeta: sat, vreme, sistem, Pomodoro, odbrojavanje, beleška, zadaci, svetski sat, smene, čaj, citat dana |
| **Pozadina** | Jedna slika ili folderi sa kategorijama, slajd-šou, različita slika po monitoru — bez `feh`-a |
| **Snimanje ekrana** | `Print` otvara dijalog (ceo ekran / prozor / oblast, slika ili video, odlaganje) |
| **Zaključavanje** | `wavewm-lock` (PAM), zaključavanje posle neaktivnosti, čuvar ekrana, radi sa `xss-lock` |
| **Obaveštenja** | `wavewm-notify`, freedesktop servis za obaveštenja u boji teme, „ne uznemiravaj“ |
| **Polkit** | `wavewm-polkit`, prozor za administratorsku lozinku u boji teme |
| **Jezici** | Engleski, nemački, španski, francuski, poljski, portugalski (Brazil), ruski, ukrajinski i srpski (latinica i ćirilica); prati jezik sistema, menja se u postavkama |

<p align="center">
  <img src="docs/screenshots/settings.png" alt="Postavke" width="440">
  <img src="docs/screenshots/runner.png" alt="Pokretač" width="440">
</p>

## Instalacija

### Arch Linux (i izvedene distribucije)

```sh
git clone https://github.com/Kosava/WaveWM.git
cd WaveWM
makepkg -si
```

`makepkg` sam instalira sve što treba za gradnju i rad (`-s`), pokrene testove i napravi običan pacman
paket, pa ga `pacman -R wavewm` uredno uklanja. Zatim u login manageru izaberi sesiju **WaveWM**, ili u
`~/.xinitrc` dodaj `exec wavewm-session`. Arch paket `rustup` takođe daje `cargo`; ako je rustup instaliran
njegovom skriptom: `makepkg -si --nodeps` (ostale zavisnosti onda instaliraj sam). `--nocheck` preskače testove.

Iz AUR-a (kad bude objavljen): `wavewm` gradi poslednje izdanje, `wavewm-git` poslednji `main`
(`yay -S wavewm` ili `paru -S wavewm`). Fajlovi za AUR su u [`packaging/aur/`](packaging/aur/).
Panel `wavepanel-qt` (takođe iz AUR-a) instalira se uz njega i pokreće iz podrazumevanog autostarta.

Korisni dodatni paketi (cela lista je u `PKGBUILD`-u): `picom` (providnost i
senke), `xss-lock`, `ffmpeg` (snimanje videa), `qt6ct`/`kvantum`, `papirus-icon-theme`, `inter-font`.

### Ostale distribucije (iz izvornog koda)

Za gradnju treba: Rust (stable), CMake ≥ 3.21, pkg-config, Qt 6 (base, declarative, svg), Cairo, Pango, GLib,
fontconfig, libxcb, libX11, PAM, D-Bus i polkit (razvojni paketi). U radu WaveWM koristi i `xprop`, `xinput`,
`setxkbmap`, `curl`, `xdg-open` i `pgrep` (potpun spisak, sa razlogom za svaki paket, je niz `depends` u
`PKGBUILD`-u).

```sh
cargo build --release -p wm-core -p wm-capture -p wm-lock -p wm-notify
cmake -S settings -B build/settings -DCMAKE_BUILD_TYPE=Release && cmake --build build/settings
cmake -S desktop  -B build/desktop  -DCMAKE_BUILD_TYPE=Release && cmake --build build/desktop
```

Gde koji fajl ide, piše u funkciji `package()` u [`PKGBUILD`](PKGBUILD)-u.

## Prvi koraci

| Prečica | Akcija |
|---|---|
| `Super+Enter` | Terminal (bira se u Postavke → Sistem → Programi) |
| `Alt+F2` | Pokretač |
| `Alt+Tab` / ``Alt+` `` | Prebacivanje prozora / prozori istog programa |
| `Super+1…4`, `Super+Shift+1…4` | Idi na radni prostor / pošalji prozor na radni prostor |
| `Super+←/→/↑/↓` | Levo/desno, maksimizuj, vrati |
| `Super+D` | Prikaži radnu površinu |
| `Super+L` | Zaključaj ekran |
| `Print` | Snimak ekrana |
| `Super+Q`, `Alt+F4` | Zatvori prozor |
| `Super+Shift+Q` | Odjava |

Svaka prečica se menja ili snima u **Postavke → Tastatura i miš → Prečice**. Postavke se otvaraju sa
`wavewm-settings`, iz pokretača ili iz menija desnog klika na radnoj površini.

## Podešavanja

| Fajl | Sadržaj |
|---|---|
| `~/.config/wavewm/appearance.toml` | Sve što menjaju postavke (tema, pozadina, fontovi, widgeti, prečice, jezik…) |
| `~/.config/wavewm/config.toml` | Osnovne prečice, autostart, radni prostori, ponašanje fokusa |
| `~/.config/wavewm/themes.toml` | Tvoje teme; dopunjuju `/usr/share/wavewm/themes.toml` |
| `/etc/xdg/wavewm/appearance.toml` | Podrazumevano za ceo sistem (npr. jezik koji upiše instaler) |

```sh
wavewm --check-config      # proveri podešavanja bez pokretanja WM-a
wavewm --help              # sve opcije komandne linije (snimanje, pozadina, pokretač…)
```

Detaljan priručnik je u [`docs/WaveWM.md`](docs/WaveWM.md).

## Jezici

Prevodi su standardni gettext katalozi u [`po/`](po/), zajednički za Rust i Qt delove. Jezik se bira
ovim redom: `WAVEWM_LANG`, Postavke → Sistem → Jezik, sistemski podrazumevani jezik u
`/etc/xdg/wavewm/appearance.toml`, pa jezik sistema (`LANG`). Ako ništa ne odgovara — engleski.

| Oznaka | Jezik |
|---|---|
| `en` | engleski (izvorni) |
| `de` | nemački |
| `es` | španski |
| `fr` | francuski |
| `pl` | poljski |
| `pt_BR` | portugalski (Brazil) |
| `ru` | ruski |
| `sr@latin` | srpski, latinica (ekavica) |
| `sr` | srpski, ćirilica (pravi se automatski iz latinice) |
| `uk` | ukrajinski |

Oznake iz sistema se same prepoznaju (`de_AT.UTF-8` → `de`, `pt_PT` → `pt_BR`, `sr_RS.UTF-8@latin` →
`sr@latin`); `wavewm --language-code` ispisuje spisak. Nemački, španski, francuski, poljski, portugalski,
ruski i ukrajinski prevod su novi u ovoj verziji — ispravke izvornih govornika su dobrodošle.

**Instaleri i distribucije:** uz podrazumevano „Automatski“ WaveWM prati jezik koji je upisao instaler
(npr. Calamares). Da bi jezik radne površine bio zadat izričito, u ciljnom sistemu se pokrene
`wavewm-set-default-language` — gotov Calamares modul je u
[`packaging/calamares/`](packaging/calamares/README.md).

**Prevođenje:** svaki jezik je jedan fajl, `po/<oznaka>.po`, i njegova oznaka u
[`po/LINGUAS`](po/LINGUAS) — Rust programi, Qt programi i strana Jezik u postavkama uzimaju spisak odatle, a
pravilo za množinu iz zaglavlja kataloga (`Plural-Forms`). Nov jezik: `tools/i18n/extract.py --init <oznaka>
"<naziv na tom jeziku>" "<Plural-Forms>"`, pa prevod u bilo kom gettext editoru (Poedit, Lokalize, Weblate…);
`--check` proverava oznake, tagove i oblike množine. Srpski se piše samo u `po/sr@latin.po` (ekavica), a
ćirilica se pravi sama.

## Razvoj

```sh
cargo test && cargo clippy --all-targets     # Rust testovi (≈200)
cmake --build build/settings && build/settings/settings_tests
cmake --build build/desktop  && build/desktop/desktop_tests
sh tests/cli_smoke.sh                        # i ostali tests/*_smoke.sh (treba Xvfb, xdotool, python-xlib)
```

Proba bez odjave: `Xephyr :2 -screen 1600x900 & DISPLAY=:2 target/debug/wavewm`.

Pravila za kod i slanje izmena: [CONTRIBUTING.md](CONTRIBUTING.md).

## Prijava grešaka

Otvori issue i navedi:
- šta si uradio, šta si očekivao, a šta se desilo,
- izlaz `wavewm --version` i `wavewm --check-config`,
- log: `~/.local/state/wavewm/wavewm.log` (za više detalja pokreni sa `RUST_LOG=debug`).

## Licenca

WaveWM je slobodan softver: možeš ga deliti i menjati pod uslovima
[GNU General Public License](LICENSE), verzija 3 ili (po tvom izboru) bilo koja kasnija.

Pozadine i logo u `data/` prave skripte iz `tools/artwork/` i objavljeni su pod istom licencom.
