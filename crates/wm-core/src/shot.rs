// crates/wm-core/src/shot.rs

//! Snimanje ekrana (`wavewm --shot`) i videa (`wavewm --record`).
//!
//! Slika se čita direktno sa X servera (`GetImage`) i piše kao PNG preko Cairo-a, pa ne treba
//! nikakav spoljni program. Oblast se bira mišem (vlastiti okvir od četiri tanka prozora).
//! Video koristi `ffmpeg` (`x11grab`), jedan po jedan: isto pokretanje ga zaustavlja.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use x11rb::connection::Connection;
use x11rb::protocol::xproto::*;
use x11rb::rust_connection::RustConnection;

use wm_config::{recording, Appearance, ScreenshotConfig};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Full,
    Window,
    Area,
}

impl Mode {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "full" => Some(Self::Full),
            "window" => Some(Self::Window),
            "area" => Some(Self::Area),
            _ => None,
        }
    }
}

/// Pravougaonik na ekranu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i16,
    pub y: i16,
    pub w: u16,
    pub h: u16,
}

/// Oblast između dvije tačke (bilo kojim redom), ograničena na ekran. `None` ako je prazna.
pub fn rect_from_points(a: (i16, i16), b: (i16, i16), screen: (u16, u16)) -> Option<Rect> {
    let (x0, x1) = (a.0.min(b.0).max(0), a.0.max(b.0).min(screen.0 as i16));
    let (y0, y1) = (a.1.min(b.1).max(0), a.1.max(b.1).min(screen.1 as i16));
    let (w, h) = ((x1 - x0).max(0) as u16, (y1 - y0).max(0) as u16);
    if w == 0 || h == 0 { None } else { Some(Rect { x: x0, y: y0, w, h }) }
}

/// Presjek sa ekranom (prozor može viriti van njega).
pub fn clip_to_screen(r: Rect, screen: (u16, u16)) -> Option<Rect> {
    rect_from_points((r.x, r.y), (r.x.saturating_add(r.w as i16), r.y.saturating_add(r.h as i16)), screen)
}

/// Naziv fajla: `Screenshot_2026-11-18_17-40-12.png` / `Recording_….mp4`.
pub fn file_name(prefix: &str, stamp: &str, ext: &str) -> String {
    format!("{prefix}_{stamp}.{ext}")
}

/// Folder za snimke: iz postavki ili `~/Pictures/Screenshots`.
pub fn target_dir(cfg: &ScreenshotConfig) -> PathBuf {
    if !cfg.dir.trim().is_empty() {
        let d = cfg.dir.trim();
        if let Some(rest) = d.strip_prefix("~/") {
            return dirs_home().join(rest);
        }
        return PathBuf::from(d);
    }
    dirs_home().join("Pictures/Screenshots")
}

fn dirs_home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default()
}

fn timestamp() -> String {
    Command::new("date").arg("+%Y-%m-%d_%H-%M-%S").output().ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()).to_string()
        })
}

/// Argumenti `ffmpeg`-a za snimanje oblasti (dimenzije se zaokružuju na parne zbog yuv420p).
pub fn ffmpeg_args(display: &str, r: Rect, fps: u32, out: &Path) -> Vec<String> {
    let (w, h) = (r.w & !1, r.h & !1);
    vec![
        "-y".into(), "-loglevel".into(), "error".into(),
        "-f".into(), "x11grab".into(),
        "-framerate".into(), fps.max(1).to_string(),
        "-video_size".into(), format!("{w}x{h}"),
        "-i".into(), format!("{display}+{},{}", r.x, r.y),
        "-c:v".into(), "libx264".into(), "-preset".into(), "ultrafast".into(),
        "-pix_fmt".into(), "yuv420p".into(),
        out.display().to_string(),
    ]
}

// ── X ────────────────────────────────────────────────────────────────────────

struct Screen {
    conn: RustConnection,
    root: Window,
    size: (u16, u16),
}

fn connect() -> Result<Screen, String> {
    let (conn, num) = RustConnection::connect(None).map_err(|e| tr!("no X server: %1", e))?;
    let s = &conn.setup().roots[num];
    Ok(Screen { root: s.root, size: (s.width_in_pixels, s.height_in_pixels), conn })
}

fn atom(conn: &RustConnection, name: &str) -> u32 {
    conn.intern_atom(false, name.as_bytes()).ok().and_then(|c| c.reply().ok()).map_or(0, |r| r.atom)
}

