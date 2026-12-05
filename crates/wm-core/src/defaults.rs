//! Podrazumijevani programi: terminal, web pretraživač i menadžer fajlova.
//!
//! Izvori, istim redom kao ostatak Linux desktopa (pa isto važi i za `xdg-open`, GTK, Qt):
//! - **pretraživač i fajlovi**: `mimeapps.list` po XDG specifikaciji (`[Default Applications]`,
//!   `x-scheme-handler/https`, `inode/directory`…): `~/.config`, pa `$XDG_CONFIG_DIRS`, pa
//!   `~/.local/share/applications` i `$XDG_DATA_DIRS/applications`;
//! - **terminal** (za njega nema MIME tipa): `[apps] terminal` iz `appearance.toml`, pa
//!   `~/.config/xdg-terminals.list` (xdg-terminal-exec), pa `$TERMINAL`, pa prvi poznati u `PATH`-u.
//!
//! Postavke → „Podrazumevani programi“ pišu `mimeapps.list`, `xdg-terminals.list` i `[apps]`.
//! Prečice `app:terminal`, `app:browser`, `app:files` i `wavewm --launch ULOGA` koriste ovo.

use std::path::{Path, PathBuf};

use crate::runner::apps::{clean_exec, find_terminal};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Terminal,
    Browser,
    Files,
}

impl Role {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim() {
            "terminal" => Some(Self::Terminal),
            "browser" | "web" => Some(Self::Browser),
            "files" | "filemanager" => Some(Self::Files),
            _ => None,
        }
    }

    /// MIME tipovi po kojima se program traži u `mimeapps.list` (prvi koji ima program važi).
    fn mime_types(self) -> &'static [&'static str] {
        match self {
            Self::Terminal => &[],
            Self::Browser => &["x-scheme-handler/https", "x-scheme-handler/http", "text/html"],
            Self::Files => &["inode/directory"],
        }
    }

    /// Ako ništa nije podešeno: poznati programi redom (prvi koji postoji u `PATH`-u).
    fn fallbacks(self) -> &'static [&'static str] {
        match self {
            Self::Terminal => &[],
            Self::Browser => &["firefox", "librewolf", "chromium", "google-chrome-stable", "brave", "vivaldi-stable",
                               "epiphany", "falkon", "qutebrowser"],
            Self::Files => &["thunar", "pcmanfm-qt", "pcmanfm", "dolphin", "nautilus", "nemo", "caja", "spacefm"],
        }
    }
}

/// Folderi u kojima se traže `.desktop` fajlovi (lični prvi).
pub fn application_dirs(home: &str) -> Vec<PathBuf> {
    let data_home = std::env::var("XDG_DATA_HOME").ok().filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("{home}/.local/share"));
    let mut dirs = vec![PathBuf::from(data_home).join("applications")];
    let data = std::env::var("XDG_DATA_DIRS").ok().filter(|s| !s.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    dirs.extend(data.split(':').filter(|d| !d.is_empty()).map(|d| PathBuf::from(d).join("applications")));
    dirs.push("/var/lib/flatpak/exports/share/applications".into());
    dirs.push(PathBuf::from(format!("{home}/.local/share/flatpak/exports/share/applications")));
    dirs
}

/// `mimeapps.list` fajlovi po prioritetu (XDG MIME Applications spec).
pub fn mimeapps_files(home: &str) -> Vec<PathBuf> {
    let config_home = std::env::var("XDG_CONFIG_HOME").ok().filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("{home}/.config"));
    let mut files = vec![PathBuf::from(config_home).join("mimeapps.list")];
    let config_dirs = std::env::var("XDG_CONFIG_DIRS").ok().filter(|s| !s.is_empty())
        .unwrap_or_else(|| "/etc/xdg".into());
    files.extend(config_dirs.split(':').filter(|d| !d.is_empty()).map(|d| PathBuf::from(d).join("mimeapps.list")));
    files.extend(application_dirs(home).into_iter().map(|d| d.join("mimeapps.list")));
    files
}

