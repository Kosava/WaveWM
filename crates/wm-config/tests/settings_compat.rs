//! Fajl koji piše `wavewm-settings` (Qt, vlastiti TOML pisač) mora se ispravno čitati u WM-u (toml crate).
//! Fixture je stvarni izlaz Backend::save() sa svim sekcijama i „zlobnim“ stringovima
//! (navodnici, zarezi i `]` unutar komandi, razmaci u putanjama).

use std::path::Path;

use wm_config::Appearance;

#[test]
fn appearance_written_by_settings_app_parses() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/appearance_from_settings.toml");
    let a = Appearance::load_from(&path);

    assert_eq!(a.theme.as_deref(), Some("dracula"));
    assert_eq!(a.wallpaper.path, "/home/a/slike/sl ika \"x\".jpg");
    assert_eq!(a.font.family, "Inter");
    assert_eq!(a.font.size, 11.0);
    assert!(a.font.render && a.font.antialias);
    assert_eq!(a.font.hinting, "full");
    assert_eq!(a.font.subpixel, "bgr");
    assert_eq!(a.font.lcd_filter, "light");
    assert_eq!(a.font.dpi, 110);
    assert_eq!(a.icons.theme, "Papirus");
    assert_eq!(
        a.autostart.apps,
        vec!["sh -c 'sleep 2; wavepanel, x]'", "feh --bg-fill \"$HOME/a b.jpg\""]
    );
    assert_eq!(a.shortcuts.get("super+b").map(String::as_str), Some("exec:firefox"));
    assert_eq!(a.shortcuts.get("super+f").map(String::as_str), Some("exec:sh -c 'thunar \"$HOME/a b\"'"));
    assert_eq!(a.shortcuts.get("super+h").map(String::as_str), Some("none"));
    assert_eq!(a.behavior.focus_follows_mouse, Some(false));
    assert_eq!(a.behavior.click_to_focus, Some(true));
    assert_eq!(a.behavior.snap_on_drag, Some(false));
    assert_eq!(a.behavior.root_menu, Some(true));
    assert!(a.keyboard.apply);
    assert_eq!(a.keyboard.layouts, "us,rs");
    assert_eq!(a.keyboard.variants, ",latin");
    assert_eq!(a.keyboard.options, "grp:alt_shift_toggle,caps:escape");
    assert!(a.desktop.icons);
    assert_eq!(a.desktop.mode, "free");
    assert_eq!(a.desktop.size, 72);
    assert_eq!(a.desktop.folder, "/tmp/Desk top");
}
