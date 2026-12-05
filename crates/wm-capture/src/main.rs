// crates/wm-capture/src/main.rs

//! `wavewm-capture` — dijalog za snimanje ekrana koji otvara taster Print.
//!
//! Napisan u Rustu i Slintu (bez Qt-a), boje/font/zaobljenje uzima iz trenutne teme WM-a.
//! Sam ne snima ništa: kad korisnik izabere, dijalog se zatvori i pokrene
//! `wavewm --shot …` / `wavewm --record …` (isti kod kao i za direktne prečice).

#[macro_use]
extern crate wm_i18n;

use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;

use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt};

slint::include_modules!();

/// Šta je korisnik izabrao (pamti se za sljedeći put).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Choice {
    pub mode: u8,       // 0 ekran, 1 prozor, 2 oblast
    pub video: bool,
    pub delay: u32,
}

impl Choice {
    pub fn mode_name(&self) -> &'static str {
        match self.mode {
            1 => "window",
            2 => "area",
            _ => "full",
        }
    }

    /// Zapis u stanje: `mode=2 video=0 delay=3`
    pub fn serialize(&self) -> String {
        format!("mode={} video={} delay={}\n", self.mode, self.video as u8, self.delay)
    }

    /// Nepoznato ili pokvareno se tiho zamjenjuje podrazumijevanim vrijednostima.
    pub fn parse(text: &str, default_delay: u32) -> Self {
        let mut c = Choice { mode: 0, video: false, delay: default_delay.min(60) };
        for part in text.split_whitespace() {
            let (k, v) = match part.split_once('=') { Some(p) => p, None => continue };
            match (k, v.parse::<u32>()) {
                ("mode", Ok(m)) if m <= 2 => c.mode = m as u8,
                ("video", Ok(v)) => c.video = v == 1,
                ("delay", Ok(d)) => c.delay = d.min(60),
                _ => {}
            }
        }
        c
    }
}

/// Argumenti za `wavewm`: `--shot area --delay 3` ili `--record window --window 0x…`.
pub fn shot_args(c: &Choice, window: Option<u32>) -> Vec<String> {
    let mut a = vec![if c.video { "--record" } else { "--shot" }.to_string(), c.mode_name().to_string()];
    a.push("--delay".into());
    a.push(c.delay.to_string());
    if c.mode == 1 {
        if let Some(w) = window {
            a.push("--window".into());
            a.push(w.to_string());
        }
    }
    a
}

/// Tekst na akcentnoj boji: taman na svijetloj, svijetao na tamnoj.
pub fn text_on(c: wm_theme::Rgb) -> wm_theme::Rgb {
    let lum = 0.2126 * c.r as f64 + 0.7152 * c.g as f64 + 0.0722 * c.b as f64;
    if lum > 150.0 { wm_theme::Rgb { r: 20, g: 20, b: 28 } } else { wm_theme::Rgb { r: 255, g: 255, b: 255 } }
}

fn col(c: wm_theme::Rgb) -> slint::Color {
    slint::Color::from_rgb_u8(c.r, c.g, c.b)
}

fn state_file() -> PathBuf {
    let base = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/state"));
    base.join("wavewm/capture-last")
}

/// Snimanje u toku (isti PID fajl kao `wavewm --record`, v. `wm_config::recording`).
fn recording_active() -> bool {
    wm_config::recording::active().is_some()
}

fn in_path(prog: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(prog).is_file()))
}

/// `wavewm` iz istog foldera kao ovaj program (razvoj), inače iz PATH-a.
fn wavewm_bin() -> PathBuf {
    std::env::current_exe().ok()
        .and_then(|p| p.parent().map(|d| d.join("wavewm")))
        .filter(|p| p.is_file())
        .unwrap_or_else(|| PathBuf::from("wavewm"))
}

