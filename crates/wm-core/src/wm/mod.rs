// crates/wm-core/src/wm/mod.rs

//! wm.rs — Srce WaveWM-a.
//!
//! Funkcionalnosti:
//!   - Reparenting prozora u frame sa custom titlebarom
//!   - Titlebar dugmad: close / minimize / maximize
//!   - Drag prozora po titlebaru
//!   - Resize prozora povlačenjem ivica i uglova
//!   - 4 workspacea, keybindovi iz config.toml
//!   - EWMH za panel (WavePanel i drugi): dock prozori + strut, _NET_ACTIVE_WINDOW,
//!     WM_CHANGE_STATE, _NET_WM_STATE, _NET_CLOSE_WINDOW, _NET_CURRENT_DESKTOP,
//!     _NET_SHOWING_DESKTOP, _NET_WORKAREA


use std::collections::HashMap;
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::randr::{self, ConnectionExt as _};
use x11rb::protocol::xproto::*;
use x11rb::rust_connection::RustConnection;
use x11rb::CURRENT_TIME;

use wm_config::WmConfig;
use wm_theme::Theme;
use wm_titlebar::{TitleButton, TitlebarRenderer};

use crate::errors::WmError;
use crate::autostart::spawn_shell;
use crate::keys::{KeyAction, KeyMap, KeyboardMap, Mods, SnapCmd};
use crate::state::{Snap, WmState, WindowState};
use crate::workspaces;
use crate::switcher::Switcher;
use crate::runner::{Runner, RunnerAction};
use crate::ewmh::{Atoms, self};

mod app_switch;
mod events;
mod focus;
mod frames;
mod helpers;
mod input;
mod monitors;
mod pointer;
mod reload;
mod windows;
mod workspace;
use self::helpers::*;
use self::pointer::{coalesce_motion, load_cursors};

/// Širina okvira (frame padding) lijevo, desno i ispod klijenta (px). Taj dio frame-a hvata
/// miš, pa se prozor može resizeovati sa svih ivica, a klijent ne gubi ni piksel.
const FRAME_PAD: u16 = 4;
/// Debljina zone za resize uz ivicu frame-a (px): okvir + 2px
const RESIZE_MARGIN: i16 = FRAME_PAD as i16 + 2;
/// Pomak miša (px) od kog se pritisak na titlebar smatra vučenjem
const DRAG_THRESHOLD: i16 = 4;
/// Dvoklik: najveći razmak između dva klika (ms)
const DOUBLE_CLICK_MS: u32 = 400;
/// Udaljenost pokazivača od ivice monitora pri kojoj se prozor lijepi (px)
const SNAP_EDGE: i16 = 2;
/// Koliko se čeka odgovor na `_NET_WM_PING` prije nego što se prozor smatra zamrznutim
const PING_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);
/// Dužina zone ugla uz ivicu (px)
const RESIZE_CORNER: i16 = 16;

// ── X11 cursor glyph indeksi (iz cursorfont.h) ────────────────────────────────
const CURSOR_LEFT_PTR:    u16 = 68;  // normalni
const CURSOR_FLEUR:       u16 = 52;  // drag (move)
const CURSOR_TOP_SIDE:    u16 = 138; // resize top
const CURSOR_BOTTOM_SIDE: u16 = 16;  // resize bottom
const CURSOR_LEFT_SIDE:   u16 = 70;  // resize left
const CURSOR_RIGHT_SIDE:  u16 = 96;  // resize right
const CURSOR_TOP_LEFT:    u16 = 134; // resize top-left
const CURSOR_TOP_RIGHT:   u16 = 136; // resize top-right
const CURSOR_BOTTOM_LEFT: u16 = 12;  // resize bottom-left
const CURSOR_BOTTOM_RIGHT:u16 = 14;  // resize bottom-right

/// Skup cursora kreiran pri startu WM-a.
#[derive(Debug, Clone)]
struct Cursors {
    normal:       u32,
    drag:         u32,
    top:          u32,
    bottom:       u32,
    left:         u32,
    right:        u32,
    top_left:     u32,
    top_right:    u32,
    bottom_left:  u32,
    bottom_right: u32,
}