/// Programi iz `[Default Applications]` za dati MIME tip, redom (`a.desktop;b.desktop;`).
pub fn defaults_in(text: &str, mime: &str) -> Vec<String> {
    let mut in_section = false;
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            in_section = t == "[Default Applications]";
            continue;
        }
        if !in_section { continue; }
        if let Some((k, v)) = t.split_once('=') {
            if k.trim() == mime {
                return v.split(';').map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect();
            }
        }
    }
    Vec::new()
}

/// Putanja `.desktop` fajla sa datim ID-em (npr. `org.kde.dolphin.desktop`; `kde-x.desktop` je i `kde/x.desktop`).
pub fn find_desktop(id: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    let nested = id.replacen('-', "/", 1);
    dirs.iter()
        .flat_map(|d| [d.join(id), d.join(&nested)])
        .find(|p| p.is_file())
}

/// `Exec` iz `.desktop` fajla, bez `%u`/`%F` kodova; `None` ako nije program ili je skriven (`Hidden`).
pub fn desktop_exec(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut in_entry = false;
    let (mut exec, mut hidden) = (None, false);
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            in_entry = t == "[Desktop Entry]";
            continue;
        }
        if !in_entry { continue; }
        if let Some(v) = t.strip_prefix("Exec=") { exec = Some(clean_exec(v)); }
        if t == "Hidden=true" { hidden = true; }
    }
    exec.filter(|e| !e.is_empty() && !hidden)
}

/// Komanda za program iz `mimeapps.list` za uloge pretraživača i fajlova.
fn from_mimeapps(role: Role, home: &str) -> Option<String> {
    let dirs = application_dirs(home);
    let texts: Vec<String> = mimeapps_files(home).iter()
        .filter_map(|f| std::fs::read_to_string(f).ok())
        .collect();
    for mime in role.mime_types() {
        for text in &texts {
            for id in defaults_in(text, mime) {
                if let Some(exec) = find_desktop(&id, &dirs).and_then(|p| desktop_exec(&p)) {
                    return Some(exec);
                }
            }
        }
    }
    None
}

/// Terminal izabran u postavkama ili po xdg-terminal-exec listi.
fn configured_terminal(configured: &str, home: &str) -> Option<String> {
    let dirs = application_dirs(home);
    let resolve = |v: &str| -> Option<String> {
        let v = v.trim();
        if v.is_empty() { return None; }
        if v.ends_with(".desktop") { find_desktop(v, &dirs).and_then(|p| desktop_exec(&p)) } else { Some(v.to_string()) }
    };
    if let Some(t) = resolve(configured) { return Some(t); }
    let config_home = std::env::var("XDG_CONFIG_HOME").ok().filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("{home}/.config"));
    let list = std::fs::read_to_string(Path::new(&config_home).join("xdg-terminals.list")).unwrap_or_default();
    list.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with('-'))
        .find_map(|l| resolve(l.trim_start_matches('+')))
}

fn in_path(name: &str, path: &str) -> bool {
    path.split(':').filter(|d| !d.is_empty()).any(|d| Path::new(d).join(name).is_file())
}

/// Komanda za ulogu. `configured_terminal` = `[apps] terminal` iz `appearance.toml`.
pub fn command(role: Role, configured_terminal_value: &str) -> Option<String> {
    let home = std::env::var("HOME").unwrap_or_default();
    let path = std::env::var("PATH").unwrap_or_default();
    match role {
        Role::Terminal => configured_terminal(configured_terminal_value, &home)
            .or_else(|| {
                let env = std::env::var("TERMINAL").ok().filter(|t| !t.trim().is_empty());
                find_terminal(env.as_deref(), &path)
            }),
        Role::Browser | Role::Files => from_mimeapps(role, &home).or_else(|| {
            role.fallbacks().iter().find(|n| in_path(n, &path)).map(|s| s.to_string())
        }),
    }
}