/// Pravougaonik prozora (zajedno sa titlebarom i okvirom). `client` = zadat prozor (dijalog za
/// snimanje pamti koji je bio aktivan prije nego što se sam pojavio), inače `_NET_ACTIVE_WINDOW`.
fn window_rect(sc: &Screen, client: Option<u32>) -> Option<Rect> {
    let client = match client {
        Some(w) => w,
        None => {
            let prop = sc.conn.get_property(false, sc.root, atom(&sc.conn, "_NET_ACTIVE_WINDOW"), AtomEnum::WINDOW, 0, 1)
                .ok()?.reply().ok()?;
            let w = prop.value32()?.next().filter(|&w| w != 0)?;
            w
        }
    };
    // okvir je roditelj klijenta (WM ga reparentira)
    let top = sc.conn.query_tree(client).ok()?.reply().ok().map(|t| t.parent)
        .filter(|&p| p != sc.root && p != 0).unwrap_or(client);
    let g = sc.conn.get_geometry(top).ok()?.reply().ok()?;
    let t = sc.conn.translate_coordinates(top, sc.root, 0, 0).ok()?.reply().ok()?;
    let bw = g.border_width as i16;
    clip_to_screen(Rect { x: t.dst_x - bw, y: t.dst_y - bw, w: g.width + 2 * g.border_width, h: g.height + 2 * g.border_width }, sc.size)
}

