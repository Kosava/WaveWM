// crates/wm-notify/src/main.rs

//! wavewm-notify — daemon za obavještenja (org.freedesktop.Notifications) u stilu teme.
//!
//! Kartice se pojavljuju u uglu radne površine (podrazumevano gore desno, ispod panela),
//! najnovija najbliže uglu. Prelazak mišem pauzira nestajanje, klik pokreće podrazumevanu
//! akciju, × zatvara. Postavke: `[notifications]` u appearance.toml (prati se izmjena fajla).
//!
//! `wavewm-notify --send NASLOV [TEKST] [--urgency low|normal|critical] [--timeout MS]
//!  [--icon IME] [--action KLJUČ=Natpis] [--replace ID] [--app IME] [--progress N]` šalje
//! obavještenje (kao notify-send) i ispisuje njegov broj.

#[macro_use]
extern crate wm_i18n;

mod inhibit;
mod markup;
mod model;
mod render;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant, SystemTime};

use anyhow::Context as _;
use cairo::{Context, Format, ImageSurface};
use x11rb::connection::Connection;
use x11rb::protocol::randr::ConnectionExt as _;
use x11rb::protocol::xproto::*;
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;
use zbus::zvariant::{OwnedValue, Value};

use model::{Area, Corner, Note};
use render::{Card, Hit, Hover, Style};

const PATH: &str = "/org/freedesktop/Notifications";
const IFACE: &str = "org.freedesktop.Notifications";

enum Msg {
    Notify(Box<Note>),
    Close(u32),
    X(Event),
    XGone,
}

// ── D-Bus ────────────────────────────────────────────────────────────────────

struct Server {
    tx: mpsc::Sender<Msg>,
    next: AtomicU32,
}

#[zbus::interface(name = "org.freedesktop.Notifications")]
impl Server {
    fn get_capabilities(&self) -> Vec<String> {
        ["actions", "body", "body-markup", "icon-static", "persistence"].iter().map(|s| s.to_string()).collect()
    }

    #[allow(clippy::too_many_arguments)]
    fn notify(&self, app_name: String, replaces_id: u32, app_icon: String, summary: String, body: String,
              actions: Vec<String>, hints: HashMap<String, OwnedValue>, expire_timeout: i32) -> u32 {
        let id = if replaces_id != 0 {
            replaces_id
        } else {
            let mut id = self.next.fetch_add(1, Ordering::Relaxed);
            if id == 0 { id = self.next.fetch_add(1, Ordering::Relaxed); }    // 0 nije ispravan broj
            id
        };
        let mut n = Note {
            id, app: app_name, app_icon, summary, body, actions: model::pair_actions(&actions),
            urgency: 1, expire: expire_timeout, ..Default::default()
        };
        model::apply_hints(&mut n, &hints);
        let _ = self.tx.send(Msg::Notify(Box::new(n)));
        id
    }

    fn close_notification(&self, id: u32) {
        let _ = self.tx.send(Msg::Close(id));
    }

    #[zbus(out_args("name", "vendor", "version", "spec_version"))]
    fn get_server_information(&self) -> (String, String, String, String) {
        ("WaveWM".into(), "WaveWM".into(), env!("CARGO_PKG_VERSION").into(), "1.2".into())
    }
}

// ── postavke ─────────────────────────────────────────────────────────────────

struct Settings {
    theme: wm_theme::Theme,
    font: String,
    cfg: wm_config::NotificationsConfig,
}

fn config_dir() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join("wavewm")
}

fn config_stamp() -> Vec<Option<SystemTime>> {
    ["config.toml", "appearance.toml", "themes.toml"].iter()
        .map(|f| std::fs::metadata(config_dir().join(f)).and_then(|m| m.modified()).ok())
        .collect()
}

fn load_settings() -> Settings {
    let config = wm_config::ConfigLoader::load().map(|l| l.config).ok();
    let themes = wm_theme::ThemeLoader::load();
    let name = config.as_ref().map(|c| c.appearance.theme.clone().unwrap_or_else(|| c.theme.name.clone())).unwrap_or_default();
    let theme = themes.get(&name).clone();
    let appearance = config.as_ref().map(|c| c.appearance.clone()).unwrap_or_default();
    let font = if appearance.font.family.trim().is_empty() { theme.font.clone() } else { appearance.font.family.trim().to_string() };
    let font = font.split(',').next().unwrap_or("Sans").trim().to_string();
    Settings { theme, font, cfg: appearance.notifications }
}

