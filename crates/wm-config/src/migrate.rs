//! Prelazak sa starog imena (LinuxWM) na WaveWM.
//!
//! Pri prvom pokretanju WaveWM-a stari folderi (`~/.config/linuxwm`, `~/.local/state/linuxwm`,
//! `~/.local/share/linuxwm`, `~/.cache/linuxwm`) se premeštaju u `…/wavewm`, a na starom mestu ostaje simbolička veza
//! (skripte koje pokazuju na stari folder i dalje rade). U `config.toml`, `appearance.toml` i `menu.toml` stare
//! komande (`linuxwm-menu`, `linuxwm --shot` …) postaju nove; putanje (npr. `/home/x/linuxwm/slika.jpg`) se ne diraju.
//! Postojeći `…/wavewm` se nikad ne prepisuje.

use std::path::{Path, PathBuf};

const OLD: &str = "linuxwm";
const NEW: &str = "wavewm";

/// Osnovni XDG folderi: (promenljiva okruženja, podrazumevano ispod $HOME)
const BASES: [(&str, &str); 4] = [
    ("XDG_CONFIG_HOME", ".config"),
    ("XDG_STATE_HOME", ".local/state"),
    ("XDG_DATA_HOME", ".local/share"),
    ("XDG_CACHE_HOME", ".cache"),
];

fn base_dirs(home: &Path) -> Vec<PathBuf> {
    BASES
        .iter()
        .map(|(var, def)| match std::env::var_os(var) {
            Some(v) if !v.is_empty() => PathBuf::from(v),
            _ => home.join(def),
        })
        .collect()
}

/// Premesti stare foldere; vraća listu premeštenih (`stari → novi`). Bezbedno je zvati pri svakom startu.
pub fn migrate_from_linuxwm() -> Vec<(PathBuf, PathBuf)> {
    let Some(home) = dirs::home_dir() else { return Vec::new() };
    let bases = base_dirs(&home);
    let moved = migrate_in(&bases);
    // podešavanja su upravo preneta: i WavePanelova dugmad Zaključaj/Odjava zovu stara imena
    if moved.iter().any(|(old, _)| old.parent() == Some(bases[0].as_path())) {
        fix_wavepanel(&bases[0]);
    }
    moved
}

/// WavePanel (`~/.config/wavepanel-qt/config.toml`): `lock_command`/`logout_command` sa starim imenima
/// (`linuxwm-lock`, `pkill -TERM -x linuxwm`) prelaze na nova. Bez ovoga bi „Odjava“ iz panela posle
/// prelaska tiho prestala da radi (pkill traži proces `linuxwm`, a WM se sada zove `wavewm`).
/// Menjaju se samo ta dva ključa; stari fajl ostaje kao `config.toml.linuxwm-bak`.
pub fn fix_wavepanel(config_base: &Path) -> bool {
    let path = config_base.join("wavepanel-qt/config.toml");
    let Ok(text) = std::fs::read_to_string(&path) else { return false };
    let fixed: Vec<String> = text
        .split_inclusive('\n')
        .map(|line| {
            let key = line.trim_start();
            if key.starts_with("lock_command") || key.starts_with("logout_command") {
                fix_commands(line)
            } else {
                line.to_string()
            }
        })
        .collect();
    let fixed = fixed.concat();
    if fixed == text {
        return false;
    }
    let backup = path.with_extension("toml.linuxwm-bak");
    let tmp = path.with_extension("toml.wavewm-tmp");
    let ok = std::fs::copy(&path, &backup).is_ok()
        && std::fs::write(&tmp, &fixed).is_ok()
        && std::fs::rename(&tmp, &path).is_ok();
    if ok {
        log::info!("[migration] WavePanel lock/logout commands updated in {}", path.display());
    }
    ok
}

pub fn migrate_in(bases: &[PathBuf]) -> Vec<(PathBuf, PathBuf)> {
    let mut moved = Vec::new();
    for base in bases {
        let old = base.join(OLD);
        let new = base.join(NEW);
        // samo pravi folder (ne veza koju smo ranije ostavili) i samo ako novog još nema
        let is_real_dir = std::fs::symlink_metadata(&old).map(|m| m.is_dir()).unwrap_or(false);
        if !is_real_dir || new.exists() {
            continue;
        }
        if let Err(e) = std::fs::rename(&old, &new) {
            log::warn!("[migration] {} → {}: {e}", old.display(), new.display());
            continue;
        }
        #[cfg(unix)]
        let _ = std::os::unix::fs::symlink(NEW, &old);
        log::info!("[migration] {} → {}", old.display(), new.display());
        moved.push((old, new.clone()));
        // folder podešavanja (ostali nemaju ove fajlove)
        {
            for name in ["config.toml", "appearance.toml", "menu.toml"] {
                let p = new.join(name);
                if let Ok(text) = std::fs::read_to_string(&p) {
                    let fixed = fix_commands(&text);
                    let tmp = p.with_extension("toml.wavewm-tmp");
                    if fixed != text && std::fs::write(&tmp, fixed).is_ok() && std::fs::rename(&tmp, &p).is_ok() {
                        log::info!("[migration] old commands replaced in {}", p.display());
                    }
                }
            }
        }
    }
    moved
}

