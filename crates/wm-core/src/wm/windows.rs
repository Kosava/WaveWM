// crates/wm-core/src/wm/windows.rs

//! Stanja prozora (minimizacija, maksimizacija, fullscreen), raspored i početni položaj.

use super::*;

impl WindowManager {
    pub(super) fn restore_window(&mut self, wid: Window) -> anyhow::Result<()> {
        let current = self.state.current_workspace;
        let showing = self.state.showing_desktop;
        if let Some(ws) = self.state.windows.get_mut(&wid) {
            ws.minimized = false;
            if ws.desktop == current && !showing {
                self.conn.map_window(ws.frame)?;
            }
        }
        self.sync_wm_state(wid)
    }

    pub(super) fn minimize_window(&mut self, wid: Window) -> anyhow::Result<()> {
        // zadnja slika prozora za Alt+Tab (poslije unmapa je više nema)
        if self.state.windows.get(&wid).is_some_and(|w| !w.minimized) {
            self.snapshot(wid);
        }
        if let Some(ws) = self.state.windows.get_mut(&wid) {
            ws.minimized = true;
            let frame = ws.frame;
            self.conn.unmap_window(frame)?;
        } else {
            return Ok(());
        }
        self.sync_wm_state(wid)?;
        // Fokus se prebacuje samo ako je minimiziran upravo fokusirani prozor
        if self.state.focused == Some(wid) {
            self.focus_next()?;
        }
        Ok(())
    }

    /// Dugme/dvoklik: maksimizovan ili zalijepljen prozor se vraća, običan se maksimizuje.
    pub(super) fn toggle_maximize(&mut self, wid: Window) -> anyhow::Result<()> {
        let (maximized, snapped) = match self.state.windows.get(&wid) {
            Some(ws) => (ws.maximized, ws.snap.is_some()),
            None => return Ok(()),
        };
        if snapped {
            return self.unsnap(wid);
        }
        self.set_maximized(wid, !maximized)
    }

    /// Zalijepi prozor uz zonu radne površine monitora na kojem se nalazi.
    pub(super) fn snap_window(&mut self, wid: Window, zone: Snap) -> anyhow::Result<()> {
        match self.state.windows.get_mut(&wid) {
            Some(ws) if !ws.fullscreen && !ws.hints.is_fixed() && ws.snap != Some(zone) => {
                if !ws.maximized && ws.snap.is_none() {
                    ws.normal = Some((ws.x, ws.y, ws.width, ws.height));
                }
                ws.maximized = false;
                ws.snap = Some(zone);
            }
            _ => return Ok(()),
        }
        log::info!("Snap {:?} {:#x}", zone, wid);
        self.apply_layout(wid)
    }

    /// Ukloni snap i vrati prozor na zapamćenu veličinu.
    pub(super) fn unsnap(&mut self, wid: Window) -> anyhow::Result<()> {
        match self.state.windows.get_mut(&wid) {
            Some(ws) if ws.snap.is_some() => ws.snap = None,
            _ => return Ok(()),
        }
        log::info!("Unsnap {:#x}", wid);
        self.apply_layout(wid)
    }

    /// Akcija sa tastature (`snap:left`, `snap:up`, `snap:down`…).
    pub(super) fn snap_command(&mut self, wid: Window, cmd: SnapCmd) -> anyhow::Result<()> {
        let (maximized, snapped) = match self.state.windows.get(&wid) {
            Some(ws) => (ws.maximized, ws.snap.is_some()),
            None => return Ok(()),
        };
        match cmd {
            SnapCmd::Zone(z) => self.snap_window(wid, z),
            SnapCmd::Up => {
                if snapped { self.unsnap_to_maximized(wid) } else { self.set_maximized(wid, true) }
            }
            SnapCmd::Down => {
                if snapped { self.unsnap(wid) }
                else if maximized { self.set_maximized(wid, false) }
                else { self.minimize_window(wid) }
            }
        }
    }

    /// Iz snap-a direktno u maksimizaciju (zapamćena „normalna“ veličina ostaje ona prije snap-a).
    fn unsnap_to_maximized(&mut self, wid: Window) -> anyhow::Result<()> {
        match self.state.windows.get_mut(&wid) {
            Some(ws) if !ws.hints.is_fixed() => { ws.snap = None; ws.maximized = true; }
            _ => return Ok(()),
        }
        self.apply_layout(wid)
    }

    /// Sljedeći/prethodni radni prostor, kružno.
    pub(super) fn cycle_workspace(&mut self, forward: bool) -> anyhow::Result<()> {
        let n = self.state.workspaces.len();
        if n < 2 { return Ok(()); }
        let cur = self.state.current_workspace;
        let next = if forward { (cur + 1) % n } else { (cur + n - 1) % n };
        self.switch_workspace(next)
    }

