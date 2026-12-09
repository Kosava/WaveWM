// crates/wm-config/src/lib.rs

//! wm-config — čita ~/.config/wavewm/config.toml
//!
//! Sadrži: keybinds, autostart, workspaces, opšte opcije.

pub mod migrate;
pub mod recording;
use std::collections::HashMap;
use std::path::PathBuf;

use anyhow::{Context, Result};
use serde::Deserialize;

// ── TOML struktura ────────────────────────────────────────────────────────────

#[derive(Debug, Deserialize, Clone)]
pub struct WmConfig {
    #[serde(default)]
    pub general:    GeneralConfig,
    #[serde(default)]
    pub workspaces: WorkspacesConfig,
    #[serde(default)]
    pub keybinds:   HashMap<String, String>,
    #[serde(default)]
    pub autostart:  AutostartConfig,
    #[serde(default)]
    pub theme:      ThemeConfig,
    /// Dolazi iz appearance.toml (piše ga aplikacija za postavke), ne iz config.toml
    #[serde(skip)]
    pub appearance: Appearance,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(default)]
pub struct GeneralConfig {
    pub focus_follows_mouse: bool,
    pub click_to_focus:      bool,
    /// Vučenje prozora do ivice monitora lijepi ga (lijevo/desno/ćoškovi), do vrha maksimizuje
    pub snap_on_drag:        bool,
    /// Komanda koja se pokreće desnim klikom na praznu radnu površinu (prazno = isključeno)
    pub root_menu_command:   String,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            focus_follows_mouse: false,     // fokus se menja klikom (kao Windows/KDE podrazumevano)
            click_to_focus:      true,
            snap_on_drag:        true,
            root_menu_command:   "wavewm-menu".into(),
        }
    }
}

#[derive(Debug, Deserialize, Clone)]
#[serde(default)]
pub struct WorkspacesConfig {
    pub count: u32,
    pub names: Vec<String>,
}

impl Default for WorkspacesConfig {
    fn default() -> Self {
        Self {
            count: 4,
            names: vec![
                "Dev".into(), "Web".into(), "Media".into(), "Chat".into(),
            ],
        }
    }
}

#[derive(Debug, Deserialize, Clone, Default)]
#[serde(default)]
pub struct AutostartConfig {
    pub apps: Vec<String>,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(default)]
pub struct ThemeConfig {
    pub name: String,
}

impl Default for ThemeConfig {
    fn default() -> Self {
        Self { name: "nordic-light".into() }
    }
}

// ── appearance.toml (pozadina, font, miš, kursor, tema) ───────────────────────

/// Postavke izgleda i ulaznih uređaja. Piše ih `wavewm-settings` u
/// ~/.config/wavewm/appearance.toml; WM ih čita pri startu i pri reloadu.
/// Sve je opcionalno: prazna vrijednost znači „ne diraj / uzmi iz teme“.
#[derive(Debug, Deserialize, Clone, Default, PartialEq)]
#[serde(default)]
pub struct Appearance {
    /// Ime teme; nadjačava `[theme] name` iz config.toml
    pub theme:     Option<String>,
    pub wallpaper: WallpaperConfig,
    pub font:      FontConfig,
    pub icons:     IconsConfig,
    pub behavior:  BehaviorConfig,
    /// Broj i imena radnih prostora iz postavki; nadjačavaju `[workspaces]` iz config.toml
    pub workspaces: WorkspacesOverride,
    /// Visina titlebara i debljina ivice; nadjačavaju temu
    pub windows:   WindowsConfig,
    /// Qt tema i XSETTINGS
    pub toolkit:   ToolkitConfig,
    pub mouse:     MouseConfig,
    pub cursor:    CursorConfig,
    pub keyboard:  KeyboardConfig,
    pub desktop:   DesktopConfig,
    /// Dodatni autostart programi (uređuje ih `wavewm-settings`); izvršavaju se
    /// uz one iz config.toml
    pub autostart: AppearanceAutostart,
    /// Prečice iz postavki: kombinacija → akcija (isti format kao `[keybinds]`). Nadjačavaju
    /// podrazumevane i one iz config.toml; vrijednost "none" isključuje prečicu.
    pub shortcuts: HashMap<String, String>,
    /// Pravila po aplikaciji (`[[rules]]`): prvo pravilo koje odgovara prozoru važi
    pub rules: Vec<Rule>,
    /// Stavke menija desnog klika na radnoj površini (`wavewm-menu`)
    pub menu: MenuConfig,
    /// Snimanje ekrana (`wavewm --shot`)
    pub screenshot: ScreenshotConfig,
    /// Obavještenja (`wavewm-notify`)
    pub notifications: NotificationsConfig,
    /// Vrijeme (Open-Meteo): lokacija iz WavePanela ili sopstvena, prikaz u runneru
    pub weather: WeatherConfig,
    /// Widgeti na radnoj površini (`wavewm-desktop`): sat, vrijeme
    pub widgets: WidgetsConfig,
    /// Podrazumijevani programi koje nema u `mimeapps.list` (terminal)
    pub apps: AppsConfig,
    /// Prozor za administratorsku lozinku (polkit agent wavewm-polkit)
    pub polkit: PolkitConfig,
    /// Gašenje ekrana, zaključavanje i čuvar ekrana posle neaktivnosti
    pub screen: ScreenConfig,
}

/// `[screen]`: vremena su u minutima, 0 = nikad.
#[derive(Debug, Deserialize, Clone, PartialEq)]
#[serde(default)]
pub struct ScreenConfig {
    /// Ugasi ekran (X screensaver + DPMS) posle N minuta bez miša i tastature
    pub blank_after: u32,
    /// Zaključaj (`wavewm-lock`) posle N minuta
    pub lock_after: u32,
    /// Čuvar ekrana: bilo koji program; WM ga pokrene posle `saver_after` minuta i ugasi na prvi pokret
    pub saver_command: String,
    pub saver_after: u32,
    /// Dok je aktivan prozor preko celog ekrana (video, igra) ništa od ovoga se ne dešava
    pub inhibit_fullscreen: bool,
    /// Win+L odmah i ugasi ekran
    pub blank_on_lock: bool,
}

impl Default for ScreenConfig {
    fn default() -> Self {
        // 10 min = isto što X server radi sam od sebe; zaključavanje i čuvar su isključeni dok ih ne uključiš
        Self { blank_after: 10, lock_after: 0, saver_command: String::new(), saver_after: 0,
               inhibit_fullscreen: true, blank_on_lock: false }
    }
}

/// `[polkit]`: WM pri prijavi pokreće `wavewm-polkit` (prozor za lozinku kad program traži
/// administratorska prava, npr. pkexec). `enabled = false` da koristiš drugi agent iz autostarta.
#[derive(Debug, Deserialize, Clone, PartialEq)]
#[serde(default)]
pub struct PolkitConfig {
    pub enabled: bool,
}

impl Default for PolkitConfig {
    fn default() -> Self { Self { enabled: true } }
}

/// `[apps]`: terminal (ID `.desktop` fajla, npr. "kitty.desktop", ili komanda). Pretraživač,
/// fajlovi, muzika… idu u standardni `~/.config/mimeapps.list` (piše ga stranica u postavkama).
#[derive(Debug, Deserialize, Clone, PartialEq, Default)]
#[serde(default)]
pub struct AppsConfig {
    pub terminal: String,
}

/// Vrijeme: odakle je lokacija i gdje se prikazuje.
#[derive(Debug, Deserialize, Clone, PartialEq)]
#[serde(default)]
pub struct WeatherConfig {
    /// "wavepanel" = isti grad kao vremenski dodatak u WavePanelu (ako ga nema, važi `city`);
    /// "own" = samo `city` / `latitude` + `longitude` odavde
    pub source: String,
    /// Grad (npr. "Novi Sad"); koordinate se nađu same ako nisu zadate
    pub city: String,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    /// "c" ili "f"
    pub units: String,
    /// Runner (Alt+F2): upiši grad ili „vrijeme“ → temperatura i prognoza
    pub runner: bool,
}
impl Default for WeatherConfig {
    fn default() -> Self {
        Self { source: "wavepanel".into(), city: String::new(), latitude: None, longitude: None,
               units: "c".into(), runner: true }
    }
}

