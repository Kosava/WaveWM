# WaveWM — audit (18. 11. 2026)

Obuhvaćeno: Rust jezgro (`wm-core`, `wm-config`, `wm-theme`, `wm-titlebar`), Qt aplikacije (`wavewm-settings`, `wavewm-desktop`, `wavewm-menu`), sesija i PKGBUILD. Oko 16 300 linija.

Kako je rađeno:
- **statička analiza:** clippy, traženje `unsafe`/`unwrap`/`panic`, provera svakog mesta gde se gradi shell komanda, `-Wall -Wextra` za C++;
- **ručni pregled:** event petlja, mapiranje/uklanjanje prozora, fokus, EWMH poruke, upis fajlova, `.desktop` pokretanje, snimanje ekrana;
- **dinamičke provere pod Xvfb-om:**
  - „neprijateljski“ klijenti (9 scenarija);
  - 300 prozora otvori/zatvori uz merenje X resursa i memorije;
  - 800 nasumično pokvarenih konfiguracija;
  - Qt testovi pod AddressSanitizer/UBSan;
  - ubijanje WM-a (`kill -9`) usred sesije.

Svaka ispravka ima test, a test je proveren tako da padne kad se ispravka privremeno ukloni.

## Sažetak

| # | Ozbiljnost | Nalaz | Status |
|---|---|---|---|
| A1 | **visoka** | Program koji traži ogroman prozor ili krajnje koordinate ruši WM (prelivanje brojeva) | ispravljeno |
| A2 | **visoka** | Bilo koja interna greška (panic) gasi WM, a time i celu sesiju sa svim programima | ispravljeno (dva sloja) |
| A3 | srednja (bezbednost) | `.desktop` fajl skinut na radnu površinu pokreće bilo koju komandu na dupli klik i može se predstaviti kao dokument | ispravljeno |
| A4 | srednja | „Primeni“ u postavkama briše ručno dopisane odeljke `appearance.toml` i `qt_sync = false` | ispravljeno (komentari i nepoznati ključevi od 19. 11. — v. R10) |
| A5 | niska | `settings.ini`, `qt6ct.conf` i fontconfig se ne upisuju atomarno (pad usred upisa = prepolovljen fajl) | ispravljeno |
| A6 | niska | Zaustavljanje snimanja videa šalje SIGINT po PID-u iz fajla, a taj PID može biti neki drugi program | ispravljeno |
| A7 | niska | Dva snimka ekrana u istoj sekundi: drugi prepisuje prvi | ispravljeno |
| A8 | niska | PKGBUILD: `feh` dvaput, nema `ffmpeg`/`xclip`/`libnotify` u optdepends | ispravljeno |

Pregledano i u redu:
- **curenje:** 300 prozora otvori/zatvori. X resursi WM-a ostaju 224 → 224, memorija 16,9 → 17,4 MB, broj niti se vrati na 3.
- **Qt testovi** su čisti pod ASan/UBSan, bez kompajlerskih upozorenja.
- **`unsafe`:** nema ga.
- **clippy:** samo stilske primedbe.
- **navodnici u shell komandama** su ispravni: pozadina, tastatura, meniji, snimanje i `--ctl`.
- **pokvarena konfiguracija:** 800 nasumičnih verzija, 0 padova (`--check-config`).

## Detalji ispravljenih nalaza

### A1 — prelivanje brojeva kod ogromnih prozora (visoka)
X dozvoljava prozor širok do 65 535 px i koordinate od −32 768. WM računa okvir kao `širina + 8` u `u16`, odnosno `x − 4 − ivica` u `i16`.

- U debug buildu to je panic. Reprodukovano sa: prozor 65535×65535, `WM_NORMAL_HINTS` sa max vrednostima, `ConfigureRequest` x = −32768.
- U release buildu broj se tiho „okrene“ i okvir dobije besmislenu veličinu.

