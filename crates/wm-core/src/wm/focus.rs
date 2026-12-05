// crates/wm-core/src/wm/focus.rs

//! Fokus i redosled prozora: fokusiranje, podizanje, zatvaranje, „pažnja“.

use super::*;

impl WindowManager {
    pub(super) fn focus_window(&mut self, wid: Window) -> anyhow::Result<()> {
        if let Some(prev) = self.state.focused {
            if prev != wid {
                self.render_titlebar(prev, false)?;
                self.paint_frame_edges(prev, false)?;
                if let Some(ws) = self.state.windows.get(&prev) {
                    let frame = ws.frame;
                    self.conn.change_window_attributes(frame,
                        &ChangeWindowAttributesAux::new()
                            .border_pixel(frame_pixel(&self.theme.window_border(false), ws.depth)))?;
                }
            }
        }
        // ICCCM: neki programi ne primaju SetInputFocus nego traže WM_TAKE_FOCUS
        let (accepts_input, take_focus) = ewmh::focus_model(&self.conn, &self.atoms, wid);
        if accepts_input {
            self.conn.set_input_focus(InputFocus::POINTER_ROOT, wid, CURRENT_TIME)?;
        }
        if take_focus {
            // pravo vrijeme događaja (ICCCM): Java/Swing ignoriše WM_TAKE_FOCUS sa CurrentTime
            let time = if self.last_time != 0 { self.last_time } else { CURRENT_TIME };
            send_client_message(&self.conn, wid, self.atoms.WM_PROTOCOLS,
                &[self.atoms.WM_TAKE_FOCUS, time, 0, 0, 0])?;
        }
        self.state.focused = Some(wid);
        self.state.touch(wid);
        let had_attention = self.state.windows.get_mut(&wid).is_some_and(|ws| std::mem::take(&mut ws.attention));
        if had_attention { let _ = self.sync_wm_state(wid); }
        self.render_titlebar(wid, true)?;
        self.paint_frame_edges(wid, true)?;
        // EWMH: ažuriraj aktivni prozor
        let root = self.root();
        let _ = ewmh::update_active_window(&self.conn, root, &self.atoms, wid);
        if let Some(ws) = self.state.windows.get(&wid) {
            let frame = ws.frame;
            self.conn.change_window_attributes(frame,
                &ChangeWindowAttributesAux::new()
                    .border_pixel(frame_pixel(&self.theme.window_border(true), ws.depth)))?;
        }
        Ok(())
    }

    /// „Klik za fokus“: neaktivan okvir hvata sve klikove (SYNC, pa REPLAY_POINTER klijentu), a
    /// aktivni samo Alt+lijevi/desni (pomeranje i promena veličine). Kad bi i aktivni prozor imao
    /// grab, svaki klik i svaki korak točkića bi programu stigao kao „miš je izašao pa ušao“
    /// (Leave/Enter zbog aktiviranja grab-a): Firefox tada sakriva kontrole videa na YouTube-u,
    /// prekida autoskrol srednjim klikom i ne crta selekciju dok se prevlači. Isto rade dwm, xfwm4, KWin.
    pub(super) fn grab_frame_buttons(&self, frame: Window, focused: bool) {
        let _ = self.conn.ungrab_button(ButtonIndex::ANY, frame, ModMask::ANY);
        if !focused {
            let _ = self.conn.grab_button(false, frame, EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE,
                GrabMode::SYNC, GrabMode::ASYNC, x11rb::NONE, x11rb::NONE, ButtonIndex::ANY, ModMask::ANY);
            return;
        }
        // Alt + taster, i uz upaljen Num Lock / Caps Lock
        for extra in [ModMask::from(0u16), ModMask::LOCK, ModMask::M2, ModMask::LOCK | ModMask::M2] {
            for button in [ButtonIndex::M1, ButtonIndex::M3] {
                let _ = self.conn.grab_button(false, frame, EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE,
                    GrabMode::SYNC, GrabMode::ASYNC, x11rb::NONE, x11rb::NONE, button, ModMask::M1 | extra);
            }
        }
    }

