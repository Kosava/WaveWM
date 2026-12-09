// crates/wm-core/src/ewmh.rs

//! ewmh.rs — Extended Window Manager Hints.
//!
//! Ovo je ugovor između WM-a i panela (WavePanel i bilo koji drugi EWMH panel):
//! WM objavljuje stanje na root prozoru i na klijentima, a panel šalje
//! komande kao ClientMessage događaje (vidi `WindowManager::on_client_message`).

use x11rb::atom_manager;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::*;

atom_manager! {
    pub Atoms: AtomsCookie {
        _NET_SUPPORTED,
        _NET_CLIENT_LIST,
        _NET_CLIENT_LIST_STACKING,
        _NET_NUMBER_OF_DESKTOPS,
        _NET_DESKTOP_NAMES,
        _NET_CURRENT_DESKTOP,
        _NET_ACTIVE_WINDOW,
        _NET_SHOWING_DESKTOP,
        _NET_WORKAREA,
        _NET_CLOSE_WINDOW,
        _NET_FRAME_EXTENTS,
        _WAVEWM_RELOAD,
        _WAVEWM_WEATHER,
        _WAVEWM_OSD,
        _WAVEWM_WALLPAPER,
        _WAVEWM_WALLPAPER_SET,
        _WAVEWM_SAVER_NOW,
        _NET_WM_USER_TIME,
        _NET_WM_USER_TIME_WINDOW,
        _NET_REQUEST_FRAME_EXTENTS,
        _WAVEWM_PINGCHECK,
        _NET_DESKTOP_GEOMETRY,
        _NET_DESKTOP_VIEWPORT,
        _NET_WM_PING,
        _MOTIF_WM_HINTS,
        _NET_WM_STATE_STICKY,
        _NET_WM_STATE_SKIP_TASKBAR,
        _NET_WM_STATE_SKIP_PAGER,
        _WAVEWM_QUIT,
        _NET_WM_DESKTOP,
        _NET_WM_NAME,
        _NET_WM_STATE,
        _NET_WM_STATE_HIDDEN,
        _NET_WM_STATE_MAXIMIZED_VERT,
        _NET_WM_STATE_MAXIMIZED_HORZ,
        _NET_WM_STATE_FULLSCREEN,
        _NET_WM_STATE_ABOVE,
        _NET_WM_STATE_DEMANDS_ATTENTION,
        _NET_WM_MOVERESIZE,
        _NET_WM_STRUT,
        _NET_WM_STRUT_PARTIAL,
        _NET_WM_WINDOW_TYPE,
        _NET_WM_WINDOW_TYPE_NORMAL,
        _NET_WM_WINDOW_TYPE_DOCK,
        _NET_WM_WINDOW_TYPE_DIALOG,
        _NET_WM_WINDOW_TYPE_DESKTOP,
        _NET_WM_WINDOW_TYPE_SPLASH,
        _NET_WM_WINDOW_TYPE_TOOLTIP,
        _NET_WM_WINDOW_TYPE_NOTIFICATION,
        _NET_WM_WINDOW_TYPE_POPUP_MENU,
        _NET_WM_WINDOW_TYPE_DROPDOWN_MENU,
        _NET_WM_WINDOW_TYPE_COMBO,
        _NET_WM_WINDOW_TYPE_DND,
        _NET_SUPPORTING_WM_CHECK,
        UTF8_STRING,
        WM_PROTOCOLS,
        WM_DELETE_WINDOW,
        WM_CHANGE_STATE,
        WM_STATE,
        WM_TAKE_FOCUS,
        _NET_WM_ICON,
    }
}

/// Prostor koji dock prozor (panel) rezerviše uz ivice ekrana (`_NET_WM_STRUT[_PARTIAL]`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Strut {
    pub left:   u32,
    pub right:  u32,
    pub top:    u32,
    pub bottom: u32,
}

