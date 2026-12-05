// crates/wm-core/src/switcher.rs

//! Alt+Tab: kartice prozora sa sličicom sadržaja, ikonom programa i naslovom, u bojama teme.
//!
//!   Alt+Tab / Alt+Shift+Tab   sljedeći / prethodni (otpuštanje Alta bira)
//!   Alt+`                     samo prozori istog programa
//!   ←→↑↓                      kretanje po karticama
//!   Q                         zatvori izabrani prozor (switcher ostaje otvoren)
//!   miš                       pokazivač bira karticu, klik je otvara
//!   Esc                       odustani

use cairo::{Context, Format, ImageSurface};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::*;

use wm_theme::Theme;

use crate::ui::{self, Overlay, TextStyle};

/// Jedna kartica.
#[derive(Clone)]
pub struct SwitchEntry {
    pub window: Window,
    pub title: String,
    /// ime programa (WM_CLASS), za podnaslov
    pub app: String,
    pub desktop: usize,
    pub desktop_name: String,
    pub minimized: bool,
    pub sticky: bool,
    /// koliko prozora ovog programa (kad su grupisani)
    pub count: usize,
    pub icon: Option<ImageSurface>,
    pub thumb: Option<ImageSurface>,
}

/// Raspored kartica: kolone, redovi, veličina kartice.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    pub cols: usize,
    pub rows: usize,
    pub card_w: f64,
    pub card_h: f64,
    pub w: u16,
    pub h: u16,
}

const PAD: f64 = 18.0;
const GAP: f64 = 12.0;
const FOOTER: f64 = 30.0;

/// Kartice u redove tako da sve stane u `max_w`; previše redova = sitnije kartice.
pub fn layout(n: usize, previews: bool, max_w: u16, max_h: u16) -> Layout {
    let (mut cw, mut ch) = if previews { (232.0, 196.0) } else { (132.0, 128.0) };
    let n = n.max(1);
    loop {
        let cols = (((max_w as f64 - 2.0 * PAD + GAP) / (cw + GAP)).floor() as usize).clamp(1, n);
        let rows = n.div_ceil(cols);
        let w = 2.0 * PAD + cols as f64 * cw + (cols as f64 - 1.0) * GAP;
        let h = 2.0 * PAD + rows as f64 * ch + (rows as f64 - 1.0) * GAP + FOOTER;
        if h <= max_h as f64 || cw < 90.0 {
            return Layout { cols, rows, card_w: cw, card_h: ch, w: w.round() as u16, h: (h.round() as u16).min(max_h.max(1)) };
        }
        cw *= 0.85;
        ch *= 0.85;
    }
}

/// Indeks kartice ispod tačke (x, y) unutar prozora switchera.
pub fn hit(l: &Layout, n: usize, x: f64, y: f64) -> Option<usize> {
    let (cx, cy) = (x - PAD, y - PAD);
    if cx < 0.0 || cy < 0.0 { return None; }
    let col = (cx / (l.card_w + GAP)) as usize;
    let row = (cy / (l.card_h + GAP)) as usize;
    let in_card = cx - col as f64 * (l.card_w + GAP) <= l.card_w && cy - row as f64 * (l.card_h + GAP) <= l.card_h;
    let i = row * l.cols + col;
    (col < l.cols && in_card && i < n).then_some(i)
}

/// Jedna kartica po programu (prvi = najskorije korišten prozor tog programa), sa brojem prozora.
pub fn group_by_app(entries: Vec<SwitchEntry>) -> Vec<SwitchEntry> {
    let mut out: Vec<SwitchEntry> = Vec::new();
    for e in entries {
        let key = e.app.to_lowercase();
        match out.iter_mut().find(|o| !key.is_empty() && o.app.to_lowercase() == key) {
            Some(o) => o.count += 1,
            None => out.push(e),
        }
    }
    out
}

pub struct Switcher {
    pub visible: bool,
    overlay: Option<Overlay>,
    entries: Vec<SwitchEntry>,
    selected: usize,
    layout: Layout,
    pos: (i16, i16),
    previews: bool,
    current_desktop: usize,
    grouped: bool,
}

impl Switcher {
    pub fn new() -> Self {
        Self {
            visible: false, overlay: None, entries: Vec::new(), selected: 0,
            layout: layout(1, true, 800, 600), pos: (0, 0), previews: true, current_desktop: 0, grouped: false,
        }
    }