/// Aktivni prozor u trenutku pritiska Print (prije nego što se dijalog pojavi i sam postane aktivan)
/// i njegov naslov.
fn active_window() -> Option<(u32, String)> {
    let (conn, num) = x11rb::connect(None).ok()?;
    let root = conn.setup().roots[num].root;
    let atom = |n: &str| conn.intern_atom(false, n.as_bytes()).ok()?.reply().ok().map(|r| r.atom);
    let active = conn.get_property(false, root, atom("_NET_ACTIVE_WINDOW")?, AtomEnum::WINDOW, 0, 1).ok()?.reply().ok()?;
    let w = active.value32()?.next().filter(|&w| w != 0)?;
    let utf8 = atom("UTF8_STRING")?;
    let title = conn.get_property(false, w, atom("_NET_WM_NAME")?, utf8, 0, 256).ok()
        .and_then(|c| c.reply().ok())
        .filter(|r| !r.value.is_empty())
        .or_else(|| conn.get_property(false, w, AtomEnum::WM_NAME, AtomEnum::STRING, 0, 256).ok()?.reply().ok())
        .map(|r| String::from_utf8_lossy(&r.value).into_owned())
        .unwrap_or_default();
    Some((w, title))
}

fn palette(theme: &wm_theme::Theme, font: &str) -> Palette {
    Palette {
        bg: col(theme.bg),
        bg_alt: col(theme.bg_alt),
        bg_hover: col(theme.bg_hover),
        accent: col(theme.accent),
        accent_fg: col(text_on(theme.accent)),
        fg: col(theme.fg),
        fg_dim: col(theme.fg_dim),
        border: col(theme.border),
        danger: col(theme.danger),
        radius: (theme.corner_radius.clamp(4, 14)) as f32,
        font: font.into(),
        font_size: theme.font_size.clamp(9.0, 16.0) as f32 + 3.0,
    }
}