/// Widgeti na radnoj površini; crta ih `wavewm-desktop` (radi i kad su ikonice isključene).
#[derive(Debug, Deserialize, Clone, PartialEq)]
#[serde(default)]
pub struct WidgetsConfig {
    pub clock: bool,
    pub weather: bool,
    /// "top-right" | "top-left" | "bottom-right" | "bottom-left"
    pub position: String,
    /// "column" (kolona od ugla, prelama se u sledeću) | "free" (prevlače se mišem; widget-positions.json)
    pub layout: String,
    /// CPU, RAM i temperatura (prstenovi)
    pub system: bool,
    /// Pomodoro: minuti rada, pauze, duge pauze i koliko radova do duge pauze
    pub pomodoro: bool,
    pub pomodoro_work: u32,
    pub pomodoro_break: u32,
    pub pomodoro_long_break: u32,
    pub pomodoro_rounds: u32,
    /// Odbrojavanje do datuma: naziv i "YYYY-MM-DD HH:MM"
    pub countdown: bool,
    pub countdown_label: String,
    pub countdown_to: String,
    /// Sticky beleška (tekst u ~/.local/share/wavewm/note.txt); boja: yellow|green|blue|pink|theme
    pub note: bool,
    pub note_color: String,
    /// To-Do lista (~/.local/share/wavewm/todo.json); prikaži i završene zadatke
    pub todo: bool,
    pub todo_show_done: bool,
    /// Svetski sat: IANA zone ("Europe/London", "Asia/Tokyo"…)
    pub world_clock: bool,
    pub world_zones: Vec<String>,
    /// Smene: raspored koji se ponavlja ("D, D, N, N, O, O") od početnog dana ("2026-11-27")
    pub shifts: bool,
    pub shift_pattern: String,
    pub shift_start: String,
    /// Radno vreme po vrsti ("D=07-19") i promenjeni dani ("2026-12-05=GO")
    pub shift_times: Vec<String>,
    pub shift_overrides: Vec<String>,
    /// Tajmer za čaj: "Ime:minuta"
    pub tea: bool,
    pub tea_presets: Vec<String>,
    /// Citat dana: naslov i izvor ("builtin" | "file" = ~/.local/share/wavewm/quotes.txt)
    pub quote: bool,
    pub quote_title: String,
    pub quote_source: String,
    /// Redosled u koloni (clock, weather, system, pomodoro, countdown, note, todo, world, shifts, tea, quote)
    pub order: Vec<String>,
}
impl Default for WidgetsConfig {
    fn default() -> Self {
        Self {
            clock: false, weather: false, position: "top-right".into(), layout: "column".into(), system: false, pomodoro: false,
            pomodoro_work: 25, pomodoro_break: 5, pomodoro_long_break: 15, pomodoro_rounds: 4,
            countdown: false, countdown_label: String::new(), countdown_to: String::new(),
            note: false, note_color: "yellow".into(), todo: false, todo_show_done: true,
            world_clock: false, world_zones: Vec::new(), shifts: false, shift_pattern: String::new(),
            shift_start: String::new(), shift_times: Vec::new(), shift_overrides: Vec::new(), tea: false,
            tea_presets: ["Green:3", "Black:4", "Herbal:6", "White:2"].map(String::from).to_vec(),
            quote: false, quote_title: "Citat dana".into(), quote_source: "builtin".into(), order: Vec::new(),
        }
    }
}

impl WidgetsConfig {
    /// Treba li `wavewm-desktop` (crta sve widgete, i kad su ikonice isključene).
    pub fn any(&self) -> bool {
        self.clock || self.weather || self.system || self.pomodoro || self.countdown || self.note || self.todo
            || self.world_clock || self.shifts || self.tea || self.quote
    }
}

/// Obavještenja: `wavewm-notify` (org.freedesktop.Notifications) u stilu teme.
#[derive(Debug, Deserialize, Clone, PartialEq)]
#[serde(default)]
pub struct NotificationsConfig {
    /// WM pokreće `wavewm-notify`; isključeno = koristi se drugi daemon (npr. dunst iz autostarta)
    pub enabled: bool,
    /// "top-right" | "top-left" | "bottom-right" | "bottom-left"
    pub position: String,
    /// Koliko sekundi obavještenje ostaje (0 = dok se ne zatvori); kritična ostaju uvijek
    pub timeout: u32,
    /// Najviše obavještenja na ekranu odjednom (ostala čekaju)
    pub max_visible: u32,
    /// Ne uznemiravaj: prikazuju se samo kritična
    pub dnd: bool,
}
impl Default for NotificationsConfig {
    fn default() -> Self {
        Self { enabled: true, position: "bottom-right".into(), timeout: 6, max_visible: 5, dnd: false }
    }
}

/// Meni desnog klika na radnoj površini. Prazno = podrazumevane stavke (ili `menu.toml`).
/// Stavka je `"Naziv|komanda"`, a `"-"` je separator.
#[derive(Debug, Deserialize, Clone, Default, PartialEq)]
#[serde(default)]
pub struct MenuConfig {
    pub items: Vec<String>,
}

/// Snimanje ekrana i videa.
#[derive(Debug, Deserialize, Clone, PartialEq)]
#[serde(default)]
pub struct ScreenshotConfig {
    /// Folder za slike i video; prazno = `~/Pictures/Screenshots`
    pub dir: String,
    /// Odlaganje u sekundama prije snimanja (0 = odmah); važi za prečice
    pub delay: u32,
    /// Kopiraj sliku i u clipboard (treba `xclip`)
    pub copy: bool,
    /// Obavijest (`notify-send`) po završetku
    pub notify: bool,
    /// Snimci po sekundi za video (`ffmpeg`)
    pub fps: u32,
}
impl Default for ScreenshotConfig {
    fn default() -> Self {
        Self { dir: String::new(), delay: 0, copy: false, notify: true, fps: 30 }
    }
}

/// Pravilo po aplikaciji. Uslovi se spajaju sa „i“; pravilo bez ijednog uslova se ne primenjuje.
/// Sve što nije navedeno ostaje kako WM inače radi.
#[derive(Debug, Deserialize, Clone, Default, PartialEq)]
#[serde(default)]
pub struct Rule {
    /// Klasa ili ime instance iz `WM_CLASS` (cela reč, bez obzira na veličinu slova)
    pub class: String,
    /// Deo naslova prozora (bez obzira na veličinu slova)
    pub title: String,
    /// Radni prostor 1..=broj prostora; prozor se otvara tamo
    pub workspace: Option<u32>,
    /// Početna veličina klijenta; 0 ili nedostaje = ne diraj
    pub width: u32,
    pub height: u32,
    /// Uvek iznad ostalih
    pub above: Option<bool>,
    /// Na svim radnim prostorima
    pub sticky: Option<bool>,
    /// `false` = bez našeg titlebara, `true` = uvek sa njim (nadjačava `_MOTIF_WM_HINTS`)
    pub titlebar: Option<bool>,
    /// Otvori maksimizovano
    pub maximized: Option<bool>,
    /// Ne prikazuj u panelu i Alt+Tab-u
    pub skip_taskbar: Option<bool>,
}

/// Ključevi koje `[[rules]]` poznaje (za `--check-config`: serde ostale tiho preskoči).
pub const RULE_KEYS: &[&str] = &[
    "class", "title", "workspace", "width", "height", "above", "sticky", "titlebar",
    "maximized", "skip_taskbar",
];

impl Rule {
    /// Pravilo ima bar jedan uslov.
    pub fn has_condition(&self) -> bool {
        !self.class.trim().is_empty() || !self.title.trim().is_empty()
    }

    /// Da li pravilo važi za prozor sa datim `WM_CLASS` (instanca, klasa) i naslovom.
    pub fn matches(&self, instance: &str, class: &str, title: &str) -> bool {
        if !self.has_condition() { return false; }
        let c = self.class.trim();
        if !c.is_empty() && !(c.eq_ignore_ascii_case(instance) || c.eq_ignore_ascii_case(class)) {
            return false;
        }
        let t = self.title.trim();
        if !t.is_empty() && !title.to_lowercase().contains(&t.to_lowercase()) {
            return false;
        }
        true
    }
}

impl Appearance {
    /// Prvo pravilo koje odgovara prozoru.
    pub fn rule_for(&self, instance: &str, class: &str, title: &str) -> Option<&Rule> {
        self.rules.iter().find(|r| r.matches(instance, class, title))
    }
}

#[derive(Debug, Deserialize, Clone, Default, PartialEq)]
#[serde(default)]
pub struct WorkspacesOverride {
    /// 0 = ne diraj (uzmi iz config.toml)
    pub count: u32,
    pub names: Vec<String>,
}

#[derive(Debug, Deserialize, Clone, PartialEq)]
#[serde(default)]
pub struct WindowsConfig {
    /// Visina titlebara u pikselima; 0 = iz teme
    pub titlebar_height: u32,
    /// Debljina ivice u pikselima; nema vrijednosti = iz teme
    pub border_width: Option<u32>,
    /// Alt+Tab prikazuje sličice prozora (XComposite); isključeno = samo ikone
    pub switcher_previews: bool,
    /// Alt+Tab prikazuje prozore sa svih radnih prostora (inače samo trenutnog)
    pub switcher_all_workspaces: bool,
    /// Alt+Tab grupiše prozore istog programa (jedna kartica po programu; Alt+` kroz prozore programa)
    pub switcher_group_apps: bool,
    /// Kratko pojavljivanje runnera i Alt+Tab-a (vidi se samo uz kompozitor, npr. picom)
    pub animations: bool,
    /// Traka (OSD) za glasnoću i svjetlinu poslije multimedijalnih tastera
    pub osd: bool,
    /// Novi prozor ne preuzima fokus dok kucaš u drugom (EWMH `_NET_WM_USER_TIME`); dobija oznaku pažnje
    pub focus_stealing_prevention: bool,
    /// Providni (ARGB) prozori dobijaju 32-bitni okvir, pa se uz kompozitor vidi kroz njih
    pub argb_frames: bool,
}
impl Default for WindowsConfig {
    fn default() -> Self {
        Self { titlebar_height: 0, border_width: None, switcher_previews: true,
               switcher_all_workspaces: false, switcher_group_apps: false, animations: true, osd: true,
               focus_stealing_prevention: true, argb_frames: true }
    }
}