impl Cursors {
    fn all(&self) -> [u32; 10] {
        [self.normal, self.drag, self.top, self.bottom, self.left, self.right,
         self.top_left, self.top_right, self.bottom_left, self.bottom_right]
    }
}

// ── Drag stanje ───────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
struct DragState {
    client:  Window,
    frame:   Window,
    start_x: i16,
    start_y: i16,
    frame_x: i16,
    frame_y: i16,
    /// Maksimizovan/zalijepljen prozor: vraća se tek kad se miš stvarno pomakne (da dvoklik radi).
    /// Sadrži položaj pokazivača unutar frame-a pri pritisku.
    restore:  Option<(i16, i16)>,
}

// ── Resize stanje ─────────────────────────────────────────────────────────────

/// Koja ivica/ugao se resizeuje
#[derive(Debug, Clone, Copy, PartialEq)]
enum ResizeEdge {
    Right,
    Bottom,
    BottomRight,
    Left,
    Top,
    TopLeft,
    TopRight,
    BottomLeft,
}

impl ResizeEdge {
    /// 1 ako vučenje pomjera lijevu ivicu (frame se pomjera ulijevo dok raste)
    fn moves_left(self) -> i16 {
        matches!(self, Self::Left | Self::TopLeft | Self::BottomLeft) as i16
    }
    /// 1 ako vučenje pomjera gornju ivicu
    fn moves_top(self) -> i16 {
        matches!(self, Self::Top | Self::TopLeft | Self::TopRight) as i16
    }
}

#[derive(Debug, Clone)]
struct ResizeState {
    client:       Window,
    frame:        Window,
    edge:         ResizeEdge,
    start_x:      i16,   // početna pozicija miša (root)
    start_y:      i16,
    start_frame_x: i16,  // početna pozicija frame-a
    start_frame_y: i16,
    start_w:      u16,   // početna širina klijenta
    start_h:      u16,   // početna visina klijenta
}

// ── WindowManager ─────────────────────────────────────────────────────────────

/// Vrijeme treba preuzimati ako ga prikazuje runner ili widget.
pub(super) fn weather_active(a: &wm_config::Appearance) -> bool {
    a.weather.runner || a.widgets.weather
}

pub struct WindowManager {
    conn:       RustConnection,
    screen_num: usize,
    state:      WmState,
    keymap:     Option<KeyMap>,
    kbd:        KeyboardMap,
    titlebar:   TitlebarRenderer,
    config:     WmConfig,
    theme:      Theme,
    drag:       Option<DragState>,
    resize:     Option<ResizeState>,
    switcher:   Switcher,
    /// Modifieri kojima je otvoren switcher (npr. Alt); njihovo otpuštanje potvrđuje izbor
    switcher_mods: u16,
    runner:     Runner,
    cursors:    Cursors,
    atoms:      Atoms,
    quit:       bool,
    /// Koliko je pomaka miša obrađeno u tekućem dragu/resizeu (za dijagnostiku)
    motions:    u32,
    /// Zadnji klik na titlebar (frame, vrijeme u ms): za prepoznavanje dvoklika
    last_click: Option<(Window, u32)>,
    /// Pokrenut je meni radne površine (zatvara se na sljedeći klik bilo gdje)
    menu_open:  bool,
    /// Aktivni prozor čiji okvir nema „klik za fokus“ grab (v. `sync_click_grabs`)
    pub(super) click_ungrabbed: Option<Window>,
    /// XShape (zaobljeni uglovi) dostupan na serveru
    has_shape:  bool,
    /// zadnji postavljeni oblik po frame-u: (širina, visina, radijus)
    shaped:     HashMap<Window, (u16, u16, u16)>,
    /// Zadnji kursor postavljen na frame (da se ne šalje isti zahtjev pri svakom pomaku miša)
    frame_cursor: HashMap<Window, u32>,
    /// Zadnja geometrija o kojoj je klijent obaviješten sintetičkim ConfigureNotify (x, y, w, h)
    synth_geometry: HashMap<Window, (i16, i16, u16, u16)>,
    /// XSETTINGS manager (None = isključen ili ga drži drugi program)
    xsettings: Option<crate::xsettings::XSettings>,
    /// Broj uhvaćenih internih grešaka (panic) od starta
    panics: u32,
    /// Vrijeme: pozadinska nit (keš za runner i widget na radnoj površini)
    pub(super) weather: crate::weather::Updater,
    /// traka za glasnoću/svjetlinu
    pub(super) osd: crate::osd::Osd,
    /// Vrijeme zadnjeg korisnikovog događaja (X server, ms) — za WM_TAKE_FOCUS (Java/Swing)
    pub(super) last_time: u32,
    /// Colormap po 32-bitnom visualu za okvire providnih (ARGB) prozora
    pub(super) argb_colormaps: std::collections::HashMap<Visualid, Colormap>,
    /// Sličice prozora za Alt+Tab (zadnja poznata, i za minimizovane/skrivene)
    thumbs: HashMap<Window, cairo::ImageSurface>,
    /// server ima Composite (sličice prozora)
    composite_ok: bool,
    /// Ikone iz teme (Alt+Tab, kad prozor nema svoju)
    icons: crate::ui::icons::IconLoader,
    /// Prozori tipa DESKTOP (ikonice radne površine): nemaju okvir, ali na zahtjev dobijaju tastaturu (F2, Delete…)
    desktop_windows: std::collections::HashSet<Window>,
}

