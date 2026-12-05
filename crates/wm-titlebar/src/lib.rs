// crates/wm-titlebar/src/lib.rs

//! wm-titlebar — Custom titlebar renderer koristeći Cairo + Pango.
//!
//! Šta crta:
//!
//!  ╭─────────────────────────────────────────────────────╮
//!  │  ● Firefox — Untitled                    _ □ ✕     │
//!  ╰─────────────────────────────────────────────────────╯
//!
//! Features:
//!  - Zaobljeni gornji uglovi (corner_radius iz teme)
//!  - Pango tekst — pravi font, anti-aliasing
//!  - Tri dugmadi (circles) sa hover efektom
//!  - Accent linija na dnu titlebara
//!  - Focused / unfocused stanje sa različitim bojama
//!  - Sve boje iz themes.toml

use anyhow::Result;
use cairo::{Context, Format, ImageSurface};
use pango::{EllipsizeMode, FontDescription};
use pangocairo::functions as pc;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::*;
use wm_theme::{ButtonStyle, Rgb, TitleAlign, Theme};

// ── Konstante ─────────────────────────────────────────────────────────────────

/// Radius dugmadi (circles)
const BTN_R:      f64 = 7.0;
/// Razmak između dugmadi
const BTN_GAP:    f64 = 8.0;
/// Desna margina za dugmad
const BTN_RIGHT:  f64 = 16.0;
/// Lijeva margina za title tekst
const TITLE_LEFT: f64 = 24.0;

/// Najmanji razmak od lijevog ruba do prve dugmeta (da se ne preklapa s naslovom)
const BTN_MIN_LEFT: f64 = 8.0;
/// Najmanja širina naslova koja se još isplati crtati
const MIN_TITLE_W: f64 = 16.0;
/// Tolerancija pri pogađanju dugmeta mišem (piksela izvan kruga)
const HIT_SLOP: f64 = 3.0;

/// Dugmad titlebara.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TitleButton { Close, Minimize, Maximize }

/// Središta dugmadi za titlebar zadate širine: (dugme, cx). Dugme koje ne stane
/// (prozor je preuzak) se izostavlja — i crtanje i klik koriste ovu istu listu.
fn button_centers(width: f64) -> Vec<(TitleButton, f64)> {
    let step = BTN_R * 2.0 + BTN_GAP;
    let cx_close = width - BTN_RIGHT - BTN_R;
    [
        (TitleButton::Close,    cx_close),
        (TitleButton::Maximize, cx_close - step),
        (TitleButton::Minimize, cx_close - 2.0 * step),
    ]
    .into_iter()
    .filter(|(_, cx)| cx - BTN_R >= BTN_MIN_LEFT)
    .collect()
}

/// Koje dugme (ako ijedno) je ispod tačke (x, y) u titlebaru zadate širine i visine.
pub fn button_at(width: f64, height: f64, x: f64, y: f64) -> Option<TitleButton> {
    let cy = height / 2.0;
    button_centers(width).into_iter().find_map(|(b, cx)| {
        let (dx, dy) = (x - cx, y - cy);
        ((dx * dx + dy * dy).sqrt() < BTN_R + HIT_SLOP).then_some(b)
    })
}

/// Pravougaonici koji čine oblik frame-a sa zaobljenim gornjim uglovima (za XShape).
/// Koordinate pokrivaju i ivicu širine `bw`, pa ona ostaje vidljiva.
/// `w`×`h` je unutrašnja veličina frame-a, `r` radijus ugla (0 = bez zaobljenja).
pub fn shape_rects(w: u16, h: u16, r: u16, bw: u16) -> Vec<Rectangle> {
    let (w, h, bw) = (w as i32, h as i32, bw as i32);
    let ow = w + 2 * bw;                          // vanjska širina
    let oh = h + 2 * bw;
    let r = ((r as i32 + bw).min(ow / 2).min(oh / 2)).max(0);
    let mut out = Vec::with_capacity(r as usize + 1);
    for row in 0..r {
        // koliko piksela se odsijeca slijeva i zdesna u ovom redu
        let dy = r as f64 - row as f64 - 0.5;
        let dx = ((r * r) as f64 - dy * dy).max(0.0).sqrt();
        let cut = (r as f64 - dx).round() as i32;
        let width = ow - 2 * cut;
        if width > 0 {
            out.push(Rectangle { x: (cut - bw) as i16, y: (row - bw) as i16, width: width as u16, height: 1 });
        }
    }
    if oh > r {
        out.push(Rectangle { x: (-bw) as i16, y: (r - bw) as i16, width: ow as u16, height: (oh - r) as u16 });
    }
    out
}

