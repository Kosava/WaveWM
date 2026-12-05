// crates/wm-core/src/runner/mod.rs

//! Runner (Alt+F2): jedno polje za programe, otvorene prozore, račun, komande, fajlove i
//! akcije sistema. Crta se Cairo/Pango-om u bojama teme (kao titlebar), sa ikonama.
//!
//!   kucanje        pretraga (bez kvačica, latinica nalazi ćirilicu, greške u kucanju)
//!   = 15*1,2       račun; Enter kopira rezultat
//!   > htop         komanda u terminalu (Shift+Enter bez terminala)
//! > ~/Dok, /etc    fajlovi i folderi; Tab dopunjava, Enter otvara
//! > →              akcije programa („Novi privatni prozor“); ← nazad
//! > ↑↓ PgUp PgDn   izbor (i miš: pomjeranje, klik, točkić)
//! > Esc            zatvori

pub mod apps;
pub mod calc;
pub mod model;

use std::collections::HashMap;

use cairo::{Context, Format, ImageSurface};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::*;
use x11rb::CURRENT_TIME;

use wm_theme::Theme;

use crate::ui::{self, icons::IconLoader, Overlay, TextStyle};
use apps::AppEntry;
use model::{History, Item, ItemKind, SystemAction, WindowInfo};

const W: u16 = 680;
const PAD: f64 = 14.0;
const SEARCH_H: f64 = 50.0;
const ROW_H: f64 = 54.0;
const ROWS: usize = 8;
const FOOTER_H: f64 = 26.0;
const ICON: f64 = 32.0;

/// Šta WM treba da uradi poslije tastera ili klika.
#[derive(Debug, Clone, PartialEq)]
pub enum RunnerAction {
    None,
    Close,
    Launch(String),
    Activate(u32),
    Copy(String),
    Quit,
    Reload,
    /// potraži vrijeme za grad (pozadinska nit), runner ostaje otvoren
    WeatherLookup(String),
}

/// Gdje ide runner na datom monitoru: centriran vodoravno, u gornjoj petini.
fn runner_position(area: (i16, i16, u16, u16), w: u16) -> (i16, i16) {
    let (ax, ay, aw, ah) = area;
    ((ax as i32 + (aw as i32 - w as i32) / 2) as i16, (ay as i32 + ah as i32 / 5) as i16)
}

/// Najmanji pomak prozora liste tako da je `selected` vidljiv.
fn scroll_top(top: usize, selected: usize, rows: usize) -> usize {
    if selected < top { selected } else if selected >= top + rows { selected + 1 - rows } else { top }
}

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

pub struct Runner {
    pub visible: bool,
    overlay: Option<Overlay>,
    pos: (i16, i16),
    apps: Vec<AppEntry>,
    windows: Vec<WindowInfo>,
    window_icons: HashMap<u32, ImageSurface>,
    history: History,
    query: String,
    items: Vec<Item>,
    selected: usize,
    top: usize,
    /// akcije programa (strelica desno): indeks programa
    actions_of: Option<usize>,
    icons: IconLoader,
    animate: bool,
    // vrijeme (Postavke → Vrijeme): keš i traženja za druge gradove
    weather_on: bool,
    weather: Option<crate::weather::Weather>,
    home_city: Option<String>,
    lookups: Option<std::sync::Arc<std::sync::Mutex<HashMap<String, crate::weather::Lookup>>>>,
}

impl Runner {
    pub fn new() -> Self {
        Self {
            visible: false, overlay: None, pos: (0, 0), apps: Vec::new(), windows: Vec::new(),
            window_icons: HashMap::new(), history: History::default(), query: String::new(),
            items: Vec::new(), selected: 0, top: 0, actions_of: None, icons: IconLoader::new(), animate: true,
            weather_on: false, weather: None, home_city: None, lookups: None,
        }
    }

    /// Vrijeme u runneru: uključeno, keš, grad iz postavki/WavePanela, traženja drugih gradova.
    pub fn set_weather(&mut self, on: bool, home_city: Option<String>,
                       lookups: Option<std::sync::Arc<std::sync::Mutex<HashMap<String, crate::weather::Lookup>>>>) {
        self.weather_on = on;
        self.weather = if on { crate::weather::read_cache() } else { None };
        self.home_city = home_city.or_else(|| self.weather.as_ref().map(|w| w.city.clone()));
        self.lookups = lookups;
    }

