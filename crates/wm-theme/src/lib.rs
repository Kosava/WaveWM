// crates/wm-theme/src/lib.rs

//! wm-theme — čita zajednički themes.toml koji dijeli sa LinuxPanel.
//!
//! Prioritet pretrage:
//!   1. ~/.config/wavewm/themes.toml
//!   2. ~/.config/linuxpanel/themes.toml
//!   3. /usr/share/wavewm/themes.toml
//!   4. Hardkodirani fallback (Tokyo Night)
//!
//! Jedna neispravna tema ne odbacuje cijeli fajl: preskače se uz upozorenje sa imenom teme.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::Deserialize;

// ── TOML deserijalizacija ────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
struct ThemesFile {
    meta:   Option<MetaSection>,
    /// Sirove vrijednosti: svaka tema se pretvara posebno da loša ne ruši ostale
    themes: HashMap<String, toml::Value>,
}

#[derive(Debug, Deserialize)]
struct MetaSection {
    default: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RawTheme {
    display_name:        Option<String>,
    dark_mode:           Option<bool>,
    bg:                  String,
    bg_alt:              String,
    bg_hover:            String,
    bg_active:           String,
    accent:              String,
    accent_dim:          String,
    fg:                  String,
    fg_dim:              String,
    fg_bright:           String,
    border:              String,
    success:             String,
    warning:             String,
    danger:              String,
    taskbar_active:      Option<String>,
    titlebar_height:     Option<u32>,
    corner_radius:       Option<u32>,
    border_width:        Option<u32>,
    titlebar_focused:    Option<String>,
    titlebar_unfocused:  Option<String>,
    button_close:        Option<String>,
    button_min:          Option<String>,
    button_max:          Option<String>,
    // — proširenje: gradijent, boja teksta, stil dugmadi, font (sve opcionalno) —
    titlebar_top:        Option<String>,
    titlebar_bottom:     Option<String>,
    titlebar_text:       Option<String>,
    titlebar_text_inactive: Option<String>,
    button_style:        Option<String>,
    title_align:         Option<String>,
    font:                Option<String>,
    font_size:           Option<f64>,
}

pub const DEFAULT_FONT: &str = "Inter, Sans";
pub const DEFAULT_FONT_SIZE: f64 = 10.5;

// ── Javne strukture ──────────────────────────────────────────────────────────

/// RGB boja.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const MAGENTA: Self = Self { r: 255, g: 0, b: 255 };

    /// Relativna svjetlina (WCAG).
    pub fn luminance(&self) -> f64 {
        let f = |c: u8| {
            let c = c as f64 / 255.0;
            if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * f(self.r) + 0.7152 * f(self.g) + 0.0722 * f(self.b)
    }

    /// Kontrast dvije boje (1 = isto, 21 = crno/bijelo); tekst treba bar ~4.5.
    pub fn contrast(&self, other: &Rgb) -> f64 {
        let (a, b) = (self.luminance(), other.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// Parsira "#rrggbb" ili "rrggbb".
    pub fn from_hex(hex: &str) -> Self {
        let h = hex.trim_start_matches('#');
        // Preskoči rgba() vrijednosti — vrati transparent-like
        if h.len() < 6 || !h.chars().all(|c| c.is_ascii_hexdigit()) {
            return Self::MAGENTA;
        }
        Self {
            r: u8::from_str_radix(&h[0..2], 16).unwrap_or(255),
            g: u8::from_str_radix(&h[2..4], 16).unwrap_or(0),
            b: u8::from_str_radix(&h[4..6], 16).unwrap_or(255),
        }
    }

    /// Float tuple za Cairo / tiny-skia: (r, g, b) u [0.0, 1.0]
    pub fn to_f64(self) -> (f64, f64, f64) {
        (
            self.r as f64 / 255.0,
            self.g as f64 / 255.0,
            self.b as f64 / 255.0,
        )
    }

    /// Hex string za debug i IPC serijalizaciju.
    pub fn to_hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }

    /// Interpolacija između dvije boje (t = 0.0..1.0)
    pub fn lerp(self, other: Self, t: f64) -> Self {
        let lerp_u8 = |a: u8, b: u8| -> u8 {
            (a as f64 + (b as f64 - a as f64) * t).round() as u8
        };
        Self {
            r: lerp_u8(self.r, other.r),
            g: lerp_u8(self.g, other.g),
            b: lerp_u8(self.b, other.b),
        }
    }
}

/// Izgled dugmadi titlebara.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonStyle {
    /// obojeni krugovi (zatvori / maksimiziraj / minimiziraj)
    Circles,
    /// jednobojni simboli  –  □  ✕
    Icons,
}

/// Poravnanje naslova u titlebaru.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TitleAlign { Left, Center }

/// Kompletna tema.
#[derive(Debug, Clone)]
pub struct Theme {
    pub name:               String,
    pub display_name:       String,
    pub dark_mode:          bool,

