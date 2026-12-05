// crates/wm-core/src/appearance.rs

//! appearance.rs — primjena postavki izgleda iz appearance.toml:
//! pozadina (v. wallpaper.rs), miš (xinput/libinput), font teme i tema kursora (Xcursor).
//!
//! Sve što poziva vanjske programe je izdvojeno u čiste funkcije koje grade komandu,
//! pa se mogu testirati bez X servera.


use wm_config::{Appearance, CursorConfig, FontConfig, KeyboardConfig, MouseConfig};
use wm_theme::Theme;

use crate::autostart::spawn_shell;

/// Pod navodnike za `sh`: 'abc' (jednostruki navodnici unutra postaju '\'').
pub fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// Skripta koja postavlja libinput svojstva na sve uređaje koji ih podržavaju.
pub fn mouse_script(m: &MouseConfig) -> Option<String> {
    if !m.apply {
        return None;
    }
    let speed = m.speed.clamp(-1.0, 1.0);
    let b = |v: bool| if v { 1 } else { 0 };
    Some(format!(
        r#"command -v xinput >/dev/null 2>&1 || exit 0
for id in $(xinput list --id-only 2>/dev/null); do
  props=$(xinput list-props "$id" 2>/dev/null) || continue
  case "$props" in *"libinput Accel Speed"*)
    xinput set-prop "$id" "libinput Accel Speed" {speed:.2} ;; esac
  case "$props" in *"libinput Natural Scrolling Enabled ("*)
    xinput set-prop "$id" "libinput Natural Scrolling Enabled" {nat} ;; esac
  case "$props" in *"libinput Left Handed Enabled ("*)
    xinput set-prop "$id" "libinput Left Handed Enabled" {left} ;; esac
  case "$props" in *"libinput Tapping Enabled ("*)
    xinput set-prop "$id" "libinput Tapping Enabled" {tap} ;; esac
done
"#,
        speed = speed,
        nat = b(m.natural_scroll),
        left = b(m.left_handed),
        tap = b(m.tap_to_click),
    ))
}

/// Komanda za raspored tastature, ili None ako je `apply` isključen / nema rasporeda.
pub fn keyboard_command(k: &KeyboardConfig) -> Option<String> {
    if !k.apply {
        return None;
    }
    let layouts = k.layouts.trim();
    if layouts.is_empty() {
        return None;
    }
    let mut cmd = format!("setxkbmap -layout {}", shell_quote(layouts));
    if !k.variants.trim().is_empty() {
        cmd.push_str(&format!(" -variant {}", shell_quote(k.variants.trim())));
    } else {
        cmd.push_str(" -variant ''");
    }
    // prazna opcija prvo poništava ranije postavljene, pa se dodaju zadane
    cmd.push_str(" -option ''");
    for opt in k.options.split(',').map(str::trim).filter(|o| !o.is_empty()) {
        cmd.push_str(&format!(" -option {}", shell_quote(opt)));
    }
    Some(cmd)
}

/// Komanda koja pokreće (ili gasi) program s ikonicama na radnoj površini.
/// Pokreće se samo ako već ne radi; postavke (mod, veličina…) program sam prati u appearance.toml.
/// `wavewm-desktop` treba i za widgete (sat, vrijeme) kad su ikonice isključene.
pub fn desktop_command(needed: bool) -> String {
    if needed {
        "pgrep -x wavewm-desktop >/dev/null 2>&1 || exec wavewm-desktop".to_string()
    } else {
        "pkill -x wavewm-desktop 2>/dev/null; true".to_string()
    }
}

/// Komanda koja pokreće (ili gasi) `wavewm-notify`. Pokreće se prije autostarta, pa dobija
/// org.freedesktop.Notifications prije dunst-a; isključeno = radi onaj iz autostarta.
pub fn notify_command(n: &wm_config::NotificationsConfig, exe_dir: Option<&std::path::Path>) -> String {
    if !n.enabled {
        return "pkill -u \"$(id -u)\" -x wavewm-notify 2>/dev/null; true".to_string();
    }
    let bin = exe_dir.map(|d| d.join("wavewm-notify")).filter(|p| p.is_file())
        .map(|p| shell_quote(&p.display().to_string()))
        .unwrap_or_else(|| "wavewm-notify".into());
    // -u: daemon drugog korisnika (druga sesija na istoj mašini) ne smeta
    format!("pgrep -u \"$(id -u)\" -x wavewm-notify >/dev/null 2>&1 || exec {bin}")
}

/// Agent za polkit: jedan po sesiji (drugog bi polkitd ionako odbio). Ako nije instaliran, ništa.
pub fn polkit_command(p: &wm_config::PolkitConfig, exe_dir: Option<&std::path::Path>) -> String {
    if !p.enabled {
        return "pkill -u \"$(id -u)\" -x wavewm-polkit 2>/dev/null; true".to_string();
    }
    let bin = exe_dir.map(|d| d.join("wavewm-polkit")).filter(|p| p.is_file())
        .map(|p| shell_quote(&p.display().to_string()))
        .unwrap_or_else(|| "wavewm-polkit".into());
    format!("pgrep -u \"$(id -u)\" -x wavewm-polkit >/dev/null 2>&1 || {{ command -v {bin} >/dev/null 2>&1 && exec {bin}; }}")
}

/// Drugi polkit agenti: dok radi wavewm-polkit ne pokreću se iz autostarta (polkitd prima samo
/// jednog po sesiji, pa bi pobedio slučajni).
const OTHER_POLKIT_AGENTS: &[&str] = &["polkit-gnome-authentication-agent-1", "lxqt-policykit-agent",
    "polkit-kde-authentication-agent-1", "polkit-mate-authentication-agent-1", "xfce-polkit", "lxpolkit",
    "polkit-efl-authentication-agent-1", "mate-polkit", "hyprpolkitagent", "polkit-dumb-agent"];