    /// Stiglo novo vrijeme (pozadinska nit): osvježi listu bez gubljenja upita i izbora.
    pub fn weather_updated<C: Connection>(&mut self, conn: &C, theme: &Theme) -> anyhow::Result<()> {
        if !self.visible || !self.weather_on {
            return Ok(());
        }
        self.weather = crate::weather::read_cache();
        if self.home_city.is_none() { self.home_city = self.weather.as_ref().map(|w| w.city.clone()); }
        let sel = self.selected;
        self.refresh();
        self.selected = sel.min(self.items.len().saturating_sub(1));
        self.render(conn, theme)
    }

    fn weather_items(&self) -> Vec<Item> {
        use crate::weather::{query_city, Lookup};
        if !self.weather_on || self.actions_of.is_some() {
            return Vec::new();
        }
        let Some(asked) = query_city(&self.query, self.home_city.as_deref()) else { return Vec::new() };
        let item = |w: &crate::weather::Weather| Item {
            kind: ItemKind::Weather(format!("{} — {}", w.headline(), w.details())),
            title: w.headline(), subtitle: w.details(), icon: w.icon.clone(), badge: tr!("Weather"), score: 0,
        };
        let note = |title: String, sub: &str, icon: &str| Item {
            kind: ItemKind::CalcError, title, subtitle: sub.into(), icon: icon.into(), badge: tr!("Weather"), score: 0,
        };
        match asked {
            None => match &self.weather {
                Some(w) => vec![item(w)],
                None => vec![note(tr!("No weather data yet"),
                    &tr!("Needs internet (curl) and a city: Settings → Weather, or the weather applet in WavePanel"),
                    "weather-severe-alert")],
            },
            Some(city) => {
                let key = model::fold(&city);
                let state = self.lookups.as_ref().and_then(|l| l.lock().ok().and_then(|m| m.get(&key).cloned()));
                match state {
                    Some(Lookup::Found(w)) => vec![item(&w)],
                    Some(Lookup::Pending) => vec![note(tr!("Looking up the weather for “%1”…", city), "Open-Meteo", "weather-few-clouds")],
                    Some(Lookup::NotFound) => vec![note(tr!("No weather for “%1”", city),
                        &tr!("City not found, or no internet"), "weather-severe-alert")],
                    None => vec![Item { kind: ItemKind::WeatherLookup(city.clone()), title: tr!("Weather for “%1”", city),
                        subtitle: tr!("Enter: look up the temperature and forecast"), icon: "weather-few-clouds".into(),
                        badge: tr!("Weather"), score: 0 }],
                }
            }
        }
    }

    /// Tema ikona promijenjena (reload postavki).
    pub fn reset_icons(&mut self) {
        self.icons.reset();
    }

    pub fn window(&self) -> Option<Window> {
        self.overlay.as_ref().map(|o| o.window)
    }

    /// Otvori runner. `windows` su otvoreni prozori (sa ikonama), da se i na njih može skočiti.
    #[allow(clippy::too_many_arguments)]
    pub fn show<C: Connection>(
        &mut self, conn: &C, screen: &Screen, screen_num: usize, theme: &Theme,
        area: (i16, i16, u16, u16), windows: Vec<(WindowInfo, Option<ImageSurface>)>, animate: bool,
    ) -> anyhow::Result<()> {
        // .desktop fajlovi se čitaju svaki put (nov program se vidi odmah; traje par ms)
        self.apps = apps::scan_desktop_files();
        self.history = History::load();
        self.window_icons = windows.iter().filter_map(|(w, i)| i.clone().map(|i| (w.id, i))).collect();
        self.windows = windows.into_iter().map(|(w, _)| w).collect();
        self.query.clear();
        self.actions_of = None;
        self.animate = animate;
        self.refresh();
        self.visible = true;

        let h = self.height();
        self.pos = runner_position(area, W);
        let ov = Overlay::create(conn, screen, screen_num, self.pos.0, self.pos.1, W, h,
            EventMask::BUTTON_PRESS | EventMask::POINTER_MOTION, "wavewm-runner")?;
        self.overlay = Some(ov);
        self.render(conn, theme)?;
        if let Some(ov) = &self.overlay {
            ov.show(conn, animate)?;
        }
        self.render(conn, theme)?;

        // tastatura: ako je drži neko drugi, runner ne smije ostati otvoren bez nje
        let granted = conn.grab_keyboard(false, screen.root, CURRENT_TIME, GrabMode::ASYNC, GrabMode::ASYNC)?
            .reply()?.status == GrabStatus::SUCCESS;
        if !granted {
            log::warn!("Runner: grab tastature odbijen");
            self.hide(conn)?;
        }
        log::info!("Runner: {} programa, {} prozora", self.apps.len(), self.windows.len());
        Ok(())
    }