    // Panel boje
    pub bg:                 Rgb,
    pub bg_alt:             Rgb,
    pub bg_hover:           Rgb,
    pub bg_active:          Rgb,
    pub accent:             Rgb,
    pub accent_dim:         Rgb,
    pub fg:                 Rgb,
    pub fg_dim:             Rgb,
    pub fg_bright:          Rgb,
    pub border:             Rgb,
    pub success:            Rgb,
    pub warning:            Rgb,
    pub danger:             Rgb,
    pub taskbar_active:     Rgb,

    // WM / titlebar tokeni
    pub titlebar_height:    u32,
    pub corner_radius:      u32,
    pub border_width:       u32,
    pub titlebar_focused:   Rgb,
    pub titlebar_unfocused: Rgb,
    pub button_close:       Rgb,
    pub button_min:         Rgb,
    pub button_max:         Rgb,

    // Proširenje titlebara
    /// Ako postoji, fokusirani titlebar se crta kao vertikalni gradijent (gore, dolje)
    pub titlebar_gradient:  Option<(Rgb, Rgb)>,
    pub titlebar_text:      Rgb,
    pub titlebar_text_inactive: Rgb,
    pub button_style:       ButtonStyle,
    pub title_align:        TitleAlign,
    /// Pango opis fonta (porodica), npr. "Inter, Sans"
    pub font:               String,
    pub font_size:          f64,
}

impl Theme {
    /// Boja titlebara ovisno o fokusu.
    pub fn titlebar_bg(&self, focused: bool) -> Rgb {
        if focused { self.titlebar_focused } else { self.titlebar_unfocused }
    }

    /// Gornja i donja boja titlebara (jednake ako nema gradijenta ili prozor nije fokusiran).
    pub fn titlebar_colors(&self, focused: bool) -> (Rgb, Rgb) {
        match (focused, self.titlebar_gradient) {
            (true, Some((t, b))) => (t, b),
            _ => { let c = self.titlebar_bg(focused); (c, c) }
        }
    }

    /// Boja teksta i simbola u titlebaru.
    pub fn titlebar_ink(&self, focused: bool) -> Rgb {
        if focused { self.titlebar_text } else { self.titlebar_text_inactive }
    }

    /// Boja ivice prozora ovisno o fokusu.
    pub fn window_border(&self, focused: bool) -> Rgb {
        if focused { self.accent } else { self.border }
    }

    /// Serijalizuj za IPC (JSON).
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "name":               self.name,
            "display_name":       self.display_name,
            "dark_mode":          self.dark_mode,
            "bg":                 self.bg.to_hex(),
            "bg_alt":             self.bg_alt.to_hex(),
            "accent":             self.accent.to_hex(),
            "fg":                 self.fg.to_hex(),
            "border":             self.border.to_hex(),
            "titlebar_height":    self.titlebar_height,
            "corner_radius":      self.corner_radius,
            "border_width":       self.border_width,
            "titlebar_focused":   self.titlebar_focused.to_hex(),
            "titlebar_unfocused": self.titlebar_unfocused.to_hex(),
            "button_close":       self.button_close.to_hex(),
            "button_min":         self.button_min.to_hex(),
            "button_max":         self.button_max.to_hex(),
        })
    }
}