#[derive(Debug, Deserialize, Clone, PartialEq)]
#[serde(default)]
pub struct ToolkitConfig {
    /// "" (ne diraj) | "qt6ct" | "kvantum" | "gtk3": postavlja `QT_QPA_PLATFORMTHEME` programima koje pokreće WM
    pub qt_platform_theme: String,
    /// Upiši font/ikone/kursor i u `qt6ct.conf` (samo uz `qt_platform_theme = "qt6ct"`)
    pub qt_sync: bool,
    /// WM objavljuje XSETTINGS (GTK programi uživo prate font, DPI, kursor i ikonice)
    pub xsettings: bool,
}
impl Default for ToolkitConfig {
    fn default() -> Self {
        Self { qt_platform_theme: String::new(), qt_sync: true, xsettings: true }
    }
}

pub const MAX_WORKSPACES: usize = 10;
pub const MIN_TITLEBAR: u32 = 20;
pub const MAX_TITLEBAR: u32 = 64;
pub const MAX_BORDER: u32 = 8;

#[derive(Debug, Deserialize, Clone, Default, PartialEq)]
#[serde(default)]
pub struct AppearanceAutostart {
    pub apps: Vec<String>,
}

/// Raspored tastature (setxkbmap). `apply = false` znači da WM ne dira tastaturu.
#[derive(Debug, Deserialize, Clone, PartialEq)]
#[serde(default)]
pub struct KeyboardConfig {
    pub apply: bool,
    /// Rasporedi odvojeni zarezom, npr. "us,rs"
    pub layouts: String,
    /// Varijante po rasporedu, npr. ",latin" (prazno = bez varijanti)
    pub variants: String,
    /// XKB opcije, npr. "grp:alt_shift_toggle,caps:escape"
    pub options: String,
}
impl Default for KeyboardConfig {
    fn default() -> Self {
        Self { apply: false, layouts: "us".into(), variants: String::new(), options: String::new() }
    }
}

/// Ikonice na radnoj površini (program `wavewm-desktop`).
#[derive(Debug, Deserialize, Clone, PartialEq)]
#[serde(default)]
pub struct DesktopConfig {
    pub icons: bool,
    /// "grid" = poravnate i zaključane, "free" = slobodno pomjeranje
    pub mode: String,
    /// Veličina ikonice u pikselima
    pub size: u32,
    /// Folder čiji se sadržaj prikazuje; prazno = ~/Desktop
    pub folder: String,
}
impl Default for DesktopConfig {
    fn default() -> Self {
        Self { icons: false, mode: "grid".into(), size: 64, folder: String::new() }
    }
}

#[derive(Debug, Deserialize, Clone, PartialEq)]
#[serde(default)]
pub struct WallpaperConfig {
    /// Putanja do slike (izvor "image"); prazno = ne mijenjaj pozadinu
    pub path: String,
    /// fill | center | max | scale | tile
    pub mode: String,
    /// "image" = jedna slika (`path`), "folder" = slike iz `folders`
    pub source: String,
    /// Folderi sa slikama; svaki folder i podfolder je kategorija
    pub folders: Vec<String>,
    /// Folderi iz `folders` koji su isključeni (ostaju na listi u postavkama, ali se slike iz njih ne biraju)
    pub folders_off: Vec<String>,
    /// Izabrana kategorija: putanja foldera (sa podfolderima); prazno = sve slike iz svih foldera
    pub category: String,
    /// "random" | "sequential"
    pub order: String,
    /// Promena slike na svakih N minuta; 0 = ne menja se sama (samo `wallpaper:next`)
    pub interval: u32,
    /// Različita slika na svakom monitoru (izvor "folder")
    pub per_monitor: bool,
    /// Boja ispod slike (center/max), #rrggbb
    pub color: String,
}
impl Default for WallpaperConfig {
    fn default() -> Self {
        Self {
            path: String::new(), mode: "fill".into(), source: "image".into(), folders: Vec::new(), folders_off: Vec::new(),
            category: String::new(), order: "random".into(), interval: 0, per_monitor: false,
            color: "#000000".into(),
        }
    }
}

/// `~` i `~/…` u putanji → `$HOME` (putanje iz postavki ili ručno upisane).
pub fn expand_home(p: &str) -> String {
    let home = std::env::var("HOME").unwrap_or_default();
    if p == "~" { return home; }
    match p.strip_prefix("~/") { Some(rest) => format!("{home}/{rest}"), None => p.to_string() }
}

impl WallpaperConfig {
    /// Da li WM uopšte postavlja pozadinu (inače je ne dira — npr. postavlja je neko drugi).
    pub fn is_set(&self) -> bool {
        if self.source == "folder" { !self.active_folders().is_empty() } else { !self.path.trim().is_empty() }
    }

    /// Uključeni folderi: `folders` bez praznih i bez onih iz `folders_off` (poređenje posle `~` i `/` na kraju).
    pub fn active_folders(&self) -> Vec<String> {
        let norm = |f: &str| expand_home(f.trim()).trim_end_matches('/').to_string();
        let off: Vec<String> = self.folders_off.iter().map(|f| norm(f)).collect();
        self.folders.iter().map(|f| f.trim()).filter(|f| !f.is_empty() && !off.contains(&norm(f)))
            .map(str::to_string).collect()
    }
}

#[derive(Debug, Deserialize, Clone, PartialEq)]
#[serde(default)]
pub struct FontConfig {
    /// Porodica fonta (naslovi prozora i GTK programi); prazno = iz teme
    pub family: String,
    /// Veličina u tačkama; 0 = iz teme
    pub size: f64,
    /// Primijeni postavke iscrtavanja fonta (fontconfig, Xft, GTK). Isključeno = sistem ostaje kako jeste.
    pub render: bool,
    pub antialias: bool,
    /// "none" | "slight" | "medium" | "full"
    pub hinting: String,
    /// "none" | "rgb" | "bgr" | "vrgb" | "vbgr"
    pub subpixel: String,
    /// "none" | "default" | "light"
    pub lcd_filter: String,
    /// DPI; 0 = ne diraj
    pub dpi: u32,
}

impl Default for FontConfig {
    fn default() -> Self {
        Self {
            family: String::new(),
            size: 0.0,
            render: false,
            antialias: true,
            hinting: "slight".into(),
            subpixel: "rgb".into(),
            lcd_filter: "default".into(),
            dpi: 0,
        }
    }
}

/// Ponašanje prozora iz postavki; nadjačava `[general]` iz config.toml. `None` = ne diraj.
#[derive(Debug, Deserialize, Clone, Default, PartialEq)]
#[serde(default)]
pub struct BehaviorConfig {
    pub focus_follows_mouse: Option<bool>,
    pub click_to_focus: Option<bool>,
    pub snap_on_drag: Option<bool>,
    /// false isključuje meni desnog klika (prazna komanda); true vraća podrazumevani ako je bio isključen
    pub root_menu: Option<bool>,
}

/// Tema ikona (GTK i program s ikonicama na radnoj površini).
#[derive(Debug, Deserialize, Clone, Default, PartialEq)]
#[serde(default)]
pub struct IconsConfig {
    /// Ime teme (npr. "Papirus"); prazno = sistemska
    pub theme: String,
}

#[derive(Debug, Deserialize, Clone, PartialEq)]
#[serde(default)]
pub struct MouseConfig {
    /// Brzina pokazivača, -1.0 .. 1.0 (libinput)
    pub speed: f64,
    pub natural_scroll: bool,
    pub left_handed: bool,
    pub tap_to_click: bool,
    /// Ako je false, brzina/prirodni scroll itd. se uopće ne primjenjuju
    pub apply: bool,
}
impl Default for MouseConfig {
    fn default() -> Self {
        Self { speed: 0.0, natural_scroll: false, left_handed: false, tap_to_click: true, apply: false }
    }
}

#[derive(Debug, Deserialize, Clone, Default, PartialEq)]
#[serde(default)]
pub struct CursorConfig {
    /// Ime Xcursor teme (npr. "Adwaita"); prazno = sistemska
    pub theme: String,
    /// Veličina kursora; 0 = sistemska
    pub size: u32,
}