    pub fn hide<C: Connection>(&mut self, conn: &C) -> anyhow::Result<()> {
        self.visible = false;
        self.query.clear();
        self.items.clear();
        if let Some(ov) = self.overlay.take() {
            ov.destroy(conn);
        }
        let _ = conn.ungrab_keyboard(CURRENT_TIME);
        let _ = conn.flush();
        Ok(())
    }

    fn refresh(&mut self) {
        self.items = match self.actions_of {
            Some(i) => model::actions_of(&self.apps, i),
            None => model::search(&self.query, &self.apps, &self.windows, &self.history, now_secs()),
        };
        let mut w = self.weather_items();
        if !w.is_empty() {
            w.append(&mut self.items);
            self.items = w;
        }
        self.selected = 0;
        self.top = 0;
    }

    fn move_selection(&mut self, delta: isize) {
        if self.items.is_empty() { return; }
        let n = self.items.len() as isize;
        let s = (self.selected as isize + delta).clamp(0, n - 1);
        self.selected = s as usize;
        self.top = scroll_top(self.top, self.selected, ROWS);
    }

    fn height(&self) -> u16 {
        let list = if self.items.is_empty() { 116.0 } else { self.items.len().min(ROWS) as f64 * ROW_H + 8.0 };
        (PAD + SEARCH_H + 8.0 + list + FOOTER_H + PAD / 2.0).round() as u16
    }

    /// Izvrši izabranu stavku. `alt` = Shift+Enter (komanda bez terminala).
    fn execute(&mut self, index: usize, alt: bool) -> RunnerAction {
        let Some(item) = self.items.get(index).cloned() else { return RunnerAction::None };
        if let Some(key) = item.history_key(&self.apps) {
            self.history.record(&key, now_secs());
            self.history.save();
        }
        match item.kind {
            ItemKind::App(i) => self.apps.get(i).map_or(RunnerAction::None, |a| RunnerAction::Launch(apps::launch_command(a))),
            ItemKind::Action(i, j) => self.apps.get(i).and_then(|a| a.actions.get(j).map(|act| {
                RunnerAction::Launch(if a.terminal { apps::in_terminal(&act.exec) } else { act.exec.clone() })
            })).unwrap_or(RunnerAction::None),
            ItemKind::Window(w) => RunnerAction::Activate(w),
            ItemKind::Calc(r) | ItemKind::Weather(r) => RunnerAction::Copy(r),
            ItemKind::WeatherLookup(c) => RunnerAction::WeatherLookup(c),
            ItemKind::CalcError => RunnerAction::None,
            ItemKind::Command(c, term) => {
                let term = term && !alt;
                RunnerAction::Launch(if term { apps::in_terminal(&format!("sh -c {}", shell_quote(&format!("{c}; printf '\\n[Enter closes]'; read -r _")))) } else { c })
            }
            ItemKind::File(p, _) => RunnerAction::Launch(format!("xdg-open {}", shell_quote(&p.display().to_string()))),
            ItemKind::System(a) => match a {
                SystemAction::Logout => RunnerAction::Quit,
                SystemAction::Reload => RunnerAction::Reload,
                SystemAction::Settings => RunnerAction::Launch("wavewm-settings".into()),
                SystemAction::Screenshot => RunnerAction::Launch(capture_command()),
                SystemAction::Lock => RunnerAction::Launch(lock_command()),
                SystemAction::Suspend => RunnerAction::Launch("systemctl suspend".into()),
                SystemAction::Reboot => RunnerAction::Launch("systemctl reboot".into()),
                SystemAction::Poweroff => RunnerAction::Launch("systemctl poweroff".into()),
            },
        }
    }

