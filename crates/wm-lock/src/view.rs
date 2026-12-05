// crates/wm-lock/src/view.rs

//! Izgled zaključanog ekrana: zamućena i zatamnjena slika ekrana, veliki sat i datum na svakom
//! monitoru, a na glavnom kartica sa korisnikom, poljem za lozinku i porukama.

use cairo::{Context, Format, ImageSurface};
use wm_theme::{Rgb, Theme};
use wm_ui::{draw_image, line_height, mix, rounded_rect, set_color, text, text_on, TextStyle};

use crate::blur::box_blur;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn grow(self, d: i32) -> Rect {
        Rect { x: self.x - d, y: self.y - d, w: self.w + 2 * d, h: self.h + 2 * d }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    Idle,
    Busy,
    Wrong(u32),         // broj pogrešnih pokušaja
    Failed(String),     // PAM greška
    Denied(String),     // pogrešno + poruka PAM-a (npr. previše pokušaja)
}

pub struct View {
    pub w: i32,
    pub h: i32,
    pub monitors: Vec<Rect>,
    pub main: usize,
    pub theme: Theme,
    pub font: String,
    pub user: String,
    pub avatar: Option<ImageSurface>,
    pub background: ImageSurface,
    // stanje
    pub pw_len: usize,
    pub status: Status,
    pub caps: bool,
    pub layout: Option<String>,
    pub shake: f64,
    pub time: String,
    pub date: String,
}

const CARD_W: f64 = 400.0;
const FIELD_H: f64 = 46.0;
const AVATAR: f64 = 92.0;

impl View {
    fn main_mon(&self) -> Rect {
        self.monitors.get(self.main).copied().unwrap_or(Rect { x: 0, y: 0, w: self.w, h: self.h })
    }

    fn clock_size(m: &Rect) -> f64 {
        (m.h as f64 / 13.0).clamp(36.0, 120.0)
    }

    /// Gdje je sat na monitoru: (y vrha, visina sata, visina datuma).
    fn clock_geom(&self, m: &Rect) -> (f64, f64, f64) {
        let cs = Self::clock_size(m);
        let ch = line_height(&self.font, cs);
        let dh = line_height(&self.font, cs / 4.2);
        (m.y as f64 + m.h as f64 * 0.16, ch, dh)
    }

    /// Pravougaonik kartice sa lozinkom (bez drmanja).
    pub fn card_rect(&self) -> Rect {
        let m = self.main_mon();
        let (cy, ch, dh) = self.clock_geom(&m);
        let name_h = line_height(&self.font, 15.0);
        let status_h = line_height(&self.font, 11.0);
        let h = 26.0 + AVATAR + 14.0 + name_h + 18.0 + FIELD_H + 14.0 + status_h + 22.0;
        let top = (m.y as f64 + m.h as f64 * 0.47).max(cy + ch + dh + 36.0);
        let top = top.min((m.y + m.h) as f64 - h - 60.0).max(m.y as f64);
        Rect { x: m.x + ((m.w as f64 - CARD_W) / 2.0) as i32, y: top as i32, w: CARD_W as i32, h: h as i32 }
    }

    /// Dio ekrana koji treba ponovo poslati kad se promijeni samo kartica.
    pub fn card_dirty(&self) -> Rect {
        self.card_rect().grow(40)
    }

    /// Dio ekrana sa satom na svim monitorima (za promjenu minuta).
    pub fn clock_dirty(&self) -> Vec<Rect> {
        self.monitors.iter().map(|m| {
            let (y, ch, dh) = self.clock_geom(m);
            Rect { x: m.x, y: y as i32 - 10, w: m.w, h: (ch + dh + 30.0) as i32 }
        }).collect()
    }

    pub fn render(&self, surf: &mut ImageSurface) -> anyhow::Result<()> {
        let cr = Context::new(&*surf)?;
        cr.set_source_surface(&self.background, 0.0, 0.0)?;
        cr.paint()?;
        let t = &self.theme;
        for (i, m) in self.monitors.iter().enumerate() {
            self.draw_clock(&cr, m);
            if i == self.main {
                self.draw_card(&cr);
                let hint = tr!("Type your password and press Enter  ·  Esc clears");
                let st = TextStyle { font: &self.font, size: 10.5, bold: false, color: t.fg, alpha: 0.55, center: true };
                text(&cr, &hint, m.x as f64, (m.y + m.h) as f64 - 44.0, m.w as f64, &st);
            }
        }
        Ok(())
    }