/// Korisnik mišem bira oblast; Esc ili desni klik otkazuju.
fn select_area(sc: &Screen) -> Option<Rect> {
    let conn = &sc.conn;
    // križić kao kursor
    let font = conn.generate_id().ok()?;
    conn.open_font(font, b"cursor").ok()?;
    let cur = conn.generate_id().ok()?;
    conn.create_glyph_cursor(cur, font, font, 34, 35, 0, 0, 0, 0xffff, 0xffff, 0xffff).ok()?;

    let status = conn.grab_pointer(false, sc.root,
        EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE | EventMask::POINTER_MOTION,
        GrabMode::ASYNC, GrabMode::ASYNC, x11rb::NONE, cur, x11rb::CURRENT_TIME).ok()?.reply().ok()?.status;
    if status != GrabStatus::SUCCESS { return None; }
    let kstatus = conn.grab_keyboard(false, sc.root, x11rb::CURRENT_TIME, GrabMode::ASYNC, GrabMode::ASYNC).ok()?.reply().ok()?.status;
    if kstatus != GrabStatus::SUCCESS { let _ = conn.ungrab_pointer(x11rb::CURRENT_TIME); return None; }

    // okvir izbora: četiri tanka prozora bez upravljanja WM-a (rade i uz kompozitor)
    let border = 2u16;
    let mut bars = Vec::new();
    for _ in 0..4 {
        let id = conn.generate_id().ok()?;
        conn.create_window(x11rb::COPY_DEPTH_FROM_PARENT, id, sc.root, 0, 0, 1, 1, 0,
            WindowClass::INPUT_OUTPUT, 0,
            &CreateWindowAux::new().override_redirect(1).background_pixel(0x00ff5a8a)).ok()?;
        bars.push(id);
    }
    let place = |r: Rect| {
        let b = border as i32;
        let (x, y, w, h) = (r.x as i32, r.y as i32, r.w as u32, r.h as u32);
        let geo = [(x, y, w, border as u32), (x, y + h as i32 - b, w, border as u32),
                   (x, y, border as u32, h), (x + w as i32 - b, y, border as u32, h)];
        for (id, (gx, gy, gw, gh)) in bars.iter().zip(geo) {
            let _ = conn.configure_window(*id, &ConfigureWindowAux::new().x(gx).y(gy).width(gw.max(1)).height(gh.max(1))
                .stack_mode(StackMode::ABOVE));
            let _ = conn.map_window(*id);
        }
        let _ = conn.flush();
    };

    let mut start: Option<(i16, i16)> = None;
    let mut result = None;
    'outer: while let Ok(ev) = conn.wait_for_event() {
        match ev {
            x11rb::protocol::Event::ButtonPress(e) => {
                if e.detail == 3 { break 'outer; }          // desni klik = odustani
                start = Some((e.root_x, e.root_y));
            }
            x11rb::protocol::Event::MotionNotify(e) => {
                if let Some(s) = start {
                    if let Some(r) = rect_from_points(s, (e.root_x, e.root_y), sc.size) { place(r); }
                }
            }
            x11rb::protocol::Event::ButtonRelease(e) => {
                if let Some(s) = start {
                    result = rect_from_points(s, (e.root_x, e.root_y), sc.size);
                    break 'outer;
                }
            }
            x11rb::protocol::Event::KeyPress(e)
                if e.detail == 9 => { break 'outer; }          // Esc
            _ => {}
        }
    }
    for id in &bars { let _ = conn.destroy_window(*id); }
    let _ = conn.ungrab_keyboard(x11rb::CURRENT_TIME);
    let _ = conn.ungrab_pointer(x11rb::CURRENT_TIME);
    let _ = conn.free_cursor(cur);
    let _ = conn.close_font(font);
    // okvir mora nestati sa ekrana prije snimanja
    let _ = conn.get_input_focus().ok().and_then(|c| c.reply().ok());
    std::thread::sleep(std::time::Duration::from_millis(150));
    result
}

fn region_for(sc: &Screen, mode: Mode, window: Option<u32>) -> Result<Rect, String> {
    match mode {
        Mode::Full => Ok(Rect { x: 0, y: 0, w: sc.size.0, h: sc.size.1 }),
        Mode::Window => window_rect(sc, window).ok_or_else(|| tr!("no active window")),
        Mode::Area => select_area(sc).ok_or_else(|| tr!("area selection was cancelled")),
    }
}

/// Piksele sa root prozora upiši kao PNG.
fn save_png(sc: &Screen, r: Rect, out: &Path) -> Result<(), String> {
    let img = sc.conn.get_image(ImageFormat::Z_PIXMAP, sc.root, r.x, r.y, r.w, r.h, !0)
        .map_err(|e| e.to_string())?.reply().map_err(|e| e.to_string())?;
    let (w, h) = (r.w as usize, r.h as usize);
    let bpp = img.data.len().checked_div(h).map_or(4, |row| row / w.max(1));
    if bpp != 4 { return Err(tr!("unsupported image format (%1 bytes per pixel)", bpp)); }
    let stride = cairo::Format::Rgb24.stride_for_width(r.w as u32).map_err(|e| e.to_string())? as usize;
    let mut data = vec![0u8; stride * h];
    for row in 0..h {
        data[row * stride..row * stride + w * 4].copy_from_slice(&img.data[row * w * 4..(row + 1) * w * 4]);
    }
    let surface = cairo::ImageSurface::create_for_data(data, cairo::Format::Rgb24, r.w as i32, r.h as i32, stride as i32)
        .map_err(|e| e.to_string())?;
    let mut f = std::fs::File::create(out).map_err(|e| format!("{}: {e}", out.display()))?;
    surface.write_to_png(&mut f).map_err(|e| e.to_string())
}

// ── komande ──────────────────────────────────────────────────────────────────

fn notify(cfg: &ScreenshotConfig, title: &str, body: &str) {
    println!("{title}: {body}");
    if cfg.notify {
        let _ = Command::new("notify-send").args(["-a", "WaveWM", "-i", "camera-photo", title, body])
            .stdout(Stdio::null()).stderr(Stdio::null()).status();
    }
}

fn copy_to_clipboard(path: &Path) {
    let _ = Command::new("xclip").args(["-selection", "clipboard", "-t", "image/png", "-i"]).arg(path)
        .stdout(Stdio::null()).stderr(Stdio::null()).status();
}

struct Options {
    mode: Mode,
    delay: Option<u32>,
    out: Option<PathBuf>,
    /// `--window ID`: ovaj prozor umjesto trenutno aktivnog (dijalog Print ga zapamti)
    window: Option<u32>,
}

fn parse_options(args: &[String]) -> Result<Options, String> {
    let mode = args.first().and_then(|m| Mode::parse(m)).ok_or("unknown mode (full, window, area)")?;
    let mut o = Options { mode, delay: None, out: None, window: None };
    let mut it = args[1..].iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--delay" => o.delay = Some(it.next().and_then(|v| v.parse().ok()).ok_or("--delay needs a number of seconds")?),
            "--out" => o.out = Some(PathBuf::from(it.next().ok_or("--out needs a path")?)),
            "--window" => o.window = Some(it.next().and_then(|v| parse_window_id(v)).ok_or("--window needs a window ID")?),
            other => return Err(format!("nepoznata opcija {other}")),
        }
    }
    Ok(o)
}