pub fn init<C: Connection>(
    conn: &C,
    screen: &Screen,
    atoms: &Atoms,
    workspace_names: &[String],
    workspace_count: usize,
) -> anyhow::Result<()> {
    let root = screen.root;

    // Child window za _NET_SUPPORTING_WM_CHECK
    let wm_win = conn.generate_id()?;
    conn.create_window(
        x11rb::COPY_DEPTH_FROM_PARENT,
        wm_win, root, -1, -1, 1, 1, 0,
        WindowClass::INPUT_ONLY, 0,
        &CreateWindowAux::new(),
    )?;

    // _NET_SUPPORTING_WM_CHECK
    prop32(conn, root,   atoms._NET_SUPPORTING_WM_CHECK, AtomEnum::WINDOW, &[wm_win])?;
    prop32(conn, wm_win, atoms._NET_SUPPORTING_WM_CHECK, AtomEnum::WINDOW, &[wm_win])?;

    // _NET_WM_NAME
    conn.change_property(
        PropMode::REPLACE, wm_win,
        atoms._NET_WM_NAME, atoms.UTF8_STRING,
        8, b"WaveWM".len() as u32, b"WaveWM",
    )?;

    // _NET_SUPPORTED — samo ono što WM stvarno obrađuje
    let supported: Vec<u32> = vec![
        atoms._NET_SUPPORTED,
        atoms._NET_WM_USER_TIME,
        atoms._NET_REQUEST_FRAME_EXTENTS,
        atoms._NET_CLIENT_LIST,
        atoms._NET_CLIENT_LIST_STACKING,
        atoms._NET_NUMBER_OF_DESKTOPS,
        atoms._NET_DESKTOP_NAMES,
        atoms._NET_CURRENT_DESKTOP,
        atoms._NET_ACTIVE_WINDOW,
        atoms._NET_SHOWING_DESKTOP,
        atoms._NET_WORKAREA,
        atoms._NET_CLOSE_WINDOW,
        atoms._NET_FRAME_EXTENTS,
        atoms._NET_WM_DESKTOP,
        atoms._NET_WM_NAME,
        atoms._NET_WM_STATE,
        atoms._NET_WM_STATE_HIDDEN,
        atoms._NET_WM_STATE_MAXIMIZED_VERT,
        atoms._NET_WM_STATE_MAXIMIZED_HORZ,
        atoms._NET_WM_STATE_FULLSCREEN,
        atoms._NET_WM_STATE_ABOVE,
        atoms._NET_WM_STATE_DEMANDS_ATTENTION,
        atoms._NET_WM_STATE_STICKY,
        atoms._NET_WM_STATE_SKIP_TASKBAR,
        atoms._NET_WM_STATE_SKIP_PAGER,
        atoms._NET_WM_PING,
        atoms._NET_DESKTOP_GEOMETRY,
        atoms._NET_DESKTOP_VIEWPORT,
        atoms._NET_WM_MOVERESIZE,
        atoms._NET_WM_STRUT,
        atoms._NET_WM_STRUT_PARTIAL,
        atoms._NET_SUPPORTING_WM_CHECK,
        atoms._NET_WM_WINDOW_TYPE,
        atoms._NET_WM_WINDOW_TYPE_NORMAL,
        atoms._NET_WM_WINDOW_TYPE_DOCK,
        atoms._NET_WM_WINDOW_TYPE_DIALOG,
    ];
    prop32(conn, root, atoms._NET_SUPPORTED, AtomEnum::ATOM, &supported)?;

    // Broj workspacea i trenutni
    prop32(conn, root, atoms._NET_NUMBER_OF_DESKTOPS,
        AtomEnum::CARDINAL, &[workspace_count as u32])?;
    prop32(conn, root, atoms._NET_CURRENT_DESKTOP,
        AtomEnum::CARDINAL, &[0])?;
    prop32(conn, root, atoms._NET_SHOWING_DESKTOP,
        AtomEnum::CARDINAL, &[0])?;

    // Imena workspacea
    update_desktop_names(conn, root, atoms, workspace_names)?;
    update_desktop_geometry(conn, root, atoms, screen.width_in_pixels, screen.height_in_pixels)?;

    // Prazne liste
    prop32(conn, root, atoms._NET_CLIENT_LIST, AtomEnum::WINDOW, &[])?;
    prop32(conn, root, atoms._NET_CLIENT_LIST_STACKING, AtomEnum::WINDOW, &[])?;

    // Nema aktivnog prozora
    prop32(conn, root, atoms._NET_ACTIVE_WINDOW, AtomEnum::WINDOW, &[x11rb::NONE])?;

    conn.flush()?;
    log::info!("EWMH initialized.");
    Ok(())
}

pub fn update_desktop_count<C: Connection>(
    conn: &C, root: Window, atoms: &Atoms, count: usize,
) -> anyhow::Result<()> {
    prop32(conn, root, atoms._NET_NUMBER_OF_DESKTOPS, AtomEnum::CARDINAL, &[count as u32])?;
    Ok(())
}

/// `_NET_DESKTOP_GEOMETRY` (veličina ekrana) i `_NET_DESKTOP_VIEWPORT` (uvijek 0,0: nema velikih desktopa).
pub fn update_desktop_geometry<C: Connection>(
    conn: &C, root: Window, atoms: &Atoms, w: u16, h: u16,
) -> anyhow::Result<()> {
    prop32(conn, root, atoms._NET_DESKTOP_GEOMETRY, AtomEnum::CARDINAL, &[w as u32, h as u32])?;
    prop32(conn, root, atoms._NET_DESKTOP_VIEWPORT, AtomEnum::CARDINAL, &[0, 0])?;
    Ok(())
}

/// `_NET_CLIENT_LIST_STACKING` (odozdo nagore). `_NET_CLIENT_LIST` ostaje po redoslijedu mapiranja.
pub fn update_client_stacking<C: Connection>(
    conn: &C, root: Window, atoms: &Atoms, windows: &[Window],
) -> anyhow::Result<()> {
    prop32(conn, root, atoms._NET_CLIENT_LIST_STACKING, AtomEnum::WINDOW, windows)?;
    Ok(())
}

/// Vrijednost `_NET_WM_DESKTOP` koja znači „na svim radnim prostorima“.
pub const ALL_DESKTOPS: u32 = 0xFFFF_FFFF;

