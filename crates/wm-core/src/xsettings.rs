// crates/wm-core/src/xsettings.rs

//! xsettings.rs — XSETTINGS manager: WM objavljuje font, DPI, kursor i ikonice kao
//! `_XSETTINGS_SETTINGS`, pa GTK programi (i svi koji slušaju XSETTINGS) prate promjene
//! uživo, bez restarta i bez `xsettingsd`/`gnome-settings-daemon`.
//!
//! Serijalizacija je čista funkcija (testira se bez X servera).

use x11rb::connection::Connection;
use x11rb::protocol::xproto::*;
use x11rb::wrapper::ConnectionExt as _;
use x11rb::CURRENT_TIME;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Int(i32),
    Str(String),
}

fn pad4(n: usize) -> usize { (4 - n % 4) % 4 }

/// Pretvara GTK `settings.ini` parove (vidi `appearance::gtk_settings_pairs`) u XSETTINGS imena.
pub fn from_gtk_pairs(pairs: &[(&'static str, String)]) -> Vec<(String, Value)> {
    let mut out: Vec<(String, Value)> = Vec::new();
    for (key, val) in pairs {
        let int = || val.parse::<i32>().ok().map(Value::Int);
        let s = || Some(Value::Str(val.clone()));
        let (name, value) = match *key {
            "gtk-font-name"          => ("Gtk/FontName", s()),
            "gtk-cursor-theme-name"  => ("Gtk/CursorThemeName", s()),
            "gtk-cursor-theme-size"  => ("Gtk/CursorThemeSize", int()),
            "gtk-icon-theme-name"    => ("Net/IconThemeName", s()),
            "gtk-xft-antialias"      => ("Xft/Antialias", int()),
            "gtk-xft-hinting"        => ("Xft/Hinting", int()),
            "gtk-xft-hintstyle"      => ("Xft/HintStyle", s()),
            "gtk-xft-rgba"           => ("Xft/RGBA", s()),
            "gtk-xft-dpi"            => ("Xft/DPI", int()),
            _ => continue,
        };
        if let Some(v) = value {
            out.push((name.to_string(), v));
        }
    }
    out
}

/// Binarni zapis svojstva `_XSETTINGS_SETTINGS` (byte order = host).
pub fn serialize(settings: &[(String, Value)], serial: u32) -> Vec<u8> {
    let mut sorted: Vec<&(String, Value)> = settings.iter().collect();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    let little = cfg!(target_endian = "little");
    let u16b = |v: u16| if little { v.to_le_bytes() } else { v.to_be_bytes() };
    let u32b = |v: u32| if little { v.to_le_bytes() } else { v.to_be_bytes() };

    let mut out = vec![if little { 0u8 } else { 1u8 }, 0, 0, 0];
    out.extend(u32b(serial));
    out.extend(u32b(sorted.len() as u32));
    for (name, value) in sorted {
        out.push(match value { Value::Int(_) => 0, Value::Str(_) => 1 });
        out.push(0);
        out.extend(u16b(name.len() as u16));
        out.extend(name.as_bytes());
        out.extend(std::iter::repeat_n(0, pad4(name.len())));
        out.extend(u32b(serial));                       // last-change-serial
        match value {
            Value::Int(i) => out.extend(u32b(*i as u32)),
            Value::Str(s) => {
                out.extend(u32b(s.len() as u32));
                out.extend(s.as_bytes());
                out.extend(std::iter::repeat_n(0, pad4(s.len())));
            }
        }
    }
    out
}

/// Vlasnik selekcije `_XSETTINGS_S<ekran>`.
pub struct XSettings {
    window: Window,
    prop:   Atom,
    serial: u32,
    last:   Vec<(String, Value)>,
}

impl XSettings {
    /// Preuzmi selekciju. `None` ako je već ima drugi manager (npr. xsettingsd).
    pub fn acquire<C: Connection>(conn: &C, screen_num: usize) -> Option<Self> {
        let root = conn.setup().roots[screen_num].root;
        let sel = conn.intern_atom(false, format!("_XSETTINGS_S{}", screen_num).as_bytes()).ok()?.reply().ok()?.atom;
        let prop = conn.intern_atom(false, b"_XSETTINGS_SETTINGS").ok()?.reply().ok()?.atom;
        let manager = conn.intern_atom(false, b"MANAGER").ok()?.reply().ok()?.atom;

        if conn.get_selection_owner(sel).ok()?.reply().ok()?.owner != x11rb::NONE {
            log::info!("XSETTINGS: another program already owns the selection — not taking it");
            return None;
        }
        let window = conn.generate_id().ok()?;
        conn.create_window(0, window, root, -10, -10, 1, 1, 0, WindowClass::INPUT_ONLY, 0,
            &CreateWindowAux::new().event_mask(EventMask::PROPERTY_CHANGE)).ok()?;
        conn.set_selection_owner(window, sel, CURRENT_TIME).ok()?;
        if conn.get_selection_owner(sel).ok()?.reply().ok()?.owner != window {
            let _ = conn.destroy_window(window);
            return None;
        }
        // obavijesti programe da manager postoji
        let ev = ClientMessageEvent::new(32, root, manager, [CURRENT_TIME, sel, window, 0, 0]);
        let _ = conn.send_event(false, root, EventMask::STRUCTURE_NOTIFY, ev);
        let _ = conn.flush();
        log::info!("XSETTINGS manager active");
        Some(Self { window, prop, serial: 0, last: Vec::new() })
    }

    /// Objavi nove vrijednosti (ništa se ne šalje ako se nisu promijenile).
    pub fn update<C: Connection>(&mut self, conn: &C, settings: Vec<(String, Value)>) {
        if settings == self.last && self.serial > 0 {
            return;
        }
        self.serial += 1;
        let data = serialize(&settings, self.serial);
        let _ = conn.change_property8(PropMode::REPLACE, self.window, self.prop, self.prop, &data);
        let _ = conn.flush();
        self.last = settings;
    }

    pub fn owns(&self, window: Window) -> bool { self.window == window }

    /// Otpusti selekciju (isključeno u postavkama).
    pub fn release<C: Connection>(self, conn: &C) {
        let _ = conn.destroy_window(self.window);
        let _ = conn.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Minimalni parser po specifikaciji, da test provjeri stvarni raspored bajtova.
    fn parse(d: &[u8]) -> (u32, Vec<(String, Value, u32)>) {
        let le = d[0] == 0;
        let u32r = |o: usize| { let b = [d[o], d[o+1], d[o+2], d[o+3]]; if le { u32::from_le_bytes(b) } else { u32::from_be_bytes(b) } };
        let u16r = |o: usize| { let b = [d[o], d[o+1]]; if le { u16::from_le_bytes(b) } else { u16::from_be_bytes(b) } };
        let serial = u32r(4);
        let n = u32r(8);
        let mut o = 12;
        let mut v = Vec::new();
        for _ in 0..n {
            let ty = d[o];
            let nl = u16r(o + 2) as usize;
            o += 4;
            let name = String::from_utf8(d[o..o + nl].to_vec()).unwrap();
            o += nl + pad4(nl);
            let chg = u32r(o); o += 4;
            let val = if ty == 0 {
                let i = u32r(o) as i32; o += 4; Value::Int(i)
            } else {
                let l = u32r(o) as usize; o += 4;
                let s = String::from_utf8(d[o..o + l].to_vec()).unwrap();
                o += l + pad4(l); Value::Str(s)
            };
            v.push((name, val, chg));
        }
        assert_eq!(o, d.len(), "višak/manjak bajtova");
        (serial, v)
    }

    #[test]
    fn serialize_roundtrip_sorted_and_aligned() {
        let s = vec![
            ("Xft/DPI".to_string(), Value::Int(96 * 1024)),
            ("Gtk/FontName".to_string(), Value::Str("Inter 10".into())),
            ("Net/IconThemeName".to_string(), Value::Str("Papirus".into())),   // 7 znakova: traži padding
            ("A".to_string(), Value::Int(-1)),
        ];
        let d = serialize(&s, 7);
        assert_eq!(d.len() % 4, 0);
        let (serial, got) = parse(&d);
        assert_eq!(serial, 7);
        let names: Vec<&str> = got.iter().map(|g| g.0.as_str()).collect();
        assert_eq!(names, vec!["A", "Gtk/FontName", "Net/IconThemeName", "Xft/DPI"]);
        assert_eq!(got[0].1, Value::Int(-1));
        assert_eq!(got[1].1, Value::Str("Inter 10".into()));
        assert_eq!(got[2].1, Value::Str("Papirus".into()));
        assert_eq!(got[3].1, Value::Int(96 * 1024));
        assert!(got.iter().all(|g| g.2 == 7));
    }

    #[test]
    fn empty_settings_is_header_only() {
        assert_eq!(serialize(&[], 1).len(), 12);
    }

    #[test]
    fn gtk_pairs_map_to_xsettings_names() {
        let pairs = vec![
            ("gtk-font-name", "Inter 10".to_string()),
            ("gtk-cursor-theme-size", "24".to_string()),
            ("gtk-xft-dpi", "98304".to_string()),
            ("gtk-xft-hintstyle", "hintslight".to_string()),
            ("gtk-cursor-theme-size", "nije broj".to_string()),
            ("gtk-nepoznato", "x".to_string()),
        ];
        let m = from_gtk_pairs(&pairs);
        assert!(m.contains(&("Gtk/FontName".into(), Value::Str("Inter 10".into()))));
        assert!(m.contains(&("Gtk/CursorThemeSize".into(), Value::Int(24))));
        assert!(m.contains(&("Xft/DPI".into(), Value::Int(98304))));
        assert!(m.contains(&("Xft/HintStyle".into(), Value::Str("hintslight".into()))));
        assert_eq!(m.len(), 4);        // neispravan broj i nepoznat ključ se preskaču
    }
}
