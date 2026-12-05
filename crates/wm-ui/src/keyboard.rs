// crates/wm-ui/src/keyboard.rs

//! Tastatura za prozore koji sami primaju tipke (runner, Alt+Tab, zaključavanje):
//! keycode → keysym uz Shift/Caps/NumLock i XKB grupu, keysym → znak (srpska latinica i ćirilica).

use x11rb::connection::Connection;
use x11rb::protocol::xproto::ConnectionExt as _;

/// Latin-2 keysymi 0x1a1…0x1ff (š ž č ć đ…) prate ISO-8859-2 od 0xa1.
const LATIN2: &str = "Ą˘Ł¤ĽŚ§¨ŠŞŤŹ\u{ad}ŽŻ°ą˛ł´ľśˇ¸šşťź˝žżŔÁÂĂÄĹĆÇČÉĘËĚÍÎĎĐŃŇÓÔŐÖ×ŘŮÚŰÜÝŢßŕáâăäĺćçčéęëěíîďđńňóôőö÷řůúűüýţ˙";
/// Ćirilica 0x6c0…0x6ff je u KOI8 redoslijedu.
const CYR_KOI8: &str = "юабцдефгхийклмнопярстужвьызшэщчъЮАБЦДЕФГХИЙКЛМНОПЯРСТУЖВЬЫЗШЭЩЧЪ";
/// Ćirilica 0x6a1…0x6bf (srpska i makedonska slova)
const CYR_EXTRA: &str = "ђѓёєѕіїјљњћќґўџ№ЂЃЁЄЅІЇЈЉЊЋЌҐЎЏ";

/// Znak koji keysym upisuje (srpska latinica i ćirilica, Latin-1, Unicode keysymi).
pub fn keysym_to_char(keysym: u32) -> Option<char> {
    match keysym {
        0x0020..=0x007e | 0x00a0..=0x00ff => char::from_u32(keysym),
        0x01a1..=0x01ff => LATIN2.chars().nth((keysym - 0x1a1) as usize),
        0x06a1..=0x06bf => CYR_EXTRA.chars().nth((keysym - 0x6a1) as usize),
        0x06c0..=0x06ff => CYR_KOI8.chars().nth((keysym - 0x6c0) as usize),
        0xff80 => Some(' '),                                   // KP_Space
        0xffaa..=0xffb9 => char::from_u32(keysym - 0xff80),    // numerički dio: * + , - . / 0-9
        0x0100_0000..=0x0110_ffff => char::from_u32(keysym - 0x0100_0000),
        _ => None,
    }
}

/// Keš tastaturnog mapiranja: jedan upit pri startu (i nakon MappingNotify) umjesto jednog
/// upita po svakom pritisku tipke.
#[derive(Debug, Clone, Default)]
pub struct KeyboardMap {
    min_keycode: u8,
    per_keycode: usize,
    keysyms:     Vec<u32>,
}

impl KeyboardMap {
    pub fn load<C: Connection>(conn: &C) -> Option<Self> {
        let setup = conn.setup();
        let min_kc = setup.min_keycode;
        let count  = setup.max_keycode - min_kc + 1;
        let m = conn.get_keyboard_mapping(min_kc, count).ok()?.reply().ok()?;
        Some(Self {
            min_keycode: min_kc,
            per_keycode: (m.keysyms_per_keycode as usize).max(1),
            keysyms:     m.keysyms,
        })
    }

    /// Keysym (kolona 0) za keycode iz KeyPress/KeyRelease događaja.
    pub fn keysym(&self, keycode: u8) -> Option<u32> {
        let idx = (keycode as usize).checked_sub(self.min_keycode as usize)?;
        self.keysyms.chunks(self.per_keycode).nth(idx)?.first().copied().filter(|&k| k != 0)
    }