impl Appearance {
    /// Čita appearance.toml; nedostajući ili loš fajl daje podrazumijevane postavke.
    pub fn load_from(path: &std::path::Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(text) => toml::from_str(&text).unwrap_or_else(|e| {
                log::warn!("appearance.toml is not valid ({}): {}", path.display(), e);
                Self::default()
            }),
            Err(_) => Self::default(),
        }
    }

    pub fn path() -> PathBuf {
        dirs::home_dir().unwrap_or_default().join(".config/wavewm/appearance.toml")
    }
}

// ── Provjera konfiguracije (`wavewm --check-config`) ─────────────────────────

/// Rezultat provjere config.toml i appearance.toml; ne piše ništa na disk.
#[derive(Debug, Default)]
pub struct ConfigCheck {
    pub config_path:     PathBuf,
    pub appearance_path: PathBuf,
    /// Konfiguracija kakvu bi WM stvarno koristio (config.toml + appearance.toml preko njega)
    pub config:          Option<WmConfig>,
    /// Greške: WM bi te postavke odbacio (npr. nevažeći TOML)
    pub errors:          Vec<String>,
    /// Upozorenja: radi, ali verovatno nije ono što si hteo (nepoznat odeljak, nema slike…)
    pub warnings:        Vec<String>,
    /// Informacije (fajl ne postoji, pa važe podrazumevane vrednosti)
    pub notes:           Vec<String>,
}

const CONFIG_SECTIONS: &[&str] = &["general", "workspaces", "keybinds", "autostart", "theme"];
const APPEARANCE_SECTIONS: &[&str] = &[
    "theme", "wallpaper", "font", "icons", "behavior", "workspaces", "windows", "toolkit",
    "mouse", "cursor", "keyboard", "desktop", "autostart", "shortcuts", "rules", "menu", "screenshot",
    "notifications", "weather", "widgets", "apps", "polkit", "screen",
];
const WALLPAPER_MODES: &[&str] = &["fill", "center", "max", "scale", "tile"];

/// Nepoznati odeljci na vrhu TOML-a (serde ih tiho preskoči, pa se greške u kucanju ne vide).
fn unknown_sections(text: &str, known: &[&str]) -> Vec<String> {
    match text.parse::<toml::Table>() {
        Ok(t) => t.keys().filter(|k| !known.contains(&k.as_str())).cloned().collect(),
        Err(_) => Vec::new(),
    }
}

/// Nepoznati ključevi u `[[rules]]` (npr. `workspce`): serde ih preskoči i pravilo tiho ne radi ono što treba.
fn unknown_rule_keys(text: &str) -> Vec<String> {
    let Ok(t) = text.parse::<toml::Table>() else { return Vec::new() };
    let Some(toml::Value::Array(rules)) = t.get("rules") else { return Vec::new() };
    let mut out = Vec::new();
    for (i, r) in rules.iter().enumerate() {
        if let toml::Value::Table(tab) = r {
            for k in tab.keys().filter(|k| !RULE_KEYS.contains(&k.as_str())) {
                out.push(format!("rule {}: unknown key '{}' is ignored", i + 1, k));
            }
        }
    }
    out
}

/// Pravila koja ne rade ono što autor očekuje (bez uslova, radni prostor van opsega, ništa ne menjaju).
fn rule_warnings(rules: &[Rule], workspaces: usize) -> Vec<String> {
    let mut out = Vec::new();
    for (i, r) in rules.iter().enumerate() {
        let n = i + 1;
        if !r.has_condition() {
            out.push(format!("rule {}: has neither `class` nor `title`, so it never applies", n));
        }
        if let Some(w) = r.workspace {
            if w == 0 || w as usize > workspaces {
                out.push(format!("rule {}: workspace {} does not exist (there are {}), the rule ignores it", n, w, workspaces));
            }
        }
        if (r.width == 0) != (r.height == 0) {
            out.push(format!("rule {}: the size applies only when both `width` and `height` are set", n));
        }
        let nothing = r.workspace.is_none() && r.width == 0 && r.height == 0 && r.above.is_none()
            && r.sticky.is_none() && r.titlebar.is_none() && r.maximized.is_none() && r.skip_taskbar.is_none();
        if r.has_condition() && nothing {
            out.push(format!("rule {}: changes nothing", n));
        }
    }
    out
}

/// Provjeri fajlove na podrazumijevanim putanjama.
pub fn check_files() -> ConfigCheck {
    check_paths(&ConfigLoader::config_path(), &Appearance::path())
}

/// Provjeri zadate fajlove. Nedostajući fajl nije greška (WM ga napravi / koristi podrazumijevano).
pub fn check_paths(config_path: &std::path::Path, appearance_path: &std::path::Path) -> ConfigCheck {
    let mut r = ConfigCheck {
        config_path: config_path.to_path_buf(),
        appearance_path: appearance_path.to_path_buf(),
        ..Default::default()
    };

    // config.toml
    let mut config: Option<WmConfig> = None;
    match std::fs::read_to_string(config_path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            r.notes.push(format!("{} does not exist — the WM will create it with default values", config_path.display()));
            config = Some(WmConfig::default());
        }
        Err(e) => r.errors.push(format!("{}: cannot read: {}", config_path.display(), e)),
        Ok(text) => {
            for k in unknown_sections(&text, CONFIG_SECTIONS) {
                r.warnings.push(format!("config.toml: unknown section [{}] is ignored", k));
            }
            match toml::from_str::<WmConfig>(&text) {
                Ok(mut c) => { c.normalize_keybinds(); config = Some(c); }
                Err(e) => r.errors.push(format!("config.toml is not valid:\n{}", indent(&e.to_string()))),
            }
        }
    }

    // appearance.toml: WM pri lošem fajlu tiho koristi podrazumevane, pa ovde to prijavljujemo
    let mut appearance = Appearance::default();
    match std::fs::read_to_string(appearance_path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            r.notes.push(format!("{} does not exist — default appearance settings apply", appearance_path.display()));
        }
        Err(e) => r.errors.push(format!("{}: cannot read: {}", appearance_path.display(), e)),
        Ok(text) => {
            for k in unknown_sections(&text, APPEARANCE_SECTIONS) {
                r.warnings.push(format!("appearance.toml: unknown section [{}] is ignored", k));
            }
            for w in unknown_rule_keys(&text) { r.warnings.push(w); }
            match toml::from_str::<Appearance>(&text) {
                Ok(a) => appearance = a,
                Err(e) => r.errors.push(format!(
                    "appearance.toml is not valid (the WM would use default appearance settings):\n{}",
                    indent(&e.to_string()))),
            }
        }
    }

    // vrednosti
    let wp = &appearance.wallpaper;
    if wp.source != "folder" && !wp.path.trim().is_empty() && !std::path::Path::new(&expand_home(wp.path.trim())).is_file() {
        r.warnings.push(format!("wallpaper: picture '{}' does not exist", wp.path.trim()));
    }
    if !WALLPAPER_MODES.contains(&wp.mode.as_str()) {
        r.warnings.push(format!("wallpaper: unknown mode '{}' (valid: {})", wp.mode, WALLPAPER_MODES.join(", ")));
    }
    let sc = &appearance.screen;
    if sc.saver_after > 0 && sc.saver_command.trim().is_empty() {
        r.warnings.push("screen: saver_after is set but saver_command is empty — the screensaver will not start".into());
    }
    if !matches!(wp.source.as_str(), "image" | "folder") {
        r.warnings.push(format!("wallpaper: unknown source '{}' (valid: image, folder)", wp.source));
    }
    if !matches!(wp.order.as_str(), "random" | "sequential") {
        r.warnings.push(format!("wallpaper: unknown order '{}' (valid: random, sequential)", wp.order));
    }
    if wp.source == "folder" {
        if wp.folders.iter().all(|f| f.trim().is_empty()) {
            r.warnings.push("wallpaper: the source is \"folder\" but no folder is set".into());
        } else if wp.active_folders().is_empty() {
            r.warnings.push("wallpaper: every folder is switched off (folders_off) — the WM leaves the background alone".into());
        }
        for f in wp.folders.iter().map(|f| f.trim()).filter(|f| !f.is_empty()) {
            if !std::path::Path::new(&expand_home(f)).is_dir() {
                r.warnings.push(format!("wallpaper: folder '{}' does not exist", f));
            }
        }
    }
    if appearance.workspaces.count as usize > MAX_WORKSPACES {
        r.warnings.push(format!("workspaces: {} is more than the maximum ({}), using {}",
            appearance.workspaces.count, MAX_WORKSPACES, MAX_WORKSPACES));
    }
    if let Some(c) = config.as_mut() {
        if c.workspaces.count as usize > MAX_WORKSPACES {
            r.warnings.push(format!("config.toml: [workspaces] count = {} is more than the maximum ({})",
                c.workspaces.count, MAX_WORKSPACES));
        }
        c.appearance = appearance;
        c.overlay_appearance();
        let n = (c.workspaces.count as usize).clamp(1, MAX_WORKSPACES);
        for w in rule_warnings(&c.appearance.rules, n) { r.warnings.push(w); }
    }
    r.config = config;
    r
}

