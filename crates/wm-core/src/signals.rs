// crates/wm-core/src/signals.rs

//! Signali operativnog sistema: SIGHUP = reload, SIGTERM/SIGINT = čist izlaz.
//!
//! Glavna petlja blokira u `wait_for_event`, pa signal ne može da je „probudi“ direktno.
//! Zato posebna nit sa sopstvenom X vezom postavlja svojstvo na rootu (`_WAVEWM_RELOAD` odnosno
//! `_WAVEWM_QUIT`), a WM na to reaguje kao na svaki drugi događaj. Isti put koristi i aplikacija
//! za postavke, tako da postoji samo jedan način da se reload pokrene.

use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
use signal_hook::iterator::Signals;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt, PropMode};
use x11rb::wrapper::ConnectionExt as _;

/// Koje svojstvo na rootu odgovara signalu (None = signal se ignoriše).
fn property_for(signal: i32) -> Option<&'static str> {
    match signal {
        SIGHUP => Some("_WAVEWM_RELOAD"),
        SIGTERM | SIGINT => Some("_WAVEWM_QUIT"),
        _ => None,
    }
}

static POKES: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1000);

/// Promijeni svojstvo na rootu (svaki put drugom vrijednošću, pa uvijek stiže `PropertyNotify`).
/// `.check()` čeka da server obradi zahtjev prije zatvaranja veze.
fn poke(name: &str, sig: i32) {
    let Ok((conn, screen_num)) = x11rb::connect(None) else {
        log::warn!("{name}: no connection to the X server");
        return;
    };
    let root = conn.setup().roots[screen_num].root;
    let atom = match conn.intern_atom(false, name.as_bytes()).map_err(anyhow::Error::from)
        .and_then(|c| c.reply().map_err(anyhow::Error::from)) {
        Ok(r) => r.atom,
        Err(e) => { log::warn!("{name} ({sig}): intern_atom failed: {e}"); return }
    };
    let value = POKES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let res = conn.change_property32(PropMode::REPLACE, root, atom, AtomEnum::CARDINAL, &[value])
        .map_err(anyhow::Error::from)
        .and_then(|c| c.check().map_err(anyhow::Error::from));
    if let Err(e) = res {
        log::warn!("{name} ({sig}): property not set: {e}");
    }
}

/// Promeni svojstvo na rootu odmah (komandna linija: `wavewm --wallpaper next`).
pub fn poke_now(name: &str) { poke(name, 0) }

/// Probudi glavnu petlju WM-a za `delay` (npr. provjera da li je program odgovorio na ping).
pub fn poke_after(delay: std::time::Duration, name: &'static str) {
    let _ = std::thread::Builder::new().name("timer".into()).spawn(move || {
        std::thread::sleep(delay);
        poke(name, 0);
    });
}

/// Pokreni nit koja prevodi signale u promene svojstava. Poziva se kad je WM već preuzeo root.
pub fn spawn() {
    let mut signals = match Signals::new([SIGHUP, SIGTERM, SIGINT]) {
        Ok(s) => s,
        Err(e) => {
            log::warn!("Signals not registered: {e}");
            return;
        }
    };
    let spawned = std::thread::Builder::new().name("signals".into()).spawn(move || {
        for sig in signals.forever() {
            let Some(name) = property_for(sig) else { continue };
            log::info!("Received signal {sig} → {name}");
            poke(name, sig);
        }
    });
    if let Err(e) = spawned {
        log::warn!("Signal thread not started: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signals_map_to_root_properties() {
        assert_eq!(property_for(SIGHUP), Some("_WAVEWM_RELOAD"));
        assert_eq!(property_for(SIGTERM), Some("_WAVEWM_QUIT"));
        assert_eq!(property_for(SIGINT), Some("_WAVEWM_QUIT"));
        assert_eq!(property_for(0), None);
    }
}