// ── ThemeLoader ──────────────────────────────────────────────────────────────

pub struct ThemeLoader {
    themes:       HashMap<String, Theme>,
    default_name: String,
    loaded_from:  Option<PathBuf>,
}

impl ThemeLoader {
    /// Učitaj teme iz svih pronađenih themes.toml fajlova. Fajl višeg prioriteta
    /// (~/.config/wavewm) dodaje svoje teme i nadjačava istoimene iz sistemskog; default
    /// tema dolazi iz fajla najvišeg prioriteta koji je ispravan.
    pub fn load() -> Self {
        let mut merged: Option<Self> = None;
        // od najnižeg prioriteta ka najvišem
        for path in Self::search_paths().into_iter().rev() {
            if !path.exists() { continue; }
            match Self::parse_file(&path) {
                Ok(loader) => {
                    log::info!("[theme] {} themes loaded from {}", loader.themes.len(), path.display());
                    merged = Some(match merged {
                        None => loader,
                        Some(mut base) => {
                            base.themes.extend(loader.themes);
                            base.default_name = loader.default_name;
                            base.loaded_from = loader.loaded_from;
                            base
                        }
                    });
                }
                Err(e) => log::warn!("[theme] Error reading {:?}: {:#}", path, e),
            }
        }
        match merged {
            Some(mut l) => {
                // default iz višeg fajla može biti ime koje postoji samo u nižem: provjeri
                if !l.themes.contains_key(&l.default_name) {
                    let mut names: Vec<&String> = l.themes.keys().collect();
                    names.sort();
                    l.default_name = names[0].clone();
                }
                l
            }
            None => {
                log::warn!("[theme] themes.toml not found — using the fallback (Tokyo Night)");
                Self::fallback()
            }
        }
    }

    /// Vrati temu po imenu, ili default ako ne postoji.
    pub fn get(&self, name: &str) -> &Theme {
        self.themes
            .get(name)
            .or_else(|| self.themes.get(&self.default_name))
            // default je pri učitavanju uvijek postavljen na postojeću temu; ovo je samo
            // zadnja zaštita da WM ne padne zbog imena
            .or_else(|| self.themes.values().next())
            .expect("ThemeLoader uvijek sadrži bar jednu temu")
    }

    pub fn available(&self) -> Vec<&str> {
        let mut names: Vec<&str> = self.themes.keys().map(|s| s.as_str()).collect();
        names.sort();
        names
    }

    pub fn default_name(&self) -> &str {
        &self.default_name
    }

    pub fn loaded_from(&self) -> Option<&Path> {
        self.loaded_from.as_deref()
    }

    // ── Privatne metode ──────────────────────────────────────────────────

    fn search_paths() -> Vec<PathBuf> {
        let home = dirs::home_dir().unwrap_or_default();
        vec![
            home.join(".config/wavewm/themes.toml"),
            home.join(".config/linuxpanel/themes.toml"),
            PathBuf::from("/usr/share/wavewm/themes.toml"),
        ]
    }

    fn parse_file(path: &Path) -> Result<Self> {
        let content = std::fs::read_to_string(path)
            .with_context(|| format!("cannot read {}", path.display()))?;
        let mut loader = Self::parse_str(&content)
            .with_context(|| format!("TOML parse error in {}", path.display()))?;
        loader.loaded_from = Some(path.to_path_buf());
        Ok(loader)
    }