fn main() {
    wm_i18n::init();
    if std::env::args().any(|a| a == "-V" || a == "--version") {
        println!("wavewm-capture {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    if std::env::args().any(|a| a == "-h" || a == "--help") {
        println!("wavewm-capture — screenshot dialog (Print)\n\nUsage: wavewm-capture [--window ID]\n\n\
                  Picks the whole screen, the active window or an area, picture or video, and an optional delay,\n\
                  then runs wavewm --shot / --record.");
        return;
    }
    // aktivni prozor se čita prije nego što se pojavi dijalog
    let active = active_window();

    let config = wm_config::ConfigLoader::load().map(|l| l.config).ok();
    let themes = wm_theme::ThemeLoader::load();
    let theme_name = config.as_ref().map(|c| c.theme.name.clone()).unwrap_or_default();
    let theme = themes.get(&theme_name).clone();
    let appearance = config.as_ref().map(|c| c.appearance.clone()).unwrap_or_default();
    let font = if appearance.font.family.trim().is_empty() { theme.font.clone() } else { appearance.font.family.trim().to_string() };
    let font = font.split(',').next().unwrap_or("Sans").trim().to_string();

    // Dijalog (WM ga centrira na monitoru sa mišem i ne daje mu maximize), WM_CLASS wavewm-capture
    let selected = slint::BackendSelector::new()
        .backend_name("winit".into())
        .with_winit_window_attributes_hook(|attrs| {
            use slint::winit_030::winit::platform::x11::{WindowAttributesExtX11, WindowType};
            attrs.with_name("wavewm-capture", "wavewm-capture")
                .with_x11_window_type(vec![WindowType::Dialog])
        })
        .select();
    if let Err(e) = selected {
        eprintln!("wavewm-capture: {e}");
        std::process::exit(1);
    }

    let ui = match CaptureDialog::new() {
        Ok(u) => u,
        Err(e) => { eprintln!("wavewm-capture: {e}"); std::process::exit(1); }
    };
    let last = Choice::parse(&std::fs::read_to_string(state_file()).unwrap_or_default(), appearance.screenshot.delay);
    let window_available = active.is_some();
    let video_available = in_path("ffmpeg");

    // prevedeni tekstovi dijaloga (Slint global Tr)
    {
        let g = ui.global::<Tr>();
        g.set_title(tr!("Screenshot").into());
        g.set_recording(tr!("Screen recording in progress").into());
        g.set_stop_enter(tr!("Stop (Enter)").into());
        g.set_what(tr!("What to capture").into());
        g.set_full(tr!("Whole screen").into());
        g.set_full_hint(tr!("all monitors").into());
        g.set_window(tr!("Active window").into());
        g.set_no_window(tr!("no active window").into());
        g.set_area(tr!("Area").into());
        g.set_area_hint(tr!("select with the mouse").into());
        g.set_kind(tr!("Type").into());
        g.set_image(tr!("Picture  (S)").into());
        g.set_video(tr!("Video  (V)").into());
        g.set_no_ffmpeg(tr!("Video — ffmpeg missing").into());
        g.set_delay(tr!("Delay").into());
        g.set_now(tr!("now").into());
        g.set_keys(tr!("1 2 3 mode · S/V · ↑↓ delay · Esc").into());
        g.set_cancel(tr!("Cancel").into());
        g.set_stop_video(tr!("Stop video").into());
        g.set_record_video(tr!("Record video").into());
        g.set_capture(tr!("Capture").into());
    }
    ui.set_pal(palette(&theme, &font));
    ui.set_mode(if last.mode == 1 && !window_available { 0 } else { last.mode as i32 });
    ui.set_video(last.video && video_available);
    ui.set_delay(last.delay as i32);
    ui.set_window_available(window_available);
    ui.set_window_title(active.as_ref().map(|(_, t)| t.clone()).filter(|t| !t.is_empty()).unwrap_or_else(|| tr!("untitled")).into());
    ui.set_video_available(video_available);
    ui.set_recording(recording_active());

    // Šta pokrenuti kad se dijalog zatvori (prozor mora nestati sa ekrana prije snimanja).
    let action: std::rc::Rc<std::cell::RefCell<Option<Vec<String>>>> = Default::default();
    {
        let (weak, action) = (ui.as_weak(), action.clone());
        ui.on_confirm(move || {
            let ui = weak.unwrap();
            let c = Choice { mode: ui.get_mode().clamp(0, 2) as u8, video: ui.get_video(), delay: ui.get_delay().clamp(0, 60) as u32 };
            let path = state_file();
            if let Some(dir) = path.parent() { let _ = std::fs::create_dir_all(dir); }
            let _ = std::fs::write(&path, c.serialize());
            *action.borrow_mut() = Some(shot_args(&c, active.as_ref().map(|(w, _)| *w)));
            let _ = ui.hide();
            let _ = slint::quit_event_loop();
        });
    }
    {
        let (weak, action) = (ui.as_weak(), action.clone());
        ui.on_stop_recording(move || {
            // isti poziv kao i za početak: `wavewm --record` zaustavlja snimanje koje traje
            *action.borrow_mut() = Some(vec!["--record".into(), "full".into()]);
            let ui = weak.unwrap();
            let _ = ui.hide();
            let _ = slint::quit_event_loop();
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_cancel(move || {
            let _ = weak.unwrap().hide();
            let _ = slint::quit_event_loop();
        });
    }

    if let Err(e) = ui.run() {
        eprintln!("wavewm-capture: {e}");
        std::process::exit(1);
    }
    let chosen = action.borrow_mut().take();
    drop(ui);
    if let Some(args) = chosen {
        // prozor dijaloga je unmapiran; kratka pauza da kompozitor/X stvarno skloni sliku sa ekrana
        std::thread::sleep(std::time::Duration::from_millis(250));
        let err = Command::new(wavewm_bin()).args(&args).exec();
        eprintln!("wavewm-capture: cannot start wavewm: {err}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choice_roundtrip_and_garbage() {
        let c = Choice { mode: 2, video: true, delay: 5 };
        assert_eq!(Choice::parse(&c.serialize(), 0), c);
        let d = Choice::parse("mode=9 video=x delay=999 smeće", 3);
        assert_eq!(d, Choice { mode: 0, video: false, delay: 60 });
        assert_eq!(Choice::parse("", 2), Choice { mode: 0, video: false, delay: 2 });
    }

    #[test]
    fn args_for_each_choice() {
        let a = shot_args(&Choice { mode: 0, video: false, delay: 0 }, Some(7));
        assert_eq!(a, ["--shot", "full", "--delay", "0"]);
        let a = shot_args(&Choice { mode: 1, video: false, delay: 3 }, Some(0x1a00007));
        assert_eq!(a, ["--shot", "window", "--delay", "3", "--window", "27262983"]);
        let a = shot_args(&Choice { mode: 2, video: true, delay: 1 }, None);
        assert_eq!(a, ["--record", "area", "--delay", "1"]);
    }

    #[test]
    fn accent_text_contrast() {
        assert_eq!(text_on(wm_theme::Rgb { r: 250, g: 250, b: 210 }).r, 20);
        assert_eq!(text_on(wm_theme::Rgb { r: 40, g: 60, b: 120 }).r, 255);
    }
}