Ispravka:
- širina i visina klijenta su ograničene na 16 384 px (`ewmh::MAX_CLIENT`, u `SizeHints::clamp`/`constrain`, kroz koje prolaze sva tri ulaza: mapiranje, zahtev programa, vučenje ivice) i nikad nisu 0;
- koordinate iz zahteva se računaju zasićeno i ograničavaju;
- vrednosti iz tema (`titlebar_height`, `border_width`, `corner_radius`) se ograničavaju.

Test: `tests/hostile_smoke.sh` i `sizes_are_capped_and_never_zero`.

### A2 — jedan panic = kraj sesije (visoka)
`wavewm-session` je završavao sesiju čim WM izađe, pa bi svaki panic (A1 je bio jedan) zatvorio sve. Sada postoje dva sloja:
1. **U WM-u:** obrada svakog događaja je u `catch_unwind`. Događaj koji izazove grešku se preskače, a započeto vučenje i hvatanje miša/tastature se oslobađa. Posle 50 grešaka WM ipak izlazi.
2. **U sesiji:** ako WM izađe sa greškom, sesija ga ponovo pokreće, najviše 5 puta u minuti.
   - Programi preživljavaju, jer ih X server preko save-seta vrati na root, a novi WM ih preuzme.
   - Autostart (panel, dunst…) se tada ne pokreće ponovo (`WAVEWM_RESTARTED`).
   - Čist izlaz (`Super+Shift+Q`), SIGTERM i nestanak X servera i dalje završavaju sesiju.

Provereno ubacivanjem namerne greške i sa `kill -9 wavewm`: prozor je posle ponovnog pokretanja ponovo u okviru, a autostart nije dupliran.

### A3 — nepoverljivi `.desktop` fajlovi na radnoj površini (srednja, bezbednost)
Fajl `racun.pdf.desktop` sa `Name=Racun.pdf` i PDF ikonom se prikazivao kao „Racun.pdf“, a dupli klik je izvršavao njegov `Exec=`. GNOME i KDE zato traže da fajl bude izvršan.

Sada `.desktop` bez dozvole za izvršavanje:
- prikazuje pravo ime fajla i ikonu upozorenja;
- na dupli klik otvara meni sa stavkama **Dozvoli pokretanje** (`chmod +x`, ikonica se sama osveži) i **Premesti u smeće**.

Test: `untrustedDesktopFileIsNotLaunched`.

> **Napomena za postojeće ikonice:** pokretači koje si ranije samo kopirao u `~/Desktop` nemaju `+x`, pa će dobiti znak upozorenja. Jednom „Dozvoli pokretanje“ za svaki, ili odjednom: `chmod +x ~/Desktop/*.desktop`.

### A4 — postavke brišu ručne izmene (srednja)
`wavewm-settings` piše ceo `appearance.toml` ispočetka. Odeljci koje ne poznaje (ručno dopisani ili iz novije verzije) i ključ `qt_sync = false` su nestajali na prvo „Primeni“.

Sada:
- nepoznati odeljci (i `[[nizovi]]`) se čuvaju doslovno, sa komentarima;
- `qt_sync` se čuva.

Test: `unknownSectionsAndQtSyncSurviveSave`.

### A5 — atomaran upis (niska)
Upis ide preko privremenog fajla i `rename`. Simbolički link (npr. dotfiles preko `stow`-a) ostaje link, jer se piše u fajl na koji pokazuje.

Test: `write_atomic_replaces_and_keeps_symlink`.

### A6, A7 — snimanje ekrana (niska)
- Pre slanja SIGINT-a proverava se da je proces zaista `ffmpeg` (`/proc/PID/comm`).
- Ime fajla dobija `_2`, `_3`… ako već postoji.

Test: `unique_path_never_overwrites`.

## Preporuke — urađeno 19. 11. 2026

