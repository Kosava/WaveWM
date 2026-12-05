# WaveWM — audit pred prvo izdanje (0.3.0)

Dva kruga: **prvi** (4. 12. 2026, ispod: B1–B10) — prevodi, sigurnost i pakovanje posle velikih novih delova;
**drugi** (5. 12. 2026, [na kraju](#drugi-krug-5-12-2026-pred-objavu-na-github): R1–R7) — curenje memorije,
sigurnosni propusti, treptaj radne površine pri prijavi i paket za Arch pred objavu na GitHub-u. Prvi krug je rađen
dok je radna oznaka verzije bila 0.5.0-alpha.1; prvo javno izdanje je 0.3.0.

## Prvi krug (4. 12. 2026)

Prethodni audit je [AUDIT.md](AUDIT.md) od 18. 11. 2026. Ovaj obuhvata sve što je od tada dodato: zaključavanje,
obaveštenja, polkit agent, pozadinu, ekran, widgete, preimenovanje u WaveWM i migraciju, prevode (`wm-i18n`,
`common/i18n.h`, `po/`), pakovanje i podrazumevani jezik za instalere.

Kako je rađeno:
- **automatske provere:**
  - svaki od 876 tekstova u oba kataloga: da li se `%1`/`%n` slažu, da li je ostao srpski tekst u engleskom izvoru;
  - clippy, `unsafe` i `unwrap`/`expect` van testova;
  - C++ sa `-Wall -Wextra` i Qt testovi pod AddressSanitizer/UBSan;
  - QML upozorenja pri pokretanju (postavke i radna površina sa svim widgetima, na en, sr@latin i sr);
  - simulirano `package()` iz PKGBUILD-a (spisak instaliranih fajlova);
- **ručni pregled:** PAM razgovor, `unsafe` mesta, sve komande koje idu kroz `sh -c`, migracija, tekstovi koje šalju
  drugi programi (naslovi prozora, obaveštenja);
- **dinamičke provere pod Xvfb-om:** novi „neprijateljski“ scenario, nasumični ulaz za obaveštenja (3000 primera),
  vreme pokretanja i memorija.

Ispravke su proverene tako da test padne bez njih (B1: WM je umro posle 102 panike; B3: fuzz pada na NUL).

## Sažetak

| # | Ozbiljnost | Nalaz | Status |
|---|---|---|---|
| B1 | **visoka** | Program sa NUL bajtom u naslovu prozora gasi WM (a time i celu sesiju) | ispravljeno |
| B2 | srednja | Posle preimenovanja „Odjava“ u WavePanelu tiho prestaje da radi | ispravljeno |
| B3 | niska | Kontrolni znaci u obaveštenju mogu da obore `wavewm-notify` | ispravljeno |
| B4 | niska | Zaostali neprevedeni tekstovi i pomoć komandne linije na srpskom (ijekavica) | ispravljeno |
| B5 | niska | `wavewm-notify` ne prati promenu jezika do ponovnog pokretanja | ispravljeno |
| B6 | niska | Migracija prepisuje podešavanja neatomarno | ispravljeno |
| B7 | niska | `--help` Qt programa traži X server; `wavewm-capture --help` otvara dijalog | ispravljeno |
| B8 | niska | Paket ne instalira README, CHANGELOG ni priručnik | ispravljeno |
| B9 | info | `-Wmissing-field-initializers` u `menuitems.cpp` | ispravljeno |
| B10 | info | CI ne proverava poznate ranjivosti zavisnosti | dodato (`cargo audit`) |

## Detalji

### B1 — NUL u naslovu prozora gasi WM (visoka)

Naslov (`_NET_WM_NAME`, `WM_NAME`) je niz bajtova koji šalje program. Neki programi na kraj dodaju `\0`, a
zlonameran ili pokvaren program može da ga stavi bilo gde. GLib/Pango odbijaju NUL u tekstu i `set_text` tada
pravi **paniku**. WM hvata paniku po događaju (A2), ali svaka promena naslova je nova panika, a posle 100 njih WM
namerno izlazi — sesija se završava i svi prozori nestaju. Isto važi za Alt+Tab i runner koji crtaju naslove.

Reprodukcija: `tests/hostile_smoke.sh`, scenario „nul_u_naslovu“ (40 promena naslova sa `\0` i ESC znacima) —
pre ispravke: 102 panike, WM mrtav.

Ispravka u dva sloja:
- `read_title` (`wm/helpers.rs`): naslov se čita do prvog NUL-a (kao C string), bez kontrolnih znakova, tab postaje
  razmak (`clean_title`);
- crtanje: `wm_ui::safe_text` u `ui::text` (runner, Alt+Tab, OSD, zaključavanje) i čišćenje u `wm-titlebar`, pa ni
  tekst iz drugih izvora (`.desktop` fajlovi, imena radnih prostora) ne može da obori crtanje.

Testovi: `titles_lose_nul_and_control_characters`, `text_with_control_characters_does_not_panic`, novi scenario u
`hostile_smoke` (sada 11 scenarija, 0 neuspelih).

### B2 — „Odjava“ iz WavePanela posle preimenovanja (srednja)

Uputstvo za WavePanel je govorilo `logout_command = "pkill -TERM -x linuxwm"`. Posle prelaska proces se zove
`wavewm`, pa `pkill` ne nalazi ništa i dugme ne radi, bez ikakve poruke. (Za `linuxwm-lock` paket već ostavlja
vezu ka `wavewm-lock`.)

Ispravka: kad se `~/.config/linuxwm` prenese, `migrate::fix_wavepanel` u `~/.config/wavepanel-qt/config.toml`
menja **samo** ključeve `lock_command` i `logout_command` (ista pravila kao za naše komande: putanje ostaju), a
stari fajl čuva kao `config.toml.linuxwm-bak`. Test: `wavepanel_lock_and_logout_follow_the_rename`.

### B3 — kontrolni znaci u obaveštenjima (niska)

Nasumični test (`random_input_is_always_valid_pango`, 3000 ulaza od delova HTML-a, entiteta, emoji-ja, ćirilice i
kontrolnih znakova) je našao da NUL u telu obaveštenja ruši pretvaranje u Pango markup. Preko D-Bus-a NUL ne može
da stigne (specifikacija ga zabranjuje), ali ostali kontrolni znaci mogu, a `wavewm-notify --send` prima argumente.
Ispravka: `markup::strip_controls` pre obrade tela, naslova i imena programa. Test sada prolazi za svih 3000.

### B4 — neprevedeni tekstovi (niska)

Pregled svih literala koji nisu u `qsTr`/`tr`/`wtr`/`tr!`:
- „Otvori“ u meniju ikonice na radnoj površini;
- opisi stavki `@kategorije`/`@programi` u Postavke → Meni (bili na srpskom i u engleskom interfejsu);
- podrazumevane stavke menija u postavkama su se prikazivale na engleskom i u srpskom interfejsu (sada se prevode
  za prikaz, a u fajl ide izvorni tekst);
- `wavewm --help`, `wavewm-lock --help`, `wavewm-notify --help` i poruke `wavewm-polkit` na stderr — sada engleski,
  kao i logovi;
- „Preuzimanje nije uspjelo“ u `wavewm --weather`.

Provera kataloga posle ispravki: 876 tekstova, 0 bez prevoda, 0 viška, `%1`/`%n` se slažu u svim prevodima (latinica
i ćirilica), nijedan engleski izvor ne sadrži srpski tekst.

### B5 — jezik u `wavewm-notify` (niska)

WM i radna površina menjaju jezik odmah posle „Primeni“, a daemon za obaveštenja tek posle ponovnog pokretanja.
Sada `reload()` (koji se već poziva pri izmeni `appearance.toml`) ponovo bira jezik.

### B6 — atomaran upis pri migraciji (niska)

Prepravljeni `config.toml`/`appearance.toml`/`menu.toml` su se pisali direktno; prekid usred upisa bi ostavio
prepolovljen fajl. Sada: privremeni fajl + `rename` (isto kao ostatak programa od A5).

### B7 — `--help` (niska)

`wavewm-settings`, `wavewm-desktop` i `wavewm-menu --help` su pokušavali da otvore ekran (bez X-a: greška Qt
platforme), a `wavewm-capture --help` je otvarao dijalog. Sada svi ispisuju kratku pomoć bez X servera
(`common/version_flag.h`), kao što `--version` već radi.

### B8 — dokumentacija u paketu (niska)

`/usr/share/doc/wavewm/` sada ima `README.md`, `CHANGELOG.md`, `WaveWM.md` i `calamares.md`.

## Pregledano i u redu

- **ASan/UBSan:** `settings_tests` 54/54 i `desktop_tests` 43/43 bez nalaza; postavke bez kompajlerskih upozorenja.
- **QML:** nijedno upozorenje pri pokretanju postavki i radne površine (svi widgeti) na en, sr@latin i sr.
- **`unsafe`:** 24 mesta, sva su FFI:
  - PAM preko `dlopen` (17);
  - `kill(-pgid)` za čuvar ekrana: samo grupa sopstvenog deteta, pre `wait`, pa PID ne može biti ponovo
    iskorišćen;
  - `flock`, `getuid`, `getpwuid_r`, `localtime_r`.
- **`unwrap`/`expect` van testova:** 9, sve na invarijantama (slaba referenca Slint prozora dok on postoji, prozor
  upravo nađen u mapi, `pop` posle provere dužine, 1×1 Cairo površina, build skripta).
- **Shell komande:** meni ikonica citira svaku putanju (`shq`), brisanje u smeće ide kao niz argumenata, postavke
  pokreću programe nizom argumenata; `sh -c` ostaje samo za komande koje korisnik sam upiše (prečice, autostart,
  čuvar ekrana, runner `>`).
- **PAM:** lozinka se briše posle provere; razgovor odgovara lozinkom na `ECHO_OFF` i `ECHO_ON` (kao i3lock). Pošto
  se korisnik zadaje u `pam_start`, moduli ne pitaju za korisničko ime, pa lozinka ne može da završi kao „ime“.
- **Pakovanje:** simuliran `package()` — svi programi, PAM, sesija, `linuxwm-lock` veza, teme, ikonica, 4 pozadine,
  licenca, `wavewm-set-default-language` i Calamares modul su na mestu; `bash -n PKGBUILD` u redu.
- **Brzina i memorija** (debug build, Xvfb): WM objavi EWMH za < 10 ms; RSS `wavewm` 20 MB, `wavewm-desktop` sa 4
  widgeta 72 MB (najveći deo su deljene Qt biblioteke).
- **Svi testovi posle ispravki:** Rust 202, clippy 0, Qt 54 + 43, svi smoke testovi pod Xvfb-om.

## Preporuke (nisu urađene)

1. ~~**AUR paket**~~ — urađeno u drugom krugu (R7).
2. **man stranice** za `wavewm`, `wavewm-lock`, `wavewm-notify` (može iz `--help`).
3. **Pravi hardver** i dalje nije proveren (v. WaveWM.md, odeljak 3): dva monitora, suspend, Steam/igre, Electron.
4. ~~**Oznake smena**~~ — urađeno posle audita: u podešavanjima ostaje interni kod, a prikaz i unos su na jeziku
   korisnika (`msgctxt "shift"`; v. WaveWM.md 1.11).
5. ~~**Kontekst prevoda**~~ — urađeno: `msgctxt` u oba čitača kataloga (`NC_`/`wtrc`), uz to i `Plural-Forms` iz
   zaglavlja umesto ugrađenog srpskog pravila, i jedan spisak jezika (`po/LINGUAS`).
6. ~~**`cargo audit`**~~ — pokrenut u drugom krugu (R6).
7. **Ograničenja X11** (A/R6 iz prošlog audita) ostaju: program u sesiji može da čita tastaturu ili nacrta lažni
   prozor za lozinku. Rešenje je tek Wayland.

---

## Drugi krug (5. 12. 2026): pred objavu na GitHub

Kako je rađeno:
- **memorija:** stres pod Xvfb-om sa release buildom — 30 krugova: 30 prozora sa `_NET_WM_ICON` i naslovom koji se
  menja (otvori/zatvori), Alt+Tab, runner, `wavewm --wallpaper next`, `SIGHUP` reload, tri obaveštenja. Posle
  svakog kruga: RSS, broj otvorenih fajlova i niti za `wavewm`, `wavewm-desktop` i `wavewm-notify`, i broj X
  resursa po klijentu (X-Resource: prozori, pixmape, kursori, GC…, bajtovi pixmapa). Svaka radnja je zatim
  merena posebno da bi se našao uzrok. Pregled svih keševa po prozoru (čiste se pri `DestroyNotify`).
- **sigurnost:** sve putanje u `/tmp` i `$XDG_RUNTIME_DIR`, lokalni socketi, PID fajlovi, `sh -c` komande, skripte
  koje rade kao root (`wavewm-set-default-language`), sesija i PAM; `cargo audit` (588 paketa).
- **treptaj pri prijavi:** snimanje ~100 kadrova u sekundi oko ikonica i widgeta pod Xvfb-om sa 2560×1440 slikama.
- **pakovanje:** `readelf` (NEEDED) svih 10 programa i spisak svih spoljnih programa koje WaveWM poziva → Arch
  paketi; koraci `prepare/build/check/package` sva tri PKGBUILD-a izvršeni van makepkg-a na kopiji izvora.

Svaka ispravka ima test koji bez nje pada (proveren mutacijom).

| # | Ozbiljnost | Nalaz | Status |
|---|---|---|---|
| R1 | srednja | Ikonice i widgeti na trenutak na tamnoj boji umesto na pozadini pri prijavi i promeni pozadine | ispravljeno |
| R2 | srednja | RSS WM-a raste ~40 MB po promeni pozadine uz reload (53 → 266 MB) | ispravljeno |
| R3 | niska | Svaki reload (`SIGHUP`, „Primeni“) ostavlja 10 kursora u X serveru | ispravljeno |
| R4 | niska | PID fajl snimanja: bez `$XDG_RUNTIME_DIR` predvidljivo ime u `/tmp`, upis prati simboličke veze | ispravljeno |
| R5 | niska | Socket radne površine u `/tmp` sa imenom korisnika (drugi korisnik može da ga zauzme); neograničen unos | ispravljeno |
| R6 | info | `cargo audit`: `url` 2.5.8 (RUSTSEC-2026-0592, samo u build-time Slint kompajleru) | ažurirano na 2.5.9 |
| R7 | info | Paket: nedostaje `qt6-svg` (SVG ikonice), `glib2`, `libx11`; agent za polkit se tiho ne gradi bez polkit-a; nema AUR paketa | ispravljeno |

### R1 — treptaj radne površine pri prijavi (srednja)

WM je pokretao `wavewm-desktop` odmah, a pozadinu je postavljao u posebnoj niti (velika JPEG slika: stotine ms).
Radna površina je zato krenula bez pozadine na rootu: prozor je bio maskiran samo preko ikonica (koje su stajale na
boji prozora, #1a1b26), a novu pozadinu je primećivala tek posle provere na 1,5 s; i pri svakoj promeni pozadine stara
slika je sklanjana pre nego što se nova (asinhrono) učitala. Ispravke, u tri sloja:
1. WM pokreće radnu površinu tek kad je pozadina postavljena (`wallpaper::apply` vraća generaciju,
   `wait_applied` čeka najviše 2 s; zamenjen ili neuspeo zahtev ne blokira).
2. Radna površina sluša `PropertyNotify` na rootu (odmah zna za novu pozadinu) i drži prozor sakriven dok se isečak
   ne učita; ako pozadina tek treba da stigne (`[wallpaper]` je podešen), čeka je do 3 s.
3. Dve slike u QML-u: nova se učitava ispod stare, stara se sklanja tek kad je nova spremna.

Test: `tests/startup_flicker_smoke.sh` — bez ispravki 124 tamna kadra, sa njima 0.

### R2 — memorija WM-a posle promene pozadine (srednja)

Stres je pokazao rast RSS-a WM-a u skokovima od ~40 MB do plato-a od 266 MB; prozori, Alt+Tab, runner i
obaveštenja ne utiču, a kombinacija „sledeća pozadina + reload“ da. Sa `MALLOC_ARENA_MAX=1` rasta nema, a mapiranja
od po 40 MB su arene glibc-a: svaka nit „pozadina“ koja se preklopi sa drugom dobija svoju arenu, glibc posle prvog
velikog `free` diže prag za `mmap`, pa dekodirana slika i međubaferi skaliranja idu u arenu i njen slobodan vrh ostaje
u RSS-u (`malloc_trim` ne dira vrh ne-glavnih arena — probano). Nije pravo curenje, ali korisnik vidi stotine MB.
Ispravka: `wallpaper::tune_allocator()` na početku `main` postavi fiksan `M_MMAP_THRESHOLD` (1 MB) i
`M_TRIM_THRESHOLD`; veliki baferi idu preko `mmap` i vraćaju se odmah. Rezultat: RSS posle 30 krugova ~24 MB
(i početni je manji: 53 → 13–22 MB). Test: `tests/memory_smoke.sh` (bez ispravke +40 MB u 7 krugova).

### R3 — kursori posle reload-a (niska)

`reload` je učitavao novi skup od 10 kursora (tema kursora je možda promenjena) i stari nije oslobađao: +10 X resursa
po svakom „Primeni“. Ispravka: stari se oslobađaju (`free_cursor`; X ih stvarno briše tek kad ih nijedan prozor ne
koristi), a i delimično učitana Xcursor tema više ne ostavlja kursore. Test: `tests/memory_smoke.sh` (isti broj X
resursa posle 10 krugova; bez ispravke 297 → 367). Prvi stres ovo nije uhvatio jer je brojao samo prozore, pixmape
i GC — sada se broje svi tipovi.

### R4 — PID fajl snimanja ekrana (niska)

`wavewm --record` je pisao PID u `$XDG_RUNTIME_DIR/wavewm-record.pid`, a bez te promenljive u `/tmp/wavewm-record.pid`:
drugi korisnik može unapred da napravi taj fajl ili simboličku vezu (upis kroz vezu u tuđi fajl, ili podmetnut PID).
Signal je i ranije išao samo procesu po imenu `ffmpeg`, ali bez provere vlasnika. Ispravka (zajednički modul
`wm_config::recording`, koriste ga `wavewm --record` i `wavewm-capture`): ime u `/tmp` nosi UID, fajl se pravi sa
`O_NOFOLLOW`/`O_EXCL` i pravima 0600, čita se samo običan fajl čiji je vlasnik ovaj korisnik, a proces mora biti
`ffmpeg` istog korisnika. Test u `recording.rs` (veza na tuđi fajl se ne čita i ne prepisuje).

### R5 — socket radne površine (niska)

`QLocalServer` sa imenom `wavewm-desktop-$USER` završava u `/tmp`; drugi korisnik ga može zauzeti pre nas (radna
površina onda ne prima „Preimenuj“/„Svojstva“, a `--rename` bi pisao u tuđi socket). Pristup je i ranije bio samo za
vlasnika (`UserAccessOption`). Ispravka: `$XDG_RUNTIME_DIR/wavewm-desktop.sock` kad postoji; unos duži od 8 KB bez
kraja reda se odbacuje (ranije se gomilao). Test: `tests/desktop_socket_smoke.sh`.

### R6 — `cargo audit` (info)

Jedna ranjivost: `url` 2.5.8 (RUSTSEC-2026-0592, prekoračenje steka u `Url::origin()` za ugnežđene `blob:` adrese).
Koristi ga samo Slint kompajler pri gradnji (`slint-build`), ne nijedan program u radu; ipak ažurirano na 2.5.9.
Ostalo su upozorenja „unmaintained“ za tranzitivne zavisnosti (`bincode`, `chrono`, `pin-utils`, `ttf-parser`, `zbus_names`,
`zvariant`, `zvariant_derive` — preko Slint-a i zbus-a), bez poznatih ranjivosti i bez zamene; prate se u CI-ju.

### R7 — pakovanje (info)

- `depends` izveden iz `readelf` svih programa + programa koje WaveWM poziva: dodati `qt6-svg` (bez njega teme ikona
  sa SVG-om — Papirus, Adwaita — na radnoj površini ostaju prazne), `glib2`, `libx11` (agent za polkit),
  `gcc-libs`/`glibc`, `hicolor-icon-theme`.
- `wavewm-polkit` se ranije tiho ne bi izgradio ako nedostaje polkit; paketi sada grade sa `-DWAVEWM_REQUIRE_POLKIT=ON`
  (greška umesto paketa bez agenta).
- Novo: `packaging/aur/wavewm` (tarball taga `v$pkgver`) i `wavewm-git`, sa `prepare()` (`cargo fetch --locked`),
  `--frozen` gradnjom, `check()` (Rust + Qt testovi) i `CMAKE_BUILD_TYPE=None` (makepkg-ove zastavice). Lokalni
  `PKGBUILD` u korenu radi isto nad kloniranim repoom, a izlaz gradnje ide u `$srcdir` (repo ostaje čist).
- `tests/packaging_check.sh`: sva tri PKGBUILD-a imaju iste zavisnosti i korake, `pkgver` = Cargo.toml, `.SRCINFO`
  je osvežen, svaka biblioteka koju programi traže je pokrivena paketom iz `depends`.
- `wavewm-set-default-language` (radi kao root iz instalera) u fajl upisuje samo kod od slova, `_` i `@`.

### Pregledano i u redu

- **Keševi po prozoru** (`shaped`, `frame_cursor`, `synth_geometry`, `thumbs`, ikone runnera, dock-ovi): čiste se pri
  uništenju prozora; stres sa 30 prozora × 30 krugova i Alt+Tab dok su otvoreni: isti broj X resursa.
- **`wavewm-desktop` i `wavewm-notify`:** RSS posle 30 krugova na platou (~97 MB sa 4 widgeta i ikonicama, ~20 MB),
  isti broj X resursa, fajlova i niti; obaveštenja posle isteka ne ostavljaju prozore ni pixmape.
- **Fajlovi i niti:** WM drži 7 fajlova i 7–8 niti pre i posle stresa.
- **`sh -c`:** i dalje samo za komande koje korisnik sam upiše (prečice, autostart, čuvar ekrana, runner `>`); URL za
  vreme se kodira (`url_encode`), `curl` dobija adresu kao argument.
- **Pokretači sa radne površine:** `.desktop` bez izvršnog bita se ne pokreće (nudi „Dozvoli pokretanje“); `Exec`
  ide kao niz argumenata (`QProcess::startDetached`), bez shell-a.
- **Zaključavanje:** ako tastatura i miš ne mogu da se zgrabe, `wavewm-lock` izlazi sa greškom i ne tvrdi da je
  ekran zaključan; lozinka se briše posle provere.
- **`unsafe`:** dva nova mesta, oba FFI bez pokazivača: `mallopt` (R2) i, kao i ranije, `getuid`/PAM.

### Rezultati posle drugog kruga

RSS `wavewm` ~20–24 MB posle 30 krugova stresa (ranije 266 MB); X resursi WM-a isti posle 10 krugova (ranije +10 kursora
po reload-u); 0 tamnih kadrova pri prijavi i promeni pozadine (ranije 124); `cargo audit` 0 ranjivosti.