pub fn set_wm_desktop_raw<C: Connection>(
    conn: &C, wid: Window, atoms: &Atoms, value: u32,
) -> anyhow::Result<()> {
    prop32(conn, wid, atoms._NET_WM_DESKTOP, AtomEnum::CARDINAL, &[value])?;
    Ok(())
}

/// Podržava li program `_NET_WM_PING` (ima ga u `WM_PROTOCOLS`).
pub fn supports_ping<C: Connection>(conn: &C, atoms: &Atoms, w: Window) -> bool {
    read_u32s(conn, w, atoms.WM_PROTOCOLS, AtomEnum::ATOM, 32).contains(&atoms._NET_WM_PING)
}

pub fn update_current_desktop<C: Connection>(
    conn: &C, root: Window, atoms: &Atoms, desktop: usize,
) -> anyhow::Result<()> {
    prop32(conn, root, atoms._NET_CURRENT_DESKTOP,
        AtomEnum::CARDINAL, &[desktop as u32])?;
    Ok(())
}

pub fn update_client_list<C: Connection>(
    conn: &C, root: Window, atoms: &Atoms, windows: &[Window],
) -> anyhow::Result<()> {
    prop32(conn, root, atoms._NET_CLIENT_LIST, AtomEnum::WINDOW, windows)?;
    prop32(conn, root, atoms._NET_CLIENT_LIST_STACKING, AtomEnum::WINDOW, windows)?;
    Ok(())
}

pub fn update_active_window<C: Connection>(
    conn: &C, root: Window, atoms: &Atoms, wid: Window,
) -> anyhow::Result<()> {
    prop32(conn, root, atoms._NET_ACTIVE_WINDOW, AtomEnum::WINDOW, &[wid])?;
    Ok(())
}

pub fn set_wm_desktop<C: Connection>(
    conn: &C, wid: Window, atoms: &Atoms, desktop: usize,
) -> anyhow::Result<()> {
    prop32(conn, wid, atoms._NET_WM_DESKTOP,
        AtomEnum::CARDINAL, &[desktop as u32])?;
    Ok(())
}

pub fn update_desktop_names<C: Connection>(
    conn: &C, root: Window, atoms: &Atoms, names: &[String],
) -> anyhow::Result<()> {
    let mut data: Vec<u8> = Vec::new();
    for name in names {
        data.extend_from_slice(name.as_bytes());
        data.push(0);
    }
    conn.change_property(
        PropMode::REPLACE, root,
        atoms._NET_DESKTOP_NAMES, atoms.UTF8_STRING,
        8, data.len() as u32, data.as_slice(),
    )?;
    Ok(())
}

/// `_NET_WORKAREA`: radna površina (ekran bez prostora koji zauzimaju docknuti paneli),
/// po jedan zapis (x, y, w, h) za svaki desktop.
pub fn update_workarea<C: Connection>(
    conn: &C, root: Window, atoms: &Atoms,
    area: (i16, i16, u16, u16), desktops: usize,
) -> anyhow::Result<()> {
    let (x, y, w, h) = area;
    let mut data = Vec::with_capacity(desktops * 4);
    for _ in 0..desktops {
        data.extend_from_slice(&[x.max(0) as u32, y.max(0) as u32, w as u32, h as u32]);
    }
    prop32(conn, root, atoms._NET_WORKAREA, AtomEnum::CARDINAL, &data)?;
    Ok(())
}

pub fn update_showing_desktop<C: Connection>(
    conn: &C, root: Window, atoms: &Atoms, on: bool,
) -> anyhow::Result<()> {
    prop32(conn, root, atoms._NET_SHOWING_DESKTOP,
        AtomEnum::CARDINAL, &[on as u32])?;
    Ok(())
}

/// Upiše `_NET_WM_STATE` na klijentu. Atomi koje WM ne vodi (SKIP_TASKBAR, ABOVE…)
/// ostaju netaknuti — njih je postavio sam program.
pub fn set_wm_state<C: Connection>(
    conn: &C, wid: Window, atoms: &Atoms,
    hidden: bool, maximized: bool, fullscreen: bool,
    above: bool, attention: bool,
    sticky: bool, skip_taskbar: bool, skip_pager: bool,
) -> anyhow::Result<()> {
    let ours = [
        atoms._NET_WM_STATE_STICKY,
        atoms._NET_WM_STATE_SKIP_TASKBAR,
        atoms._NET_WM_STATE_SKIP_PAGER,
        atoms._NET_WM_STATE_HIDDEN,
        atoms._NET_WM_STATE_MAXIMIZED_VERT,
        atoms._NET_WM_STATE_MAXIMIZED_HORZ,
        atoms._NET_WM_STATE_FULLSCREEN,
        atoms._NET_WM_STATE_ABOVE,
        atoms._NET_WM_STATE_DEMANDS_ATTENTION,
    ];
    let mut list = read_u32s(conn, wid, atoms._NET_WM_STATE, AtomEnum::ATOM, 64);
    list.retain(|a| !ours.contains(a));
    if hidden {
        list.push(atoms._NET_WM_STATE_HIDDEN);
    }
    if maximized {
        list.push(atoms._NET_WM_STATE_MAXIMIZED_VERT);
        list.push(atoms._NET_WM_STATE_MAXIMIZED_HORZ);
    }
    if fullscreen {
        list.push(atoms._NET_WM_STATE_FULLSCREEN);
    }
    if above {
        list.push(atoms._NET_WM_STATE_ABOVE);
    }
    if attention {
        list.push(atoms._NET_WM_STATE_DEMANDS_ATTENTION);
    }
    if sticky {
        list.push(atoms._NET_WM_STATE_STICKY);
    }
    if skip_taskbar {
        list.push(atoms._NET_WM_STATE_SKIP_TASKBAR);
    }
    if skip_pager {
        list.push(atoms._NET_WM_STATE_SKIP_PAGER);
    }
    prop32(conn, wid, atoms._NET_WM_STATE, AtomEnum::ATOM, &list)?;
    Ok(())
}