    /// Taster dok je runner otvoren. `keysym` je osnovni (navigacija), `ch` znak sa Shiftom/rasporedom.
    pub fn handle_key<C: Connection>(
        &mut self, conn: &C, theme: &Theme, keysym: u32, ch: Option<char>, state: u16,
    ) -> anyhow::Result<RunnerAction> {
        let ctrl = state & 4 != 0;
        let shift = state & 1 != 0;
        let action = match keysym {
            0xff1b => {                                         // Esc
                if self.actions_of.is_some() { self.actions_of = None; self.refresh(); RunnerAction::None }
                else { RunnerAction::Close }
            }
            0xff0d | 0xff8d => self.execute(self.selected, shift),   // Enter
            0xff54 => { self.move_selection(1); RunnerAction::None }
            0xff52 => { self.move_selection(-1); RunnerAction::None }
            0xff56 => { self.move_selection(ROWS as isize); RunnerAction::None }
            0xff55 => { self.move_selection(-(ROWS as isize)); RunnerAction::None }
            0xff09 | 0xfe20 => {                                // Tab / Shift+Tab
                let completion = self.items.get(self.selected).and_then(|i| model::complete_path(&self.query, i));
                match completion {
                    Some(q) if !shift => { self.query = q; self.refresh(); }
                    _ => self.move_selection(if shift || keysym == 0xfe20 { -1 } else { 1 }),
                }
                RunnerAction::None
            }
            0xff53 => {                                         // →
                match self.items.get(self.selected).map(|i| i.kind.clone()) {
                    Some(ItemKind::App(i)) if self.actions_of.is_none() && !self.apps[i].actions.is_empty() => {
                        self.actions_of = Some(i);
                        self.refresh();
                    }
                    Some(ItemKind::File(_, true)) => {
                        if let Some(q) = model::complete_path(&self.query, &self.items[self.selected]) { self.query = q; self.refresh(); }
                    }
                    _ => {}
                }
                RunnerAction::None
            }
            0xff51 => {                                         // ←
                if self.actions_of.is_some() { self.actions_of = None; self.refresh(); }
                RunnerAction::None
            }
            0xff08 => {                                         // Backspace
                if self.actions_of.is_some() {
                    self.actions_of = None;
                } else if ctrl {
                    // obriši zadnju riječ (i razmak/kosu crtu ispred nje)
                    let trimmed = self.query.trim_end_matches([' ', '/']).len();
                    self.query.truncate(trimmed);
                    let cut = self.query.rfind([' ', '/']).map_or(0, |i| i + 1);
                    self.query.truncate(cut);
                } else {
                    self.query.pop();
                }
                self.refresh();
                RunnerAction::None
            }
            _ if ctrl && matches!(ch, Some('u') | Some('U')) => { self.query.clear(); self.actions_of = None; self.refresh(); RunnerAction::None }
            _ => {
                match ch {
                    Some(c) if !c.is_control() && !ctrl => {
                        if self.actions_of.take().is_some() { self.query.clear(); }
                        self.query.push(c);
                        self.refresh();
                    }
                    _ => return Ok(RunnerAction::None),
                }
                RunnerAction::None
            }
        };
        match &action {
            // traženje vremena: runner ostaje otvoren i pokazuje „Tražim…“
            RunnerAction::None | RunnerAction::WeatherLookup(_) => self.render(conn, theme)?,
            _ => self.hide(conn)?,
        }
        Ok(action)
    }

    fn row_at(&self, y: i16) -> Option<usize> {
        let list_y = PAD + SEARCH_H + 8.0 + 4.0;
        let y = y as f64 - list_y;
        if y < 0.0 || self.items.is_empty() { return None; }
        let row = (y / ROW_H) as usize;
        (row < ROWS.min(self.items.len())).then(|| self.top + row).filter(|&i| i < self.items.len())
    }