/// ID prozora decimalno ili heksadecimalno (`0x1a00007`, kao što ga ispisuje xprop/xdotool).
fn parse_window_id(s: &str) -> Option<u32> {
    match s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        Some(h) => u32::from_str_radix(h, 16).ok(),
        None => s.parse().ok(),
    }
}

fn load_cfg() -> ScreenshotConfig {
    Appearance::load_from(&Appearance::path()).screenshot
}

/// `wavewm --shot full|window|area [--delay N] [--out FAJL]`
pub fn run_shot(args: &[String]) -> i32 {
    let opts = match parse_options(args) {
        Ok(o) => o,
        Err(e) => { eprintln!("wavewm --shot: {e}\nupotreba: wavewm --shot <full|window|area> [--delay N] [--out FAJL] [--window ID]"); return 2; }
    };
    let cfg = load_cfg();
    let delay = opts.delay.unwrap_or(cfg.delay);
    if delay > 0 { std::thread::sleep(std::time::Duration::from_secs(delay as u64)); }
    let sc = match connect() { Ok(s) => s, Err(e) => { eprintln!("wavewm --shot: {e}"); return 1; } };
    // aktivni prozor se određuje tek po isteku odlaganja; oblast se bira mišem tek tada
    let region = match region_for(&sc, opts.mode, opts.window) {
        Ok(r) => r,
        Err(e) => { notify(&cfg, &tr!("Screenshot"), &e); return 1; }
    };
    let out = match opts.out {
        Some(p) => p,
        None => {
            let dir = target_dir(&cfg);
            if let Err(e) = std::fs::create_dir_all(&dir) { eprintln!("wavewm --shot: {}: {e}", dir.display()); return 1; }
            unique_path(&dir, "Screenshot", &timestamp(), "png")
        }
    };
    match save_png(&sc, region, &out) {
        Ok(()) => {
            if cfg.copy { copy_to_clipboard(&out); }
            notify(&cfg, &tr!("Screenshot saved"), &out.display().to_string());
            0
        }
        Err(e) => { notify(&cfg, &tr!("Screenshot failed"), &e); 1 }
    }
}


/// Putanja koja ne postoji: dva snimka u istoj sekundi ne smiju prepisati jedan drugog.
pub fn unique_path(dir: &Path, prefix: &str, stamp: &str, ext: &str) -> PathBuf {
    let first = dir.join(file_name(prefix, stamp, ext));
    if !first.exists() {
        return first;
    }
    (2..1000).map(|n| dir.join(format!("{prefix}_{stamp}_{n}.{ext}")))
        .find(|p| !p.exists())
        .unwrap_or(first)
}