fn indent(s: &str) -> String {
    s.trim_end().lines().map(|l| format!("    {}", l)).collect::<Vec<_>>().join("\n")
}

// ── Config loader ─────────────────────────────────────────────────────────────

pub struct ConfigLoader {
    pub config: WmConfig,
    pub path:   PathBuf,
}

impl ConfigLoader {
    /// Učitaj config. Ako ne postoji, napravi default i snimi.
    pub fn load() -> Result<Self> {
        let path = Self::config_path();

        if !path.exists() {
            log::info!("No config — creating the default: {}", path.display());
            let mut loader = Self {
                config: WmConfig::default(),
                path: path.clone(),
            };
            loader.save()?;
            loader.config.apply_appearance();
            return Ok(loader);
        }

        let content = std::fs::read_to_string(&path)
            .with_context(|| format!("cannot read {}", path.display()))?;

        let mut config: WmConfig = toml::from_str(&content)
            .with_context(|| format!("TOML error in {}", path.display()))?;
        config.normalize_keybinds();
        config.apply_appearance();

        log::info!(
            "Config loaded from {} ({} keybinds, {} autostart)",
            path.display(),
            config.keybinds.len(),
            config.autostart.apps.len(),
        );

        Ok(Self { config, path })
    }

    pub fn save(&self) -> Result<()> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let content = toml::to_string_pretty(&self.config)
            .context("Serijalizacija config-a")?;
        std::fs::write(&self.path, content)
            .with_context(|| format!("Ne mogu pisati {}", self.path.display()))?;
        Ok(())
    }

    pub fn config_path() -> PathBuf {
        dirs::home_dir()
            .unwrap_or_default()
            .join(".config/wavewm/config.toml")
    }
}

impl WmConfig {
    /// Prečice iz fajla: bez `[keybinds]` (ili prazno) vrijede podrazumijevane; vrijednost
    /// `"none"` (ili prazan string) isključuje prečicu. Ako nijedna prečica ne izlazi iz
    /// sesije, dodaje se Super+Shift+Q, osim ako je ta kombinacija već zauzeta.
    pub fn normalize_keybinds(&mut self) {
        if self.keybinds.is_empty() {
            log::info!("Config has no [keybinds] — using the default shortcuts");
            self.keybinds = Self::default_keybinds();
        }
        self.keybinds.retain(|_, v| {
            let v = v.trim();
            !v.is_empty() && !v.eq_ignore_ascii_case("none")
        });
        ensure_quit(&mut self.keybinds);
    }

    /// Prečice koje WM stvarno hvata: `[keybinds]` iz config.toml pa preko njih `[shortcuts]` iz
    /// appearance.toml. Ključevi su u kanonskom obliku, pa se "Win+B" i "super+b" ne mogu sukobiti.
    /// `"none"` ili prazna vrijednost isključuje prečicu (i podrazumevanu).
    pub fn effective_keybinds(&self) -> HashMap<String, String> {
        let mut out: HashMap<String, String> = HashMap::new();
        // determinističan redosled kad config.toml sam sadrži dva zapisa iste kombinacije
        let mut base: Vec<_> = self.keybinds.iter().collect();
        base.sort();
        for (k, v) in base {
            let combo = canonical_combo(k);
            let v = legacy_default_app(&combo, v.trim()).unwrap_or(v.trim());
            out.insert(combo, v.to_string());
        }
        for (combo, action) in Self::feature_defaults() {
            out.entry(canonical_combo(combo)).or_insert_with(|| action.to_string());
        }
        let mut over: Vec<_> = self.appearance.shortcuts.iter().collect();
        over.sort();
        for (k, v) in over {
            out.insert(canonical_combo(k), v.trim().to_string());
        }
        out.retain(|_, v| !v.is_empty() && !v.eq_ignore_ascii_case("none"));
        ensure_quit(&mut out);
        out
    }

    /// Prečice za funkcije dodate nakon prvih verzija. Važe i kad stariji `config.toml` ima svoju
    /// listu `[keybinds]` (koja inače u potpunosti zamjenjuje podrazumijevane), osim ako je
    /// kombinacija u njemu već zauzeta ili isključena sa `"none"`.
    pub fn feature_defaults() -> [(&'static str, &'static str); 17] {
        [
            // rterm: tvoj terminal; F12 = padajući (quake) prozor, rterm ga sam otvara/sklanja
            ("super+t", "exec:rterm"),
            ("f12", "exec:rterm --dropdown"),
            ("super+s", "sticky"),
            ("super+left", "snap:left"),
            ("super+right", "snap:right"),
            ("super+up", "snap:up"),
            ("super+down", "snap:down"),
            ("ctrl+alt+right", "workspace:next"),
            ("ctrl+alt+left", "workspace:prev"),
            ("print", "screenshot:dialog"),
            ("alt+print", "screenshot:window"),
            ("shift+print", "screenshot:area"),
            ("ctrl+print", "record:full"),
            ("alt+grave", "switcher_app"),
            ("alt+f4", "close"),
            ("super+d", "show_desktop"),
            ("super+l", "lock"),
        ]
    }

    pub fn default_keybinds() -> HashMap<String, String> {
        let mut keybinds = HashMap::new();
        // Defaults koji se pišu u config.toml pri prvom pokretanju
        keybinds.insert("super+return".into(),  "app:terminal".into());
        keybinds.insert("super+w".into(),        "app:browser".into());
        keybinds.insert("super+a".into(),        "exec:pavucontrol".into());
        keybinds.insert("super+e".into(),        "app:files".into());
        keybinds.insert("alt+f2".into(),         "runner".into());
        keybinds.insert("alt+tab".into(),        "switcher".into());
        keybinds.insert("super+1".into(),        "workspace:1".into());
        keybinds.insert("super+2".into(),        "workspace:2".into());
        keybinds.insert("super+3".into(),        "workspace:3".into());
        keybinds.insert("super+4".into(),        "workspace:4".into());
        keybinds.insert("super+q".into(),        "close".into());
        keybinds.insert("super+f".into(),        "fullscreen".into());
        keybinds.insert("super+h".into(),        "minimize".into());
        // izlaz iz sesije (logout)
        keybinds.insert("super+shift+q".into(),  "quit".into());
        // premještanje fokusiranog prozora na workspace
        for n in 1..=4 {
            keybinds.insert(format!("super+shift+{n}"), format!("moveto:{n}"));
        }
        for (combo, action) in Self::feature_defaults() {
            keybinds.insert(combo.into(), action.into());
        }
        // multimedijalne tipke (pactl radi i sa pipewire-pulse; brightnessctl je opcionalan)
        keybinds.insert("XF86AudioRaiseVolume".into(), "exec:pactl set-sink-volume @DEFAULT_SINK@ +5%".into());
        keybinds.insert("XF86AudioLowerVolume".into(), "exec:pactl set-sink-volume @DEFAULT_SINK@ -5%".into());
        keybinds.insert("XF86AudioMute".into(),        "exec:pactl set-sink-mute @DEFAULT_SINK@ toggle".into());
        keybinds.insert("XF86MonBrightnessUp".into(),  "exec:brightnessctl set +10%".into());
        keybinds.insert("XF86MonBrightnessDown".into(), "exec:brightnessctl set 10%-".into());
        keybinds
    }
}

/// Sigurnosna mreža: bar jedna prečica mora izlaziti iz sesije (osim ako je super+shift+q zauzet).
fn ensure_quit(map: &mut HashMap<String, String>) {
    let has_quit = map.values().any(|v| v.trim() == "quit");
    if !has_quit && !map.contains_key("super+shift+q") {
        log::warn!("No shortcut quits the session — adding super+shift+q = quit");
        map.insert("super+shift+q".into(), "quit".into());
    }
}

/// Kanonski oblik kombinacije: mala slova, aliasi svedeni na jedan ("win"/"mod4" → "super",
/// "mod1" → "alt", "control" → "ctrl"), modifikatori u stalnom redosledu super, ctrl, alt, shift,
/// bez duplikata i razmaka. "Shift+Win+B" i "super+shift+b" daju isti rezultat.
/// Stari `config.toml` (pravi ga WM pri prvom pokretanju) ima fiksne programe za Super+Enter, Super+W
/// i Super+E. Tačno te stare vrijednosti prate podrazumijevane programe iz postavki; svaka druga
/// komanda koju je korisnik upisao ostaje.
pub fn legacy_default_app(canonical: &str, action: &str) -> Option<&'static str> {
    const LEGACY: [(&str, &str, &str); 3] = [
        ("super+return", "exec:alacritty", "app:terminal"),
        ("super+w", "exec:firefox", "app:browser"),
        ("super+e", "exec:thunar", "app:files"),
    ];
    LEGACY.iter()
        .find(|(c, old, _)| canonical_combo(c) == canonical && action == *old)
        .map(|(_, _, new)| *new)
}