    /// Pretvara tekst themes.toml u loader. Neispravne teme se preskaču (sa upozorenjem),
    /// a ako `[meta] default` pokazuje na nepostojeću temu bira se "dark", pa prva po abecedi.
    fn parse_str(content: &str) -> Result<Self> {
        let file: ThemesFile = toml::from_str(content)?;

        let wanted_default = file
            .meta
            .as_ref()
            .and_then(|m| m.default.clone())
            .unwrap_or_else(|| "dark".to_string());

        let mut themes = HashMap::new();
        for (name, value) in file.themes {
            match value.try_into::<RawTheme>() {
                Ok(raw) => { themes.insert(name.clone(), build_theme(name, raw)); }
                Err(e)  => log::warn!("[theme] Theme '{}' skipped: {}", name, e),
            }
        }

        anyhow::ensure!(!themes.is_empty(), "no valid themes in the file");

        let default_name = if themes.contains_key(&wanted_default) {
            wanted_default
        } else {
            let mut names: Vec<&String> = themes.keys().collect();
            names.sort();
            let chosen = if themes.contains_key("dark") { "dark".to_string() } else { names[0].clone() };
            log::warn!(
                "[theme] default theme '{}' does not exist — using '{}'",
                wanted_default, chosen
            );
            chosen
        };

        Ok(ThemeLoader { themes, default_name, loaded_from: None })
    }

    fn fallback() -> Self {
        let theme = fallback_theme();
        let name  = theme.name.clone();
        let mut themes = HashMap::new();
        themes.insert(name.clone(), theme);
        ThemeLoader { themes, default_name: name, loaded_from: None }
    }
}

// ── Helperi ──────────────────────────────────────────────────────────────────

/// `color` ako se dobro vidi na `bg`, inače `fallback` (ako se on vidi bolje).
fn readable(color: Rgb, fallback: Rgb, bg: Rgb) -> Rgb {
    if color.contrast(&bg) >= 3.0 || fallback.contrast(&bg) <= color.contrast(&bg) { color } else { fallback }
}

fn build_theme(name: String, r: RawTheme) -> Theme {
    let bg      = Rgb::from_hex(&r.bg);
    let bg_alt  = Rgb::from_hex(&r.bg_alt);
    let accent  = Rgb::from_hex(&r.accent);
    let border  = Rgb::from_hex(&r.border);
    let danger  = Rgb::from_hex(&r.danger);
    let warning = Rgb::from_hex(&r.warning);
    let success = Rgb::from_hex(&r.success);

    Theme {
        display_name:       r.display_name.unwrap_or_else(|| name.clone()),
        dark_mode:          r.dark_mode.unwrap_or(true),
        bg,
        bg_alt,
        bg_hover:           Rgb::from_hex(&r.bg_hover),
        bg_active:          Rgb::from_hex(&r.bg_active),
        accent,
        accent_dim:         Rgb::from_hex(&r.accent_dim),
        fg:                 Rgb::from_hex(&r.fg),
        fg_dim:             Rgb::from_hex(&r.fg_dim),
        // svijetle teme iz AudioWave-a imaju fg_bright = bijelo (za titlebar): na svijetloj
        // pozadini runnera/Alt+Tab-a se ne bi vidjelo, pa tada važi obični fg
        fg_bright:          readable(Rgb::from_hex(&r.fg_bright), Rgb::from_hex(&r.fg), bg),
        border,
        success,
        warning,
        danger,
        taskbar_active:     r.taskbar_active.as_deref().map(Rgb::from_hex).unwrap_or(accent),
        // vrijednosti iz tuđih/ručno pisanih tema se ograničavaju (WM računa okvir u i16)
        titlebar_height:    r.titlebar_height.unwrap_or(32).clamp(16, 96),
        corner_radius:      r.corner_radius.unwrap_or(6).min(32),
        border_width:       r.border_width.unwrap_or(1).min(16),
        titlebar_focused:   r.titlebar_focused.as_deref().map(Rgb::from_hex).unwrap_or(bg_alt),
        titlebar_unfocused: r.titlebar_unfocused.as_deref().map(Rgb::from_hex).unwrap_or(bg),
        button_close:       r.button_close.as_deref().map(Rgb::from_hex).unwrap_or(danger),
        button_min:         r.button_min.as_deref().map(Rgb::from_hex).unwrap_or(warning),
        button_max:         r.button_max.as_deref().map(Rgb::from_hex).unwrap_or(success),
        titlebar_gradient:  match (r.titlebar_top.as_deref(), r.titlebar_bottom.as_deref()) {
            (Some(t), Some(b)) => Some((Rgb::from_hex(t), Rgb::from_hex(b))),
            _ => None,
        },
        titlebar_text:      r.titlebar_text.as_deref().map(Rgb::from_hex).unwrap_or_else(|| Rgb::from_hex(&r.fg_bright)),
        titlebar_text_inactive: r.titlebar_text_inactive.as_deref().map(Rgb::from_hex).unwrap_or_else(|| Rgb::from_hex(&r.fg_dim)),
        button_style:       match r.button_style.as_deref() {
            Some("icons") => ButtonStyle::Icons,
            _ => ButtonStyle::Circles,
        },
        title_align:        match r.title_align.as_deref() {
            Some("center") => TitleAlign::Center,
            _ => TitleAlign::Left,
        },
        font:               r.font.filter(|f| !f.trim().is_empty()).unwrap_or_else(|| DEFAULT_FONT.to_string()),
        font_size:          r.font_size.filter(|s| (6.0..=32.0).contains(s)).unwrap_or(DEFAULT_FONT_SIZE),
        name,
    }
}