/// Postavi oblik frame-a (zaobljeni gornji uglovi). Vraća Err ako server nema XShape.
pub fn apply_shape<C: Connection>(conn: &C, frame: Window, w: u16, h: u16, r: u16, bw: u16) -> Result<()> {
    use x11rb::protocol::shape::{self, ConnectionExt as _};
    let rects = shape_rects(w, h, r, bw);
    conn.shape_rectangles(shape::SO::SET, shape::SK::BOUNDING, ClipOrdering::UNSORTED, frame, 0, 0, &rects)?;
    Ok(())
}

/// Ima li server XShape ekstenziju.
pub fn shape_available<C: Connection>(conn: &C) -> bool {
    use x11rb::protocol::shape::X11_EXTENSION_NAME;
    matches!(conn.extension_information(X11_EXTENSION_NAME), Ok(Some(_)))
}

// ── TitlebarRenderer ──────────────────────────────────────────────────────────

pub struct TitlebarRenderer {
    theme: Theme,
}

impl TitlebarRenderer {
    pub fn new(theme: Theme) -> Self {
        Self { theme }
    }

    pub fn update_theme(&mut self, theme: Theme) {
        self.theme = theme;
    }

    /// Renderiraj titlebar na X11 frame prozor.
    pub fn render<C: Connection>(
        &self,
        conn: &C,
        frame: Window,
        depth: u8,
        width: u16,
        focused: bool,
        attention: bool,
        title: &str,
    ) -> Result<()> {
        let w = width as i32;
        let h = self.theme.titlebar_height as i32;
        let r = self.theme.corner_radius as f64;
        if w <= 0 || h <= 0 {
            return Ok(());      // Cairo ne može napraviti praznu površinu
        }

        // 1. Napravi Cairo ImageSurface (software rendering u RAM-u)
        let mut surface = ImageSurface::create(Format::Rgb24, w, h)?;
        let cr = Context::new(&surface)?;

        // 2. Pozadina sa zaobljenim gornjim uglovima
        self.draw_background(&cr, w as f64, h as f64, r, focused);

        // 3. Accent linija na dnu (1.5px)
        // Program traži pažnju: naglašena traka i naslov u boji akcenta
        let urgent = attention && !focused;
        let accent = if focused || urgent { self.theme.accent } else { self.theme.border };
        self.draw_accent_line(&cr, w as f64, h as f64, accent, if urgent { 3.5 } else { 1.5 });

        // 4. Title tekst sa Pango
        let fg = if urgent { self.theme.accent } else { self.theme.titlebar_ink(focused) };
        // Naslov završava prije prvog (najljevijeg) vidljivog dugmeta
        let right_edge = button_centers(w as f64)
            .iter().map(|(_, cx)| cx - BTN_R).fold(w as f64, f64::min);
        let text_w = right_edge - TITLE_LEFT - 8.0;
        if text_w >= MIN_TITLE_W {
            self.draw_title(&cr, title, fg, text_w, right_edge, w as f64, h as f64);
        }

        // 5. Tri dugmadi desno
        self.draw_buttons(&cr, w as f64, h as f64, focused);

        // 6. Flush surface na ekran — drop cr prije blit-a
        cr.target().flush();
        drop(cr);

        // 7. Prebaci pixel data na X11 prozor
        self.blit_to_window(conn, frame, depth, &mut surface, w as u16, h as u16)?;

        Ok(())
    }

    // ── Drawing primitivi ─────────────────────────────────────────────────────

    fn draw_background(&self, cr: &Context, w: f64, h: f64, r: f64, focused: bool) {
        let (top, bottom) = self.theme.titlebar_colors(focused);
        // Vertikalni gradijent (ili puna boja kad su obje jednake)
        let grad = cairo::LinearGradient::new(0.0, 0.0, 0.0, h);
        let (tr, tg, tb) = top.to_f64();
        let (br, bg_, bb) = bottom.to_f64();
        grad.add_color_stop_rgb(0.0, tr, tg, tb);
        grad.add_color_stop_rgb(1.0, br, bg_, bb);
        cr.set_source(&grad).ok();

        // Zaobljeni gornji uglovi, ravni donji
        cr.new_path();
        cr.arc(r,     r, r, std::f64::consts::PI,       3.0 * std::f64::consts::PI / 2.0);
        cr.arc(w - r, r, r, 3.0 * std::f64::consts::PI / 2.0, 0.0);
        cr.line_to(w, h);
        cr.line_to(0.0, h);
        cr.close_path();
        cr.fill().ok();
    }