| # | Ozbiljnost | Šta | Status |
|---|---|---|---|
| R1 | srednja | Providni (ARGB) prozori: okvir je bio 24-bitni, pa se uz `picom` kroz providan terminal videla boja okvira | **urađeno** — 32-bitni okvir sa visualom klijenta |
| R2 | srednja | `WM_TAKE_FOCUS` je slao `CurrentTime`; Java/Swing (IntelliJ) ponekad ne primi fokus | **urađeno** — šalje se vreme poslednjeg događaja |
| R3 | niska | Nije bilo zaštite od krađe fokusa | **urađeno** — `_NET_WM_USER_TIME`, novi prozor traži pažnju |
| R4 | niska | `ReparentNotify` se nije obrađivao (XEmbed i sl.) | **urađeno** — prozor se pušta, okvir uklanja |
| R5 | niska | `raise_window` nije podizao dijaloge dijaloga ni sticky „uvek iznad“ prozore | **urađeno** — rekurzivno, i za sticky |
| R6 | info | Svaki X program može postaviti `_WAVEWM_QUIT`/`_WAVEWM_RELOAD` na root | ostaje — svojstvo X11 (v. ispod) |
| R7 | niska | Ime radnog prostora sa `\|` kvarilo je stavku „Premesti na“ | **urađeno** — `\|` → `¦` u meniju |
| R8 | niska | Log se skraćivao samo pri startu sesije | **urađeno** — granica 5 MB i tokom rada |
| R9 | održavanje | 59 clippy primedbi; nema CI-ja | **urađeno** — 0 primedbi, `.github/workflows/ci.yml` |
| R10 | niska | Komentari u odeljcima koje postavke poznaju nestajali su pri „Primeni“ | **urađeno** — upis u postojeći tekst |

### R1 — providni prozori (ARGB)

Kad klijent ima 32-bitni visual (terminal sa providnom pozadinom, neki Electron/Qt prozori),
okvir se pravi sa **istim visualom** (dubina 32, sopstveni colormap — jedan po visualu, deli se).
Klijent se tada crta direktno u okvir zajedno sa alfom, pa kompozitor (picom) vidi providnost
klijenta. Titlebar i rub okvira dobijaju neprovidan alfa bajt (`frame_pixel`, `opaque_alpha` u
wm-titlebar), da ne bi i oni postali providni. Obični (24-bitni) prozori su nepromenjeni.
Isključuje se sa `[windows] argb_frames = false` (Postavke → Prozori). Bez kompozitora nema
vidljive razlike. Testovi: `tests/audit_smoke.py` (okvir je 32-bitni, titlebar i rub imaju alfa 255
i posle promene fokusa, običan prozor ostaje 24-bitni).

### R2 — vreme u `WM_TAKE_FOCUS`

WM pamti vreme poslednjeg događaja korisnika (taster, klik, pokret, ulazak miša, `PropertyNotify`)
i šalje ga u `WM_TAKE_FOCUS` (ICCCM). `SetInputFocus` i dalje ide sa `CurrentTime` — tako se
nikad ne odbije zbog starog vremena. Vremena se porede uz prelaz 32 bita (`ewmh::time_before`).

### R3 — zaštita od krađe fokusa

Novi prozor **ne** dobija fokus kad:
- ima `_NET_WM_USER_TIME = 0` (program sam kaže „ne fokusiraj me“), ili
- je njegovo `_NET_WM_USER_TIME` starije od vremena aktivnog prozora (korisnik je u međuvremenu
  radio u aktivnom prozoru).

Čita se i `_NET_WM_USER_TIME_WINDOW`. Tada novi prozor dobija oznaku pažnje (panel ga istakne),
a aktivni ostaje iznad njega. Dijalog aktivnog prozora (i dijalog dijaloga) uvek dobija fokus;
prozor bez `_NET_WM_USER_TIME` takođe (kao ranije), pa se programi pokrenuti iz runnera ili panela
ponašaju isto. Isključuje se sa `[windows] focus_stealing_prevention = false`.
Testovi: `focus_stealing_rules`, `x_time_comparison_wraps` i 8 provera u `tests/audit_smoke.py`.

### R4 — `ReparentNotify`

Kad program sam premesti svoj prozor iz okvira (XEmbed, ugrađivanje u drugi prozor), WM ga skida
sa spiska (`_NET_CLIENT_LIST`), uklanja iz save-seta, uništava okvir i prebacuje fokus dalje —
ista putanja kao kod `DestroyNotify` (`forget_client`). Sopstveni reparent u okvir se prepoznaje
(roditelj je okvir) i ignoriše.