/// Redoslijed klijenata odozdo nagore iz djece roota (`QueryTree`) — frameovi se prevode u klijente,
/// a sve što WM ne vodi (dockovi, prozori bez okvira, naš pomoćni prozor) se izostavlja.
pub fn stacking_from_children(
    children: &[Window],
    frame_to_client: &std::collections::HashMap<Window, Window>,
) -> Vec<Window> {
    children.iter().filter_map(|c| frame_to_client.get(c).copied()).collect()
}

// ── Čitanje svojstava klijenata ───────────────────────────────────────────────

/// `_NET_WM_WINDOW_TYPE` prozora (prazno ako ga nema ili je prozor nestao).
pub fn read_window_types<C: Connection>(conn: &C, atoms: &Atoms, w: Window) -> Vec<u32> {
    read_u32s(conn, w, atoms._NET_WM_WINDOW_TYPE, AtomEnum::ATOM, 16)
}

/// Početno `_NET_WM_STATE` koje je program sam postavio prije mapiranja (npr. ABOVE).
pub fn read_initial_state<C: Connection>(conn: &C, atoms: &Atoms, w: Window) -> Vec<u32> {
    read_u32s(conn, w, atoms._NET_WM_STATE, AtomEnum::ATOM, 64)
}

/// `WM_TRANSIENT_FOR`: prozor kojem ovaj pripada (dijalog nad glavnim prozorom).
pub fn read_transient_for<C: Connection>(conn: &C, w: Window) -> Option<Window> {
    read_u32s(conn, w, u32::from(AtomEnum::WM_TRANSIENT_FOR), AtomEnum::WINDOW, 1)
        .first().copied().filter(|&p| p != 0 && p != w)
}

/// Dijalog ili sličan prozor koji se postavlja nad roditelja (centrira se).
pub fn is_dialog_type(atoms: &Atoms, types: &[u32]) -> bool {
    types.first().is_some_and(|&t| t == atoms._NET_WM_WINDOW_TYPE_DIALOG)
}

/// `_MOTIF_WM_HINTS` = [flags, functions, decorations, input_mode, status]. Program bez naslovne
/// trake (Qt `FramelessWindowHint`, Electron `frame: false`, Steam…) traži da WM ne crta svoju:
/// flag 2 (DECORATIONS) i decorations bez naslova. Bit 1 (ALL) znači „sve osim navedenog“.
pub fn motif_wants_no_title(words: &[u32]) -> bool {
    const FLAG_DECORATIONS: u32 = 1 << 1;
    const DECOR_ALL: u32 = 1 << 0;
    const DECOR_TITLE: u32 = 1 << 3;
    if words.len() < 3 || words[0] & FLAG_DECORATIONS == 0 {
        return false;
    }
    let d = words[2];
    let title = if d & DECOR_ALL != 0 { d & DECOR_TITLE == 0 } else { d & DECOR_TITLE != 0 };
    !title
}

pub fn read_undecorated<C: Connection>(conn: &C, atoms: &Atoms, w: Window) -> bool {
    motif_wants_no_title(&read_u32s(conn, w, atoms._MOTIF_WM_HINTS, atoms._MOTIF_WM_HINTS, 5))
}

/// `UrgencyHint` (bit 8) u `WM_HINTS` zastavicama.
pub fn urgency_from_words(words: &[u32]) -> bool {
    words.first().is_some_and(|f| f & (1 << 8) != 0)
}

pub fn has_urgency_hint<C: Connection>(conn: &C, w: Window) -> bool {
    urgency_from_words(&read_u32s(conn, w, u32::from(AtomEnum::WM_HINTS), AtomEnum::ANY, 9))
}

