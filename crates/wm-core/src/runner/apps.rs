// crates/wm-core/src/runner/apps.rs

//! Programi iz `.desktop` fajlova: ime (i prevedeno), opis, ključne riječi, ikona, akcije
//! (`[Desktop Action …]`, npr. „Novi privatni prozor“).

use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq)]
pub struct AppAction {
    pub name: String,
    pub exec: String,
}

#[derive(Debug, Clone, Default)]
pub struct AppEntry {
    /// ime .desktop fajla (ključ za istoriju)
    pub id:       String,
    pub name:     String,
    /// ime bez prevoda (pretraga radi i na engleskom)
    pub name_en:  String,
    pub generic:  String,
    pub comment:  String,
    pub keywords: Vec<String>,
    pub exec:     String,
    pub icon:     String,
    /// `Terminal=true`: program traži terminal, pa se pokreće u njemu
    pub terminal: bool,
    pub actions:  Vec<AppAction>,
}

/// Jezici po prioritetu za `Name[..]` (sr_RS@latin, sr_RS, sr@latin, sr): uz izričito izabran jezik
/// (Postavke → Jezik) prati njega, inače sistemski `LANG`; isti jezik iz `LANG` ima prednost zbog regiona (sr_ME).
pub fn locale_keys() -> Vec<String> {
    let lang = ["LC_ALL", "LC_MESSAGES", "LANG"].iter()
        .filter_map(|v| std::env::var(v).ok()).find(|v| !v.is_empty() && v != "C" && v != "POSIX")
        .unwrap_or_default();
    // „Automatski“: nazivi programa na jeziku sistema (i kad WaveWM taj jezik nema, npr. de_DE)
    let Some(ours) = wm_i18n::explicit_language() else { return locale_keys_for(&lang) };
    if wm_i18n::normalize(&lang) == Some(ours) {
        return locale_keys_for(&lang);
    }
    match ours {
        "sr@latin" => locale_keys_for("sr_RS@latin"),
        "sr" => locale_keys_for("sr_RS"),
        "en" => Vec::new(),                    // engleski: Name bez prevoda
        other => locale_keys_for(other),       // "pt_BR" → pt_BR, pt; "de" → de
    }
}

pub fn locale_keys_for(lang: &str) -> Vec<String> {
    let (base, modifier) = match lang.split_once('@') { Some((b, m)) => (b, Some(m)), None => (lang, None) };
    let base = base.split('.').next().unwrap_or("");
    if base.is_empty() { return Vec::new(); }
    let short = base.split('_').next().unwrap_or(base);
    let mut v = Vec::new();
    if let Some(m) = modifier {
        v.push(format!("{base}@{m}"));
    }
    if base != short { v.push(base.to_string()); }
    if let Some(m) = modifier {
        v.push(format!("{short}@{m}"));
    }
    v.push(short.to_string());
    v
}

/// Srpska ćirilica u latinicu, sa velikim slovima (Љ → Lj, Џ → Dž).
pub fn cyr_to_latin(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        let r = match c {
            'а' => "a", 'б' => "b", 'в' => "v", 'г' => "g", 'д' => "d", 'ђ' => "đ", 'е' => "e", 'ж' => "ž",
            'з' => "z", 'и' => "i", 'ј' => "j", 'к' => "k", 'л' => "l", 'љ' => "lj", 'м' => "m", 'н' => "n",
            'њ' => "nj", 'о' => "o", 'п' => "p", 'р' => "r", 'с' => "s", 'т' => "t", 'ћ' => "ć", 'у' => "u",
            'ф' => "f", 'х' => "h", 'ц' => "c", 'ч' => "č", 'џ' => "dž", 'ш' => "š",
            'А' => "A", 'Б' => "B", 'В' => "V", 'Г' => "G", 'Д' => "D", 'Ђ' => "Đ", 'Е' => "E", 'Ж' => "Ž",
            'З' => "Z", 'И' => "I", 'Ј' => "J", 'К' => "K", 'Л' => "L", 'Љ' => "Lj", 'М' => "M", 'Н' => "N",
            'Њ' => "Nj", 'О' => "O", 'П' => "P", 'Р' => "R", 'С' => "S", 'Т' => "T", 'Ћ' => "Ć", 'У' => "U",
            'Ф' => "F", 'Х' => "H", 'Ц' => "C", 'Ч' => "Č", 'Џ' => "Dž", 'Ш' => "Š",
            _ => { out.push(c); continue; }
        };
        out.push_str(r);
    }
    out
}

