// crates/wm-core/src/osd.rs

//! OSD: mala traka u stilu teme poslije tastera za glasnoću i svjetlinu (XF86…).
//!
//! Komanda prečice (npr. `pactl set-sink-volume @DEFAULT_SINK@ +5%`) se izvrši u pozadinskoj
//! niti, pa se pročita nova vrijednost (`pactl`/`wpctl`, `brightnessctl`/`xbacklight`/`light`)
//! i WM-u se javi porukom `_WAVEWM_OSD` na root. WM crta traku iznad panela, na monitoru sa
//! mišem, i skloni je poslije 1,5 s (svaki novi pritisak produžava).

use std::process::{Command, Stdio};
use std::time::Duration;

use cairo::{Context, Format, ImageSurface};
use wm_theme::Theme;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::*;

use crate::ui::{self, Overlay, TextStyle};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Volume = 1,
    Brightness = 2,
}

impl Kind {
    pub fn from_u32(v: u32) -> Option<Kind> {
        match v { 1 => Some(Kind::Volume), 2 => Some(Kind::Brightness), _ => None }
    }
}

/// Je li komanda prečice promjena glasnoće ili svjetline.
pub fn classify(cmd: &str) -> Option<Kind> {
    let c = cmd.to_ascii_lowercase();
    let volume = ["pactl set-sink-volume", "pactl set-sink-mute", "wpctl set-volume", "wpctl set-mute",
                  "pamixer", "amixer"];
    let bright = ["brightnessctl", "xbacklight", "light -a", "light -u", "light -s"];
    if volume.iter().any(|v| c.contains(v)) {
        Some(Kind::Volume)
    } else if bright.iter().any(|b| c.contains(b)) {
        Some(Kind::Brightness)
    } else {
        None
    }
}

/// `pactl get-sink-volume`: „Volume: front-left: 32768 /  50% / -18.06 dB, …“ → 50
pub fn parse_percent(out: &str) -> Option<u32> {
    out.split(|c: char| c.is_whitespace() || c == '/' || c == ',')
        .find_map(|w| w.strip_suffix('%').and_then(|n| n.parse::<f64>().ok()))
        .map(|p| p.round().clamp(0.0, 999.0) as u32)
}

/// `pactl get-sink-mute`: „Mute: yes“
pub fn parse_pactl_mute(out: &str) -> Option<bool> {
    let l = out.trim().to_ascii_lowercase();
    l.strip_prefix("mute:").map(|v| v.trim() == "yes")
}

/// `wpctl get-volume @DEFAULT_AUDIO_SINK@`: „Volume: 0.45 [MUTED]“
pub fn parse_wpctl(out: &str) -> Option<(u32, bool)> {
    let v = out.split_whitespace().nth(1)?.parse::<f64>().ok()?;
    Some(((v * 100.0).round().clamp(0.0, 999.0) as u32, out.contains("MUTED")))
}

/// `brightnessctl -m`: „intel_backlight,backlight,1200,50%,2400“
pub fn parse_brightnessctl(out: &str) -> Option<u32> {
    out.lines().next()?.split(',').nth(3).and_then(parse_percent)
}

fn output(cmd: &str, args: &[&str]) -> Option<String> {
    let o = Command::new(cmd).args(args).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}

/// Trenutna vrijednost (procenat, utišano).
pub fn query(kind: Kind) -> Option<(u32, bool)> {
    match kind {
        Kind::Volume => {
            if let Some(v) = output("pactl", &["get-sink-volume", "@DEFAULT_SINK@"]).and_then(|o| parse_percent(&o)) {
                let muted = output("pactl", &["get-sink-mute", "@DEFAULT_SINK@"]).and_then(|o| parse_pactl_mute(&o)).unwrap_or(false);
                return Some((v, muted));
            }
            output("wpctl", &["get-volume", "@DEFAULT_AUDIO_SINK@"]).and_then(|o| parse_wpctl(&o))
        }
        Kind::Brightness => output("brightnessctl", &["-m"]).and_then(|o| parse_brightnessctl(&o))
            .or_else(|| output("xbacklight", &["-get"]).and_then(|o| o.trim().parse::<f64>().ok()).map(|v| v.round() as u32))
            .or_else(|| output("light", &["-G"]).and_then(|o| o.trim().parse::<f64>().ok()).map(|v| v.round() as u32))
            .map(|v| (v, false)),
    }
}