/// Prozori ovih vrsta WM ne stavlja u frame: paneli, pozadina, tooltipovi, obavještenja…
/// Po EWMH-u je prvi navedeni tip onaj koji se preferira.
pub fn is_unmanaged_type(atoms: &Atoms, types: &[u32]) -> bool {
    let unmanaged = [
        atoms._NET_WM_WINDOW_TYPE_DOCK,
        atoms._NET_WM_WINDOW_TYPE_DESKTOP,
        atoms._NET_WM_WINDOW_TYPE_SPLASH,
        atoms._NET_WM_WINDOW_TYPE_TOOLTIP,
        atoms._NET_WM_WINDOW_TYPE_NOTIFICATION,
        atoms._NET_WM_WINDOW_TYPE_POPUP_MENU,
        atoms._NET_WM_WINDOW_TYPE_DROPDOWN_MENU,
        atoms._NET_WM_WINDOW_TYPE_COMBO,
        atoms._NET_WM_WINDOW_TYPE_DND,
    ];
    types.first().is_some_and(|t| unmanaged.contains(t))
}

/// Strut dock prozora: `_NET_WM_STRUT_PARTIAL` ako ga ima, inače `_NET_WM_STRUT`.
/// Početak/kraj zauzetog dijela ivice se ne koriste — ivica se računa kao cijela zauzeta.
pub fn read_strut<C: Connection>(conn: &C, atoms: &Atoms, w: Window) -> Strut {
    let mut v = read_u32s(conn, w, atoms._NET_WM_STRUT_PARTIAL, AtomEnum::CARDINAL, 12);
    if v.len() < 4 {
        v = read_u32s(conn, w, atoms._NET_WM_STRUT, AtomEnum::CARDINAL, 4);
    }
    if v.len() >= 4 {
        Strut { left: v[0], right: v[1], top: v[2], bottom: v[3] }
    } else {
        Strut::default()
    }
}

// ── Helper ────────────────────────────────────────────────────────────────────

/// Pročitaj 32-bitno svojstvo. Greška (npr. prozor je u međuvremenu uništen) daje prazan Vec.
fn read_u32s<C: Connection>(
    conn: &C,
    window: Window,
    property: u32,
    type_: impl Into<u32>,
    max_len: u32,
) -> Vec<u32> {
    let reply = match conn.get_property(false, window, property, type_, 0, max_len) {
        Ok(cookie) => cookie.reply(),
        Err(_) => return Vec::new(),
    };
    match reply {
        Ok(r) => r.value32().map(|it| it.collect()).unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}

fn prop32<C: Connection>(
    conn: &C,
    window: Window,
    property: u32,
    type_: impl Into<u32>,
    data: &[u32],
) -> anyhow::Result<()> {
    // Pretvori &[u32] u &[u8] za change_property
    let bytes: Vec<u8> = data.iter()
        .flat_map(|v| v.to_ne_bytes())
        .collect();
    conn.change_property(
        PropMode::REPLACE,
        window,
        property,
        type_.into(),
        32,
        data.len() as u32,
        bytes.as_slice(),
    )?;
    Ok(())
}

// ── ICCCM: WM_STATE, WM_NORMAL_HINTS, fokus model; _NET_FRAME_EXTENTS ────────

/// ICCCM `WM_STATE`: 1 = Normal, 3 = Iconic (minimiziran).
pub fn set_icccm_state<C: Connection>(
    conn: &C, wid: Window, atoms: &Atoms, iconic: bool,
) -> anyhow::Result<()> {
    prop32(conn, wid, atoms.WM_STATE, atoms.WM_STATE, &[if iconic { 3 } else { 1 }, 0])
}

/// `_NET_FRAME_EXTENTS` (lijevo, desno, gore, dolje): koliko okvir dodaje oko klijenta.
pub fn set_frame_extents<C: Connection>(
    conn: &C, wid: Window, atoms: &Atoms, l: u32, r: u32, t: u32, b: u32,
) -> anyhow::Result<()> {
    prop32(conn, wid, atoms._NET_FRAME_EXTENTS, AtomEnum::CARDINAL, &[l, r, t, b])
}

/// Ograničenja veličine klijenta iz `WM_NORMAL_HINTS` (min/max veličina, koraci).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SizeHints {
    pub min:  (u16, u16),
    pub max:  (u16, u16),   // u16::MAX = bez ograničenja
    pub inc:  (u16, u16),   // 0 ili 1 = bez koraka
    pub base: (u16, u16),
    /// `win_gravity` (ICCCM): kako tumačiti položaj koji program traži; 1 = NorthWest (podrazumevano)
    pub gravity: u32,
    /// `USPosition`: položaj je izabrao korisnik (`-geometry`, Qt `move()`/`setGeometry()` pre prikaza,
    /// sačuvan položaj prozora) — poštuje se uvek.
    pub us_position: bool,
    /// `PPosition`: položaj je izabrao program — poštuje se osim (0, 0) (stari toolkiti ga postave bez razloga).
    pub p_position: bool,
}

impl Default for SizeHints {
    fn default() -> Self {
        Self { min: (0, 0), max: (u16::MAX, u16::MAX), inc: (0, 0), base: (0, 0), gravity: 1,
               us_position: false, p_position: false }
    }
}