    fn draw_accent_line(&self, cr: &Context, w: f64, h: f64, color: Rgb, thickness: f64) {
        let (r, g, b) = color.to_f64();
        cr.set_source_rgb(r, g, b);
        cr.rectangle(0.0, h - thickness, w, thickness);
        cr.fill().ok();
    }

    fn draw_title(&self, cr: &Context, title: &str, fg: Rgb, max_w: f64, right_edge: f64, w: f64, h: f64) {
        let layout = pc::create_layout(cr);

        // Font iz teme
        let mut fd = FontDescription::new();
        fd.set_family(&self.theme.font);
        fd.set_size((self.theme.font_size * pango::SCALE as f64) as i32);
        layout.set_font_description(Some(&fd));

        // Ellipsize ako je predugačak
        layout.set_width((max_w * pango::SCALE as f64) as i32);
        layout.set_ellipsize(EllipsizeMode::End);
        layout.set_single_paragraph_mode(true);
        // naslov je od programa: GLib ne prima NUL (v. read_title u wm-core)
        let title: String = title.chars().filter(|c| !c.is_control()).collect();
        layout.set_text(&title);

        let (text_w, text_h) = layout.pixel_size();
        let y = (h - text_h as f64) / 2.0;
        let x = match self.theme.title_align {
            TitleAlign::Left => TITLE_LEFT,
            // sredina prozora, ali nikad preko dugmadi ni lijeve margine
            TitleAlign::Center => ((w - text_w as f64) / 2.0)
                .min(right_edge - 8.0 - text_w as f64)
                .max(TITLE_LEFT),
        };

        let (r, g, b) = fg.to_f64();
        cr.set_source_rgb(r, g, b);
        cr.move_to(x, y);
        pc::show_layout(cr, &layout);
    }

    fn draw_buttons(&self, cr: &Context, w: f64, h: f64, focused: bool) {
        let cy = h / 2.0;
        for (btn, cx) in button_centers(w) {
            match self.theme.button_style {
                ButtonStyle::Circles => {
                    let base = match btn {
                        TitleButton::Close    => self.theme.button_close,
                        TitleButton::Maximize => self.theme.button_max,
                        TitleButton::Minimize => self.theme.button_min,
                    };
                    // neaktivan prozor: dugme se pretapa ka boji naslovne trake (na svetlim temama tamnjenje izgleda teško)
                    let color = if focused { base } else { blend(base, self.theme.titlebar_unfocused, 0.55) };
                    self.draw_btn(cr, cx, cy, BTN_R, color);
                }
                ButtonStyle::Icons => self.draw_icon(cr, btn, cx, cy, self.theme.titlebar_ink(focused)),
            }
        }
    }

    /// Jednobojni simbol dugmeta: crta – □ ✕ (stil AudioWave).
    fn draw_icon(&self, cr: &Context, btn: TitleButton, cx: f64, cy: f64, ink: Rgb) {
        let (r, g, b) = ink.to_f64();
        cr.set_source_rgb(r, g, b);
        cr.set_line_width(1.3);
        cr.set_line_cap(cairo::LineCap::Round);
        let a = 4.5;
        match btn {
            TitleButton::Minimize => {
                cr.move_to(cx - a, cy + 2.0);
                cr.line_to(cx + a, cy + 2.0);
            }
            TitleButton::Maximize => {
                cr.rectangle(cx - a + 0.5, cy - a + 0.5, 2.0 * a - 1.0, 2.0 * a - 1.0);
            }
            TitleButton::Close => {
                cr.move_to(cx - a, cy - a);
                cr.line_to(cx + a, cy + a);
                cr.move_to(cx + a, cy - a);
                cr.line_to(cx - a, cy + a);
            }
        }
        cr.stroke().ok();
    }

    fn draw_btn(&self, cr: &Context, cx: f64, cy: f64, r: f64, color: Rgb) {
        // Filled circle
        let (r_, g, b) = color.to_f64();
        cr.set_source_rgb(r_, g, b);
        cr.arc(cx, cy, r, 0.0, 2.0 * std::f64::consts::PI);
        cr.fill().ok();

        // Subtle dark border
        let border = dim(color);
        let (br, bg_, bb) = border.to_f64();
        cr.set_source_rgba(br, bg_, bb, 0.4);
        cr.set_line_width(0.8);
        cr.arc(cx, cy, r - 0.4, 0.0, 2.0 * std::f64::consts::PI);
        cr.stroke().ok();
    }

    // ── X11 blit ─────────────────────────────────────────────────────────────

