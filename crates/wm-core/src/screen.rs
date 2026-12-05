//! screen.rs — gašenje ekrana, zaključavanje i čuvar ekrana posle neaktivnosti (`[screen]`).
//!
//! - **Gašenje** radi sam X server: WM mu postavi tajmere (core screensaver „blank“ + DPMS standby/suspend/off),
//!   pa se ekran gasi i kad WM ništa ne radi, a pali na prvi pokret.
//! - **Zaključavanje i čuvar ekrana:** posebna nit sa svojom X vezom pita MIT-SCREEN-SAVER koliko dugo nema unosa
//!   (miš/tastatura). Posle `saver_after` minuta pokrene čuvar (bilo koji program), na prvi pokret ga ugasi; posle
//!   `lock_after` minuta pokrene `wavewm-lock`.
//! - **Video i igre:** dok je aktivan prozor preko celog ekrana, nit stalno „resetuje“ brojač (kao mpv), pa se ništa od
//!   ovoga ne dešava. Programi koji traže isto preko D-Bus-a (Firefox, Chromium, VLC: `org.freedesktop.ScreenSaver
//!   Inhibit`) idu kroz `wavewm-notify`, koji tada radi isti reset.

use std::process::{Child, Command};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, Once};
use std::time::Duration;

use wm_config::ScreenConfig;
use x11rb::connection::{Connection, RequestConnection};
use x11rb::protocol::dpms::{ConnectionExt as _, DPMSMode};
use x11rb::protocol::screensaver::ConnectionExt as _;
use x11rb::protocol::xproto::{Blanking, ConnectionExt as _, Exposures, ScreenSaver};

/// Aktivan prozor je preko celog ekrana (postavlja glavna petlja WM-a posle svakog događaja).
static FULLSCREEN: AtomicBool = AtomicBool::new(false);
/// „Probaj čuvar ekrana“ iz postavki (`wavewm --screen saver`).
static SAVER_NOW: AtomicBool = AtomicBool::new(false);
static CONFIG: Mutex<Option<ScreenConfig>> = Mutex::new(None);
static THREAD: Once = Once::new();

/// Milisekunde u „minutu“ (samo za testove: `WAVEWM_SCREEN_MINUTE=1` = minut traje 1 s).
fn minute_ms() -> u64 {
    std::env::var("WAVEWM_SCREEN_MINUTE").ok().and_then(|v| v.parse::<u64>().ok())
        .filter(|&v| v > 0).unwrap_or(60) * 1000
}

pub fn set_fullscreen_active(on: bool) { FULLSCREEN.store(on, Ordering::Relaxed) }
pub fn saver_now() { SAVER_NOW.store(true, Ordering::SeqCst) }

/// Pri startu i reloadu: tajmeri X servera i nit za neaktivnost.
pub fn apply(cfg: &ScreenConfig) {
    if let Ok(mut c) = CONFIG.lock() { *c = Some(cfg.clone()); }
    let cfg = cfg.clone();
    // tajmeri: kratka posebna veza, da glavna petlja ne čeka
    let _ = std::thread::Builder::new().name("ekran-tajmeri".into()).spawn(move || {
        if let Err(e) = set_server_timers(&cfg) { log::warn!("Screen blanking: {e:#}"); }
    });
    THREAD.call_once(|| {
        if let Err(e) = std::thread::Builder::new().name("neaktivnost".into()).spawn(idle_loop) {
            log::warn!("Idle thread not started: {e}");
        }
    });
}

/// Sekunde za X server (u16; 0 = nikad).
pub fn server_seconds(minutes: u32, minute_ms: u64) -> u16 {
    ((minutes as u64 * minute_ms) / 1000).min(u16::MAX as u64) as u16
}