/// Gde ide okvir kad program traži položaj `pos` za prozor, po ICCCM 4.1.2.3: tačka koju određuje
/// `win_gravity` ostaje na mestu kao da okvira nema. `before`/`after` = debljina okvira levo i desno
/// (ili gore i dole); `axis_x` bira vodoravnu ili uspravnu osu. NorthWest (podrazumevano, Qt
/// `move()`): okvir ide tačno na traženi položaj; Static: sam prozor ide tamo.
pub fn frame_pos_for_gravity(gravity: u32, pos: i32, before: i32, after: i32, axis_x: bool) -> i32 {
    // 1 NW, 2 N, 3 NE, 4 W, 5 C, 6 E, 7 SW, 8 S, 9 SE, 10 Static
    let part = match gravity {
        10 => return pos - before,
        g @ 1..=9 => if axis_x { (g - 1) % 3 } else { (g - 1) / 3 },
        _ => 0,
    };
    match part {
        0 => pos,                              // levo / gore
        1 => pos - (before + after) / 2,       // sredina
        _ => pos - (before + after),           // desno / dole
    }
}

/// Najveća širina/visina klijenta koju WM prihvata. X dozvoljava 65535, ali koordinate okvira su
/// `i16`: veći prozor bi prelio računanje okvira (u debug buildu to je pad WM-a i cijele sesije).
pub const MAX_CLIENT: u16 = 16384;

impl SizeHints {
    /// Parsira `WM_SIZE_HINTS` (18 riječi: flags, 4 zastarjela, min, max, inc, aspect, base, gravity).
    pub fn from_words(w: &[u32]) -> Self {
        const P_MIN: u32 = 1 << 4;
        const P_MAX: u32 = 1 << 5;
        const P_INC: u32 = 1 << 6;
        const P_BASE: u32 = 1 << 8;
        const P_WIN_GRAVITY: u32 = 1 << 9;
        const US_POSITION: u32 = 1 << 0;
        const P_POSITION: u32 = 1 << 2;
        let mut h = Self::default();
        let Some(&flags) = w.first() else { return h };
        h.us_position = flags & US_POSITION != 0;
        h.p_position = flags & P_POSITION != 0;
        if w.len() < 15 { return h; }
        let c = |v: u32| v.min(u16::MAX as u32 - 1) as u16;
        if flags & P_MIN != 0 { h.min = (c(w[5]), c(w[6])); }
        if flags & P_MAX != 0 { h.max = (c(w[7]), c(w[8])); }
        if flags & P_INC != 0 { h.inc = (c(w[9]), c(w[10])); }
        h.base = if flags & P_BASE != 0 && w.len() >= 17 { (c(w[15]), c(w[16])) } else { h.min };
        if flags & P_WIN_GRAVITY != 0 && w.len() >= 18 && (1..=10).contains(&w[17]) { h.gravity = w[17]; }
        // nedosljedni podaci (max < min) se ne smiju prihvatiti; položaj i gravity ostaju
        if h.max.0 < h.min.0 || h.max.1 < h.min.1 {
            return Self { gravity: h.gravity, us_position: h.us_position, p_position: h.p_position, ..Self::default() };
        }
        h
    }

    /// Samo min/max (početna veličina i zahtjevi programa).
    pub fn clamp(&self, w: u16, h: u16) -> (u16, u16) {
        let fit = |v: u16, min: u16, max: u16| v.clamp(min, max).clamp(1, MAX_CLIENT);
        (fit(w, self.min.0, self.max.0), fit(h, self.min.1, self.max.1))
    }

    /// Min/max i korak (vučenje ivice). `floor` je najmanja veličina koju WM sam traži.
    pub fn constrain(&self, w: u16, h: u16, floor: u16) -> (u16, u16) {
        let fit = |v: u16, min: u16, max: u16, inc: u16, base: u16| -> u16 {
            let min = min.max(floor.min(max));
            let mut v = v.clamp(min, max);
            if inc > 1 && v > base {
                v = base + (v - base) / inc * inc;
                if v < min { v = min + (inc - (min - base) % inc) % inc; }
                v = v.min(max);
            }
            v
        };
        let cap = |v: u16| v.clamp(1, MAX_CLIENT);
        (cap(fit(w, self.min.0, self.max.0, self.inc.0, self.base.0)),
         cap(fit(h, self.min.1, self.max.1, self.inc.1, self.base.1)))
    }

    /// Program traži fiksnu veličinu (min == max): nema resizea ni maximize-a.
    pub fn is_fixed(&self) -> bool {
        self.max.0 != u16::MAX && self.max.1 != u16::MAX && self.min == self.max
    }
}

pub fn read_size_hints<C: Connection>(conn: &C, wid: Window) -> SizeHints {
    let words = read_u32s(conn, wid, u32::from(AtomEnum::WM_NORMAL_HINTS), AtomEnum::ANY, 18);
    SizeHints::from_words(&words)
}

/// Kako program prima fokus: (smije li mu se dati `SetInputFocus`, traži li `WM_TAKE_FOCUS`).
pub fn focus_model<C: Connection>(conn: &C, atoms: &Atoms, wid: Window) -> (bool, bool) {
    let hints = read_u32s(conn, wid, u32::from(AtomEnum::WM_HINTS), AtomEnum::ANY, 9);
    // InputHint (bit 0) postavljen i input == 0: "globally active" ili bez fokusa
    let input = !(hints.len() >= 2 && hints[0] & 1 != 0 && hints[1] == 0);
    let protocols = read_u32s(conn, wid, atoms.WM_PROTOCOLS, AtomEnum::ATOM, 32);
    (input, protocols.contains(&atoms.WM_TAKE_FOCUS))
}