pub fn without_other_polkit_agents(apps: Vec<String>, p: &wm_config::PolkitConfig) -> Vec<String> {
    if !p.enabled {
        return apps;
    }
    apps.into_iter().filter(|a| {
        let first = a.split_whitespace().next().unwrap_or("");
        let name = first.rsplit('/').next().unwrap_or(first);
        let other = OTHER_POLKIT_AGENTS.contains(&name);
        if other {
            log::info!("Autostart: skipping {a} (wavewm-polkit handles password prompts; turn it off in settings to use {name})");
        }
        !other
    }).collect()
}

/// Drugi daemoni za obavještenja: dok radi wavewm-notify ne pokreću se iz autostarta
/// (inače bi se otimali za org.freedesktop.Notifications pa bi pobijedio slučajni).
const OTHER_NOTIFIERS: &[&str] = &["dunst", "xfce4-notifyd", "notification-daemon", "notify-osd",
                                   "deadd-notification-center", "twmnd", "lxqt-notificationd", "mate-notification-daemon"];

pub fn without_other_notifiers(apps: Vec<String>, n: &wm_config::NotificationsConfig) -> Vec<String> {
    if !n.enabled {
        return apps;
    }
    apps.into_iter().filter(|a| {
        let first = a.split_whitespace().next().unwrap_or("");
        let name = first.rsplit('/').next().unwrap_or(first);
        let other = OTHER_NOTIFIERS.contains(&name);
        if other {
            log::info!("Autostart: skipping {a} (wavewm-notify handles notifications; turn it off in settings to use {name})");
        }
        !other
    }).collect()
}

/// Autostart iz config.toml + iz appearance.toml (bez duplikata, redoslijed se čuva).
pub fn autostart_apps(from_config: &[String], a: &Appearance) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for app in from_config.iter().chain(a.autostart.apps.iter()) {
        let app = app.trim();
        if !app.is_empty() && !out.iter().any(|x| x == app) {
            out.push(app.to_string());
        }
    }
    out
}

/// Font i veličina iz appearance.toml nadjačavaju ono što dolazi iz teme.
pub fn apply_theme_overrides(theme: &mut Theme, a: &Appearance) {
    let family = a.font.family.trim();
    if !family.is_empty() {
        theme.font = family.to_string();
    }
    if (6.0..=32.0).contains(&a.font.size) {
        theme.font_size = a.font.size;
    }
    if a.windows.titlebar_height > 0 {
        theme.titlebar_height = a.windows.titlebar_height.clamp(wm_config::MIN_TITLEBAR, wm_config::MAX_TITLEBAR);
    }
    if let Some(b) = a.windows.border_width {
        theme.border_width = b.min(wm_config::MAX_BORDER);
    }
}

/// Pozadina i miš. Poziva se pri startu i pri svakom reloadu.
pub fn apply_desktop(a: &Appearance) {
    // pozadinu postavlja sam WM (posebna nit; v. wallpaper.rs) — feh više ne treba
    let wallpaper_gen = crate::wallpaper::apply(&a.wallpaper);
    // gašenje ekrana, zaključavanje i čuvar ekrana posle neaktivnosti
    crate::screen::apply(&a.screen);
    if let Some(cmd) = keyboard_command(&a.keyboard) {
        log::info!("Keyboard: {}", cmd);
        if let Err(e) = spawn_shell(&cmd) {
            log::warn!("Keyboard layout not set: {}", e);
        }
    }
    // Radna površina (ikonice, widgeti) tek kad je pozadina na rootu: inače se pri prijavi ikonice na
    // trenutak pojave na praznoj pozadini pa „trepne“ kad stigne slika. Čeka se u posebnoj niti (WM ne staje).
    let needed = a.desktop.icons || a.widgets.any();
    let cmd = desktop_command(needed);
    let waiter = std::thread::Builder::new().name("radna-povrsina".into()).spawn(move || {
        if needed && !crate::wallpaper::wait_applied(wallpaper_gen, std::time::Duration::from_secs(2)) {
            log::debug!("Desktop: wallpaper still loading after 2 s — starting anyway");
        }
        if let Err(e) = spawn_shell(&cmd) {
            log::warn!("Desktop icons: {}", e);
        }
    });
    if let Err(e) = waiter {
        log::warn!("Desktop icons: {}", e);
    }
    let exe = std::env::current_exe().ok();
    if let Err(e) = spawn_shell(&notify_command(&a.notifications, exe.as_deref().and_then(|p| p.parent()))) {
        log::warn!("Notifications: {}", e);
    }
    if let Err(e) = spawn_shell(&polkit_command(&a.polkit, exe.as_deref().and_then(|p| p.parent()))) {
        log::warn!("Polkit agent: {}", e);
    }
    if let Some(script) = mouse_script(&a.mouse) {
        log::info!("Mouse: applying libinput settings");
        if let Err(e) = spawn_shell(&script) {
            log::warn!("Mouse settings not applied: {}", e);
        }
    }
}