/// `wavewm --record full|window|area [--delay N] [--out FAJL]`; ako snimanje već traje, zaustavlja ga.
pub fn run_record(args: &[String]) -> i32 {
    let cfg = load_cfg();
    // isti poziv ponovo = stop
    if let Some(pid) = recording::read_pid() {
        if recording::recorder_alive(pid) {
            let _ = Command::new("kill").args(["-INT", &pid.to_string()]).status();   // ffmpeg tada zatvori fajl
            recording::remove_pid();
            notify(&cfg, &tr!("Screen recording stopped"), &tr!("The file was saved"));
            return 0;
        }
        recording::remove_pid();
    }
    let opts = match parse_options(args) {
        Ok(o) => o,
        Err(e) => { eprintln!("wavewm --record: {e}\nupotreba: wavewm --record <full|window|area> [--delay N] [--out FAJL] (ponovo isti poziv zaustavlja)"); return 2; }
    };
    let delay = opts.delay.unwrap_or(cfg.delay);
    if delay > 0 { std::thread::sleep(std::time::Duration::from_secs(delay as u64)); }
    let sc = match connect() { Ok(s) => s, Err(e) => { eprintln!("wavewm --record: {e}"); return 1; } };
    let region = match region_for(&sc, opts.mode, opts.window) {
        Ok(r) if r.w >= 2 && r.h >= 2 => r,
        Ok(_) => { notify(&cfg, &tr!("Screen recording"), &tr!("the area is too small")); return 1; }
        Err(e) => { notify(&cfg, &tr!("Screen recording"), &e); return 1; }
    };
    let out = match opts.out {
        Some(p) => p,
        None => {
            let dir = target_dir(&cfg);
            if let Err(e) = std::fs::create_dir_all(&dir) { eprintln!("wavewm --record: {}: {e}", dir.display()); return 1; }
            unique_path(&dir, "Recording", &timestamp(), "mp4")
        }
    };
    let display = std::env::var("DISPLAY").unwrap_or_else(|_| ":0".into());
    let child = Command::new("ffmpeg").args(ffmpeg_args(&display, region, cfg.fps, &out))
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::inherit()).spawn();
    match child {
        Ok(c) => {
            if let Err(e) = recording::write_pid(c.id()) {
                log::warn!("--record: {}: {e}", recording::pid_file().display());
            }
            notify(&cfg, &tr!("Screen recording started"), &tr!("%1 (the same shortcut stops it)", out.display()));
            // ffmpeg ostaje da radi i nakon izlaza ovog procesa
            std::mem::forget(c);
            0
        }
        Err(e) => { notify(&cfg, &tr!("Screen recording failed"), &tr!("needs ffmpeg (%1)", e)); 1 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_is_normalized_and_clipped() {
        let s = (1920, 1080);
        assert_eq!(rect_from_points((100, 50), (10, 20), s), Some(Rect { x: 10, y: 20, w: 90, h: 30 }));
        assert_eq!(rect_from_points((-50, -50), (100, 100), s), Some(Rect { x: 0, y: 0, w: 100, h: 100 }));
        assert_eq!(rect_from_points((1900, 1000), (2500, 1500), s), Some(Rect { x: 1900, y: 1000, w: 20, h: 80 }));
        assert_eq!(rect_from_points((5, 5), (5, 90), s), None);     // bez širine
        assert_eq!(clip_to_screen(Rect { x: 1800, y: -10, w: 400, h: 100 }, s), Some(Rect { x: 1800, y: 0, w: 120, h: 90 }));
        assert_eq!(clip_to_screen(Rect { x: 3000, y: 0, w: 10, h: 10 }, s), None);
    }

    #[test]
    fn ffmpeg_args_round_to_even() {
        let a = ffmpeg_args(":0", Rect { x: 10, y: 20, w: 101, h: 55 }, 30, Path::new("/tmp/a.mp4"));
        assert!(a.contains(&"100x54".to_string()));
        assert!(a.contains(&":0+10,20".to_string()));
        assert!(a.contains(&"30".to_string()));
        assert_eq!(a.last().map(String::as_str), Some("/tmp/a.mp4"));
    }

    #[test]
    fn names_and_dirs() {
        assert_eq!(file_name("Screenshot", "2026-11-18_17-40-12", "png"), "Screenshot_2026-11-18_17-40-12.png");
        let mut c = ScreenshotConfig { dir: "/tmp/slike".into(), ..Default::default() };
        assert_eq!(target_dir(&c), PathBuf::from("/tmp/slike"));
        c.dir = "  ".into();
        assert!(target_dir(&c).ends_with("Pictures/Screenshots"));
    }

    #[test]
    fn unique_path_never_overwrites() {
        let dir = std::env::temp_dir().join(format!("wavewm-shot-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let a = unique_path(&dir, "Screenshot", "X", "png");
        assert!(a.ends_with("Screenshot_X.png"));
        std::fs::write(&a, b"1").unwrap();
        let b = unique_path(&dir, "Screenshot", "X", "png");
        assert!(b.ends_with("Screenshot_X_2.png"));
        assert!(!recording::recorder_alive(std::process::id()));      // naš test nije ffmpeg
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn options_parse() {
        let a: Vec<String> = ["area", "--delay", "3", "--out", "/tmp/x.png"].iter().map(|s| s.to_string()).collect();
        let o = parse_options(&a).unwrap();
        assert_eq!((o.mode, o.delay, o.out), (Mode::Area, Some(3), Some(PathBuf::from("/tmp/x.png"))));
        assert!(parse_options(&["blah".to_string()]).is_err());
        let w: Vec<String> = ["window", "--window", "0x1a00007"].iter().map(|s| s.to_string()).collect();
        assert_eq!(parse_options(&w).unwrap().window, Some(0x1a00007));
        let w: Vec<String> = ["window", "--window", "123"].iter().map(|s| s.to_string()).collect();
        assert_eq!(parse_options(&w).unwrap().window, Some(123));
        let w: Vec<String> = ["window", "--window", "x"].iter().map(|s| s.to_string()).collect();
        assert!(parse_options(&w).is_err());
        assert!(parse_options(&["full".to_string(), "--delay".to_string()]).is_err());
    }
}