    fn draw_clock(&self, cr: &Context, m: &Rect) {
        let t = &self.theme;
        let (y, ch, _) = self.clock_geom(m);
        let cs = Self::clock_size(m);
        let shadow = TextStyle { font: &self.font, size: cs, bold: false, color: Rgb { r: 0, g: 0, b: 0 }, alpha: 0.30, center: true };
        text(cr, &self.time, m.x as f64 + 2.0, y + 3.0, m.w as f64, &shadow);
        let st = TextStyle { color: t.fg, alpha: 0.96, ..shadow };
        text(cr, &self.time, m.x as f64, y, m.w as f64, &st);
        let ds = TextStyle { font: &self.font, size: cs / 4.2, bold: false, color: t.fg, alpha: 0.78, center: true };
        text(cr, &self.date, m.x as f64, y + ch, m.w as f64, &ds);
    }

    fn draw_card(&self, cr: &Context) {
        let t = &self.theme;
        let r = self.card_rect();
        let (x, y, w, h) = (r.x as f64 + self.shake, r.y as f64, r.w as f64, r.h as f64);
        let radius = (t.corner_radius as f64 * 1.6).clamp(10.0, 22.0);

        // sjenka i kartica
        for (i, a) in [(14.0, 0.05), (8.0, 0.07), (3.0, 0.10)] {
            rounded_rect(cr, x - i + 6.0, y - i + 10.0, w + 2.0 * i - 12.0, h + 2.0 * i - 12.0, radius + i);
            cr.set_source_rgba(0.0, 0.0, 0.0, a);
            let _ = cr.fill();
        }
        rounded_rect(cr, x, y, w, h, radius);
        set_color(cr, t.bg, 0.86);
        let _ = cr.fill_preserve();
        set_color(cr, mix(t.border, t.fg, 0.12), 0.9);
        cr.set_line_width(1.0);
        let _ = cr.stroke();

        // avatar: slika korisnika ili početno slovo u krugu boje akcenta
        let ax = x + (w - AVATAR) / 2.0;
        let ay = y + 26.0;
        cr.arc(ax + AVATAR / 2.0, ay + AVATAR / 2.0, AVATAR / 2.0 + 3.0, 0.0, std::f64::consts::TAU);
        set_color(cr, t.accent, 0.85);
        let _ = cr.fill();
        match &self.avatar {
            Some(img) => {
                let _ = cr.save();
                cr.arc(ax + AVATAR / 2.0, ay + AVATAR / 2.0, AVATAR / 2.0, 0.0, std::f64::consts::TAU);
                cr.clip();
                // slika popunjava krug (sječe se višak)
                let (iw, ih) = (img.width() as f64, img.height() as f64);
                let s = (AVATAR / iw).max(AVATAR / ih);
                draw_image(cr, img, ax + (AVATAR - iw * s) / 2.0, ay + (AVATAR - ih * s) / 2.0, iw * s, ih * s, 0.0);
                let _ = cr.restore();
            }
            None => {
                cr.arc(ax + AVATAR / 2.0, ay + AVATAR / 2.0, AVATAR / 2.0, 0.0, std::f64::consts::TAU);
                set_color(cr, mix(t.accent, t.bg, 0.25), 1.0);
                let _ = cr.fill();
                let initial: String = self.user.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
                let size = AVATAR * 0.36;
                let lh = line_height(&self.font, size);
                let st = TextStyle { font: &self.font, size, bold: true, color: text_on(mix(t.accent, t.bg, 0.25)), alpha: 1.0, center: true };
                text(cr, &initial, ax, ay + (AVATAR - lh) / 2.0, AVATAR, &st);
            }
        }

        // ime
        let ny = ay + AVATAR + 14.0;
        let name = TextStyle { font: &self.font, size: 15.0, bold: true, color: t.fg, alpha: 1.0, center: true };
        text(cr, &self.user, x + 20.0, ny, w - 40.0, &name);

        // polje za lozinku
        let fx = x + 30.0;
        let fw = w - 60.0;
        let fy = ny + line_height(&self.font, 15.0) + 18.0;
        let busy = self.status == Status::Busy;
        let err = matches!(self.status, Status::Wrong(_) | Status::Failed(_) | Status::Denied(_));
        rounded_rect(cr, fx, fy, fw, FIELD_H, FIELD_H / 2.0);
        set_color(cr, t.bg_alt, 0.95);
        let _ = cr.fill_preserve();
        let edge = if err { t.danger } else if busy { t.fg_dim } else { t.accent };
        set_color(cr, edge, 1.0);
        cr.set_line_width(2.0);
        let _ = cr.stroke();

        // raspored tastature (US, RS…) desno u polju
        let mut right = fx + fw - 16.0;
        if let Some(l) = &self.layout {
            let st = TextStyle { font: &self.font, size: 9.0, bold: true, color: t.fg, alpha: 0.85, center: true };
            let lh = line_height(&self.font, 9.0);
            let cw = 18.0 + 8.0 * l.chars().count() as f64;
            let cx = fx + fw - cw - 10.0;
            rounded_rect(cr, cx, fy + (FIELD_H - lh - 8.0) / 2.0, cw, lh + 8.0, 6.0);
            set_color(cr, t.bg_hover, 1.0);
            let _ = cr.fill();
            text(cr, l, cx, fy + (FIELD_H - lh) / 2.0, cw, &st);
            right = cx - 8.0;
        }

        let inner_l = fx + 22.0;
        let inner_w = right - inner_l;
        if self.pw_len == 0 {
            let ph = if busy { "Provjeravam…" } else { "Lozinka" };
            let lh = line_height(&self.font, 12.0);
            let st = TextStyle { font: &self.font, size: 12.0, bold: false, color: t.fg_dim, alpha: 1.0, center: true };
            text(cr, ph, inner_l, fy + (FIELD_H - lh) / 2.0, inner_w, &st);
        } else {
            // tačkice (kad ih je previše, vidi se zadnji dio)
            let gap = 18.0;
            let max = ((inner_w / gap).floor() as usize).max(1);
            let n = self.pw_len.min(max);
            let total = (n as f64 - 1.0) * gap;
            let sx = inner_l + (inner_w - total) / 2.0;
            for i in 0..n {
                cr.arc(sx + i as f64 * gap, fy + FIELD_H / 2.0, 5.0, 0.0, std::f64::consts::TAU);
                set_color(cr, if busy { t.fg_dim } else { t.fg }, 1.0);
                let _ = cr.fill();
            }
        }

        // poruka ispod polja
        let sy = fy + FIELD_H + 14.0;
        let (msg, color) = match &self.status {
            Status::Wrong(1) => (tr!("Wrong password"), t.danger),
            Status::Wrong(n) => (tr!("Wrong password (%1×)", n), t.danger),
            Status::Failed(e) => (tr!("Verification failed: %1", e), t.danger),
            Status::Denied(m) => (m.clone(), t.danger),
            Status::Busy => (tr!("Checking the password…"), t.fg_dim),
            Status::Idle if self.caps => (tr!("⇪  Caps Lock is on"), mix(t.accent, t.fg, 0.2)),
            Status::Idle => (tr!("Locked"), t.fg_dim),
        };
        let st = TextStyle { font: &self.font, size: 11.0, bold: err, color, alpha: 1.0, center: true };
        text(cr, &msg, x + 16.0, sy, w - 32.0, &st);
        if self.caps && self.status != Status::Idle {
            // Caps Lock upozorenje ostaje vidljivo i uz poruku o grešci
            let st = TextStyle { font: &self.font, size: 9.5, bold: false, color: mix(t.accent, t.fg, 0.2), alpha: 1.0, center: true };
            text(cr, "⇪ Caps Lock", x + w - 110.0, y + 14.0, 96.0, &st);
        }
    }
}