    /// Posle svakog događaja: aktivni prozor (ma kako dobio fokus — klik, prečica, panel, sam
    /// program) je jedini bez „klik za fokus“ grab-a.
    pub(super) fn sync_click_grabs(&mut self) {
        let want = self.state.focused.filter(|w| self.state.windows.contains_key(w));
        if want == self.click_ungrabbed {
            return;
        }
        if let Some(old) = self.click_ungrabbed.take() {
            if let Some(ws) = self.state.windows.get(&old) {
                self.grab_frame_buttons(ws.frame, false);
            }
        }
        if let Some(new) = want {
            if let Some(ws) = self.state.windows.get(&new) {
                self.grab_frame_buttons(ws.frame, true);
                self.click_ungrabbed = Some(new);
            }
        }
    }

    /// Fokus tastature na prozor radne površine (nema okvir ni mjesto u panelu): prethodni prozor
    /// gubi fokus, a aktivnog prozora za panel nema.
    pub(super) fn focus_desktop(&mut self, w: Window) -> anyhow::Result<()> {
        if let Some(prev) = self.state.focused.take() {
            self.render_titlebar(prev, false)?;
            self.paint_frame_edges(prev, false)?;
            if let Some(ws) = self.state.windows.get(&prev) {
                let frame = ws.frame;
                self.conn.change_window_attributes(frame,
                    &ChangeWindowAttributesAux::new().border_pixel(frame_pixel(&self.theme.window_border(false), ws.depth)))?;
            }
        }
        self.conn.set_input_focus(InputFocus::POINTER_ROOT, w, CURRENT_TIME)?;
        let root = self.root();
        let _ = ewmh::update_active_window(&self.conn, root, &self.atoms, x11rb::NONE);
        Ok(())
    }

    /// Vidljiv na trenutnom radnom prostoru (svoj prostor ili „na svim prostorima“).
    pub(super) fn is_on_current(&self, w: &WindowState) -> bool {
        w.desktop == self.state.current_workspace || w.sticky
    }

    /// Svi dijalozi prozora, i njihovi dijalozi (roditelj uvijek prije djeteta; ciklusi su bezopasni).
    pub(super) fn transient_descendants(&self, wid: Window) -> Vec<Window> {
        let mut out: Vec<Window> = Vec::new();
        let mut seen = std::collections::HashSet::from([wid]);
        let mut queue = std::collections::VecDeque::from([wid]);
        while let Some(parent) = queue.pop_front() {
            let mut kids: Vec<Window> = self.state.windows.values()
                .filter(|c| c.transient_for == Some(parent)).map(|c| c.id).collect();
            kids.sort_unstable();
            for k in kids {
                if seen.insert(k) {
                    out.push(k);
                    queue.push_back(k);
                }
            }
        }
        out
    }

