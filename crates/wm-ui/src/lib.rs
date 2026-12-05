// crates/wm-ui/src/lib.rs

//! Zajedničko za prozore koje WM sam crta preko ekrana (runner, Alt+Tab):
//! Cairo/Pango crtanje (zaobljeno, tekst sa svim našim slovima), prozor sa providnošću kad
//! radi kompozitor (picom), kratko pojavljivanje, ikone i sličice prozora.

pub mod icons;
pub mod keyboard;
pub mod thumbs;

use cairo::{Context, Format, ImageSurface};
use pango::{EllipsizeMode, FontDescription, Weight};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::*;
use x11rb::wrapper::ConnectionExt as _;

use wm_theme::Rgb;

// ── crtanje ──────────────────────────────────────────────────────────────────

pub fn set_color(cr: &Context, c: Rgb, alpha: f64) {
    cr.set_source_rgba(c.r as f64 / 255.0, c.g as f64 / 255.0, c.b as f64 / 255.0, alpha);
}

/// Boja između `a` i `b` (t = 0 → a, t = 1 → b).
pub fn mix(a: Rgb, b: Rgb, t: f64) -> Rgb {
    let m = |x: u8, y: u8| (x as f64 + (y as f64 - x as f64) * t).round().clamp(0.0, 255.0) as u8;
    Rgb { r: m(a.r, b.r), g: m(a.g, b.g), b: m(a.b, b.b) }
}

/// Tekst na akcentnoj boji: taman na svijetloj, svijetao na tamnoj.
pub fn text_on(c: Rgb) -> Rgb {
    let lum = 0.2126 * c.r as f64 + 0.7152 * c.g as f64 + 0.0722 * c.b as f64;
    if lum > 150.0 { Rgb { r: 20, g: 20, b: 28 } } else { Rgb { r: 255, g: 255, b: 255 } }
}

pub fn rounded_rect(cr: &Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    use std::f64::consts::{FRAC_PI_2, PI};
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -FRAC_PI_2, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, FRAC_PI_2);
    cr.arc(x + r, y + h - r, r, FRAC_PI_2, PI);
    cr.arc(x + r, y + r, r, PI, PI + FRAC_PI_2);
    cr.close_path();
}

/// Kako se tekst crta.
#[derive(Clone)]
pub struct TextStyle<'a> {
    pub font: &'a str,
    pub size: f64,            // u tačkama
    pub bold: bool,
    pub color: Rgb,
    pub alpha: f64,
    pub center: bool,
}

/// Tekst bez NUL-a i kontrolnih znakova (osim novog reda/taba): GLib ne prima NUL, a tekst ovde
/// dolazi i od programa (naslovi prozora, nazivi iz .desktop fajlova).
pub fn safe_text(t: &str) -> std::borrow::Cow<'_, str> {
    if t.chars().any(|c| c.is_control() && c != '\n' && c != '\t') {
        t.chars().filter(|&c| !c.is_control() || c == '\n' || c == '\t').collect::<String>().into()
    } else {
        t.into()
    }
}

/// Nacrtaj jedan red teksta (`…` ako ne stane u `max_w`). Vraća (širinu, visinu) u pikselima.
pub fn text(cr: &Context, t: &str, x: f64, y: f64, max_w: f64, st: &TextStyle) -> (f64, f64) {
    let layout = pangocairo::functions::create_layout(cr);
    let mut fd = FontDescription::from_string(st.font);
    fd.set_size((st.size * pango::SCALE as f64) as i32);
    if st.bold { fd.set_weight(Weight::Bold); }
    layout.set_font_description(Some(&fd));
    layout.set_text(&safe_text(t));
    layout.set_ellipsize(EllipsizeMode::End);
    if max_w > 0.0 {
        layout.set_width((max_w * pango::SCALE as f64) as i32);
    }
    if st.center {
        layout.set_alignment(pango::Alignment::Center);
    }
    let (w, h) = layout.pixel_size();
    set_color(cr, st.color, st.alpha);
    cr.move_to(x, y);
    pangocairo::functions::show_layout(cr, &layout);
    (w as f64, h as f64)
}