    pub(super) fn set_maximized(&mut self, wid: Window, on: bool) -> anyhow::Result<()> {
        match self.state.windows.get_mut(&wid) {
            Some(ws) if ws.maximized != on && !(on && ws.hints.is_fixed()) => {
                if on && !ws.fullscreen && ws.snap.is_none() {
                    ws.normal = Some((ws.x, ws.y, ws.width, ws.height));
                }
                ws.maximized = on;
                if on { ws.snap = None; }
            }
            _ => return Ok(()),
        }
        log::info!("{} {:#x}", if on { "Maximize" } else { "Restore" }, wid);
        self.apply_layout(wid)
    }

    pub(super) fn set_fullscreen(&mut self, wid: Window, on: bool) -> anyhow::Result<()> {
        match self.state.windows.get_mut(&wid) {
            Some(ws) if ws.fullscreen != on => {
                if on && !ws.maximized && ws.snap.is_none() {
                    ws.normal = Some((ws.x, ws.y, ws.width, ws.height));
                }
                ws.fullscreen = on;
            }
            _ => return Ok(()),
        }
        log::info!("{} {:#x}", if on { "Fullscreen" } else { "Izlaz iz fullscreena" }, wid);
        self.apply_layout(wid)?;
        if on {
            self.raise_window(wid)?;
        }
        Ok(())
    }

    /// Postavi geometriju prozora prema njegovim zastavicama:
    /// fullscreen (cijeli ekran, titlebar van ekrana) > maximize (radna površina) > snap (dio radne
    /// površine) > normalno.
    pub(super) fn apply_layout(&mut self, wid: Window) -> anyhow::Result<()> {
        let th = self.tb_h(wid);
        let bw = self.theme.border_width as u16;
        // Monitor na kojem je prozor (po centru): maximize prati njegovu radnu površinu,
        // fullscreen cijeli monitor
        let (cx, cy) = match self.state.windows.get(&wid) {
            Some(w) => (
                w.x as i32 + (w.width + 2 * FRAME_PAD) as i32 / 2,
                w.y as i32 + (w.height + th + FRAME_PAD) as i32 / 2,
            ),
            None => return Ok(()),
        };
        let mon = self.state.monitor_at(cx, cy);
        let (wax, way, waw, wah) = self.state.work_area_of(mon);
        let (mx, my, sw, sh) = self.state.monitors[mon];

        let ws = match self.state.windows.get_mut(&wid) {
            Some(w) => w,
            None => return Ok(()),
        };

        let (x, y, w, h, border) = if ws.fullscreen {
            // frame počinje iznad monitora, pa klijent (ispod titlebara) pokriva tačno monitor
            (mx - FRAME_PAD as i16, my - th as i16, sw, sh, 0u16)
        } else if ws.maximized {
            (
                wax, way,
                waw.saturating_sub(2 * bw + 2 * FRAME_PAD).max(1),
                wah.saturating_sub(2 * bw + th + FRAME_PAD).max(1),
                bw,
            )
        } else if let Some(zone) = ws.snap {
            let (zx, zy, zw, zh) = zone.rect((wax, way, waw, wah));
            (
                zx, zy,
                zw.saturating_sub(2 * bw + 2 * FRAME_PAD).max(1),
                zh.saturating_sub(2 * bw + th + FRAME_PAD).max(1),
                bw,
            )
        } else {
            let (x, y, w, h) = ws.normal.unwrap_or((ws.x, ws.y, ws.width, ws.height));
            (x, y, w, h, bw)
        };
        ws.x = x; ws.y = y; ws.width = w; ws.height = h;
        let frame = ws.frame;

        self.conn.configure_window(
            frame,
            &ConfigureWindowAux::new()
                .x(x as i32).y(y as i32)
                .width(w as u32 + 2 * FRAME_PAD as u32)
                .height(h as u32 + th as u32 + FRAME_PAD as u32)
                .border_width(border as u32),
        )?;
        self.conn.configure_window(
            wid,
            &ConfigureWindowAux::new().width(w as u32).height(h as u32),
        )?;

        let focused = self.state.focused == Some(wid);
        self.render_titlebar(wid, focused)?;
        self.sync_wm_state(wid)
    }