/// Pozadina: umanjena slika ekrana → zamućena → razvučena preko cijelog ekrana i zatamnjena bojom
/// teme. Bez slike (nema RENDER-a): gradijent iz boja teme.
pub fn background(small: Option<ImageSurface>, w: i32, h: i32, theme: &Theme) -> anyhow::Result<ImageSurface> {
    let out = ImageSurface::create(Format::ARgb32, w.max(1), h.max(1))?;
    {
        let cr = Context::new(&out)?;
        match small {
            Some(mut img) => {
                let (iw, ih, stride) = (img.width() as usize, img.height() as usize, img.stride() as usize);
                {
                    let mut data = img.data()?;
                    box_blur(&mut data, iw, ih, stride, 2, 3);
                }
                img.mark_dirty();
                cr.scale(w as f64 / iw as f64, h as f64 / ih as f64);
                cr.set_source_surface(&img, 0.0, 0.0)?;
                cr.source().set_filter(cairo::Filter::Good);
                cr.source().set_extend(cairo::Extend::Pad);
                cr.paint()?;
                cr.identity_matrix();
                set_color(&cr, theme.bg, 0.48);
                cr.paint()?;
            }
            None => {
                let g = cairo::LinearGradient::new(0.0, 0.0, 0.0, h as f64);
                let (r1, g1, b1) = theme.bg_alt.to_f64();
                let (r2, g2, b2) = theme.bg.to_f64();
                g.add_color_stop_rgb(0.0, r1, g1, b1);
                g.add_color_stop_rgb(1.0, r2, g2, b2);
                cr.set_source(&g)?;
                cr.paint()?;
                let rg = cairo::RadialGradient::new(w as f64 * 0.5, h as f64 * 0.35, 0.0, w as f64 * 0.5, h as f64 * 0.35, w as f64 * 0.6);
                let (ar, ag, ab) = theme.accent.to_f64();
                rg.add_color_stop_rgba(0.0, ar, ag, ab, 0.22);
                rg.add_color_stop_rgba(1.0, ar, ag, ab, 0.0);
                cr.set_source(&rg)?;
                cr.paint()?;
            }
        }
        // blaga vinjeta: rubovi tamniji, sat i kartica čitljiviji
        let vg = cairo::RadialGradient::new(w as f64 / 2.0, h as f64 / 2.0, (w.min(h) as f64) * 0.3,
                                            w as f64 / 2.0, h as f64 / 2.0, (w.max(h) as f64) * 0.75);
        vg.add_color_stop_rgba(0.0, 0.0, 0.0, 0.0, 0.0);
        vg.add_color_stop_rgba(1.0, 0.0, 0.0, 0.0, 0.35);
        cr.set_source(&vg)?;
        cr.paint()?;
    }
    Ok(out)
}