// ── prikaz ───────────────────────────────────────────────────────────────────

struct Shown {
    note: Note,
    overlay: wm_ui::Overlay,
    card: Card,
    big: Option<ImageSurface>,
    small: Option<ImageSurface>,
    time: String,
    deadline: Option<Instant>,
    /// kad je miš preko kartice: koliko je ostalo
    paused: Option<Duration>,
    hover: Hover,
    pos: (i32, i32),
}

struct Daemon {
    conn: Arc<RustConnection>,
    screen: Screen,
    screen_num: usize,
    bus: zbus::blocking::Connection,
    icons: wm_ui::icons::IconLoader,
    settings: Settings,
    shown: Vec<Shown>,          // najnovije prvo
    queue: Vec<Note>,
}

fn now_hm() -> String {
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        format!("{:02}:{:02}", tm.tm_hour, tm.tm_min)
    }
}

impl Daemon {
    fn emit_closed(&self, id: u32, reason: u32) {
        let _ = self.bus.emit_signal(None::<&str>, PATH, IFACE, "NotificationClosed", &(id, reason));
    }

    fn emit_action(&self, id: u32, key: &str) {
        let _ = self.bus.emit_signal(None::<&str>, PATH, IFACE, "ActionInvoked", &(id, key));
    }

    /// Radna površina monitora na kome se prikazuje (primarni; bez panela).
    fn area(&self) -> Area {
        let root = self.screen.root;
        let full = Area { x: 0, y: 0, w: self.screen.width_in_pixels as i32, h: self.screen.height_in_pixels as i32 };
        let mon = self.conn.randr_get_monitors(root, true).ok().and_then(|c| c.reply().ok()).and_then(|r| {
            let ms: Vec<_> = r.monitors.iter().filter(|m| m.width > 0 && m.height > 0).collect();
            ms.iter().find(|m| m.primary).or(ms.first()).map(|m| Area { x: m.x as i32, y: m.y as i32, w: m.width as i32, h: m.height as i32 })
        }).unwrap_or(full);
        let wa = self.conn.intern_atom(true, b"_NET_WORKAREA").ok().and_then(|c| c.reply().ok())
            .and_then(|a| self.conn.get_property(false, root, a.atom, AtomEnum::CARDINAL, 0, 4).ok()?.reply().ok())
            .and_then(|p| {
                let v: Vec<u32> = p.value32()?.collect();
                (v.len() == 4 && v[2] > 0 && v[3] > 0).then(|| Area { x: v[0] as i32, y: v[1] as i32, w: v[2] as i32, h: v[3] as i32 })
            });
        wa.and_then(|wa| mon.intersect(&wa)).unwrap_or(mon)
    }

    fn icons_for(&mut self, n: &Note) -> (Option<ImageSurface>, Option<ImageSurface>) {
        let name = |s: &str| s.strip_prefix("file://").unwrap_or(s).to_string();
        let big = n.image.as_ref().and_then(model::image_surface)
            .or_else(|| n.image_path.as_deref().and_then(|p| self.icons.load(&name(p), 48)))
            .or_else(|| (!n.app_icon.is_empty()).then(|| self.icons.load(&name(&n.app_icon), 48)).flatten());
        let entry_icon = n.desktop_entry.as_deref().map(|e| e.trim_end_matches(".desktop").to_lowercase());
        let mut small_names: Vec<String> = Vec::new();
        if !n.app_icon.is_empty() && n.image.is_some() { small_names.push(name(&n.app_icon)); }
        if let Some(e) = entry_icon { small_names.push(e); }
        if !n.app.is_empty() { small_names.push(n.app.to_lowercase().replace(' ', "-")); }
        let refs: Vec<&str> = small_names.iter().map(|s| s.as_str()).collect();
        let small = self.icons.load_any(&refs, 16);
        // nema velike slike: ikona programa ide u veliko, a zaglavlje ostaje bez nje
        match (big, small) {
            (None, Some(s)) if n.app_icon.is_empty() => (None, Some(s)),
            (b, s) => (b, s),
        }
    }