fn fallback_theme() -> Theme {
    Theme {
        name:               "dark".into(),
        display_name:       "Tokyo Night".into(),
        dark_mode:          true,
        bg:                 Rgb::from_hex("#1a1b26"),
        bg_alt:             Rgb::from_hex("#24253a"),
        bg_hover:           Rgb::from_hex("#2e3052"),
        bg_active:          Rgb::from_hex("#3d4166"),
        accent:             Rgb::from_hex("#7aa2f7"),
        accent_dim:         Rgb::from_hex("#5472c4"),
        fg:                 Rgb::from_hex("#c0caf5"),
        fg_dim:             Rgb::from_hex("#6272a4"),
        fg_bright:          Rgb::from_hex("#e0e3f4"),
        border:             Rgb::from_hex("#2e3052"),
        success:            Rgb::from_hex("#9ece6a"),
        warning:            Rgb::from_hex("#e0af68"),
        danger:             Rgb::from_hex("#f7768e"),
        taskbar_active:     Rgb::from_hex("#7aa2f7"),
        titlebar_height:    32,
        corner_radius:      6,
        border_width:       1,
        titlebar_focused:   Rgb::from_hex("#24253a"),
        titlebar_unfocused: Rgb::from_hex("#1a1b26"),
        button_close:       Rgb::from_hex("#f7768e"),
        button_min:         Rgb::from_hex("#e0af68"),
        button_max:         Rgb::from_hex("#9ece6a"),
        titlebar_gradient:  None,
        titlebar_text:      Rgb::from_hex("#e0e3f4"),
        titlebar_text_inactive: Rgb::from_hex("#6272a4"),
        button_style:       ButtonStyle::Circles,
        title_align:        TitleAlign::Left,
        font:               DEFAULT_FONT.to_string(),
        font_size:          DEFAULT_FONT_SIZE,
    }
}