/// Upiši temu/veličinu kursora u X resurse (xrdb -merge), odakle ih čita Xcursor i WM i
/// programi koji se tek pokreću. Poziva se prije učitavanja WM kursora.
pub fn merge_cursor_resources(c: &CursorConfig) {
    let theme = c.theme.trim();
    // ~/.icons/default: važi i za programe koje ne pokreće WM (systemd, D-Bus, XDG autostart)
    // i one koji ne čitaju X resurse — npr. panel koji je imao drugi kursor
    if let Some(home) = std::env::var_os("HOME").map(std::path::PathBuf::from) {
        write_default_cursor_theme(&home, theme);
    }
    if theme.is_empty() && c.size == 0 {
        return;
    }
    let mut text = String::new();
    let mut env_names = Vec::new();
    if !theme.is_empty() {
        text.push_str(&format!("Xcursor.theme: {}\n", theme));
        std::env::set_var("XCURSOR_THEME", theme);
        env_names.push("XCURSOR_THEME");
    }
    if c.size > 0 {
        text.push_str(&format!("Xcursor.size: {}\n", c.size));
        std::env::set_var("XCURSOR_SIZE", c.size.to_string());
        env_names.push("XCURSOR_SIZE");
    }
    xrdb_merge(&text);
    // programi koje pokreće D-Bus/systemd (aktivacija) dobijaju iste varijable
    let _ = spawn_shell(&format!(
        "command -v dbus-update-activation-environment >/dev/null 2>&1 && dbus-update-activation-environment --systemd {} >/dev/null 2>&1; true",
        env_names.join(" ")));
}

const CURSOR_MARKER: &str = "# wavewm: cursor theme from the settings (Cursor), do not edit by hand";
/// zajednički početak i za stari (srpski) oblik oznake: takav fajl je i dalje naš
const CURSOR_MARKER_PREFIX: &str = "# wavewm: ";

/// Sadržaj `default/index.theme` koji nasljeđuje izabranu temu kursora.
pub fn default_cursor_index(theme: &str) -> String {
    format!("{CURSOR_MARKER}\n[Icon Theme]\nName=Default\nComment=WaveWM cursor\nInherits={theme}\n")
}

/// Upiši (ili ukloni) `~/.icons/default/index.theme` i `~/.local/share/icons/default/index.theme`.
/// Tuđi fajl (bez naše oznake, npr. od lxappearance) se ne dira.
pub fn write_default_cursor_theme(home: &std::path::Path, theme: &str) {
    for dir in [home.join(".icons/default"), home.join(".local/share/icons/default")] {
        let path = dir.join("index.theme");
        let existing = std::fs::read_to_string(&path).ok();
        let ours = existing.as_deref().is_none_or(|t| t.contains(CURSOR_MARKER_PREFIX));
        if !ours {
            continue;
        }
        if theme.is_empty() {
            if existing.is_some() {
                let _ = std::fs::remove_file(&path);
            }
        } else {
            write_if_changed(&path, &default_cursor_index(theme));
        }
    }
}

// ── Iscrtavanje fontova i tema toolkita ──────────────────────────────────────────────────────
//
// Isti podaci se pišu na tri mjesta jer ih različiti programi čitaju različito:
//   * fontconfig (`~/.config/fontconfig/conf.d/60-wavewm.conf`): Qt, GTK/Cairo, Firefox…
//   * X resursi `Xft.*` (xrdb): stariji Xft programi, DPI za Qt
//   * GTK `settings.ini` (3 i 4): font, kursor, tema ikona i Xft opcije za GTK
// Pišu se samo kad su uključene (`[font] render = true`), osim imena fonta, kursora i ikona koji
// se u GTK upisuju čim su zadani.

const FONTCONFIG_MARKER: &str = "<!-- wavewm: generated from appearance.toml, do not edit by hand -->";
const FONTCONFIG_MARKER_PREFIX: &str = "<!-- wavewm: ";

fn hintstyle(h: &str) -> Option<&'static str> {
    match h {
        "none"   => None,
        "slight" => Some("hintslight"),
        "medium" => Some("hintmedium"),
        "full"   => Some("hintfull"),
        _        => Some("hintslight"),
    }
}

fn rgba_name(s: &str) -> &'static str {
    match s {
        "rgb"  => "rgb",
        "bgr"  => "bgr",
        "vrgb" => "vrgb",
        "vbgr" => "vbgr",
        _      => "none",
    }
}

fn lcdfilter_name(s: &str) -> &'static str {
    match s {
        "none" => "lcdnone",
        "light" => "lcdlight",
        _ => "lcddefault",
    }
}

/// fontconfig datoteka koju WM drži, ili None ako iscrtavanje nije uključeno.
pub fn fontconfig_snippet(f: &FontConfig) -> Option<String> {
    if !f.render {
        return None;
    }
    let b = |v: bool| if v { "true" } else { "false" };
    let mut s = String::new();
    s.push_str("<?xml version=\"1.0\"?>\n<!DOCTYPE fontconfig SYSTEM \"urn:fontconfig:fonts.dtd\">\n");
    s.push_str(FONTCONFIG_MARKER);
    s.push_str("\n<fontconfig>\n  <match target=\"font\">\n");
    s.push_str(&format!("    <edit name=\"antialias\" mode=\"assign\"><bool>{}</bool></edit>\n", b(f.antialias)));
    s.push_str(&format!("    <edit name=\"hinting\" mode=\"assign\"><bool>{}</bool></edit>\n", b(hintstyle(&f.hinting).is_some())));
    if let Some(h) = hintstyle(&f.hinting) {
        s.push_str(&format!("    <edit name=\"hintstyle\" mode=\"assign\"><const>{}</const></edit>\n", h));
    }
    s.push_str(&format!("    <edit name=\"rgba\" mode=\"assign\"><const>{}</const></edit>\n", rgba_name(&f.subpixel)));
    s.push_str(&format!("    <edit name=\"lcdfilter\" mode=\"assign\"><const>{}</const></edit>\n", lcdfilter_name(&f.lcd_filter)));
    s.push_str("  </match>\n</fontconfig>\n");
    Some(s)
}