    /// `_NET_SHOWING_DESKTOP`: sakrij (ili vrati) sve prozore trenutnog workspacea.
    pub(super) fn set_showing_desktop(&mut self, on: bool) -> anyhow::Result<()> {
        if self.state.showing_desktop == on {
            return Ok(());
        }
        self.state.showing_desktop = on;
        if on {
            // sličice za Alt+Tab dok su prozori još prikazani
            for wid in self.state.visible_windows() {
                if self.state.windows.get(&wid).is_some_and(|w| !w.minimized) { self.snapshot(wid); }
            }
        }

        for wid in self.state.visible_windows() {
            if let Some(ws) = self.state.windows.get(&wid) {
                if ws.minimized { continue; }
                if on {
                    self.conn.unmap_window(ws.frame)?;
                } else {
                    self.conn.map_window(ws.frame)?;
                }
            }
        }

        let root = self.root();
        let _ = ewmh::update_showing_desktop(&self.conn, root, &self.atoms, on);
        if on {
            self.conn.set_input_focus(InputFocus::POINTER_ROOT, root, CURRENT_TIME)?;
            self.state.focused = None;
            let _ = ewmh::update_active_window(&self.conn, root, &self.atoms, x11rb::NONE);
            Ok(())
        } else {
            self.focus_next()
        }
    }

    /// Ponovo izračunaj radnu površinu (dock se pojavio, nestao ili promijenio strut),
    /// objavi `_NET_WORKAREA` i prilagodi maximizirane prozore.
    pub(super) fn refresh_work_area(&mut self) -> anyhow::Result<()> {
        let root = self.root();
        let area = self.state.work_area();
        ewmh::update_workarea(&self.conn, root, &self.atoms, area, self.state.workspaces.len())?;
        log::debug!("Desktop: {:?}", area);

        let maximized: Vec<Window> = self.state.windows.values()
            .filter(|w| w.maximized && !w.fullscreen)
            .map(|w| w.id)
            .collect();
        for wid in maximized {
            self.apply_layout(wid)?;
        }
        Ok(())
    }

    pub(super) fn sync_wm_state(&self, wid: Window) -> anyhow::Result<()> {
        if let Some(ws) = self.state.windows.get(&wid) {
            ewmh::set_wm_state(
                &self.conn, wid, &self.atoms,
                ws.minimized, ws.maximized, ws.fullscreen, ws.above, ws.attention,
                ws.sticky, ws.skip_taskbar, ws.skip_pager,
            )?;
            ewmh::set_icccm_state(&self.conn, wid, &self.atoms, ws.minimized)?;
        }
        Ok(())
    }

    /// Geometrija prozora (x, y, širina, visina) preko X servera.
    pub(super) fn window_rect(&self, w: Window) -> Option<(i16, i16, u16, u16)> {
        let g = self.conn.get_geometry(w).ok()?.reply().ok()?;
        Some((g.x, g.y, g.width, g.height))
    }

    /// Radna površina monitora na kojem je miš (monitor 0 ako se pointer ne može pročitati).
    pub(super) fn pointer_work_area(&self) -> (i16, i16, u16, u16) {
        let root = self.root();
        match self.conn.query_pointer(root).ok().and_then(|c| c.reply().ok()) {
            Some(p) => self.state.work_area_at(p.root_x as i32, p.root_y as i32),
            None => self.state.work_area(),
        }
    }

    /// Dijalog se centrira nad roditeljem (ako je vidljiv na ovom workspaceu), inače na radnoj površini.
    pub(super) fn dialog_position(&self, parent: Option<Window>, fw: u16, fh: u16) -> (i16, i16) {
        let parent_rect = parent
            .and_then(|p| self.state.windows.get(&p))
            .filter(|ws| !ws.minimized && ws.desktop == self.state.current_workspace)
            .map(|ws| {
                let th = if ws.undecorated { 0 } else { self.theme.titlebar_height as u16 };
                (ws.x, ws.y, ws.width + 2 * FRAME_PAD, ws.height + th + FRAME_PAD)
            });
        let work = match parent_rect {
            Some((px, py, pw, ph)) => self.state.work_area_at(px as i32 + pw as i32 / 2, py as i32 + ph as i32 / 2),
            None => self.pointer_work_area(),
        };
        centered_in(parent_rect.unwrap_or(work), work, fw, fh)
    }

    /// Položaj novog prozora: kaskadno od gornjeg levog ugla radne površine. `w`×`h` je ceo OKVIR
    /// (sa naslovom i ivicom), pa prozor koji staje ostaje ceo iznad/ispod panela (BUG-001).
    pub(super) fn next_window_position(&self, w: u16, h: u16) -> (i16, i16) {
        cascade_position(self.pointer_work_area(), self.state.windows.len(), w, h)
    }
}

