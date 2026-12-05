// crates/wm-notify/src/render.rs

//! Kartica obavještenja: zaglavlje (ikona i ime programa, vrijeme, ×), velika ikona ili slika,
//! naslov, tijelo sa osnovnim formatiranjem, traka napretka i dugmad akcija.

use cairo::{Context, Format, ImageSurface};
use pango::{EllipsizeMode, FontDescription, Weight, WrapMode};
use wm_theme::{Rgb, Theme};
use wm_ui::{draw_image, mix, rounded_rect, set_color, text, text_on, TextStyle};

use crate::markup;
use crate::model::Note;

pub const WIDTH: i32 = 372;
const PAD: f64 = 14.0;
const ICON: f64 = 46.0;
const HEADER: f64 = 18.0;
const BTN_H: f64 = 30.0;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct R {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl R {
    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    Close,
    Button(usize),
    Body,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Hover {
    pub inside: bool,
    pub close: bool,
    pub button: Option<usize>,
}

/// Izmjereni raspored jedne kartice.
#[derive(Debug, Clone, Default)]
pub struct Card {
    pub w: i32,
    pub h: i32,
    pub close: R,
    pub buttons: Vec<R>,
    summary_y: f64,
    body_y: f64,
    progress_y: f64,
    text_x: f64,
    text_w: f64,
}

impl Card {
    pub fn hit(&self, x: f64, y: f64) -> Hit {
        if self.close.contains(x, y) {
            return Hit::Close;
        }
        if let Some(i) = self.buttons.iter().position(|b| b.contains(x, y)) {
            return Hit::Button(i);
        }
        Hit::Body
    }
}

pub struct Style<'a> {
    pub theme: &'a Theme,
    pub font: &'a str,
}

fn layout(cr: &Context, font: &str, size: f64, bold: bool, width: f64, max_lines: i32) -> pango::Layout {
    let l = pangocairo::functions::create_layout(cr);
    let mut fd = FontDescription::from_string(font);
    fd.set_size((size * pango::SCALE as f64) as i32);
    if bold { fd.set_weight(Weight::Bold); }
    l.set_font_description(Some(&fd));
    l.set_width((width * pango::SCALE as f64) as i32);
    l.set_wrap(WrapMode::WordChar);
    l.set_ellipsize(EllipsizeMode::End);
    l.set_height(-max_lines);
    l
}

fn summary_layout(cr: &Context, st: &Style, n: &Note, w: f64) -> pango::Layout {
    let l = layout(cr, st.font, 11.0, true, w, 2);
    let s = if n.summary.trim().is_empty() { n.app.as_str() } else { n.summary.as_str() };
    l.set_text(markup::strip_controls(s.trim()).as_ref());
    l
}

fn body_layout(cr: &Context, st: &Style, n: &Note, w: f64) -> Option<pango::Layout> {
    let body = n.body.trim();
    if body.is_empty() {
        return None;
    }
    let l = layout(cr, st.font, 10.0, false, w, 6);
    let m = markup::to_pango(body);
    if pango::parse_markup(&m, '\0').is_ok() {
        l.set_markup(&m);
    } else {
        l.set_text(&markup::plain(body));
    }
    Some(l)
}

fn text_width(cr: &Context, font: &str, size: f64, bold: bool, t: &str) -> f64 {
    let l = layout(cr, font, size, bold, -1.0, 1);
    l.set_width(-1);
    l.set_text(markup::strip_controls(t).as_ref());
    l.pixel_size().0 as f64
}

/// Izmjeri karticu (visina zavisi od teksta).
pub fn measure(st: &Style, n: &Note, has_icon: bool) -> Card {
    let surf = ImageSurface::create(Format::ARgb32, 1, 1).expect("cairo");
    let cr = Context::new(&surf).expect("cairo");
    let w = WIDTH as f64;
    let mut c = Card { w: WIDTH, ..Default::default() };
    c.close = R { x: w - PAD - 20.0 + 4.0, y: PAD - 4.0, w: 24.0, h: 24.0 };
    let top = PAD + HEADER + 8.0;
    c.text_x = PAD + if has_icon { ICON + 12.0 } else { 0.0 };
    c.text_w = w - c.text_x - PAD;
    c.summary_y = top;
    let sh = summary_layout(&cr, st, n, c.text_w).pixel_size().1 as f64;
    let mut y = top + sh;
    if let Some(b) = body_layout(&cr, st, n, c.text_w) {
        c.body_y = y + 3.0;
        y = c.body_y + b.pixel_size().1 as f64;
    } else {
        c.body_y = y;
    }
    if n.progress.is_some() {
        c.progress_y = y + 10.0;
        y = c.progress_y + 8.0;
    }
    if has_icon {
        y = y.max(top + ICON);
    }
    let buttons = n.buttons();
    if !buttons.is_empty() {
        y += 12.0;
        let gap = 8.0;
        let avail = w - 2.0 * PAD;
        let natural: Vec<f64> = buttons.iter().map(|(_, l)| text_width(&cr, st.font, 10.0, true, l) + 28.0).collect();
        let total: f64 = natural.iter().sum::<f64>() + gap * (natural.len() as f64 - 1.0);
        // dugmad dijele cijelu širinu (ravnomjerno ako ih je više ili ne staju)
        let each = (avail - gap * (natural.len() as f64 - 1.0)) / natural.len() as f64;
        let mut x = PAD;
        for nw in &natural {
            let bw = if total > avail || natural.len() > 1 { each } else { nw.max(avail) };
            c.buttons.push(R { x, y, w: bw, h: BTN_H });
            x += bw + gap;
        }
        y += BTN_H;
    }
    c.h = (y + PAD).ceil() as i32;
    c
}

pub struct Icons<'a> {
    pub big: Option<&'a ImageSurface>,
    pub small: Option<&'a ImageSurface>,
}