pub fn canonical_combo(combo: &str) -> String {
    let lower = combo.trim().to_lowercase();
    let mut parts: Vec<&str> = lower.split('+').map(str::trim).collect();
    // „+" kao taster ("super++") ostaje razlikovan: poslednji deo je prazan, a pre njega je plus
    let key = match parts.pop() {
        Some("") => "+",
        Some(k) => k,
        None => "",
    };
    let mut mods = [false; 4]; // super, ctrl, alt, shift
    let mut unknown: Vec<&str> = Vec::new();
    for p in parts.into_iter().filter(|p| !p.is_empty()) {
        match p {
            "super" | "win" | "mod4" | "meta" => mods[0] = true,
            "ctrl" | "control" => mods[1] = true,
            "alt" | "mod1" => mods[2] = true,
            "shift" => mods[3] = true,
            other => unknown.push(other),
        }
    }
    let mut out: Vec<&str> = Vec::new();
    for (on, name) in mods.iter().zip(["super", "ctrl", "alt", "shift"]) {
        if *on { out.push(name); }
    }
    out.extend(unknown);
    out.push(key);
    out.join("+")
}

// Default impl za WmConfig (potrebno za serde)
impl Default for WmConfig {
    fn default() -> Self {
        let keybinds = Self::default_keybinds();

        Self {
            general:    GeneralConfig::default(),
            workspaces: WorkspacesConfig::default(),
            keybinds,
            autostart:  AutostartConfig {
                // obavještenja: wavewm-notify (pokreće ga WM, [notifications] u appearance.toml)
                apps: vec![
                    "picom".into(),
                    "nm-applet".into(),
                    // WavePanel (C++/Qt6) je zamijenio stari Python LinuxPanel
                    "wavepanel-qt".into(),
                ],
            },
            theme:      ThemeConfig::default(),
            appearance: Appearance::default(),
        }
    }
}

// Serde serialize za snimanje defaulta
impl WmConfig {
    /// Učitaj appearance.toml i primijeni ono što mijenja ostatak konfiguracije (ime teme).
    pub fn apply_appearance(&mut self) {
        self.appearance = Appearance::load_from(&Appearance::path());
        self.overlay_appearance();
    }

    /// Primijeni već učitan `appearance` preko ostatka konfiguracije (tema, ponašanje prozora).
    /// Imena radnih prostora: tačno `count` (1..=10) komada; kratka lista se dopunjava brojevima,
    /// prazna imena postaju brojevi. Bez `count` važi dužina liste imena (najmanje 4, kao ranije).
    pub fn workspace_names(&self) -> Vec<String> {
        let count = if self.workspaces.count > 0 {
            self.workspaces.count as usize
        } else {
            self.workspaces.names.len().max(4)
        }.clamp(1, MAX_WORKSPACES);
        (0..count).map(|i| {
            self.workspaces.names.get(i).map(|n| n.trim()).filter(|n| !n.is_empty())
                .map(str::to_string).unwrap_or_else(|| (i + 1).to_string())
        }).collect()
    }

    pub fn overlay_appearance(&mut self) {
        if let Some(name) = self.appearance.theme.clone().filter(|n| !n.trim().is_empty()) {
            self.theme.name = name;
        }
        let w = self.appearance.workspaces.clone();
        if w.count > 0 { self.workspaces.count = w.count; }
        if !w.names.is_empty() { self.workspaces.names = w.names; }
        let b = self.appearance.behavior.clone();
        if let Some(v) = b.focus_follows_mouse { self.general.focus_follows_mouse = v; }
        if let Some(v) = b.click_to_focus { self.general.click_to_focus = v; }
        if let Some(v) = b.snap_on_drag { self.general.snap_on_drag = v; }
        match b.root_menu {
            Some(false) => self.general.root_menu_command.clear(),
            Some(true) if self.general.root_menu_command.trim().is_empty() => {
                self.general.root_menu_command = GeneralConfig::default().root_menu_command;
            }
            _ => {}
        }
    }
}

impl serde::Serialize for WmConfig {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut st = s.serialize_struct("WmConfig", 5)?;
        st.serialize_field("general",    &self.general)?;
        st.serialize_field("workspaces", &self.workspaces)?;
        st.serialize_field("keybinds",   &self.keybinds)?;
        st.serialize_field("autostart",  &self.autostart)?;
        st.serialize_field("theme",      &self.theme)?;
        st.end()
    }
}

// Ručni Serialize za pod-strukture
impl serde::Serialize for GeneralConfig {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut st = s.serialize_struct("GeneralConfig", 4)?;
        st.serialize_field("focus_follows_mouse", &self.focus_follows_mouse)?;
        st.serialize_field("click_to_focus",      &self.click_to_focus)?;
        st.serialize_field("snap_on_drag",        &self.snap_on_drag)?;
        st.serialize_field("root_menu_command",   &self.root_menu_command)?;
        st.end()
    }
}

impl serde::Serialize for WorkspacesConfig {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut st = s.serialize_struct("WorkspacesConfig", 2)?;
        st.serialize_field("count", &self.count)?;
        st.serialize_field("names", &self.names)?;
        st.end()
    }
}

impl serde::Serialize for AutostartConfig {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut st = s.serialize_struct("AutostartConfig", 1)?;
        st.serialize_field("apps", &self.apps)?;
        st.end()
    }
}

impl serde::Serialize for ThemeConfig {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut st = s.serialize_struct("ThemeConfig", 1)?;
        st.serialize_field("name", &self.name)?;
        st.end()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(toml_src: &str) -> WmConfig {
        let mut c: WmConfig = toml::from_str(toml_src).unwrap();
        c.normalize_keybinds();
        c
    }

    #[test]
    fn config_without_keybinds_gets_defaults() {
        let c = parse("[theme]\nname = \"dark\"\n");
        assert_eq!(c.keybinds.get("alt+tab").map(String::as_str), Some("switcher"));
        assert_eq!(c.keybinds.get("super+shift+q").map(String::as_str), Some("quit"));
        assert!(c.keybinds.contains_key("XF86AudioMute"));
    }

    #[test]
    fn own_keybinds_are_kept_and_not_merged_with_defaults() {
        let c = parse("[keybinds]\n\"super+x\" = \"exec:xterm\"\n");
        assert_eq!(c.keybinds.get("super+x").map(String::as_str), Some("exec:xterm"));
        assert!(!c.keybinds.contains_key("alt+tab"), "korisnik je namjerno sam odabrao prečice");
    }

    #[test]
    fn emergency_exit_is_added_only_when_missing_and_free() {
        let c = parse("[keybinds]\n\"super+x\" = \"exec:xterm\"\n");
        assert_eq!(c.keybinds.get("super+shift+q").map(String::as_str), Some("quit"));
        // već ima quit na drugoj kombinaciji: ne dodaje se druga
        let c = parse("[keybinds]\n\"ctrl+alt+delete\" = \"quit\"\n");
        assert!(!c.keybinds.contains_key("super+shift+q"));
        // kombinacija je zauzeta drugom akcijom: ne prepisuje se
        let c = parse("[keybinds]\n\"super+shift+q\" = \"close\"\n");
        assert_eq!(c.keybinds.get("super+shift+q").map(String::as_str), Some("close"));
    }

    #[test]
    fn none_disables_a_keybind() {
        let c = parse("[keybinds]\n\"super+q\" = \"none\"\n\"super+x\" = \"exec:a\"\n");
        assert!(!c.keybinds.contains_key("super+q"));
    }

    #[test]
    fn default_config_roundtrips_through_toml() {
        let c = WmConfig::default();
        let text = toml::to_string_pretty(&c).unwrap();
        let back: WmConfig = toml::from_str(&text).unwrap();
        assert_eq!(back.keybinds, c.keybinds);
        assert_eq!(back.autostart.apps, c.autostart.apps);
    }
}

#[cfg(test)]
mod appearance_tests {
    use super::*;

    #[test]
    fn appearance_defaults_dont_touch_anything() {
        let a: Appearance = toml::from_str("").unwrap();
        assert!(a.theme.is_none());
        assert_eq!(a.wallpaper.path, "");
        assert_eq!(a.wallpaper.mode, "fill");
        assert!(!a.mouse.apply);
        assert_eq!(a.font.size, 0.0);
    }