/// Kaskada: svaki sledeći prozor 30 px niže i desno (10 koraka); okvir `w`×`h` uvek u radnoj
/// površini ako staje, inače poravnat uz njen gornji levi ugao.
pub(super) fn cascade_position(work: (i16, i16, u16, u16), count: usize, w: u16, h: u16) -> (i16, i16) {
    let (wax, way, waw, wah) = (work.0 as i32, work.1 as i32, work.2 as i32, work.3 as i32);
    let offset = (count as i32 % 10) * 30;
    let max_x = (wax + waw - w as i32).max(wax);
    let max_y = (way + wah - h as i32).max(way);
    ((wax + 50 + offset).clamp(wax, max_x) as i16, (way + 50 + offset).clamp(way, max_y) as i16)
}

/// Položaj okvira koji je novi prozor sam zatražio, ili `None` (WM bira: kaskada / centriranje dijaloga).
/// Kao KWin i Mutter:
/// - `adopted` (prozor je već bio prikazan — WM je ponovo pokrenut): ostaje gde je bio; posle izlaza WM-a
///   X server ga je vratio na root na istom mestu na ekranu, pa je `client` položaj samog prozora;
/// - `USPosition` (korisnik/program izričito: `-geometry`, Qt `setGeometry()`/`move()` pre prikaza,
///   vraćen sačuvan položaj): uvek;
/// - `PPosition`: osim (0, 0), koje stari toolkiti postave bez razloga.
///
/// `client` = traženi položaj iz geometrije prozora, `ext` = okvir oko prozora (levo, desno, gore, dole);
/// tumači se po `win_gravity` (ICCCM 4.1.2.3). Rezultat još prolazi kroz `constrain_frame`.
pub(super) fn requested_frame_position(hints: &ewmh::SizeHints, adopted: bool, client: (i16, i16),
                                       ext: (i32, i32, i32, i32)) -> Option<(i32, i32)> {
    let (cx, cy) = (client.0 as i32, client.1 as i32);
    let (left, right, top, bottom) = ext;
    if adopted {
        return Some((cx - left, cy - top));
    }
    let wanted = hints.us_position || (hints.p_position && (cx, cy) != (0, 0));
    wanted.then(|| (ewmh::frame_pos_for_gravity(hints.gravity, cx, left, right, true),
                    ewmh::frame_pos_for_gravity(hints.gravity, cy, top, bottom, false)))
}

/// Koliko okvira (u px) mora ostati na radnoj površini vodoravno, da se prozor uvijek može uhvatiti.
pub(super) const MIN_VISIBLE: i32 = 64;

/// Položaj okvira koji program traži, ograničen kao u Mutteru i KWin-u:
/// - **naslovna traka je uvijek dostupna**: vrh okvira nikad iznad radne površine (ni ispod gornjeg
///   panela) ni ispod njenog dna, a vodoravno ostaje bar `MIN_VISIBLE` px;
/// - `fully` (prozor je prije zahtjeva bio cijeli na radnoj površini, ili je nov): ako stane, ostaje
///   cijeli unutra — program ga ne može izgurati van ekrana.
///
/// `frame` = (x, y, širina, visina) okvira sa ivicom, `work` = radna površina monitora, `grip` =
/// visina pojasa za hvatanje (naslovna traka; bez nje bar 16 px).
pub(super) fn constrain_frame(frame: (i32, i32, i32, i32), work: (i16, i16, u16, u16), grip: i32, fully: bool) -> (i32, i32) {
    let (mut x, mut y, w, h) = frame;
    let (wx, wy, ww, wh) = (work.0 as i32, work.1 as i32, work.2 as i32, work.3 as i32);
    if fully {
        if w <= ww { x = x.clamp(wx, wx + ww - w); }
        if h <= wh { y = y.clamp(wy, wy + wh - h); }
    }
    let vis = MIN_VISIBLE.min(w);
    x = x.clamp(wx - w + vis, (wx + ww - vis).max(wx - w + vis));
    y = y.clamp(wy, (wy + wh - grip.max(16)).max(wy));
    (x, y)
}