/// Nacrtaj karticu u površinu veličine card.w × card.h.
pub fn draw(cr: &Context, st: &Style, n: &Note, c: &Card, icons: &Icons, hover: Hover, time: &str, translucent: bool) {
    let t = st.theme;
    let (w, h) = (c.w as f64, c.h as f64);
    let radius = (t.corner_radius as f64 * 1.3).clamp(6.0, 16.0);
    let critical = n.urgency >= 2;
    let edge = if critical { t.danger } else if hover.inside { mix(t.border, t.accent, 0.6) } else { t.border };
    wm_ui::panel_background(cr, w, h, radius, t.bg, edge, translucent);

    // traka boje uz lijevu ivicu: akcent, crvena za kritično
    let _ = cr.save();
    if translucent { rounded_rect(cr, 0.5, 0.5, w - 1.0, h - 1.0, radius); } else { cr.rectangle(0.0, 0.0, w, h); }
    cr.clip();
    cr.rectangle(0.0, 0.0, 4.0, h);
    set_color(cr, if critical { t.danger } else { t.accent }, if critical { 1.0 } else { 0.85 });
    let _ = cr.fill();
    let _ = cr.restore();

    // zaglavlje
    let mut hx = PAD;
    if let Some(s) = icons.small {
        draw_image(cr, s, hx, PAD + 1.0, 16.0, 16.0, 0.0);
        hx += 22.0;
    }
    let dim = TextStyle { font: st.font, size: 9.0, bold: false, color: t.fg_dim, alpha: 1.0, center: false };
    let tw = text_width(cr, st.font, 9.0, false, time);
    let time_x = c.close.x - 6.0 - tw;
    let fallback = tr!("Notification");
    let app = if n.app.trim().is_empty() { fallback.as_str() } else { n.app.trim() };
    text(cr, app, hx, PAD, (time_x - hx - 8.0).max(10.0), &dim);
    text(cr, time, time_x, PAD, tw + 2.0, &dim);
    // ×
    if hover.close {
        rounded_rect(cr, c.close.x, c.close.y, c.close.w, c.close.h, 6.0);
        set_color(cr, t.bg_hover, 1.0);
        let _ = cr.fill();
    }
    let (cx, cy) = (c.close.x + c.close.w / 2.0, c.close.y + c.close.h / 2.0);
    cr.move_to(cx - 4.5, cy - 4.5);
    cr.line_to(cx + 4.5, cy + 4.5);
    cr.move_to(cx + 4.5, cy - 4.5);
    cr.line_to(cx - 4.5, cy + 4.5);
    set_color(cr, if hover.close { t.fg } else { t.fg_dim }, 1.0);
    cr.set_line_width(1.6);
    let _ = cr.stroke();

    // velika ikona ili slika
    if let Some(b) = icons.big {
        draw_image(cr, b, PAD, c.summary_y, ICON, ICON, 8.0);
    }

    // naslov i tijelo
    let sl = summary_layout(cr, st, n, c.text_w);
    set_color(cr, t.fg, 1.0);
    cr.move_to(c.text_x, c.summary_y);
    pangocairo::functions::show_layout(cr, &sl);
    if let Some(bl) = body_layout(cr, st, n, c.text_w) {
        set_color(cr, mix(t.fg, t.fg_dim, 0.35), 1.0);
        cr.move_to(c.text_x, c.body_y);
        pangocairo::functions::show_layout(cr, &bl);
    }

    // napredak
    if let Some(p) = n.progress {
        let label = format!("{p}%");
        let lw = text_width(cr, st.font, 9.0, true, &label) + 8.0;
        let bw = c.text_w - lw;
        rounded_rect(cr, c.text_x, c.progress_y, bw, 6.0, 3.0);
        set_color(cr, t.bg_alt, 1.0);
        let _ = cr.fill();
        if p > 0 {
            rounded_rect(cr, c.text_x, c.progress_y, (bw * p as f64 / 100.0).max(6.0), 6.0, 3.0);
            set_color(cr, t.accent, 1.0);
            let _ = cr.fill();
        }
        let ls = TextStyle { font: st.font, size: 9.0, bold: true, color: t.fg_dim, alpha: 1.0, center: false };
        text(cr, &label, c.text_x + bw + 8.0, c.progress_y - 6.0, lw, &ls);
    }

    // dugmad
    for (i, ((_, label), r)) in n.buttons().into_iter().zip(&c.buttons).enumerate() {
        let hot = hover.button == Some(i);
        let primary = i == 0;
        rounded_rect(cr, r.x, r.y, r.w, r.h, (radius * 0.6).max(6.0));
        let (bg, fg): (Rgb, Rgb) = if primary {
            let a = if hot { mix(t.accent, t.fg, 0.15) } else { t.accent };
            (a, text_on(a))
        } else {
            (if hot { t.bg_hover } else { t.bg_alt }, t.fg)
        };
        set_color(cr, bg, 1.0);
        let _ = cr.fill();
        let bs = TextStyle { font: st.font, size: 10.0, bold: true, color: fg, alpha: 1.0, center: true };
        let lh = wm_ui::line_height(st.font, 10.0);
        text(cr, label, r.x + 6.0, r.y + (r.h - lh) / 2.0, r.w - 12.0, &bs);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn theme() -> Theme {
        wm_theme::ThemeLoader::load().get("").clone()
    }

    #[test]
    fn height_grows_with_content() {
        let t = theme();
        let st = Style { theme: &t, font: "Sans" };
        let short = Note { summary: "Kratko".into(), ..Default::default() };
        let long = Note { summary: "Naslov".into(), body: "Dugačak tekst ".repeat(40), ..Default::default() };
        let a = measure(&st, &short, false);
        let b = measure(&st, &long, false);
        assert!(b.h > a.h);
        let c = measure(&st, &Note { body: "x ".repeat(2000), ..long.clone() }, false);
        assert!(c.h < 260, "tijelo je ograničeno na 6 redova: {}", c.h);
        let i = measure(&st, &short, true);
        assert!(i.h >= (PAD + HEADER + 8.0 + ICON + PAD) as i32);
    }

    #[test]
    fn buttons_and_hits() {
        let t = theme();
        let st = Style { theme: &t, font: "Sans" };
        let n = Note {
            summary: "Poziv".into(),
            actions: vec![("default".into(), "".into()), ("ok".into(), "Prihvati".into()), ("no".into(), "Odbij".into())],
            progress: Some(40),
            ..Default::default()
        };
        let c = measure(&st, &n, true);
        assert_eq!(c.buttons.len(), 2);
        let b = c.buttons[1];
        assert_eq!(c.hit(b.x + 2.0, b.y + 2.0), Hit::Button(1));
        assert_eq!(c.hit(c.close.x + 5.0, c.close.y + 5.0), Hit::Close);
        assert_eq!(c.hit(30.0, 40.0), Hit::Body);
        assert!(c.buttons[1].x + c.buttons[1].w <= WIDTH as f64 - PAD + 0.5);
        // crtanje svih dijelova bez panike
        let s = ImageSurface::create(Format::ARgb32, c.w, c.h).unwrap();
        let cr = Context::new(&s).unwrap();
        let ic = ImageSurface::create(Format::ARgb32, 8, 8).unwrap();
        for crit in [0u8, 2] {
            let n = Note { urgency: crit, body: "<b>broken".into(), ..n.clone() };
            draw(&cr, &st, &n, &c, &Icons { big: Some(&ic), small: Some(&ic) },
                 Hover { inside: true, close: true, button: Some(0) }, "21:47", crit == 0);
        }
    }
}