/// Visina reda teksta za dati font (bez crtanja).
pub fn line_height(font: &str, size: f64) -> f64 {
    let Ok(s) = ImageSurface::create(Format::ARgb32, 1, 1) else { return size * 1.6 };
    let Ok(cr) = Context::new(&s) else { return size * 1.6 };
    let layout = pangocairo::functions::create_layout(&cr);
    let mut fd = FontDescription::from_string(font);
    fd.set_size((size * pango::SCALE as f64) as i32);
    layout.set_font_description(Some(&fd));
    layout.set_text("Ag");
    layout.pixel_size().1 as f64
}

/// Nacrtaj sliku (ikonu, sličicu) skaliranu u pravougaonik, sa očuvanim odnosom stranica.
pub fn draw_image(cr: &Context, img: &ImageSurface, x: f64, y: f64, w: f64, h: f64, radius: f64) {
    let (iw, ih) = (img.width() as f64, img.height() as f64);
    if iw <= 0.0 || ih <= 0.0 { return; }
    let s = (w / iw).min(h / ih);
    let (dw, dh) = (iw * s, ih * s);
    let (dx, dy) = (x + (w - dw) / 2.0, y + (h - dh) / 2.0);
    let _ = cr.save();
    if radius > 0.0 {
        rounded_rect(cr, dx, dy, dw, dh, radius);
        cr.clip();
    }
    cr.translate(dx, dy);
    cr.scale(s, s);
    let _ = cr.set_source_surface(img, 0.0, 0.0);
    cr.source().set_filter(if s < 1.0 { cairo::Filter::Good } else { cairo::Filter::Best });
    let _ = cr.paint();
    let _ = cr.restore();
}

// ── prozor preko ekrana ──────────────────────────────────────────────────────

/// Radi li kompozitor (picom…): tada prozor može biti providan i zamućenja pozadine ima smisla.
pub fn compositor_running<C: Connection>(conn: &C, screen_num: usize) -> bool {
    let name = format!("_NET_WM_CM_S{screen_num}");
    conn.intern_atom(false, name.as_bytes()).ok()
        .and_then(|c| c.reply().ok())
        .and_then(|a| conn.get_selection_owner(a.atom).ok()?.reply().ok())
        .is_some_and(|o| o.owner != x11rb::NONE)
}

/// 32-bitni (ARGB) visual ekrana, ako postoji.
fn argb_visual(screen: &Screen) -> Option<Visualid> {
    screen.allowed_depths.iter().find(|d| d.depth == 32)
        .and_then(|d| d.visuals.iter().find(|v| v.class == VisualClass::TRUE_COLOR))
        .map(|v| v.visual_id)
}

/// Prozor bez okvira preko svega (override-redirect), u koji se crta gotova slika.
pub struct Overlay {
    pub window: Window,
    pub w: u16,
    pub h: u16,
    depth: u8,
    gc: Gcontext,
    colormap: Option<Colormap>,
    /// prozor ima alfa kanal (kompozitor radi): pozadina može biti poluprovidna
    pub translucent: bool,
}

impl Overlay {
    pub fn create<C: Connection>(
        conn: &C, screen: &Screen, screen_num: usize,
        x: i16, y: i16, w: u16, h: u16, events: EventMask, title: &str,
    ) -> anyhow::Result<Self> {
        let window = conn.generate_id()?;
        let gc = conn.generate_id()?;
        let argb = if compositor_running(conn, screen_num) { argb_visual(screen) } else { None };
        let (depth, visual, colormap) = match argb {
            Some(v) => {
                let cm = conn.generate_id()?;
                conn.create_colormap(ColormapAlloc::NONE, cm, screen.root, v)?;
                (32u8, v, Some(cm))
            }
            None => (screen.root_depth, screen.root_visual, None),
        };
        let mut aux = CreateWindowAux::new()
            .override_redirect(1)
            .border_pixel(0)
            .background_pixel(0)
            .event_mask(events | EventMask::EXPOSURE);
        if let Some(cm) = colormap { aux = aux.colormap(cm); }
        conn.create_window(depth, window, screen.root, x, y, w.max(1), h.max(1), 0,
            WindowClass::INPUT_OUTPUT, visual, &aux)?;
        conn.create_gc(gc, window, &CreateGCAux::new())?;
        // ime i klasa (picom pravila, xprop)
        let _ = conn.change_property8(PropMode::REPLACE, window, AtomEnum::WM_NAME, AtomEnum::STRING, title.as_bytes());
        let _ = conn.change_property8(PropMode::REPLACE, window, AtomEnum::WM_CLASS, AtomEnum::STRING, b"wavewm\0WaveWM\0");
        Ok(Self { window, w, h, depth, gc, colormap, translucent: colormap.is_some() })
    }