/// `_NET_WM_USER_TIME` prozora (preko `_NET_WM_USER_TIME_WINDOW` ako ga ima): vrijeme zadnje
/// radnje korisnika u tom programu. `Some(0)` = program ne želi fokus pri otvaranju.
pub fn user_time<C: Connection>(conn: &C, atoms: &Atoms, w: Window) -> Option<u32> {
    let get = |win: Window, atom: Atom, ty: AtomEnum| -> Option<u32> {
        conn.get_property(false, win, atom, ty, 0, 1).ok()?.reply().ok()?.value32()?.next()
    };
    let target = get(w, atoms._NET_WM_USER_TIME_WINDOW, AtomEnum::WINDOW).filter(|&t| t != 0).unwrap_or(w);
    get(target, atoms._NET_WM_USER_TIME, AtomEnum::CARDINAL)
        .or_else(|| if target != w { get(w, atoms._NET_WM_USER_TIME, AtomEnum::CARDINAL) } else { None })
}

/// X vremena se prelamaju (32 bita, ms): `a` je ranije od `b`.
pub fn time_before(a: u32, b: u32) -> bool {
    a != b && (b.wrapping_sub(a) as i32) > 0
}

/// Treba li novi prozor dobiti fokus (zaštita od krađe fokusa, EWMH `_NET_WM_USER_TIME`):
/// `new_time` = vrijeme novog prozora, `focused_time` = vrijeme trenutno aktivnog, `own_dialog`
/// = novi je dijalog aktivnog prozora (ili istog programa).
pub fn may_take_focus(new_time: Option<u32>, focused_time: Option<u32>, own_dialog: bool) -> bool {
    if own_dialog {
        return true;
    }
    match (new_time, focused_time) {
        (Some(0), _) => false,                                   // program je tražio da ne dobije fokus
        (Some(n), Some(f)) => !time_before(n, f),               // korisnik je u međuvremenu radio u aktivnom prozoru
        _ => true,                                               // bez podatka: kao i do sada
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn request_position_follows_win_gravity() {
        // okvir: levo/desno 5, gore 31 (naslov), dole 5
        assert_eq!(frame_pos_for_gravity(1, 200, 5, 5, true), 200);      // NorthWest: okvir tačno tu
        assert_eq!(frame_pos_for_gravity(1, 150, 31, 5, false), 150);
        assert_eq!(frame_pos_for_gravity(10, 200, 5, 5, true), 195);     // Static: prozor tu, okvir oko njega
        assert_eq!(frame_pos_for_gravity(10, 150, 31, 5, false), 119);
        assert_eq!(frame_pos_for_gravity(5, 200, 5, 5, true), 195);      // Center
        assert_eq!(frame_pos_for_gravity(9, 150, 31, 5, false), 114);    // SouthEast: donja ivica ostaje
        assert_eq!(frame_pos_for_gravity(0, 200, 5, 5, true), 200);      // nepoznato: kao NorthWest
        let mut words = vec![0u32; 18];
        words[0] = 1 << 9; words[17] = 10;
        assert_eq!(SizeHints::from_words(&words).gravity, 10);
        assert_eq!(SizeHints::from_words(&[0; 18]).gravity, 1);
    }

    #[test]
    fn x_time_comparison_wraps() {
        assert!(time_before(10, 20));
        assert!(!time_before(20, 10));
        assert!(!time_before(5, 5));
        assert!(time_before(u32::MAX - 5, 3));      // preko prelaza 32 bita
    }

    #[test]
    fn focus_stealing_rules() {
        assert!(!may_take_focus(Some(0), Some(100), false), "0 = ne želi fokus");
        assert!(!may_take_focus(Some(0), None, false));
        assert!(may_take_focus(Some(0), Some(100), true), "dijalog aktivnog prozora uvijek");
        assert!(!may_take_focus(Some(50), Some(100), false), "korisnik je kasnije radio u aktivnom");
        assert!(may_take_focus(Some(150), Some(100), false));
        assert!(may_take_focus(None, Some(100), false), "bez podatka: kao ranije");
        assert!(may_take_focus(Some(50), None, false));
    }

    #[test]
    fn motif_hints_decide_title() {
        // Qt/Electron frameless: flags=2, decorations=0
        assert!(motif_wants_no_title(&[0x2, 0x1, 0x0, 0x0, 0x0]));
        // dekoracije nisu navedene (samo functions) -> titlebar ostaje
        assert!(!motif_wants_no_title(&[0x1, 0x1, 0x0, 0x0, 0x0]));
        // ALL (sve dekoracije)
        assert!(!motif_wants_no_title(&[0x2, 0x0, 0x1, 0x0, 0x0]));
        // ALL bez TITLE
        assert!(motif_wants_no_title(&[0x2, 0x0, 0x1 | 0x8, 0x0, 0x0]));
        // samo ivica + TITLE
        assert!(!motif_wants_no_title(&[0x2, 0x0, 0x2 | 0x8, 0x0, 0x0]));
        // samo ivica bez TITLE
        assert!(motif_wants_no_title(&[0x2, 0x0, 0x2, 0x0, 0x0]));
        assert!(!motif_wants_no_title(&[]));
    }

    use super::*;

    #[test]
    fn sizes_are_capped_and_never_zero() {
        let d = SizeHints::default();
        assert_eq!(d.clamp(65535, 0), (MAX_CLIENT, 1));
        assert_eq!(d.constrain(65535, 65535, 0), (MAX_CLIENT, MAX_CLIENT));
        let huge = SizeHints::from_words(&[0x30, 0, 0, 0, 0, 0xffff_ffff, 0xffff_ffff, 0xffff_ffff, 0xffff_ffff, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(huge.clamp(10, 10), (MAX_CLIENT, MAX_CLIENT));
        let zero = SizeHints::from_words(&[0x30, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(zero.clamp(300, 300), (1, 1));      // max = 0 se poštuje koliko X dozvoljava
    }

    fn words(flags: u32, min: (u32, u32), max: (u32, u32), inc: (u32, u32), base: (u32, u32)) -> Vec<u32> {
        let mut w = vec![0u32; 18];
        w[0] = flags; w[5] = min.0; w[6] = min.1; w[7] = max.0; w[8] = max.1;
        w[9] = inc.0; w[10] = inc.1; w[15] = base.0; w[16] = base.1;
        w
    }

    #[test]
    fn stacking_follows_children_and_skips_unmanaged() {
        let mut m = std::collections::HashMap::new();
        m.insert(100, 1); m.insert(200, 2); m.insert(300, 3);
        // 7 = dock, 8 = naš pomoćni prozor: nisu u mapi
        assert_eq!(stacking_from_children(&[200, 7, 300, 8, 100], &m), vec![2, 3, 1]);
        assert!(stacking_from_children(&[], &m).is_empty());
    }

    #[test]
    fn urgency_bit_is_read() {
        assert!(urgency_from_words(&[1 << 8, 0]));
        assert!(urgency_from_words(&[(1 << 8) | 1, 1]));
        assert!(!urgency_from_words(&[1, 1]));
        assert!(!urgency_from_words(&[]));
    }

    #[test]
    fn hints_without_flags_are_unconstrained() {
        let h = SizeHints::from_words(&words(0, (300, 200), (500, 400), (0, 0), (0, 0)));
        assert_eq!(h, SizeHints::default());
        assert_eq!(h.constrain(10, 10, 80), (80, 80));
    }

    #[test]
    fn min_max_are_applied() {
        let h = SizeHints::from_words(&words(1 << 4 | 1 << 5, (300, 200), (500, 400), (0, 0), (0, 0)));
        assert_eq!(h.constrain(50, 50, 80), (300, 200));
        assert_eq!(h.constrain(900, 900, 80), (500, 400));
        assert_eq!(h.clamp(400, 100), (400, 200));
        assert!(!h.is_fixed());
    }

    #[test]
    fn increments_snap_down_relative_to_base() {
        // terminal: 8x16 ćelije, osnova 4x4
        let h = SizeHints::from_words(&words(1 << 6 | 1 << 8, (0, 0), (0, 0), (8, 16), (4, 4)));
        assert_eq!(h.constrain(4 + 8 * 10 + 5, 4 + 16 * 3 + 9, 0), (84, 52));
    }

    #[test]
    fn fixed_size_is_detected_and_bad_hints_ignored() {
        let h = SizeHints::from_words(&words(1 << 4 | 1 << 5, (320, 240), (320, 240), (0, 0), (0, 0)));
        assert!(h.is_fixed());
        let bad = SizeHints::from_words(&words(1 << 4 | 1 << 5, (500, 500), (100, 100), (0, 0), (0, 0)));
        assert_eq!(bad, SizeHints::default());
        // prekratko: samo zastavice (USPosition) se čitaju, ostalo podrazumevano
        assert_eq!(SizeHints::from_words(&[1, 2, 3]), SizeHints { us_position: true, ..SizeHints::default() });
        assert_eq!(SizeHints::from_words(&[]), SizeHints::default());
    }

    #[test]
    fn position_flags_are_read() {
        let us = SizeHints::from_words(&words(1, (0, 0), (0, 0), (0, 0), (0, 0)));
        assert!(us.us_position && !us.p_position);
        let p = SizeHints::from_words(&words(1 << 2, (0, 0), (0, 0), (0, 0), (0, 0)));
        assert!(!p.us_position && p.p_position);
        // loši min/max ne brišu položaj ni gravity
        let mut w = words(1 | 1 << 4 | 1 << 5 | 1 << 9, (500, 500), (100, 100), (0, 0), (0, 0));
        w[17] = 10;
        let bad = SizeHints::from_words(&w);
        assert!(bad.us_position);
        assert_eq!((bad.gravity, bad.min, bad.max), (10, (0, 0), (u16::MAX, u16::MAX)));
    }
}
