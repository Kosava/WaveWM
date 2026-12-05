// crates/wm-core/src/wm/helpers.rs

//! Pomoćne funkcije bez stanja (ne zavise od WindowManager-a).

use super::*;


/// Koji modifier (Mods::*) predstavlja tipka sa datim keysymom; 0 ako nijedan.
pub(super) fn modifier_of_keysym(keysym: u32) -> u16 {
    match keysym {
        0xffe7..=0xffea => Mods::ALT,     // Alt_L/R, Meta_L/R
        0xffeb | 0xffec                   => Mods::SUPER,   // Super_L/R
        0xffe3 | 0xffe4                   => Mods::CTRL,    // Control_L/R
        _ => 0,
    }
}

/// Pretvori X11 keysym u char za runner text input.
pub(super) fn keysym_to_char(keysym: u32) -> Option<char> {
    crate::keys::keysym_to_char(keysym)
}

/// Greške koje znače da je veza sa X serverom izgubljena (sve ostalo je greška jednog prozora).
pub(super) fn is_fatal(e: &anyhow::Error) -> bool {
    use x11rb::errors::{ConnectionError, ReplyError, ReplyOrIdError};
    e.downcast_ref::<ConnectionError>().is_some()
        || matches!(e.downcast_ref::<ReplyError>(), Some(ReplyError::ConnectionError(_)))
        || matches!(e.downcast_ref::<ReplyOrIdError>(), Some(ReplyOrIdError::ConnectionError(_)))
}

pub(super) fn color_to_pixel(c: &wm_theme::Rgb) -> u32 {
    ((c.r as u32) << 16) | ((c.g as u32) << 8) | (c.b as u32)
}

/// Piksel za okvir dubine `depth`: 32-bitni (ARGB) okvir treba i neprozirni alfa bajt,
/// inače bi uz kompozitor rub i titlebar bili providni.
pub(super) fn frame_pixel(c: &wm_theme::Rgb, depth: u8) -> u32 {
    if depth == 32 { 0xff00_0000 | color_to_pixel(c) } else { color_to_pixel(c) }
}

pub(super) fn read_title<C: Connection>(conn: &C, atoms: &Atoms, wid: Window) -> Option<String> {
    let prop = conn.get_property(false, wid, atoms._NET_WM_NAME, atoms.UTF8_STRING, 0, 256)
        .ok()?.reply().ok()?;
    if !prop.value.is_empty() {
        return Some(clean_title(&prop.value));
    }
    let prop = conn.get_property(false, wid, AtomEnum::WM_NAME, AtomEnum::STRING, 0, 256)
        .ok()?.reply().ok()?;
    Some(clean_title(&prop.value))
}

/// Naslov kako ga program pošalje → tekst za crtanje: do prvog NUL-a (kao C string; neki programi
/// dodaju "\0" na kraj), bez ostalih kontrolnih znakova. GLib/Pango ne prima NUL — takav naslov je
/// ranije pri svakoj promeni izazivao paniku i posle 100 njih gasio WM (audit 0.3, B1).
/// Lossy UTF-8: naslov presečen usred znaka se ne gubi ceo.
pub(super) fn clean_title(raw: &[u8]) -> String {
    let raw = raw.split(|&b| b == 0).next().unwrap_or(&[]);
    String::from_utf8_lossy(raw).chars().map(|c| if c == '\t' { ' ' } else { c }).filter(|c| !c.is_control()).collect()
}

pub(super) fn read_wm_class<C: Connection>(conn: &C, wid: Window) -> Option<String> {
    let prop = conn.get_property(
        false, wid, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 256,
    ).ok()?.reply().ok()?;
    let s = String::from_utf8_lossy(&prop.value);
    Some(s.split('\0').next().unwrap_or("").to_string())
}

/// `WM_CLASS` kao (instanca, klasa); prazni nizovi ako ga prozor nema.
pub(super) fn read_wm_class_pair<C: Connection>(conn: &C, wid: Window) -> (String, String) {
    let Some(prop) = conn.get_property(false, wid, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 256)
        .ok().and_then(|c| c.reply().ok()) else { return (String::new(), String::new()) };
    let s = String::from_utf8_lossy(&prop.value).into_owned();
    let mut it = s.split('\0');
    (it.next().unwrap_or("").to_string(), it.next().unwrap_or("").to_string())
}

pub(super) fn send_client_message<C: Connection>(
    conn: &C, wid: Window, msg_type: u32, data: &[u32; 5],
) -> anyhow::Result<()> {
    let event = ClientMessageEvent::new(32, wid, msg_type, *data);
    conn.send_event(false, wid, EventMask::NO_EVENT, event)
        .map_err(anyhow::Error::from)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn titles_lose_nul_and_control_characters() {
        assert_eq!(super::clean_title(b"Dokument\0smece"), "Dokument");
        assert_eq!(super::clean_title(b"a\x1b[31mb\x07\tc"), "a[31mb c");
        assert_eq!(super::clean_title(b"\xc5\xa0uma \xff"), "\u{160}uma \u{fffd}");
        assert_eq!(super::clean_title(b"\0"), "");
    }

    use super::*;

    #[test]
    fn modifier_keysyms_map_to_masks() {
        assert_eq!(modifier_of_keysym(0xffe9), Mods::ALT);
        assert_eq!(modifier_of_keysym(0xffea), Mods::ALT);
        assert_eq!(modifier_of_keysym(0xffeb), Mods::SUPER);
        assert_eq!(modifier_of_keysym(0xffe3), Mods::CTRL);
        assert_eq!(modifier_of_keysym(0xff09), 0); // Tab
        assert_eq!(modifier_of_keysym(0xffe1), 0); // Shift_L ne zatvara switcher
    }
}