/// Vrijednost ključa uz prevod: `Name[sr@latin]` ima prednost nad `Name`. Kad korisnik traži
/// latinicu (`@latin`), a postoji samo ćirilični prevod (`Name[sr]`), on se prebacuje u latinicu.
fn localized(pairs: &[(String, String)], key: &str, langs: &[String]) -> Option<String> {
    let wants_latin = langs.first().is_some_and(|l| l.ends_with("@latin"));
    for l in langs {
        let k = format!("{key}[{l}]");
        if let Some((_, v)) = pairs.iter().find(|(pk, _)| *pk == k) {
            return Some(if wants_latin && !l.ends_with("@latin") { cyr_to_latin(v) } else { v.clone() });
        }
    }
    pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone())
}

pub fn parse_desktop(id: &str, content: &str, langs: &[String]) -> Option<AppEntry> {
    // odeljci: [Desktop Entry] i [Desktop Action x]
    let mut sections: Vec<(String, Vec<(String, String)>)> = Vec::new();
    for line in content.lines() {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') { continue; }
        if l.starts_with('[') && l.ends_with(']') {
            sections.push((l[1..l.len() - 1].to_string(), Vec::new()));
        } else if let (Some(sec), Some((k, v))) = (sections.last_mut(), l.split_once('=')) {
            sec.1.push((k.trim().to_string(), v.trim().to_string()));
        }
    }
    let entry = &sections.iter().find(|(n, _)| n == "Desktop Entry")?.1;
    let get = |k: &str| entry.iter().find(|(pk, _)| pk == k).map(|(_, v)| v.as_str());
    if get("Type") != Some("Application") { return None; }
    if get("NoDisplay").is_some_and(|v| v.eq_ignore_ascii_case("true")) { return None; }
    if get("Hidden").is_some_and(|v| v.eq_ignore_ascii_case("true")) { return None; }
    // OnlyShowIn/NotShowIn: WaveWM nije GNOME/KDE; prikazuje se samo ako lista ne isključuje sve
    if let Some(only) = get("OnlyShowIn") {
        let ok = only.split(';').any(|d| matches!(d.trim(), "WaveWM" | "X-WaveWM"));
        if !ok { return None; }
    }
    let name_en = get("Name")?.to_string();
    let name = localized(entry, "Name", langs).unwrap_or_else(|| name_en.clone());
    let exec = clean_exec(get("Exec")?);
    if name.is_empty() || exec.is_empty() { return None; }
    let keywords = localized(entry, "Keywords", langs).unwrap_or_default()
        .split(';').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    let action_ids: Vec<String> = get("Actions").unwrap_or("").split(';')
        .map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    let actions = action_ids.iter().filter_map(|a| {
        let sec = &sections.iter().find(|(n, _)| *n == format!("Desktop Action {a}"))?.1;
        let exec = clean_exec(sec.iter().find(|(k, _)| k == "Exec")?.1.as_str());
        let name = localized(sec, "Name", langs)?;
        (!exec.is_empty() && !name.is_empty()).then_some(AppAction { name, exec })
    }).collect();
    Some(AppEntry {
        id: id.to_string(),
        name,
        name_en,
        generic: localized(entry, "GenericName", langs).unwrap_or_default(),
        comment: localized(entry, "Comment", langs).unwrap_or_default(),
        keywords,
        exec,
        icon: get("Icon").unwrap_or("").to_string(),
        terminal: get("Terminal").is_some_and(|v| v.eq_ignore_ascii_case("true")),
        actions,
    })
}

