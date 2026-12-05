// crates/wm-core/src/keys.rs

//! keys.rs — Parsiranje i handling keybindova iz config.toml.
//!
//! Format: "super+w" = "exec:firefox"
//!         "super+1" = "workspace:1"
//!         "super+q" = "close"

use std::collections::HashMap;
use x11rb::protocol::xproto::*;
use x11rb::connection::Connection;

use crate::state::Snap;

/// Parsirana akcija keybinda.
#[derive(Debug, Clone)]
pub enum KeyAction {
    Exec(String),
    Workspace(usize),
    /// Premjesti fokusirani prozor na workspace ("moveto:2")
    MoveToWorkspace(usize),
    /// Sljedeći/prethodni radni prostor (kružno): "workspace:next", "workspace:prev"
    WorkspaceNext,
    WorkspacePrev,
    /// Zalijepi prozor uz dio ekrana ili ga maksimizuj/vrati: "snap:left", "snap:up"…
    Snap(SnapCmd),
    Close,
    Minimize,
    Maximize,
    /// Prozor na svim radnim prostorima / samo na jednom: "sticky"
    Sticky,
    Fullscreen,
    Switcher,
    /// Switcher unazad (Alt+Shift+Tab). Ne piše se u config: nastaje sam uz svaki "switcher" bind.
    SwitcherPrev,
    /// Prikaži radnu površinu (sakrij sve prozore; ponovo = vrati ih): "show_desktop"
    ShowDesktop,
    /// Zaključaj ekran (wavewm-lock): "lock"
    Lock,
    /// Podrazumijevani program: "app:terminal", "app:browser", "app:files"
    App(crate::defaults::Role),
    /// Prozori istog programa (Alt+`): "switcher_app"; Shift ide unazad
    SwitcherApp,
    SwitcherAppPrev,
    Runner,
    /// Ponovo učitaj themes.toml i osvježi boje prozora ("reload_theme")
    ReloadTheme,
    /// Sledeća slika pozadine ("wallpaper:next", izvor „folder“)
    WallpaperNext,
    Quit,
    /// Snimak ekrana ("screenshot:full|window|area[:sekunde]"), dijalog za izbor ("screenshot:dialog")
    /// ili video ("record:…", isto ponovo zaustavlja)
    Capture { video: bool, mode: String, delay: Option<u32> },
}

/// Argument akcije `snap:`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapCmd {
    Zone(Snap),
    /// maksimizuj (ako je zalijepljen ili običan)
    Up,
    /// vrati iz maksimizacije/snap-a; običan prozor se minimizuje
    Down,
}

impl KeyAction {
    pub fn parse(value: &str) -> Option<Self> {
        let v = value.trim();
        if let Some(cmd) = v.strip_prefix("exec:") {
            return Some(Self::Exec(cmd.trim().to_string()));
        }
        if let Some(role) = v.strip_prefix("app:") {
            return crate::defaults::Role::parse(role).map(Self::App);
        }
        if let Some(arg) = v.strip_prefix("snap:") {
            return match arg.trim() {
                "up"   => Some(Self::Snap(SnapCmd::Up)),
                "down" => Some(Self::Snap(SnapCmd::Down)),
                z => match Snap::parse(z) {
                    Some(zone) => Some(Self::Snap(SnapCmd::Zone(zone))),
                    None => { log::warn!("Unknown snap zone: '{}'", z); None }
                },
            };
        }
        for (prefix, video) in [("screenshot:", false), ("record:", true)] {
            if let Some(arg) = v.strip_prefix(prefix) {
                let mut it = arg.trim().splitn(2, ':');
                let mode = it.next().unwrap_or("").trim();
                if !matches!(mode, "full" | "window" | "area" | "dialog") || (video && mode == "dialog") {
                    log::warn!("Unknown capture mode: '{}'", mode);
                    return None;
                }
                let delay = it.next().and_then(|d| d.trim().parse().ok());
                return Some(Self::Capture { video, mode: mode.to_string(), delay });
            }
        }
        match v {
            "workspace:next" => return Some(Self::WorkspaceNext),
            "workspace:prev" => return Some(Self::WorkspacePrev),
            _ => {}
        }
        if let Some(n) = v.strip_prefix("workspace:") {
            if let Ok(idx) = n.trim().parse::<usize>() {
                return Some(Self::Workspace(idx.saturating_sub(1)));
            }
        }
        if let Some(n) = v.strip_prefix("moveto:") {
            if let Ok(idx) = n.trim().parse::<usize>() {
                return Some(Self::MoveToWorkspace(idx.saturating_sub(1)));
            }
        }
        match v {
            "close"      => Some(Self::Close),
            "minimize"   => Some(Self::Minimize),
            "maximize"   => Some(Self::Maximize),
            "sticky"     => Some(Self::Sticky),
            "fullscreen" => Some(Self::Fullscreen),
            "switcher"   => Some(Self::Switcher),
            "switcher_app" => Some(Self::SwitcherApp),
            "show_desktop" => Some(Self::ShowDesktop),
            "lock"       => Some(Self::Lock),
            "runner"     => Some(Self::Runner),
            "reload_theme" => Some(Self::ReloadTheme),
            "wallpaper:next" => Some(Self::WallpaperNext),
            "quit"       => Some(Self::Quit),
            _ => {
                log::warn!("Unknown keybind action: '{}'", v);
                None
            }
        }
    }
}