/// `Xft.*` resursi za xrdb.
pub fn xft_resources(f: &FontConfig) -> Option<String> {
    if !f.render {
        return None;
    }
    let mut s = String::new();
    s.push_str(&format!("Xft.antialias: {}\n", if f.antialias { 1 } else { 0 }));
    s.push_str(&format!("Xft.hinting: {}\n", if hintstyle(&f.hinting).is_some() { 1 } else { 0 }));
    if let Some(h) = hintstyle(&f.hinting) {
        s.push_str(&format!("Xft.hintstyle: {}\n", h));
    }
    s.push_str(&format!("Xft.rgba: {}\n", rgba_name(&f.subpixel)));
    s.push_str(&format!("Xft.lcdfilter: {}\n", lcdfilter_name(&f.lcd_filter)));
    if f.dpi >= 48 {
        s.push_str(&format!("Xft.dpi: {}\n", f.dpi.min(480)));
    }
    Some(s)
}

/// Parovi za GTK `[Settings]`. Prazna vrijednost = ključ se ne dira.
pub fn gtk_settings_pairs(a: &Appearance) -> Vec<(&'static str, String)> {
    let mut v: Vec<(&'static str, String)> = Vec::new();
    let fam = a.font.family.trim();
    if !fam.is_empty() {
        let size = if (6.0..=32.0).contains(&a.font.size) { a.font.size } else { 10.0 };
        v.push(("gtk-font-name", format!("{} {}", fam, size)));
    }
    let cur = a.cursor.theme.trim();
    if !cur.is_empty() {
        v.push(("gtk-cursor-theme-name", cur.to_string()));
    }
    if a.cursor.size > 0 {
        v.push(("gtk-cursor-theme-size", a.cursor.size.to_string()));
    }
    let icons = a.icons.theme.trim();
    if !icons.is_empty() {
        v.push(("gtk-icon-theme-name", icons.to_string()));
    }
    if a.font.render {
        v.push(("gtk-xft-antialias", if a.font.antialias { "1" } else { "0" }.to_string()));
        v.push(("gtk-xft-hinting", if hintstyle(&a.font.hinting).is_some() { "1" } else { "0" }.to_string()));
        if let Some(h) = hintstyle(&a.font.hinting) {
            v.push(("gtk-xft-hintstyle", h.to_string()));
        }
        v.push(("gtk-xft-rgba", rgba_name(&a.font.subpixel).to_string()));
        if a.font.dpi >= 48 {
            v.push(("gtk-xft-dpi", (a.font.dpi.min(480) * 1024).to_string()));
        }
    }
    v
}

/// Upiši/zamijeni ključeve u sekciji `[Settings]` GTK `settings.ini`, a sve ostalo ostavi kako jeste.
pub fn merge_gtk_settings(existing: &str, pairs: &[(&str, String)]) -> String {
    merge_ini_section(existing, "Settings", pairs)
}

/// Upiši/zamijeni ključeve u jednoj sekciji ini fajla; ostalo ostaje netaknuto.
pub fn merge_ini_section(existing: &str, section: &str, pairs: &[(&str, String)]) -> String {
    let header = format!("[{}]", section);
    let mut lines: Vec<String> = existing.lines().map(str::to_string).collect();
    let section_start = lines.iter().position(|l| l.trim() == header);
    let start = match section_start {
        Some(i) => i,
        None => {
            if !lines.is_empty() && !lines.last().is_none_or(|l| l.trim().is_empty()) {
                lines.push(String::new());
            }
            lines.push(header.clone());
            lines.len() - 1
        }
    };
    // kraj sekcije: sljedeća [sekcija] ili kraj fajla
    let end = lines.iter().enumerate().skip(start + 1)
        .find(|(_, l)| l.trim_start().starts_with('['))
        .map(|(i, _)| i).unwrap_or(lines.len());
    let mut end = end;
    for (key, value) in pairs {
        let found = (start + 1..end).find(|&i| {
            lines[i].split('=').next().is_some_and(|k| k.trim() == *key)
        });
        let line = format!("{}={}", key, value);
        match found {
            Some(i) => lines[i] = line,
            None => {
                // iza zadnjeg ne-praznog reda sekcije
                let mut at = end;
                while at > start + 1 && lines[at - 1].trim().is_empty() { at -= 1; }
                lines.insert(at, line);
                end += 1;
            }
        }
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

fn config_dir() -> Option<std::path::PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME").map(std::path::PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")))
}

fn write_if_changed(path: &std::path::Path, content: &str) {
    if std::fs::read_to_string(path).is_ok_and(|old| old == content) {
        return;
    }
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Err(e) = write_atomic(path, content) {
        log::warn!("Writing {} failed: {}", path.display(), e);
    }
}