/// Gdje stavlja prozor veličine `w`×`h` da bude centriran u `outer` (x, y, širina, visina),
/// ali ostane unutar radne površine `work` (titlebar se mora vidjeti).
pub(super) fn centered_in(outer: (i16, i16, u16, u16), work: (i16, i16, u16, u16), w: u16, h: u16) -> (i16, i16) {
    let (ox, oy, ow, oh) = outer;
    let (wx, wy, ww, wh) = work;
    let x = ox as i32 + (ow as i32 - w as i32) / 2;
    let y = oy as i32 + (oh as i32 - h as i32) / 2;
    let max_x = (wx as i32 + ww as i32 - w as i32).max(wx as i32);
    let max_y = (wy as i32 + wh as i32 - h as i32).max(wy as i32);
    (x.clamp(wx as i32, max_x) as i16, y.clamp(wy as i32, max_y) as i16)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_windows_fit_above_the_panel() {
        let work = (0, 0, 1280, 764);                 // panel dole 36 px
        // okvir 1280x764 (prozor smanjen da stane): tačno u radnoj površini, ne 18 px niže
        assert_eq!(cascade_position(work, 3, 1280, 764), (0, 0));
        assert_eq!(cascade_position(work, 0, 400, 300), (50, 50));
        assert_eq!(cascade_position(work, 9, 400, 300), (320, 320));
        // visok prozor: donja ivica tačno iznad panela
        assert_eq!(cascade_position(work, 2, 600, 700), (110, 64));
        // veći od radne površine: gornji levi ugao
        assert_eq!(cascade_position(work, 5, 1500, 900), (0, 0));
    }

    #[test]
    fn requested_position_is_honored_like_kwin() {
        use crate::ewmh::SizeHints;
        let ext = (5, 5, 29, 5);                       // FRAME_PAD 4 + ivica 1, naslov 28 + ivica 1
        let none = SizeHints::default();
        let us = SizeHints { us_position: true, ..SizeHints::default() };
        let us_static = SizeHints { us_position: true, gravity: 10, ..SizeHints::default() };
        let p = SizeHints { p_position: true, ..SizeHints::default() };
        // bez zastavica: WM bira (kaskada)
        assert_eq!(requested_frame_position(&none, false, (300, 200), ext), None);
        // USPosition, NorthWest: okvir tačno na traženom mestu (Qt setGeometry/move)
        assert_eq!(requested_frame_position(&us, false, (300, 200), ext), Some((300, 200)));
        // USPosition, Static (Qt sa sačuvanom geometrijom): sam prozor na traženom mestu
        assert_eq!(requested_frame_position(&us_static, false, (300, 200), ext), Some((295, 171)));
        // PPosition: da, osim (0, 0)
        assert_eq!(requested_frame_position(&p, false, (300, 200), ext), Some((300, 200)));
        assert_eq!(requested_frame_position(&p, false, (0, 0), ext), None);
        assert_eq!(requested_frame_position(&us, false, (0, 0), ext), Some((0, 0)));
        // WM ponovo pokrenut: prozor (bez zastavica) ostaje gde je bio na ekranu
        assert_eq!(requested_frame_position(&none, true, (305, 229), ext), Some((300, 200)));
    }

    #[test]
    fn program_cannot_push_titlebar_off_screen() {
        let work = (0, 30, 1920, 1010);              // panel gore 30 px
        // prozor traži (0, 0) za klijenta → okvir bi bio iznad ekrana (bag sa „Svojstva“)
        assert_eq!(constrain_frame((-5, -33, 470, 506), work, 28, true), (0, 30));
        // van desnog i donjeg ruba: vraća se unutra kad stane
        assert_eq!(constrain_frame((1700, 900, 470, 506), work, 28, true), (1450, 534));
        // korisnik ga je ranije sam djelimično izgurao (fully = false): ostaje, ali traka je dostupna
        assert_eq!(constrain_frame((1700, 900, 470, 506), work, 28, false), (1700, 900));
        assert_eq!(constrain_frame((-400, 2000, 470, 506), work, 28, false), (-400, 1012));
        assert_eq!(constrain_frame((-2000, -50, 470, 506), work, 28, false), (-406, 30));
        // veći od radne površine: vrh ostaje vidljiv, lijevo poravnat
        assert_eq!(constrain_frame((-50, -50, 2400, 1400), work, 28, true), (-50, 30));
        // već dobar položaj se ne dira
        assert_eq!(constrain_frame((300, 200, 470, 506), work, 28, true), (300, 200));
    }

    #[test]
    fn centered_in_cases() {
        let work = (0, 0, 1000, 700);
        // centriran nad roditeljem
        assert_eq!(centered_in((100, 100, 400, 300), work, 200, 100), (200, 200));
        // veći od roditelja: ne ide lijevo/gore od radne površine
        assert_eq!(centered_in((10, 10, 100, 100), work, 300, 300), (0, 0));
        // roditelj uz desni rub: dijalog ostaje unutar radne površine
        assert_eq!(centered_in((900, 600, 100, 100), work, 400, 300), (600, 400));
        // radna površina manja od prozora ne daje paniku
        assert_eq!(centered_in((0, 0, 50, 50), (0, 0, 100, 100), 200, 200), (0, 0));
    }
}