/// Modifier maskе.
pub struct Mods;
impl Mods {
    pub const SUPER: u16 = 0x0040;
    pub const ALT:   u16 = 0x0008;
    pub const CTRL:  u16 = 0x0004;
    pub const SHIFT: u16 = 0x0001;
}

/// Parsirani keybind.
#[derive(Debug, Clone, Hash, PartialEq, Eq)]
pub struct Keybind {
    pub modifiers: u16,
    pub keysym:    u32,
}

/// Mapa keybindova: Keybind → KeyAction.
pub struct KeyMap {
    pub bindings: HashMap<Keybind, KeyAction>,
}

impl KeyMap {
    /// Napravi KeyMap iz config keybinds HashMap-e.
    pub fn from_config<C: Connection>(
        conn: &C,
        screen: &Screen,
        kbd: &KeyboardMap,
        raw: &HashMap<String, String>,
    ) -> Self {
        let mut bindings = HashMap::new();
        let mut pending = Vec::new();   // (combo, cookie): odgovori se provjeravaju tek na kraju

        for (combo, action_str) in raw {
            let action = match KeyAction::parse(action_str) {
                Some(a) => a,
                None    => continue,
            };

            let (mods, keysym) = match parse_combo(combo) {
                Some(p) => p,
                None    => {
                    log::warn!("Cannot parse keybind combo: '{}'", combo);
                    continue;
                }
            };

            // Uz "alt+tab" ide i "alt+shift+tab" (unazad)
            let mut variants = vec![(mods, action.clone())];
            if matches!(action, KeyAction::Switcher) && mods & Mods::SHIFT == 0 {
                variants.push((mods | Mods::SHIFT, KeyAction::SwitcherPrev));
            }
            if matches!(action, KeyAction::SwitcherApp) && mods & Mods::SHIFT == 0 {
                variants.push((mods | Mods::SHIFT, KeyAction::SwitcherAppPrev));
            }

            // Lookup keycode za keysym
            match kbd.keycode(keysym) {
                Some(keycode) => {
                    for (vmods, vaction) in &variants {
                        // Grab sa i bez NumLock/CapsLock/ScrollLock
                        for extra in [0u16, 2, 16, 18, 32, 34] {
                            let kb = Keybind { modifiers: vmods | extra, keysym };
                            bindings.insert(kb.clone(), vaction.clone());

                            // Grab key na root prozoru
                            if let Ok(cookie) = conn.grab_key(
                                true,
                                screen.root,
                                ModMask::from(vmods | extra),
                                keycode,
                                GrabMode::ASYNC,
                                GrabMode::ASYNC,
                            ) {
                                pending.push((combo.clone(), vmods | extra == *vmods, cookie));
                            }
                        }
                    }
                    log::debug!("Keybind registered: {} → {:?}", combo, action_str);
                }
                None => log::warn!("No keysym for '{}'", combo),
            }
        }

        // Ako je kombinaciju već zauzeo drugi program (BadAccess), prečica neće raditi.
        let mut warned = std::collections::HashSet::new();
        for (combo, plain, cookie) in pending {
            if let Err(e) = cookie.check() {
                // lock varijante istog bind-a ne prijavljuju se posebno
                if plain || warned.insert(combo.clone()) {
                    log::warn!("Shortcut '{}' is taken or unavailable: {}", combo, e);
                }
                warned.insert(combo);
            }
        }

        Self { bindings }
    }