fn set_server_timers(cfg: &ScreenConfig) -> anyhow::Result<()> {
    let (conn, _) = x11rb::connect(None)?;
    let secs = server_seconds(cfg.blank_after, minute_ms());
    // core screensaver: crni ekran (bez „expose“ crtanja), bez ponavljanja
    conn.set_screen_saver(secs as i16, 0, Blanking::PREFERRED, Exposures::DEFAULT)?.check()?;
    let dpms = conn.extension_information(x11rb::protocol::dpms::X11_EXTENSION_NAME)?.is_some()
        && conn.dpms_capable()?.reply().map(|r| r.capable).unwrap_or(false);
    if dpms {
        if secs > 0 {
            conn.dpms_set_timeouts(secs, secs, secs)?.check()?;
            conn.dpms_enable()?.check()?;
        } else {
            conn.dpms_disable()?.check()?;
        }
    }
    log::info!("Screen: blanking {}{}", if secs > 0 { format!("after {} min", cfg.blank_after) } else { "off".into() },
        if dpms { " (DPMS)" } else { " (without DPMS)" });
    Ok(())
}

/// Ugasi ekran odmah (Win+L sa `blank_on_lock`, `wavewm --screen blank`).
pub fn blank_now() -> anyhow::Result<()> {
    let (conn, _) = x11rb::connect(None)?;
    let dpms = conn.extension_information(x11rb::protocol::dpms::X11_EXTENSION_NAME)?.is_some();
    if dpms {
        conn.dpms_enable()?;
        conn.dpms_force_level(DPMSMode::OFF)?.check()?;
    } else {
        conn.force_screen_saver(ScreenSaver::ACTIVE)?.check()?;
    }
    Ok(())
}

/// Posle zaključavanja (Win+L): ugasi ekran kad se prozor za zaključavanje pojavi.
pub fn after_lock(cfg: &ScreenConfig) {
    if !cfg.blank_on_lock { return; }
    let _ = std::thread::Builder::new().name("ugasi-ekran".into()).spawn(|| {
        std::thread::sleep(Duration::from_millis(1500));        // pusti tastere i sačekaj zaključavanje
        if let Err(e) = blank_now() { log::warn!("Screen blanking: {e:#}"); }
    });
}

// ── Odluke (čista funkcija, testira se bez X-a) ────────────────────────────────

