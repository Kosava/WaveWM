//! `org.freedesktop.ScreenSaver`: programi koji puštaju video (Firefox, Chromium, VLC, Kodi…) traže da se ekran
//! ne gasi (`Inhibit`) i javljaju kad prestanu (`UnInhibit`). Dok ima bar jednog takvog zahteva, ovde se na svakih
//! 30 s resetuje brojač neaktivnosti X servera (`ForceScreenSaver(Reset)`, kao mpv) — isti brojač gledaju i gašenje
//! ekrana (DPMS) i WM-ova nit za zaključavanje/čuvar ekrana (`crates/wm-core/src/screen.rs`).
//! Zahtev programa koji je nestao bez `UnInhibit` (pad) se briše sam.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ConnectionExt as _, ScreenSaver as XSaver};

pub const NAME: &str = "org.freedesktop.ScreenSaver";
/// Firefox i Chromium zovu `/org/freedesktop/ScreenSaver`, stariji KDE programi `/ScreenSaver`.
pub const PATHS: [&str; 2] = ["/org/freedesktop/ScreenSaver", "/ScreenSaver"];

#[derive(Debug, Clone, PartialEq)]
pub struct Entry { pub sender: String, pub app: String, pub reason: String }

#[derive(Debug, Default)]
pub struct Inhibits { next: u32, pub map: HashMap<u32, Entry> }

impl Inhibits {
    pub fn add(&mut self, e: Entry) -> u32 {
        self.next = self.next.wrapping_add(1).max(1);
        while self.map.contains_key(&self.next) { self.next = self.next.wrapping_add(1).max(1); }
        self.map.insert(self.next, e);
        self.next
    }
    /// `UnInhibit` važi samo za isti program koji je tražio (tuđi kolačić se ignoriše).
    pub fn remove(&mut self, cookie: u32, sender: &str) -> Option<Entry> {
        if self.map.get(&cookie).is_some_and(|e| e.sender == sender || sender.is_empty()) {
            self.map.remove(&cookie)
        } else {
            None
        }
    }
    /// Ukloni zahteve programa koji više nisu na D-Bus-u.
    pub fn retain_alive(&mut self, alive: impl Fn(&str) -> bool) -> usize {
        let before = self.map.len();
        self.map.retain(|_, e| alive(&e.sender));
        before - self.map.len()
    }
}

pub struct ScreenSaverIface { pub state: Arc<Mutex<Inhibits>> }

fn reset_x() {
    if let Ok((c, _)) = x11rb::connect(None) {
        let _ = c.force_screen_saver(XSaver::RESET);
        let _ = c.flush();
        let _ = c.get_input_focus().map(|r| r.reply());
    }
}

#[zbus::interface(name = "org.freedesktop.ScreenSaver")]
impl ScreenSaverIface {
    fn inhibit(&self, application_name: String, reason_for_inhibit: String,
               #[zbus(header)] hdr: zbus::message::Header<'_>) -> u32 {
        let sender = hdr.sender().map(|s| s.to_string()).unwrap_or_default();
        log::info!("Screen blanking inhibited: {application_name} ({reason_for_inhibit})");
        let cookie = self.state.lock().map(|mut s| s.add(Entry { sender, app: application_name, reason: reason_for_inhibit }))
            .unwrap_or(0);
        reset_x();
        cookie
    }

    fn un_inhibit(&self, cookie: u32, #[zbus(header)] hdr: zbus::message::Header<'_>) {
        let sender = hdr.sender().map(|s| s.to_string()).unwrap_or_default();
        if let Some(e) = self.state.lock().ok().and_then(|mut s| s.remove(cookie, &sender)) {
            log::info!("Screen blanking back to normal ({})", e.app);
        }
    }

    fn simulate_user_activity(&self) { reset_x() }
    fn get_active(&self) -> bool { false }
    fn get_active_time(&self) -> u32 { 0 }
    fn get_session_idle_time(&self) -> u32 { 0 }
    fn lock(&self) {
        let _ = std::process::Command::new("sh").args(["-c", "wavewm-lock || loginctl lock-session"]).spawn();
    }
}

/// Zauzmi `org.freedesktop.ScreenSaver` (ako ga već drži nešto drugo, npr. xfce4-power-manager, ništa se ne radi)
/// i pokreni otkucaj.
pub fn start(bus: &zbus::blocking::Connection) {
    let state = Arc::new(Mutex::new(Inhibits::default()));
    for p in PATHS {
        if let Err(e) = bus.object_server().at(p, ScreenSaverIface { state: state.clone() }) {
            log::warn!("{NAME} at {p}: {e}");
            return;
        }
    }
    use zbus::fdo::{RequestNameFlags, RequestNameReply};
    match bus.request_name_with_flags(NAME, RequestNameFlags::DoNotQueue.into()) {
        Ok(RequestNameReply::PrimaryOwner | RequestNameReply::AlreadyOwner) => {}
        _ => { log::info!("{NAME} is already owned by another program — video blanking inhibition goes through it"); return; }
    }
    let beat = std::env::var("WAVEWM_INHIBIT_HEARTBEAT_MS").ok().and_then(|v| v.parse().ok())
        .filter(|&v: &u64| v >= 100).unwrap_or(30_000);
    let bus = bus.clone();
    let _ = std::thread::Builder::new().name("inhibit".into()).spawn(move || {
        let proxy = zbus::blocking::fdo::DBusProxy::new(&bus).ok();
        loop {
            std::thread::sleep(Duration::from_millis(beat));
            let active = {
                let Ok(mut s) = state.lock() else { return };
                if let Some(p) = proxy.as_ref() {
                    let gone = s.retain_alive(|name| {
                        zbus::names::BusName::try_from(name).ok()
                            .and_then(|n| p.name_has_owner(n).ok()).unwrap_or(true)
                    });
                    if gone > 0 { log::info!("{gone} keep-screen-on request(s) from a program that went away — removed"); }
                }
                !s.map.is_empty()
            };
            if active { reset_x(); }
        }
    });
    log::info!("{NAME}: programs can ask to keep the screen on (video)");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(sender: &str) -> Entry { Entry { sender: sender.into(), app: "firefox".into(), reason: "video".into() } }

    #[test]
    fn cookies_and_owners() {
        let mut s = Inhibits::default();
        let a = s.add(e(":1.5"));
        let b = s.add(e(":1.7"));
        assert!(a != b && a != 0 && b != 0);
        assert!(s.remove(a, ":1.7").is_none(), "tuđi kolačić");
        assert!(s.remove(a, ":1.5").is_some());
        assert!(s.remove(a, ":1.5").is_none(), "već uklonjen");
        assert_eq!(s.map.len(), 1);
        // program nestao bez UnInhibit
        assert_eq!(s.retain_alive(|n| n != ":1.7"), 1);
        assert!(s.map.is_empty());
    }
}