    /// Miš preko runnera: red ispod pokazivača postaje izabran.
    pub fn handle_motion<C: Connection>(&mut self, conn: &C, theme: &Theme, y: i16) -> anyhow::Result<()> {
        if let Some(i) = self.row_at(y) {
            if i != self.selected {
                self.selected = i;
                self.render(conn, theme)?;
            }
        }
        Ok(())
    }

    /// Klik: lijevi izvršava, točkić pomjera listu, klik van runnera ga zatvara.
    pub fn handle_click<C: Connection>(&mut self, conn: &C, theme: &Theme, button: u8, inside: bool, y: i16) -> anyhow::Result<RunnerAction> {
        if !inside {
            self.hide(conn)?;
            return Ok(RunnerAction::Close);
        }
        match button {
            4 => { self.move_selection(-1); self.render(conn, theme)?; Ok(RunnerAction::None) }
            5 => { self.move_selection(1); self.render(conn, theme)?; Ok(RunnerAction::None) }
            1 => match self.row_at(y) {
                Some(i) => {
                    let a = self.execute(i, false);
                    if matches!(a, RunnerAction::None | RunnerAction::WeatherLookup(_)) { self.render(conn, theme)?; } else { self.hide(conn)?; }
                    Ok(a)
                }
                None => Ok(RunnerAction::None),
            },
            _ => Ok(RunnerAction::None),
        }
    }

    fn icon_for(&mut self, item: &Item, size: u32) -> Option<ImageSurface> {
        if let ItemKind::Window(w) = item.kind {
            if let Some(i) = self.window_icons.get(&w) { return Some(i.clone()); }
        }
        let name = item.icon.clone();
        let item_is_weather = item.badge == tr!("Weather");
        let fallback: &[&str] = match item.kind {
            ItemKind::File(_, true) => &["folder", "inode-directory"],
            ItemKind::File(_, false) => &["text-x-generic", "unknown"],
            ItemKind::Command(..) => &["utilities-terminal", "terminal"],
            ItemKind::Calc(_) => &["accessories-calculator", "calc"],
            ItemKind::CalcError if item_is_weather => &["weather-overcast", "weather-few-clouds"],
            ItemKind::CalcError => &["accessories-calculator", "calc"],
            ItemKind::Weather(_) | ItemKind::WeatherLookup(_) => &["weather-overcast", "weather-few-clouds", "weather-clear"],
            ItemKind::System(_) => &["preferences-system", "applications-system"],
            _ => &["application-x-executable"],
        };
        let mut names: Vec<&str> = vec![name.as_str()];
        names.extend_from_slice(fallback);
        self.icons.load_any(&names, size)
    }

    pub fn render<C: Connection>(&mut self, conn: &C, theme: &Theme) -> anyhow::Result<()> {
        let h = self.height();
        let Some(ov) = self.overlay.as_mut() else { return Ok(()) };
        if ov.h != h {
            ov.move_resize(conn, self.pos.0, self.pos.1, W, h)?;
        }
        let translucent = ov.translucent;
        let mut surface = ImageSurface::create(Format::ARgb32, W as i32, h as i32)?;
        {
            let cr = Context::new(&surface)?;
            self.paint(&cr, theme, W as f64, h as f64, translucent);
        }
        if let Some(ov) = self.overlay.as_ref() {
            ov.present(conn, &mut surface)?;
        }
        Ok(())
    }

