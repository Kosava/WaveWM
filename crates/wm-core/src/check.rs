// crates/wm-core/src/check.rs

//! `wavewm --check-config`: provjera config.toml, appearance.toml i teme bez pokretanja WM-a.
//! Ništa ne piše na disk i ne treba X server. Izlazni kod: 0 = može da se pokrene (moguća
//! upozorenja), 1 = ima grešaka.

use std::path::Path;

use crate::keys::{parse_combo, KeyAction};

/// Postoji li program iz komande (prva riječ) u `PATH`-u ili na zadatoj putanji.
/// Za komande koje se ne mogu provjeriti (promjenljive, `~`, prazna) vraća `true`.
pub fn program_exists(cmd: &str) -> bool {
    let first = cmd.split_whitespace().next().unwrap_or("");
    if first.is_empty() || first.starts_with(['$', '~']) || first.contains('=') {
        return true;
    }
    let is_exec = |p: &Path| {
        use std::os::unix::fs::PermissionsExt;
        p.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    };
    if first.contains('/') {
        return is_exec(Path::new(first));
    }
    std::env::var_os("PATH")
        .map(|paths| std::env::split_paths(&paths).any(|d| is_exec(&d.join(first))))
        .unwrap_or(true)
}

/// Pokreni provjeru, ispiši izvještaj i vrati izlazni kod.
pub fn run() -> i32 {
    let mut r = wm_config::check_files();
    println!("wavewm {} — configuration check", env!("CARGO_PKG_VERSION"));
    println!("  config.toml:     {}", r.config_path.display());
    println!("  appearance.toml: {}", r.appearance_path.display());

    if let Some(cfg) = r.config.clone() {
        // tema
        let themes = wm_theme::ThemeLoader::load();
        match themes.loaded_from() {
            None => r.warnings.push("themes.toml cannot be loaded — the built-in theme will be used".into()),
            Some(_) => {
                if !themes.available().contains(&cfg.theme.name.as_str()) {
                    r.warnings.push(format!("theme '{}' is not in themes.toml — '{}' will be used",
                        cfg.theme.name, themes.default_name()));
                }
            }
        }

        // prečice
        let keybinds = cfg.effective_keybinds();
        let mut combos: Vec<_> = keybinds.iter().collect();
        combos.sort();
        for (combo, action) in &combos {
            if parse_combo(combo).is_none() {
                r.warnings.push(format!("shortcut '{}': the key combination cannot be parsed", combo));
            }
            match KeyAction::parse(action) {
                None => r.warnings.push(format!("shortcut '{}': unknown action '{}'", combo, action)),
                Some(KeyAction::Exec(cmd)) if !program_exists(&cmd) => r.warnings.push(
                    format!("shortcut '{}': program '{}' not found in PATH", combo,
                        cmd.split_whitespace().next().unwrap_or(""))),
                _ => {}
            }
        }

        // autostart i meni
        let apps = crate::appearance::autostart_apps(&cfg.autostart.apps, &cfg.appearance);
        for app in &apps {
            if !program_exists(app) {
                r.warnings.push(format!("autostart: program '{}' not found in PATH",
                    app.split_whitespace().next().unwrap_or("")));
            }
        }
        let menu = cfg.general.root_menu_command.trim();
        if !menu.is_empty() && !program_exists(menu) {
            r.warnings.push(format!("root_menu_command: program '{}' not found in PATH", menu));
        }

        let names = cfg.workspace_names();
        println!("  theme:           {}", cfg.theme.name);
        println!("  language:        {} ({})", wm_i18n::language(), wm_i18n::language_name(wm_i18n::language()));
        let all: Vec<&str> = wm_i18n::LANGUAGES.iter().map(|(c, _)| *c).collect();
        println!("  available:       {}", all.join(", "));
        println!("  workspaces:      {} ({})", names.len(), names.join(", "));
        println!("  shortcuts:       {}", keybinds.len());
        println!("  autostart:       {}", apps.len());
        println!("  rules:           {}", cfg.appearance.rules.len());
    }

    println!();
    for n in &r.notes {
        println!("  · {}", n);
    }
    if !r.errors.is_empty() {
        println!("ERRORS ({}):", r.errors.len());
        for e in &r.errors { println!("  ✗ {}", e); }
    }
    if !r.warnings.is_empty() {
        println!("WARNINGS ({}):", r.warnings.len());
        for w in &r.warnings { println!("  ! {}", w); }
    }
    if r.errors.is_empty() && r.warnings.is_empty() {
        println!("Everything looks good.");
    } else if r.errors.is_empty() {
        println!("\nIt will run, but have a look at the warnings.");
    } else {
        println!("\nFix the errors before starting.");
    }
    if r.errors.is_empty() { 0 } else { 1 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn program_lookup() {
        assert!(program_exists("sh -c 'echo'"));
        assert!(program_exists("/bin/sh"));
        assert!(!program_exists("definitivno-ne-postoji-xyz --arg"));
        assert!(!program_exists("/nema/ovog/programa"));
        assert!(program_exists("$EDITOR fajl"));       // ne može da se proveri → ne prijavljuje
        assert!(program_exists("FOO=1 firefox"));
        assert!(program_exists(""));
    }
}