    pub fn move_resize<C: Connection>(&mut self, conn: &C, x: i16, y: i16, w: u16, h: u16) -> anyhow::Result<()> {
        conn.configure_window(self.window, &ConfigureWindowAux::new()
            .x(x as i32).y(y as i32).width(w.max(1) as u32).height(h.max(1) as u32))?;
        self.w = w;
        self.h = h;
        Ok(())
    }

    /// Prikaži iznad svega; uz kompozitor kratko pojavljivanje (providnost 0 → 1, ~80 ms).
    pub fn show<C: Connection>(&self, conn: &C, animate: bool) -> anyhow::Result<()> {
        let opacity = conn.intern_atom(false, b"_NET_WM_WINDOW_OPACITY")?.reply()?.atom;
        let fade = animate && self.translucent;
        if fade {
            conn.change_property32(PropMode::REPLACE, self.window, opacity, AtomEnum::CARDINAL, &[0])?;
        }
        conn.map_window(self.window)?;
        conn.configure_window(self.window, &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE))?;
        conn.flush()?;
        if fade {
            for step in 1..=4u32 {
                std::thread::sleep(std::time::Duration::from_millis(18));
                let v = if step == 4 { u32::MAX } else { (u32::MAX / 4) * step };
                conn.change_property32(PropMode::REPLACE, self.window, opacity, AtomEnum::CARDINAL, &[v])?;
                conn.flush()?;
            }
            conn.delete_property(self.window, opacity)?;
        }
        Ok(())
    }

    /// Prebaci nacrtanu sliku (ARGB32, iste veličine kao prozor) na ekran.
    pub fn present<C: Connection>(&self, conn: &C, surface: &mut ImageSurface) -> anyhow::Result<()> {
        surface.flush();
        let (w, h) = (surface.width() as u16, surface.height() as u16);
        let stride = surface.stride() as usize;
        let data = surface.data()?;
        // put_image ima ograničenu veličinu zahtjeva: šalje se u trakama
        let max = (conn.maximum_request_bytes().saturating_sub(64)).max(stride);
        let rows_per = (max / stride).max(1);
        let mut y = 0usize;
        while y < h as usize {
            let n = rows_per.min(h as usize - y);
            conn.put_image(ImageFormat::Z_PIXMAP, self.window, self.gc, w, n as u16, 0, y as i16, 0, self.depth,
                &data[y * stride..(y + n) * stride])?;
            y += n;
        }
        conn.flush()?;
        Ok(())
    }

    /// Kao `present`, ali prenosi samo pravougaonik (x, y, w, h): za male promjene (kucanje, sat).
    #[allow(clippy::too_many_arguments)]
    pub fn present_region<C: Connection>(&self, conn: &C, surface: &mut ImageSurface,
                                         x: i32, y: i32, w: i32, h: i32) -> anyhow::Result<()> {
        surface.flush();
        let (sw, sh) = (surface.width(), surface.height());
        let (x0, y0) = (x.clamp(0, sw), y.clamp(0, sh));
        let (x1, y1) = (x.saturating_add(w).clamp(0, sw), y.saturating_add(h).clamp(0, sh));
        if x1 <= x0 || y1 <= y0 {
            return Ok(());
        }
        let stride = surface.stride() as usize;
        let data = surface.data()?;
        let row = (x1 - x0) as usize * 4;
        let max = conn.maximum_request_bytes().saturating_sub(64).max(row);
        let rows_per = (max / row).max(1);
        let mut buf = Vec::with_capacity(row * rows_per.min((y1 - y0) as usize));
        let mut y = y0 as usize;
        while y < y1 as usize {
            let n = rows_per.min(y1 as usize - y);
            buf.clear();
            for r in y..y + n {
                let off = r * stride + x0 as usize * 4;
                buf.extend_from_slice(&data[off..off + row]);
            }
            conn.put_image(ImageFormat::Z_PIXMAP, self.window, self.gc, (x1 - x0) as u16, n as u16,
                x0 as i16, y as i16, 0, self.depth, &buf)?;
            y += n;
        }
        conn.flush()?;
        Ok(())
    }

    pub fn destroy<C: Connection>(self, conn: &C) {
        let _ = conn.free_gc(self.gc);
        let _ = conn.destroy_window(self.window);
        if let Some(cm) = self.colormap { let _ = conn.free_colormap(cm); }
    }
}