    fn paint(&mut self, cr: &Context, t: &Theme, w: f64, h: f64, translucent: bool) {
        let radius = (t.corner_radius as f64 + 4.0).clamp(6.0, 16.0);
        ui::panel_background(cr, w, h, radius, t.bg, t.border, translucent);
        let font = t.font.split(',').next().unwrap_or("Sans").trim().to_string();
        let fs = t.font_size.clamp(8.0, 16.0);

        // ── polje za pretragu ──
        let (sx, sy, sw) = (PAD, PAD, w - 2.0 * PAD);
        ui::rounded_rect(cr, sx, sy, sw, SEARCH_H, radius - 2.0);
        ui::set_color(cr, t.bg_alt, 1.0);
        let _ = cr.fill_preserve();
        ui::set_color(cr, t.accent, 0.9);
        cr.set_line_width(1.5);
        let _ = cr.stroke();
        // lupa
        let (cx, cy) = (sx + 24.0, sy + SEARCH_H / 2.0 - 1.0);
        ui::set_color(cr, t.fg_dim, 1.0);
        cr.set_line_width(2.0);
        cr.arc(cx - 2.0, cy - 2.0, 7.0, 0.0, std::f64::consts::TAU);
        let _ = cr.stroke();
        cr.move_to(cx + 3.0, cy + 3.0);
        cr.line_to(cx + 9.0, cy + 9.0);
        let _ = cr.stroke();

        let mut tx = sx + 46.0;
        let big = TextStyle { font: &font, size: fs + 4.0, bold: false, color: t.fg_bright, alpha: 1.0, center: false };
        if let Some(i) = self.actions_of {
            // putokaz u akcijama: „Firefox ›“
            let crumb = format!("{} ›", self.apps[i].name);
            let st = TextStyle { color: t.accent, bold: true, ..big.clone() };
            let (cw, _) = ui::text(cr, &crumb, tx, sy + 12.0, 260.0, &st);
            tx += cw + 10.0;
        }
        let th = ui::line_height(&font, fs + 4.0);
        let ty = sy + (SEARCH_H - th) / 2.0;
        if self.query.is_empty() && self.actions_of.is_none() {
            let ph = TextStyle { color: t.fg_dim, ..big.clone() };
            ui::text(cr, &tr!("Search applications, windows, files…"), tx + 8.0, ty, sw - (tx - sx) - 12.0, &ph);
            ui::set_color(cr, t.accent, 1.0);
            cr.rectangle(tx, ty + 2.0, 2.0, th - 4.0);
            let _ = cr.fill();
        } else if self.actions_of.is_none() {
            let (qw, _) = ui::text(cr, &self.query, tx, ty, sw - (tx - sx) - 16.0, &big);
            ui::set_color(cr, t.accent, 1.0);
            cr.rectangle(tx + qw + 2.0, ty + 2.0, 2.0, th - 4.0);
            let _ = cr.fill();
        }

        // ── lista ──
        let list_y = PAD + SEARCH_H + 8.0 + 4.0;
        let title_st = TextStyle { font: &font, size: fs + 1.0, bold: true, color: t.fg_bright, alpha: 1.0, center: false };
        let sub_st = TextStyle { font: &font, size: fs - 1.0, bold: false, color: t.fg_dim, alpha: 1.0, center: false };
        let badge_st = TextStyle { font: &font, size: fs - 2.0, bold: false, color: t.fg_dim, alpha: 1.0, center: false };
        if self.items.is_empty() {
            let hint = if self.query.trim().is_empty() {
                tr!("Type the name of an application, window or action (e.g. “log out”).")
            } else {
                tr!("Nothing found.")
            };
            ui::text(cr, &hint, PAD + 8.0, list_y + 8.0, w - 2.0 * PAD - 16.0, &TextStyle { color: t.fg, ..sub_st.clone() });
            let tips = [tr!("=  calculator:  = 15*1.2   (3+4)^2   20% of 150"),
                        tr!(">  command in a terminal:  > htop"),
                        tr!("~/  or  /  files and folders (Tab completes)")];
            for (k, tip) in tips.iter().enumerate() {
                ui::text(cr, tip, PAD + 8.0, list_y + 36.0 + k as f64 * 22.0, w - 2.0 * PAD - 16.0, &sub_st);
            }
        }
        let end = (self.top + ROWS).min(self.items.len());
        for (row, idx) in (self.top..end).enumerate() {
            let item = self.items[idx].clone();
            let y = list_y + row as f64 * ROW_H;
            let selected = idx == self.selected;
            if selected {
                ui::rounded_rect(cr, PAD, y + 2.0, w - 2.0 * PAD, ROW_H - 4.0, radius - 4.0);
                ui::set_color(cr, ui::mix(t.bg_alt, t.accent, 0.28), 1.0);
                let _ = cr.fill();
                ui::rounded_rect(cr, PAD + 2.0, y + 12.0, 3.0, ROW_H - 24.0, 1.5);
                ui::set_color(cr, t.accent, 1.0);
                let _ = cr.fill();
            }
            // ikona (ili slovo u kvadratiću)
            let (ix, iy) = (PAD + 14.0, y + (ROW_H - ICON) / 2.0);
            match self.icon_for(&item, ICON as u32) {
                Some(img) => ui::draw_image(cr, &img, ix, iy, ICON, ICON, 0.0),
                None => {
                    ui::rounded_rect(cr, ix, iy, ICON, ICON, 8.0);
                    ui::set_color(cr, ui::mix(t.accent, t.bg, 0.35), 1.0);
                    let _ = cr.fill();
                    let letter: String = if item.badge == tr!("Weather") {
                        crate::weather::symbol_for_icon(&item.icon).to_string()       // tema nema vremenske ikone
                    } else {
                        item.title.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().collect()).unwrap_or_else(|| "?".into())
                    };
                    let st = TextStyle { color: ui::text_on(ui::mix(t.accent, t.bg, 0.35)), center: true, ..title_st.clone() };
                    ui::text(cr, &letter, ix, iy + 6.0, ICON, &st);
                }
            }
            let text_x = ix + ICON + 14.0;
            let badge_w = 92.0;
            let max_w = w - text_x - PAD - badge_w - 8.0;
            ui::text(cr, &item.title, text_x, y + 8.0, max_w, &TextStyle { color: if selected { t.fg_bright } else { t.fg }, ..title_st.clone() });
            ui::text(cr, &item.subtitle, text_x, y + 30.0, max_w, &sub_st);
            // oznaka vrste desno
            let bx = w - PAD - badge_w;
            ui::rounded_rect(cr, bx, y + ROW_H / 2.0 - 11.0, badge_w - 10.0, 22.0, 11.0);
            ui::set_color(cr, if selected { t.accent } else { t.bg_alt }, if selected { 0.35 } else { 1.0 });
            let _ = cr.fill();
            ui::text(cr, &item.badge, bx, y + ROW_H / 2.0 - 8.0, badge_w - 10.0,
                &TextStyle { center: true, color: if selected { t.fg_bright } else { t.fg_dim }, ..badge_st.clone() });
        }
        // klizač kad ima više od 8
        if self.items.len() > ROWS {
            let track_h = ROWS as f64 * ROW_H - 8.0;
            let bar_h = (track_h * ROWS as f64 / self.items.len() as f64).max(24.0);
            let bar_y = list_y + 4.0 + (track_h - bar_h) * self.top as f64 / (self.items.len() - ROWS) as f64;
            ui::rounded_rect(cr, w - PAD / 2.0 - 3.0, bar_y, 3.0, bar_h, 1.5);
            ui::set_color(cr, t.fg_dim, 0.5);
            let _ = cr.fill();
        }