impl WindowManager {
    pub fn new(config: WmConfig, theme: Theme) -> Result<Self, WmError> {
        let (conn, screen_num) = RustConnection::connect(None)?;
        let screen = &conn.setup().roots[screen_num].clone();

        let result = conn.change_window_attributes(
            screen.root,
            &ChangeWindowAttributesAux::new()
                .event_mask(
                    EventMask::SUBSTRUCTURE_REDIRECT
                    | EventMask::SUBSTRUCTURE_NOTIFY
                    | EventMask::BUTTON_PRESS
                    | EventMask::KEY_PRESS
                    | EventMask::KEY_RELEASE
                    | EventMask::PROPERTY_CHANGE
                    | EventMask::FOCUS_CHANGE
                )
        ).map_err(anyhow::Error::from)?.check();

        if result.is_err() {
            return Err(WmError::AnotherWmRunning);
        }
        conn.flush().map_err(anyhow::Error::from)?;

        let screen = &conn.setup().roots[screen_num];
        let sw     = screen.width_in_pixels;
        let sh     = screen.height_in_pixels;

        log::info!("Connected to X11, screen {}x{}", sw, sh);

        // Radnu površinu određuju dock prozori (paneli) preko _NET_WM_STRUT; bez panela je cijeli ekran.
        let workspace_names = config.workspace_names();
        let state  = WmState::new(sw, sh, 0, &workspace_names);
        let kbd = KeyboardMap::load(&conn).unwrap_or_default();
        let keymap = Some(KeyMap::from_config(&conn, screen, &kbd, &config.effective_keybinds()));
        let titlebar = TitlebarRenderer::new(theme.clone());

        // Učitaj EWMH atome
        let atoms = Atoms::new(&conn)?.reply()?;

        // Inicijalizuj EWMH na root window-u (broj i imena desktopa po stvarnom stanju WM-a)
        let screen = &conn.setup().roots[screen_num];
        let desktop_names: Vec<String> = state.workspaces.iter().map(|w| w.name.clone()).collect();
        ewmh::init(
            &conn,
            screen,
            &atoms,
            &desktop_names,
            desktop_names.len(),
        )?;

        // Učitaj sve cursore odjednom
        let cursors = load_cursors(&conn, screen_num)?;

        // Postavi normal cursor na root window
        let screen = &conn.setup().roots[screen_num];
        conn.change_window_attributes(
            screen.root,
            &ChangeWindowAttributesAux::new().cursor(cursors.normal),
        ).map_err(anyhow::Error::from)?;

        let has_shape = wm_titlebar::shape_available(&conn);
        if !has_shape {
            log::warn!("XShape not available — title bar corners stay square");
        }
        let weather = crate::weather::Updater::start(config.appearance.weather.clone(), weather_active(&config.appearance));
        let mut wm = Self {
            conn, screen_num, state, keymap, kbd,
            titlebar, config, theme,
            drag: None, resize: None,
            switcher: Switcher::new(),
            switcher_mods: 0,
            runner:   Runner::new(),
            atoms,
            cursors,
            quit: false,
            motions: 0,
            last_click: None,
            menu_open: false,
            click_ungrabbed: None,
            has_shape,
            shaped: HashMap::new(),
            frame_cursor: HashMap::new(),
            synth_geometry: HashMap::new(),
            xsettings: None,
            panics: 0,
            weather,
            osd: crate::osd::Osd::new(),
            last_time: 0,
            argb_colormaps: std::collections::HashMap::new(),
            desktop_windows: std::collections::HashSet::new(),
            thumbs: HashMap::new(),
            composite_ok: false,
            icons: crate::ui::icons::IconLoader::new(),
        };
        wm.sync_xsettings();
        wm.init_randr()?;
        wm.composite_ok = crate::ui::thumbs::available(&wm.conn);
        log::info!("Composite (Alt+Tab thumbnails): {}", if wm.composite_ok { "yes" } else { "no" });
        wm.adopt_existing_windows()?;
        wm.refresh_work_area()?;
        Ok(wm)
    }