// ── Testovi ──────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bundled_theme_has_readable_text() {
        // sve teme iz data/themes.toml: tekst runnera/Alt+Tab-a mora da se vidi na pozadini,
        // a naslov prozora na oba kraja gradijenta naslovne trake
        let text = include_str!("../../../data/themes.toml");
        let file: ThemesFile = toml::from_str(text).unwrap();
        assert!(file.themes.len() >= 56);
        for (name, raw) in file.themes {
            let t = build_theme(name.clone(), raw.try_into().unwrap());
            assert!(t.fg_bright.contrast(&t.bg) >= 3.0, "{name}: fg_bright {:?} na bg {:?}", t.fg_bright, t.bg);
            assert!(t.fg.contrast(&t.bg) >= 3.0, "{name}: fg");
            let (top, bottom) = t.titlebar_gradient.unwrap_or((t.titlebar_focused, t.titlebar_focused));
            assert!(t.titlebar_text.contrast(&top) >= 3.0, "{name}: naslov na vrhu naslovne trake");
            assert!(t.titlebar_text.contrast(&bottom) >= 3.0, "{name}: naslov na dnu naslovne trake");
        }
        let nordic = build_theme("n".into(), toml::from_str::<ThemesFile>(text).unwrap().themes.remove("nordic-light").unwrap().try_into().unwrap());
        assert_eq!(nordic.fg_bright, Rgb::from_hex("#2e3440"));     // bijelo → fg
        assert_eq!(nordic.titlebar_text, Rgb::from_hex("#ffffff")); // titlebar ostaje kakav je
        assert!((Rgb::from_hex("#000000").contrast(&Rgb::from_hex("#ffffff")) - 21.0).abs() < 0.01);
    }

    #[test]
    fn rgb_parse_hex() {
        let c = Rgb::from_hex("#7aa2f7");
        assert_eq!(c.r, 0x7a);
        assert_eq!(c.g, 0xa2);
        assert_eq!(c.b, 0xf7);
    }

    #[test]
    fn rgb_roundtrip() {
        let c = Rgb { r: 122, g: 162, b: 247 };
        assert_eq!(Rgb::from_hex(&c.to_hex()), c);
    }

    #[test]
    fn fallback_loader() {
        let loader = ThemeLoader::fallback();
        let theme  = loader.get("dark");
        assert_eq!(theme.name, "dark");
        assert_eq!(theme.titlebar_height, 32);
    }

    #[test]
    fn titlebar_bg_focus() {
        let loader = ThemeLoader::fallback();
        let theme  = loader.get("dark");
        assert_ne!(
            theme.titlebar_bg(true).to_hex(),
            theme.titlebar_bg(false).to_hex(),
            "Focused i unfocused titlebar trebaju biti različiti"
        );
    }

    fn theme_toml(name: &str, bg: &str) -> String {
        format!(r##"
[themes.{name}]
bg = "{bg}"
bg_alt = "#222222"
bg_hover = "#333333"
bg_active = "#444444"
accent = "#5555ff"
accent_dim = "#3333aa"
fg = "#eeeeee"
fg_dim = "#999999"
fg_bright = "#ffffff"
border = "#101010"
success = "#00ff00"
warning = "#ffff00"
danger = "#ff0000"
"##)
    }

    #[test]
    fn one_broken_theme_does_not_drop_the_file() {
        let toml = format!(
            "{}\n[themes.pokvarena]\nbg = \"#000000\"\n{}",
            theme_toml("dobra", "#111111"),
            theme_toml("druga", "#121212"),
        );
        let l = ThemeLoader::parse_str(&toml).unwrap();
        assert_eq!(l.available(), vec!["dobra", "druga"]);
    }

    #[test]
    fn missing_default_falls_back_instead_of_panicking() {
        let toml = format!("[meta]\ndefault = \"nepostoji\"\n{}{}", theme_toml("b", "#111111"), theme_toml("a", "#121212"));
        let l = ThemeLoader::parse_str(&toml).unwrap();
        assert_eq!(l.default_name(), "a");                 // prva po abecedi
        assert_eq!(l.get("nepostoji").name, "a");          // get ne pada
        let toml = format!("[meta]\ndefault = \"x\"\n{}{}", theme_toml("dark", "#111111"), theme_toml("a", "#121212"));
        assert_eq!(ThemeLoader::parse_str(&toml).unwrap().default_name(), "dark");
    }

    #[test]
    fn file_without_valid_themes_is_an_error() {
        assert!(ThemeLoader::parse_str("[themes.x]\nbg = \"#000000\"\n").is_err());
    }
}