/// Upis preko privremenog fajla + `rename`: pad ili pun disk usred upisa ne ostavlja korisniku
/// prepolovljen `settings.ini`/`qt6ct.conf`. Simbolički link (npr. dotfiles preko stow-a) ostaje
/// link: piše se u fajl na koji pokazuje.
pub fn write_atomic(path: &std::path::Path, content: &str) -> std::io::Result<()> {
    use std::io::Write;
    let target = match std::fs::symlink_metadata(path) {
        Ok(m) if m.file_type().is_symlink() => std::fs::canonicalize(path)?,
        _ => path.to_path_buf(),
    };
    let mut tmp_name = target.file_name().map(|n| n.to_os_string()).unwrap_or_default();
    tmp_name.push(format!(".wavewm-{}.tmp", std::process::id()));
    let tmp = target.with_file_name(tmp_name);
    let result = (|| {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(content.as_bytes())?;
        f.sync_all()?;
        if let Ok(meta) = std::fs::metadata(&target) {
            let _ = std::fs::set_permissions(&tmp, meta.permissions());
        }
        std::fs::rename(&tmp, &target)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

/// Spoji `new` u postojeće X resurse: red sa istim ključem se zamjenjuje, ostalo se čuva.
pub fn merge_resources(existing: &str, new: &str) -> String {
    let key = |l: &str| l.split(':').next().map(|k| k.trim().to_string()).unwrap_or_default();
    let new_lines: Vec<&str> = new.lines().filter(|l| !l.trim().is_empty() && l.contains(':')).collect();
    let new_keys: Vec<String> = new_lines.iter().map(|l| key(l)).collect();
    let mut out: Vec<String> = existing
        .lines()
        .filter(|l| !new_keys.contains(&key(l)) || !l.contains(':'))
        .map(str::to_string)
        .collect();
    out.extend(new_lines.iter().map(|l| l.to_string()));
    let mut s = out.join("\n");
    s.push('\n');
    s
}

/// Upiši resurse u `RESOURCE_MANAGER` na rootu. Radi direktno preko X protokola, pa ne zavisi od
/// `xrdb`/`cpp` (xrdb u nekim okruženjima tiho ne upiše ništa).
fn xrdb_merge(text: &str) {
    use x11rb::connection::Connection as _;
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, PropMode};
    use x11rb::wrapper::ConnectionExt as _;
    let Ok((conn, screen_num)) = x11rb::connect(None) else {
        log::warn!("X resources: no connection to the X server");
        return;
    };
    let root = conn.setup().roots[screen_num].root;
    let existing = conn
        .get_property(false, root, AtomEnum::RESOURCE_MANAGER, AtomEnum::STRING, 0, 1 << 20)
        .ok()
        .and_then(|c| c.reply().ok())
        .map(|r| String::from_utf8_lossy(&r.value).into_owned())
        .unwrap_or_default();
    let merged = merge_resources(&existing, text);
    if merged == existing {
        return;
    }
    let result = conn
        .change_property8(PropMode::REPLACE, root, AtomEnum::RESOURCE_MANAGER, AtomEnum::STRING, merged.as_bytes())
        .map_err(anyhow::Error::from)
        .and_then(|c| c.check().map_err(anyhow::Error::from));
    // provjera odgovora: bez nje se greška servera (BadAccess…) ne vidi
    if let Err(e) = result {
        log::warn!("X resources not written: {e}");
    }
}

/// Varijable okruženja za Qt programe koje pokreće WM. Prazno = ništa se ne dira.
/// "qt6ct" i "gtk3" biraju platform theme; "kvantum" je qt6ct uz Kvantum stil.
pub fn qt_env(t: &wm_config::ToolkitConfig) -> Vec<(&'static str, String)> {
    match t.qt_platform_theme.trim() {
        "qt6ct"  => vec![("QT_QPA_PLATFORMTHEME", "qt6ct".into())],
        "kvantum" => vec![("QT_QPA_PLATFORMTHEME", "qt6ct".into()), ("QT_STYLE_OVERRIDE", "kvantum".into())],
        "gtk3"   => vec![("QT_QPA_PLATFORMTHEME", "gtk3".into())],
        _ => Vec::new(),
    }
}

/// Qt font u zapisu qt6ct-a (`QFont::toString`): porodica,veličina,-1,5,težina,…
pub fn qt6ct_font(family: &str, size: f64) -> String {
    format!("\"{},{},-1,5,400,0,0,0,0,0,0,0,0,0,0,1\"", family, size)
}

/// Ključevi za `qt6ct.conf`: (sekcija, ključ, vrijednost).
pub fn qt6ct_pairs(a: &Appearance) -> Vec<(&'static str, &'static str, String)> {
    let mut v = Vec::new();
    let t = a.toolkit.qt_platform_theme.trim();
    if !(t == "qt6ct" || t == "kvantum") || !a.toolkit.qt_sync {
        return v;
    }
    if t == "kvantum" {
        v.push(("Appearance", "style", "kvantum".to_string()));
    }
    let icons = a.icons.theme.trim();
    if !icons.is_empty() {
        v.push(("Appearance", "icon_theme", icons.to_string()));
    }
    let fam = a.font.family.trim();
    if !fam.is_empty() {
        let size = if (6.0..=32.0).contains(&a.font.size) { a.font.size } else { 10.0 };
        v.push(("Fonts", "general", qt6ct_font(fam, size)));
    }
    v
}

/// Qt: okruženje za nove programe i `qt6ct.conf`. Poziva se pri startu i pri reloadu.
pub fn apply_qt(a: &Appearance) {
    const SET_BY_US: &str = "WAVEWM_QT_ENV";
    let env = qt_env(&a.toolkit);
    if env.is_empty() {
        // sklanjamo samo ono što smo sami postavili
        if let Some(prev) = std::env::var_os(SET_BY_US) {
            for k in prev.to_string_lossy().split(',').filter(|k| !k.is_empty()) {
                std::env::remove_var(k);
            }
            std::env::remove_var(SET_BY_US);
        }
    } else {
        for (k, v) in &env {
            std::env::set_var(k, v);
        }
        let keys: Vec<&str> = env.iter().map(|(k, _)| *k).collect();
        std::env::set_var(SET_BY_US, keys.join(","));
    }
    let pairs = qt6ct_pairs(a);
    if pairs.is_empty() {
        return;
    }
    let Some(cfg) = config_dir() else { return };
    let path = cfg.join("qt6ct/qt6ct.conf");
    let mut text = std::fs::read_to_string(&path).unwrap_or_default();
    for section in ["Appearance", "Fonts"] {
        let kv: Vec<(&str, String)> = pairs.iter().filter(|p| p.0 == section)
            .map(|p| (p.1, p.2.clone())).collect();
        if !kv.is_empty() {
            text = merge_ini_section(&text, section, &kv);
        }
    }
    write_if_changed(&path, &text);
}

/// Font (iscrtavanje), tema ikona i GTK postavke. Poziva se pri startu i pri reloadu.
pub fn apply_fonts_and_toolkits(a: &Appearance) {
    let Some(cfg) = config_dir() else { return };

    // fontconfig: fajl postoji samo dok je iscrtavanje uključeno
    let fc_path = cfg.join("fontconfig/conf.d/60-wavewm.conf");
    match fontconfig_snippet(&a.font) {
        Some(s) => write_if_changed(&fc_path, &s),
        None => {
            // brišemo samo naš fajl (prepoznajemo ga po oznaci)
            if std::fs::read_to_string(&fc_path).is_ok_and(|t| t.contains(FONTCONFIG_MARKER_PREFIX)) {
                let _ = std::fs::remove_file(&fc_path);
            }
        }
    }
    if let Some(res) = xft_resources(&a.font) {
        xrdb_merge(&res);
    }

    // GTK 3 i 4
    let pairs = gtk_settings_pairs(a);
    if !pairs.is_empty() {
        for dir in ["gtk-3.0", "gtk-4.0"] {
            let path = cfg.join(dir).join("settings.ini");
            let old = std::fs::read_to_string(&path).unwrap_or_default();
            write_if_changed(&path, &merge_gtk_settings(&old, &pairs));
        }
    }
    if !a.icons.theme.trim().is_empty() {
        std::env::set_var("WAVEWM_ICON_THEME", a.icons.theme.trim());
    }
    apply_qt(a);
}

#[cfg(test)]
mod tests {
    #[test]
    fn write_atomic_replaces_and_keeps_symlink() {
        let dir = std::env::temp_dir().join(format!("wavewm-atomic-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let real = dir.join("stvarni.ini");
        std::fs::write(&real, "staro").unwrap();
        let link = dir.join("settings.ini");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        super::write_atomic(&link, "novo").unwrap();
        assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
        assert_eq!(std::fs::read_to_string(&real).unwrap(), "novo");
        let plain = dir.join("obican.conf");
        super::write_atomic(&plain, "a").unwrap();
        assert_eq!(std::fs::read_to_string(&plain).unwrap(), "a");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 3);     // bez zaostalih .tmp fajlova
        std::fs::remove_dir_all(&dir).unwrap();
    }

    use super::*;

    #[test]
    fn qt_env_variants() {
        let mut t = wm_config::ToolkitConfig::default();
        assert!(qt_env(&t).is_empty());
        t.qt_platform_theme = "qt6ct".into();
        assert_eq!(qt_env(&t), vec![("QT_QPA_PLATFORMTHEME", "qt6ct".to_string())]);
        t.qt_platform_theme = "kvantum".into();
        let e = qt_env(&t);
        assert!(e.contains(&("QT_QPA_PLATFORMTHEME", "qt6ct".to_string())));
        assert!(e.contains(&("QT_STYLE_OVERRIDE", "kvantum".to_string())));
        t.qt_platform_theme = "nešto".into();
        assert!(qt_env(&t).is_empty());
    }

    #[test]
    fn qt6ct_pairs_and_merge() {
        let mut a = Appearance::default();
        assert!(qt6ct_pairs(&a).is_empty());
        a.toolkit.qt_platform_theme = "kvantum".into();
        a.icons.theme = "Papirus".into();
        a.font.family = "Inter".into();
        a.font.size = 11.0;
        let p = qt6ct_pairs(&a);
        assert!(p.contains(&("Appearance", "style", "kvantum".to_string())));
        assert!(p.contains(&("Appearance", "icon_theme", "Papirus".to_string())));
        assert!(p.iter().any(|x| x.0 == "Fonts" && x.2.starts_with("\"Inter,11,")));
        a.toolkit.qt_sync = false;
        assert!(qt6ct_pairs(&a).is_empty());

        let old = "[Appearance]\ncolor_scheme_path=/x\nicon_theme=Old\n\n[Fonts]\nfixed=\"Mono,9\"\n";
        let m = merge_ini_section(old, "Appearance", &[("icon_theme", "Papirus".into()), ("style", "kvantum".into())]);
        assert!(m.contains("icon_theme=Papirus") && !m.contains("Old"));
        assert!(m.contains("color_scheme_path=/x") && m.contains("style=kvantum"));
        assert!(m.contains("[Fonts]\nfixed=\"Mono,9\""));
        let m2 = merge_ini_section("", "Fonts", &[("general", "\"A,10\"".into())]);
        assert_eq!(m2, "[Fonts]\ngeneral=\"A,10\"\n");
    }

    #[test]
    fn theme_overrides_clamp_window_dims() {
        let mut theme = wm_theme::ThemeLoader::load().get("dark").clone();
        let mut a = Appearance::default();
        a.windows.titlebar_height = 200;
        a.windows.border_width = Some(99);
        apply_theme_overrides(&mut theme, &a);
        assert_eq!(theme.titlebar_height, wm_config::MAX_TITLEBAR);
        assert_eq!(theme.border_width, wm_config::MAX_BORDER);
        a.windows.titlebar_height = 5;
        apply_theme_overrides(&mut theme, &a);
        assert_eq!(theme.titlebar_height, wm_config::MIN_TITLEBAR);
        a.windows.titlebar_height = 0;           // 0 = ne diraj
        a.windows.border_width = None;
        let before = (theme.titlebar_height, theme.border_width);
        apply_theme_overrides(&mut theme, &a);
        assert_eq!(before, (theme.titlebar_height, theme.border_width));
    }

    #[test]
    fn keyboard_command_cases() {
        let mut k = KeyboardConfig::default();
        assert_eq!(keyboard_command(&k), None);            // apply=false
        k.apply = true;
        assert_eq!(keyboard_command(&k).unwrap(),
            "setxkbmap -layout 'us' -variant '' -option ''");
        k.layouts = "us,rs".into();
        k.variants = ",latin".into();
        k.options = "grp:alt_shift_toggle, caps:escape".into();
        assert_eq!(keyboard_command(&k).unwrap(),
            "setxkbmap -layout 'us,rs' -variant ',latin' -option '' -option 'grp:alt_shift_toggle' -option 'caps:escape'");
        k.layouts = "  ".into();
        assert_eq!(keyboard_command(&k), None);
    }

    #[test]
    fn desktop_icons_command_start_and_stop() {
        assert!(desktop_command(false).starts_with("pkill"));
        assert!(desktop_command(true).contains("exec wavewm-desktop"));
    }

    #[test]
    fn default_cursor_theme_written_and_respects_foreign_file() {
        let home = std::env::temp_dir().join(format!("wavewm-cursor-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        write_default_cursor_theme(&home, "Bibata-Modern-Classic");
        let a = std::fs::read_to_string(home.join(".icons/default/index.theme")).unwrap();
        assert!(a.contains("Inherits=Bibata-Modern-Classic") && a.contains(CURSOR_MARKER));
        assert!(home.join(".local/share/icons/default/index.theme").is_file());
        write_default_cursor_theme(&home, "");                       // vraćeno na sistemsku: fajlovi nestaju
        assert!(!home.join(".icons/default/index.theme").exists());
        std::fs::create_dir_all(home.join(".icons/default")).unwrap();
        std::fs::write(home.join(".icons/default/index.theme"), "[Icon Theme]\nInherits=Moja\n").unwrap();
        write_default_cursor_theme(&home, "Adwaita");                 // tuđi fajl ostaje
        assert!(std::fs::read_to_string(home.join(".icons/default/index.theme")).unwrap().contains("Moja"));
        assert!(std::fs::read_to_string(home.join(".local/share/icons/default/index.theme")).unwrap().contains("Inherits=Adwaita"));
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn other_notifiers_skipped_only_when_ours_runs() {
        let apps = vec!["dunst -conf x".to_string(), "picom".into(), "/usr/lib/xfce4/notifyd/xfce4-notifyd".into()];
        let mut n = wm_config::NotificationsConfig::default();
        assert_eq!(without_other_notifiers(apps.clone(), &n), vec!["picom"]);
        n.enabled = false;
        assert_eq!(without_other_notifiers(apps.clone(), &n), apps);
    }

    #[test]
    fn notify_command_start_and_stop() {
        let mut n = wm_config::NotificationsConfig::default();
        assert!(notify_command(&n, None).ends_with("exec wavewm-notify"));
        assert!(notify_command(&n, Some(std::path::Path::new("/nema/tog"))).ends_with("exec wavewm-notify"));
        n.enabled = false;
        assert!(notify_command(&n, None).starts_with("pkill -u"));
    }

    #[test]
    fn polkit_agent_start_stop_and_autostart_filter() {
        let mut p = wm_config::PolkitConfig::default();
        assert!(p.enabled);
        let cmd = polkit_command(&p, None);
        assert!(cmd.contains("pgrep -u") && cmd.contains("command -v wavewm-polkit") && cmd.ends_with("exec wavewm-polkit; }"));
        let apps = vec!["picom".to_string(), "/usr/lib/polkit-gnome/polkit-gnome-authentication-agent-1".into(),
                        "lxqt-policykit-agent".into()];
        assert_eq!(without_other_polkit_agents(apps.clone(), &p), vec!["picom"]);
        p.enabled = false;
        assert_eq!(without_other_polkit_agents(apps.clone(), &p), apps);
        assert!(polkit_command(&p, None).starts_with("pkill -u"));
        let a: Appearance = toml::from_str("[polkit]\nenabled = false\n").unwrap();
        assert!(!a.polkit.enabled);
    }

    #[test]
    fn autostart_merges_without_duplicates() {
        let mut a = Appearance::default();
        a.autostart.apps = vec!["nm-applet".into(), " dunst ".into(), "".into()];
        let merged = autostart_apps(&["dunst".into(), "picom".into()], &a);
        assert_eq!(merged, vec!["dunst", "picom", "nm-applet"]);
    }

    #[test]
    fn quoting_survives_spaces_and_quotes() {
        assert_eq!(shell_quote("a b"), "'a b'");
        assert_eq!(shell_quote("it's"), "'it'\\''s'");
    }

    #[test]
    fn mouse_script_only_when_enabled_and_clamped() {
        let mut m = MouseConfig::default();
        assert!(mouse_script(&m).is_none());
        m.apply = true;
        m.speed = 5.0;
        m.natural_scroll = true;
        let s = mouse_script(&m).unwrap();
        assert!(s.contains("\"libinput Accel Speed\" 1.00"));
        assert!(s.contains("\"libinput Natural Scrolling Enabled\" 1"));
        assert!(s.contains("\"libinput Left Handed Enabled\" 0"));
    }

    #[test]
    fn font_override_respects_limits() {
        let l = wm_theme::ThemeLoader::load();
        let mut t = l.get("dark").clone();
        let orig = t.font_size;
        let mut a = Appearance::default();
        apply_theme_overrides(&mut t, &a);
        assert_eq!(t.font_size, orig);
        a.font.family = "Noto Sans".into();
        a.font.size = 99.0;                      // izvan opsega: ignoriše se
        apply_theme_overrides(&mut t, &a);
        assert_eq!((t.font.as_str(), t.font_size), ("Noto Sans", orig));
        a.font.size = 12.0;
        apply_theme_overrides(&mut t, &a);
        assert_eq!(t.font_size, 12.0);
    }

    #[test]
    fn fontconfig_and_xft_follow_settings() {
        let mut f = FontConfig::default();
        assert_eq!(fontconfig_snippet(&f), None);            // render=false: ništa se ne piše
        assert_eq!(xft_resources(&f), None);
        f.render = true;
        let fc = fontconfig_snippet(&f).unwrap();
        assert!(fc.contains(FONTCONFIG_MARKER));
        assert!(fc.contains("<edit name=\"hintstyle\" mode=\"assign\"><const>hintslight</const></edit>"));
        assert!(fc.contains("<edit name=\"rgba\" mode=\"assign\"><const>rgb</const></edit>"));
        assert!(fc.contains("lcddefault"));
        let x = xft_resources(&f).unwrap();
        assert_eq!(x, "Xft.antialias: 1\nXft.hinting: 1\nXft.hintstyle: hintslight\nXft.rgba: rgb\nXft.lcdfilter: lcddefault\n");
        f.hinting = "none".into(); f.subpixel = "none".into(); f.antialias = false; f.lcd_filter = "light".into(); f.dpi = 110;
        let x = xft_resources(&f).unwrap();
        assert!(x.contains("Xft.hinting: 0\n") && !x.contains("hintstyle"));
        assert!(x.contains("Xft.antialias: 0\n") && x.contains("Xft.rgba: none\n"));
        assert!(x.contains("Xft.lcdfilter: lcdlight\n") && x.ends_with("Xft.dpi: 110\n"));
        f.hinting = "bogus".into(); f.subpixel = "bogus".into(); f.dpi = 10;      // nepoznato → bezbjedne vrijednosti
        let x = xft_resources(&f).unwrap();
        assert!(x.contains("hintslight") && x.contains("Xft.rgba: none") && !x.contains("Xft.dpi"));
    }

    #[test]
    fn gtk_pairs_include_only_what_is_set() {
        let mut a = Appearance::default();
        assert!(gtk_settings_pairs(&a).is_empty());
        a.font.family = "Inter".into(); a.font.size = 11.0;
        a.cursor.theme = "Bibata-Modern-Classic".into(); a.cursor.size = 24;
        a.icons.theme = "Papirus".into();
        let p = gtk_settings_pairs(&a);
        assert!(p.contains(&("gtk-font-name", "Inter 11".to_string())));
        assert!(p.contains(&("gtk-cursor-theme-name", "Bibata-Modern-Classic".to_string())));
        assert!(p.contains(&("gtk-cursor-theme-size", "24".to_string())));
        assert!(p.contains(&("gtk-icon-theme-name", "Papirus".to_string())));
        assert!(!p.iter().any(|(k, _)| k.starts_with("gtk-xft")));     // render isključen
        a.font.render = true; a.font.dpi = 96;
        let p = gtk_settings_pairs(&a);
        assert!(p.contains(&("gtk-xft-dpi", (96 * 1024).to_string())));   // GTK očekuje DPI × 1024
        assert!(p.contains(&("gtk-xft-hintstyle", "hintslight".to_string())));
    }

    #[test]
    fn gtk_settings_merge_keeps_other_content() {
        let existing = "[Settings]\ngtk-theme-name=Adwaita-dark\ngtk-font-name=Old 9\n\n[Other]\nx=1\n";
        let out = merge_gtk_settings(existing, &[("gtk-font-name", "Inter 11".into()), ("gtk-icon-theme-name", "Papirus".into())]);
        assert_eq!(out, "[Settings]\ngtk-theme-name=Adwaita-dark\ngtk-font-name=Inter 11\ngtk-icon-theme-name=Papirus\n\n[Other]\nx=1\n");
        // novi fajl
        assert_eq!(merge_gtk_settings("", &[("gtk-font-name", "Inter 11".into())]), "[Settings]\ngtk-font-name=Inter 11\n");
        // fajl bez [Settings]: sekcija se dodaje iza postojećeg
        let out = merge_gtk_settings("[Other]\nx=1\n", &[("a", "b".into())]);
        assert_eq!(out, "[Other]\nx=1\n\n[Settings]\na=b\n");
        // ponovni upis je idempotentan
        assert_eq!(merge_gtk_settings(&out, &[("a", "b".into())]), out);
    }

    #[test]
    fn resources_merge_replaces_same_keys_only() {
        let old = "Xcursor.theme: Adwaita\nXft.dpi: 96\n*.foreground: #fff\n";
        let out = merge_resources(old, "Xft.dpi: 110\nXft.rgba: rgb\n");
        assert_eq!(out, "Xcursor.theme: Adwaita\n*.foreground: #fff\nXft.dpi: 110\nXft.rgba: rgb\n");
        assert_eq!(merge_resources(&out, "Xft.dpi: 110\nXft.rgba: rgb\n"), out);   // idempotentno
        assert_eq!(merge_resources("", "A: 1\n"), "A: 1\n");
    }
}