    // ── Event loop ────────────────────────────────────────────────────────────

    pub fn run(&mut self) -> anyhow::Result<()> {
        log::info!("WaveWM event loop started.");
        let mut next: Option<Event> = None;
        loop {
            let event = match next.take() {
                Some(e) => e,
                None    => self.conn.wait_for_event()?,
            };
            // Pomjeranje miša stiže stotinama događaja u sekundi; obrađuje se samo zadnji
            let event = coalesce_motion(&self.conn, event, &mut next)?;
            log::trace!("Event: {:?}", event);

            // Greška na jednom prozoru (npr. nestao je usred zahtjeva panela) ne smije
            // srušiti WM i sve prozore; prekida se samo kad se izgubi veza sa X serverom.
            // Pad (panic) u obradi jednog događaja ne smije ugasiti WM: sesija je vezana za njega,
            // pa bi korisnik izgubio sve. Događaj se odbacuje, prekinute operacije miša se poništavaju.
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.handle_event(event)));
            match outcome {
                Ok(Err(e)) if is_fatal(&e) => return Err(e),
                Ok(Err(e)) => log::warn!("Error while handling an event: {:#}", e),
                Ok(Ok(())) => {}
                Err(_) => {
                    self.panics += 1;
                    log::error!("Internal error (panic) while handling an event — event skipped (time {})", self.panics);
                    self.recover_after_panic();
                    if self.panics > 50 {
                        anyhow::bail!("too many internal errors (panics) since start");
                    }
                }
            }
            self.sync_click_grabs();
            // video/igra preko celog ekrana: nit za neaktivnost ne gasi ekran
            crate::screen::set_fullscreen_active(self.state.focused.and_then(|f| self.state.windows.get(&f))
                .is_some_and(|w| w.fullscreen && !w.minimized));
            self.conn.flush()?;