    pub fn window(&self) -> Option<Window> {
        self.overlay.as_ref().map(|o| o.window)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn show<C: Connection>(
        &mut self, conn: &C, screen: &Screen, screen_num: usize, theme: &Theme,
        area: (i16, i16, u16, u16), entries: Vec<SwitchEntry>, previews: bool,
        current_desktop: usize, grouped: bool, animate: bool,
    ) -> anyhow::Result<()> {
        if entries.is_empty() { return Ok(()); }
        self.entries = entries;
        self.selected = if self.entries.len() > 1 { 1 } else { 0 };
        self.previews = previews;
        self.current_desktop = current_desktop;
        self.grouped = grouped;
        self.visible = true;
        let (ax, ay, aw, ah) = area;
        self.layout = layout(self.entries.len(), previews, (aw as f64 * 0.92) as u16, (ah as f64 * 0.9) as u16);
        self.pos = (
            (ax as i32 + (aw as i32 - self.layout.w as i32) / 2) as i16,
            (ay as i32 + (ah as i32 - self.layout.h as i32) / 2) as i16,
        );
        let ov = Overlay::create(conn, screen, screen_num, self.pos.0, self.pos.1, self.layout.w, self.layout.h,
            EventMask::BUTTON_PRESS | EventMask::POINTER_MOTION, "wavewm-switcher")?;
        self.overlay = Some(ov);
        self.render(conn, theme)?;
        if let Some(ov) = &self.overlay { ov.show(conn, animate)?; }
        self.render(conn, theme)?;
        Ok(())
    }

    pub fn next(&mut self) {
        if !self.entries.is_empty() { self.selected = (self.selected + 1) % self.entries.len(); }
    }

    pub fn prev(&mut self) {
        if !self.entries.is_empty() {
            self.selected = if self.selected == 0 { self.entries.len() - 1 } else { self.selected - 1 };
        }
    }

    /// Strelice: lijevo/desno po jedna, gore/dolje po red.
    pub fn step(&mut self, dx: isize, dy: isize) {
        let n = self.entries.len() as isize;
        if n == 0 { return; }
        let cols = self.layout.cols as isize;
        let mut i = self.selected as isize + dx + dy * cols;
        if dy != 0 && !(0..n).contains(&i) { i = self.selected as isize; }   // nema reda: ostani
        self.selected = i.rem_euclid(n) as usize;
    }

    pub fn select_last(&mut self) {
        if !self.entries.is_empty() { self.selected = self.entries.len() - 1; }
    }

    pub fn selected_window(&self) -> Option<Window> {
        self.entries.get(self.selected).map(|e| e.window)
    }

    /// Prozor je zatvoren (Q) ili nestao: kartica se uklanja. Vraća false ako nema više kartica.
    pub fn remove<C: Connection>(&mut self, conn: &C, theme: &Theme, window: Window) -> anyhow::Result<bool> {
        let Some(i) = self.entries.iter().position(|e| e.window == window) else { return Ok(true) };
        self.entries.remove(i);
        if self.entries.is_empty() { return Ok(false); }
        if self.selected >= self.entries.len() { self.selected = self.entries.len() - 1; }
        // veličina prozora se ne mijenja dok je otvoren (bez skakanja); kartice se samo pomjere
        self.render(conn, theme)?;
        Ok(true)
    }

    /// Pokazivač preko kartice: izaberi je.
    pub fn hover<C: Connection>(&mut self, conn: &C, theme: &Theme, x: i16, y: i16) -> anyhow::Result<()> {
        if let Some(i) = hit(&self.layout, self.entries.len(), x as f64, y as f64) {
            if i != self.selected {
                self.selected = i;
                self.render(conn, theme)?;
            }
        }
        Ok(())
    }

    /// Kartica pod tačkom (klik).
    pub fn index_at(&self, x: i16, y: i16) -> Option<usize> {
        hit(&self.layout, self.entries.len(), x as f64, y as f64)
    }

    pub fn select(&mut self, i: usize) {
        if i < self.entries.len() { self.selected = i; }
    }

    pub fn hide<C: Connection>(&mut self, conn: &C) -> anyhow::Result<()> {
        self.visible = false;
        if let Some(ov) = self.overlay.take() { ov.destroy(conn); }
        self.entries.clear();
        let _ = conn.flush();
        Ok(())
    }

    pub fn render<C: Connection>(&self, conn: &C, theme: &Theme) -> anyhow::Result<()> {
        let Some(ov) = self.overlay.as_ref() else { return Ok(()) };
        let (w, h) = (ov.w, ov.h);
        let mut surface = ImageSurface::create(Format::ARgb32, w as i32, h as i32)?;
        {
            let cr = Context::new(&surface)?;
            self.paint(&cr, theme, w as f64, h as f64, ov.translucent);
        }
        ov.present(conn, &mut surface)
    }

    fn paint(&self, cr: &Context, t: &Theme, w: f64, h: f64, translucent: bool) {
        let radius = (t.corner_radius as f64 + 6.0).clamp(8.0, 18.0);
        ui::panel_background(cr, w, h, radius, t.bg, t.border, translucent);
        let font = t.font.split(',').next().unwrap_or("Sans").trim().to_string();
        let fs = t.font_size.clamp(8.0, 14.0);
        let l = self.layout;
        let title_st = TextStyle { font: &font, size: fs, bold: true, color: t.fg, alpha: 1.0, center: true };
        let sub_st = TextStyle { font: &font, size: fs - 2.0, bold: false, color: t.fg_dim, alpha: 1.0, center: true };

        for (i, e) in self.entries.iter().enumerate() {
            let (col, row) = (i % l.cols, i / l.cols);
            let x = PAD + col as f64 * (l.card_w + GAP);
            let y = PAD + row as f64 * (l.card_h + GAP);
            if y + l.card_h > h - FOOTER { break; }   // ne bi trebalo: raspored je smanjen da stane
            let sel = i == self.selected;
            ui::rounded_rect(cr, x, y, l.card_w, l.card_h, radius - 4.0);
            ui::set_color(cr, if sel { ui::mix(t.bg_alt, t.accent, 0.25) } else { t.bg_alt }, if sel { 1.0 } else { 0.55 });
            let _ = cr.fill_preserve();
            if sel {
                ui::set_color(cr, t.accent, 1.0);
                cr.set_line_width(2.0);
                let _ = cr.stroke();
            } else {
                cr.new_path();
            }

            let inner = 10.0;
            let label_h = fs * 2.0 + 26.0;
            let (tx, ty, tw, th) = (x + inner, y + inner, l.card_w - 2.0 * inner, l.card_h - 2.0 * inner - label_h);
            let icon_big = (th.min(tw) * 0.55).min(64.0);
            if self.previews {
                // sličica (ili ikona na prigušenoj podlozi ako je nema)
                match &e.thumb {
                    Some(img) => {
                        let _ = cr.save();
                        if e.minimized { cr.push_group(); }
                        ui::draw_image(cr, img, tx, ty, tw, th, 6.0);
                        if e.minimized {
                            let _ = cr.pop_group_to_source();
                            let _ = cr.paint_with_alpha(0.45);
                        }
                        let _ = cr.restore();
                    }
                    None => {
                        ui::rounded_rect(cr, tx, ty, tw, th, 6.0);
                        ui::set_color(cr, t.bg, 0.6);
                        let _ = cr.fill();
                        self.draw_icon(cr, t, e, tx + (tw - icon_big) / 2.0, ty + (th - icon_big) / 2.0, icon_big, &font);
                    }
                }
                // mala ikona preko donjeg lijevog ugla sličice
                if e.thumb.is_some() {
                    let s = 30.0;
                    let (bx, by) = (tx + 4.0, ty + th - s + 6.0);
                    ui::rounded_rect(cr, bx - 3.0, by - 3.0, s + 6.0, s + 6.0, 8.0);
                    ui::set_color(cr, t.bg, 0.85);
                    let _ = cr.fill();
                    self.draw_icon(cr, t, e, bx, by, s, &font);
                }
            } else {
                self.draw_icon(cr, t, e, x + (l.card_w - icon_big) / 2.0, ty + (th - icon_big) / 2.0 + 4.0, icon_big, &font);
            }
            // broj prozora programa (grupisano)
            if e.count > 1 {
                let txt = format!("{}", e.count);
                let (bw, bh) = (24.0, 20.0);
                ui::rounded_rect(cr, x + l.card_w - bw - 6.0, y + 6.0, bw, bh, 10.0);
                ui::set_color(cr, t.accent, 1.0);
                let _ = cr.fill();
                ui::text(cr, &txt, x + l.card_w - bw - 6.0, y + 7.0, bw,
                    &TextStyle { color: ui::text_on(t.accent), size: fs - 2.0, ..sub_st.clone() });
            }
            // naslov i podnaslov
            let ly = y + l.card_h - label_h + 4.0;
            ui::text(cr, if e.title.is_empty() { &e.app } else { &e.title }, x + 8.0, ly, l.card_w - 16.0,
                &TextStyle { color: if sel { t.fg_bright } else { t.fg }, ..title_st.clone() });
            let mut sub = e.app.clone();
            if e.desktop != self.current_desktop && !e.sticky { sub = format!("{sub} · {}", e.desktop_name); }
            if e.minimized { sub = format!("{sub} · minimizovan"); }
            ui::text(cr, &sub, x + 8.0, ly + fs * 1.6 + 4.0, l.card_w - 16.0, &sub_st);
        }

        // podnožje: pun naslov izabranog i pomoć
        let fy = h - PAD - FOOTER + 10.0;
        if let Some(e) = self.entries.get(self.selected) {
            let help = if self.grouped { tr!("Alt+` windows of the application · Q close · Esc cancel") } else { tr!("Q close · ←→ select · Esc cancel") };
            // uzak switcher (jedna-dvije kartice): samo naslov
            let help_w = if w >= 620.0 { 300.0 } else { 0.0 };
            ui::text(cr, &e.title, PAD, fy, w - 2.0 * PAD - help_w - 10.0,
                &TextStyle { center: help_w == 0.0, color: t.fg, size: fs, bold: false, ..sub_st.clone() });
            if help_w > 0.0 {
                ui::text(cr, &help, w - PAD - help_w, fy + 1.0, help_w, &TextStyle { center: false, ..sub_st.clone() });
            }
        }
    }

    fn draw_icon(&self, cr: &Context, t: &Theme, e: &SwitchEntry, x: f64, y: f64, s: f64, font: &str) {
        match &e.icon {
            Some(img) => ui::draw_image(cr, img, x, y, s, s, 0.0),
            None => {
                ui::rounded_rect(cr, x, y, s, s, s / 4.0);
                ui::set_color(cr, ui::mix(t.accent, t.bg, 0.3), 1.0);
                let _ = cr.fill();
                let letter: String = e.app.chars().chain(e.title.chars()).find(|c| c.is_alphanumeric())
                    .map(|c| c.to_uppercase().collect()).unwrap_or_else(|| "?".into());
                ui::text(cr, &letter, x, y + s * 0.22, s, &TextStyle { font, size: s * 0.38, bold: true, color: ui::text_on(t.accent), alpha: 1.0, center: true });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(w: u32, app: &str) -> SwitchEntry {
        SwitchEntry { window: w, title: format!("t{w}"), app: app.into(), desktop: 0, desktop_name: "1".into(),
            minimized: false, sticky: false, count: 1, icon: None, thumb: None }
    }

    #[test]
    fn layout_fits_and_shrinks() {
        let l = layout(3, true, 1800, 1000);
        assert_eq!((l.cols, l.rows), (3, 1));
        assert!(l.w <= 1800);
        let many = layout(40, true, 1200, 700);
        assert!(many.h <= 700, "{many:?}");
        assert!(many.card_w < 232.0);
        assert!(many.cols * many.rows >= 40);
        let icons = layout(5, false, 1800, 1000);
        assert_eq!(icons.card_w, 132.0);
    }

    #[test]
    fn hit_testing_cards() {
        let l = layout(5, true, 2000, 1000);
        assert_eq!(hit(&l, 5, PAD + 5.0, PAD + 5.0), Some(0));
        assert_eq!(hit(&l, 5, PAD + l.card_w + GAP + 5.0, PAD + 5.0), Some(1));
        assert_eq!(hit(&l, 5, PAD + l.card_w + GAP / 2.0, PAD + 5.0), None);   // razmak
        assert_eq!(hit(&l, 5, 2.0, 2.0), None);
    }

    #[test]
    fn grouping_keeps_most_recent_and_counts() {
        let g = group_by_app(vec![e(1, "firefox"), e(2, "Alacritty"), e(3, "Firefox"), e(4, "alacritty"), e(5, "")]);
        let ids: Vec<u32> = g.iter().map(|x| x.window).collect();
        assert_eq!(ids, vec![1, 2, 5]);
        assert_eq!(g[0].count, 2);
        assert_eq!(g[1].count, 2);
    }

    #[test]
    fn stepping_wraps_and_rows() {
        let mut s = Switcher::new();
        s.entries = (0..7).map(|i| e(i, "a")).collect();
        s.layout = Layout { cols: 3, rows: 3, card_w: 100.0, card_h: 100.0, w: 400, h: 400 };
        s.selected = 1;
        s.step(0, 1); assert_eq!(s.selected, 4);
        s.step(0, 1); assert_eq!(s.selected, 4);   // red ispod (7) ne postoji
        s.step(1, 0); assert_eq!(s.selected, 5);
        s.prev(); s.prev(); s.prev(); s.prev(); s.prev(); s.prev(); assert_eq!(s.selected, 6);
        s.next(); assert_eq!(s.selected, 0);
    }
}