    #[test]
    fn appearance_parses_menu_and_screenshot() {
        let a: Appearance = toml::from_str("[menu]\nitems = [\"Terminal|alacritty\", \"-\"]\n[screenshot]\ndir = \"~/Slike\"\ndelay = 3\ncopy = true\nnotify = false\nfps = 15\n").unwrap();
        assert_eq!(a.menu.items, vec!["Terminal|alacritty", "-"]);
        assert_eq!((a.screenshot.dir.as_str(), a.screenshot.delay, a.screenshot.copy, a.screenshot.notify, a.screenshot.fps), ("~/Slike", 3, true, false, 15));
        let d: Appearance = toml::from_str("").unwrap();
        assert!(d.menu.items.is_empty());
        assert!(d.screenshot.notify && d.screenshot.fps == 30 && d.screenshot.delay == 0);
        assert_eq!(d.notifications, NotificationsConfig::default());
        assert!(d.notifications.enabled && d.notifications.timeout == 6 && d.notifications.position == "bottom-right");
        let n: Appearance = toml::from_str("[notifications]\nenabled = false\nposition = \"bottom-left\"\ndnd = true\n").unwrap();
        assert!(!n.notifications.enabled && n.notifications.dnd && n.notifications.max_visible == 5);
        assert!(unknown_sections("[notifications]\ndnd = true\n", APPEARANCE_SECTIONS).is_empty());
    }