/// Ukloni field kodove iz `Exec=` (%f %F %u %U %i %c %k…). `%%` je doslovni znak '%'.
pub fn clean_exec(exec: &str) -> String {
    let mut result = String::new();
    let mut chars = exec.chars();
    while let Some(c) = chars.next() {
        if c == '%' {
            if let Some('%') = chars.next() {
                result.push('%');
            }
        } else {
            result.push(c);
        }
    }
    // uklonjeni kodovi ostavljaju višak razmaka
    result.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn scan_desktop_files() -> Vec<AppEntry> {
    let home = std::env::var("HOME").unwrap_or_default();
    let mut dirs = vec![PathBuf::from(format!("{home}/.local/share/applications"))];
    let data = std::env::var("XDG_DATA_DIRS").ok().filter(|s| !s.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    dirs.extend(data.split(':').filter(|d| !d.is_empty()).map(|d| PathBuf::from(d).join("applications")));
    dirs.push("/var/lib/flatpak/exports/share/applications".into());
    dirs.push(PathBuf::from(format!("{home}/.local/share/flatpak/exports/share/applications")));

    let langs = locale_keys();
    let mut entries = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for dir in &dirs {
        let Ok(read) = std::fs::read_dir(dir) else { continue };
        for entry in read.flatten() {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) != Some("desktop") { continue; }
            let key = p.file_name().unwrap_or_default().to_string_lossy().to_string();
            // lični fajlovi imaju prednost nad sistemskim istog imena (i lični NoDisplay skriva sistemski)
            if !seen.insert(key.clone()) { continue; }
            if let Ok(content) = std::fs::read_to_string(&p) {
                if let Some(app) = parse_desktop(&key, &content, &langs) {
                    entries.push(app);
                }
            }
        }
    }
    entries.sort_by_key(|a| a.name.to_lowercase());
    entries
}

// qterminal prvi: podrazumevani dok Alen ne napravi svoj (izbor u Postavke → Programi ima prednost)
const TERMINALS: &[&str] = &[
    "qterminal", "alacritty", "kitty", "foot", "wezterm", "konsole", "xfce4-terminal",
    "lxterminal", "urxvt", "xterm",
];

/// Terminal iz `$TERMINAL` ako je on dat, inače prvi poznati koji postoji u `PATH`-u.
pub fn find_terminal(preferred: Option<&str>, path: &str) -> Option<String> {
    if let Some(p) = preferred {
        return Some(p.trim().to_string());
    }
    TERMINALS.iter()
        .find(|name| path.split(':').filter(|d| !d.is_empty())
            .any(|dir| PathBuf::from(dir).join(name).is_file()))
        .map(|s| s.to_string())
}

/// Komanda u terminalu (`term -e komanda`); bez terminala ide sama.
pub fn in_terminal(cmd: &str) -> String {
    let path = std::env::var("PATH").unwrap_or_default();
    let preferred = std::env::var("TERMINAL").ok().filter(|t| !t.trim().is_empty());
    match find_terminal(preferred.as_deref(), &path) {
        Some(term) => format!("{} -e {}", term, cmd),
        None => {
            log::warn!("Runner: '{}' needs a terminal, but none was found", cmd);
            cmd.to_string()
        }
    }
}

/// Naredba za pokretanje; `Terminal=true` programi idu kroz terminal emulator.
pub fn launch_command(app: &AppEntry) -> String {
    if app.terminal { in_terminal(&app.exec) } else { app.exec.clone() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_percent_is_a_literal_percent() {
        assert_eq!(clean_exec("sh -c 'echo 100%%'"), "sh -c 'echo 100%'");
        assert_eq!(clean_exec("firefox %u"), "firefox");
        assert_eq!(clean_exec("gimp-2.10 %U --new-instance %f"), "gimp-2.10 --new-instance");
        assert_eq!(clean_exec("app %"), "app");
    }

    #[test]
    fn locale_keys_follow_spec_order() {
        assert_eq!(locale_keys_for("sr_RS.UTF-8@latin"), vec!["sr_RS@latin", "sr_RS", "sr@latin", "sr"]);
        assert_eq!(locale_keys_for("sr_RS.UTF-8"), vec!["sr_RS", "sr"]);
        assert_eq!(locale_keys_for("en"), vec!["en"]);
        assert!(locale_keys_for("").is_empty());
    }

    #[test]
    fn desktop_entry_with_translation_keywords_and_actions() {
        let src = "[Desktop Entry]\nType=Application\nName=Firefox\nName[sr@latin]=Fajerfoks\nGenericName=Web Browser\nGenericName[sr@latin]=Veb pregledač\nKeywords=Internet;WWW;Browser;\nExec=firefox %u\nIcon=firefox\nActions=new-window;private;\n\n[Desktop Action new-window]\nName=New Window\nName[sr@latin]=Novi prozor\nExec=firefox --new-window %u\n\n[Desktop Action private]\nName=New Private Window\nExec=firefox --private-window %u\n";
        let langs = locale_keys_for("sr_RS.UTF-8@latin");
        let a = parse_desktop("firefox.desktop", src, &langs).unwrap();
        assert_eq!((a.name.as_str(), a.name_en.as_str()), ("Fajerfoks", "Firefox"));
        assert_eq!(a.generic, "Veb pregledač");
        assert_eq!(a.keywords, vec!["Internet", "WWW", "Browser"]);
        assert_eq!(a.icon, "firefox");
        assert_eq!(a.exec, "firefox");
        assert_eq!(a.actions, vec![
            AppAction { name: "Novi prozor".into(), exec: "firefox --new-window".into() },
            AppAction { name: "New Private Window".into(), exec: "firefox --private-window".into() },
        ]);
    }

    #[test]
    fn cyrillic_only_translation_becomes_latin_for_latin_users() {
        let src = "[Desktop Entry]\nType=Application\nName=Writer\nComment[sr]=Направите документ, Љиља\nExec=w\n";
        let a = parse_desktop("w.desktop", src, &locale_keys_for("sr_RS.UTF-8@latin")).unwrap();
        assert_eq!(a.comment, "Napravite dokument, Ljilja");
        let b = parse_desktop("w.desktop", src, &locale_keys_for("sr_RS.UTF-8")).unwrap();
        assert_eq!(b.comment, "Направите документ, Љиља");                // ćirilični korisnik ostaje na ćirilici
        assert_eq!(cyr_to_latin("Џеп ЋУП ђак"), "Džep ĆUP đak");
    }

    #[test]
    fn hidden_nodisplay_other_desktops_and_links_are_skipped() {
        for extra in ["NoDisplay=true", "Hidden=true", "Type=Link", "OnlyShowIn=GNOME;"] {
            let src = if extra.starts_with("Type") {
                format!("[Desktop Entry]\nName=X\nExec=x\n{}\n", extra)
            } else {
                format!("[Desktop Entry]\nType=Application\nName=X\nExec=x\n{}\n", extra)
            };
            assert!(parse_desktop("x.desktop", &src, &[]).is_none(), "{}", extra);
        }
        let ok = parse_desktop("x.desktop", "[Desktop Entry]\nType=Application\nName=X\nExec=x\nTerminal=true\n", &[]).unwrap();
        assert!(ok.terminal);
    }

    #[test]
    fn terminal_lookup() {
        assert_eq!(find_terminal(Some("kitty"), ""), Some("kitty".to_string()));
        let dir = std::env::temp_dir().join(format!("runner_term_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("foot"), b"").unwrap();
        assert_eq!(find_terminal(None, dir.to_str().unwrap()), Some("foot".to_string()));
        assert_eq!(find_terminal(None, "/nema/ovog/dira"), None);
        std::fs::remove_dir_all(&dir).ok();
    }
}