    /// Keysym uz stanje modifikatora i grupu rasporeda (npr. `us,rs`): Shift, Caps Lock i
    /// XKB grupa iz bitova 13–14. Za kucanje teksta (runner); prečice koriste `keysym`.
    pub fn keysym_for(&self, keycode: u8, state: u16) -> Option<u32> {
        let idx = (keycode as usize).checked_sub(self.min_keycode as usize)?;
        let row = self.keysyms.chunks(self.per_keycode).nth(idx)?;
        let group = ((state >> 13) & 3) as usize;
        let mut base = group * 2;
        if row.get(base).copied().unwrap_or(0) == 0 {
            base = 0;                                        // raspored nema tu grupu
        }
        let lower = *row.get(base)?;
        if lower == 0 {
            return None;
        }
        let upper = row.get(base + 1).copied().filter(|&k| k != 0).unwrap_or(lower);
        let mut shifted = state & 1 != 0;
        if state & 2 != 0 {
            // Caps Lock važi samo za slova
            let is_letter = keysym_to_char(lower).zip(keysym_to_char(upper))
                .is_some_and(|(l, u)| l != u && l.is_alphabetic());
            if is_letter { shifted = !shifted; }
        }
        // numerički dio uz NumLock (Mod2) daje cifre (druga kolona)
        if state & 16 != 0 && (0xff80..=0xffbd).contains(&upper) && upper != lower {
            return Some(upper);
        }
        Some(if shifted { upper } else { lower })
    }

    /// Prvi keycode koji proizvodi dati keysym u nekoj koloni.
    pub fn keycode(&self, keysym: u32) -> Option<u8> {
        self.keysyms.chunks(self.per_keycode)
            .position(|row| row.contains(&keysym))
            .map(|i| self.min_keycode + i as u8)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyboard_map_lookups() {
        // keycodes 8.., 3 kolone: [a, A, 0], [Tab, ISO_Left_Tab, 0], [0, 0, 0]
        let k = KeyboardMap {
            min_keycode: 8, per_keycode: 3,
            keysyms: vec![0x61, 0x41, 0, 0xff09, 0xfe20, 0, 0, 0, 0],
        };
        assert_eq!(k.keysym(8), Some(0x61));
        assert_eq!(k.keysym(9), Some(0xff09));
        assert_eq!(k.keysym(10), None);          // prazan keycode
        assert_eq!(k.keysym(3), None);           // ispod min_keycode
        assert_eq!(k.keysym(200), None);         // iznad kraja
        assert_eq!(k.keycode(0xff09), Some(9));
        assert_eq!(k.keycode(0x41), Some(8));    // i druga kolona se računa
        assert_eq!(k.keycode(0x7a), None);
    }

    #[test]
    fn keysyms_give_serbian_letters() {
        assert_eq!(keysym_to_char(0x1b9), Some('š'));
        assert_eq!(keysym_to_char(0x1a9), Some('Š'));
        assert_eq!(keysym_to_char(0x1e8), Some('č'));
        assert_eq!(keysym_to_char(0x1e6), Some('ć'));
        assert_eq!(keysym_to_char(0x1f0), Some('đ'));
        assert_eq!(keysym_to_char(0x1be), Some('ž'));
        assert_eq!(keysym_to_char(0x6c1), Some('а'));
        assert_eq!(keysym_to_char(0x6a1), Some('ђ'));
        assert_eq!(keysym_to_char(0x6ab), Some('ћ'));
        assert_eq!(keysym_to_char(0x6b9), Some('Љ'));
        assert_eq!(keysym_to_char(0x6fe), Some('Ч'));
        assert_eq!(keysym_to_char(0x100_20ac), Some('€'));
        assert_eq!(keysym_to_char(0xffb5), Some('5'));
        assert_eq!(keysym_to_char(0xff0d), None);
    }

    #[test]
    fn keysym_for_uses_shift_caps_and_group() {
        // keycode 8: [a, A, а(ćir), А] ; keycode 9: [period, greater] ; keycode 10: [KP_End, KP_1]
        let k = KeyboardMap {
            min_keycode: 8, per_keycode: 4,
            keysyms: vec![0x61, 0x41, 0x6c1, 0x6e1, 0x2e, 0x3e, 0, 0, 0xff9c, 0xffb1, 0, 0],
        };
        assert_eq!(k.keysym_for(8, 0), Some(0x61));
        assert_eq!(k.keysym_for(8, 1), Some(0x41));              // Shift
        assert_eq!(k.keysym_for(8, 2), Some(0x41));              // Caps Lock
        assert_eq!(k.keysym_for(8, 3), Some(0x61));              // Caps + Shift
        assert_eq!(k.keysym_for(8, 1 << 13), Some(0x6c1));       // druga grupa (ćirilica)
        assert_eq!(k.keysym_for(9, 1 << 13), Some(0x2e));        // grupa bez tastera → prva
        assert_eq!(k.keysym_for(9, 1), Some(0x3e));              // '>'
        assert_eq!(k.keysym_for(9, 2), Some(0x2e));              // Caps ne utiče na znakove
        assert_eq!(k.keysym_for(10, 16), Some(0xffb1));          // NumLock
    }
}