### R5 — podizanje dijaloga

`raise_window` podiže sve potomke po `transient_for` (pretraga u širinu, bez beskonačne petlje kod
ciklusa), redom roditelj → dete, i „uvek iznad“ prozore koji su na trenutnom prostoru **ili na
svim prostorima** (sticky).

### R6 — `_WAVEWM_QUIT` / `_WAVEWM_RELOAD` (info, ostaje)

X11 nema izolaciju među programima iste sesije: svaki program na istom displeju može da čita
tastaturu, pravi snimke ekrana i menja svojstva root prozora. Program koji bi zloupotrebio
`_WAVEWM_QUIT` već ima i mnogo jače mogućnosti, pa dodatna zaštita samo tog svojstva ne bi
ništa dobila. Isto važi za Openbox, i3 i ostale X11 WM-ove; rešenje je Wayland.

### R7 — `|` u imenu radnog prostora

Stavka menija ima oblik `naziv|komanda`; `|` u imenu prostora se pri pravljenju menija
zamenjuje sa `¦`.

### R8 — veličina loga

WM jednom u minuti proverava fajl na koji ide njegov stderr (`wavewm.log` iz `wavewm-session`):
kad pređe 5 MB (`WAVEWM_LOG_MAX_MB`), sadržaj se kopira u `wavewm.log.old` i log se skrati
(„copytruncate“). Svi procesi pišu sa `O_APPEND`, pa nastavljaju od početka bez prekida. Kad
stderr nije običan fajl (terminal, journald), ne radi ništa. Test: `truncates_big_log_and_keeps_appending`.

### R9 — clippy i CI

`cargo clippy --workspace --all-targets` sada nema nijednu primedbu (`clippy.toml`: dozvoljeno do
12 argumenata — Cairo/X11 pomoćne funkcije). `.github/workflows/ci.yml` u Arch kontejneru radi:
clippy sa `-D warnings`, Rust testove, Qt testove (offscreen) i sve Xvfb smoke testove.
Usput: `.gitignore` je ignorisao **svaki** folder `src/` (i `crates/*/src`!) — sada samo
makepkg foldere u korenu (`/src/`, `/pkg/`).

### R10 — „Primeni“ čuva komentare

Postavke više ne pišu fajl iznova nego upisuju vrednosti u postojeći tekst (`minitoml::merge`):
- komentari, prazni redovi i redosled ostaju;
- nepromenjena vrednost zadržava svoj red doslovno (i komentar na kraju reda);
- promenjena vrednost dobija novi red; novi ključevi idu na kraj svog odeljka, novi odeljci na kraj;
- ključevi koje postavke ne poznaju (npr. iz novije verzije WM-a) ostaju;
- briše se samo ono što postavke stvarno uklanjaju: obrisana prečica, `border_width`,
  `qt_sync`, koordinate vremena, prazan meni;
- `[[rules]]` se piše iznova (komentari unutar pravila se ne čuvaju).

Usput ispravljen bag: komentar u redu višerednog niza (`"nm-applet",  # mreža`) je progutao
ostatak fajla pri čitanju. Test: `applyKeepsCommentsAndUnknownKeys`.

## Testovi posle audita

- Rust: **117** (+3)
- Qt settings: **37** (+1)
- Qt desktop: **18** (+1)
- Novi `tests/hostile_smoke.sh`: 9 scenarija + provera curenja okvira; pada ako WM umre ili u logu ima panic.
- Svi postojeći smoke testovi prolaze: cli, interaction, live_settings, p2, rules, shot, tray, undecorated, ewmh, snap.

### Posle preporuka (19. 11. 2026)

- Rust: **171** · Qt settings: **43** · Qt desktop: **25**
- Novi `tests/audit_smoke.{sh,py}`: 22 provere (R1–R5).
- Svi smoke testovi prolaze: cli, p2, undecorated, rules, tray, interaction, hostile, audit,
  runner_switcher, live_settings, shot, lock, notify, widgets, ewmh, snap.
- `cargo clippy --workspace --all-targets`: 0 primedbi.