/// Pošalji WM-u `_WAVEWM_OSD` [vrsta, vrijednost, utišano, broj] (0 = skloni traku broj `serial`).
pub fn send(data: [u32; 4]) {
    let (conn, n) = match x11rb::connect(None) {
        Ok(c) => c,
        Err(e) => { log::warn!("OSD: no X connection: {e}"); return; }
    };
    let root = conn.setup().roots[n].root;
    let Some(atom) = conn.intern_atom(false, b"_WAVEWM_OSD").ok().and_then(|c| c.reply().ok()) else {
        log::warn!("OSD: atom"); return;
    };
    let ev = ClientMessageEvent::new(32, root, atom.atom, [data[0], data[1], data[2], data[3], 0]);
    let _ = conn.send_event(false, root, EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY, ev);
    // povratni upit: bez njega se poruka ponekad izgubi kad se veza odmah zatvori (isto kao --ctl)
    let _ = conn.get_input_focus().map(|c| c.reply());
}

/// Izvrši komandu prečice, pa javi novu vrijednost (sve u pozadini: WM ne čeka pactl).
pub fn run_and_report(cmd: String, kind: Kind) {
    let _ = std::thread::Builder::new().name("osd".into()).spawn(move || {
        let _ = Command::new("sh").arg("-c").arg(&cmd).stdin(Stdio::null()).status();
        if let Some((value, muted)) = query(kind) {
            send([kind as u32, value, muted as u32, 0]);
        }
    });
}

const W: u16 = 300;
const H: u16 = 58;

pub struct Osd {
    overlay: Option<Overlay>,
    serial: u32,
}

impl Osd {
    pub fn new() -> Self {
        Self { overlay: None, serial: 0 }
    }

    /// Prikaži (ili osvježi) traku; `area` je radna površina monitora sa mišem.
    #[allow(clippy::too_many_arguments)]
    pub fn show<C: Connection>(&mut self, conn: &C, screen: &Screen, screen_num: usize, theme: &Theme,
                               area: (i16, i16, u16, u16), kind: Kind, value: u32, muted: bool) -> anyhow::Result<()> {
        let (ax, ay, aw, ah) = area;
        let x = ax as i32 + (aw as i32 - W as i32) / 2;
        let y = ay as i32 + ah as i32 - H as i32 - 56;
        let fresh = self.overlay.is_none();
        if fresh {
            self.overlay = Some(Overlay::create(conn, screen, screen_num, x as i16, y as i16, W, H,
                EventMask::NO_EVENT, "wavewm-osd")?);
        }
        let Some(ov) = self.overlay.as_mut() else { return Ok(()) };
        if !fresh {
            ov.move_resize(conn, x as i16, y as i16, W, H)?;
        }
        let mut surf = ImageSurface::create(Format::ARgb32, W as i32, H as i32)?;
        {
            let cr = Context::new(&surf)?;
            draw(&cr, theme, kind, value, muted, ov.translucent);
        }
        ov.present(conn, &mut surf)?;
        if fresh {
            ov.show(conn, false)?;
            ov.present(conn, &mut surf)?;
        } else {
            conn.configure_window(ov.window, &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE))?;
        }
        conn.flush()?;
        // skloni poslije 1,5 s, osim ako u međuvremenu stigne novi pritisak
        self.serial = self.serial.wrapping_add(1);
        log::debug!("OSD: prikaz {} ({:?} {}%)", self.serial, kind, value);
        let serial = self.serial;
        let _ = std::thread::Builder::new().name("osd-timer".into()).spawn(move || {
            std::thread::sleep(Duration::from_millis(1500));
            send([0, 0, 0, serial]);
        });
        Ok(())
    }

    /// Poruka „skloni“: važi samo za zadnji prikaz.
    pub fn hide_if<C: Connection>(&mut self, conn: &C, serial: u32) {
        log::debug!("OSD: skloni {} (trenutni {})", serial, self.serial);
        if serial == self.serial {
            if let Some(ov) = self.overlay.take() {
                ov.destroy(conn);
                let _ = conn.flush();
            }
        }
    }
}

