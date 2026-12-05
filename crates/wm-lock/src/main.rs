// crates/wm-lock/src/main.rs

//! wavewm-lock — zaključavanje ekrana (Win+L, runner „Zaključaj“, xss-lock).
//!
//! Prozor preko svih monitora uzima tastaturu i miš; ekran se otključava samo tačnom lozinkom
//! (PAM). Ako tastatura ili miš ne mogu da se uzmu, ili PAM nije dostupan, program izlazi sa
//! greškom bez zaključavanja (zaključan ekran koji se ne može otključati je gori od nikakvog).

#[macro_use]
extern crate wm_i18n;

mod auth;
mod blur;
mod clock;
mod view;

use std::os::fd::AsRawFd;
use std::path::PathBuf;
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use anyhow::{bail, Context as _};
use cairo::{Format, ImageSurface};
use x11rb::connection::Connection;
use x11rb::protocol::randr::ConnectionExt as _;
use x11rb::protocol::xproto::*;
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;

use view::{Rect, Status, View};
use wm_ui::keyboard::{keysym_to_char, KeyboardMap};

enum Msg {
    X(Event),
    XGone,
    Auth(Result<auth::Outcome, String>),
}

const MAX_PASSWORD: usize = 512;

fn usage() {
    println!("wavewm-lock — screen locker in the WaveWM theme\n\n\
              Usage: wavewm-lock\n\n\
              The screen is unlocked with the user's password (PAM service wavewm-lock).\n\
              With xss-lock: xss-lock --transfer-sleep-lock -- wavewm-lock");
}

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    wm_i18n::init();
    let mut service = None;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "-h" | "--help" => { usage(); return; }
            "-V" | "--version" => { println!("wavewm-lock {}", env!("CARGO_PKG_VERSION")); return; }
            // samo za testove (pam_permit / pam_deny servisi)
            "--pam-service" => service = args.next(),
            "-n" | "--nofork" => {}          // kompatibilnost sa i3lock pozivima; ionako se ne forkuje
            other => { eprintln!("wavewm-lock: nepoznata opcija {other}"); std::process::exit(2); }
        }
    }
    match run(service.unwrap_or_else(auth::default_service)) {
        Ok(()) => {}
        Err(e) => {
            eprintln!("wavewm-lock: {e:#}");
            std::process::exit(1);
        }
    }
}

/// Samo jedno zaključavanje po ekranu (drugi Win+L dok je već zaključano ne radi ništa).
fn single_instance() -> Option<std::fs::File> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let disp: String = std::env::var("DISPLAY").unwrap_or_default().chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    let uid = unsafe { libc::getuid() };
    let path = dir.join(format!("wavewm-lock-{uid}-{disp}.lock"));
    let f = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(path).ok()?;
    (unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0).then_some(f)
}

struct User {
    login: String,
    display: String,
    home: PathBuf,
}

fn current_user() -> Option<User> {
    unsafe {
        let uid = libc::getuid();
        let mut pw: libc::passwd = std::mem::zeroed();
        let mut out: *mut libc::passwd = std::ptr::null_mut();
        let mut buf = vec![0 as libc::c_char; 16384];
        if libc::getpwuid_r(uid, &mut pw, buf.as_mut_ptr(), buf.len(), &mut out) != 0 || out.is_null() {
            return None;
        }
        let s = |p: *const libc::c_char| if p.is_null() { String::new() } else { std::ffi::CStr::from_ptr(p).to_string_lossy().into_owned() };
        let login = s(pw.pw_name);
        let gecos = s(pw.pw_gecos);
        let full = gecos.split(',').next().unwrap_or("").trim().to_string();
        Some(User { display: if full.is_empty() { login.clone() } else { full }, login, home: PathBuf::from(s(pw.pw_dir)) })
    }
}

fn avatar(user: &User) -> Option<ImageSurface> {
    let paths = [user.home.join(".face"), user.home.join(".face.icon"),
                 PathBuf::from(format!("/var/lib/AccountsService/icons/{}", user.login))];
    paths.iter().find_map(|p| {
        let mut f = std::fs::File::open(p).ok()?;
        ImageSurface::create_from_png(&mut f).ok()
    })
}