            // Povratak iz run() zatvara vezu; save-set tada vraća sve prozore na root.
            if self.quit {
                log::info!("Quit — izlazim.");
                return Ok(());
            }
        }
    }

    fn handle_event(&mut self, event: Event) -> anyhow::Result<()> {
        let t = match &event {
            Event::KeyPress(e) => e.time,
            Event::KeyRelease(e) => e.time,
            Event::ButtonPress(e) => e.time,
            Event::ButtonRelease(e) => e.time,
            Event::MotionNotify(e) => e.time,
            Event::EnterNotify(e) => e.time,
            Event::PropertyNotify(e) => e.time,
            _ => 0,
        };
        if t != 0 && !ewmh::time_before(t, self.last_time) {
            self.last_time = t;
        }
        match event {
            Event::MapRequest(e)       => self.on_map_request(e)?,
            Event::UnmapNotify(e)      => self.on_unmap_notify(e)?,
            Event::DestroyNotify(e)    => self.on_destroy_notify(e)?,
            Event::ReparentNotify(e)   => self.on_reparent_notify(e)?,
            Event::ConfigureRequest(e) => self.on_configure_request(e)?,
            Event::ConfigureNotify(e)  => self.on_configure_notify(e)?,
            Event::ClientMessage(e)    => self.on_client_message(e)?,
            Event::KeyPress(e)         => self.on_key_press(e)?,
            Event::KeyRelease(e)       => self.on_key_release(e)?,
            Event::ButtonPress(e)      => self.on_button_press(e)?,
            Event::ButtonRelease(e)    => self.on_button_release(e)?,
            Event::EnterNotify(e)      => self.on_enter_notify(e)?,
            Event::LeaveNotify(e)      => self.on_leave_notify(e)?,
            Event::MappingNotify(e)    => self.on_mapping_notify(e)?,
            Event::MotionNotify(e)     => self.on_motion_notify(e)?,
            Event::FocusIn(e)          => self.on_focus_in(e)?,
            Event::FocusOut(e)         => self.on_focus_out(e)?,
            Event::PropertyNotify(e)   => self.on_property_notify(e)?,
            Event::Expose(e)           => self.on_expose(e)?,
            Event::SelectionClear(e)   => {
                if self.xsettings.as_ref().is_some_and(|x| x.owns(e.owner)) {
                    log::info!("XSETTINGS: another program took the selection");
                    self.xsettings = None;
                }
            }
            Event::RandrScreenChangeNotify(_) | Event::RandrNotify(_) => self.on_screen_change()?,
            Event::Error(e)            => {
                // prozor koji je nestao usred zahtjeva je uobičajen i bezazlen
                if matches!(e.error_kind, x11rb::protocol::ErrorKind::Window) {
                    log::debug!("X11 error (window gone): {:?}", e);
                } else {
                    log::warn!("X11 error {:?}: request {}/{}, value {:#x}",
                        e.error_kind, e.major_opcode, e.minor_opcode, e.bad_value);
                }
            }
            _                          => {}
        }
        Ok(())
    }

    /// Nakon panike: pusti miš/tastaturu i zaboravi započete operacije, da ništa ne ostane „zaglavljeno“.
    fn recover_after_panic(&mut self) {
        self.drag = None;
        self.resize = None;
        self.motions = 0;
        let _ = self.conn.ungrab_pointer(CURRENT_TIME);
        let _ = self.conn.allow_events(Allow::ASYNC_POINTER, CURRENT_TIME);
        if !self.switcher.visible && !self.runner.visible {
            let _ = self.conn.ungrab_keyboard(CURRENT_TIME);
        }
    }

    fn root(&self) -> Window {
        self.conn.setup().roots[self.screen_num].root
    }

    // ── MapRequest ────────────────────────────────────────────────────────────



    // ── UnmapNotify ───────────────────────────────────────────────────────────


    // ── DestroyNotify ─────────────────────────────────────────────────────────


    // ── ConfigureRequest ──────────────────────────────────────────────────────


    // ── ClientMessage (komande panela i programa) ─────────────────────────────



    // ── KeyPress ──────────────────────────────────────────────────────────────


    // ── ButtonPress ───────────────────────────────────────────────────────────




    // ── MappingNotify (promijenjen raspored tastature) ───────────────────────



    // ── EnterNotify (focus follows mouse) ────────────────────────────────────


    // ── ButtonRelease ─────────────────────────────────────────────────────────



    // ── MotionNotify ──────────────────────────────────────────────────────────


    // ── FocusIn / FocusOut ────────────────────────────────────────────────────



    // ── PropertyNotify ────────────────────────────────────────────────────────





    // ── Radne površine, rasporedi, stanja ────────────────────────────────────














    // ── Expose / okvir ────────────────────────────────────────────────────────



    // ── Privatne metode ───────────────────────────────────────────────────────






















}

// ── Cursor helperi ───────────────────────────────────────────────────────────

impl WindowManager {

}






// ── Resize helper funkcije ────────────────────────────────────────────────────



// ── X11 helperi ───────────────────────────────────────────────────────────────






