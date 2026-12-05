// crates/wm-core/src/ctl.rs

//! `wavewm --ctl <akcija> <prozor>`: šalje EWMH poruku koja upravlja prozorom (koristi je meni
//! desnog klika na titlebar). Ne treba nikakav poseban kanal prema WM-u: sve su standardne
//! `ClientMessage` poruke na root prozoru.

use x11rb::connection::Connection;
use x11rb::protocol::xproto::*;

/// Naziv atoma poruke i njeni podaci za akciju; `atom` pretvara ime u X atom.
/// Akcije: `minimize`, `maximize` (prebaci), `above` (prebaci), `sticky` (prebaci), `close`,
/// `desktop` (argument = radni prostor od 1).
pub fn message(action: &str, arg: Option<u32>, atom: &dyn Fn(&str) -> u32) -> Option<(&'static str, [u32; 5])> {
    Some(match action {
        "minimize" => ("WM_CHANGE_STATE", [3, 0, 0, 0, 0]),
        "maximize" => ("_NET_WM_STATE", [2, atom("_NET_WM_STATE_MAXIMIZED_VERT"), atom("_NET_WM_STATE_MAXIMIZED_HORZ"), 1, 0]),
        "above"    => ("_NET_WM_STATE", [2, atom("_NET_WM_STATE_ABOVE"), 0, 1, 0]),
        "sticky"   => ("_NET_WM_STATE", [2, atom("_NET_WM_STATE_STICKY"), 0, 1, 0]),
        "close"    => ("_NET_CLOSE_WINDOW", [0, 1, 0, 0, 0]),
        // kao klik u panelu (izvor 2): vraća i minimizovan prozor, prebacuje radni prostor
        "activate" => ("_NET_ACTIVE_WINDOW", [2, 0, 0, 0, 0]),
        "desktop"  => ("_NET_WM_DESKTOP", [arg?.checked_sub(1)?, 1, 0, 0, 0]),
        _ => return None,
    })
}

/// Izvrši `--ctl`; vraća izlazni kod procesa.
pub fn run(args: &[String]) -> i32 {
    let usage = "upotreba: wavewm --ctl <minimize|maximize|above|sticky|close|activate|desktop N> <id prozora>";
    let (action, rest) = match args.split_first() { Some(x) => x, None => { eprintln!("{usage}"); return 2; } };
    let (arg, wid) = match (action.as_str(), rest) {
        ("desktop", [n, w]) => (n.parse::<u32>().ok(), w),
        (_, [w]) => (None, w),
        _ => { eprintln!("{usage}"); return 2; }
    };
    let wid = match parse_id(wid) { Some(w) => w, None => { eprintln!("neispravan id prozora: {wid}"); return 2; } };
    let (conn, screen) = match x11rb::connect(None) {
        Ok(c) => c,
        Err(e) => { eprintln!("wavewm --ctl: no X server: {e}"); return 1; }
    };
    let intern = |name: &str| -> u32 {
        conn.intern_atom(false, name.as_bytes()).ok().and_then(|c| c.reply().ok()).map_or(0, |r| r.atom)
    };
    let Some((msg_atom, data)) = message(action, arg, &intern) else {
        eprintln!("{usage}"); return 2;
    };
    let event = ClientMessageEvent::new(32, wid, intern(msg_atom), data);
    let root = conn.setup().roots[screen].root;
    let sent = conn.send_event(false, root,
        EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY, event).is_ok();
    // Povratni upit: poruka je sigurno obrađena na serveru prije nego što se veza zatvori
    let synced = conn.get_input_focus().ok().and_then(|c| c.reply().ok()).is_some();
    if sent && synced { 0 } else { 1 }
}

/// Id prozora: decimalno ili `0x…`.
fn parse_id(s: &str) -> Option<u32> {
    match s.strip_prefix("0x") {
        Some(h) => u32::from_str_radix(h, 16).ok(),
        None => s.parse().ok(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake(name: &str) -> u32 { name.len() as u32 }

    #[test]
    fn builds_messages() {
        assert_eq!(message("minimize", None, &fake), Some(("WM_CHANGE_STATE", [3, 0, 0, 0, 0])));
        assert_eq!(message("close", None, &fake), Some(("_NET_CLOSE_WINDOW", [0, 1, 0, 0, 0])));
        assert_eq!(message("activate", None, &fake), Some(("_NET_ACTIVE_WINDOW", [2, 0, 0, 0, 0])));
        let (a, d) = message("above", None, &fake).unwrap();
        assert_eq!((a, d[0], d[1]), ("_NET_WM_STATE", 2, fake("_NET_WM_STATE_ABOVE")));
        assert_eq!(message("desktop", Some(3), &fake), Some(("_NET_WM_DESKTOP", [2, 1, 0, 0, 0])));
        assert_eq!(message("desktop", Some(0), &fake), None);   // radni prostori se broje od 1
        assert_eq!(message("desktop", None, &fake), None);
        assert_eq!(message("nepoznato", None, &fake), None);
    }

    #[test]
    fn parses_window_ids() {
        assert_eq!(parse_id("0x400006"), Some(0x400006));
        assert_eq!(parse_id("4194310"), Some(4194310));
        assert_eq!(parse_id("xyz"), None);
    }
}