fn monitors(conn: &RustConnection, screen: &Screen) -> Vec<Rect> {
    let mons: Vec<Rect> = conn.randr_get_monitors(screen.root, true).ok()
        .and_then(|c| c.reply().ok())
        .map(|r| r.monitors.iter().filter(|m| m.width > 0 && m.height > 0)
            .map(|m| Rect { x: m.x as i32, y: m.y as i32, w: m.width as i32, h: m.height as i32 }).collect())
        .unwrap_or_default();
    if mons.is_empty() {
        vec![Rect { x: 0, y: 0, w: screen.width_in_pixels as i32, h: screen.height_in_pixels as i32 }]
    } else {
        mons
    }
}

/// Rasporedi tastature iz _XKB_RULES_NAMES (npr. "us,rs" + varijante ",latin").
fn layouts(conn: &RustConnection, root: Window) -> Vec<String> {
    let Some(atom) = conn.intern_atom(true, b"_XKB_RULES_NAMES").ok().and_then(|c| c.reply().ok()).map(|r| r.atom) else {
        return Vec::new();
    };
    let Some(p) = conn.get_property(false, root, atom, AtomEnum::STRING, 0, 1024).ok().and_then(|c| c.reply().ok()) else {
        return Vec::new();
    };
    layout_names(&p.value)
}

fn layout_names(raw: &[u8]) -> Vec<String> {
    let parts: Vec<String> = raw.split(|&b| b == 0).map(|s| String::from_utf8_lossy(s).into_owned()).collect();
    let layouts = parts.get(2).cloned().unwrap_or_default();
    let variants = parts.get(3).cloned().unwrap_or_default();
    let vars: Vec<&str> = variants.split(',').collect();
    layouts.split(',').filter(|l| !l.is_empty()).enumerate().map(|(i, l)| {
        let v = vars.get(i).copied().unwrap_or("");
        let mut name = l.to_uppercase();
        if v.contains("latin") { name.push_str(" lat"); }
        name
    }).collect()
}

fn blank_cursor(conn: &RustConnection, root: Window) -> anyhow::Result<Cursor> {
    let pix = conn.generate_id()?;
    conn.create_pixmap(1, pix, root, 1, 1)?;
    let cur = conn.generate_id()?;
    conn.create_cursor(cur, pix, pix, 0, 0, 0, 0, 0, 0, 0, 0)?;
    conn.free_pixmap(pix)?;
    Ok(cur)
}