/// Pozadina panela: poluprovidna uz kompozitor (picom je može zamutiti), inače puna boja.
pub fn panel_background(cr: &Context, w: f64, h: f64, radius: f64, bg: Rgb, border: Rgb, translucent: bool) {
    let _ = cr.save();
    cr.set_operator(cairo::Operator::Source);
    cr.set_source_rgba(0.0, 0.0, 0.0, 0.0);
    let _ = cr.paint();
    let _ = cr.restore();
    if translucent {
        rounded_rect(cr, 0.5, 0.5, w - 1.0, h - 1.0, radius);
    } else {
        cr.rectangle(0.0, 0.0, w, h);   // bez kompozitora uglovi bi bili crni: pun pravougaonik
    }
    set_color(cr, bg, if translucent { 0.93 } else { 1.0 });
    let _ = cr.fill_preserve();
    set_color(cr, border, 1.0);
    cr.set_line_width(1.0);
    let _ = cr.stroke();
}

#[cfg(test)]
mod tests {
    /// Naslov prozora dolazi od programa i može sadržati NUL i druge kontrolne znakove;
    /// crtanje ne sme da padne (GLib odbija NUL u stringu).
    #[test]
    fn text_with_control_characters_does_not_panic() {
        let surf = cairo::ImageSurface::create(cairo::Format::ARgb32, 200, 40).unwrap();
        let cr = cairo::Context::new(&surf).unwrap();
        let st = super::TextStyle { font: "Sans", size: 10.0, bold: false, color: wm_theme::Rgb { r: 255, g: 255, b: 255 }, alpha: 1.0, center: false };
        super::text(&cr, "a\0b\x1b[31mc\x07", 0.0, 0.0, 150.0, &st);
    }
    use super::*;

    #[test]
    fn mixing_and_contrast() {
        let a = Rgb { r: 0, g: 0, b: 0 };
        let b = Rgb { r: 200, g: 100, b: 50 };
        assert_eq!(mix(a, b, 0.5), Rgb { r: 100, g: 50, b: 25 });
        assert_eq!(mix(a, b, 0.0), a);
        assert_eq!(text_on(Rgb { r: 240, g: 240, b: 200 }).r, 20);
        assert_eq!(text_on(Rgb { r: 30, g: 60, b: 140 }).r, 255);
    }

    #[test]
    fn text_with_serbian_letters_renders() {
        let mut s = ImageSurface::create(Format::ARgb32, 200, 40).unwrap();
        {
            let cr = Context::new(&s).unwrap();
            let st = TextStyle { font: "Sans", size: 11.0, bold: false, color: Rgb { r: 255, g: 255, b: 255 }, alpha: 1.0, center: false };
            let (w, h) = text(&cr, "Čačak, Đurđevdan, ćirilica: Љубав", 2.0, 2.0, 190.0, &st);
            assert!(w > 10.0 && h > 5.0);
        }
        let data = s.data().unwrap();
        assert!(data.iter().any(|&b| b != 0), "ništa nije nacrtano");
    }
}