    /// Prebaci Cairo pixel buffer na X11 prozor koristeći PutImage.
    fn blit_to_window<C: Connection>(
        &self,
        conn: &C,
        window: Window,
        depth: u8,
        surface: &mut ImageSurface,
        w: u16,
        h: u16,
    ) -> Result<()> {
        // Dohvati pixel data iz Cairo surface
        let mut data = surface.data()
            .map_err(|_| anyhow::anyhow!("Ne mogu dohvatiti Cairo surface data"))?;
        if depth == 32 {
            // RGB24 ne garantuje alfa bajt: za 32-bitni (ARGB) okvir titlebar mora biti neproziran
            opaque_alpha(&mut data);
        }

        // Cairo ARgb32 = BGRA u memoriji na little-endian
        // X11 PutImage očekuje isti format za 32-bit visual
        let gc = conn.generate_id()?;
        conn.create_gc(gc, window, &CreateGCAux::new())?;

        conn.put_image(
            ImageFormat::Z_PIXMAP,
            window,
            gc,
            w,
            h,
            0,  // dst_x
            0,  // dst_y
            0,  // left_pad
            if depth == 32 { 32 } else { 24 },
            &data,
        ).map_err(anyhow::Error::from)?;

        conn.free_gc(gc).map_err(anyhow::Error::from)?;
        Ok(())
    }
}

// ── Helperi ───────────────────────────────────────────────────────────────────

/// Postavi alfa bajt (BGRA u memoriji, little-endian) svakog piksela na 255.
fn opaque_alpha(data: &mut [u8]) {
    for px in data.chunks_exact_mut(4) {
        px[3] = 0xff;
    }
}

/// Pomrači boju za unfocused / border efekat.
/// `a` pomešano sa `b` (t = udeo boje `b`, 0..1)
fn blend(a: Rgb, b: Rgb, t: f64) -> Rgb {
    let m = |x: u8, y: u8| (x as f64 + (y as f64 - x as f64) * t).round().clamp(0.0, 255.0) as u8;
    Rgb { r: m(a.r, b.r), g: m(a.g, b.g), b: m(a.b, b.b) }
}

fn dim(c: Rgb) -> Rgb {
    Rgb {
        r: (c.r as u16 * 55 / 100) as u8,
        g: (c.g as u16 * 55 / 100) as u8,
        b: (c.b as u16 * 55 / 100) as u8,
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn inactive_circles_fade_toward_titlebar() {
        let red = Rgb::from_hex("#d0605e");
        let light = Rgb::from_hex("#edf1f5");
        let faded = blend(red, light, 0.55);
        // svetlije od originala (ne tamnije kao ranije) i između dve boje
        assert!(faded.r > red.r && faded.g > red.g && faded.b > red.b);
        assert!(faded.r <= light.r && faded.g <= light.g && faded.b <= light.b);
        assert_eq!(blend(red, light, 0.0), red);
        assert_eq!(blend(red, light, 1.0), light);
    }

    use super::*;

    #[test]
    fn buttons_hit_and_miss() {
        let w = 400.0;
        let cy = 16.0;
        let close = w - BTN_RIGHT - BTN_R;
        assert_eq!(button_at(w, 32.0, close, cy), Some(TitleButton::Close));
        assert_eq!(button_at(w, 32.0, close - 22.0, cy), Some(TitleButton::Maximize));
        assert_eq!(button_at(w, 32.0, close - 44.0, cy), Some(TitleButton::Minimize));
        assert_eq!(button_at(w, 32.0, 50.0, cy), None);
        assert_eq!(button_at(w, 32.0, close, cy + 30.0), None);
    }

    #[test]
    fn narrow_window_drops_buttons_and_never_overlaps() {
        assert_eq!(button_centers(400.0).len(), 3);
        let n = button_centers(60.0);
        assert!(n.len() < 3);
        for (_, cx) in &n { assert!(cx - BTN_R >= BTN_MIN_LEFT); }
        assert!(button_centers(5.0).is_empty());
        assert_eq!(button_at(5.0, 32.0, 2.0, 16.0), None);
    }

    #[test]
    fn shape_has_rounded_top_and_full_body() {
        let rects = shape_rects(100, 50, 6, 1);
        // prvi red je najuži, tijelo ispod zaobljenja pokriva punu širinu + ivice
        assert!(rects[0].width < 102);
        let body = rects.last().unwrap();
        assert_eq!((body.x, body.width), (-1, 102));
        assert_eq!(body.y as i32 + body.height as i32, 51);   // do donje ivice
        // r = 0 daje jedan pravougaonik
        assert_eq!(shape_rects(100, 50, 0, 0).len(), 1);
        // minijaturni frame ne smije paničiti
        let _ = shape_rects(1, 1, 6, 1);
        let _ = shape_rects(0, 0, 6, 0);
    }
}