fn draw(cr: &Context, t: &Theme, kind: Kind, value: u32, muted: bool, translucent: bool) {
    let (w, h) = (W as f64, H as f64);
    let radius = (t.corner_radius as f64 + 6.0).clamp(8.0, 18.0);
    ui::panel_background(cr, w, h, radius, t.bg, t.border, translucent);
    let font = t.font.split(',').next().unwrap_or("Sans").trim().to_string();
    let fg = t.fg;

    // ikona (crta se, ne zavisi od teme ikona)
    let (cx, cy) = (30.0, h / 2.0);
    ui::set_color(cr, if muted { t.fg_dim } else { fg }, 1.0);
    match kind {
        Kind::Volume => {
            cr.move_to(cx - 11.0, cy - 5.0);
            cr.line_to(cx - 5.0, cy - 5.0);
            cr.line_to(cx + 2.0, cy - 11.0);
            cr.line_to(cx + 2.0, cy + 11.0);
            cr.line_to(cx - 5.0, cy + 5.0);
            cr.line_to(cx - 11.0, cy + 5.0);
            cr.close_path();
            let _ = cr.fill();
            cr.set_line_width(2.0);
            if muted {
                cr.move_to(cx + 7.0, cy - 5.0);
                cr.line_to(cx + 15.0, cy + 5.0);
                cr.move_to(cx + 15.0, cy - 5.0);
                cr.line_to(cx + 7.0, cy + 5.0);
                let _ = cr.stroke();
            } else {
                let waves = if value == 0 { 0 } else if value < 34 { 1 } else if value < 67 { 2 } else { 3 };
                for i in 0..waves {
                    let r = 6.0 + i as f64 * 4.5;
                    cr.new_sub_path();
                    cr.arc(cx + 2.0, cy, r, -0.8, 0.8);
                    let _ = cr.stroke();
                }
            }
        }
        Kind::Brightness => {
            cr.arc(cx, cy, 6.0, 0.0, std::f64::consts::TAU);
            let _ = cr.fill();
            cr.set_line_width(2.0);
            for i in 0..8 {
                let a = i as f64 * std::f64::consts::TAU / 8.0;
                cr.move_to(cx + a.cos() * 9.5, cy + a.sin() * 9.5);
                cr.line_to(cx + a.cos() * 13.0, cy + a.sin() * 13.0);
            }
            let _ = cr.stroke();
        }
    }

    // traka
    let (bx, bw, bh) = (58.0, w - 58.0 - 64.0, 8.0);
    let by = cy - bh / 2.0;
    ui::rounded_rect(cr, bx, by, bw, bh, bh / 2.0);
    ui::set_color(cr, t.bg_alt, 1.0);
    let _ = cr.fill();
    let frac = (value.min(100) as f64) / 100.0;
    if frac > 0.0 {
        ui::rounded_rect(cr, bx, by, (bw * frac).max(bh), bh, bh / 2.0);
        ui::set_color(cr, if muted { t.fg_dim } else { t.accent }, 1.0);
        let _ = cr.fill();
    }
    // vrijednost (preko 100% za pojačan zvuk se vidi u brojci)
    let label = if muted { tr!("Muted") } else { format!("{value}%") };
    let st = TextStyle { font: &font, size: 11.0, bold: true, color: fg, alpha: 1.0, center: true };
    let lh = ui::line_height(&font, 11.0);
    ui::text(cr, &label, w - 60.0, (h - lh) / 2.0, 52.0, &st);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_shortcut_commands() {
        assert_eq!(classify("pactl set-sink-volume @DEFAULT_SINK@ +5%"), Some(Kind::Volume));
        assert_eq!(classify("pactl set-sink-mute @DEFAULT_SINK@ toggle"), Some(Kind::Volume));
        assert_eq!(classify("wpctl set-volume -l 1.5 @DEFAULT_AUDIO_SINK@ 5%+"), Some(Kind::Volume));
        assert_eq!(classify("amixer -q sset Master 5%+"), Some(Kind::Volume));
        assert_eq!(classify("brightnessctl set +10%"), Some(Kind::Brightness));
        assert_eq!(classify("light -A 10"), Some(Kind::Brightness));
        assert_eq!(classify("firefox"), None);
        assert_eq!(Kind::from_u32(2), Some(Kind::Brightness));
        assert_eq!(Kind::from_u32(9), None);
    }

    #[test]
    fn parses_tool_output() {
        let pactl = "Volume: front-left: 32768 /  50% / -18.06 dB,   front-right: 32768 /  50% / -18.06 dB\n        balance 0.00\n";
        assert_eq!(parse_percent(pactl), Some(50));
        assert_eq!(parse_pactl_mute("Mute: yes\n"), Some(true));
        assert_eq!(parse_pactl_mute("Mute: no"), Some(false));
        assert_eq!(parse_pactl_mute("nešto"), None);
        assert_eq!(parse_wpctl("Volume: 0.45 [MUTED]\n"), Some((45, true)));
        assert_eq!(parse_wpctl("Volume: 1.20"), Some((120, false)));
        assert_eq!(parse_wpctl("greška"), None);
        assert_eq!(parse_brightnessctl("intel_backlight,backlight,1200,50%,2400\n"), Some(50));
        assert_eq!(parse_brightnessctl(""), None);
    }

    #[test]
    fn draws_every_state() {
        let theme = wm_theme::ThemeLoader::load().get("").clone();
        let s = ImageSurface::create(Format::ARgb32, W as i32, H as i32).unwrap();
        let cr = Context::new(&s).unwrap();
        for (k, v, m) in [(Kind::Volume, 0, false), (Kind::Volume, 50, false), (Kind::Volume, 150, false),
                          (Kind::Volume, 30, true), (Kind::Brightness, 80, false)] {
            draw(&cr, &theme, k, v, m, true);
        }
    }
}