        // ── podnožje ──
        let fy = h - FOOTER_H - PAD / 2.0 + 4.0;
        ui::set_color(cr, t.border, 1.0);
        cr.rectangle(PAD, fy - 4.0, w - 2.0 * PAD, 1.0);
        let _ = cr.fill();
        let help = match self.items.get(self.selected).map(|i| &i.kind) {
            Some(ItemKind::App(i)) if self.actions_of.is_none() && !self.apps[*i].actions.is_empty() => tr!("Enter launch · → application actions · ↑↓ select · Esc close"),
            Some(ItemKind::Calc(_)) => tr!("Enter copies the result · Esc close"),
            Some(ItemKind::Weather(_)) => tr!("Enter copies · “weather City” for another city · Esc close"),
            Some(ItemKind::WeatherLookup(_)) => tr!("Enter look up the weather · Esc close"),
            Some(ItemKind::Command(..)) => tr!("Enter in a terminal · Shift+Enter without a terminal · Esc close"),
            Some(ItemKind::File(..)) => tr!("Enter open · Tab complete · ↑↓ select · Esc close"),
            Some(ItemKind::Window(_)) => tr!("Enter switch to the window · ↑↓ select · Esc close"),
            _ if self.actions_of.is_some() => tr!("Enter launch · ← back · Esc back"),
            _ => tr!("Enter launch · ↑↓ select · = calculator · > command · ~/ files · Esc close"),
        };
        ui::text(cr, &help, PAD + 4.0, fy + 2.0, w - 2.0 * PAD - 70.0, &badge_st);
        if !self.items.is_empty() {
            ui::text(cr, &format!("{}/{}", self.selected + 1, self.items.len()), w - PAD - 64.0, fy + 2.0, 60.0,
                &TextStyle { center: true, ..badge_st.clone() });
        }
    }
}