/// Uzmi tastaturu i miš. Win+L se još drži kad se program pokrene (WM tada drži tastaturu),
/// pa se pokušava do 3 s.
fn grab(conn: &RustConnection, win: Window, cursor: Cursor) -> bool {
    let deadline = Instant::now() + Duration::from_secs(3);
    let (mut kb, mut ptr) = (false, false);
    loop {
        if !kb {
            kb = conn.grab_keyboard(false, win, x11rb::CURRENT_TIME, GrabMode::ASYNC, GrabMode::ASYNC).ok()
                .and_then(|c| c.reply().ok()).is_some_and(|r| r.status == GrabStatus::SUCCESS);
        }
        if !ptr {
            let mask = EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE | EventMask::POINTER_MOTION;
            ptr = conn.grab_pointer(false, win, mask, GrabMode::ASYNC, GrabMode::ASYNC, x11rb::NONE, cursor, x11rb::CURRENT_TIME).ok()
                .and_then(|c| c.reply().ok()).is_some_and(|r| r.status == GrabStatus::SUCCESS);
        }
        if kb && ptr {
            return true;
        }
        if Instant::now() > deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn load_theme() -> (wm_theme::Theme, String) {
    let config = wm_config::ConfigLoader::load().map(|l| l.config).ok();
    let themes = wm_theme::ThemeLoader::load();
    let name = config.as_ref().map(|c| c.theme.name.clone()).unwrap_or_default();
    let theme = themes.get(&name).clone();
    let appearance = config.as_ref().map(|c| c.appearance.clone()).unwrap_or_default();
    let font = if appearance.font.family.trim().is_empty() { theme.font.clone() } else { appearance.font.family.trim().to_string() };
    let font = font.split(',').next().unwrap_or("Sans").trim().to_string();
    (theme, font)
}

fn run(service: String) -> anyhow::Result<()> {
    let Some(_instance) = single_instance() else {
        log::info!("the screen is already locked");
        return Ok(());
    };
    let pam = Arc::new(auth::Pam::open().map_err(anyhow::Error::msg)?);
    let user = current_user().context("cannot read the current user")?;

    let (conn, screen_num) = RustConnection::connect(None).context("no X server")?;
    let conn = Arc::new(conn);
    let screen = conn.setup().roots[screen_num].clone();
    let (w, h) = (screen.width_in_pixels, screen.height_in_pixels);

    // slika ekrana prije nego što se pojavi prozor (1/8 veličine; zamućenje je ionako jako)
    let small = wm_ui::thumbs::capture_screen(&*conn, &screen, (w / 8).max(32), (h / 8).max(18));
    let (theme, font) = load_theme();
    let mons = monitors(&conn, &screen);
    let pointer = conn.query_pointer(screen.root).ok().and_then(|c| c.reply().ok());
    let main = pointer.as_ref().and_then(|p| mons.iter().position(|m| {
        (p.root_x as i32) >= m.x && (p.root_x as i32) < m.x + m.w && (p.root_y as i32) >= m.y && (p.root_y as i32) < m.y + m.h
    })).unwrap_or(0);
    let state0: u16 = pointer.map_or(0, |p| u16::from(p.mask));
    let layout_list = layouts(&conn, screen.root);
    let layout_of = |state: u16| -> Option<String> {
        (layout_list.len() > 1).then(|| layout_list.get(((state >> 13) & 3) as usize).cloned()).flatten()
    };

    let now = clock::now();
    let mut v = View {
        w: w as i32, h: h as i32, monitors: mons, main,
        background: view::background(small, w as i32, h as i32, &theme)?,
        theme, font, user: user.display.clone(), avatar: avatar(&user),
        pw_len: 0, status: Status::Idle, caps: state0 & 2 != 0, layout: layout_of(state0), shake: 0.0,
        time: clock::time_text(&now), date: clock::date_text(&now),
    };

    let events = EventMask::KEY_PRESS | EventMask::KEY_RELEASE | EventMask::BUTTON_PRESS | EventMask::VISIBILITY_CHANGE;
    let overlay = wm_ui::Overlay::create(&*conn, &screen, screen_num, 0, 0, w, h, events, "wavewm-lock")?;
    let win = overlay.window;
    // nove prozore (obavještenja, panel) iznad nas: ponovo na vrh
    conn.change_window_attributes(screen.root, &ChangeWindowAttributesAux::new().event_mask(
        EventMask::SUBSTRUCTURE_NOTIFY | EventMask::PROPERTY_CHANGE))?;
    let cursor = blank_cursor(&conn, screen.root)?;
    conn.change_window_attributes(win, &ChangeWindowAttributesAux::new().cursor(cursor))?;

    let mut frame = ImageSurface::create(Format::ARgb32, w as i32, h as i32)?;
    v.render(&mut frame)?;
    overlay.present(&*conn, &mut frame)?;
    overlay.show(&*conn, true)?;
    overlay.present(&*conn, &mut frame)?;

    if !grab(&conn, win, cursor) {
        overlay.destroy(&*conn);
        conn.flush()?;
        bail!("cannot grab the keyboard and mouse (another program holds them) — the screen is NOT locked");
    }
    log::info!("screen locked (PAM service {service})");

    let mut kbd = KeyboardMap::load(&*conn).unwrap_or_default();
    let (tx, rx) = mpsc::channel::<Msg>();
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

    let mut password = String::with_capacity(MAX_PASSWORD * 4 + 4);
    let mut wrong = 0u32;
    let mut shake_start: Option<Instant> = None;
    let mut last_minute = (now.hour, now.minute, now.mday);
    let mut last_raise = Instant::now() - Duration::from_secs(1);

    loop {
        let timeout = if shake_start.is_some() { Duration::from_millis(16) } else { Duration::from_millis(500) };
        let mut card = false;
        let mut full = false;
        let mut raise = false;
        let mut first = Some(rx.recv_timeout(timeout));
        loop {
            let msg = match first.take() {
                Some(Ok(m)) => m,
                Some(Err(mpsc::RecvTimeoutError::Timeout)) => break,
                Some(Err(mpsc::RecvTimeoutError::Disconnected)) => bail!("izgubljena veza sa X serverom"),
                None => match rx.try_recv() { Ok(m) => m, Err(_) => break },
            };
            match msg {
                Msg::XGone => bail!("the X server went away"),
                Msg::Auth(res) => {
                    match res {
                        Ok(auth::Outcome { ok: true, .. }) => {
                            log::info!("unlocked");
                            let _ = conn.ungrab_keyboard(x11rb::CURRENT_TIME);
                            let _ = conn.ungrab_pointer(x11rb::CURRENT_TIME);
                            overlay.destroy(&*conn);
                            let _ = conn.free_cursor(cursor);
                            conn.flush()?;
                            return Ok(());
                        }
                        Ok(auth::Outcome { ok: false, message }) => {
                            wrong += 1;
                            v.status = match message {
                                Some(m) => { log::info!("PAM message: {m}"); Status::Denied(m) }   // npr. faillock
                                None => Status::Wrong(wrong),
                            };
                        }
                        Err(e) => { log::warn!("PAM: {e}"); v.status = Status::Failed(e); }
                    }
                    shake_start = Some(Instant::now());
                    card = true;
                }
                Msg::X(Event::KeyPress(e)) => {
                    let state = u16::from(e.state);
                    v.layout = layout_of(state);
                    if v.status == Status::Busy {
                        continue;                       // provjera u toku: kucanje se ignoriše
                    }
                    let Some(ks) = kbd.keysym_for(e.detail, state) else { continue };
                    let ctrl = state & 4 != 0;
                    match ks {
                        0xff0d | 0xff8d => {             // Enter
                            if password.is_empty() { continue; }
                            v.status = Status::Busy;
                            let mut pw = std::mem::replace(&mut password, String::with_capacity(MAX_PASSWORD * 4 + 4));
                            let (pam, tx, svc, login) = (pam.clone(), tx.clone(), service.clone(), user.login.clone());
                            std::thread::spawn(move || {
                                let r = pam.check(&svc, &login, &mut pw);
                                auth::wipe(&mut pw);
                                let _ = tx.send(Msg::Auth(r));
                            });
                        }
                        0xff08 => auth::pop_wipe(&mut password),                    // Backspace
                        0xff1b => auth::wipe(&mut password),                        // Esc
                        0x75 | 0x55 if ctrl => auth::wipe(&mut password),           // Ctrl+U
                        _ if ctrl => {}
                        _ => if let Some(ch) = keysym_to_char(ks) {
                            if password.chars().count() < MAX_PASSWORD && !ch.is_control() {
                                password.push(ch);
                            }
                        },
                    }
                    if matches!(v.status, Status::Wrong(_) | Status::Failed(_) | Status::Denied(_)) && !password.is_empty() {
                        v.status = Status::Idle;        // novo kucanje skida poruku o grešci
                    }
                    v.pw_len = password.chars().count();
                    card = true;
                }
                Msg::X(Event::KeyRelease(e)) => {
                    let state = u16::from(e.state);
                    let caps = state & 2 != 0;
                    let lay = layout_of(state);
                    if caps != v.caps || lay != v.layout {
                        v.caps = caps;
                        v.layout = lay;
                        card = true;
                    }
                }
                Msg::X(Event::MappingNotify(_)) => {
                    if let Some(k) = KeyboardMap::load(&*conn) { kbd = k; }
                }
                Msg::X(Event::Expose(e)) if e.count == 0 => full = true,
                Msg::X(Event::MapNotify(e)) if e.window != win => raise = true,
                Msg::X(Event::ConfigureNotify(e)) if e.window != win && e.above_sibling == win => raise = true,
                Msg::X(Event::VisibilityNotify(e)) if e.window == win && e.state != Visibility::UNOBSCURED => raise = true,
                _ => {}
            }
        }

        if raise && last_raise.elapsed() > Duration::from_millis(30) {
            conn.configure_window(win, &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE))?;
            last_raise = Instant::now();
        }
        if let Some(t0) = shake_start {
            match view::shake_offset(t0.elapsed().as_secs_f64()) {
                Some(dx) => v.shake = dx,
                None => { v.shake = 0.0; shake_start = None; }
            }
            card = true;
        }
        let n = clock::now();
        let mut clock_dirty = Vec::new();
        if (n.hour, n.minute, n.mday) != last_minute {
            last_minute = (n.hour, n.minute, n.mday);
            v.time = clock::time_text(&n);
            v.date = clock::date_text(&n);
            clock_dirty = v.clock_dirty();
        }
        if full || card || !clock_dirty.is_empty() {
            v.render(&mut frame)?;
            if full {
                overlay.present(&*conn, &mut frame)?;
            } else {
                let mut rects = clock_dirty;
                if card { rects.push(v.card_dirty()); }
                for r in rects {
                    overlay.present_region(&*conn, &mut frame, r.x, r.y, r.w, r.h)?;
                }
            }
        }
        conn.flush()?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_names_from_xkb_rules() {
        assert_eq!(layout_names(b"evdev\0pc105\0us,rs\0,latin\0grp:alt_shift_toggle\0"), vec!["US", "RS lat"]);
        assert_eq!(layout_names(b"evdev\0pc105\0rs\0\0\0"), vec!["RS"]);
        assert!(layout_names(b"").is_empty());
    }
}