#[derive(Debug, Default)]
pub struct IdleState {
    pub last_idle: u64,
    pub saver_running: bool,
    /// u ovom periodu neaktivnosti već je pokrenut čuvar / zaključavanje (do sledećeg pokreta)
    pub saver_done: bool,
    pub locked: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Act { StopSaver, Reset, StartSaver, Lock }

/// Šta uraditi za `idle` ms bez unosa.
pub fn decide(st: &mut IdleState, idle: u64, cfg: &ScreenConfig, minute: u64, fullscreen: bool,
              saver_now: bool, lock_running: bool) -> Vec<Act> {
    let mut acts = Vec::new();
    // pokret miša / taster: brojač je krenuo iz početka
    if idle + 50 < st.last_idle {
        if st.saver_running { acts.push(Act::StopSaver); st.saver_running = false; }
        st.saver_done = false;
        st.locked = false;
    }
    st.last_idle = idle;
    if saver_now && !st.saver_running && !cfg.saver_command.trim().is_empty() {
        acts.push(Act::StartSaver);
        st.saver_running = true;
        st.saver_done = true;
        return acts;
    }
    // video/igra preko celog ekrana: ništa se ne gasi (čuvar koji sam radi preko celog ekrana se ne računa)
    if fullscreen && cfg.inhibit_fullscreen && !st.saver_running {
        acts.push(Act::Reset);
        st.last_idle = 0;
        return acts;
    }
    let due = |m: u32| m > 0 && idle >= m as u64 * minute;
    if due(cfg.saver_after) && !cfg.saver_command.trim().is_empty() && !st.saver_running && !st.saver_done
        && !lock_running
    {
        acts.push(Act::StartSaver);
        st.saver_running = true;
        st.saver_done = true;
    }
    if due(cfg.lock_after) && !st.locked && !lock_running {
        acts.push(Act::Lock);
        st.locked = true;
    }
    acts
}

// ── Nit ────────────────────────────────────────────────────────────────────────

fn lock_running() -> bool {
    Command::new("pgrep").args(["-x", "wavewm-lock"]).stdout(std::process::Stdio::null())
        .status().map(|s| s.success()).unwrap_or(false)
}

fn start_saver(cmd: &str) -> Option<Child> {
    use std::os::unix::process::CommandExt;
    log::info!("Screensaver: {cmd}");
    // svoja grupa procesa: gasi se ceo (i ono što pokrene)
    match Command::new("sh").arg("-c").arg(format!("exec {cmd}")).process_group(0).spawn() {
        Ok(c) => Some(c),
        Err(e) => { log::warn!("Screensaver not started: {e}"); None }
    }
}

fn stop_saver(child: &mut Option<Child>) {
    if let Some(mut c) = child.take() {
        let pg = c.id() as i32;
        unsafe { libc::kill(-pg, libc::SIGTERM); }
        // ne čeka se dugo: tvrdoglav čuvar dobija SIGKILL
        for _ in 0..20 {
            if matches!(c.try_wait(), Ok(Some(_))) { return; }
            std::thread::sleep(Duration::from_millis(50));
        }
        unsafe { libc::kill(-pg, libc::SIGKILL); }
        let _ = c.wait();
    }
}

fn idle_loop() {
    let (conn, screen_num) = match x11rb::connect(None) {
        Ok(c) => c,
        Err(e) => { log::warn!("Idle: no X connection: {e}"); return; }
    };
    let root = conn.setup().roots[screen_num].root;
    if conn.extension_information(x11rb::protocol::screensaver::X11_EXTENSION_NAME).ok().flatten().is_none() {
        log::warn!("The X server lacks MIT-SCREEN-SAVER — idle lock and screensaver do not work");
        return;
    }
    let minute = minute_ms();
    let poll = Duration::from_millis((minute / 12).clamp(200, 5000));
    let mut st = IdleState::default();
    let mut child: Option<Child> = None;
    loop {
        std::thread::sleep(poll);
        let Some(cfg) = CONFIG.lock().ok().and_then(|c| c.clone()) else { continue };
        let idle = match conn.screensaver_query_info(root).map_err(anyhow::Error::from)
            .and_then(|c| c.reply().map_err(anyhow::Error::from)) {
            Ok(r) => r.ms_since_user_input as u64,
            Err(e) => { log::warn!("Idle: X connection lost ({e}) — thread stops"); stop_saver(&mut child); return; }
        };
        // čuvar se sam ugasio (neki izlaze na pokret miša)
        if let Some(c) = child.as_mut() {
            if matches!(c.try_wait(), Ok(Some(_))) { child = None; st.saver_running = false; }
        }
        let wants_lock = cfg.lock_after > 0 && idle >= cfg.lock_after as u64 * minute;
        let lock = (wants_lock || st.saver_running) && lock_running();
        let acts = decide(&mut st, idle, &cfg, minute, FULLSCREEN.load(Ordering::Relaxed),
                          SAVER_NOW.swap(false, Ordering::SeqCst), lock);
        for a in acts {
            match a {
                Act::StopSaver => stop_saver(&mut child),
                Act::Reset => { let _ = conn.force_screen_saver(ScreenSaver::RESET); let _ = conn.flush(); }
                Act::StartSaver => {
                    child = start_saver(cfg.saver_command.trim());
                    if child.is_none() { st.saver_running = false; }
                }
                Act::Lock => {
                    log::info!("Locking after {} min of inactivity", cfg.lock_after);
                    let _ = crate::autostart::spawn_shell(&crate::runner::lock_command());
                }
            }
        }
    }
}

// ── Komandna linija ────────────────────────────────────────────────────────────

pub fn cli(args: &[String]) -> i32 {
    match args.first().map(String::as_str) {
        Some("blank") => match blank_now() {
            Ok(()) => 0,
            Err(e) => { eprintln!("wavewm: {e:#}"); 1 }
        },
        Some("saver") => { crate::signals::poke_now("_WAVEWM_SAVER_NOW"); 0 }
        Some("status") => {
            let cfg = wm_config::Appearance::load_from(&wm_config::Appearance::path()).screen;
            let idle = x11rb::connect(None).ok().and_then(|(c, n)| {
                let root = c.setup().roots[n].root;
                c.screensaver_query_info(root).ok()?.reply().ok().map(|r| r.ms_since_user_input)
            });
            let m = |v: u32| if v == 0 { "never".to_string() } else { format!("{v} min") };
            println!("blank:        {}", m(cfg.blank_after));
            println!("lock:         {}", m(cfg.lock_after));
            println!("screensaver:  {} {}", m(cfg.saver_after),
                if cfg.saver_command.trim().is_empty() { "(not set)".to_string() } else { format!("({})", cfg.saver_command.trim()) });
            println!("fullscreen:   {}", if cfg.inhibit_fullscreen { "keeps the screen on" } else { "no effect" });
            match idle { Some(ms) => println!("idle:         {} s", ms / 1000), None => println!("idle:         ? (no X server)") }
            0
        }
        _ => {
            eprintln!("wavewm --screen blank     blank the screen now\nwavewm --screen saver     start the screensaver (test)\nwavewm --screen status    settings and how long there has been no input");
            2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(saver: u32, lock: u32) -> ScreenConfig {
        ScreenConfig { saver_after: saver, lock_after: lock, saver_command: "cuvar".into(), ..Default::default() }
    }

    #[test]
    fn server_seconds_cap() {
        assert_eq!(server_seconds(10, 60_000), 600);
        assert_eq!(server_seconds(0, 60_000), 0);
        assert_eq!(server_seconds(100_000, 60_000), u16::MAX);
        assert_eq!(server_seconds(3, 1000), 3);
    }

    #[test]
    fn saver_then_lock_and_stop_on_input() {
        let c = cfg(5, 10);
        let m = 1000;
        let mut st = IdleState::default();
        assert!(decide(&mut st, 1000, &c, m, false, false, false).is_empty());
        assert_eq!(decide(&mut st, 5200, &c, m, false, false, false), [Act::StartSaver]);
        assert!(decide(&mut st, 6000, &c, m, false, false, false).is_empty());          // već radi
        assert_eq!(decide(&mut st, 10_100, &c, m, false, false, false), [Act::Lock]);
        assert!(decide(&mut st, 12_000, &c, m, false, false, true).is_empty());         // zaključano: jednom
        // pokret: čuvar se gasi, sledeći period kreće iz početka
        assert_eq!(decide(&mut st, 100, &c, m, false, false, true), [Act::StopSaver]);
        assert!(decide(&mut st, 4000, &c, m, false, false, true).is_empty());
        // čuvar se ne pokreće preko zaključanog ekrana
        assert!(decide(&mut st, 6000, &c, m, false, false, true).is_empty());
        assert_eq!(decide(&mut st, 50, &c, m, false, false, false), []);
        assert_eq!(decide(&mut st, 5100, &c, m, false, false, false), [Act::StartSaver]);
    }

    #[test]
    fn fullscreen_inhibits_everything_but_not_own_saver() {
        let c = cfg(1, 2);
        let mut st = IdleState::default();
        assert_eq!(decide(&mut st, 5000, &c, 1000, true, false, false), [Act::Reset]);
        assert_eq!(st.last_idle, 0);
        // isključeno u postavkama: video ne sprečava
        let mut c2 = c.clone();
        c2.inhibit_fullscreen = false;
        let mut st2 = IdleState::default();
        assert_eq!(decide(&mut st2, 2500, &c2, 1000, true, false, false), [Act::StartSaver, Act::Lock]);
        // čuvar je sam preko celog ekrana: ne resetuje (inače bi se odmah ugasio)
        let mut st3 = IdleState::default();
        assert_eq!(decide(&mut st3, 1500, &c, 1000, false, false, false), [Act::StartSaver]);
        assert!(decide(&mut st3, 1700, &c, 1000, true, false, false).is_empty());
    }

    #[test]
    fn disabled_and_try_now() {
        let mut c = cfg(0, 0);
        let mut st = IdleState::default();
        assert!(decide(&mut st, 10_000_000, &c, 1000, false, false, false).is_empty());
        // „Probaj“ iz postavki: odmah, i gasi se na pokret
        assert_eq!(decide(&mut st, 300, &c, 1000, false, true, false), [Act::StartSaver]);
        assert!(decide(&mut st, 800, &c, 1000, false, false, false).is_empty());
        assert_eq!(decide(&mut st, 10, &c, 1000, false, false, false), [Act::StopSaver]);
        // bez komande nema čuvara
        c.saver_command = "  ".into();
        c.saver_after = 1;
        let mut st = IdleState::default();
        assert!(decide(&mut st, 5000, &c, 1000, false, true, false).is_empty());
    }
}