/// Zaključavanje: naš `wavewm-lock` (isti folder kao WM ili PATH), inače loginctl/xdg-screensaver.
pub fn lock_command() -> String {
    let own = std::env::current_exe().ok()
        .map(|p| p.with_file_name("wavewm-lock"))
        .filter(|p| p.is_file())
        .map(|p| shell_quote(&p.display().to_string()))
        .unwrap_or_else(|| "wavewm-lock".into());
    format!("{own} || loginctl lock-session || xdg-screensaver lock")
}

/// Dijalog za snimanje ekrana (isti folder kao WM, inače iz PATH-a).
fn capture_command() -> String {
    std::env::current_exe().ok()
        .map(|p| p.with_file_name("wavewm-capture"))
        .filter(|p| p.is_file())
        .map(|p| shell_quote(&p.display().to_string()))
        .unwrap_or_else(|| "wavewm-capture".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn position_and_scrolling() {
        assert_eq!(runner_position((0, 0, 1920, 1080), 680), (620, 216));
        let mut top = 0;
        for sel in 0..24 {
            top = scroll_top(top, sel, ROWS);
            assert!(sel >= top && sel < top + ROWS);
        }
        assert_eq!(top, 16);
    }

    #[test]
    fn execute_maps_items_to_actions() {
        let mut r = Runner::new();
        r.apps = vec![AppEntry { id: "x.desktop".into(), name: "X".into(), exec: "xprog --a".into(),
            actions: vec![apps::AppAction { name: "Nov".into(), exec: "xprog --new".into() }], ..Default::default() }];
        std::env::set_var("XDG_STATE_HOME", std::env::temp_dir().join(format!("runner-state-{}", std::process::id())));
        r.items = vec![
            Item { kind: ItemKind::App(0), title: "X".into(), subtitle: String::new(), icon: String::new(), badge: String::new(), score: 0 },
            Item { kind: ItemKind::Action(0, 0), title: "Nov".into(), subtitle: String::new(), icon: String::new(), badge: String::new(), score: 0 },
            Item { kind: ItemKind::Calc("18".into()), title: "= 18".into(), subtitle: String::new(), icon: String::new(), badge: String::new(), score: 0 },
            Item { kind: ItemKind::Window(5), title: "w".into(), subtitle: String::new(), icon: String::new(), badge: String::new(), score: 0 },
            Item { kind: ItemKind::Command("ls".into(), true), title: "ls".into(), subtitle: String::new(), icon: String::new(), badge: String::new(), score: 0 },
            Item { kind: ItemKind::System(SystemAction::Logout), title: "Odjava".into(), subtitle: String::new(), icon: String::new(), badge: String::new(), score: 0 },
            Item { kind: ItemKind::File("/tmp/a b".into(), false), title: "a b".into(), subtitle: String::new(), icon: String::new(), badge: String::new(), score: 0 },
        ];
        assert_eq!(r.execute(0, false), RunnerAction::Launch("xprog --a".into()));
        assert_eq!(r.execute(1, false), RunnerAction::Launch("xprog --new".into()));
        assert_eq!(r.execute(2, false), RunnerAction::Copy("18".into()));
        assert_eq!(r.execute(3, false), RunnerAction::Activate(5));
        assert_eq!(r.execute(4, true), RunnerAction::Launch("ls".into()));               // Shift+Enter: bez terminala
        assert!(matches!(r.execute(4, false), RunnerAction::Launch(c) if c.contains("ls;")));
        assert_eq!(r.execute(5, false), RunnerAction::Quit);
        assert_eq!(r.execute(6, false), RunnerAction::Launch("xdg-open '/tmp/a b'".into()));
        assert!(r.history.boost("app:x.desktop", now_secs()) > 0);                       // pokretanje je zapamćeno
        assert!(r.history.boost("sys:Log out", now_secs()) > 0);              // engleski ključ na svakom jeziku
    }
}