    #[test]
    fn appearance_parses_full_file() {
        let a: Appearance = toml::from_str(r##"
theme = "dracula"
[wallpaper]
path = "/home/a/slika.jpg"
mode = "center"
[font]
family = "Inter"
size = 11.0
[mouse]
apply = true
speed = -0.4
natural_scroll = true
[cursor]
theme = "Adwaita"
size = 32
"##).unwrap();
        assert_eq!(a.theme.as_deref(), Some("dracula"));
        assert_eq!(a.wallpaper.mode, "center");
        assert_eq!(a.mouse.speed, -0.4);
        assert!(a.mouse.natural_scroll && a.mouse.apply);
        assert_eq!(a.cursor.size, 32);
    }

    #[test]
    fn broken_appearance_file_falls_back() {
        let dir = std::env::temp_dir().join(format!("wmcfg-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("appearance.toml");
        std::fs::write(&p, "[mouse\nbroken").unwrap();
        assert_eq!(Appearance::load_from(&p), Appearance::default());
        assert_eq!(Appearance::load_from(&dir.join("nema.toml")), Appearance::default());
    }

    #[test]
    fn old_config_with_removed_options_still_loads() {
        // [layout], border_gap i warp_cursor su uklonjeni (nisu imali efekta); stari config.toml mora da se učita
        let cfg: WmConfig = toml::from_str(
            "[general]\nfocus_follows_mouse = false\nwarp_cursor = true\nborder_gap = 3\n[layout]\ndefault_layout = \"tiling\"\ngap = 8\nmaster_ratio = 0.5\n",
        ).unwrap();
        assert!(!cfg.general.focus_follows_mouse);
    }

    #[test]
    fn feature_defaults_fill_in_old_config_but_respect_it() {
        let cfg = WmConfig {
            keybinds: HashMap::from([
            ("super+q".to_string(), "close".to_string()),
            ("Win+Left".to_string(), "exec:xterm".to_string()),     // zauzeto: ne gazi se
            ("super+up".to_string(), "none".to_string()),            // namjerno isključeno
            ("super+shift+q".to_string(), "quit".to_string()),
                ]),
            ..WmConfig::default()
        };
        let eff = cfg.effective_keybinds();
        assert_eq!(eff.get("super+left").map(String::as_str), Some("exec:xterm"));
        assert!(!eff.contains_key("super+up"));
        assert_eq!(eff.get("super+right").map(String::as_str), Some("snap:right"));
        assert_eq!(eff.get("ctrl+alt+right").map(String::as_str), Some("workspace:next"));
        assert_eq!(eff.get("super+s").map(String::as_str), Some("sticky"));
    }

    #[test]
    fn workspace_names_follow_count_and_pad() {
        let mut cfg = WmConfig::default();
        assert_eq!(cfg.workspace_names(), vec!["Dev", "Web", "Media", "Chat"]);
        cfg.appearance.workspaces = WorkspacesOverride { count: 6, names: vec!["Kod".into(), " ".into()] };
        cfg.overlay_appearance();
        assert_eq!(cfg.workspace_names(), vec!["Kod", "2", "3", "4", "5", "6"]);
        cfg.appearance.workspaces.count = 2;
        cfg.overlay_appearance();
        assert_eq!(cfg.workspace_names(), vec!["Kod", "2"]);
        cfg.appearance.workspaces.count = 99;
        cfg.overlay_appearance();
        assert_eq!(cfg.workspace_names().len(), MAX_WORKSPACES);
    }

    #[test]
    fn workspace_names_without_count_keep_old_minimum() {
        let mut cfg = WmConfig::default();
        cfg.workspaces.count = 0;
        cfg.workspaces.names = vec!["A".into()];
        assert_eq!(cfg.workspace_names(), vec!["A", "2", "3", "4"]);
    }

    #[test]
    fn windows_and_toolkit_sections_parse() {
        let a: Appearance = toml::from_str(
            "[windows]\ntitlebar_height = 40\nborder_width = 2\n[toolkit]\nqt_platform_theme = \"qt6ct\"\nxsettings = false\n[workspaces]\ncount = 3\nnames = [\"a\",\"b\"]\n").unwrap();
        assert_eq!(a.windows.titlebar_height, 40);
        assert_eq!(a.windows.border_width, Some(2));
        assert_eq!(a.toolkit.qt_platform_theme, "qt6ct");
        assert!(!a.toolkit.xsettings && a.toolkit.qt_sync);
        assert_eq!(a.workspaces.count, 3);
        let d = Appearance::default();
        assert!(d.toolkit.xsettings);
        assert_eq!(d.windows.border_width, None);
    }

    #[test]
    fn behavior_overlay_overrides_general() {
        let mut cfg = WmConfig::default();
        cfg.general.focus_follows_mouse = true;
        cfg.appearance.behavior = BehaviorConfig {
            focus_follows_mouse: Some(false), click_to_focus: None, snap_on_drag: Some(false), root_menu: Some(false),
        };
        cfg.overlay_appearance();
        assert!(!cfg.general.focus_follows_mouse);
        assert!(cfg.general.click_to_focus);              // None ne dira
        assert!(!cfg.general.snap_on_drag);
        assert!(cfg.general.root_menu_command.is_empty());
        cfg.appearance.behavior.root_menu = Some(true);
        cfg.overlay_appearance();
        assert_eq!(cfg.general.root_menu_command, "wavewm-menu");   // vraća podrazumevani
    }

    #[test]
    fn default_keybinds_count_is_stable() {
        // isti broj proverava settings/tests (defaultBindingsMatchRustCount): lista u Qt aplikaciji
        // mora da prati ovu; ako se menja jedna, menja se i druga
        assert_eq!(WmConfig::default_keybinds().len(), 40);
    }

    #[test]
    fn canonical_combo_unifies_spellings() {
        assert_eq!(canonical_combo("Win+B"), "super+b");
        assert_eq!(canonical_combo("super+b"), "super+b");
        assert_eq!(canonical_combo("Shift+Mod4+B"), "super+shift+b");
        assert_eq!(canonical_combo(" alt + Control + F2 "), "ctrl+alt+f2");
        assert_eq!(canonical_combo("ctrl+ctrl+alt+x"), "ctrl+alt+x");   // duplikat modifikatora
        assert_eq!(canonical_combo("XF86AudioMute"), "xf86audiomute");
        assert_eq!(canonical_combo("super++"), "super++");
    }

    #[test]
    fn shortcuts_override_defaults_and_can_disable() {
        let mut c = WmConfig::default();
        // sukob: super+f je podrazumevano fullscreen; korisnik ga stavlja na menadžer fajlova
        c.appearance.shortcuts.insert("Win+F".into(), "exec:thunar".into());
        c.appearance.shortcuts.insert("super+b".into(), "exec:firefox".into());
        c.appearance.shortcuts.insert("super+h".into(), "none".into());      // isključi podrazumevanu
        let e = c.effective_keybinds();
        assert_eq!(e.get("super+f").map(String::as_str), Some("exec:thunar"));   // nadjačano
        assert_eq!(e.get("super+b").map(String::as_str), Some("exec:firefox"));
        assert!(!e.contains_key("super+h"));                                     // isključeno
        assert_eq!(e.get("super+q").map(String::as_str), Some("close"));         // ostalo netaknuto
        // config.toml nije izmenjen (nadjačavanje je samo sloj)
        assert_eq!(c.keybinds.get("super+f").map(String::as_str), Some("fullscreen"));
    }

    #[test]
    fn old_fixed_programs_follow_default_apps() {
        let mut c = WmConfig::default();
        c.keybinds.insert("super+Return".into(), "exec:alacritty".into());
        c.keybinds.insert("super+w".into(), "exec:firefox".into());
        c.keybinds.insert("super+e".into(), "exec:nemo".into());            // korisnikov izbor ostaje
        let e = c.effective_keybinds();
        assert_eq!(e.get(&canonical_combo("super+return")).map(String::as_str), Some("app:terminal"));
        assert_eq!(e.get(&canonical_combo("super+w")).map(String::as_str), Some("app:browser"));
        assert_eq!(e.get(&canonical_combo("super+e")).map(String::as_str), Some("exec:nemo"));
        let a: Appearance = toml::from_str("[apps]\nterminal = \"kitty.desktop\"\n").unwrap();
        assert_eq!(a.apps.terminal, "kitty.desktop");
    }

    #[test]
    fn effective_keybinds_never_lose_the_way_out() {
        let mut c = WmConfig::default();
        c.appearance.shortcuts.insert("super+shift+q".into(), "none".into());
        let e = c.effective_keybinds();
        // quit je uklonjen, pa se sigurnosna prečica vraća
        assert!(e.values().any(|v| v == "quit"));
    }

    #[test]
    fn appearance_new_sections() {
        let a: Appearance = toml::from_str(r##"
[autostart]
apps = ["nm-applet", "sh -c 'a, b'"]
[keyboard]
apply = true
layouts = "us,rs"
variants = ",latin"
options = "grp:alt_shift_toggle"
[desktop]
icons = true
mode = "free"
size = 48
[shortcuts]
"super+b" = "exec:firefox"
"super+f" = "exec:thunar"
"##).unwrap();
        assert_eq!(a.shortcuts.get("super+b").map(String::as_str), Some("exec:firefox"));
        assert_eq!(a.shortcuts.len(), 2);
        assert_eq!(a.autostart.apps, vec!["nm-applet", "sh -c 'a, b'"]);
        assert!(a.keyboard.apply);
        assert_eq!(a.keyboard.layouts, "us,rs");
        assert_eq!(a.keyboard.variants, ",latin");
        assert!(a.desktop.icons);
        assert_eq!(a.desktop.mode, "free");
        assert_eq!(a.desktop.size, 48);
        let d = Appearance::default();
        assert!(!d.keyboard.apply && !d.desktop.icons && d.autostart.apps.is_empty());
    }

    #[test]
    fn check_paths_missing_files_are_notes_not_errors() {
        let dir = std::env::temp_dir().join(format!("wmcheck-missing-{}", std::process::id()));
        let r = check_paths(&dir.join("config.toml"), &dir.join("appearance.toml"));
        assert!(r.errors.is_empty());
        assert_eq!(r.notes.len(), 2);
        assert!(r.config.is_some());
    }

    #[test]
    fn check_paths_reports_broken_toml_with_location() {
        let dir = std::env::temp_dir().join(format!("wmcheck-broken-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("config.toml"), "[general\nfocus_follows_mouse = true\n").unwrap();
        std::fs::write(dir.join("appearance.toml"), "[windows]\ntitlebar_height = \"velika\"\n").unwrap();
        let r = check_paths(&dir.join("config.toml"), &dir.join("appearance.toml"));
        assert_eq!(r.errors.len(), 2, "{:?}", r.errors);
        assert!(r.errors[0].contains("config.toml") && r.errors[0].contains("line 1"), "{}", r.errors[0]);
        assert!(r.errors[1].contains("appearance.toml"));
        assert!(r.config.is_none());     // loš config.toml: nema upotrebljive konfiguracije
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn check_paths_warns_about_typos_and_missing_wallpaper() {
        let dir = std::env::temp_dir().join(format!("wmcheck-warn-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("config.toml"), "[genral]\nx = 1\n[workspaces]\ncount = 40\n").unwrap();
        std::fs::write(dir.join("appearance.toml"),
            "[wallpaper]\npath = \"/nema/slike.png\"\nmode = \"stretch\"\n[windos]\na = 1\n").unwrap();
        let r = check_paths(&dir.join("config.toml"), &dir.join("appearance.toml"));
        assert!(r.errors.is_empty(), "{:?}", r.errors);
        let w = r.warnings.join("\n");
        for needle in ["[genral]", "[windos]", "/nema/slike.png", "stretch", "count = 40"] {
            assert!(w.contains(needle), "nema '{}' u:\n{}", needle, w);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn check_paths_applies_appearance_over_config() {
        let dir = std::env::temp_dir().join(format!("wmcheck-eff-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("config.toml"), "[theme]\nname = \"a\"\n").unwrap();
        std::fs::write(dir.join("appearance.toml"), "theme = \"b\"\n").unwrap();
        let r = check_paths(&dir.join("config.toml"), &dir.join("appearance.toml"));
        assert_eq!(r.config.unwrap().theme.name, "b");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rule_matching() {
        let r = Rule { class: "Steam".into(), ..Default::default() };
        assert!(r.matches("steamwebhelper", "steam", "Friends List"));
        assert!(!r.matches("firefox", "Navigator", "x"));
        let t = Rule { title: "friends".into(), ..Default::default() };
        assert!(t.matches("a", "b", "Friends List"));
        assert!(!t.matches("a", "b", "Library"));
        let both = Rule { class: "steam".into(), title: "friends".into(), ..Default::default() };
        assert!(both.matches("x", "Steam", "Friends List") && !both.matches("x", "Steam", "Library"));
        assert!(!Rule::default().matches("a", "b", "c"), "bez uslova nikad ne važi");
    }

    #[test]
    fn rules_parse_and_first_wins() {
        let a: Appearance = toml::from_str(r#"
[[rules]]
class = "mpv"
above = true
sticky = true
[[rules]]
class = "mpv"
workspace = 3
[[rules]]
title = "Chat"
titlebar = false
width = 400
height = 300
"#).unwrap();
        assert_eq!(a.rules.len(), 3);
        let m = a.rule_for("gl", "mpv", "video").unwrap();
        assert_eq!(m.above, Some(true));
        assert_eq!(m.workspace, None, "prvo pravilo pobeđuje, ne spajaju se");
        let c = a.rule_for("x", "y", "Team Chat").unwrap();
        assert_eq!((c.titlebar, c.width, c.height), (Some(false), 400, 300));
        assert!(a.rule_for("x", "y", "nothing").is_none());
    }

    #[test]
    fn check_reports_bad_rules() {
        let d = tempdir_for_rules();
        let ap = d.join("appearance.toml");
        std::fs::write(&ap, r#"
[workspaces]
count = 2
[[rules]]
class = "a"
workspce = 1
[[rules]]
class = "b"
workspace = 5
[[rules]]
above = true
[[rules]]
class = "c"
[[rules]]
class = "d"
width = 100
"#).unwrap();
        let r = check_paths(&d.join("config.toml"), &ap);
        let all = r.warnings.join("\n");
        assert!(all.contains("rule 1: unknown key 'workspce'"), "{}", all);
        assert!(all.contains("rule 2: workspace 5 does not exist"), "{}", all);
        assert!(all.contains("rule 3: has neither `class` nor `title`"), "{}", all);
        assert!(all.contains("rule 4: changes nothing"), "{}", all);
        assert!(all.contains("rule 5: the size applies only"), "{}", all);
    }

    #[test]
    fn widgets_section_with_order_parses() {
        let a: Appearance = toml::from_str(
            "[widgets]\nsystem = true\npomodoro_work = 50\norder = [\"countdown\", \"clock\"]\n").unwrap();
        assert!(a.widgets.system && a.widgets.any());
        assert_eq!(a.widgets.pomodoro_work, 50);
        assert_eq!(a.widgets.pomodoro_break, 5);
        assert_eq!(a.widgets.order, vec!["countdown".to_string(), "clock".to_string()]);
        let none: Appearance = toml::from_str("").unwrap();
        assert!(none.widgets.order.is_empty() && !none.widgets.any());
        assert!(none.widgets.todo_show_done && none.widgets.note_color == "yellow");
        let n: Appearance = toml::from_str("[widgets]\nnote = true\nnote_color = \"pink\"\n").unwrap();
        assert!(n.widgets.any() && n.widgets.note_color == "pink");
        let t: Appearance = toml::from_str("[widgets]\ntodo = true\ntodo_show_done = false\n").unwrap();
        assert!(t.widgets.any() && !t.widgets.todo_show_done);
        let w: Appearance = toml::from_str(
            "[widgets]\nworld_clock = true\nworld_zones = [\"Asia/Tokyo\"]\nshifts = true\nshift_pattern = \"D,N,O\"\n\
             tea = true\ntea_presets = [\"Zeleni:3\"]\nquote = true\nquote_source = \"file\"\n").unwrap();
        assert!(w.widgets.world_clock && w.widgets.shifts && w.widgets.tea && w.widgets.quote);
        assert_eq!(w.widgets.world_zones, vec!["Asia/Tokyo".to_string()]);
        assert_eq!(w.widgets.tea_presets.len(), 1);
        assert_eq!(none.widgets.tea_presets.len(), 4);
        assert_eq!(none.widgets.quote_title, "Citat dana");
    }

    fn tempdir_for_rules() -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("lwm-rules-{}-{:?}", std::process::id(), std::thread::current().id())
            .replace(['(', ')', ' '], ""));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
}