    pub fn lookup(&self, mods: u16, keysym: u32) -> Option<&KeyAction> {
        // Ukloni NumLock, CapsLock, ScrollLock iz modifera
        // samo tipke-modifikatori (bitovi 0..7): maske miševih tipki (0x100…) ne smiju smetati,
        // npr. Alt+Tab dok traje drag&drop sa pritisnutom lijevom tipkom
        let clean_mods = mods & 0xff & !(2 | 16 | 32);
        self.bindings.get(&Keybind { modifiers: clean_mods, keysym })
    }
}

// ── Helperi ──────────────────────────────────────────────────────────────────

/// Parsira "super+w" u (modifier_mask, keysym_str).
pub(crate) fn parse_combo(combo: &str) -> Option<(u16, u32)> {
    let lower = combo.to_lowercase();
    let parts: Vec<&str> = lower.split('+').collect();
    if parts.is_empty() {
        return None;
    }

    let key = parts.last()?;
    let mut mods: u16 = 0;

    for part in &parts[..parts.len() - 1] {
        match *part {
            "super" | "win" | "mod4" => mods |= Mods::SUPER,
            "alt"   | "mod1"         => mods |= Mods::ALT,
            "ctrl"  | "control"      => mods |= Mods::CTRL,
            "shift"                  => mods |= Mods::SHIFT,
            _ => log::warn!("Unknown modifier: '{}'", part),
        }
    }

    let keysym = string_to_keysym(key)?;
    Some((mods, keysym))
}

/// Konvertuj string u X11 keysym.
fn string_to_keysym(s: &str) -> Option<u32> {
    // Slova a-z
    if s.len() == 1 {
        let c = s.chars().next()?;
        if c.is_ascii_lowercase() {
            return Some(c as u32);
        }
        if c.is_ascii_uppercase() {
            return Some(c.to_ascii_lowercase() as u32);
        }
    }
    // Brojevi
    if let Ok(n) = s.parse::<u8>() {
        if n <= 9 {
            return Some('0' as u32 + n as u32);
        }
    }
    // Specijalni tasteri
    match s {
        "return" | "enter" => Some(0xff0d),
        "space"            => Some(0x0020),
        "tab"              => Some(0xff09),
        "escape" | "esc"   => Some(0xff1b),
        "backspace"        => Some(0xff08),
        "delete" | "del"   => Some(0xffff),
        "f1"               => Some(0xffbe),
        "f2"               => Some(0xffbf),
        "f3"               => Some(0xffc0),
        "f4"               => Some(0xffc1),
        "f5"               => Some(0xffc2),
        "f6"               => Some(0xffc3),
        "f7"               => Some(0xffc4),
        "f8"               => Some(0xffc5),
        "f9"               => Some(0xffc6),
        "f10"              => Some(0xffc7),
        "f11"              => Some(0xffc8),
        "f12"              => Some(0xffc9),
        "left"             => Some(0xff51),
        "right"            => Some(0xff53),
        "up"               => Some(0xff52),
        "down"             => Some(0xff54),
        "home"             => Some(0xff50),
        "end"              => Some(0xff57),
        "pageup"           => Some(0xff55),
        "pagedown"         => Some(0xff56),
        "print"            => Some(0xff61),
        "grave" | "`"      => Some(0x0060),
        // multimedijalne tipke (XF86 keysymi)
        "xf86audiolowervolume"  => Some(0x1008ff11),
        "xf86audiomute"         => Some(0x1008ff12),
        "xf86audioraisevolume"  => Some(0x1008ff13),
        "xf86audioplay"         => Some(0x1008ff14),
        "xf86audiostop"         => Some(0x1008ff15),
        "xf86audioprev"         => Some(0x1008ff16),
        "xf86audionext"         => Some(0x1008ff17),
        "xf86audiomicmute"      => Some(0x1008ffb2),
        "xf86monbrightnessup"   => Some(0x1008ff02),
        "xf86monbrightnessdown" => Some(0x1008ff03),
        "xf86audiopause"        => Some(0x1008ff31),
        "minus"  | "-"     => Some(0x002d),
        "plus"   | "="     => Some(0x003d),
        "comma"  | ","     => Some(0x002c),
        "period" | "."     => Some(0x002e),
        _                  => None,
    }
}

pub use wm_ui::keyboard::{keysym_to_char, KeyboardMap};