    pub(super) fn raise_window(&self, wid: Window) -> anyhow::Result<()> {
        if let Some(ws) = self.state.windows.get(&wid) {
            let fullscreen = ws.fullscreen;
            self.conn.configure_window(ws.frame,
                &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE))?;
            // Dijalozi ovog prozora (i dijalozi tih dijaloga) ostaju iznad njega
            for child in self.transient_descendants(wid) {
                if let Some(c) = self.state.windows.get(&child) {
                    if !c.minimized && self.is_on_current(c) {
                        self.conn.configure_window(c.frame,
                            &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE))?;
                    }
                }
            }
            // ABOVE prozori su iznad običnih (osim kad je podignut fullscreen prozor)
            if !fullscreen {
                for other in self.state.windows.values() {
                    if other.above && other.id != wid && !other.minimized && self.is_on_current(other)
                    {
                        self.conn.configure_window(other.frame,
                            &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE))?;
                    }
                }
                // Panel ostaje iznad prozora, osim kad je prozor preko cijelog ekrana
                self.raise_docks()?;
            }
            self.update_stacking();
        }
        Ok(())
    }

    /// `_NET_WM_PING`: ako program odgovori (na root), nije zamrznut. Rok provjerava `check_pings`.
    fn send_ping(&mut self, wid: Window) -> anyhow::Result<()> {
        let a = self.atoms;
        if !ewmh::supports_ping(&self.conn, &a, wid) {
            return Ok(());
        }
        match self.state.windows.get_mut(&wid) {
            Some(ws) if ws.ping_sent.is_none() => ws.ping_sent = Some(std::time::Instant::now()),
            _ => return Ok(()),
        }
        send_client_message(&self.conn, wid, a.WM_PROTOCOLS, &[a._NET_WM_PING, CURRENT_TIME, wid, 0, 0])?;
        crate::signals::poke_after(PING_TIMEOUT + std::time::Duration::from_millis(200), "_WAVEWM_PINGCHECK");
        Ok(())
    }

    pub(super) fn raise_docks(&self) -> anyhow::Result<()> {
        for &dock in self.state.docks.keys() {
            self.conn.configure_window(dock,
                &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE))?;
        }
        Ok(())
    }

    /// Fokusiraj najskorije korišteni neminimizirani prozor trenutnog workspacea; ako ga nema, fokus ide na root.
    pub(super) fn focus_next(&mut self) -> anyhow::Result<()> {
        if self.state.showing_desktop {
            return Ok(());
        }
        match self.state.next_focus_target() {
            Some(wid) => self.focus_window(wid)?,
            None => {
                let root = self.root();
                self.conn.set_input_focus(InputFocus::POINTER_ROOT, root, CURRENT_TIME)?;
                self.state.focused = None;
                let _ = ewmh::update_active_window(&self.conn, root, &self.atoms, x11rb::NONE);
            }
        }
        Ok(())
    }

    /// Taskbar klik / `_NET_ACTIVE_WINDOW`: prebaci na workspace prozora, vrati ga iz
    /// minimizacije, podigni i fokusiraj.
    pub(super) fn activate_window(&mut self, wid: Window) -> anyhow::Result<()> {
        let (desktop, minimized) = match self.state.windows.get(&wid) {
            Some(ws) => (ws.desktop, ws.minimized),
            None => return Ok(()),
        };
        self.set_showing_desktop(false)?;
        if desktop != self.state.current_workspace {
            self.switch_workspace(desktop)?;
        }
        if minimized {
            self.restore_window(wid)?;
        }
        self.focus_window(wid)?;
        self.raise_window(wid)?;
        Ok(())
    }

    /// Zatvori prozor: pristojno (`WM_DELETE_WINDOW`) uz ping; ako program ranije nije
    /// odgovorio na ping, drugo zatvaranje ga ubija (`XKillClient`).
    pub(super) fn close_window(&mut self, wid: Window) -> anyhow::Result<()> {
        if self.state.windows.get(&wid).is_some_and(|w| w.unresponsive) {
            log::warn!("Window {:#x} is not responding — killing the client", wid);
            self.conn.kill_client(wid)?;
            return Ok(());
        }
        let a = self.atoms;
        let supports_delete = match self.conn
            .get_property(false, wid, a.WM_PROTOCOLS, AtomEnum::ATOM, 0, 32)?
            .reply()
        {
            Ok(r) => r.value32().is_some_and(|mut it| it.any(|p| p == a.WM_DELETE_WINDOW)),
            Err(_) => return Ok(()),    // prozor je već nestao
        };

        if supports_delete {
            send_client_message(&self.conn, wid, a.WM_PROTOCOLS, &[a.WM_DELETE_WINDOW, 0, 0, 0, 0])?;
            self.send_ping(wid)?;
        } else {
            self.conn.kill_client(wid)?;
        }
        Ok(())
    }

    /// Upiši `_NET_WM_STATE` (hidden / maximized / fullscreen) na klijenta; panel to čita.
    /// Označi (ili ukloni oznaku) da prozor traži pažnju. Fokusiran prozor ne traži pažnju.
    pub(super) fn set_attention(&mut self, wid: Window, on: bool) -> anyhow::Result<()> {
        let focused = self.state.focused == Some(wid);
        let on = on && !focused;
        match self.state.windows.get_mut(&wid) {
            Some(ws) if ws.attention != on => ws.attention = on,
            _ => return Ok(()),
        }
        log::info!("Window {:#x} {} attention", wid, if on { "requests" } else { "no longer requests" });
        self.sync_wm_state(wid)?;
        self.render_titlebar(wid, focused)
    }
}