    fn paint(&self, s: &Shown) {
        let Ok(mut surf) = ImageSurface::create(Format::ARgb32, s.card.w, s.card.h) else { return };
        {
            let Ok(cr) = Context::new(&surf) else { return };
            let st = Style { theme: &self.settings.theme, font: &self.settings.font };
            render::draw(&cr, &st, &s.note, &s.card, &render::Icons { big: s.big.as_ref(), small: s.small.as_ref() },
                         s.hover, &s.time, s.overlay.translucent);
        }
        let _ = s.overlay.present(&*self.conn, &mut surf);
    }

    fn timeout_for(&self, n: &Note) -> Option<Instant> {
        n.timeout(self.settings.cfg.timeout).map(|d| Instant::now() + d)
    }

    fn notify(&mut self, n: Note) -> anyhow::Result<()> {
        // zamjena postojećeg (replaces_id)
        if let Some(i) = self.shown.iter().position(|s| s.note.id == n.id) {
            let (big, small) = self.icons_for(&n);
            let st = Style { theme: &self.settings.theme, font: &self.settings.font };
            let card = render::measure(&st, &n, big.is_some());
            let deadline = self.timeout_for(&n);
            let s = &mut self.shown[i];
            s.card = card;
            s.big = big;
            s.small = small;
            s.note = n;
            if s.paused.is_none() { s.deadline = deadline; }
            s.overlay.move_resize(&*self.conn, s.pos.0 as i16, s.pos.1 as i16, s.card.w as u16, s.card.h as u16)?;
            self.paint(&self.shown[i]);
            self.layout()?;
            return Ok(());
        }
        if let Some(q) = self.queue.iter_mut().find(|q| q.id == n.id) {
            *q = n;
            return Ok(());
        }
        if self.settings.cfg.dnd && n.urgency < 2 {
            log::debug!("do not disturb: {} skipped", n.id);
            self.emit_closed(n.id, 1);
            return Ok(());
        }
        let max = self.settings.cfg.max_visible.clamp(1, 20) as usize;
        if self.shown.len() >= max {
            if n.urgency >= 2 {
                // kritično ne čeka: najstarije nekritično ide nazad u red
                if let Some(i) = self.shown.iter().rposition(|s| s.note.urgency < 2) {
                    let s = self.shown.remove(i);
                    s.overlay.destroy(&*self.conn);
                    self.queue.insert(0, s.note);
                }
            }
            if self.shown.len() >= max {
                self.queue.push(n);
                return Ok(());
            }
        }
        self.show(n)
    }

    fn show(&mut self, n: Note) -> anyhow::Result<()> {
        let (big, small) = self.icons_for(&n);
        let st = Style { theme: &self.settings.theme, font: &self.settings.font };
        let card = render::measure(&st, &n, big.is_some());
        let events = EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE | EventMask::ENTER_WINDOW
            | EventMask::LEAVE_WINDOW | EventMask::POINTER_MOTION;
        let overlay = wm_ui::Overlay::create(&*self.conn, &self.screen, self.screen_num, -4000, -4000,
                                             card.w as u16, card.h as u16, events, "wavewm-notify")?;
        // tip prozora: obavještenje (picom i paneli ga prepoznaju)
        if let (Ok(t), Ok(v)) = (self.atom(b"_NET_WM_WINDOW_TYPE"), self.atom(b"_NET_WM_WINDOW_TYPE_NOTIFICATION")) {
            use x11rb::wrapper::ConnectionExt as _;
            let _ = self.conn.change_property32(PropMode::REPLACE, overlay.window, t, AtomEnum::ATOM, &[v]);
        }
        let s = Shown {
            deadline: self.timeout_for(&n),
            note: n, overlay, card, big, small, time: now_hm(), paused: None, hover: Hover::default(), pos: (-4000, -4000),
        };
        self.shown.insert(0, s);
        self.layout()?;
        let s = &self.shown[0];
        self.paint(s);
        s.overlay.show(&*self.conn, true)?;
        self.paint(&self.shown[0]);
        Ok(())
    }