#[cfg(test)]
mod tests {
    #[test]
    fn capture_actions_parse() {
        match KeyAction::parse("screenshot:area:3") {
            Some(KeyAction::Capture { video: false, mode, delay: Some(3) }) => assert_eq!(mode, "area"),
            other => panic!("{other:?}"),
        }
        assert!(matches!(KeyAction::parse("record:full"), Some(KeyAction::Capture { video: true, delay: None, .. })));
        assert!(KeyAction::parse("screenshot:neka").is_none());
        assert!(matches!(KeyAction::parse("screenshot:dialog"), Some(KeyAction::Capture { video: false, .. })));
        assert!(KeyAction::parse("record:dialog").is_none());
    }

    use super::*;

    #[test]
    fn parse_alt_tab() {
        assert_eq!(parse_combo("alt+tab"), Some((Mods::ALT, 0xff09)));
        assert_eq!(parse_combo("Super+Shift+Q"), Some((Mods::SUPER | Mods::SHIFT, 'q' as u32)));
    }


    #[test]
    fn xf86_keys_and_moveto_parse() {
        assert_eq!(parse_combo("XF86AudioRaiseVolume"), Some((0, 0x1008ff13)));
        assert_eq!(parse_combo("super+XF86MonBrightnessDown"), Some((Mods::SUPER, 0x1008ff03)));
        assert!(matches!(KeyAction::parse("moveto:3"), Some(KeyAction::MoveToWorkspace(2))));
        assert!(KeyAction::parse("moveto:x").is_none());
    }

    #[test]
    fn lookup_ignores_lock_and_mouse_button_bits() {
        let mut bindings = HashMap::new();
        bindings.insert(Keybind { modifiers: Mods::ALT, keysym: 0xff09 }, KeyAction::Switcher);
        let km = KeyMap { bindings };
        assert!(km.lookup(Mods::ALT, 0xff09).is_some());
        assert!(km.lookup(Mods::ALT | 2 | 16, 0xff09).is_some());      // CapsLock + NumLock
        assert!(km.lookup(Mods::ALT | 0x100, 0xff09).is_some());       // lijeva tipka miša (drag&drop)
        assert!(km.lookup(Mods::ALT | 0x400, 0xff09).is_some());       // desna tipka
        assert!(km.lookup(0, 0xff09).is_none());
    }



    #[test]
    fn switcher_action_parses() {
        assert!(matches!(KeyAction::parse("switcher"), Some(KeyAction::Switcher)));
        assert!(matches!(KeyAction::parse("switcher_app"), Some(KeyAction::SwitcherApp)));
        assert!(matches!(KeyAction::parse("show_desktop"), Some(KeyAction::ShowDesktop)));
        assert!(matches!(KeyAction::parse("lock"), Some(KeyAction::Lock)));
        assert!(matches!(KeyAction::parse("app:terminal"), Some(KeyAction::App(crate::defaults::Role::Terminal))));
        assert!(matches!(KeyAction::parse("app:files"), Some(KeyAction::App(crate::defaults::Role::Files))));
        assert!(KeyAction::parse("app:nesto").is_none());
        assert_eq!(parse_combo("alt+grave"), Some((Mods::ALT, 0x60)));
    }
}

#[cfg(test)]
mod snap_action_tests {
    use super::*;

    #[test]
    fn snap_and_workspace_cycle_actions_parse() {
        assert!(matches!(KeyAction::parse("snap:left"), Some(KeyAction::Snap(SnapCmd::Zone(Snap::Left)))));
        assert!(matches!(KeyAction::parse("snap:topright"), Some(KeyAction::Snap(SnapCmd::Zone(Snap::TopRight)))));
        assert!(matches!(KeyAction::parse(" snap:up "), Some(KeyAction::Snap(SnapCmd::Up))));
        assert!(matches!(KeyAction::parse("snap:down"), Some(KeyAction::Snap(SnapCmd::Down))));
        assert!(KeyAction::parse("snap:middle").is_none());
        assert!(matches!(KeyAction::parse("workspace:next"), Some(KeyAction::WorkspaceNext)));
        assert!(matches!(KeyAction::parse("workspace:prev"), Some(KeyAction::WorkspacePrev)));
        assert!(matches!(KeyAction::parse("sticky"), Some(KeyAction::Sticky)));
        assert!(matches!(KeyAction::parse("wallpaper:next"), Some(KeyAction::WallpaperNext)));
        assert!(matches!(KeyAction::parse("workspace:2"), Some(KeyAction::Workspace(1))));
    }
}