/// `linuxwm`, `linuxwm-menu`… kao komanda → `wavewm…`; deo putanje ili reči ostaje.
pub fn fix_commands(text: &str) -> String {
    let is_word = |c: char| c.is_alphanumeric() || matches!(c, '_' | '/' | '.' | '-');
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find(OLD) {
        let before = rest[..i].chars().next_back();
        let after_tail = &rest[i + OLD.len()..];
        // posle imena: kraj reči, ili `-ime` komponente pa kraj reči
        let suffix_len = if let Some(s) = after_tail.strip_prefix('-') {
            let n = s.chars().take_while(|c| c.is_ascii_lowercase()).map(char::len_utf8).sum::<usize>();
            if n > 0 { 1 + n } else { 0 }
        } else {
            0
        };
        let after = after_tail[suffix_len..].chars().next();
        let standalone = before.is_none_or(|c| !is_word(c)) && after.is_none_or(|c| !is_word(c));
        out.push_str(&rest[..i]);
        out.push_str(if standalone { NEW } else { OLD });
        rest = &rest[i + OLD.len()..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_change_paths_do_not() {
        let t = "root_menu_command = \"linuxwm-menu\"\n\"print\" = \"exec:linuxwm --shot area\"\n\
                 path = \"/home/alen/linuxwm/slika.jpg\"\nsaver_command = \"~/linuxwm-cuvar.sh\"\nx = \"mylinuxwm\"\n";
        let f = fix_commands(t);
        assert!(f.contains("\"wavewm-menu\""));
        assert!(f.contains("exec:wavewm --shot area"));
        assert!(f.contains("/home/alen/linuxwm/slika.jpg"));
        assert!(f.contains("~/linuxwm-cuvar.sh"));
        assert!(f.contains("mylinuxwm"));
        assert_eq!(fix_commands("linuxwm"), "wavewm");
    }

    #[test]
    fn wavepanel_lock_and_logout_follow_the_rename() {
        let tmp = std::env::temp_dir().join(format!("wavewm-wp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join("wavepanel-qt")).unwrap();
        let conf = "[plugins.menu]\nlock_command = \"linuxwm-lock\"\nlogout_command = \"pkill -TERM -x linuxwm\"\n\
                    icon = \"/home/a/linuxwm/logo.png\"\n[plugins.launcher]\ncommand = \"linuxwm --shot\"\n";
        std::fs::write(tmp.join("wavepanel-qt/config.toml"), conf).unwrap();
        assert!(fix_wavepanel(&tmp));
        let after = std::fs::read_to_string(tmp.join("wavepanel-qt/config.toml")).unwrap();
        assert!(after.contains("lock_command = \"wavewm-lock\""));
        assert!(after.contains("logout_command = \"pkill -TERM -x wavewm\""));
        assert!(after.contains("/home/a/linuxwm/logo.png") && after.contains("command = \"linuxwm --shot\""));   // ostalo netaknuto
        assert_eq!(std::fs::read_to_string(tmp.join("wavepanel-qt/config.toml.linuxwm-bak")).unwrap(), conf);
        assert!(!fix_wavepanel(&tmp));                                  // drugi put: ništa
        assert!(!fix_wavepanel(&tmp.join("nema")));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn moves_once_and_leaves_link() {
        let tmp = std::env::temp_dir().join(format!("wavewm-migr-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let cfg = tmp.join(".config");
        let state = tmp.join(".local/state");
        std::fs::create_dir_all(cfg.join("linuxwm")).unwrap();
        std::fs::create_dir_all(state.join("linuxwm")).unwrap();
        std::fs::create_dir_all(state.join("wavewm")).unwrap();          // novi već postoji: ne dira se
        std::fs::write(cfg.join("linuxwm/config.toml"), "root_menu_command = \"linuxwm-menu\"\n").unwrap();
        std::fs::write(state.join("linuxwm/x"), "stari").unwrap();
        let moved = migrate_in(&[cfg.clone(), state.clone(), tmp.join(".cache")]);
        assert_eq!(moved.len(), 1);
        assert!(cfg.join("wavewm/config.toml").exists());
        assert!(std::fs::symlink_metadata(cfg.join("linuxwm")).unwrap().file_type().is_symlink());
        assert!(cfg.join("linuxwm/config.toml").exists());                 // stara putanja i dalje radi
        assert!(std::fs::read_to_string(cfg.join("wavewm/config.toml")).unwrap().contains("wavewm-menu"));
        assert!(state.join("linuxwm/x").exists() && !state.join("wavewm/x").exists());
        assert!(migrate_in(&[cfg.clone(), state.clone()]).is_empty());   // drugi put: ništa
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