/// Kratko drmanje kartice nakon pogrešne lozinke (t u sekundama od početka).
pub fn shake_offset(t: f64) -> Option<f64> {
    const DUR: f64 = 0.42;
    (t < DUR).then(|| (t * 38.0).sin() * 14.0 * (1.0 - t / DUR))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(w: i32, h: i32, monitors: Vec<Rect>) -> View {
        let theme = wm_theme::ThemeLoader::load().get("").clone();
        View {
            w, h, monitors, main: 0, theme, font: "Sans".into(), user: "alen".into(), avatar: None,
            background: ImageSurface::create(Format::ARgb32, w, h).unwrap(),
            pw_len: 0, status: Status::Idle, caps: false, layout: Some("RS".into()), shake: 0.0,
            time: "21:47".into(), date: "Četvrtak, 19. novembar".into(),
        }
    }

    #[test]
    fn card_is_centered_on_main_monitor_below_clock() {
        let mut v = view(3840, 1080, vec![Rect { x: 0, y: 0, w: 1920, h: 1080 }, Rect { x: 1920, y: 0, w: 1920, h: 1080 }]);
        v.main = 1;
        let c = v.card_rect();
        assert_eq!(c.x + c.w / 2, 1920 + 960);
        let clock = &v.clock_dirty()[1];
        assert!(c.y > clock.y + clock.h - 20, "{c:?} {clock:?}");
        assert!(c.y + c.h < 1080);
        // mali ekran: kartica i dalje stane
        let v = view(800, 600, vec![Rect { x: 0, y: 0, w: 800, h: 600 }]);
        let c = v.card_rect();
        assert!(c.y >= 0 && c.y + c.h <= 600, "{c:?}");
    }

    #[test]
    fn renders_every_status_without_panicking() {
        let mut v = view(1280, 720, vec![Rect { x: 0, y: 0, w: 1280, h: 720 }]);
        let mut s = ImageSurface::create(Format::ARgb32, 1280, 720).unwrap();
        for st in [Status::Idle, Status::Busy, Status::Wrong(1), Status::Wrong(3), Status::Failed("x".into()),
                   Status::Denied("Nalog je zaključan zbog previše pogrešnih pokušaja.".into())] {
            v.status = st;
            v.pw_len = 40;
            v.caps = true;
            v.render(&mut s).unwrap();
        }
        let bg = background(None, 64, 48, &v.theme).unwrap();
        assert_eq!(bg.width(), 64);
        let small = ImageSurface::create(Format::ARgb32, 16, 9).unwrap();
        assert_eq!(background(Some(small), 160, 90, &v.theme).unwrap().height(), 90);
    }

    #[test]
    fn shake_fades_out() {
        assert!(shake_offset(0.05).unwrap().abs() > 1.0);
        assert!(shake_offset(0.41).unwrap().abs() < 1.0);
        assert!(shake_offset(0.5).is_none());
    }
}