/// Programi koje WM pokreće (autostart, prečice, runner, meni) dobijaju `$TERMINAL` po postavkama,
/// pa i oni koji traže terminal (Terminal=true, `> komanda`) otvaraju izabrani.
pub fn export_terminal(configured: &str) {
    let home = std::env::var("HOME").unwrap_or_default();
    if let Some(t) = configured_terminal(configured, &home) {
        log::info!("Default terminal: {}", t);
        std::env::set_var("TERMINAL", t);
    }
}

/// `wavewm --launch terminal|browser|files [--print]`: pokreni (ili samo ispiši) podrazumijevani program.
pub fn cli(args: &[String]) -> i32 {
    let Some(role) = args.first().and_then(|a| Role::parse(a)) else {
        eprintln!("Usage: wavewm --launch terminal|browser|files [--print]");
        return 2;
    };
    let configured = wm_config::ConfigLoader::load()
        .map(|l| l.config.appearance.apps.terminal.clone())
        .unwrap_or_default();
    let Some(cmd) = command(role, &configured) else {
        eprintln!("wavewm: no application found for '{}'", args[0]);
        return 1;
    };
    if args.iter().any(|a| a == "--print") {
        println!("{cmd}");
        return 0;
    }
    export_terminal(&configured);
    match std::process::Command::new("sh").arg("-c").arg(format!("exec {cmd}")).spawn() {
        Ok(_) => 0,
        Err(e) => { eprintln!("wavewm: {cmd}: {e}"); 1 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_default_applications_section_only() {
        let text = "[Added Associations]\nx-scheme-handler/https=chromium.desktop;\n\n\
                    [Default Applications]\nx-scheme-handler/https=firefox.desktop;chromium.desktop;\ninode/directory=thunar.desktop\n";
        assert_eq!(defaults_in(text, "x-scheme-handler/https"), vec!["firefox.desktop", "chromium.desktop"]);
        assert_eq!(defaults_in(text, "inode/directory"), vec!["thunar.desktop"]);
        assert!(defaults_in(text, "text/plain").is_empty());
    }

    #[test]
    fn resolves_desktop_files_and_exec() {
        let dir = std::env::temp_dir().join(format!("wavewm-defaults-{}", std::process::id()));
        let apps = dir.join("applications");
        std::fs::create_dir_all(apps.join("kde")).unwrap();
        std::fs::write(apps.join("firefox.desktop"), "[Desktop Entry]\nType=Application\nName=Firefox\nExec=firefox %u\n\n[Desktop Action new]\nExec=firefox --new-window\n").unwrap();
        std::fs::write(apps.join("kde/dolphin.desktop"), "[Desktop Entry]\nName=Dolphin\nExec=dolphin %u\n").unwrap();
        std::fs::write(apps.join("gone.desktop"), "[Desktop Entry]\nName=X\nExec=x\nHidden=true\n").unwrap();
        let dirs = vec![apps.clone()];
        assert_eq!(find_desktop("firefox.desktop", &dirs).and_then(|p| desktop_exec(&p)).as_deref(), Some("firefox"));
        assert_eq!(find_desktop("kde-dolphin.desktop", &dirs).and_then(|p| desktop_exec(&p)).as_deref(), Some("dolphin"));
        assert_eq!(find_desktop("gone.desktop", &dirs).and_then(|p| desktop_exec(&p)), None);
        assert_eq!(find_desktop("nema.desktop", &dirs), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn roles_parse() {
        assert_eq!(Role::parse("terminal"), Some(Role::Terminal));
        assert_eq!(Role::parse("browser"), Some(Role::Browser));
        assert_eq!(Role::parse("files"), Some(Role::Files));
        assert_eq!(Role::parse("torrent"), None);
    }
}
