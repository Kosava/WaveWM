# WaveWM — kompletan pregled

X11 window manager u Rustu (reparenting, EWMH/ICCCM), sa sopstvenim zaključavanjem ekrana (`wavewm-lock`) i obaveštenjima (`wavewm-notify`), uz C++/Qt6/QML aplikacije za postavke i ikonice na desktopu. Namenjen Arch Linuxu, radi uz WavePanel (panel).

Verzija: **0.3.0** (prvo javno izdanje, https://github.com/Kosava/WaveWM). Ranije ime projekta: LinuxWM (v. 1.12). Licenca: GPL-3.0-or-later.
Audit pred izdanje: [`AUDIT-0.3.md`](AUDIT-0.3.md) (dva kruga: prevodi i sigurnost, pa memorija, treptaj pri prijavi i pakovanje). Kratak opis na engleskom: [`README.md`](../README.md); na srpskom: [`README.sr.md`](../README.sr.md); izmene po verzijama: [`CHANGELOG.md`](../CHANGELOG.md).

Ovaj dokument ima četiri dela:

1. [Šta WaveWM ima i može](#1-šta-wavewm-ima-i-može)
2. [Struktura projekta](#2-struktura-projekta)
3. [Šta ne radi i poznata ograničenja](#3-šta-ne-radi-i-poznata-ograničenja)
4. [Šta dalje raditi](#4-šta-dalje-raditi)
5. [Priručnik za ručno testiranje](#5-priručnik-za-ručno-testiranje)

Dodatak: [komande](#dodatak-komande) i [kako prijaviti grešku](#kako-prijaviti-grešku).

**Status u jednoj rečenici:** funkcionalno bogat za svoju veličinu i dobro pokriven automatskim testovima, ali još nikada nije korišćen kao glavni desktop na pravom hardveru. Sve što piše kao „radi" proverio sam na virtuelnim X serverima (Xvfb, Xorg dummy), ne na tvojoj mašini.

---

## 1. Šta WaveWM ima i može

### 1.1 Upravljanje prozorima

| Mogućnost | Detalji |
|---|---|
| Okviri oko prozora | Svaki prozor dobija okvir (frame) sa titlebarom i ivicom; titlebar crta Cairo/Pango |
| Titlebar | Gradijentna pozadina, naslov (centriran ili levo, po temi), dugmad zatvori/minimizuj/maksimizuj kao ikone ili krugovi |
| Zaobljeni uglovi | XShape maska okvira; radi i kad je prozor uzak (dugmad koja se ne vide se izostavljaju) |
| Pomeranje | Prevlačenje titlebara; prozor ostaje u radnoj površini (ne ispod panela) |
| Položaj koji traži program | Kao Mutter/KWin: naslovna traka je uvek dostupna (nikad iznad ekrana ni ispod gornjeg panela, bar 64 px vodoravno na ekranu), a prozor koji je bio ceo na ekranu program ne može izgurati van; ispravan zahtev se poštuje tačno |
| Promena veličine | Svih osam ivica/uglova, sa odgovarajućim kursorima; poštuje `WM_NORMAL_HINTS` (min/max, inkrementi — bitno za terminale) |
| Maksimizuj / minimizuj / zatvori | Dugmad na titlebaru i prečice; zatvaranje je pristojno (`WM_DELETE_WINDOW`) |
| Fullscreen | Prekriva tačno monitor na kom je prozor (i panel) |
| Fokus | Fokus klikom (podrazumevano), ili da prati miš (`focus_follows_mouse`, Postavke → Prozori; `click_to_focus`). Klik hvata samo **neaktivan** prozor; aktivni dobija miš bez posrednika (v. ispravke ispod); poštuje `WM_TAKE_FOCUS` / input hint i šalje mu pravo vreme događaja (Java/Swing, IntelliJ) |
| Zaštita od krađe fokusa | Prozor koji se otvori dok radiš u drugom (`_NET_WM_USER_TIME` = 0 ili starije od aktivnog prozora) ne uzima fokus nego traži pažnju; dijalozi aktivnog prozora i programi bez tog svojstva dobijaju fokus kao i ranije. `[windows] focus_stealing_prevention` |
| Providni prozori | Prozor sa 32-bitnim visualom (providan terminal) dobija 32-bitni okvir, pa uz `picom` providnost radi; titlebar i rub ostaju neprovidni. `[windows] argb_frames` |
| OSD | Posle tastera za glasnoću/svetlinu (`XF86Audio*`, `XF86MonBrightness*`) iznad panela se 1,5 s pokaže traka sa ikonom, procentom ili „Tiho“; `[windows] osd` |
| Novi prozor | Ako program sam zatraži položaj (`USPosition`, npr. Qt koji vraća sačuvanu geometriju, `-geometry`; ili `PPosition` osim (0, 0)) — tamo, po `win_gravity`, ceo na ekranu ako staje (kao KWin/Mutter); inače kaskadno, ceo okvir (sa naslovom) u radnoj površini; posle ponovnog pokretanja WM-a prozori ostaju gde su bili; prozor veći od radne površine se smanji da stane; program koji javlja da je bio maksimizovan/preko celog ekrana (`_NET_WM_STATE` pre mapiranja: Firefox, LibreOffice) otvara se takav |
| Dijalozi | `transient_for` i tip `DIALOG` otvaraju se centrirani nad roditeljem i uvek iznad njega; podizanje roditelja podiže i dijaloge (i dijaloge dijaloga) |
| Program odnese prozor | Kad program sam premesti svoj prozor iz okvira (XEmbed, `ReparentNotify`), WM ga pušta i uklanja okvir |
| Always-on-top | `_NET_WM_STATE_ABOVE` ostaje iznad čak i kad se aktivira drugi prozor (i kad je prozor na svim prostorima) |
| Zahtev za pažnjom | `DEMANDS_ATTENTION` i urgency hint: akcentna linija na titlebaru; fokus je briše |
| Prevlačenje koje traži klijent | `_NET_WM_MOVERESIZE` (npr. GTK/Qt prozori sa sopstvenim naslovnim trakama) — pomeranje, promena veličine, otkazivanje |
| Zatvori u tray | Program koji na X samo sakrije prozor (Steam, qBittorrent, DroidDeck…) vodi se kao *povučen*, a ne minimizovan: nestaje iz panela, `_NET_CLIENT_LIST` i Alt+Tab-a, fokus prelazi na sledeći prozor, a ping se ne čeka. Kad ga program ponovo prikaže (klik na tray ikonu), vraća se u panel i dobija fokus; sledeće X opet šalje običan zahtev za zatvaranje, ne ubija ga |
| Neokvireni tipovi | Dock, desktop, splash, tooltip, notifikacije i meniji idu bez okvira; desktop prozor se uvek drži na dnu |

### 1.2 Radni prostori

- Podrazumevano 4 (`Dev`, `Web`, `Media`, `Chat`), imena i broj iz `config.toml`.
- Prebacivanje, premeštanje prozora na drugi prostor, „prikaži desktop".
- Prozori drugog prostora su skriveni; `_NET_CURRENT_DESKTOP` / `_NET_WM_DESKTOP` održavaju panel i WM usklađenim.

### 1.3 Više monitora (RandR 1.5)

- Čita monitore i reaguje na priključivanje/isključivanje uživo.
- Novi prozor se otvara na monitoru gde je miš (osim kad program sam traži položaj, v. 1.1).
- Maksimizuj i fullscreen važe po monitoru.
- Panel (dock) rezerviše prostor samo na monitoru preko kog leži.
- Kad monitor nestane, prozori sa njega se prebacuju na vidljivi deo ekrana („Monitor nestao: N prozora prebačeno").
- Runner i Alt+Tab se centriraju na monitoru sa mišem.

### 1.4 Prečice (podrazumevane; menjaju se u stranici „Prečice“ u postavkama ili u `config.toml`)

| Prečica | Akcija |
|---|---|
| `Super+Enter` | podrazumevani terminal (Postavke → Programi; bez izbora prvi nađeni: qterminal, alacritty, kitty…) |
| `Super+T` | `rterm` |
| `F12` | `rterm --dropdown` (padajući terminal; rterm ga sam otvara i sklanja) |
| `Super+W` | podrazumevani web pretraživač |
| `Super+E` | podrazumevani menadžer fajlova |
| `Super+A` | pavucontrol |
| `Alt+F2` | runner (pokretač aplikacija) |
| `Alt+Tab` / `Alt+Shift+Tab` | prebacivanje prozora napred / nazad (kartice sa sličicama); drži Alt i pritiskaj Tab (ili strelice) |
| ``Alt+` `` | prozori istog programa (npr. svi Firefoxi) |
| `Super+1…4` | idi na radni prostor |
| `Super+Shift+1…4` | pošalji prozor na radni prostor |
| `Super+Q`, `Alt+F4` | zatvori prozor |
| `Super+F` | fullscreen |
| `Super+H` | minimizuj |
| `Super+S` | uključi/isključi „na svim radnim prostorima“ (akcija `sticky`) |
| `Super+D` | sakrij sve prozore / vrati ih (prikaz radne površine) |
| `Super+L` | zaključaj ekran (`wavewm-lock`) |
| `Super+Shift+Q` | izlaz iz sesije |
| `Super+←` / `Super+→` | zalepi prozor uz levu / desnu polovinu ekrana |
| `Super+↑` | maksimizuj (iz snap-a takođe) |
| `Super+↓` | vrati iz maksimizacije/snap-a; običan prozor se minimizuje |
| `Ctrl+Alt+→` / `Ctrl+Alt+←` | sledeći / prethodni radni prostor (kružno) |
| `Print` | dijalog za snimanje: ceo ekran / aktivni prozor / oblast, slika ili video, odlaganje (`wavewm-capture`) |
| `Alt+Print` | snimak aktivnog prozora |
| `Shift+Print` | snimak oblasti koju biraš mišem (Esc ili desni klik otkazuju) |
| `Ctrl+Print` | početak / kraj snimanja videa celog ekrana (ffmpeg) |
| `XF86Audio*`, `XF86MonBrightness*` | glasnoća (pactl), svetlina (brightnessctl) |

**Stranica „Prečice“ u postavkama:** klikneš polje, pritisneš kombinaciju (npr. `Win+B`), izabereš akciju („Pokreni program“ + komanda ili izbor iz instaliranih programa) i „Dodaj“. Primer: `Win+B` → `firefox`, `Win+F` → `thunar` (zamenjuje podrazumevani fullscreen; stranica prikazuje „zamenjuje: …“). Podrazumevane se mogu izmeniti, isključiti („Isključi“) i vratiti („Vrati“). Sopstvene prečice se čuvaju u `appearance.toml` pod `[shortcuts]` i slažu se preko `[keybinds]` iz `config.toml`; važe posle „Primeni“ (reload, bez restarta WM-a). Prečice bez modifikatora (osim F-tastera i multimedija) se odbijaju da ne bi blokirale kucanje.

Akcije snimanja: `screenshot:dialog`, `screenshot:full|window|area[:sekunde]` i `record:full|window|area[:sekunde]` (npr. `"super+print" = "screenshot:area:3"` čeka 3 s pa traži oblast). Dodatne akcije koje postoje, ali nisu vezane po podrazumevanim postavkama: `record:window`, `record:area`, `maximize`, `reload_theme`, `wallpaper:next`, `snap:topleft`, `snap:topright`, `snap:bottomleft`, `snap:bottomright` (ćoškovi). Prečice za snap i radne prostore (`feature_defaults`) važe i uz stariji `config.toml` koji ima svoju listu `[keybinds]`, osim ako je kombinacija već zauzeta ili isključena sa `"none"`. Vrednost `"none"` isključuje prečicu. Ako nijedna prečica ne izlazi iz sesije, WM sam dodaje `Super+Shift+Q`.

### 1.4a Miš, snap i meni radne površine

- **Desni klik na titlebar** otvara meni prozora: Minimizuj, Maksimizuj/Vrati, Uvek iznad, Na svim radnim prostorima (označeno ✓ kad je uključeno), Premesti na: (ostali radni prostori) i Zatvori. Stavke zovu `wavewm --ctl AKCIJA ID` (standardne EWMH poruke), pa to možeš koristiti i iz skripti: `minimize`, `maximize`, `above`, `sticky`, `close`, `desktop N`.
- **Dvoklik na titlebar** maksimizuje; drugi dvoklik vraća. Maksimizovan ili zalepljen prozor se vraća na staru veličinu tek kad povučeš naslov (pa dvoklik radi).
- **Alt + levi klik** (bilo gde u prozoru) pomera prozor, **Alt + desni klik** menja veličinu od najbližeg ugla.
- **Vučenje do ivice monitora:** levo/desno lepi uz polovinu, ćoškovi uz četvrtinu, gore maksimizuje. Isključuje se u postavkama (stranica „Prozori“) ili `[general] snap_on_drag = false`.
- **Desni klik na praznu radnu površinu** pokreće `wavewm-menu`. Meni ima podmenije (kaskadno, u jednom prozoru): strelice ↑↓, → ili Enter otvara podmeni, ← se vraća, Esc zatvara; mišem se podmeni otvara posle kratkog zadržavanja.
- **Postavke → Meni:**
  - *Izgled menija*: **Jednostavan** (samo tvoje stavke), **Kao Openbox** (na vrhu kategorije Grafika, Igre, Internet, Kancelarija, Multimedija, Nauka, Obrazovanje, Podešavanja, Pomagala, Razvoj, Sistem, Ostalo sa svim instaliranim programima, pa tvoje stavke) ili **Podmeni „Programi“** sa istim kategorijama. Kategorije se prave pri svakom otvaranju iz `.desktop` fajlova (prevedena imena, ikone; prazne kategorije se ne prikazuju; terminalski programi idu kroz terminal).
  - Klik na stavku (ili „Izmeni“) je učitava u polja Naziv/Komanda → „Sačuvaj izmenu“: npr. Terminal → `kitty` bez brisanja i ponovnog dodavanja. „Otkaži“ odustaje.
  - Dodavanje iz liste programa ili ručno, Separator, ↑↓, Ukloni; „Vrati podrazumevani meni“ je uvek tu (aktivno kad je meni prilagođen).
  - Automatske stavke (kategorije) su označene i ne uređuju se, ali se mogu pomerati i ukloniti.
- Zapis: `[menu] items` u `appearance.toml` > `~/.config/wavewm/menu.toml` > ugrađene stavke; oblik `items = ["@kategorije", "-", "Terminal|kitty", "@programi", ...]` (`-` separator, `@kategorije` kategorije na vrhu, `@programi` podmeni). Komanda se menja sa `[general] root_menu_command`, prazna je isključuje. Zatvara se klikom bilo gde.
- **Signali:** `kill -HUP` radi reload, `kill -TERM` (ili Ctrl+C) čist izlaz. Meni „Odjava“ koristi to.

### 1.4b Pravila po aplikaciji

`[[rules]]` u `appearance.toml` (uređuju se u stranici „Pravila“ u postavkama). Pravilo se primenjuje na **prozore koji se otvore nakon „Primeni“**; postojeći prozori se ne diraju. Prvo pravilo koje odgovara važi (ne spajaju se), pa specifičnija idu pre opštih.

- **Uslovi** (spajaju se sa „i“, bar jedan je obavezan): `class` — cela reč, jednaka klasi **ili** imenu instance iz `WM_CLASS` (`xprop WM_CLASS`), bez obzira na velika slova; `title` — deo naslova.
- **Radnje** (sve neobavezno): `workspace` (1…broj prostora; sticky prozor ostaje vidljiv na trenutnom), `width` + `height` (obe, poštuju se `WM_NORMAL_HINTS`), `above`, `sticky`, `maximized`, `skip_taskbar`, `titlebar` (`false` = bez našeg titlebara, `true` = uvek sa njim; **nadjačava `_MOTIF_WM_HINTS`**, i kasnije promene hinta se ignorišu).
- Prozor na drugom prostoru se mapira skriven i ne krade fokus.

```toml
[[rules]]
class = "steam"
workspace = 2
titlebar = false

[[rules]]
title = "Picture-in-Picture"
above = true
sticky = true
skip_taskbar = true
```

`wavewm --check-config` prijavljuje pravila bez uslova, radni prostor van opsega, `width` bez `height`, pravila koja ništa ne menjaju i nepoznate ključeve (npr. `workspce`).

### 1.5 Runner i switcher

Oba crta sam WM preko Cairo/Pango-a (isto kao titlebar): sva naša slova (latinica i ćirilica), ikone iz teme ikona (PNG i SVG) i boje teme. Uz kompozitor (picom) pozadina je blago providna (picom je može zamutiti) i pojavljuju se kratkim pretapanjem (isključuje se u „Prozori“).

**Runner (`Alt+F2`)** — jedno polje za sve:
- **Programi** sa ikonom i opisom. Pretraga je tolerantna: bez kvačica (`cudo` → „čudo“), latinicom nalazi ćirilicu, greške u kucanju (`firfox`), prva slova reči (`lw` → LibreOffice Writer), razbacana slova (`gmp` → GIMP), engleski naziv, ključne reči i generičko ime (`browser` → Firefox). Prevedena imena se čitaju po `LANG`; uz `sr@latin` ćirilični prevod se prebacuje u latinicu.
- **Pamćenje:** češće i skorije pokretano ide na vrh; prazan upit pokazuje nedavno (`~/.local/state/wavewm/runner-history`).
- **Otvoreni prozori:** kucaš deo naslova ili programa i Enter prebacuje na taj prozor (sa svih prostora, i minimizovan).
- **Račun:** `= 15*1,2`, `(3+4)^2`, `20% od 150`, `sqrt(2)`, `2pi`; izraz koji liči na račun se računa i bez `=`. Enter kopira rezultat (`xclip` ili `xsel`).
- **Komanda:** `> htop` (Enter u terminalu, Shift+Enter bez terminala).
- **Fajlovi:** upit koji počinje sa `~/` ili `/` lista folder; Tab ili → dopunjava, Enter otvara (`xdg-open`).
- **Vreme:** upišeš svoj grad (npr. „novi“) ili „vreme“ → „Novi Sad: 7°C, oblačno“ uz osećaj, vlažnost, vetar i prognozu za dva dana; Enter kopira. „vreme Kragujevac“ + Enter traži drugi grad (runner ostaje otvoren dok ne stigne). V. 1.8d.
- **Sistem:** Postavke, Snimak ekrana, Osveži podešavanja, Zaključaj (`wavewm-lock`), Odjava, Spavanje, Ponovo pokreni, Isključi — kucaš npr. „odjava“, „ugasi“.
- **Akcije programa** (`[Desktop Action]`, npr. „Novi privatni prozor“): → na programu, ← nazad.
- Tastatura: ↑↓ PgUp PgDn, Ctrl+Backspace briše reč, Ctrl+U briše sve, Esc zatvara. Miš: pokazivač bira, klik pokreće, točkić pomera, klik van zatvara.

**Alt+Tab** — kartice sa **sličicom sadržaja prozora**, ikonom programa (`_NET_WM_ICON`, inače iz teme) i naslovom; ispod je pun naslov izabranog.
- Sličice dolaze iz XComposite-a (server čuva sliku svakog okvira); za minimizovane i prozore sa drugih prostora pamti se zadnja sličica (prigušena). Bez Composite-a ili uz isključenu opciju prikazuju se samo ikone.
- ``Alt+` `` (taster ispod Esc): samo prozori programa koji je u fokusu, sa svih prostora.
- Strelice biraju (i gore/dolje po redovima), **Q** (ili Delete) zatvara izabrani prozor a switcher ostaje otvoren, Esc odustaje, otpuštanje Alta bira. Mišem: pokazivač bira karticu, klik je otvara.
- Opcije (stranica „Prozori“ ili `[windows]` u `appearance.toml`): `switcher_previews` (sličice, podrazumevano da), `switcher_all_workspaces` (prozori sa svih prostora, uz oznaku prostora), `switcher_group_apps` (jedna kartica po programu sa brojem prozora), `animations`, `osd`, `focus_stealing_prevention`, `argb_frames` (sve tri podrazumevano da).
- Mnogo prozora: kartice se smanjuju da sve stane na ekran.

### 1.6 EWMH / ICCCM

Objavljuje se `_NET_SUPPORTED` sa: `CLIENT_LIST`, `CLIENT_LIST_STACKING`, `NUMBER_OF_DESKTOPS`, `DESKTOP_NAMES`, `CURRENT_DESKTOP`, `ACTIVE_WINDOW`, `SHOWING_DESKTOP`, `WORKAREA`, `CLOSE_WINDOW`, `FRAME_EXTENTS`, `WM_DESKTOP`, `WM_NAME`, `WM_STATE` (`HIDDEN`, `MAXIMIZED_*`, `FULLSCREEN`, `ABOVE`, `DEMANDS_ATTENTION`), `WM_MOVERESIZE`, `WM_STRUT` / `STRUT_PARTIAL`, `SUPPORTING_WM_CHECK`, `WM_WINDOW_TYPE` (normal, dock, dialog, desktop, splash, tooltip, notifikacije, meniji, dnd).

### 1.7 Izgled i teme

- **56 tema**: 44 iz AudioWave Next (gradijent titlebara, boje naslova, stil dugmadi, poravnanje naslova, font) i 12
  novih (4. 12. 2026.), sa sopstvenim imenima:
  - u duhu Lubuntu-a — **Lumen Arc** (svetlo siva naslovna traka, plavi akcenat), **Lumen Arc Dark**, **Lumen Classic**
    (plavi gradijent i naslov levo, kao stari Openbox izgled);
  - u duhu Nodoke — **Tranquil Frost** (mekan plavičast gradijent, okrugla dugmad, naslov levo, zaobljeno),
    **Tranquil Blue** (plava naslovna traka sa belim naslovom), **Tranquil Dusk** (tamna);
  - svetle — **Paper White**, **Linen Morning**, **Mint Breeze**, **Lavender Mist**, **Peach Sorbet**, **Sky Morning**.

  Podrazumevana je **Nordic Light** (`[meta] default` u `themes.toml`, `[theme] name` u novom `config.toml`). Isti
  `themes.toml` čita i WavePanel, pa i panel dobija nove teme.
- Slojevi tema (kasniji nadjačava raniji po imenu): `/usr/share/wavewm/themes.toml` → `~/.config/linuxpanel/themes.toml` → `~/.config/wavewm/themes.toml`.
- Font naslova i veličina mogu se nadjačati iz postavki.
- Kursor: Xcursor tema i veličina; WM ih koristi odmah. GTK programi i Qt programi (Qt ≥ 6.5, npr. WavePanel) koji
  već rade prelaze na novu temu preko XSETTINGS (`Gtk/CursorThemeName`); ostali tek posle ponovnog pokretanja.
  **Posle restarta ili pada WM-a** XSETTINGS i dalje stiže do njih: Qt prozor sa podešavanjima nađe samo jednom, pri
  svom pokretanju, pa taj prozor preživljava restart WM-a (pravi se na posebnoj vezi sa `RetainPermanent`, ID se
  pamti u `_WAVEWM_XSETTINGS_WINDOW` na rootu, novi WM nastavlja sa njim i sa istim serijskim brojem). Ranije je
  posle restarta WM-a panel ostajao na staroj temi kursora (dugmad i strelica nad panelom), dok je ostatak ekrana
  imao novu. Tema se upisuje i u `~/.icons/default/index.theme` (i `~/.local/share/icons/default`), u X resurse i u okruženje D-Bus/systemd aktivacije, pa je imaju i programi koje ne pokreće WM (npr. panel iz drugog autostarta). Tuđi `default/index.theme` (lxappearance) se ne dira.
- Svetle teme (Nordic Light i još 9) imaju beli `fg_bright` za titlebar; za tekst runnera i Alt+Tab-a se tada uzima `fg`, pa se slova vide (test proverava kontrast svih tema, i naslova na oba kraja gradijenta naslovne trake).
- Okrugla dugmad neaktivnog prozora se pretapaju ka boji naslovne trake (ranije su tamnela, što je na svetlim temama izgledalo teško).
- Pozadina: postavlja je sam WM, bez feh-a (v. 1.7a).

### 1.7a Pozadina (`[wallpaper]`, Postavke → Pozadina)

- **WM sam crta pozadinu** (`crates/wm-core/src/wallpaper.rs`): učita sliku (JPEG, PNG, WebP, BMP; fotografije sa
  telefona se okreću po EXIF-u), skalira je **posebno za svaki monitor** (RandR) i postavi je na root prozor kao
  feh/hsetroot: pixmap koji ostaje posle zatvaranja veze, uz `_XROOTPMAP_ID` i `ESETROOT_PMAP_ID`, pa je vide
  picom, prozirni terminali, panel i `wavewm-desktop`. Prethodni pixmap se oslobađa (nema curenja memorije X
  servera). Sve se radi u posebnoj niti: velika fotografija (4000×3000) traje oko 0,3 s i WM za to vreme ne staje.
- **Načini:** `fill` (popuni, seče višak), `scale` (razvuci), `max` (uklopi, trake u boji `color`), `center`,
  `tile` (popločaj od ugla monitora).
- **Izvor „jedna slika“** (`source = "image"`, `path`) ili **„iz foldera“** (`source = "folder"`): `folders` je lista
  foldera; svaki folder i podfolder (do 4 nivoa, bez skrivenih) je **kategorija** („Priroda / Planine“), a kategorija
  obuhvata i svoje podfoldere. `category` = izabrani folder, prazno = sve slike iz svih foldera.
- **Redosled** `order = "random"` (nasumično, ne ponavlja trenutnu) ili `"sequential"` (redom po putanji, ukrug).
  **Slajd-šou:** `interval` u minutima (0 = ne menja se sama). **`per_monitor = true`**: različita slika na svakom
  monitoru.
- **Sledeća slika:** `wavewm --wallpaper next`, prečica sa akcijom `wallpaper:next` („Sledeća pozadina“ u stranici
  Prečice) ili dugme u postavkama. `wavewm --wallpaper current` ispiše trenutne slike, `--wallpaper list` kategorije.
- **Stabilnost:** trenutne slike se pamte (`~/.local/state/wavewm/wallpaper-state`), pa „Primeni“ drugih postavki,
  restart WM-a i nova prijava ne menjaju pozadinu. Kad se monitor iskopča/priključi, monitori zadržavaju svoje
  slike (novi dobija sledeću). Pokvarena slika ili prazan folder: pozadina ostaje kakva je bila, upozorenje u logu.
- Bez slike i foldera WM pozadinu **ne dira** (možeš i dalje koristiti nešto svoje).
- **Memorija:** dekodirana slika i međubaferi su desetine MB po promeni. WM na startu postavi fiksan prag za `mmap`
  u glibc-u (`wallpaper::tune_allocator`, 1 MB), pa se ti baferi vraćaju sistemu čim se oslobode. Ranije je glibc
  posle prve velike slike podizao prag i držao ih u areni svake niti pozadine: posle nekoliko promena pozadine i
  reload-a RSS je rastao 53 → 266 MB. Sada ~20 MB i ne raste (v. `tests/memory_smoke.sh`).
- **Redosled pri prijavi:** WM pokreće `wavewm-desktop` tek kad je pozadina postavljena (`wallpaper::wait_applied`,
  najviše 2 s), pa radna površina ne krene pre pozadine (v. 1.9, „bez treptaja“).
- **Postavke → Pozadina** (preuređeno, BUG-015): cela stranica se pomera točkićem, pa radi i u malom prozoru.
  - Gore je **pregled na umanjenom monitoru**: izabrana slika sa načinom prikaza i bojom ispod, kao što će je WM
    nacrtati; ispod piše ime slike i „Sada na ekranu“ ili „Izabrano — Primeni je stavlja na ekran“.
  - Pored pregleda: izvor (dugme sa dva dela „Jedna slika“ / „Iz foldera“), prikaz, boja ispod (7 gotovih boja ili
    `#rrggbb`), **Folderi**, a za foldere redosled, „Menjaj sliku“, „Različita slika na svakom monitoru“ i „Sledeća slika“.
  - **Folderi** su jedan red sa padajućim menijem („4 foldera“ / „uključeno 3 od 4 foldera“). U meniju je svaki folder
    sa kvadratićem za uključi/isključi, imenom, putanjom i brojem slika, i ✕ za uklanjanje sa liste (fajlovi se ne
    diraju); dole „+ Dodaj folder…“ i „Dodaj WaveWM pozadine“. Isključen folder ostaje na listi, ali se slike i
    kategorije iz njega ne koriste (`[wallpaper] folders_off`).
  - **Birač foldera i slike** je deo postavki, u bojama teme (ranije Qt-ov dijalog koji je bez platformske teme dobijao
    plavu boju akcenta preko cele površine): mesta levo (lični folder, Slike, Radna površina, Preuzimanja, WaveWM
    pozadine, Računar), putanja na vrhu (klik na deo = idi tamo, ↑ ili Backspace = folder iznad), folderi i — za
    sliku — sličice; dole ime izabranog i, za folder, koliko slika ima (sa podfolderima). Klik bira, dvoklik otvara
    folder ili uzima sliku, Enter potvrđuje, Esc odustaje. Isti birač koriste i folder ikonica i folder snimaka.
  - **Galerija** (sličice popunjavaju širinu): u režimu „Iz foldera“ slike izabrane kategorije (izbor kategorije je
    iznad galerije), a u režimu „Jedna slika“ slike iz svih foldera i pozadine koje dolaze uz WaveWM. Oznaka
    „Na ekranu“ je na slikama koje WM sada prikazuje, kvačica na izabranoj.
  - **Klik na sličicu:** „Jedna slika“ → ta slika postaje pozadina; „Iz foldera“ → slajd-šou kreće od nje (ostaje
    redosled, interval i slike drugih monitora). Važi posle „Primeni“: postavke tada pokrenu
    `wavewm --wallpaper set SLIKA`. Dvoklik: samo ova slika (prelazi na „Jedna slika“).
  - Ranije: klik nije radio ništa (samo dvoklik), pa „Primeni“ posle klika nije menjao pozadinu; stranica se nije
    pomerala, pa su u malom prozoru sličice nestajale; „Redosled“ i „Prikaz“ su posle otvaranja uvek pokazivali prvu
    stavku (npr. „Nasumično“ iako je u podešavanjima `sequential`).
  WebP sličice u postavkama traže `qt6-imageformats` (WM ih čita i bez toga).
- `folders_off = [...]`: folderi iz `folders` koji su isključeni (postavke ih tako pamte); svi isključeni = WM ne dira
  pozadinu, a `--check-config` upozorava.
- `wavewm --wallpaper set SLIKA`: izvor „folder“ — slika ide na prvi monitor (ostali zadržavaju svoje), slajd-šou
  nastavlja od nje; slika mora biti u izabranim folderima/kategoriji, inače izlaz 1.

### 1.8 Aplikacija za postavke (`wavewm-settings`, Qt6/QML)

**Raspored:** levo je pet grupa, a u svakoj grupi kartice (tabovi) na vrhu:

| Grupa | Kartice |
|---|---|
| Izgled | Tema, Pozadina, Fontovi, Kursor, Stil aplikacija (Qt i GTK) |
| Prozori | Ponašanje, Radni prostori, Pravila |
| Tastatura i miš | Tastatura, Miš i touchpad, Prečice |
| Radna površina | Widgeti, Ikonice, Meni, Vreme |
| Sistem | Ekran, Obaveštenja, Programi, Pokretanje (autostart), Snimanje ekrana, Jezik |

Pretraga (`Ctrl+F`) traži po nazivima i ključnim rečima, bez obzira na kvačice; Enter otvara prvi rezultat. `Ctrl+Tab` / `Ctrl+Shift+Tab` (i `Ctrl+PgDown/PgUp`) menjaju karticu u grupi; svaka grupa pamti poslednju otvorenu karticu. Dole levo je verzija.

| Stranica | Šta podešava |
|---|---|
| Teme | 56 kartica sa stvarnim izgledom titlebara, pretraga; prozor postavki se boji bojama izabrane teme |
| Pozadina | jedna slika ili folderi sa kategorijama, redosled, slajd-šou, slika po monitoru, način, boja ispod, sličice (v. 1.7a) |
| Font | porodica i veličina naslova, pregled |
| Miš | brzina, prirodni scroll, levoruki, tap-to-click (libinput preko `xinput`) |
| Kursor | tema i veličina |
| Tastatura | više rasporeda, varijante (npr. `rs latin`), redosled, prečica za promenu, Caps Lock kao Escape; lista rasporeda iz `xkeyboard-config` |
| Pravila | pravila po aplikaciji: uslovi, radni prostor, veličina, iznad/sticky/naslovna traka/maksimizovan/skriven u panelu; redosled (↑↓), izmena i uklanjanje |
| Autostart | izbor sa liste instaliranih ili ručna komanda; programi iz `config.toml` se vide zaključani |
| Programi | podrazumevani terminal, web pretraživač, menadžer fajlova, e-pošta, torrent, muzika, video, slike, tekst editor, PDF i arhive (v. 1.8f); prozor za administratorsku lozinku (v. 1.8g) |
| Meni | meni desnog klika na radnoj površini: dodaj/ukloni/premesti stavke i separatore, vrati podrazumevano |
| Snimanje ekrana | folder, odlaganje (s), kopiranje u clipboard (xclip), obavest (notify-send), sličica/s za video |
| Obaveštenja | uključeno, ugao, trajanje, najviše na ekranu, Ne uznemiravaj, probno obaveštenje |
| Ekran | ugasi ekran posle, zaključaj posle, Win+L gasi ekran, ne gasi dok je prozor preko celog ekrana, čuvar ekrana (komanda, posle, Probaj), Ugasi ekran sada (v. 1.8h) |
| Vreme | grad (kao u WavePanelu ili svoj), °C/°F, vreme u runneru, „Probaj sada“ |
| Widgeti | 11 widgeta (sat, vreme, sistem, Pomodoro, odbrojavanje, beleška, zadaci, svetski sat, smene, čaj, citat); umanjen ekran (klik na ugao = položaj kolone), pa kartica za svaki widget: ikonica, opis, prekidač, ▲▼ za redosled; podešavanja se otvaraju u kartici kad je widget uključen (v. 1.8i) |
| Ikonice | uključi/isključi, mod, veličina, folder |
| Jezik | Automatski (prati sistem) i svi jezici iz `po/LINGUAS` u dve kolone (naziv na tom jeziku, ispod naziv na trenutnom jeziku); prozor postavki se menja odmah (v. 1.11) |

Postavke se otvaraju **samo jednom**: ponovno pokretanje samo pokaže postojeći prozor (i vrati ga ako je minimizovan, preko `wavewm --ctl activate`). Zatvaranje sa neprimenjenim izmenama pita: *Primeni i zatvori* / *Odbaci* / *Otkaži*. Lista stranica se pomera točkićem kad prozor nije dovoljno visok.

„Primeni" upisuje vrednosti u postojeći `~/.config/wavewm/appearance.toml` umesto da ga piše iznova: komentari, redosled, nepromenjeni redovi i ključevi koje stranice ne poznaju ostaju (izuzetak: komentari unutar `[[rules]]`), pa javlja WM-u (`_WAVEWM_RELOAD` na root prozoru); WM odmah ponovo učitava tema/font/kursor/pozadinu/miš/tastaturu/ikonice bez restarta.

### 1.8a Snimanje ekrana (`wavewm --shot`, `wavewm --record`)

- **Print** otvara dijalog `wavewm-capture` (Rust + Slint, bez Qt-a, u bojama i fontu trenutne teme): tri kartice (ceo ekran, aktivni prozor sa naslovom, oblast mišem), slika ili video, odlaganje u sekundama. Tastatura: `1` `2` `3` ili ←/→ način, `S`/`V` slika/video, ↑/↓ odlaganje, Enter snimi, Esc odustani. Pamti zadnji izbor (`~/.local/state/wavewm/capture-last`). Aktivni prozor je onaj koji je bio aktivan **pre** dijaloga (`--window ID`). Dok video traje, dijalog nudi samo „Zaustavi“. Bez `ffmpeg`-a video je isključen. Akcija prečice: `screenshot:dialog`.

- `wavewm --shot full|window|area [--delay N] [--out FAJL] [--window ID]`: slika se čita direktno sa X-a (GetImage) i upisuje kao PNG preko Cairo-a, bez spoljnih programa. `window` je aktivni prozor sa titlebarom i okvirom; `area` daje križić, vučeš pravougaonik (crta se okvirom od četiri tanka prozora, radi i uz kompozitor), Esc ili desni klik otkazuju.
- Bez `--out` ide u folder iz `[screenshot] dir` (podrazumevano `~/Pictures/Screenshots`) kao `Screenshot_GGGG-MM-DD_SS-MM-SS.png`. `delay` iz postavki važi ako ne zadaš `--delay`; odlaganje se čeka pre izbora prozora/oblasti.
- `copy = true` šalje snimak u clipboard preko `xclip`, `notify = true` javlja `notify-send`-om.
- `wavewm --record full|window|area`: pokreće `ffmpeg` (x11grab, libx264 ultrafast, `fps` iz postavki, parne dimenzije) u `Recording_….mp4`; isti poziv ponovo zaustavlja snimanje (PID u `$XDG_RUNTIME_DIR/wavewm-record.pid`, samo za vlasnika; bez te promenljive `/tmp/wavewm-record-UID.pid`. Čita se samo običan fajl ovog korisnika, upis ne prati simboličke veze, a signal ide samo `ffmpeg`-u ovog korisnika — `wm_config::recording`). Treba `ffmpeg`; ne snima zvuk.
- `appearance.toml`: `[screenshot] dir, delay, copy, notify, fps`.

### 1.8b Zaključavanje ekrana (`wavewm-lock`)

- **Win+L** (akcija `lock`), stavka „Zaključaj“ u runneru, ili ručno `wavewm-lock`. Ako se ne može pokrenuti, WM pokušava `loginctl lock-session`, pa `xdg-screensaver lock`.
- Izgled po temi: zamućena i zatamnjena slika ekrana (RENDER umanji ekran na serveru, pa box blur), veliki sat i datum na svakom monitoru („Četvrtak, 19. novembar“), a na monitoru sa mišem kartica sa slikom korisnika (`~/.face` ili AccountsService, inače početno slovo), imenom (GECOS), poljem sa tačkicama, oznakom rasporeda (US / RS lat, kad ih ima više) i porukama: „Pogrešna lozinka (2×)“ uz drmanje kartice, „Proveravam…“, upozorenje za Caps Lock, i poruke samog PAM-a (npr. faillock: nalog privremeno zaključan posle 3 pogrešna pokušaja).
- Tastatura: kucanje (srpska latinica i ćirilica preko istog mapiranja kao runner), Enter proveri, Backspace, Esc ili Ctrl+U obriši sve. Kursor je sakriven.
- Lozinka se proverava preko PAM-a (servis `wavewm-lock` → `auth include login`, kao i3lock) u posebnoj niti, pa ekran ne „zamrzne“ tokom kašnjenja posle greške. Lozinka se briše iz memorije posle provere.
- Bezbednost: uzima tastaturu i miš (pokušava 3 s, jer Win+L još drži WM); ako ne uspe — ili nema `libpam` — **ne zaključava** i izlazi sa greškom, umesto ekrana koji se ne može otključati. Novi prozori (obaveštenja, panel) ne mogu da ostanu iznad: prozor se ponovo podiže. Druga instanca (dupli Win+L) ne radi ništa. Prečice WM-a ne rade dok je zaključano.
- Pri suspendu/gašenju ekrana: u autostart `xss-lock --transfer-sleep-lock -- wavewm-lock`. Ako nešto zapne, sa druge konzole (Ctrl+Alt+F2): `pkill -x wavewm-lock`.

### 1.8c Obaveštenja (`wavewm-notify`)

- Daemon za `org.freedesktop.Notifications` (spec 1.2: Notify, CloseNotification, GetCapabilities, GetServerInformation; signali NotificationClosed i ActionInvoked) u Rustu (zbus + Cairo/Pango), u bojama i fontu teme. Radi sa `notify-send`, Firefoxom, Thunderbirdom, Discordom…
- Kartica: ikona i ime programa, vreme, ×; velika ikona ili slika (`image-data`, `image-path`, `app_icon`); podebljan naslov (do 2 reda); tekst sa `<b> <i> <u>` (linkovi i slike se uklanjaju, loš HTML ne kvari prikaz; do 6 redova); traka napretka (hint `value`); do 3 dugmeta akcija (prvo u boji akcenta). Kritična imaju crvenu ivicu i traku.
- Položaj: ugao radne površine, **tik uz panel** (podrazumevano **dole desno**: 8 px iznad panela, 12 px od desne ivice), primarni monitor; najnovije najbliže panelu, starija se pomeraju gore. Najviše 5 odjednom, ostala čekaju u redu.
- Ponašanje: miš preko kartice zaustavlja nestajanje; klik pokreće podrazumevanu akciju i zatvara, dugme svoju akciju, × ili desni/srednji klik samo zatvara. Trajanje 6 s (+4 s ako ima dugmad), kritična ostaju, `expire_timeout` programa ima prednost. `replaces_id` menja postojeću karticu. Uz picom: zaobljeni uglovi i kratko pojavljivanje.
- **Ne uznemiravaj:** prikazuju se samo kritična.
- WM ga pokreće pre autostarta (`pgrep -x wavewm-notify || exec wavewm-notify`); dok je uključen, `dunst` i slični se iz autostarta **preskaču** (inače bi se otimali za ime). Ako ime ipak drži drugi daemon, `wavewm-notify` se tiho povuče. Isključi ga u postavkama da bi koristio dunst (od sledeće prijave).
- Postavke → **Obaveštenja**: uključeno, položaj (4 ugla), trajanje, najviše na ekranu, Ne uznemiravaj, „Pošalji probno obaveštenje“. Daemon sam prati izmene `appearance.toml` (bez restarta).
- Iz skripti: `wavewm-notify --send "Naslov" "Tekst" [--urgency low|normal|critical] [--timeout MS] [--icon IME] [--action ključ=Natpis] [--replace ID] [--progress N] [--app IME]` ispisuje broj obaveštenja; `wavewm-notify --test`.
- `appearance.toml`: `[notifications] enabled, position ("top-right" | "top-left" | "bottom-right" | "bottom-left"), timeout, max_visible, dnd`.

### 1.8d Vreme i widgeti sata i vremena (`[weather]`, `[widgets]`)

- **Podaci:** Open-Meteo (besplatno, bez naloga). WM ih preuzima u pozadinskoj niti preko `curl`-a svakih 15 min (samo dok je uključen runner ili widget vremena) i upisuje u `~/.cache/wavewm/weather.json`; to čita i widget. Bez interneta ostaje zadnji keš (widget piše koliko je star), novi pokušaj za 2 min.
- **Lokacija:** *Kao u WavePanelu* (podrazumevano): isto mesto kao panelov dodatak „Prognoza“, istim redom kao panel (`resolvePlace()` u njegovom `Weather.qml`):
  1. mesto izabrano klikom u panelovom prozoru prognoze (`~/.local/state/wavepanel-qt/state.json`, ključ `weather:<instanca>`, dok je `forCity` isti grad);
  2. `latitude`/`longitude` iz `[plugins.weather]` u `~/.config/wavepanel-qt/config.toml`;
  3. panelov keš pretrage (`geocode` u istom `state.json`), inače se grad pretraži.
  Grad je `city` (panelov podrazumevani: Beograd), jedinice `units = "celsius" | "fahrenheit"`; instanca iz `[layout]` (npr. `weather#kuca`) nadjačava osnovnu. Poštuju se `XDG_CONFIG_HOME`/`XDG_STATE_HOME`. Starije verzije panela (drugi format) se čitaju pretragom ključeva u `~/.config/wavepanel*`. Ako panel nema podešavanja, važi grad iz postavki.
  *Svoj grad*: samo grad iz postavki; koordinate se nađu same (geokodiranje se pamti u `geocode.json`). °C ili °F.
- **Runner:** v. 1.5.
- **Widgeti** (crta ih `wavewm-desktop`, pa rade i kad su ikonice isključene; WM ga tada pokreće samo zbog widgeta): *sat i datum* i *vreme* (ikona ili simbol, temperatura, opis, grad, osećaj, vlažnost, sledeća 3 dana). U bojama teme, u izabranom uglu radne površine (ne ispod panela). Klik na vreme osvežava odmah. Bez pozadine iz postavki prozor je maskiran baš na kartice (zaobljeno), pa tuđa pozadina (feh) ostaje.
- Komandna linija: `wavewm --weather [GRAD]` ispiše vreme i prognozu; `wavewm --weather-info` kaže odakle je lokacija (koristi je stranica u postavkama).
- `appearance.toml`: `[weather] source ("wavepanel" | "own"), city, latitude, longitude, units ("c" | "f"), runner` i `[widgets] clock, weather, position`.
- Postavke: grad i izvor na stranici **Vreme**, uključivanje widgeta na stranici **Widgeti** (v. 1.8i).

### 1.8i Widgeti: sistem, Pomodoro, odbrojavanje, beleška, zadaci, svetski sat, smene, čaj, citat (BUG-012)

Svi widgeti stoje u **jednoj koloni** u izabranom uglu (podrazumevano: sat, vreme, sistem, Pomodoro, odbrojavanje,
beleška, zadaci, svetski sat, smene, čaj, citat; redosled se menja u postavkama),
u bojama teme, ispod prozora. Crta ih `wavewm-desktop`; WM ga pokreće čim je uključen bar jedan widget, i kad su
ikonice isključene.

**Raspored** (Postavke → Widgeti, gore):
- **Kolona u uglu** (podrazumevano): jedan ispod drugog od izabranog ugla, razmak 12 px. Kad sledeći ne staje u
  radnu površinu, kreće **nova kolona pored** (ka sredini ekrana) — widgeti nikad ne idu ispod panela (BUG-015).
- **Slobodno (prevuci mišem):** pređeš mišem preko widgeta, gore desno se pojavi ručica ⠿; prevučeš je gde hoćeš.
  Položaj se poravna na 8 px i pamti u `~/.config/wavewm/widget-positions.json` (`{"clock":[744,248], …}`),
  ostaje i posle restarta; ako se radna površina smanji (druga rezolucija, panel), widget se vrati unutar nje.
  Widgeti koje nisi pomerio i dalje stoje u koloni od izabranog ugla i zatvaraju rupu. „Poređaj ponovo“ briše
  ručne položaje (radna površina to vidi odmah). `[widgets] layout = "column" | "free"`.

**Postavke → Widgeti** je uređena kao galerija widgeta u drugim okruženjima:
- gore je **umanjen ekran** sa panelom i kolonom uključenih widgeta (pravim redom); klik na ugao slike menja
  položaj kolone, a pored piše koji je ugao izabran;
- ispod je **kartica za svaki widget**, redom kojim stoje u koloni: ikonica, naziv, jedan red opisa, ▲▼ (pomeri u
  koloni) i prekidač. Podešavanja widgeta (minuti Pomodoro-a, datum odbrojavanja, grad za vreme → dugme „Grad i
  izvor…“ vodi na stranicu Vreme) otvaraju se u kartici tek kad je widget uključen. Gore desno: „uključeno N od 5“.
- Redosled se čuva kao `[widgets] order`; `wavewm-desktop` ga primenjuje uživo (bez restarta), a nepoznata imena i
  duplikati se preskaču, pa widget koga nema u listi ide na kraj.


- **Sistem:** tri prstena — procesor (iz `/proc/stat`, razlika između dva čitanja), memorija (`MemTotal − MemAvailable`
  iz `/proc/meminfo`; ispod piše „RAM 3.1 / 15.6 GB“) i temperatura procesora. Osvežava se na 2 s, samo dok je widget
  uključen. Preko 85 % prsten postaje crven (boja „danger“ teme). Temperatura: `hwmon` čip `coretemp`, `k10temp`,
  `zenpower`, `cpu_thermal`, `soc_thermal` ili `acpitz` (prednost senzoru *Package*/*Tctl*/*Tdie*), inače
  `/sys/class/thermal` (`x86_pkg_temp` ili zona sa „cpu“ u imenu); bez senzora piše „—“.
- **Pomodoro:** rad → pauza → rad…, posle svakog N-tog rada duga pauza. Dugmad *Kreni / Pauza / Nastavi*, *Preskoči*,
  *Reset*; traka pokazuje koliko je faze prošlo, gore piše krug („krug 2/4“) i koliko je radova završeno danas. Pauza
  kreće sama čim se rad završi, a novi rad pokrećeš ti. Kraj faze: obaveštenje (`wavewm-notify --send … --app
  Pomodoro`, inače `notify-send`) i zvuk (`canberra-gtk-play -i complete`, inače `paplay` sa
  `/usr/share/sounds/freedesktop/stereo/complete.oga`, ako postoje). Stanje je u
  `~/.local/state/wavewm/pomodoro.json` (kraj faze kao apsolutno vreme), pa tajmer preživi restart programa i
  „Primeni“; ako je faza istekla dok program nije radio, prelazi se na sledeću.
- **Odbrojavanje:** naziv i datum („31.12.2026. 23:59“, „31.12.2026.“, „2026-12-31 23:59“, „2026-12-31“; bez sata =
  ponoć). Pokazuje „35 d 02 h 03 min“, u poslednjem danu „02:03:59“ (osvežava se svake sekunde), posle roka
  „Stiglo je!“. Postavke odmah pokazuju kako je datum shvaćen („✓ 31.12.2026. 23:59“) ili „✗ ne razumem datum“.
- **Beleška (sticky note):** papirić u boji (žuta, zelena, plava, roze ili boje teme). Klikneš i pišeš; tekst se
  upisuje sam (600 ms posle kucanja i odmah kad završiš) u običan fajl `~/.local/share/wavewm/note.txt`, pa ga
  možeš menjati i u editoru — widget prati fajl i pokaže izmenu (dok kucaš u widgetu, tvoje kucanje ima prednost).
  Dugačak tekst se pomera točkićem. Esc završava pisanje. Tastatura: klik na widget traži fokus od WM-a, kao kod
  preimenovanja ikonica, pa kucanje radi i kad je pre toga bio aktivan drugi prozor.
- **Zadaci (To-Do):** polje „+ Novi zadatak“ (Enter dodaje i ostaje za sledeći), kružić završava/vraća zadatak
  (završeni su precrtani, ispod otvorenih), dvoklik na tekst menja (Enter potvrdi, Esc odustani, prazno = ukloni),
  × (vidi se kad je miš na redu) briše, „Očisti završene“ uklanja gotove. Gore: „2 otvorena · 1 gotovo“. Više od 8
  zadataka: lista se pomera točkićem. Postavka „Prikaži i završene zadatke“. Fajl: `~/.local/share/wavewm/todo.json`
  (`{"items":[{"text":…, "done":…}]}`), poštuje se `XDG_DATA_HOME`; pokvaren fajl = prazna lista.
- **Svetski sat:** do 8 gradova; za svaki ime, vreme (veliko), razlika prema tvom vremenu („+8 h“, „−6 h“, „isto“),
  ☀/☾ (dan 6–22 h / noć) i „sutra“/„juče“ kad je tamo drugi dan. Letnje računanje vremena i polusatne zone
  (Kathmandu UTC+5:45) dolaze iz sistemske baze zona (Qt/tzdata). Postavke: lista od 50 gradova sa srpskim imenima
  (Beograd, Njujork, Tokio…) ili ručno upisana IANA zona (`Asia/Kathmandu`); uz svaki grad trenutno vreme, ▲▼ i ×.
- **Smene:** ciklus koji se ponavlja ukrug (npr. 12-24-12-48: dnevna, noćna, posle noćne, slobodan). Widget: velika
  obojena oznaka za danas („Danas: Dnevna“, ispod radno vreme „07–19“), „Sutra: Noćna · 19–07“ i narednih 7 dana;
  ručno promenjen dan ima tačkicu, a za danas piše i šta je bilo po rasporedu.
  Postavke (kartica „Smene“):
  - **Model rada:** 12-24-12-48, 12-24-12-72, 2 dnevne + 2 noćne + 4 slobodna, 4 na 4, 24-48, 24-72, tri smene
    nedeljno (J/P/N, pon–pet), dve smene nedeljno, radni dani (pon–pet), ili *svoj raspored*. Nedeljni modeli
    kreću od ponedeljka ove nedelje; izmena ciklusa koja odgovara nekom modelu ga sama prepoznaje.
  - **Ciklus:** dani kao krugovi u boji; klik na dan → druga vrsta, „Danas je ovaj dan ciklusa“ (tako se namešta
    početak — bez kucanja datuma) ili „Ukloni ovaj dan“; „+“ dodaje dan. Vrste: D dnevna, N noćna, J jutarnja,
    P popodnevna, 24 dežurstvo, S posle noćne, O slobodan, GO godišnji odmor, B bolovanje.
  - **Radno vreme** za svaku radnu vrstu iz ciklusa („07-19“, „06:30-18:30“; prazno = bez vremena).
  - **Kalendar od 4 nedelje** (od ponedeljka): klik na dan → zamena, godišnji odmor, bolovanje… *samo za taj dan*,
    ili „Po rasporedu“. Ispod je spisak izmena sa „Vrati“. Izmene starije od 60 dana se brišu pri snimanju.
  - **Napredno:** ciklus kao tekst i prvi dan ciklusa (datum), za ručno podešavanje.
- **Tajmer za čaj:** dugme za svaku vrstu („Zeleni · 3 min“, do 6 vrsta); klik pokreće odbrojavanje sa trakom i
  „Otkaži“; na kraju obaveštenje („Zeleni je gotov“, program „Čaj“) i zvuk, kao kod Pomodoro-a, a na widgetu ostaje
  „✓ Zeleni je gotov“ 5 minuta. Kraj se čuva u `~/.local/state/wavewm/tea.json` (preživi restart). Postavke: ime i
  minuti za svaku vrstu, ×, „+ Dodaj vrstu“.
- **Citat dana:** svaki dan drugi (ceo dan isti); klik na widget = sledeći. Ugrađeno 56 narodnih poslovica i misli
  antičkih autora (Seneka, Marko Aurelije, Lao Ce…, slobodan prevod), ili **tvoj fajl**
  `~/.local/share/wavewm/quotes.txt` — red = citat, autor posle „ — “, `#` = komentar. Tako se pravi i *reč dana*:
  redovi „reč — značenje“, a naslov widgeta promeniš u „Reč dana“. Dugme „Otvori fajl…“ ga napravi (sa primerom) i
  otvori u editoru; prazan fajl = ugrađeni citati.
- `appearance.toml`:
  ```toml
  [widgets]
  system = true
  pomodoro = true
  pomodoro_work = 25          # minuti (1–180)
  pomodoro_break = 5
  pomodoro_long_break = 15
  pomodoro_rounds = 4         # duga pauza posle svakog 4. rada (1–12)
  countdown = true
  countdown_label = "Nova godina"
  countdown_to = "31.12.2026. 23:59"
  note = true
  note_color = "yellow"       # yellow | green | blue | pink | theme
  todo = true
  todo_show_done = true
  world_clock = true
  world_zones = ["Europe/London", "America/New_York", "Asia/Tokyo"]
  shifts = true
  shift_pattern = "D, N, S, O"              # 12-24-12-48
  shift_start = "2026-11-28"                 # dan kada je ciklus na prvom danu (D)
  shift_times = ["D=07-19", "N=19-07"]
  shift_overrides = ["2026-12-06=GO"]        # pojedinačni promenjeni dani
  tea = true
  tea_presets = ["Zeleni:3", "Crni:4", "Biljni:6", "Beli:2"]
  quote = true
  quote_title = "Citat dana"  # ili "Reč dana"
  quote_source = "builtin"    # ili "file" (~/.local/share/wavewm/quotes.txt)
  order = ["clock", "weather", "system", "pomodoro", "countdown", "note", "todo", "world", "shifts", "tea", "quote"]
  ```

### 1.8e OSD za glasnoću i svetlinu

Prečice čija komanda menja glasnoću ili svetlinu (`pactl`/`wpctl`/`amixer`, `brightnessctl`/`light`/`xbacklight`;
podrazumevano `XF86AudioRaiseVolume`, `XF86AudioLowerVolume`, `XF86AudioMute`, `XF86MonBrightnessUp/Down`) WM
pokreće sam, odmah pročita novu vrednost i pokaže traku 300×58 px dole na sredini, 56 px iznad donje ivice radne
površine (iznad panela): ikonica zvučnika ili sunca, traka u boji akcenta teme i procenat, ili „Tiho“ kad je zvuk
isključen. Nestaje posle 1,5 s; novi pritisak produžava. Isključuje se sa `[windows] osd = false` (Postavke → Prozori)
— tada se komanda samo pokrene. Testovi: `classifies_shortcut_commands`, `parses_tool_output`, `draws_every_state`.

### 1.8f Podrazumevani programi (Postavke → Programi)

- Za svaku vrstu (terminal, web pretraživač, menadžer fajlova, e-pošta, torrent, muzika, video, slike, tekst editor,
  PDF, arhive) lista nudi instalirane programe koji u svom `.desktop` fajlu prijavljuju da je otvaraju (`MimeType=`;
  za terminal `Categories=TerminalEmulator`), sa ikonom.
- „Primeni“ upisuje izbor u **standardni `~/.config/mimeapps.list`** (`[Default Applications]`, i program na vrh
  `[Added Associations]`), pa važi za `xdg-open`, menadžere fajlova, Firefox/Chromium, GTK i Qt programe. Upisuju se
  samo promenjene vrste; ostatak fajla i komentari ostaju. Muzika/video/slike: glavni tipovi i svi tipovi te vrste koje
  izabrani program prijavi (npr. VLC i za `audio/x-ape`), pretraživač: `http`, `https`, `text/html`, `xhtml`.
- **Terminal** nema MIME tip: ide u `[apps] terminal` (`appearance.toml`) i na vrh `~/.config/xdg-terminals.list`
  (xdg-terminal-exec, koji koriste novije GLib/GNOME aplikacije). WM ga prosleđuje programima kao `$TERMINAL`, pa ga
  koriste runner (`> komanda`, `Terminal=true` programi) i autostart. Stavka „Terminal“ u podrazumevanom meniju
  desnog klika pokreće `rterm` (kao Win+T); u Postavke → Meni se menja kao svaka druga stavka.
- Prečice: akcije `app:terminal`, `app:browser`, `app:files` (podrazumevano `Super+Enter`, `Super+W`, `Super+E`).
  Stari `config.toml` koji WM pravi pri prvom pokretanju ima tačno `exec:alacritty`, `exec:firefox`, `exec:thunar`
  na tim kombinacijama: te vrednosti se tumače kao `app:…`, a svaka druga komanda koju si sam upisao ostaje.
- Kad ništa nije podešeno: pretraživač i fajlovi — prvi poznati u `PATH`-u (firefox, chromium…; thunar,
  pcmanfm-qt, dolphin…), terminal — `$TERMINAL`, pa qterminal, alacritty, kitty, foot…
- Iz skripti: `wavewm --launch terminal|browser|files` pokrene, `--print` samo ispiše komandu.

### 1.8g Prozor za administratorsku lozinku (`wavewm-polkit`)

Kad program traži prava administratora (`pkexec`, montiranje diska u menadžeru fajlova, GParted, instaliranje
paketa iz grafičkog programa…), sistemski servis `polkitd` traži da neko potvrdi lozinku. Prozor za to crta
**polkit agent** iz sesije. KDE i GNOME ga pokreću sami; goli WM-ovi (openbox, labwc, sway…) ne, pa takvi programi
padaju sa „Error creating textual authentication agent“. WaveWM ima svoj.

- **Izgled — kao zaključavanje (Win+L):** preko celog monitora na kom je miš: zamućena i zatamnjena slika ekrana
  (umanjena pa box blur, kao `wavewm-lock`), a **u sredini kartica** u bojama teme: slika korisnika u krugu
  (`~/.face`, `~/.face.icon` ili AccountsService, inače početno slovo) sa katancem, ime, poruka koju šalje polkitd
  (npr. „Authentication is needed to run `/usr/bin/gparted` as the super user“, prevedena ako polkit ima prevod),
  **ko traži** (komandna linija procesa sa PID-om), zaobljeno polje za lozinku (ivica u boji akcenta, crvena posle
  greške), upozorenje za Caps Lock, poruke PAM-a (pogrešna lozinka uz „drmanje“, zaključan nalog posle više
  pokušaja), Otkaži / Potvrdi. Više korisnika: „korisnik ▾“ ispod imena (ti prvi, root poslednji). Enter potvrđuje,
  Esc otkazuje. Više zahteva odjednom ide jedan za drugim („još N na čekanju“). Prozor je van WM-a
  (override-redirect, kao zaključavanje), pa ga panel i novi prozori ne mogu prekriti.
- **Bezbednost — agent nema nikakvu moć:**
  - lozinku ne proverava on: kroz zvaničnu biblioteku `libpolkit-agent-1` (istu koju koriste GNOME, KDE i LXQt)
    ide root pomoćniku `polkit-agent-helper-1`, koji je proverava preko PAM-a i **sam** javlja polkitd-u. Ni
    zlonamerni agent koji kaže „potvrđeno“ ne može ništa: test sa takvim agentom dobija od polkitd-a
    „Not authorized — This incident has been reported“;
  - prijavljuje se samo za sesiju u kojoj radi (logind); drugog agenta za istu sesiju polkitd odbija;
  - ne radi kao root (odbija da se pokrene);
  - lozinka se ne loguje; polje se briše čim se pošalje, a kopija bajtova se briše posle slanja (Qt-ove interne
    kopije teksta se ne mogu garantovano obrisati — isto važi za sve Qt/GTK agente);
  - dok je prozor otvoren, tastatura je uhvaćena: lozinka ne može da ode u drugi prozor ako neko „ukrade“ fokus.
  - Granica X11 (važi za svaki agent i za `sudo` u terminalu): program u tvojoj sesiji može da čita tastaturu
    ili nacrta lažni prozor. To rešava tek Wayland.
- WM ga pokreće pri prijavi (`pgrep -u $UID -x wavewm-polkit || exec wavewm-polkit`). Dok je uključen, drugi agenti
  iz autostarta (polkit-gnome, lxqt-policykit, polkit-kde, mate-polkit, xfce-polkit…) se preskaču.
- Postavke → Programi: „Prozor za administratorsku lozinku u boji teme“ (isključi da koristiš drugi agent; važi od
  sledeće prijave). `appearance.toml`: `[polkit] enabled`.
- Treba paket `polkit` (Arch ga ima uz `systemd`; u PKGBUILD-u je zavisnost).

### 1.8h Ekran: gašenje, zaključavanje, čuvar ekrana (`[screen]`, Postavke → Ekran)

- **Gašenje ekrana** (`blank_after`, minuti, podrazumevano 10 — isto što X server radi sam od sebe; 0 = nikad):
  WM postavi tajmere X servera (core screensaver „blank“ + DPMS standby/suspend/off), pa ekran gasi sam X server i
  pali ga na prvi pokret. Bez DPMS-a (npr. neki virtuelni ekrani) ekran samo pocrni.
- **Zaključavanje posle neaktivnosti** (`lock_after`): nit WM-a pita X (MIT-SCREEN-SAVER) koliko dugo nema miša i
  tastature i posle zadatog vremena pokrene `wavewm-lock` — jednom po periodu neaktivnosti. Za zaključavanje pre
  suspenda i dalje služi `xss-lock` (v. 1.8b).
- **Čuvar ekrana** (`saver_command`, `saver_after`): bilo koji program (npr. tvoj čuvar ekrana). WM ga pokrene posle
  zadatog vremena (ne preko zaključanog ekrana) i ugasi **čim pomeriš miš ili pritisneš taster** (cela grupa procesa:
  SIGTERM, pa SIGKILL). Program koji se sam ugasi na pokret takođe radi. `~` u komandi se širi.
- **Video i igre:** dok je aktivan prozor preko celog ekrana, nit stalno resetuje brojač (kao mpv), pa se ekran ne
  gasi i ništa se ne pokreće (`inhibit_fullscreen`, podrazumevano da; čuvar koji je sam preko celog ekrana se ne
  računa). Programi koji puštaju video **u prozoru** (Firefox, Chromium, VLC, Kodi…) to traže preko D-Bus-a
  (`org.freedesktop.ScreenSaver` `Inhibit`/`UnInhibit`, putanje `/org/freedesktop/ScreenSaver` i `/ScreenSaver`):
  to drži `wavewm-notify` i dok ima zahteva resetuje brojač na svakih 30 s. Zahtev programa koji je pao bez
  `UnInhibit` se briše sam. Ako ime već drži drugi program (npr. xfce4-power-manager), ide preko njega.
- **Win+L odmah gasi ekran** (`blank_on_lock`): posle zaključavanja (1,5 s) DPMS „off“.
- Komandna linija: `wavewm --screen status` (podešavanja i koliko dugo nema unosa), `--screen blank` (ugasi sada),
  `--screen saver` (probaj čuvar; isto što dugme „Probaj“).
- `wavewm --check-config` upozorava na `saver_after` bez komande.

### 1.9 Ikonice na desktopu (`wavewm-desktop`, Qt6/QML)

- **Izbor:** klik bira jednu ikonicu, **Ctrl+klik** dodaje/uklanja iz izbora, klik na prazno poništava. Tastatura (kad je kliknuta radna površina; WM joj tada daje fokus): **F2** preimenuj, **Delete** izabrane u smeće, **Enter** otvori izabrane, **Ctrl+A** sve, **Esc** poništi izbor.
- **Desni klik na ikonicu** otvara meni (`wavewm-menu --entry …`): *Otvori*, *Preimenuj… (F2)*, *Premesti u smeće* (`gio trash`), *Svojstva*. Ako je ikonica deo izbora od više stavki: *Otvori sve (N)* i *Premesti u smeće (N)*. Desni klik na pozadinu i dalje daje meni radne površine.
- **Preimenovanje (F2):** polje ispod ikonice, ime bez ekstenzije je označeno; Enter potvrđuje, Esc odustaje; greška (prazno, `/`, već postoji) se piše crveno ispod polja. Fajl/folder dobija novo ime i zadržava mesto; pokretaču (`.desktop`) se menja `Name=` u fajlu (prevedena imena se brišu), a fajl ostaje isti.
- **Svojstva:** ime (može se menjati), vrsta, lokacija, veličina (za folder i broj fajlova/foldera), datumi, vlasnik, dozvole; za pokretač komanda, opis i terminal. Kvačica *Dozvoli pokretanje/izvršavanje* menja izvršni bit. Meni javlja procesu ikonica preko lokalnog socketa (`wavewm-desktop --rename ID`, `--properties ID`): `$XDG_RUNTIME_DIR/wavewm-desktop.sock`, samo za vlasnika; komanda duža od 8 KB se odbacuje.
- Prikazuje `.desktop` programe, fajlove i foldere iz `~/Desktop` (ili izabranog foldera); skriveni fajlovi se preskaču.
- **Poravnate i zaključane:** mreža odozgo nadole, pa sledeća kolona; mape prve, abecedno; ne mogu se pomerati.
- **Slobodne:** prevlačenje bilo gde; položaj se pamti u `~/.config/wavewm/desktop-icons.json` i preživljava restart; prelazak u mrežu i nazad ne gubi slobodne položaje.
- Dupli klik pokreće (`.desktop` preko `sh -c`, ostalo preko `xdg-open`); jedan klik samo označava.
- `.desktop` **bez dozvole za izvršavanje** (npr. skinut sa interneta) se ne pokreće: prikazuje pravo ime fajla i znak upozorenja, a dupli klik nudi „Dozvoli pokretanje“ (`chmod +x`). Sve odjednom: `chmod +x ~/Desktop/*.desktop`.
- Iza ikonica je **ista pozadina kao na ekranu**: program čita pixmap koji je WM (ili feh, hsetroot…) postavio na root (`_XROOTPMAP_ID`) i prikazuje deo za svaki ekran, pa radi i uz slajd-šou i različite slike po monitoru. Promenu javlja X odmah (`PropertyNotify` na rootu; provera na 5 s ostaje samo kao rezerva). Ako pozadine na rootu nema, prozor je maskiran (XShape) samo preko ikonica.
- **Bez treptaja pri prijavi i promeni pozadine:** ranije su ikonice i widgeti na trenutak stajali na tamnoj boji prozora (#1a1b26) — WM je pokretao radnu površinu pre nego što je postavio pozadinu, a nova slika se učitavala asinhrono dok je stara već bila sklonjena. Sada: (1) WM čeka pozadinu pre pokretanja radne površine; (2) prozor radne površine je sakriven dok se isečak pozadine ne učita (ako pozadina tek treba da stigne, čeka je do 3 s); (3) dve slike (`bg0`/`bg1`): nova se učitava ispod, a stara se sklanja tek kad je nova spremna. Svaki sloj na strani radne površine je sam dovoljan (provereno mutacijom); `tests/startup_flicker_smoke.sh` snima ~100 kadrova u sekundi i ne sme naći nijedan tamni.
- Sloj ikonica se crta **softverskim Qt Quick rendererom** (ravne slike i tekst ne traže GPU): pod Xvfb-om je privatna memorija oko 9 MB naspram oko 73 MB sa GPU putem. Za GPU: `WAVEWM_DESKTOP_RENDER=gpu`; `QT_QUICK_BACKEND` ili `QSG_RHI_BACKEND` koje sam postaviš imaju prednost.
- Ikonice samo na primarnom monitoru, unutar radne površine (ispod/iznad panela); pozadina na svakom monitoru.
- Prati `appearance.toml` i folder uživo; WM ga pokreće i gasi.

### 1.9a WavePanel uz WaveWM

- Panelovo dugme **Zaključaj** podrazumevano pokreće `i3lock`, a **Odjava** `openbox --exit` (ako je Openbox instaliran) ili `loginctl terminate-session`. Za WaveWM u `~/.config/wavepanel-qt/config.toml`:
  ```toml
  [plugins.menu]
  lock_command = "wavewm-lock"
  logout_command = "pkill -TERM -x wavewm"
  ```
  (`SIGTERM` je čist izlaz WM-a, pa se završava i sesija.)
- „Prikaži radnu površinu“ u panelu šalje `_NET_SHOWING_DESKTOP` i radi isto kao Win+D.

### 1.10 Pokretanje i autostart

- WM prvo preuzme root i objavi EWMH, pa tek onda pokreće autostart (WavePanel proverava `_NET_CLIENT_LIST`).
- Autostart = programi iz `config.toml` + programi iz `appearance.toml` (bez duplikata).
- Podrazumevani autostart: `picom`, `nm-applet`, `wavepanel-qt`. Obaveštenja pokreće sam WM (`wavewm-notify`, v. 1.8c); `dunst` iz starijeg `config.toml` se tada preskače.
- Sesija (`wavewm-session`): postavlja `XDG_*`, pokreće D-Bus ako treba, beleži log u `~/.local/state/wavewm/wavewm.log`. Čist izlaz iz WM-a (Super+Shift+Q, SIGTERM) završava sesiju; **pad WM-a ne**: sesija ga ponovo pokrene (najviše 5 puta u minuti), otvoreni prozori ostaju, a autostart se ne ponavlja. U samom WM-u interna greška u obradi jednog događaja se hvata i događaj preskače.

### 1.11 Jezici i prevodi

- **Izvorni tekst je engleski**, prevodi su standardni gettext katalozi u `po/`: `sr@latin.po` (srpski, latinica, ekavica — piše se ručno), `sr.po` (ćirilica — pravi se automatski iz latinice, `tools/i18n/translit.py`), `de`, `es`, `fr`, `pl`, `pt_BR`, `ru`, `uk` i `wavewm.pot` (šablon za nove jezike).
- **Jedan spisak jezika: `po/LINGUAS`.** Iz njega `crates/wm-i18n/build.rs` ugrađuje kataloge u Rust programe, `cmake/wavewm_i18n.cmake` pravi Qt resurs (`:/i18n/LINGUAS`, `:/i18n/<oznaka>.po`), a strana Jezik u postavkama i `wavewm --language-code` čitaju isti spisak. Naziv jezika je `X-Language-Name` iz zaglavlja kataloga. Nov jezik = nov `.po` + red u `LINGUAS` (`extract.py --init`), bez izmene koda.
- **Množina** se računa po `Plural-Forms` iz zaglavlja svakog kataloga (mali evaluator C izraza, isti u Rust-u i C++-u): engleski/nemački/španski 2 oblika, francuski i brazilski portugalski (0 i 1 su jednina), srpski/ruski/ukrajinski 3 oblika, poljski 3 oblika sa drugim pravilom (21 → „5+“).
- **Kontekst (`msgctxt`):** kratki tekst koji bi se pomešao sa drugim dobija kontekst — `NC_("shift", "D")` / `wtrc("shift", …)`. Tako se prevode oznake smena.
- **Oznake smena po jeziku:** u podešavanjima ostaje interni kod (`D, N, J, P, 24, S, O, GO, B`), pa raspored ne zavisi od jezika; widget, kalendar i polje „Ciklus“ prikazuju i primaju oznaku na jeziku korisnika (engleski `D, N, M, A, 24, R, O, V, SL`; nemački `T, N, F, S, 24, NN, FR, U, K`; ćirilica `Д, Н, Ј, П, 24, С, О, ГО, Б`…). Pri kucanju prvo važi oznaka na trenutnom jeziku (nemačko „S“ = Spät = popodnevna), pa interni kod (stari unosi). Svaki jezik mora imati različite oznake (test).
- **Pokretač i račun rade na svim jezicima istovremeno:** „vreme/weather/Wetter/tiempo/météo/pogoda/tempo/погода Grad“ i „20% od/of/von/de/z/от/від 150“.
- **Redosled izbora jezika** (isto u svim programima): `WAVEWM_LANG` → `language = "…"` na vrhu `~/.config/wavewm/appearance.toml` (Postavke → Sistem → Jezik; `auto` = preskoči) → isto u `$XDG_CONFIG_DIRS/wavewm/appearance.toml` (obično `/etc/xdg/…`, upisuje ga instaler) → `LANGUAGE`, `LC_ALL`, `LC_MESSAGES`, `LANG` → engleski. `sr_RS.UTF-8@latin` → `sr@latin`, `sr_RS.UTF-8` → `sr`, `de_AT.UTF-8` → `de`, `pt_PT` → `pt_BR` (isti jezik, drugi region), nepodržan jezik → engleski. `wavewm --language-code <locale>` ispisuje rezultat (koristi ga `wavewm-set-default-language`).
- **Promena u radu:** prozor postavki se prevede čim izabereš jezik (`QQmlEngine::retranslate`); „Primeni“ upisuje `language` i javlja WM-u — WM (runner, Alt+Tab, OSD, meniji prozora) i `wavewm-desktop` (widgeti, meni ikonica) prelaze odmah, a `wavewm-lock`, `wavewm-notify` i dijalog za snimanje pri sledećem pokretanju.
- **Instaleri:** uz „Automatski“ WaveWM prati `LANG` koji upiše instaler (Calamares piše `/etc/locale.conf`). Izričito: `wavewm-set-default-language [oznaka]` upisuje `language` u `/etc/xdg/wavewm/appearance.toml`; za Calamares postoji gotov modul `packaging/calamares/shellprocess@wavewm-language.conf` (uputstvo u `packaging/calamares/README.md`).
- Podaci u podešavanjima su nezavisni od jezika: podrazumevani nazivi čajeva, stavki menija i naslov citata se upisuju na engleskom i prevode pri prikazu; vremenska prognoza se kešira na engleskom. Citati dana: engleske poslovice i antički autori; srpski katalog ima naše narodne poslovice.
- Logovi i izlaz komandne linije (`--check-config`, `--help`) su na engleskom i ne prevode se.
- **Za prevodioce:** `python3 tools/i18n/extract.py` osveži `po/` iz koda; `--check` javlja tekst bez srpskog prevoda, višak, pogrešne `%1`/`%n`/HTML tagove i broj oblika množine u svakom jeziku, i zastarele fajlove (deo CI-ja); `--stats` pokazuje koliko je prevedeno. Ostali jezici smeju da kasne (neprevedeno ostaje engleski), srpski mora biti potpun.
- **Napomene za prevode:** nazivi meseci služe samo za datum na satu (`%1, %3 %2`), pa su u ruskom, ukrajinskom i poljskom u genitivu („4 декабря“); citati dana su poslovice — prevedene odgovarajućom poslovicom tog jezika, ne doslovno.

### 1.12 Prelazak sa LinuxWM-a

Projekat se zvao LinuxWM. Pri prvom pokretanju `wavewm` (ili bilo kog Qt programa) stari folderi `~/.config/linuxwm`, `~/.local/state/linuxwm`, `~/.local/share/linuxwm` i `~/.cache/linuxwm` se premeštaju u `…/wavewm` (na starom mestu ostaje symlink), a stare komande u podešavanjima (`linuxwm-menu`…) se zamene novim. Postojeći `…/wavewm` se nikad ne prepisuje. Ručno: `wavewm --migrate`. Paket `wavewm` zamenjuje `linuxwm` i ostavlja `linuxwm-lock` kao vezu ka `wavewm-lock` (za starije WavePanel podešavanje). X atomi su sada `_WAVEWM_*`, promenljive `WAVEWM_*`, PAM servis `wavewm-lock`.

### 1.13 Artwork

`data/branding/wavewm.svg` (logo i ikonica programa, instalira se kao `wavewm` u hicolor temu), `data/branding/social-preview.jpg` (slika za GitHub) i četiri 4K pozadine u `data/wallpapers/` (Dusk, Dawn, Lagoon, Lines) koje se instaliraju u `/usr/share/backgrounds/wavewm`; u Postavke → Pozadina (folderi) dugme „Dodaj WaveWM pozadine“. Sve se pravi skriptama `tools/artwork/make_wallpapers.py` (numpy + Pillow, bilo koja rezolucija) i `tools/artwork/make_banner.sh`.

---

## 2. Struktura projekta

```
WaveWM/
├── Cargo.toml                  Cargo workspace (x11rb 0.13, serde, toml, cairo/pango...)
├── PKGBUILD, wavewm.install   Arch paket iz ovog foldera (makepkg -si), poruka posle instalacije
├── packaging/aur/              AUR paketi: wavewm (izdanje, tarball taga), wavewm-git (main), .SRCINFO, uputstvo
├── tools/packaging/srcinfo.sh  .SRCINFO bez pacman-a (isti raspored kao makepkg --printsrcinfo)
├── README.md, README.sr.md     opis projekta (engleski / srpski), CHANGELOG.md, CONTRIBUTING.md, LICENSE (GPL-3)
├── common/menu_defaults.h      zajedničke podrazumevane stavke menija (desktop + postavke)
├── common/i18n.h               prevodi za Qt programe: izbor jezika, spisak iz :/i18n/LINGUAS, PoTranslator (.po iz
│                               resursa, Plural-Forms, msgctxt), wtr/wtrn/wtrc, N_/NC_
├── common/migrate.h            Qt programi: LinuxWM → WaveWM folderi (poziva `wavewm --migrate`)
├── po/                         prevodi: LINGUAS (spisak jezika), wavewm.pot, sr@latin.po (ručno, ekavica),
│                               sr.po (ćirilica, generisan), de, es, fr, pl, pt_BR, ru, uk
├── common/widget_order.h       redosled widgeta (`[widgets] order`): lista i normalizacija (desktop + postavke)
├── common/shifts.h, world_cities.h   raspored smena i gradovi svetskog sata (desktop + postavke)
├── docs/WaveWM.md             ovaj dokument
├── docs/AUDIT.md               audit od 18. 11. 2026: nalazi, ispravke, preporuke
├── docs/AUDIT-0.3.md           audit pred izdanje 0.3.0 (prevodi, sigurnost, memorija, treptaj, pakovanje)
├── data/themes.toml            56 tema (44 iz AudioWave-a + 12 novih)
├── tools/convert_audiowave_themes.py   AudioWave JSON → themes.toml
├── tools/i18n/                 extract.py (kod → po/, --check), translit.py (latinica → ćirilica), ekavica.py
├── tools/artwork/              make_wallpapers.py (pozadine), make_banner.sh (social preview)
├── data/wallpapers/, data/branding/   4K pozadine, logo (SVG), social preview
├── cmake/wavewm_version.cmake  čita verziju iz korenskog Cargo.toml (za Qt programe)
├── cmake/wavewm_i18n.cmake     pravi i18n.qrc iz po/LINGUAS (objektna biblioteka wavewm_i18n)
├── common/version_flag.h       zajednički `--version` za Qt programe
├── packaging/                  wavewm-session (skripta sesije), wavewm.desktop (xsession), wavewm-lock.pam,
│                               wavewm-set-default-language, calamares/ (modul za podrazumevani jezik)
│
├── crates/
│   ├── wm-core/                glavni program `wavewm`
│   │   └── src/
│   │       ├── main.rs         ulazna tačka: config → tema → WM → desktop → autostart
│   │       ├── wm/             srce WM-a, podeljeno po odgovornosti (isti `impl WindowManager`)
│   │       │   ├── mod.rs        struktura WindowManager, konstante, tipovi, `new`/`run`/`handle_event`
│   │       │   ├── events.rs     mapiranje, uklanjanje, configure, EWMH poruke i svojstva
│   │       │   ├── input.rs      prečice: grab, izvršavanje akcija, regrab
│   │       │   ├── app_switch.rs Alt+Tab preklopnik
│   │       │   ├── pointer.rs    miš: klikovi, pomeranje/resize, kursori ivica
│   │       │   ├── focus.rs      fokus, podizanje, zatvaranje, „pažnja“
│   │       │   ├── windows.rs    minimizacija/maksimizacija/fullscreen, raspored, položaj novih
│   │       │   ├── workspace.rs  radni prostori
│   │       │   ├── monitors.rs   RandR, spašavanje prozora
│   │       │   ├── reload.rs     reload konfiguracije i teme
│   │       │   ├── frames.rs     crtanje ivica i titlebara
│   │       │   └── helpers.rs    funkcije bez stanja
│   │       ├── signals.rs      SIGHUP/SIGTERM → svojstva na rootu
│   │       ├── check.rs        `wavewm --check-config`
│   │       ├── state.rs        modeli: prozori, radni prostori, monitori, dock strutovi
│   │       ├── ewmh.rs         EWMH/ICCCM atomi, čitanje/pisanje svojstava
│   │       ├── keys.rs         parsiranje prečica, grab tastera
│   │       ├── defaults.rs     podrazumevani programi: mimeapps.list, xdg-terminals.list, `app:*`, `--launch`
│   │       ├── weather.rs      vreme: Open-Meteo preko curl-a, WavePanel lokacija, keš, pozadinska nit, runner
│   │       ├── runner/         Alt+F2: mod.rs (izgled, tasteri), model.rs (pretraga, istorija, fajlovi, sistem),
│   │       │                   apps.rs (.desktop, prevodi, akcije), calc.rs (račun)
│   │       ├── switcher.rs     Alt+Tab: kartice, raspored, grupisanje
│   │       ├── workspaces.rs   pomoćne funkcije radnih prostora
│   │       ├── appearance.rs   primena postavki: xinput, setxkbmap, xrdb, ikonice
│   │       ├── screen.rs       gašenje ekrana (X/DPMS tajmeri), neaktivnost: zaključavanje, čuvar ekrana
│   │       ├── wallpaper.rs    pozadina bez feh-a: slike, kategorije, slajd-šou, po monitoru, root pixmap
│   │       ├── autostart.rs    pokretanje programa bez zombija
│   │       └── errors.rs
│   ├── wm-i18n/                prevodi za Rust programe: tr!/trn!/n_!, izbor jezika, .po ugrađeni u binarku
│   │                           (build.rs čita po/LINGUAS), plural.rs (Plural-Forms), msgctxt
│   ├── wm-config/              config.toml + appearance.toml (serde), podrazumevane prečice, migrate.rs (LinuxWM)
│   │   └── tests/              fixture koji je napisala Qt aplikacija → mora da se parsira u Rustu
│   ├── wm-theme/               učitavanje i slaganje tema (RawTheme → Theme)
│   ├── wm-titlebar/            crtanje titlebara (Cairo/Pango), hit-test dugmadi, XShape
│   ├── wm-ui/                  zajedničko crtanje za runner, Alt+Tab, zaključavanje i obaveštenja: Cairo/Pango,
│   │                           prozor preko ekrana (Overlay, providnost uz picom, slanje dela slike), icons.rs (teme
│   │                           ikona, SVG preko resvg, _NET_WM_ICON), thumbs.rs (sličice i umanjen ekran: Composite +
│   │                           RENDER), keyboard.rs (keycode → keysym → znak, latinica/ćirilica, Caps, grupe)
│   ├── wm-lock/                `wavewm-lock`: auth.rs (PAM preko dlopen), view.rs (izgled), blur.rs, clock.rs
│   ├── wm-notify/              `wavewm-notify`: D-Bus server (zbus), model.rs (hintovi, slike, raspored),
│   │                           render.rs (kartica), markup.rs (bezbedan Pango markup), inhibit.rs
│   │                           (org.freedesktop.ScreenSaver: „ne gasi ekran dok ide video“)
│   └── wm-capture/             `wavewm-capture`: dijalog za Print u Rustu + Slintu (ui/capture.slint)
│
├── settings/                   wavewm-settings (Qt6/QML)
│   ├── src/{backend,minitoml,desktopentry,shortcuts,defaultapps,wallpapers,main}.*   logika, mini TOML parser (sa nizovima),
│   │                                                .desktop parser, podrazumevani programi (mimeapps.list), folderi pozadina
│   ├── qml/{Main,ThemeCard}.qml                     20 stranica
│   └── tests/test_backend.cpp                       50 testova
│
├── desktop/                    wavewm-desktop (ikonice), wavewm-menu (meni desnog klika), wavewm-polkit, Qt6/QML
│   ├── src/{desktopbackend,iconlayout,iconprovider,menuitems,main,menu_main}.*   menuitems: stavke, kategorije programa
│   ├── src/rootbackdrop.*                           pozadina iza ikonica: pixmap sa roota (_XROOTPMAP_ID), po ekranu
│   ├── src/polkit{listener.c,agent,helpers,_main}.*   polkit agent: GObject listener, sesija, zahtevi, boje teme
│   ├── qml/Polkit.qml                               prozor za lozinku
│   ├── qml/{Desktop,Menu}.qml                       Menu: kaskadni meni sa podmenijima
│   └── tests/test_desktop.cpp                       42 testa
│
└── tests/
    ├── ewmh_smoke.py           xlib test: dijalozi, ABOVE, attention, MOVERESIZE (Xvfb)
    ├── snap_smoke.py           xdotool+xlib: snap, dvoklik, Alt+prevlačenje, ivice, radni prostori (Xvfb)
    ├── xi2_smoke.sh + xi2_probe.py  GTK3/XInput2 (kao Firefox): bez Leave/Enter pri kliku, selekcija i točkić (Xvfb)
    ├── live_settings_smoke.{sh,py}  SIGHUP reload uživo: radni prostori, titlebar, XSETTINGS, qt6ct (Xvfb)
    ├── p2_smoke.{sh,py}        stacking, sticky, skip_*, ping/ubijanje zamrznutog (Xvfb)
    ├── undecorated_smoke.{sh,py}  _MOTIF_WM_HINTS: prozor bez titlebara (Xvfb)
    ├── rules_smoke.{sh,py}     [[rules]]: prostor, veličina, above, sticky, titlebar, maximized (Xvfb)
    ├── tray_smoke.{sh,py}      program sakrije prozor na X (tray) i ponovo ga prikaže (Xvfb)
    ├── runner_switcher_smoke.{sh,py}  Alt+F2 i Alt+Tab pravim tasterima (+ runner_switcher_wins.py)
    ├── hostile_smoke.{sh,py}   neprijateljski klijenti: WM ne sme pasti (Xvfb, debug build)
    ├── shot_smoke.sh           --shot full/window/area i --record start/stop (Xvfb + ffmpeg)
    ├── interaction_smoke.{sh,py}  sintetički ConfigureNotify (root koordinate) i Alt+Tab uz držanu taster miša
    ├── lock_smoke.{sh,py}      zaključavanje: pogrešna/tačna lozinka (PAM test servisi), jedna instanca, ostaje na vrhu,
    │                           prečice ne rade, bez tastature ne zaključava, poruka PAM-a, Win+L (Xvfb, root)
    ├── widgets_smoke.sh        svih 11 widgeta bez ikonica, maska, klikovi i kucanje, redosled, gašenje (Xvfb)
    ├── notify_smoke.{sh,py}    obaveštenja: D-Bus metode i signali, slaganje, zamena, isticanje, pauza mišem, akcije,
    │                           red čekanja, kritična, DND i položaj iz postavki (Xvfb + dbus-run-session)
    ├── cli_smoke.sh            --version, --help, --check-config (bez X servera)
    ├── multimonitor_smoke.py   xlib test: RandR, maksimizacija po monitoru, spašavanje (Xorg dummy)
    └── xorg-dummy.conf         konfiguracija za gornji test
```

Veličina: oko 6500 linija Rusta + oko 2400 linija C++/QML.

### Tok podataka

```
 wavewm-settings ──snima──▶ appearance.toml ──┐
        │                                      │ (prati ga i wavewm-desktop)
        └── xprop _WAVEWM_RELOAD ──▶ wavewm ─┴─▶ reload_all()
                                         │          ├─ tema + font  → titlebari se iscrtavaju ponovo
                                         │          ├─ kursor       → xrdb + Xcursor
                                         │          ├─ pozadina     → nit „pozadina“ (root pixmap; slajd-šou)
                                         │          ├─ miš          → xinput
                                         │          ├─ tastatura    → setxkbmap
                                         │          └─ ikonice      → pokreni/ugasi wavewm-desktop
                                         ▼
                              X server (EWMH atomi) ◀── WavePanel čita taskbar, radne prostore, strut
```

### Konfiguracioni fajlovi

| Fajl | Ko ga piše | Sadržaj |
|---|---|---|
| `~/.config/wavewm/config.toml` | ti (WM ga napravi pri prvom pokretanju) | `[general]`, `[workspaces]`, `[keybinds]`, `[autostart]` |
| `~/.config/wavewm/appearance.toml` | `wavewm-settings` (smeš i ručno) | tema, pozadina, font, miš, kursor, tastatura, autostart, `[menu]`, `[screenshot]`, ikonice, `[[rules]]` |
| `~/.config/wavewm/themes.toml` | ti | tvoje teme, nadjačavaju sistemske po imenu |
| `~/.config/mimeapps.list` | stranica „Programi“ (standardni XDG fajl, dele ga svi programi) | čime se otvaraju linkovi, folderi i fajlovi |
| `~/.config/xdg-terminals.list` | stranica „Programi“ | podrazumevani terminal (xdg-terminal-exec) |
| `~/.config/wavewm/desktop-icons.json` | `wavewm-desktop` | slobodni položaji ikonica |
| `~/.local/state/wavewm/wavewm.log` | sesija | log WM-a (`RUST_LOG=debug` za detalje); preko 5 MB (`WAVEWM_LOG_MAX_MB`) stari sadržaj ide u `wavewm.log.old` i tokom rada |

Primer `appearance.toml`:

```toml
theme = "dracula"

[wallpaper]
path = "/home/alen/slike/pozadina.jpg"   # izvor "image"
mode = "fill"
source = "folder"                        # ili "image"
folders = ["/home/alen/Slike/Pozadine"]  # podfolderi su kategorije
folders_off = []                         # folderi sa liste koji su isključeni
category = ""                            # npr. "/home/alen/Slike/Pozadine/Priroda"; prazno = sve
order = "random"                         # ili "sequential"
interval = 30                            # minuta; 0 = ne menja se sama
per_monitor = true
color = "#000000"

[screen]
blank_after = 10                         # minuta; 0 = nikad
lock_after = 0
saver_command = ""                       # npr. "~/Programi/moj-cuvar --fullscreen"
saver_after = 0
inhibit_fullscreen = true
blank_on_lock = false

[keyboard]
apply = true
layouts = "us,rs"
variants = ",latin"
options = "grp:alt_shift_toggle,caps:escape"

[autostart]
apps = ["nm-applet", "sh -c 'sleep 2; wavepanel-qt'"]

[desktop]
icons = true
mode = "grid"        # ili "free"
size = 64
folder = ""          # prazno = ~/Desktop
```

### Testovi

| Sloj | Broj | Šta pokriva |
|---|---|---|
| Rust (`cargo test --release --workspace`) | 210 | PID fajl snimanja (veza na tuđi fajl, vlasnik), čekanje pozadine pre radne površine; prevodi (Plural-Forms za 2/3/4 oblika i neispravna pravila, oznake jezika, svi katalozi iz LINGUAS, msgctxt), geometrija, hit-test, teme, config, pozadina (načini, crtanje po monitoru, kategorije, izbor redom/nasumično, EXIF, JPEG/PNG/WebP/BMP), komande za xinput/setxkbmap, monitori, dijalozi; zaključavanje (PAM pomoćne, blur, datum, raspored kartice); obaveštenja (markup, hintovi, slike, trajanje, slaganje, kartica); vreme (Open-Meteo JSON, geokodiranje, WavePanel u bilo kom formatu, upiti runnera); kontrast teksta u svim temama (i naslova na gradijentu naslovne trake); bleđenje okruglih dugmadi neaktivnog prozora; `~/.icons/default`; OSD (komande, izlaz `pactl`/`wpctl`/`brightnessctl`, crtanje); zaštita od krađe fokusa i X vremena; ograničenje loga; podrazumevani programi (mimeapps.list, `.desktop` ID-evi, stari `config.toml`); pokretanje polkit agenta i preskakanje drugih |
| Qt settings (`settings_tests`) | 54 | TOML nizovi i nizovi tabela, pravila, autostart, tastatura, ikonice, `.desktop` parser, meni (izmena na mestu, stilovi), obaveštenja, vreme i widgeti, OSD/fokus/ARGB opcije, „Primeni“ čuva komentare i nepoznate ključeve, podrazumevani programi (kandidati, tipovi, upis u mimeapps.list i xdg-terminals.list); folderi pozadina (slike, kategorije, upis `[wallpaper]`, trenutne slike); widgeti sistem/Pomodoro/odbrojavanje (granice, upis, provera datuma); redosled widgeta (▲▼, ivice, upis `order` uz očuvane komentare); beleška i zadaci (boja, „prikaži završene“); raspored widgeta (kolona/slobodno, broj pomerenih, „Poređaj ponovo“); svetski sat (zone, duplikati, najviše 8), smene (model rada, „danas je ovaj dan“, slaganje i brisanje dana uz isti današnji dan, radno vreme, kalendar od ponedeljka, izmene dana, brisanje starih izmena), vrste čaja, izvor citata |
| Qt desktop (`desktop_tests`) | 44 | prevodi (spisak iz `:/i18n/LINGUAS`, Plural-Forms, svi katalozi), oznake smena po jeziku (engleski, nemački, ćirilica, jedinstvene u svakom jeziku), mreža, slobodni mod, pamćenje položaja, praćenje fajla, izbor, preimenovanje, svojstva, nepoverljivi pokretači, generator menija (kategorije, @kategorije/@programi), widgeti bez ikonica, boje teme, zaobljena maska, keš vremena uživo; polkit: redosled korisnika, poruke PAM-a, ko traži (`/proc/PID/cmdline`), boje teme; pozadina sa roota (ZPixmap LSB/MSB, isecanje po ekranu, `image://rootbg`); `/proc/stat`, `/proc/meminfo`, temperatura iz lažnog `/sys` (prioritet čipova), Pomodoro ciklus sa lažnim satom (pauza sama, duga pauza, preživi restart), formati datuma odbrojavanja, redosled widgeta iz `order` (nepoznati, duplikati, nedostajući); slobodan raspored (upis, čitanje posle restarta, nepoznat widget, „Poređaj ponovo“); beleška (odloženi upis, upis pri gašenju, spoljna izmena fajla, neupisano ima prednost), To-Do (dodaj, završi, pomeri, izmeni, prazno = ukloni, očisti, druga instanca prati fajl, pokvaren JSON); svetski sat (Tokio, Njujork, UTC+5:45, noć, nepoznata zona), smene (ukrug i unazad, formati; 12-24-12-48 sa stvarnim datumima, modeli, radno vreme, izmene dana), čaj (lažni sat, restart, jedno obaveštenje, otkaži), citat (ceo dan isti, „sledeći“, autor, svoj fajl) |
| `tests/ewmh_smoke.py` (Xvfb) | 12 provera | dijalozi, ABOVE, attention, MOVERESIZE |
| `tests/snap_smoke.py` (Xvfb) | 18 provera | Super+strelice, dvoklik, vučenje do ivice, Alt+klik, Ctrl+Alt+strelice |
| `tests/multimonitor_smoke.py` (Xorg dummy) | 9 provera | RandR, maksimizacija, fullscreen, spašavanje prozora |
| `tests/p2_smoke.py` (Xvfb) | 27 provera | stacking, sticky, skip_*, ping/ubijanje |
| `tests/undecorated_smoke.py` (Xvfb) | 10 provera | `_MOTIF_WM_HINTS`, uživo promena, maksimizacija, `_NET_FRAME_EXTENTS` |
| `tests/rules_smoke.py` (Xvfb) | 18 provera | `[[rules]]`: radni prostor, veličina, above, sticky, skip_taskbar, maximized, titlebar nadjačava hint; prečica `Super+S` |
| `tests/interaction_smoke.py` (Xvfb) | 20 provera | `--ctl` akcije, minimizacija (`WM_CHANGE_STATE` i `_NET_WM_STATE_HIDDEN`), sintetički ConfigureNotify nosi root koordinate (Qt `startSystemMove` ne "beži"), pozicija koju program sam traži po `win_gravity` (NorthWest: okvir, Static: prozor; ConfigureNotify javlja pravi položaj), Alt+Tab radi dok je taster miša držana (drag&drop) |
| `tests/runner_switcher_smoke.sh` (Xvfb) | 15 provera | runner: otvaranje/Esc i grab, skok na prozor, `>` komanda, račun; Alt+Tab, dvostruki Alt+Tab, ``Alt+` ``, Q zatvara prozor, nema zaostalog grab-a; Alt držan + Tab, Tab; Win+D tamo i nazad, aktivacija od programa (Electron) ne prekida Win+D; Alt+F4 |
| `tests/widgets_smoke.sh` (Xvfb) | 17 provera | widgeti bez ikonica, crtanje gore desno; sistem, Pomodoro i odbrojavanje u koloni; klik na „Kreni“ upisuje stanje; promena redosleda uživo (Pomodoro na vrh, bez rupa u maski); klik na belešku i kucanje (note.txt), Enter dodaje zadatke (todo.json), spoljna izmena beleške; čaj, svetski sat, smene i citat u koloni, klik na vrstu čaja pokreće tajmer; 10 widgeta na 1280×800: druga kolona, ništa ispod ivice; slobodno: prevlačenje za ručicu pamti položaj; gašenje kad se isključe |
| `tests/lock_smoke.sh` (Xvfb, root) | 17 provera | pogrešna/tačna/prazna lozinka, Esc/Backspace, jedna instanca, ostaje na vrhu, Win+D ne radi dok je zaključano, bez tastature izlaz 1 bez prozora, poruka PAM-a, Win+L |
| `tests/notify_smoke.sh` (Xvfb + D-Bus) | 31 provera | WM ga pokreće, druga instanca izlazi, metode, dole desno 8 px iznad panela (dock sa strutom), slaganje, `replaces_id`, Close (razlog 3), isticanje (1), × (2), akcije, pauza mišem, red, trajanje iz postavki, kritična, DND, položaj |
| `tests/xi2_smoke.sh` (Xvfb + PyGObject/GTK3) | 4 provere | GTK3 program sa XInput2 (kao Firefox): klik, točkić i prevlačenje u aktivnom prozoru ne daju Leave/Enter; selekcija se crta dok se prevlači; skrol |
| `tests/wallpaper_smoke.sh` (Xorg dummy, 2 monitora; ili Xvfb) | 28 provera | `folders_off` (isključen folder se ne koristi), `--wallpaper set` (izabrana slika odmah, slajd-šou nastavlja od nje, slika van kategorije i nepostojeća se odbijaju), jedna slika (`_XROOTPMAP_ID` = `ESETROOT_PMAP_ID`, boja), `max` sa bojom ispod, stari pixmap oslobođen, folder + kategorija redom, `--wallpaper next/current/list`, reload ne menja sliku, različita slika po monitoru i `next`, iskopčan monitor (ista slika ostaje), slajd-šou nasumično i gašenje starog, pokvarena slika, prazan folder, bez pozadine WM ne dira root |
| `tests/screen_smoke.sh` (Xvfb + D-Bus, „minut“ = 1 s) | 20 provera | X tajmer gašenja i isključivanje, čuvar ekrana (pokreće se, gasi na pokret, ponovo), zaključavanje jednom po periodu, prozor preko celog ekrana sprečava (i resetuje brojač) a isključeno ne, D-Bus `Inhibit`/`UnInhibit` (obe putanje, program koji padne), „Probaj“, Win+L + gašenje ekrana, `--screen status` |
| `tests/audit_smoke.sh` (Xvfb) | 42 provere | preporuke iz audita: krađa fokusa (`_NET_WM_USER_TIME`, dijalozi), vreme u `WM_TAKE_FOCUS`, `ReparentNotify`, dijalog dijaloga i sticky ABOVE, 32-bitni okvir providnog prozora; položaj koji traži program (naslov ne ide iznad ekrana ni ispod panela, prozor ne ide van ekrana); prozor „bio maksimizovan“ i prevelik prozor iznad panela, odgovor na odbijen zahtev, `_NET_REQUEST_FRAME_EXTENTS`, klik fokusira neaktivan prozor; početni položaj koji traži program (USPosition NorthWest/Static, PPosition, (0, 0), van ekrana, bez zastavica) i restart WM-a (prozori ostaju na mestu) |
| `tests/polkit_smoke.sh` (Xvfb + **pravi polkitd i pkexec**, root) | 20 provera | kao root odbija, prijava, drugi agent odbijen, pkexec → prozor, pogrešna lozinka (pkexec čeka), tačna (komanda radi kao root), Esc (kod 126, ništa se ne izvrši), polkitd otkaže kad program nestane, dva zahteva redom, lozinka nije u izlazu |
| `tests/hostile_smoke.sh` (Xvfb, debug build) | 11 provera | ogromni prozori, naslov sa NUL bajtom, smeće u `WM_NORMAL_HINTS`/svojstvima/porukama, trka map↔destroy, divlje koordinate, ludi strut, transient ciklus; WM ne sme pasti ni ostaviti okvire |
| `tests/shot_smoke.sh` (Xvfb) | 5 provera | PNG ceo ekran 800x600, folder iz postavki, aktivni prozor, oblast mišem 100x100, video start/stop |
| `tests/tray_smoke.py` (Xvfb) | 20 provera | zatvori u tray: nije ubijen, fokus ide dalje, nema ga u panelu, povratak, drugo X, i sa pingom i bez |
| `tests/startup_flicker_smoke.sh` (Xvfb) | 5 provera | ~100 kadrova u sekundi oko ikonica i widgeta pri prijavi i dve promene pozadine (2560×1440): nijedan na tamnoj boji prozora |
| `tests/memory_smoke.sh` (Xvfb + D-Bus) | 4 provere | 10 krugova (30 prozora sa ikonom, Alt+Tab, runner, sledeća pozadina, SIGHUP, obaveštenje): RSS WM-a raste < 4 MB, isti broj fajlova i X resursa (bez ispravki: +40 MB i +10 kursora po krugu) |
| `tests/desktop_socket_smoke.sh` (Xvfb) | 5 provera | socket radne površine u `$XDG_RUNTIME_DIR`, ništa novo u /tmp, `--rename`/`--properties` stižu, 100 KB smeća ne obara proces |
| `tests/packaging_check.sh` | ~40 provera | tri PKGBUILD-a: iste zavisnosti i koraci, `pkgver` = Cargo.toml, `.SRCINFO` osvežen, svi instalirani fajlovi postoje, svaka biblioteka iz `readelf` (NEEDED) dolazi iz paketa u `depends`, dlopen biblioteke (pam, libxcursor, libxi, libxkbcommon-x11, qt6-svg) |
| `tests/cursor_theme_smoke.sh` (Xvfb + PySide6/PyQt6, Qt ≥ 6.5) | 5 provera | lažni panel (Qt Quick, iz autostarta): kursor „ruka“, strelica i bez kursora; promena teme (crvena test-tema) stiže odmah, posle restarta WM-a i posle `kill -9`; isti XSETTINGS prozor posle oba restarta |
| `tests/cli_smoke.sh` | 28 provera | `--version` (jedan izvor), `--help`, `--check-config` (greške, upozorenja, ništa se ne piše), `--launch` (mimeapps.list, `[apps]`, xdg-terminals.list, rezervni programi) |

Testovi su proveravani mutacijom (namerno pokvarim kod i gledam da test padne).

---

## 3. Šta ne radi i poznata ograničenja

**Ispravka ranijeg odgovora:** rekao sam da tiling „nisam testirao koliko floating". Tačnije: **tiling ne postoji.** Opcije `[layout] default_layout / gap / master_ratio` u `config.toml` postoje, ali ih nijedan deo WM-a ne čita.

### Mrtve opcije
Uklonjene: `[layout]`, `border_gap`, `warp_cursor` (nisu imale efekta). Tiling i dalje ne postoji.

### Nedostaje (zreli WM-ovi to imaju)
- Pravila po aplikaciji (v. 1.4b) važe samo za prozore koji se tek otvaraju; nema pravila za položaj/monitor ni za već otvorene prozore.
- Nema dugmeta u titlebaru za „na svim prostorima“ (postoji prečica `Super+S` i pravilo `sticky`); ping se šalje samo pri zatvaranju.
- Nema kompozitora (providnost i senke dolaze iz `picom`; providni ARGB prozori od 0.4.0 rade uz njega).

### Ograničenja ponašanja
- Prečice se ponovo hvataju pri reloadu (i pri promeni rasporeda tastature). Promena u `config.toml` takođe važi posle reloada.
- Tema kursora važi odmah za WM, a za programe koji već rade tek posle njihovog restarta.
- Ikonice na desktopu: samo primarni monitor; izbor Ctrl+klikom, F2 preimenovanje, Svojstva i smeće rade; nema označavanja pravougaonikom, Shift+klika, prevlačenja fajlova (kopiranje/premeštanje) ni prikaza korpe.
- Ikone su onoliko dobre koliko je dobra izabrana tema ikona (uzima se GTK postavka, a može i `WAVEWM_ICON_THEME`).

### Šta nikada nije proveren
- Pravi hardver: stvarna tastatura, miš, dva fizička monitora, `suspend/resume`.
- Stvarne aplikacije: Firefox, Steam i igre, Electron (VS Code, Discord), Java/Swing, Wine.
- libinput postavke miša i tema kursora na tvom uređaju.
- Dugotrajna upotreba (stabilnost posle sati rada). Memorija je proverena stres-testom pod Xvfb-om (30 krugova: 30 prozora, Alt+Tab, runner, pozadina, reload, obaveštenja): RSS i X resursi svih programa ostaju isti.
- Pravi `makepkg -si` na Arch-u: koraci `prepare/build/check/package` sva tri PKGBUILD-a su izvršeni van makepkg-a (Ubuntu, isti alati), a zavisnosti su izvedene iz `readelf` i spiska programa koje WaveWM poziva; `namcap` i pravi pacman još nisu pokrenuti.
- Prikaz stanja „pažnja" u WavePanelu.
- `wavewm-lock` sa pravim Arch PAM-om (`login` → `system-auth`, faillock) i tvojom lozinkom; proveren je pam_unix sa lozinkom root-a u Debian sandbox-u i test servisi (pam_permit/pam_deny/pam_echo).
- Vreme sa pravom mrežom: u sandboksu je Open-Meteo blokiran, pa su provereni parsiranje odgovora (primer iz dokumentacije), keš, widget i runner sa podmetnutim kešom. WavePanelova podešavanja se čitaju po izvornom kodu wavepanel-qt 0.14.0 (v. 1.8d).
- `wavewm-polkit` na Archu sa logind sesijom i `system-auth` PAM-om; proveren je sa pravim polkitd 124 i pkexec-om pod Ubuntu sandbox-om (prijava za proces umesto sesije, jer tamo nema logind-a).
- `wavewm-notify` sa pravim programima (Firefox, Thunderbird, Discord) i picom-om (zaobljeni uglovi, providnost); proveren je kroz `notify-send`-kompatibilan `--send` i `gdbus`.

---

## 4. Šta dalje raditi

Redosled je po koristi, ne po težini.

### P0 — pre svega ostalog
1. **Dani stvarne upotrebe.** Prvo u Xephyr-u, onda kao glavna sesija. Svaka greška koju ovo otkrije vredi više od nove funkcije. Uz to prolazi priručnik iz [odeljka 5](#5-priručnik-za-ručno-testiranje).
2. ~~Mrtve opcije~~ — urađeno: `[layout]`, `border_gap` i `warp_cursor` su uklonjeni; stari `config.toml` koji ih sadrži i dalje se učitava.
3. ~~Obrada signala~~ — urađeno (`SIGHUP` = reload, `SIGTERM`/`SIGINT` = čist izlaz).

### P1 — ono što prvo nedostaje u svakodnevnom radu
4. ~~Snap uz ivice~~ — urađeno (`Super+strelice`, vučenje do ivice, ćoškovi).
5. ~~Dvoklik na titlebar i Alt+klik~~ — urađeno.
6. ~~Root meni~~ — urađeno (`wavewm-menu`, vidi 1.4a), sa podmenijima i generatorom kategorija kao Openbox. Moguće proširenje: „novi folder“, promena pozadine.
7. ~~Ponovno hvatanje prečica pri reloadu i stranica „Prečice“ u postavkama~~ — urađeno.
8. ~~Više prečica~~ — urađeno za radne prostore i snap; točkić miša nad pozadinom nije.
9a. ~~Izgled fontova~~ — urađeno: stranica „Font“ (antialiasing, hinting, subpikseli, LCD filter, DPI) upisuje `~/.config/fontconfig/conf.d/60-wavewm.conf`, `Xft.*` u `RESOURCE_MANAGER` (direktno preko X-a, bez xrdb) i GTK 3/4 `settings.ini`. Uz to WM sam objavljuje **XSETTINGS** (`crates/wm-core/src/xsettings.rs`; `Xft/*`, `Gtk/FontName`, kursor, `Net/IconThemeName`), pa GTK programi prate promenu uživo. Isključuje se u „Qt i GTK“ ili ako selekciju `_XSETTINGS_S0` već drži `xsettingsd`.
9c. ~~Inter i Bibata~~ — dodati kao opcione zavisnosti (`inter-font`, `bibata-cursor-theme`); biraju se u stranicama „Font“ i „Kursor“ (nisu forsirani).
9b. ~~Tema ikona~~ — urađeno (stranica „Ikonice“, upisuje se u GTK `gtk-icon-theme-name` i koristi je `wavewm-desktop`). Qt: stranica „Qt i GTK“ bira `QT_QPA_PLATFORMTHEME` (`qt6ct`, `kvantum` = qt6ct + `QT_STYLE_OVERRIDE=kvantum`, `gtk3`) koji WM prosleđuje programima koje pokreće, i upisuje font, ikone i stil u `~/.config/qt6ct/qt6ct.conf`. Boje i stil Qt programa i dalje se biraju u `qt6ct`/Kvantum Manageru.
9. ~~Postavke~~ — urađeno: stranica „Prozori“ (fokus, snap, meni, visina titlebara i debljina ivice **uživo**: klijenti se pomeraju u frameu, `_NET_FRAME_EXTENTS` se osvežava) i „Radni prostori“ (broj 1–10 i imena uživo; prozori sa ukinutih prostora prelaze na zadnji). Sve ide u `appearance.toml` (`[workspaces]`, `[windows]`, `[toolkit]`) i nadjačava `config.toml`/temu. **P1 je time završen.**

### P2 — kvalitet i održavanje
10. ~~Razdvojiti `wm.rs`~~ — urađeno (11 modula u `crates/wm-core/src/wm/`, najveći `pointer.rs` ~550 linija). Sledeći korak ako zatreba: podeliti `pointer.rs` na `drag`/`resize` i izdvojiti logiku od X poziva (priprema za Wayland).
11. ~~EWMH dopune~~ — urađeno: `_NET_CLIENT_LIST_STACKING` se čita iz stvarnog redosleda na serveru (`QueryTree`) pri svakom podizanju; `_NET_DESKTOP_GEOMETRY`/`VIEWPORT`; `STICKY` (prozor je na svim radnim prostorima i prati te, `_NET_WM_DESKTOP = 0xFFFFFFFF`); `SKIP_TASKBAR`/`SKIP_PAGER` (čuvaju se i mogu se menjati porukom; Alt+Tab preskače `SKIP_TASKBAR`); `_NET_WM_PING`: zatvaranje šalje `WM_DELETE_WINDOW` i ping, a ako program ne odgovori u 5 s, naslov dobija „(ne odgovara)“ i **sledeće zatvaranje (dugme ✕ ili `Super+Q`) ga ubija**. Prečica za sticky je urađena (`Super+S`, akcija `sticky`, bira se i u stranici „Prečice“). Nije urađeno: dugme za sticky u titlebaru i periodični ping bez zatvaranja.
11a. ~~Dupli titlebar~~ — urađeno: WM čita `_MOTIF_WM_HINTS` (Qt `FramelessWindowHint`, Electron `frame: false`, Discord, AudioWave Next…) pri mapiranju i uživo; prozor koji ne traži naslov dobija frame **bez našeg titlebara** (ostaje tanka ivica od 4 px za fokus i promenu veličine; Alt+prevlačenje i `_NET_WM_MOVERESIZE` rade). Visina titlebara je po prozoru (`tb_h`). Nije rešeno: `_GTK_FRAME_EXTENTS` (GTK CSD senke) i programi koji bez ikakvog hinta crtaju naslov u sadržaju — za njih sada služi pravilo po aplikaciji `titlebar = false` (12, v. 1.4b). Provereno pod Xvfb-om, a potvrđeno i na pravoj mašini za Steam (`_MOTIF_WM_HINTS = 0x2, 0x0, 0x0, 0x0, 0x0`); AudioWave Next i Discord imaju isti hint.
12a. **Senke i zaobljeni uglovi prozora** (4–8 px), uz blagu prozirnost/blur panela i switchera (compositor `picom` ili sopstveno crtanje); doslednji razmaci (8/12/16 px) u titlebaru, panelu i dijalozima.
12b. **Bez trzanja pri promeni veličine** (`_NET_WM_SYNC_REQUEST`), vsync/`TearFree` protiv tearinga, pametan početni položaj novih prozora (centriran, nikad preko panela ni van ekrana).
12. ~~Pravila po aplikaciji~~ — urađeno: `[[rules]]` u `appearance.toml` (klasa/instanca i/ili deo naslova → radni prostor, veličina, iznad, sticky, maksimizovan, skriven u panelu, titlebar da/ne) + stranica „Pravila“ u postavkama (v. 1.4b). Primenjuju se pri otvaranju prozora; prvo pravilo koje odgovara važi. `minitoml` čita nizove tabela `[[x]]`, pa ručno napisana pravila ne nestaju kad postavke ponovo snime fajl. Nije urađeno: „uzmi klasu od otvorenog prozora“ dugme (za sada `xprop WM_CLASS`), primena na već otvorene prozore, pravila za monitor/položaj.
13. ~~CI~~ — urađeno: `.github/workflows/ci.yml` (Arch kontejner): clippy bez upozorenja, `cargo test`, Qt testovi (offscreen), Xvfb smoke testovi. Ostaje `namcap` nad PKGBUILD-om.
14. ~~Verzije i alati~~ — urađeno: verzija je na **jednom mestu** (`[workspace.package] version` u korenskom `Cargo.toml`; sve četiri crate-a, CMake za `wavewm-settings`/`wavewm-desktop` (`cmake/wavewm_version.cmake`) i `pkgver()` u PKGBUILD-u čitaju odatle). `wavewm --version` / `-V`, `--help`, i **`wavewm --check-config`**: proverava `config.toml` i `appearance.toml` (nevažeći TOML sa linijom i kolonom, nepoznati odeljci koje bi serde tiho preskočio, nepostojeća slika pozadine, nepoznata akcija prečice, program iz prečice/autostarta/menija kojeg nema u `PATH`-u, tema koje nema), ne piše ništa i ne treba X server; izlazni kod 0 ili 1. Ista opcija `--version` postoji i u `wavewm-settings`, `wavewm-desktop` i `wavewm-menu`. Povećanje verzije: samo jedna izmena u korenskom `Cargo.toml`.
15. ~~Prevod~~ — urađeno: engleski je izvorni i podrazumevani jezik, srpski (ekavica) latinicom i ćirilicom, plus nemački, španski, francuski, poljski, brazilski portugalski, ruski i ukrajinski (v. 1.11). Sledeći jezici: novi `.po` fajl + red u `po/LINGUAS`. Predlog za dalje: hrvatski i bosanski (polazna osnova srpski, uz pregled izvornog govornika), Weblate za prevodioce.

13a. ~~Preporuke iz audita~~ — urađeno (`docs/AUDIT.md`, R1–R10; R6 je svojstvo X11 i ostaje): providni ARGB prozori, vreme u `WM_TAKE_FOCUS`, zaštita od krađe fokusa, `ReparentNotify`, dijalozi dijaloga, `|` u imenu prostora, log tokom rada, clippy + CI, „Primeni“ čuva komentare.

### P3 — kad sve gore radi
15a. ~~Teme obaveštenja~~ — urađeno (`wavewm-notify`, v. 1.8c). ~~OSD~~ — urađeno (v. 1.8e).
15b. **Kratke animacije** (100–200 ms): otvaranje/zatvaranje prozora, promena radnog prostora; uključivanje/isključivanje u postavkama.
15d. ~~Polkit agent~~ — urađeno (`wavewm-polkit`, v. 1.8g).
15c. ~~Zaključavanje~~ — urađeno (`wavewm-lock`, v. 1.8b). Ostaje **ekran za prijavu** (greeter za LightDM/SDDM) u istoj temi; brz start sesije (cilj: nekoliko sekundi).
16. **Ikonice:** ~~meni, Ctrl+klik izbor, F2, Svojstva~~ urađeno; fale označavanje pravougaonikom, Shift+klik, prevlačenje fajlova, novi folder/fajl iz menija, korpa, montirani diskovi, ikonice po monitoru.
17. **Tiling** kao opcija (master-stack): ako ga stvarno želiš; inače ukloniti reči „layout" iz dokumentacije.
18. ~~Zaključavanje uz `xss-lock`~~ — urađeno (v. 1.8b). Ostaje **čuvanje rasporeda prozora** između sesija.
19. ~~**AUR paket**~~ — urađeno: `packaging/aur/wavewm` (tarball taga) i `wavewm-git`; uputstvo za objavu u `packaging/aur/README.md`. Ostaje: objaviti na AUR posle prvog taga (`updpkgsums`, `.SRCINFO`).

---

### Zašto Ubuntu fontovi izgledaju bolje (beleške za stavku 9a)

Nema jednog trika; zbir je nekoliko stvari koje gola Arch sesija sa samim WM-om nema:

1. **Podrazumevani fontovi.** Ubuntu šalje Ubuntu font (i Noto/DejaVu fallback), Lubuntu Noto Sans. Sistem sa jednim lošim fontom izgleda loše bez obzira na podešavanja. Dobar izbor: Inter, Noto Sans, Cantarell, Source Sans.
2. **Hinting `slight` + antialiasing.** Slabo hintovanje čuva oblik slova (punoću) i poravnava samo vertikalno, pa tekst izgleda prirodno, ne „testerasto“ ni tanko. Pun hinting daje oštro ali grubo.
3. **Subpiksel renderovanje (`rgb`) + LCD filter.** Koristi R/G/B podpiksele LCD panela, pa je tekst oštriji. Pogrešan poredak daje boje oko slova; na OLED-u i nekim panelima bolje je sivo (grayscale).
4. **Ispravan DPI i skala.** Pogrešan DPI znači da fontovi „skaču“ između programa. Ubuntu postavlja DPI jednom (`Xft.dpi`) i svi ga poštuju.
5. **Isti podaci za sve toolkite.** Ubuntu to radi preko `gnome-settings-daemon` (XSETTINGS) i fontconfig-a; GTK i Qt čitaju iste vrednosti. Gole X sesije nemaju taj daemon, pa svaki program koristi svoje podrazumevane vrednosti, i dobiješ mešavinu stilova.
6. **FreeType.** Noviji FreeType (v40 interpreter) je već dobar; ne treba ga menjati.

Na Archu odmah isprobaj (bez promena u WM-u):
```
sudo ln -s /usr/share/fontconfig/conf.avail/10-hinting-slight.conf /etc/fonts/conf.d/
sudo ln -s /usr/share/fontconfig/conf.avail/10-sub-pixel-rgb.conf /etc/fonts/conf.d/
sudo ln -s /usr/share/fontconfig/conf.avail/11-lcdfilter-default.conf /etc/fonts/conf.d/
echo 'Xft.dpi: 96\nXft.antialias: 1\nXft.hinting: 1\nXft.hintstyle: hintslight\nXft.rgba: rgb' | xrdb -merge
```
Zatim restartuj programe i uporedi. Ako se to dopadne, stavka 9a ovo pretvara u opcije u postavkama. Ako praviš sopstvenu distribuciju, isto idu kao **podrazumevana konfiguracija u paketu** (`wavewm-fonts` ili sam `wavewm`), uz izbor fonta i `xsettingsd`.

## 5. Priručnik za ručno testiranje

Pišem ga iz tvoje perspektive kao korisnika. Očekivani ishodi su ono što kod treba da radi; ako vidiš drugačije, to je ili greška ili propust u mom razumevanju — oba vredi prijaviti.

### 5.0 Priprema (obavezno prvo)

**Bezbedno testiranje bez odjave (Xephyr):**

```sh
Xephyr :2 -screen 1280x800 -ac &
env -u WAYLAND_DISPLAY DISPLAY=:2 QT_QPA_PLATFORM=xcb RUST_LOG=debug wavewm 2>&1 | tee /tmp/wavewm.log
```

Ako se zaglavi, zatvori Xephyr prozor — sesija ti ostaje netaknuta. Tek kad 5.1–5.7 prođu u Xephyr-u, probaj pravu sesiju.

**Rezervne kopije:** `cp -r ~/.config/wavewm ~/.config/wavewm.bak`. Imaj drugi desktop/TTY spreman (Ctrl+Alt+F3) za slučaj da sesija ne može da se pokrene.

**Kako beležiš:** za svaku stavku označi `[x]` ako je prošla; ako nije, zapiši korak, šta si očekivao i šta se desilo (v. [prijava greške](#kako-prijaviti-grešku)).

### 5.1 Instalacija i prvo pokretanje (10 min)

- [ ] `rustup default stable` (ako koristiš rustup), pa `makepkg -si` iz korena projekta → završava bez greške.
- [ ] `pacman -Qi wavewm` pokazuje paket; `which wavewm wavewm-settings wavewm-desktop wavewm-session` — sva četiri postoje.
- [ ] U login manageru postoji sesija **WaveWM**.
- [ ] Prijava: pojavljuje se pozadina, panel (WavePanel) i radi autostart (dunst, nm-applet…).
- [ ] `~/.config/wavewm/config.toml` je napravljen; `~/.local/state/wavewm/wavewm.log` postoji i nema `ERROR` redova.
- [ ] Odjava prečicom `Super+Shift+Q` → vraća te na login ekran.

### 5.2 Prozori — osnove (15 min)

Otvori terminal (`Super+Enter`) i još 2–3 programa.

- [ ] Titlebar ima gradijent, naslov, tri dugmeta; uglovi su zaobljeni (nema „kockastih" uglova ni crnih ivica).
- [ ] Prevuci prozor za titlebar — pomera se glatko, ne može ispod panela.
- [ ] Prevuci svaku od 8 ivica/uglova — kursor se menja, prozor menja veličinu u pravom smeru.
- [ ] Terminal menja veličinu u koracima znakova (ne sitnim pikselima).
- [ ] Dugme **maksimizuj** — popunjava radnu površinu, ne ide ispod panela; ponovo klik vraća staru veličinu.
- [ ] Dugme **minimizuj** (ili `Super+H`) — prozor nestaje; vraćaš ga iz panela/Alt+Tab.
- [ ] Dugme **zatvori** i `Super+Q` zatvaraju prozor; program koji pita „sačuvati?" ima priliku da pita.
- [ ] `Super+F` — fullscreen preko celog ekrana (i preko panela); ponovo `Super+F` vraća.
- [ ] Veoma uzak prozor (prevuci ivicu skroz): dugmad koja ne staje nestaje, nema crtanja van okvira.
- [ ] Prozor se otvara na razumnom mestu; 5 novih prozora ne leži tačno jedan preko drugog.

### 5.3 Fokus (5 min)

- [ ] Podrazumevano: prelazak mišem ne menja fokus, klik da. Postavke → Prozori → „Fokus prati miš“ uključi: prelazak mišem fokusira prozor.
- [ ] Klik u prozor ga podiže i fokusira; kucanje ide u pravi prozor.
- [ ] Stari `config.toml` sa `focus_follows_mouse = true` (WM ga je napisao pri prvom pokretanju) i dalje važi dok ga ne promeniš u Postavkama.
- [ ] Neaktivan prozor ima vidljivo drugačiji titlebar od aktivnog.
- [ ] Kucaj u terminalu, a iz drugog terminala pokreni `sleep 3; firefox` (ili neki GTK program) i nastavi da kucaš: kad se program pojavi, fokus ostaje u terminalu ako je program prijavio starije vreme, a u panelu se ističe.
- [ ] Java program (IntelliJ, `jdk` demo): klik u prozor ga fokusira i kucanje radi.
- [ ] Uz `picom`: terminal sa providnom pozadinom (npr. `alacritty` sa `opacity = 0.8`) — kroz njega se vidi pozadina, a titlebar ostaje pun.

### 5.4 Radni prostori (10 min)

- [ ] `Super+1…4` prebacuje prostor; prozori drugog prostora nestaju, vraćaju se kad se vratiš.
- [ ] `Super+Shift+2` šalje fokusirani prozor na prostor 2.
- [ ] Panel prikazuje trenutni prostor i prozore po prostorima ispravno.
- [ ] Prozor ostaje na svom prostoru posle više prebacivanja; fokus se vraća na pravi prozor.
- [ ] Promeni `count` i `names` u `config.toml`, restart: panel prikazuje nove.

### 5.5 Alt+Tab i runner (10 min)

- [ ] `Alt+Tab` pokazuje kartice sa sličicama prozora i ikonama; držiš Alt, Tab ide dalje; otpuštanje Alta bira.
- [ ] `Alt+Shift+Tab` ide unazad; strelice rade; mišem se klikne kartica.
- [ ] Minimizovan prozor ima prigušenu sličicu (zadnja slika pre minimizacije).
- [ ] ``Alt+` `` sa dva prozora istog programa prebacuje između njih.
- [ ] `Q` u switcheru zatvara izabrani prozor, switcher ostaje.
- [ ] Sa 10+ prozora kartice se smanje i sve stanu na ekran.
- [ ] `Alt+F2`: kucaj „fire“ → Firefox sa ikonom; „firfox“ ga i dalje nalazi; „cudo“ nalazi „Čudo“.
- [ ] `Alt+F2` → `= 15*1,2` pokazuje 18; Enter kopira (uz xclip).
- [ ] `Alt+F2` → `> htop` otvara htop u terminalu; `~/Do` lista foldere, Tab dopunjava.
- [ ] `Alt+F2` → deo naslova otvorenog prozora → Enter prebacuje na njega.
- [ ] `Alt+F2` → „Firefox“ → strelica desno → „Novi privatni prozor“.
- [ ] Prazan `Alt+F2` pokazuje nedavno pokretane programe.
- [ ] Runner se ne „zaglavi“ posle zatvaranja (posle `Esc` tastatura radi normalno u prozoru).

### 5.6 Dijalozi i posebni prozori (10 min)

- [ ] Firefox → `Ctrl+O` (otvori fajl): dijalog je centriran nad Firefox-om i **iznad** njega; ne može da pobegne iza.
- [ ] Klik na roditeljski prozor podiže i dijalog zajedno sa njim.
- [ ] Meniji i tooltip-ovi iz programa nemaju okvir i ne kradu fokus.
- [ ] Notifikacija (`notify-send test`) pojavljuje se bez okvira i iznad prozora.
- [ ] Program koji traži pažnju (npr. terminal sa zvonom `printf '\a'` dok je neaktivan, ako terminal podržava urgency): titlebar dobija akcentnu liniju; klik/fokus je gasi. *(Opciono; zavisi od programa.)*
- [ ] Always-on-top (npr. `xdotool`/program koji to traži, ili KDE/GTK „uvek na vrhu"): ostaje iznad čak i posle klika na drugi prozor.

### 5.7 Prave aplikacije (30 min)

Za svaku: pokreni, pomeri, promeni veličinu, maksimizuj, fullscreen, zatvori.

- [ ] **Firefox** — F11 fullscreen, video preko celog ekrana (YouTube `f`), dijalozi za preuzimanje.
- [ ] **Terminal** (alacritty) — menja veličinu u znakovima, fokus, kopiranje/lepljenje.
- [ ] **Thunar** (GTK) — dijalozi, drag&drop između prozora.
- [ ] **VS Code / Discord** (Electron) — maksimizacija, popup-ovi, fokus nakon alt-tab.
- [ ] **Qt aplikacija** (npr. `pavucontrol-qt` ili tvoja PyQt6 aplikacija) — dijalozi i meniji.
- [ ] **Igra ili Steam** — fullscreen, `Alt+Tab` iz igre i povratak, rezolucija se vraća.
- [ ] **Java/Wine** (ako koristiš) — prozori se ne otvaraju bez okvira, nemaju pogrešan fokus.
- [ ] Prozor koji sam traži veličinu/položaj (npr. dijalog „O programu") ostaje u razumnim granicama.

### 5.8 Panel (WavePanel) (10 min)

- [ ] Panel se pokreće posle WM-a i prikazuje listu prozora (taskbar).
- [ ] Klik na stavku aktivira prozor; klik na aktivni minimizuje (ako je tako zamišljeno).
- [ ] Minimizovan prozor je označen i vraća se klikom.
- [ ] Maksimizovan prozor ne ide ispod panela (strut radi) — na svim ivicama na kojima panel može da stoji.
- [ ] Promena visine ili ivice panela odmah menja radnu površinu.
- [ ] Prozor koji traži pažnju je označen u panelu *(ako je to ugrađeno u WavePanel)*.

### 5.9 Više monitora (15 min; preskoči ako imaš jedan)

- [ ] Prozor koji otvoriš dok je miš na drugom monitoru — otvara se na tom monitoru.
- [ ] Maksimizuj na svakom — popunjava samo taj monitor.
- [ ] Fullscreen pokriva tačno taj monitor.
- [ ] `Alt+F2` i `Alt+Tab` pojavljuju se na monitoru sa mišem.
- [ ] Izvuci kabl drugog monitora dok su prozori na njemu: prozori se prebacuju na preostali monitor, ništa ne ostaje nevidljivo.
- [ ] Vrati kabl: monitor se prepoznaje bez restarta WM-a.
- [ ] Promeni raspored (`xrandr --output … --left-of …`): radna površina i panel se prilagode.
- [ ] Ikonice na desktopu su samo na primarnom monitoru; pozadina je na oba.

### 5.10 Postavke — svaka stranica (30 min)

Pokreni `wavewm-settings`. Posle svake izmene: **Primeni**.

**Teme**
- [ ] 44 kartice se prikazuju; pretraga filtrira.
- [ ] Klik na temu pa „Primeni" odmah menja titlebare **svih otvorenih prozora**, ne samo novih.
- [ ] Prozor postavki menja boje po izabranoj temi; „Vrati" poništava nesnimljenu izmenu.
- [ ] Posle odjave/prijave tema je ostala.

**Pozadina**
- [ ] `pacman -R feh` (ili ga samo izbaci iz autostarta): pozadina i dalje radi.
- [ ] „Jedna slika“ → Odaberi sliku → pregled; „Primeni" menja pozadinu za par desetina ms do 1 s (velika fotografija).
- [ ] Svih 5 načina (fill, scale, max, center, tile) izgleda ispravno; „Uklopi“ sa bojom ispod pokazuje trake te boje.
- [ ] „Iz foldera“ → Dodaj folder… sa podfolderima: kategorije se pojave sa brojem slika, sličice se vide.
- [ ] Kategorija + „Redom“ + „Sledeća slika“: slike idu redom; „Nasumično“: ne ponavlja trenutnu.
- [ ] „Menjaj sliku: svakih 5 minuta“: posle 5 min nova slika; ikonice na radnoj površini prate pozadinu.
- [ ] Dva monitora + „Različita slika na svakom monitoru“: svaki monitor svoju; svaka slika uklopljena u svoj monitor.
- [ ] Prečica: Prečice → akcija „Sledeća pozadina“ (npr. Win+Shift+W).
- [ ] **Posle odjave/prijave ista pozadina je tu** (ne bira novu nasumično). Isto posle restarta samo WM-a.
- [ ] Prozirni terminal uz picom vidi pozadinu.
- [ ] „Ukloni“ / bez foldera → WM više ne dira pozadinu.

**Font**
- [ ] Promena porodice i veličine menja naslove prozora uživo; „(iz teme)" vraća temin font.

**Miš**
- [ ] Uključi „Primeni", promeni brzinu → pokazivač je brži/sporiji.
- [ ] Prirodni scroll obrne smer; levoruki zameni tastere; tap-to-click radi na touchpadu.
- [ ] `xinput list-props <id> | grep libinput` potvrđuje vrednosti.
- [ ] Isključi „Primeni" + restart: važe sistemske postavke (WM ih ne dira).

**Kursor**
- [ ] Izaberi temu i veličinu → pozadinska strelica i kursori ivica se menjaju odmah; programi koje ponovo pokreneš ih preuzimaju.

**Uživo promene (tests/live_settings_smoke.sh radi to automatski pod Xvfb-om)**
- [ ] „Radni prostori“: smanji broj sa 4 na 2, Primeni: prozori sa 3. i 4. prelaze na 2.; panel pokazuje nova imena.
- [ ] „Prozori“: visina naslovne trake 44 px i ivica 3 px: svi prozori se odmah prilagode, maksimizovani i dalje pokrivaju radnu površinu.
- [ ] „Qt i GTK“: promeni font/ikone; otvoren GTK program ih prati odmah (XSETTINGS); Qt program posle ponovnog pokretanja (uz `qt6ct`).

**Programi sa tray ikonom (Steam, qBittorrent, DroidDeck)**
- [ ] X na prozoru: program ostaje u tray-u, nestaje iz panela i Alt+Tab-a, tipkovnica radi u sledećem prozoru bez klika.
- [ ] Klik na tray ikonu vraća prozor i fokus; ponovo X opet ga samo sakrije (ne ubije). Ostavi ga sakrivenog duže od 10 s pre povratka.

**Prozori: snap, dvoklik, Alt, meni**
- [ ] `Super+←` / `Super+→` lepe prozor uz polovinu ekrana; `Super+↑` maksimizuje; `Super+↓` vraća (a na običnom prozoru minimizuje).
- [ ] Dvoklik na naslov maksimizuje, drugi dvoklik vraća. Vučenje maksimizovanog prozora ga vraća na staru veličinu ispod pokazivača.
- [ ] Povuci prozor do leve/desne ivice monitora: lepi se; do vrha: maksimizuje. Isključi u „Prozori“ i proveri da više ne radi.
- [ ] `Alt` + levi klik bilo gde u prozoru pomera; `Alt` + desni menja veličinu. Klik u aplikaciji bez Alt-a radi normalno.
- [ ] `Ctrl+Alt+→` / `←` kruže kroz radne prostore (posle poslednjeg ide prvi).
- [ ] Desni klik na praznu pozadinu otvara meni; klik bilo gde van njega ga zatvara; „Postavke“ otvara postavke; „Odjava“ čisto gasi WM.
- [ ] `kill -HUP $(pidof wavewm)` radi reload bez gašenja; `kill -TERM` gasi čisto (prozori ostaju).
- [ ] Dva monitora: snap i maksimizacija važe za monitor na kome je prozor.

**Font i ikone**
- [ ] „Font“ → uključi iscrtavanje (slab hinting + RGB), „Primeni“, ponovo pokreni Firefox/terminal: tekst je oštriji i puniji. `fc-match -v sans | grep -E "hintstyle|rgba"` pokazuje vrednosti.
- [ ] `cat ~/.config/gtk-3.0/settings.ini` ima `gtk-font-name`, `gtk-cursor-theme-name`, `gtk-icon-theme-name`; ostali tvoji ključevi su ostali.
- [ ] Isključi iscrtavanje + „Primeni“: fajl `~/.config/fontconfig/conf.d/60-wavewm.conf` nestaje.
- [ ] „Ikonice“ → tema Papirus: ikone na desktopu i u GTK programima se menjaju posle restarta.

**Prečice**
- [ ] `Super+S` na fokusiranom prozoru: prozor ostaje vidljiv kad promeniš radni prostor; ponovo `Super+S` ga vraća na jedan prostor. U stranici „Prečice“ akcija „Na svim radnim prostorima“ je na listi.
- [ ] Klikni polje, pritisni `Win+B`, akcija „Pokreni program“, komanda `firefox`, „Dodaj“, „Primeni“ → `Win+B` otvara pretraživač (bez restarta WM-a).
- [ ] `Win+F` → `thunar`: red prikazuje „zamenjuje: Preko celog ekrana“; posle „Primeni“ `Win+F` otvara menadžer fajlova.
- [ ] „Isključi“ na podrazumevanoj, „Primeni“ → prečica više ne radi; „Vrati“ + „Primeni“ → radi opet.
- [ ] Pokušaj samo slovo bez Win/Alt/Ctrl → stranica odbija sa objašnjenjem.
- [ ] Zatvori i ponovo otvori postavke → tvoje prečice su na mestu (`[shortcuts]` u `~/.config/wavewm/appearance.toml`).

**Tastatura**
- [ ] Uključi „Primeni", dodaj `rs` sa varijantom `latin`, izaberi prečicu (npr. Alt+Shift).
- [ ] Prečica menja raspored u svakom programu; ćirilica/latinica se prepoznaju.
- [ ] `setxkbmap -query` pokazuje očekivane vrednosti.
- [ ] Strelice gore/dole menjaju redosled, ✕ uklanja raspored (poslednji se ne briše).
- [ ] Caps Lock kao Escape radi (npr. u vim-u).
- [ ] Posle odjave/prijave raspored je ostao.

**Pravila**
- [ ] Dodaj pravilo `class = steam`, prostor 2, naslovna traka „ne“ → „Primeni“ → pokreni Steam: otvara se na prostoru 2 i **nema dupli titlebar**; trenutni prostor se ne menja.
- [ ] Pravilo samo sa naslovom (npr. „Picture-in-Picture“, iznad + na svim prostorima) važi i kad promeniš prostor.
- [ ] „Izmeni“ učita pravilo u formu; „Sačuvaj izmenu“ ga prepiše; ↑↓ menjaju redosled (prvo koje odgovara važi).
- [ ] Ručno dopiši `[[rules]]` u `appearance.toml`, otvori postavke, klikni „Primeni“: pravilo je ostalo i vidi se na stranici.
- [ ] `wavewm --check-config` upozori na pravilo sa pogrešnim ključem ili prostorom koji ne postoji.

**Autostart**
- [ ] Izaberi program sa liste (npr. `nm-applet`) → komanda se popuni → „Dodaj" → pojavi se u listi.
- [ ] Ručno upiši komandu s razmacima i navodnicima (`sh -c 'sleep 2; xclock'`) → dodaje se i radi.
- [ ] „Ukloni" briše unos; duplikat se ne dodaje; stavke iz `config.toml` su zaključane.
- [ ] **Posle odjave/prijave** dodati programi se pokreću (i samo jednom).

**Programi (podrazumevani)**
- [ ] Postavke → Programi: za pretraživač, fajlove, muziku i video liste nude tvoje instalirane programe sa ikonama; trenutni izbor je označen.
- [ ] Izaberi drugi pretraživač, „Primeni“: `xdg-open https://archlinux.org` i klik na link u terminalu/programu otvaraju njega; `Super+W` takođe.
- [ ] Izaberi terminal (npr. kitty), „Primeni“: `Super+Enter` i `> htop` u runneru otvaraju kitty (bez restarta). „Terminal“ u meniju desnog klika i `Win+T` otvaraju `rterm`.
- [ ] Muzika → npr. Audacious: dupli klik na `.mp3` u menadžeru fajlova ga otvara u njemu.
- [ ] `cat ~/.config/mimeapps.list`: tvoji raniji redovi su ostali, promenjene su samo izabrane vrste.

**Prozor za lozinku (polkit)**
- [ ] `pgrep -a wavewm-polkit` posle prijave: radi tačno jedan.
- [ ] U terminalu `pkexec true`: ekran se zamuti kao na zaključavanju, u sredini kartica u boji teme sa tvojim imenom i „Zatražio“; pogrešna lozinka → „Pogrešna lozinka“ i drmanje; tačna → prozor nestane, `echo $?` je 0.
- [ ] Ponovo `pkexec true`, pa Esc: `echo $?` je 126.
- [ ] Program koji ranije nije radio (onaj koji traži lozinku) sada otvara prozor umesto greške.
- [ ] Postavke → Programi → isključi prozor za lozinku, odjava/prijava: `wavewm-polkit` više ne radi (polkit-gnome iz autostarta se tada pokreće).

**Ekran**
- [ ] Postavke → Ekran: „Ugasi ekran posle 1 min“, Primeni, ne diraj ništa: posle minut ekran se ugasi (monitor u stanje mirovanja), pomeri miš — pali se. `xset q` pokazuje DPMS vremena.
- [ ] „Zaključaj posle 2 min“: posle 2 min `wavewm-lock`; posle otključavanja i nove neaktivnosti ponovo.
- [ ] Čuvar ekrana: upiši svoju komandu, „Probaj“ → pokreće se; pomeri miš → nestaje. „Pokreni posle 1 min“ → isto posle minut.
- [ ] YouTube preko celog ekrana (ili mpv) duže od vremena gašenja: ekran se ne gasi i ništa se ne pokreće.
- [ ] YouTube u prozoru Firefoxa (bez fullscreen-a): ekran se ne gasi dok ide video; posle pauze se gasi normalno.
- [ ] „Win+L odmah i gasi ekran“: Win+L → zaključano i ekran ugašen.
- [ ] `wavewm --screen status` prikazuje podešavanja i koliko dugo nema unosa.


**Widgeti**
- [ ] Postavke → Widgeti: klik na donji levi ugao slike + Primeni → kolona se seli dole levo (iznad panela).
- [ ] Uključi sve widgete: ono što ne staje ide u drugu kolonu, ništa ispod panela.
- [ ] „Slobodno (prevuci mišem)“ + Primeni: miš preko widgeta → ⠿ gore desno, prevuci; odjava/prijava — stoji tamo. „Poređaj ponovo“ vraća u kolonu.
- [ ] ▲▼ na karticama menjaju redosled; posle „Primeni“ ista promena na radnoj površini, bez restarta.
- [ ] Sistem: CPU raste kad pokreneš nešto teško; temperatura se vidi (ako je „—“, javi `ls /sys/class/hwmon/*/name`).
- [ ] Pomodoro sa „Rad 1 min“: posle minut obaveštenje + zvuk, pauza kreće sama; restart sesije ne prekida tajmer.
- [ ] Odbrojavanje do sutrašnjeg datuma: u poslednjem danu teku sekunde.
- [ ] Beleška: dok je aktivan Firefox, klik na belešku i kucanje — slova idu u belešku; `cat ~/.local/share/wavewm/note.txt`.
- [ ] Zadaci: dodaj tri (Enter), završi jedan kružićem, dvoklikom promeni drugi, „Očisti završene“; odjava/prijava — lista je ista.
- [ ] Svetski sat: dodaj Tokio i jedan grad ručno (npr. `Asia/Kathmandu`); vremena se slažu sa `TZ=Asia/Tokyo date`.
- [ ] Smene: model 12-24-12-48, klik na „O“ → „Danas je ovaj dan ciklusa“ (27. 11.) — kalendar: 28. D, 29. N, 30. S, 1. O, 2. D. Klik na dan u kalendaru → „Godišnji odmor“, Primeni: widget ima tačkicu na tom danu.
- [ ] Čaj: vrsta od 1 min → posle minut obaveštenje „… je gotov“ i zvuk.
- [ ] Citat: klik daje sledeći; „Moj fajl“ → „Otvori fajl…“, dodaj red, Primeni — widget ga prikazuje.
**Ikonice**
- [ ] `ps -o rss,cmd -C wavewm-desktop`: privatna memorija je mala (softverski render); `WAVEWM_DESKTOP_RENDER=gpu wavewm-desktop` za poređenje. Izgled ikonica i teksta je isti.
- [ ] Uključi „Prikaži ikonice" → pojave se ikonice iz `~/Desktop`.
- [ ] Klik pa Ctrl+klik na drugu: obe su označene; desni klik na jednu nudi „Otvori sve (2)“ i „Premesti u smeće (2)“; Delete ih šalje u smeće.
- [ ] Klik na ikonicu pa F2: polje sa označenim imenom bez ekstenzije; novo ime + Enter menja ime fajla; Esc odustaje; ime koje već postoji daje crvenu poruku.
- [ ] Desni klik → Svojstva: prozor sa vrstom, veličinom, datumima i dozvolama; Esc ga zatvara.
- [ ] Napravi `.desktop` fajl u `~/Desktop` → ikonica se pojavi bez restarta.
- [ ] **Poravnate i zaključane:** mreža, mape prve; prevlačenje ne radi.
- [ ] **Slobodne:** prevuci ikonicu; ostane na mestu; **posle odjave/prijave ostaje**.
- [ ] Dupli klik pokreće program/fajl; jedan klik samo označi.
- [ ] Promena veličine ikonica i izbor drugog foldera rade uživo.
- [ ] Ikonice se ne nalaze ispod panela; prozori su uvek iznad ikonica.
- [ ] Ikonice imaju pozadinu ekrana iza sebe (ne tamna polja), i posle „Sledeća slika“.
- [ ] Isključi ikonice → program nestaje, pozadina ostaje.

**Meni i snimanje ekrana**
- [ ] „Meni“ → Prilagodi, dodaj stavku, Primeni: desni klik na radnu površinu pokazuje novu stavku; „Vrati podrazumevano“ vraća staru.
- [ ] Print otvara dijalog u boji teme; `2` + Enter snimi prozor koji je bio aktivan pre dijaloga (dijalog se ne vidi na slici); `3` + Enter traži oblast; `V` + Enter počinje video, ponovo Print pokazuje „Zaustavi“.
- [ ] Alt+Print samo aktivni prozor, Shift+Print oblast (Esc otkazuje), bez dijaloga.
- [ ] Ctrl+Print počinje video, ponovo Ctrl+Print ga zaustavlja i .mp4 se može pustiti.

### 5.11 Konfiguracija i otpornost (15 min)

- [ ] Pokvari `config.toml` (npr. izbaci zagradu): WM piše grešku u log i ne ruši sesiju; popravi i radi.
- [ ] `"super+q" = "none"` isključuje prečicu; nepoznata akcija daje upozorenje u logu.
- [ ] Obriši `config.toml`: pri sledećem startu pravi se podrazumevani.
- [ ] Dodaj sopstvenu temu u `~/.config/wavewm/themes.toml` → pojavljuje se u postavkama i nadjačava sistemsku istog imena.
- [ ] Pokvari `appearance.toml`: WM koristi podrazumevane vrednosti (nema rušenja).
- [ ] `xprop -root -f _WAVEWM_RELOAD 32c -set _WAVEWM_RELOAD $(date +%s)` ručno obnavlja izgled.

### 5.12 Izdržljivost (jedan radni dan)

- [ ] Radi bar 8 sati uz stvarni posao; nema usporavanja ni rušenja.
- [ ] Otvori/zatvori 30 prozora brzo (npr. petlja sa `xterm`): nema zaostalih okvira ni crnih pravougaonika.
- [ ] `suspend` pa `resume`: sesija, pozadina, prečice i ikonice rade.
- [ ] Zaključavanje ekrana (npr. `xss-lock`/`i3lock`) i otključavanje ne remete fokus.
- [ ] `ps -o rss,cmd -C wavewm` na početku i na kraju dana: rast memorije je neznatan.
- [ ] `kill -9` WM-a (samo u testu): sesija se završava na login (očekivano, sesija je vezana za WM).
- [ ] Otkačen/priključen USB miš ili tastatura: postavke miša i tastature se i dalje primenjuju (po potrebi „Primeni" ponovo).

### Kako prijaviti grešku

Priloži:

1. **Korak po korak** šta si radio, šta si očekivao i šta se desilo. Uz to `wavewm --version` i izlaz `wavewm --check-config`.
2. `tail -200 ~/.local/state/wavewm/wavewm.log` (idealno sa `RUST_LOG=debug`).
3. `cat ~/.config/wavewm/appearance.toml` i `config.toml` (ako je bitno).
4. `xprop` na problematičnom prozoru (klikni ga): `xprop | grep -E "WM_CLASS|WINDOW_TYPE|WM_STATE|TRANSIENT"`.
5. Za monitore: `xrandr --listmonitors`.
6. Za tastaturu: `setxkbmap -query`. Za miš: `xinput list-props <id> | grep libinput`.
7. Screenshot, ako je vizuelno (`import -window root slika.png`).

---

## Dodatak: komande

```sh
# gradnja i instalacija
rustup default stable          # samo ako koristiš rustup
makepkg -si                    # u korenu kloniranog repoa; --nocheck preskače testove
# AUR (posle objave): yay -S wavewm   ili   yay -S wavewm-git

# testovi
cargo test --release --workspace
cmake -S settings -B /tmp/sb && cmake --build /tmp/sb && QT_QPA_PLATFORM=offscreen /tmp/sb/settings_tests
cmake -S desktop  -B /tmp/db && cmake --build /tmp/db && QT_QPA_PLATFORM=offscreen /tmp/db/desktop_tests

# xlib smoke testovi (zahtevaju python-xlib i xdotool; v. zaglavlja skripti)
python3 -I tests/ewmh_smoke.py
python3 -I tests/multimonitor_smoke.py
sh tests/p2_smoke.sh && sh tests/audit_smoke.sh && sh tests/undecorated_smoke.sh && sh tests/rules_smoke.sh && sh tests/tray_smoke.sh && sh tests/interaction_smoke.sh && sh tests/shot_smoke.sh && sh tests/hostile_smoke.sh && sh tests/runner_switcher_smoke.sh && sh tests/xi2_smoke.sh   # podižu Xvfb i WM sami
sh tests/lock_smoke.sh      # treba root (PAM test servisi)
sh tests/notify_smoke.sh    # treba dbus-run-session i gdbus
WAVEWM_DESKTOP_DIR=/tmp/db sh tests/polkit_smoke.sh   # root: pravi polkitd + pkexec, napravi korisnika lwmtest
WAVEWM_DESKTOP_DIR=/tmp/db sh tests/widgets_smoke.sh
sh tests/cli_smoke.sh
sh tests/wallpaper_smoke.sh   # root + Xorg dummy: i provere po monitoru; inače Xvfb
sh tests/screen_smoke.sh      # dbus-run-session, python-gobject
WAVEWM_DESKTOP_DIR=/tmp/db sh tests/startup_flicker_smoke.sh   # treptaj pri prijavi
WAVEWM_DESKTOP_DIR=/tmp/db sh tests/desktop_socket_smoke.sh
dbus-run-session -- sh tests/memory_smoke.sh                   # memorija i X resursi u dužem radu
BIN_DIRS="target/debug /tmp/sb /tmp/db" bash tests/packaging_check.sh

# razvoj
wavewm --version
wavewm --launch browser --print   # koji je podrazumevani pretraživač (terminal, files)
wavewm --wallpaper next           # sledeća pozadina (current = trenutne, list = kategorije)
wavewm --screen status            # gašenje ekrana, zaključavanje, čuvar; koliko dugo nema unosa
wavewm --check-config          # proveri config.toml/appearance.toml pre restarta (kod 0 = u redu)
RUST_LOG=debug wavewm
xprop -root -f _WAVEWM_RELOAD 32c -set _WAVEWM_RELOAD $(date +%s)   # ručni reload izgleda
```

### Ispravke posle testiranja na pravoj mašini (bug tracker, 25. 11. 2026)

- **BUG-002/013/014 — Firefox: skrol, srednji klik, selekcija, kontrole videa na hover:** WM je hvatao *svaki* klik
  (i svaki korak točkića) i u aktivnom prozoru, da bi ga fokusirao. Aktiviranje tog grab-a programu šalje „miš je
  izašao pa ušao“ (Leave/Enter): Firefox tada sakriva kontrole videa (YouTube, Reddit), prekida autoskrol srednjim
  klikom i ne crta selekciju dok se prevlači. Sada klik hvata samo **neaktivan** prozor (fokus + podizanje, pa
  klik ide programu), a aktivni dobija miš direktno — kao dwm, xfwm4, KWin. Alt+klik (pomeranje/veličina) radi
  na svim prozorima. Test: `tests/xi2_smoke.sh` (GTK3 sa XInput2: ranije Leave/Enter na svaki klik i korak točkića,
  sada nijedan).
- **BUG-001 — prozor se otvori ispod panela:** (1) Firefox/LibreOffice pamte da su bili maksimizovani i to javljaju
  pre otvaranja — WM to nije čitao, pa se prozor otvorio preko celog ekrana ali ne kao maksimizovan; (2) početni
  položaj je računat bez naslova i ivice, pa je visok prozor bio 30–40 px predugačak; (3) prozor veći od radne
  površine se nije smanjivao. Sve tri ispravljene; i program koji kasnije zatraži veću veličinu od radne površine
  dobija najviše koliko staje.
- **BUG-003 — LibreOffice se „zaledi“:** maksimizovan prozor koji zatraži drugu veličinu nije dobijao odgovor; GTK
  (LibreOffice, Firefox) tada prestaje da crta dok ne stigne ConfigureNotify (ICCCM 4.1.5). Sada uvek dobija odgovor.
- **BUG-005 — kursor:** kad miš sa ivice okvira (strelica za veličinu) uđe u program, okvir vraća običan kursor;
  program koji ne postavlja svoj kursor ga nasleđuje, pa je strelica „ostajala“ u prozoru.
- **BUG-009 — položaj koji traži program:** tumači se po `win_gravity` (ICCCM 4.1.2.3): NorthWest (podrazumevano,
  Qt `move()`) = položaj okvira, Static = položaj samog prozora. Ranije je uvek uziman „Static“. Proba sa pravim
  WStream-om (frameless, `startSystemMove()` iz svog naslova): uz Qt 6.12 vučenje je tačno. Stari Qt 6.4 u
  `_NET_WM_MOVERESIZE` šalje položaj prozora umesto kursora, pa prozor skoči — to je bag tog Qt-a, ne WM-a.
- **BUG-004 — Java (JOSM):** WM odgovara na `_NET_REQUEST_FRAME_EXTENTS` (Java i GTK pre otvaranja pitaju debljinu
  okvira). Potvrđeno na pravoj mašini (25. 11.): JOSM se pokreće. Skrol (BUG-002) potvrđen u Firefoxu i Claude
  aplikaciji.
- **BUG-008:** `Super+T` = podrazumevani terminal; bez izbora u postavkama prvi je qterminal. (26. 11.: na tvoj zahtev
  `Super+T` = `rterm`, a `F12` = `rterm --dropdown`.)
- **BUG-011 — gašenje ekrana i čuvar ekrana:** v. 1.8h.
- **BUG-010 — WStream „uvek na vrhu“ zaledi sliku:** uzrok je u WStream-u, ne u WM-u (isto se dešava pod
  openbox-om). `setWindowFlag(Qt::WindowStaysOnTopHint)` na prikazanom prozoru tera Qt da uništi X prozor i napravi
  novi, zajedno sa nativnim prozorom u koji mpv crta (`--wid`); mpv izađe, a restart ide u stari ID jer `winId()`
  video widgeta još vraća njega. Ispravka u WStream-u (`TitleBar.cpp`): `overrideWindowFlags()` +
  `windowHandle()->setFlags()` — prozor ostaje isti, WM dobija `_NET_WM_STATE_ABOVE`. Isto važi za svaki Qt program
  sa ugrađenim mpv/VLC-om.
- **BUG-006 + BUG-007 — pozadina bez feh-a, folderi sa kategorijama:** v. 1.7a. feh je izbačen iz zavisnosti;
  `wavewm-desktop` prikazuje pozadinu sa roota (`_XROOTPMAP_ID`) umesto da sam učitava sliku. Usput: istaknut red
  u padajućim listama postavki je bio nečitljiv u svetlim temama (Basic stil koristi `palette.light`) — ispravljeno
  za sve stranice.
- **Početni položaj koji traži program** (primećeno uz WStream): WM je svaki nov prozor stavljao kaskadno, pa se
  program koji pamti gde je bio (Qt `restoreGeometry()`/`setGeometry()` → `USPosition` + `StaticGravity`) uvek
  otvarao gore levo. Sada se poštuje `USPosition` uvek i `PPosition` osim (0, 0), po `win_gravity`, a nov prozor se
  vraća ceo na ekran ako staje (`requested_frame_position` + `constrain_frame`); smanjivanje prevelikog prozora gleda
  monitor na kom će biti. Prozori koji su već bili prikazani kad se WM pokrene (restart posle pada) ostaju na istom
  mestu umesto da se poređaju kaskadno. Provereno sa pravim WStream-om: pomeren na (412, 187), zatvoren i ponovo
  otvoren — opet na (412, 187).
- **BUG-012 — widgeti, prvi talas (26. 11.):** sistem (CPU/RAM/temperatura), Pomodoro i odbrojavanje; v. 1.8i.
  Stranica „Vreme i widgeti“ je podeljena na **Vreme** (grad, izvor, runner) i **Widgeti** (svi widgeti i
  položaj). Usput u testu pozadina: provera „nasumično, ali ne ista kao prethodna“ je ponekad padala jer je boju
  čitala iz jednog pixmapa a čekala promenu drugog (otkucaj slajd-šoua između dva čitanja); WM je radio ispravno.
- **Stranica „Widgeti“ preuređena (27. 11.):** umesto niza prekidača i polja („kupusara“) — umanjen ekran za položaj i
  kartica po widgetu sa ikonicom, opisom, prekidačem i redosledom ▲▼; podešavanja samo kod uključenih. Novo:
  `[widgets] order` (v. 1.8i).
- **BUG-012, talas 2 (27. 11.):** beleška i To-Do lista na radnoj površini (v. 1.8i); obe imaju svoju karticu na
  stranici „Widgeti“ (boja beleške, „prikaži završene“).
- **Nove teme (4. 12.):** 12 tema u duhu Lubuntu-a i Nodoke i svetlijih (v. 1.7); provera kontrasta naslova.
- **BUG-015 — previše widgeta ide ispod panela (27. 11.):** kolona se prelama u sledeću; nov režim „Slobodno“ sa
  prevlačenjem i pamćenjem položaja (v. 1.8i). Usput: maska prozora se osvežava posebnim signalom, pa se ikonice ne
  prave ponovo dok se widget vuče.
- **Smene po meri (27. 11.):** model rada (12-24-12-48 i drugi), ciklus klikom, „danas je ovaj dan“, radno vreme,
  kalendar sa izmenama pojedinačnih dana (zamena, godišnji, bolovanje); v. 1.8i.
- **BUG-012, talas 3 (27. 11.):** svetski sat, smene, tajmer za čaj i citat dana (v. 1.8i). Time je ceo spisak iz
  prijave urađen; BUG-012 ide „Na testiranju“.

### Ispravke interakcije (Qt programi)

- **Sintetički ConfigureNotify (ICCCM 4.1.5):** nakon reparentiranja i pri svakom pomeranju/promeni veličine frame-a WM šalje klijentu `ConfigureNotify` sa koordinatama u odnosu na root. Bez toga Qt pogrešno računa globalnu poziciju pa `startSystemMove()` (calx titlebar) pošalje pogrešnu početnu tačku i prozor "pobegne" ukoso.
- Sintetički `ConfigureNotify` se šalje samo kad se geometrija prozora stvarno promeni, ne i pri običnom podizanju (uz prozor „uvek iznad“ svako podizanje restacka više prozora, pa je to izazivalo treperenje s Electron programima poput Claude aplikacije).
- **Alt+Tab za vreme drag&dropa:** `KeyMap::lookup` maskira samo bitove modifikatora (0..7); bit leve tastere miša (0x100) je ranije poništavao prečicu.
- **Popup meniji (Qt hvata tastaturu):** `FocusOut` sa modom Grab/Ungrab se ignoriše, pa titlebar prozora ne izgleda kao da je izgubio fokus dok je meni otvoren.
- **Program sam pomera prozor** (Qt/PyQt `move()` iz vlastitog titlebara, npr. WavePlayer): `ConfigureRequest` sa X/Y za već otvoren prozor se sada poštuje (frame se pomera tako da klijent legne na zatražene koordinate); ranije je ignorisan pa je prozor "zakucan". Ne važi dok je prozor maksimizovan/fullscreen ili ga WM upravo vuče.
- **Minimizacija iz Electron/Chromium programa (npr. Claude):** pored `WM_CHANGE_STATE` WM prihvata i `_NET_WM_STATE` sa `HIDDEN` (dodaj = minimizuj, ukloni = vrati).
- **Aktivacija od programa:** `_NET_ACTIVE_WINDOW` sa izvorom 1 (program) ne vraća minimizovan prozor, samo ga označi da traži pažnju; izvor 2 (panel) ga vraća. WM loguje `WM_CHANGE_STATE`, `_NET_ACTIVE_WINDOW`, `_NET_WM_STATE` i `MapRequest` poznatog prozora (`RUST_LOG=info`).
- **Meniji na radnoj površini se ne gomilaju:** `wavewm-desktop` zatvara prethodni `wavewm-menu` pre otvaranja novog, a levi klik bilo gde na pozadini ili ikonici zatvara otvoreni meni.
- Nije reproducirano: hover između menija u qBittorrentu (običan Qt meni pod Xvfb-om radi). Ako se i dalje javlja, treba `RUST_LOG=debug` log dok se prelazi mišem preko menija.
- **Win+D i Electron (Claude):** program odmah po sakrivanju traži aktivaciju (`_NET_ACTIVE_WINDOW`, izvor 1), što je ranije vraćalo sve prozore („trepne i ostane“). Dok je radna površina prikazana, takav zahtev samo označava pažnju; panel (izvor 2), Alt+Tab i drugi Win+D vraćaju prozore.
- **Prozor koji sam bira položaj** (npr. „Svojstva“ ikonice — Qt dijalog koji se pri ponovnom prikazu sam stavi na (0, 0)): naslovna traka je završavala iznad ekrana, pa se prozor nije mogao pomeriti. Sada se `ConfigureRequest` ograničava kao u Mutteru/KWin-u (`constrain_frame`): vrh okvira nikad iznad radne površine, bar 64 px vodoravno vidljivo, a prozor koji je bio ceo na ekranu ostaje ceo na ekranu. Ako ga je korisnik sam delimično izgurao, program mu sme promeniti veličinu bez vraćanja.
- **Postavke → Font/Kursor/Ikonice:** izabrana vrednost se posle ponovnog otvaranja prikazuje tačno (ranije je stajalo „(iz teme)“ jer se `find()` izvršavao pre punjenja liste). Font koji više nije instaliran se i dalje vidi kao izabran.