    fn atom(&self, name: &[u8]) -> anyhow::Result<Atom> {
        Ok(self.conn.intern_atom(false, name)?.reply()?.atom)
    }

    /// Rasporedi kartice od ugla; one koje ne staju vraćaju se u red.
    fn layout(&mut self) -> anyhow::Result<()> {
        let area = self.area();
        let corner = Corner::parse(&self.settings.cfg.position);
        let heights: Vec<i32> = self.shown.iter().map(|s| s.card.h).collect();
        let pos = model::stack(area, corner, render::WIDTH, &heights);
        let mut overflow = Vec::new();
        for (i, p) in pos.iter().enumerate() {
            match p {
                Some((x, y)) => {
                    let s = &mut self.shown[i];
                    if s.pos != (*x, *y) {
                        s.pos = (*x, *y);
                        s.overlay.move_resize(&*self.conn, *x as i16, *y as i16, s.card.w as u16, s.card.h as u16)?;
                    }
                    self.conn.configure_window(s.overlay.window, &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE))?;
                }
                None => overflow.push(i),
            }
        }
        for i in overflow.into_iter().rev() {
            let s = self.shown.remove(i);
            s.overlay.destroy(&*self.conn);
            self.queue.insert(0, s.note);
        }
        self.conn.flush()?;
        Ok(())
    }

    fn close(&mut self, id: u32, reason: u32) -> anyhow::Result<()> {
        if let Some(i) = self.shown.iter().position(|s| s.note.id == id) {
            let s = self.shown.remove(i);
            s.overlay.destroy(&*self.conn);
            self.emit_closed(id, reason);
            self.fill_from_queue()?;
            self.layout()?;
        } else if let Some(i) = self.queue.iter().position(|q| q.id == id) {
            self.queue.remove(i);
            self.emit_closed(id, reason);
        }
        Ok(())
    }

    fn fill_from_queue(&mut self) -> anyhow::Result<()> {
        let max = self.settings.cfg.max_visible.clamp(1, 20) as usize;
        while self.shown.len() < max && !self.queue.is_empty() {
            let n = self.queue.remove(0);
            self.show(n)?;
        }
        Ok(())
    }

    fn by_window(&self, w: Window) -> Option<usize> {
        self.shown.iter().position(|s| s.overlay.window == w)
    }

    fn set_hover(&mut self, i: usize, hover: Hover) {
        if self.shown[i].hover != hover {
            self.shown[i].hover = hover;
            self.paint(&self.shown[i]);
        }
    }

    fn hover_at(&self, i: usize, x: f64, y: f64) -> Hover {
        let c = &self.shown[i].card;
        match c.hit(x, y) {
            Hit::Close => Hover { inside: true, close: true, button: None },
            Hit::Button(b) => Hover { inside: true, close: false, button: Some(b) },
            Hit::Body => Hover { inside: true, close: false, button: None },
        }
    }

    fn handle_x(&mut self, ev: Event) -> anyhow::Result<()> {
        match ev {
            Event::Expose(e) if e.count == 0 => {
                if let Some(i) = self.by_window(e.window) { self.paint(&self.shown[i]); }
            }
            Event::EnterNotify(e) => {
                if let Some(i) = self.by_window(e.event) {
                    let s = &mut self.shown[i];
                    if s.paused.is_none() {
                        s.paused = s.deadline.map(|d| d.saturating_duration_since(Instant::now()));
                        s.deadline = None;
                    }
                    let h = self.hover_at(i, e.event_x as f64, e.event_y as f64);
                    self.set_hover(i, h);
                }
            }
            Event::LeaveNotify(e) => {
                if let Some(i) = self.by_window(e.event) {
                    let s = &mut self.shown[i];
                    if let Some(rem) = s.paused.take() {
                        s.deadline = Some(Instant::now() + rem.max(Duration::from_millis(1500)));
                    }
                    self.set_hover(i, Hover::default());
                }
            }
            Event::MotionNotify(e) => {
                if let Some(i) = self.by_window(e.event) {
                    let h = self.hover_at(i, e.event_x as f64, e.event_y as f64);
                    self.set_hover(i, h);
                }
            }
            Event::ButtonRelease(e) => {
                let Some(i) = self.by_window(e.event) else { return Ok(()) };
                let id = self.shown[i].note.id;
                match e.detail {
                    1 => match self.shown[i].card.hit(e.event_x as f64, e.event_y as f64) {
                        Hit::Close => self.close(id, 2)?,
                        Hit::Button(b) => {
                            let key = self.shown[i].note.buttons().get(b).map(|(k, _)| k.clone());
                            if let Some(k) = key { self.emit_action(id, &k); }
                            if !self.shown[i].note.resident { self.close(id, 2)?; }
                        }
                        Hit::Body => {
                            if self.shown[i].note.has_default_action() { self.emit_action(id, "default"); }
                            self.close(id, 2)?;
                        }
                    },
                    2 | 3 => self.close(id, 2)?,           // srednji/desni klik: samo zatvori
                    _ => {}
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn expire(&mut self) -> anyhow::Result<()> {
        let now = Instant::now();
        let due: Vec<u32> = self.shown.iter().filter(|s| s.deadline.is_some_and(|d| d <= now)).map(|s| s.note.id).collect();
        for id in due {
            self.close(id, 1)?;
        }
        Ok(())
    }

    fn next_deadline(&self) -> Option<Instant> {
        self.shown.iter().filter_map(|s| s.deadline).min()
    }

    fn reload(&mut self) -> anyhow::Result<()> {
        wm_i18n::init();                       // jezik je možda promenjen u postavkama
        self.settings = load_settings();
        self.icons.reset();
        let st = Style { theme: &self.settings.theme, font: &self.settings.font };
        for s in &mut self.shown {
            s.card = render::measure(&st, &s.note, s.big.is_some());
            s.pos = (-1, -1);                               // layout ponovo postavi veličinu
        }
        self.layout()?;
        for s in &self.shown { self.paint(s); }
        Ok(())
    }
}

fn run_daemon() -> anyhow::Result<()> {
    let (tx, rx) = mpsc::channel::<Msg>();
    let server = Server { tx: tx.clone(), next: AtomicU32::new(1) };
    let bus = zbus::blocking::connection::Builder::session()?
        .serve_at(PATH, server)?
        .build()
        .context("the D-Bus session bus is not available")?;
    // bez čekanja u redu: ako ime već drži drugi daemon (dunst…), ovaj se povlači
    use zbus::fdo::{RequestNameFlags, RequestNameReply};
    match bus.request_name_with_flags(IFACE, RequestNameFlags::DoNotQueue.into()) {
        Ok(RequestNameReply::PrimaryOwner | RequestNameReply::AlreadyOwner) => {}
        Ok(_) | Err(zbus::Error::NameTaken) => {
            log::info!("another notification daemon is already running (e.g. dunst) — exiting");
            return Ok(());
        }
        Err(e) => return Err(e).context("cannot own org.freedesktop.Notifications"),
    }
    // „ne gasi ekran dok ide video“ (Firefox, Chromium, VLC…)
    inhibit::start(&bus);

    let (conn, screen_num) = RustConnection::connect(None).context("no X server")?;
    let conn = Arc::new(conn);
    let screen = conn.setup().roots[screen_num].clone();
    {
        let conn = conn.clone();
        let tx = tx.clone();
        std::thread::spawn(move || loop {
            match conn.wait_for_event() {
                Ok(ev) => if tx.send(Msg::X(ev)).is_err() { break },
                Err(_) => { let _ = tx.send(Msg::XGone); break; }
            }
        });
    }
    drop(tx);

    let mut d = Daemon {
        conn, screen, screen_num, bus, icons: wm_ui::icons::IconLoader::new(), settings: load_settings(),
        shown: Vec::new(), queue: Vec::new(),
    };
    log::info!("wavewm-notify running (org.freedesktop.Notifications)");
    let mut stamp = config_stamp();
    let mut last_check = Instant::now();

    loop {
        let wait = d.next_deadline().map(|t| t.saturating_duration_since(Instant::now()))
            .unwrap_or(Duration::from_secs(2)).min(Duration::from_secs(2));
        match rx.recv_timeout(wait) {
            Ok(Msg::Notify(n)) => d.notify(*n)?,
            Ok(Msg::Close(id)) => d.close(id, 3)?,
            Ok(Msg::X(ev)) => d.handle_x(ev)?,
            Ok(Msg::XGone) => { log::info!("The X server went away"); return Ok(()); }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return Ok(()),
        }
        d.expire()?;
        if last_check.elapsed() > Duration::from_secs(2) {
            last_check = Instant::now();
            let s = config_stamp();
            if s != stamp {
                stamp = s;
                log::info!("settings changed, reloading");
                d.reload()?;
                let max = d.settings.cfg.max_visible.clamp(1, 20) as usize;
                while d.shown.len() > max {
                    if let Some(s) = d.shown.pop() { s.overlay.destroy(&*d.conn); d.queue.insert(0, s.note); }
                }
                d.fill_from_queue()?;
                d.layout()?;
            }
        }
        d.conn.flush()?;
    }
}

// ── slanje (kao notify-send) ─────────────────────────────────────────────────

fn send(args: &[String]) -> anyhow::Result<()> {
    let mut text: Vec<String> = Vec::new();
    let mut hints: HashMap<&str, Value> = HashMap::new();
    let (mut timeout, mut icon, mut app, mut replace) = (-1i32, String::new(), "wavewm".to_string(), 0u32);
    let mut actions: Vec<String> = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().cloned().unwrap_or_default();
        match a.as_str() {
            "--urgency" | "-u" => {
                let u: u8 = match val().as_str() { "low" => 0, "critical" => 2, _ => 1 };
                hints.insert("urgency", Value::U8(u));
            }
            "--timeout" | "-t" => timeout = val().parse().unwrap_or(-1),
            "--icon" | "-i" => icon = val(),
            "--app" | "-a" => app = val(),
            "--replace" | "-r" => replace = val().parse().unwrap_or(0),
            "--progress" => { hints.insert("value", Value::I32(val().parse().unwrap_or(0))); }
            "--action" | "-A" => {
                let v = val();
                let (k, l) = v.split_once('=').unwrap_or((v.as_str(), v.as_str()));
                actions.push(k.to_string());
                actions.push(l.to_string());
            }
            _ => text.push(a.clone()),
        }
    }
    let summary = text.first().cloned().unwrap_or_default();
    let body = text.get(1).cloned().unwrap_or_default();
    let bus = zbus::blocking::Connection::session().context("the D-Bus session bus is not available")?;
    let reply = bus.call_method(Some(IFACE), PATH, Some(IFACE), "Notify",
        &(app, replace, icon, summary, body, actions, hints, timeout))?;
    let id: u32 = reply.body().deserialize()?;
    println!("{id}");
    Ok(())
}

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    wm_i18n::init();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let res = match args.first().map(|s| s.as_str()) {
        Some("-h" | "--help") => {
            println!("wavewm-notify — notification daemon in the WaveWM theme\n\n\
                      wavewm-notify                 run the daemon (the WM starts it)\n\
                      wavewm-notify --send TITLE [BODY] [--urgency low|normal|critical] [--timeout MS]\n\
                      \x20                [--icon NAME] [--action KEY=Label] [--replace ID] [--progress N] [--app NAME]\n\
                      wavewm-notify --test          send a test notification");
            Ok(())
        }
        Some("-V" | "--version") => { println!("wavewm-notify {}", env!("CARGO_PKG_VERSION")); Ok(()) }
        Some("--send") => send(&args[1..]),
        Some("--test") => send(&[tr!("WaveWM notifications"),
            tr!("This is how a notification looks in your theme. <b>Bold</b>, <i>italic</i> and buttons below."),
            "--icon".into(), "preferences-desktop-notification".into(),
            "--action".into(), "default=Otvori".into(), "--action".into(), "ok=U redu".into()]),
        Some(other) => { eprintln!("wavewm-notify: nepoznata opcija {other}"); std::process::exit(2); }
        None => run_daemon(),
    };
    if let Err(e) = res {
        eprintln!("wavewm-notify: {e:#}");
        std::process::exit(1);
    }
}
