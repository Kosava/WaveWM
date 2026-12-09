// crates/wm-core/src/wm/events.rs

//! Obrada X događaja o prozorima: mapiranje, uklanjanje, konfiguracija, EWMH poruke i svojstva.

use super::*;

impl WindowManager {
    pub(super) fn on_map_request(&mut self, ev: MapRequestEvent) -> anyhow::Result<()> {
        let client = ev.window;
        log::info!("MapRequest: client={:#x}", client);

        // Poznat prozor (npr. program se sam ponovo prikazuje): vrati ga ako je bio sakriven.
        if let Some(ws) = self.state.windows.get(&client) {
            let (minimized, desktop, withdrawn) = (ws.minimized, ws.desktop, ws.withdrawn);
            log::info!("MapRequest for known window {:#x}: minimized={} withdrawn={}", client, minimized, withdrawn);
            self.conn.map_window(client)?;
            if minimized && (desktop == self.state.current_workspace || withdrawn) {
                self.restore_window(client)?;
            }
            if withdrawn {
                // Program je prozor ponovo prikazao (klik na tray ikonu): vraća se u panel i dobija fokus
                if let Some(ws) = self.state.windows.get_mut(&client) {
                    ws.withdrawn = false;
                    ws.ping_sent = None;
                    ws.unresponsive = false;
                }
                self.update_ewmh_client_list();
                if desktop == self.state.current_workspace && !self.state.showing_desktop {
                    self.focus_window(client)?;
                    self.raise_window(client)?;
                }
            }
            return Ok(());
        }
        // Dock koji se ponovo mapira
        if self.state.docks.contains_key(&client) {
            self.conn.map_window(client)?;
            return Ok(());
        }

        // Prozor je možda već nestao (tooltip, splash…) — to nije greška WM-a.
        let geom = match self.conn.get_geometry(client)?.reply() {
            Ok(g) => g,
            Err(_) => return Ok(()),
        };
        // Pravilo po aplikaciji (klasa/naslov): veličina, radni prostor, titlebar…
        let (inst, cls) = read_wm_class_pair(&self.conn, client);
        let title0 = read_title(&self.conn, &self.atoms, client).unwrap_or_default();
        let rule = self.config.appearance.rule_for(&inst, &cls, &title0).cloned();
        if let Some(r) = &rule {
            log::info!("Rule for {:#x} ({} / {} / '{}'): {:?}", client, inst, cls, title0, r);
        }
        // Program može tražiti najmanju/najveću veličinu (WM_NORMAL_HINTS)
        let hints = ewmh::read_size_hints(&self.conn, client);
        let (want_w, want_h) = match &rule {
            Some(r) if r.width > 0 && r.height > 0 =>
                (r.width.min(u16::MAX as u32) as u16, r.height.min(u16::MAX as u32) as u16),
            _ => (geom.width, geom.height),
        };
        let (gw, gh) = hints.clamp(want_w, want_h);
        if (gw, gh) != (geom.width, geom.height) {
            self.conn.configure_window(client,
                &ConfigureWindowAux::new().width(gw as u32).height(gh as u32))?;
        }
        let attrs = match self.conn.get_window_attributes(client)?.reply() {
            Ok(a) => a,
            Err(_) => return Ok(()),
        };

        if attrs.override_redirect {
            self.conn.map_window(client)?;
            return Ok(());
        }

        // Paneli, pozadina, tooltipovi… idu bez frame-a
        let types = ewmh::read_window_types(&self.conn, &self.atoms, client);
        if ewmh::is_unmanaged_type(&self.atoms, &types) {
            return self.manage_unframed(client, &types);
        }

        // Novi prozor prekida "prikaži radnu površinu"
        self.set_showing_desktop(false)?;

        let titlebar_forced = rule.as_ref().and_then(|r| r.titlebar);
        let undecorated = match titlebar_forced {
            Some(t) => !t,
            None => ewmh::read_undecorated(&self.conn, &self.atoms, client),
        };
        let titlebar_h = if undecorated { 0 } else { self.theme.titlebar_height as i16 };
        let transient  =ewmh::read_transient_for(&self.conn, client);
        // Prozor veći od radne površine (npr. zapamćena veličina sa većeg monitora ili iz vremena
        // kad je bio maksimizovan) se smanjuje da stane — kao KWin i Windows; min-hint ima prednost.
        // Položaj koji je program sam tražio (USPosition/PPosition, ili prozor koji je već bio na ekranu kad
        // je WM ponovo pokrenut) se poštuje — kao KWin i Mutter; inače WM bira (kaskada, dijalog nad roditeljem).
        let bwi = self.theme.border_width as i32;
        let side = FRAME_PAD as i32 + bwi;
        let ext = (side, side, titlebar_h as i32 + bwi, side);
        let adopted = attrs.map_state == MapState::VIEWABLE;
        let requested = super::windows::requested_frame_position(&hints, adopted, (geom.x, geom.y), ext);
        // radna površina monitora na kom će prozor biti: traženi položaj, inače monitor sa mišem
        let place_work = match requested {
            Some((fx, fy)) => self.state.work_area_at(fx + (gw as i32 + 2 * side) / 2,
                                                      fy + (gh as i32 + ext.2 + ext.3) / 2),
            None => self.pointer_work_area(),
        };
        let (gw, gh) = {
            let (_, _, ww, wh) = place_work;
            let bw = self.theme.border_width as u16;
            let max_w = ww.saturating_sub(2 * FRAME_PAD + 2 * bw).max(1);
            let max_h = wh.saturating_sub(titlebar_h as u16 + FRAME_PAD + 2 * bw).max(1);
            if gw > max_w || gh > max_h {
                let fitted = hints.clamp(gw.min(max_w), gh.min(max_h));
                log::info!("Window {:#x} {}x{} is larger than the work area — {}x{}", client, gw, gh, fitted.0, fitted.1);
                self.conn.configure_window(client,
                    &ConfigureWindowAux::new().width(fitted.0 as u32).height(fitted.1 as u32))?;
                fitted
            } else {
                (gw, gh)
            }
        };
        let is_dialog  = transient.is_some() || ewmh::is_dialog_type(&self.atoms, &types);
        let frame_w    = gw + 2 * FRAME_PAD;
        let frame_h    = gh + titlebar_h as u16 + FRAME_PAD;
        let (x, y)     = if let Some((fx, fy)) = requested {
            let full = (fx, fy, frame_w as i32 + 2 * bwi, frame_h as i32 + 2 * bwi);
            // nov prozor ceo na ekranu ako staje; posle restarta WM-a ostaje i delimično van (samo naslov dostupan)
            let (cx, cy) = super::windows::constrain_frame(full, place_work, titlebar_h as i32 + bwi, !adopted);
            log::info!("Window {:#x} asks for position ({}, {}): frame ({}, {}){}", client, geom.x, geom.y, cx, cy,
                if adopted { " — it was already on screen" } else { "" });
            (cx as i16, cy as i16)
        } else if is_dialog {
            self.dialog_position(transient, frame_w, frame_h)
        } else {
            let bw2 = 2 * self.theme.border_width as u16;
            self.next_window_position(frame_w + bw2, frame_h + bw2)
        };
        let frame      = self.conn.generate_id()?;
        let root       = self.conn.setup().roots[self.screen_num].root;
        // Providan (ARGB) prozor, npr. terminal sa providnom pozadinom: okvir dobija isti 32-bitni
        // visual, pa kompozitor vidi alfu klijenta umjesto boje okvira ispod njega.
        let (depth, visual, colormap) = match self.argb_colormap(geom.depth, attrs.visual) {
            Some(cmap) => (32u8, attrs.visual, cmap),
            None => (x11rb::COPY_DEPTH_FROM_PARENT, x11rb::COPY_FROM_PARENT, x11rb::COPY_FROM_PARENT),
        };
        let real_depth = if depth == 32 { 32 } else { self.conn.setup().roots[self.screen_num].root_depth };

        self.conn.create_window(
            depth,
            frame, root,
            x, y, frame_w, frame_h,
            self.theme.border_width as u16,
            WindowClass::INPUT_OUTPUT, visual,
            &CreateWindowAux::new()
                .background_pixel(frame_pixel(&self.theme.window_border(false), real_depth))
                .border_pixel(frame_pixel(&self.theme.window_border(false), real_depth))
                .colormap(colormap)
                .event_mask(
                    EventMask::SUBSTRUCTURE_NOTIFY
                    | EventMask::SUBSTRUCTURE_REDIRECT
                    | EventMask::BUTTON_PRESS
                    | EventMask::BUTTON_RELEASE
                    | EventMask::POINTER_MOTION
                    | EventMask::ENTER_WINDOW
                    | EventMask::LEAVE_WINDOW
                    | EventMask::FOCUS_CHANGE
                    | EventMask::EXPOSURE
                ),
        )?;

        // Klik u neaktivnom prozoru prvo dolazi WM-u (fokus + podizanje, pa REPLAY_POINTER);
        // aktivni prozor dobija miš bez posrednika (v. `sync_click_grabs`).
        self.grab_frame_buttons(frame, false);

        // Naslov se osvježava kad ga program promijeni
        self.conn.change_window_attributes(
            client,
            &ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE),
        )?;

        // Ako WM padne ili izađe, server sam vraća klijenta na root umjesto da ga uništi sa frame-om
        self.conn.change_save_set(SetMode::INSERT, client)?;
        self.conn.reparent_window(client, frame, FRAME_PAD as i16, titlebar_h)?;
        // sličica za Alt+Tab: server čuva sliku okvira i kad je prekriven
        if self.composite_ok && self.config.appearance.windows.switcher_previews {
            crate::ui::thumbs::redirect(&self.conn, frame);
        }
        self.conn.map_window(frame)?;
        self.conn.map_window(client)?;

        let mut ws = WindowState::new(client, frame, x, y, gw, gh);
        ws.depth = real_depth;
        if real_depth == 32 { log::info!("Window {:#x} is translucent (ARGB): 32-bit frame", client); }
        ws.hints = hints;
        ws.undecorated = undecorated;
        ws.titlebar_forced = titlebar_forced;
        ws.transient_for = transient;
        let initial = ewmh::read_initial_state(&self.conn, &self.atoms, client);
        // Firefox, LibreOffice… pamte da su bili maksimizovani i to javljaju pre mapiranja (BUG-001:
        // inače se otvore preko celog ekrana, ali ne kao maksimizovani — i ispod panela)
        let start_maximized = initial.contains(&self.atoms._NET_WM_STATE_MAXIMIZED_VERT)
            && initial.contains(&self.atoms._NET_WM_STATE_MAXIMIZED_HORZ);
        let start_fullscreen = initial.contains(&self.atoms._NET_WM_STATE_FULLSCREEN);
        ws.above = initial.contains(&self.atoms._NET_WM_STATE_ABOVE);
        ws.sticky = initial.contains(&self.atoms._NET_WM_STATE_STICKY);
        ws.skip_taskbar = initial.contains(&self.atoms._NET_WM_STATE_SKIP_TASKBAR);
        ws.skip_pager = initial.contains(&self.atoms._NET_WM_STATE_SKIP_PAGER);
        if let Some(r) = &rule {
            if let Some(v) = r.above { ws.above = v; }
            if let Some(v) = r.sticky { ws.sticky = v; }
            if let Some(v) = r.skip_taskbar { ws.skip_taskbar = v; }
        }
        // Već mapiran prozor (adopt pri startu WM-a): reparent ga najprije unmapira, a taj
        // UnmapNotify nije minimizacija.
        if attrs.map_state == MapState::VIEWABLE {
            ws.ignore_unmaps = 1;
        }
        self.state.add_window(ws);
        self.update_title(client);
        self.render_titlebar(client, true)?;
        // Pravilo može poslati prozor na drugi radni prostor (sticky ostaje na trenutnom, vidljiv svuda)
        let target = rule.as_ref().and_then(|r| r.workspace)
            .map(|w| (w as usize).wrapping_sub(1))
            .filter(|&i| i < self.state.workspaces.len() && i != self.state.current_workspace);
        let sticky_now = self.state.windows.get(&client).is_some_and(|w| w.sticky);
        let elsewhere = match target {
            Some(i) if !sticky_now => {
                self.move_to_workspace(client, i)?;
                true
            }
            _ => false,
        };
        // Zaštita od krađe fokusa: prozor koji se otvori dok korisnik radi u drugom ne uzima fokus,
        // nego traži pažnju (panel ga označi), a aktivni prozor ostaje iznad njega.
        let steal_ok = elsewhere || self.may_take_focus(client, transient);
        if !elsewhere && steal_ok {
            self.focus_window(client)?;
        }
        self.sync_wm_state(client)?;
        if !elsewhere && steal_ok {
            self.raise_window(client)?;      // iznad ABOVE prozora samo ako je i sam ABOVE; podiže i dokove
        } else if !elsewhere {
            log::info!("New window {:#x} does not take focus (the user is working in another window)", client);
            if let Some(f) = self.state.focused { self.raise_window(f)?; }
            self.set_attention(client, true)?;
        }

        log::info!("Reparented {:#x} → frame {:#x} @ ({}, {})", client, frame, x, y);
        self.update_ewmh_client_list();
        // Postavi _NET_WM_DESKTOP na klijentu
        let desktop = self.state.windows.get(&client).map_or(self.state.current_workspace, |w| w.desktop);
        let sticky = self.state.windows.get(&client).is_some_and(|w| w.sticky);
        let _ = if sticky {
            ewmh::set_wm_desktop_raw(&self.conn, client, &self.atoms, ewmh::ALL_DESKTOPS)
        } else {
            ewmh::set_wm_desktop(&self.conn, client, &self.atoms, desktop)
        };
        // Koliko okvir dodaje oko klijenta (programi to koriste za pozicioniranje menija i dijaloga)
        let bw = self.theme.border_width;
        let _ = ewmh::set_frame_extents(&self.conn, client, &self.atoms,
            FRAME_PAD as u32 + bw, FRAME_PAD as u32 + bw,
            titlebar_h as u32 + bw, FRAME_PAD as u32 + bw);
        let rule_max = rule.as_ref().and_then(|r| r.maximized);
        if rule_max == Some(true) || (start_maximized && rule_max != Some(false)) {
            self.set_maximized(client, true)?;
        }
        if start_fullscreen {
            self.set_fullscreen(client, true)?;
        }
        self.send_synthetic_configure(client);
        Ok(())
    }

    /// ICCCM 4.1.5: pošto je klijent reparentiran, njegov ConfigureNotify nosi koordinate
    /// relativne na frame. WM mora poslati sintetički ConfigureNotify sa koordinatama
    /// relativnim na root; Qt po njima računa globalne koordinate (npr. za `startSystemMove`).
    pub(super) fn send_synthetic_configure(&mut self, client: Window) {
        self.send_synthetic_configure_if(client, true);
    }

    /// `force = false`: šalje samo ako se geometrija promijenila od zadnje poruke. Promjena redoslijeda
    /// prozora (podizanje) ne smije klijentu slati poruke: Electron/Chromium na njih reaguje i
    /// može pokrenuti petlju podizanja (treperenje kad je neki prozor „uvijek iznad“).
    fn send_synthetic_configure_if(&mut self, client: Window, force: bool) {
        let Some(ws) = self.state.windows.get(&client) else { return };
        let th = self.tb_h(client) as i16;
        let bw = self.theme.border_width as i16;     // okvir frame-a pomjera klijenta
        let (x, y) = (ws.x + bw + FRAME_PAD as i16, ws.y + bw + th);
        let geom = (x, y, ws.width, ws.height);
        if !force && self.synth_geometry.get(&client) == Some(&geom) {
            return;
        }
        self.synth_geometry.insert(client, geom);
        let ev = ConfigureNotifyEvent {
            response_type: CONFIGURE_NOTIFY_EVENT,
            sequence: 0,
            event: client,
            window: client,
            above_sibling: x11rb::NONE,
            x, y,
            width: ws.width,
            height: ws.height,
            border_width: 0,
            override_redirect: false,
        };
        let _ = self.conn.send_event(false, client, EventMask::STRUCTURE_NOTIFY, ev);
    }

    /// Frame je pomjeren ili mu je promijenjena veličina → obavijesti klijenta o root koordinatama.
    pub(super) fn on_configure_notify(&mut self, ev: ConfigureNotifyEvent) -> anyhow::Result<()> {
        if let Some(client) = self.state.client_for_frame(ev.window) {
            self.send_synthetic_configure_if(client, false);
        }
        Ok(())
    }

    /// Prozor koji WM ne stavlja u frame (dock, desktop, splash, tooltip…).
    /// Dock se pamti zbog struta: prostor koji rezerviše se oduzima od radne površine.
    pub(super) fn manage_unframed(&mut self, w: Window, types: &[u32]) -> anyhow::Result<()> {
        let a = self.atoms;
        let first = types.first().copied();

        if first == Some(a._NET_WM_WINDOW_TYPE_DOCK) {
            // Strut se može promijeniti dok je panel otvoren (npr. promjena visine ili ivice)
            self.conn.change_window_attributes(
                w,
                &ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE),
            )?;
            let strut = ewmh::read_strut(&self.conn, &a, w);
            log::info!("Dock {:#x}: strut {:?}", w, strut);
            self.state.docks.insert(w, strut);
            if let Some(r) = self.window_rect(w) { self.state.dock_rects.insert(w, r); }
        }

        self.conn.map_window(w)?;
        if first == Some(a._NET_WM_WINDOW_TYPE_DESKTOP) {
            self.conn.configure_window(w, &ConfigureWindowAux::new().stack_mode(StackMode::BELOW))?;
            self.desktop_windows.insert(w);
        }
        self.refresh_work_area()?;
        self.raise_docks()?;
        Ok(())
    }

    pub(super) fn on_unmap_notify(&mut self, ev: UnmapNotifyEvent) -> anyhow::Result<()> {
        let wid = ev.window;
        if self.state.frame_to_client.contains_key(&wid) { return Ok(()); }
        if let Some(ws) = self.state.windows.get_mut(&wid) {
            if ev.from_configure { return Ok(()); }
            if ws.ignore_unmaps > 0 {
                ws.ignore_unmaps -= 1;
                return Ok(());
            }
            if ws.withdrawn { return Ok(()); }      // isti prozor je već obrađen (sintetički UnmapNotify)
            // Program je sam sakrio prozor (npr. na X ide u tray): to nije minimizacija. Ne čeka se odgovor
            // na ping (sakriven prozor ga ne mora slati), ne vodi se u panelu, a fokus ide dalje.
            ws.minimized = true;
            ws.withdrawn = true;
            ws.ping_sent = None;
            ws.unresponsive = false;
            let frame = ws.frame;
            self.conn.unmap_window(frame)?;
            self.sync_wm_state(wid)?;
            self.update_ewmh_client_list();
            if self.state.focused == Some(wid) {
                self.focus_next()?;
            }
        }
        Ok(())
    }

    /// Colormap za 32-bitni okvir (jedan po visualu, dijele ga svi providni prozori);
    /// `None` kad klijent nije 32-bitni ili je ARGB okvir isključen u postavkama.
    fn argb_colormap(&mut self, depth: u8, visual: Visualid) -> Option<Colormap> {
        let root_depth = self.conn.setup().roots[self.screen_num].root_depth;
        if depth != 32 || root_depth == 32 || !self.config.appearance.windows.argb_frames { return None; }
        if let Some(&c) = self.argb_colormaps.get(&visual) { return Some(c); }
        let cmap = self.conn.generate_id().ok()?;
        let root = self.root();
        self.conn.create_colormap(ColormapAlloc::NONE, cmap, root, visual).ok()?.check().ok()?;
        self.argb_colormaps.insert(visual, cmap);
        Some(cmap)
    }

    /// Smije li novi prozor odmah dobiti fokus (vidi `ewmh::may_take_focus`).
    fn may_take_focus(&self, client: Window, transient: Option<Window>) -> bool {
        if !self.config.appearance.windows.focus_stealing_prevention { return true; }
        let Some(focused) = self.state.focused.filter(|&f| f != client) else { return true };
        // Dijalog aktivnog prozora (ili njegovog roditelja/dijaloga) uvijek dobija fokus
        let mut related = transient == Some(focused);
        if let Some(t) = transient {
            related |= self.transient_descendants(t).contains(&focused);
            let mut cur = self.state.windows.get(&focused).and_then(|w| w.transient_for);
            let mut hops = 0;
            while let (Some(c), false) = (cur, related || hops > 16) {
                related = c == t;
                cur = self.state.windows.get(&c).and_then(|w| w.transient_for);
                hops += 1;
            }
        }
        let new_time = ewmh::user_time(&self.conn, &self.atoms, client);
        let focused_time = ewmh::user_time(&self.conn, &self.atoms, focused);
        let ok = ewmh::may_take_focus(new_time, focused_time, related);
        log::debug!("Focus for new {:#x}: user_time={:?}, active {:#x}={:?}, dialog={} → {}",
            client, new_time, focused, focused_time, related, ok);
        ok
    }

    /// Program je sam premjestio svoj prozor iz okvira (XEmbed, reparent u drugi prozor):
    /// WM ga više ne vodi — okvir se uklanja, a prozor ostaje programu.
    pub(super) fn on_reparent_notify(&mut self, ev: ReparentNotifyEvent) -> anyhow::Result<()> {
        let Some(ws) = self.state.windows.get(&ev.window) else { return Ok(()) };
        if ev.parent == ws.frame { return Ok(()); }       // naš vlastiti reparent u okvir
        log::info!("ReparentNotify: {:#x} moved out of the frame into {:#x} — no longer managed", ev.window, ev.parent);
        let _ = self.conn.change_save_set(SetMode::DELETE, ev.window);
        self.forget_client(ev.window)
    }

    pub(super) fn on_destroy_notify(&mut self, ev: DestroyNotifyEvent) -> anyhow::Result<()> {
        // Panel je nestao: vrati prostor koji je rezervisao
        if self.state.docks.remove(&ev.window).is_some() {
            self.state.dock_rects.remove(&ev.window);
            log::info!("Dock {:#x} removed", ev.window);
            self.refresh_work_area()?;
            return Ok(());
        }
        self.desktop_windows.remove(&ev.window);
        if self.state.windows.contains_key(&ev.window) {
            log::info!("DestroyNotify: removing {:#x}", ev.window);
            self.forget_client(ev.window)?;
        }
        Ok(())
    }

    /// Ukloni prozor iz stanja WM-a i uništi njegov okvir (prozor je nestao ili ga program odnio).
    pub(super) fn forget_client(&mut self, wid: Window) -> anyhow::Result<()> {
        if let Some(ws) = self.state.remove_window(wid) {
            self.shaped.remove(&ws.frame);
            self.frame_cursor.remove(&ws.frame);
            self.synth_geometry.remove(&wid);
            self.thumbs.remove(&wid);
            let _ = self.conn.destroy_window(ws.frame);
            // Fokus se prebacuje samo ako je nestao upravo fokusirani prozor
            if self.state.focused.is_none() {
                self.focus_next()?;
            }
            self.update_ewmh_client_list();
        }
        Ok(())
    }

    pub(super) fn on_configure_request(&mut self, ev: ConfigureRequestEvent) -> anyhow::Result<()> {
        let wid = ev.window;
        if let Some(ws) = self.state.windows.get(&wid) {
            // Maximize/fullscreen određuje WM; zahtev programa za drugom veličinom se odbija, ali program
            // MORA dobiti odgovor (ICCCM 4.1.5): GTK (LibreOffice, Firefox) inače prestaje da crta dok
            // ne stigne ConfigureNotify — prozor izgleda zaleđeno.
            if ws.maximized || ws.fullscreen {
                self.send_synthetic_configure(wid);
                return Ok(());
            }

            let frame = ws.frame;
            let th = if ws.undecorated { 0 } else { self.theme.titlebar_height };
            let new_w = if ev.value_mask.contains(ConfigWindow::WIDTH) {
                ev.width } else { ws.width };
            let new_h = if ev.value_mask.contains(ConfigWindow::HEIGHT) {
                ev.height } else { ws.height };
            let (mut new_w, mut new_h) = ws.hints.clamp(new_w, new_h);

            // Program sam pomera prozor (Qt `move()` iz svog naslova): položaj se tumači po `win_gravity`
            // (ICCCM 4.1.2.3). NorthWest (podrazumevano; Qt `move()`): tu ide okvir. Static: tu ide sam
            // prozor. Ranije se uvek uzimalo „Static“, pa je prozor pri vučenju skočio za debljinu okvira
            // (BUG-009). Dok WM sam vuče prozor, zahtev se ignoriše.
            let vm = ev.value_mask;
            let bw = self.theme.border_width as i16;
            let busy = self.drag.is_some() || self.resize.is_some();
            // ograničeno da računanje okvira (i16) ne prelije ni kod divljih koordinata
            let lim = ewmh::MAX_CLIENT as i32;
            let (side, top, bottom) = (FRAME_PAD as i32 + bw as i32, th as i32 + bw as i32, FRAME_PAD as i32 + bw as i32);
            let gravity = ws.hints.gravity;
            let mut new_x = if vm.contains(ConfigWindow::X) && !busy {
                Some(ewmh::frame_pos_for_gravity(gravity, ev.x as i32, side, side, true).clamp(-lim, lim) as i16) } else { None };
            let mut new_y = if vm.contains(ConfigWindow::Y) && !busy {
                Some(ewmh::frame_pos_for_gravity(gravity, ev.y as i32, top, bottom, false).clamp(-lim, lim) as i16) } else { None };
            // Program ne smije sakriti naslovnu traku ni izgurati prozor van ekrana (Qt dijalog koji
            // sam sebe stavi na (0, 0) — naslov bi završio iznad ekrana). Kao u Mutteru/KWin-u.
            if !busy {
                let (cur_x, cur_y) = (ws.x, ws.y);
                let full = |w: u16, h: u16| (w as i32 + 2 * FRAME_PAD as i32 + 2 * bw as i32,
                                             h as i32 + th as i32 + FRAME_PAD as i32 + 2 * bw as i32);
                let (cw, ch) = full(ws.width, ws.height);
                let (nw, nh) = full(new_w, new_h);
                let (tx, ty) = (new_x.unwrap_or(cur_x) as i32, new_y.unwrap_or(cur_y) as i32);
                let work = self.state.work_area_at(tx + nw / 2, ty + nh / 2);
                let was_inside = {
                    let (wx, wy, ww, wh) = self.state.work_area_at(cur_x as i32 + cw / 2, cur_y as i32 + ch / 2);
                    cur_x >= wx && cur_y >= wy
                        && cur_x as i32 + cw <= wx as i32 + ww as i32 && cur_y as i32 + ch <= wy as i32 + wh as i32
                };
                // prozor koji je bio ceo na ekranu ne sme ni veličinom da pređe radnu površinu
                // (inače završi ispod panela); min-hint programa ima prednost
                if was_inside {
                    let max_w = (work.2 as i32 - (nw - new_w as i32)).max(1) as u16;
                    let max_h = (work.3 as i32 - (nh - new_h as i32)).max(1) as u16;
                    if new_w > max_w || new_h > max_h {
                        let fitted = ws.hints.clamp(new_w.min(max_w), new_h.min(max_h));
                        log::info!("Window {:#x} asks for {}x{} — larger than the work area, {}x{}", wid, new_w, new_h, fitted.0, fitted.1);
                        new_w = fitted.0;
                        new_h = fitted.1;
                    }
                }
                let (nw, nh) = full(new_w, new_h);
                let (cx, cy) = super::windows::constrain_frame((tx, ty, nw, nh), work, th as i32 + bw as i32, was_inside);
                if (cx, cy) != (tx, ty) {
                    log::info!("Window {:#x} asks for its frame at ({}, {}) — clamped to ({}, {})", wid, tx, ty, cx, cy);
                }
                if (cx, cy) != (cur_x as i32, cur_y as i32) || new_x.is_some() || new_y.is_some() {
                    new_x = Some(cx as i16);
                    new_y = Some(cy as i16);
                }
            }

            self.conn.configure_window(wid,
                &ConfigureWindowAux::new().width(new_w as u32).height(new_h as u32))?;
            let mut aux = ConfigureWindowAux::new()
                .width(new_w as u32 + 2 * FRAME_PAD as u32)
                .height(new_h as u32 + th + FRAME_PAD as u32);
            if let Some(x) = new_x { aux = aux.x(x as i32); }
            if let Some(y) = new_y { aux = aux.y(y as i32); }
            self.conn.configure_window(frame, &aux)?;

            if let Some(ws) = self.state.windows.get_mut(&wid) {
                ws.width = new_w; ws.height = new_h;
                if let Some(x) = new_x { ws.x = x; }
                if let Some(y) = new_y { ws.y = y; }
            }
            self.send_synthetic_configure(wid);
        } else {
            self.conn.configure_window(wid, &ConfigureWindowAux::from_configure_request(&ev))?;
        }
        Ok(())
    }

    pub(super) fn on_client_message(&mut self, ev: ClientMessageEvent) -> anyhow::Result<()> {
        if ev.format != 32 { return Ok(()); }
        let a = self.atoms;
        let w = ev.window;
        let t = ev.type_;
        let d = ev.data.as_data32();

        if t == a._WAVEWM_OSD {
            // pozadinska nit javlja novu glasnoću/svjetlinu (d[0] = vrsta) ili „skloni traku“ (d[0] = 0)
            match crate::osd::Kind::from_u32(d[0]) {
                Some(kind) => {
                    let screen = self.conn.setup().roots[self.screen_num].clone();
                    let area = self.pointer_work_area();
                    self.osd.show(&self.conn, &screen, self.screen_num, &self.theme, area, kind, d[1], d[2] != 0)?;
                }
                None => self.osd.hide_if(&self.conn, d[3]),
            }
            return Ok(());
        }
        if t == a._NET_REQUEST_FRAME_EXTENTS {
            // Pre mapiranja program (Java/AWT, GTK) pita kolika će biti debljina okvira: odgovor je
            // procena po _MOTIF_WM_HINTS. Java bez odgovora čeka i usporava otvaranje (BUG-004).
            let undecorated = ewmh::read_undecorated(&self.conn, &a, w);
            let th = if undecorated { 0 } else { self.theme.titlebar_height };
            let bw = self.theme.border_width;
            let side = FRAME_PAD as u32 + bw;
            log::info!("_NET_REQUEST_FRAME_EXTENTS {:#x}", w);
            let _ = ewmh::set_frame_extents(&self.conn, w, &a, side, side, th + bw, side);
            return Ok(());
        }
        if t == a._WAVEWM_WEATHER {
            // pozadinska nit je preuzela vrijeme: otvoren runner ga prikazuje odmah
            return self.runner.weather_updated(&self.conn, &self.theme);
        }
        if t == a._NET_ACTIVE_WINDOW {
            // data[0] = izvor: 1 = program, 2 = panel/pager. Program ne smije sam vratiti minimizovan
            // prozor (Electron/Chromium šalje aktivaciju odmah nakon minimizacije: prozor bi samo
            // "trepnuo"); samo ga označimo da traži pažnju. Panel i Alt+Tab vraćaju kao i prije.
            let minimized = self.state.windows.get(&w).is_some_and(|ws| ws.minimized);
            log::info!("_NET_ACTIVE_WINDOW {:#x} source={} minimized={}", w, d[0], minimized);
            if self.desktop_windows.contains(&w) {
                // klik na ikonice radne površine: tastatura ide njima (F2, Delete, Enter…)
                self.focus_desktop(w)?;
            } else if d[0] == 1 && (minimized || self.state.showing_desktop) {
                // isto i za „prikaži radnu površinu“ (Win+D): Electron (Claude) bi inače odmah
                // vratio sve prozore — trepne i ostane
                self.set_attention(w, true)?;
            } else {
                // taskbar klik: podigni, vrati iz minimizacije, fokusiraj
                self.activate_window(w)?;
            }
        } else if t == a.WM_CHANGE_STATE {
            log::info!("WM_CHANGE_STATE {:#x} state={}", w, d[0]);
            // ICCCM: IconicState (3) = minimizuj
            if d[0] == 3 && self.state.windows.contains_key(&w) {
                self.minimize_window(w)?;
            }
        } else if t == a._NET_WM_STATE {
            self.on_net_wm_state(w, d)?;
        } else if t == a._NET_CLOSE_WINDOW {
            if self.state.windows.contains_key(&w) {
                self.close_window(w)?;
            }
        } else if t == a._NET_CURRENT_DESKTOP {
            self.switch_workspace(d[0] as usize)?;
        } else if t == a._NET_WM_DESKTOP {
            if self.state.windows.contains_key(&w) {
                if d[0] == ewmh::ALL_DESKTOPS {
                    self.set_sticky(w, true)?;
                } else {
                    self.set_sticky(w, false)?;
                    self.move_to_workspace(w, d[0] as usize)?;
                }
            }
        } else if t == a.WM_PROTOCOLS && d[0] == a._NET_WM_PING {
            // odgovor programa na ping stiže na root; klijent je u data[2]
            self.on_pong(d[2])?;
        } else if t == a._NET_WM_MOVERESIZE {
            self.start_move_resize(w, d[0] as i32 as i16, d[1] as i32 as i16, d[2])?;
        } else if t == a._NET_SHOWING_DESKTOP {
            self.set_showing_desktop(d[0] != 0)?;
        }
        Ok(())
    }

    /// `_NET_WM_STATE`: data[0] = akcija (0 ukloni, 1 dodaj, 2 prebaci), data[1..=2] = svojstva.
    pub(super) fn on_net_wm_state(&mut self, wid: Window, d: [u32; 5]) -> anyhow::Result<()> {
        let (cur_max, cur_full, cur_above, cur_attn, cur_sticky, cur_skip_tb, cur_skip_pg) = match self.state.windows.get(&wid) {
            Some(ws) => (ws.maximized, ws.fullscreen, ws.above, ws.attention, ws.sticky, ws.skip_taskbar, ws.skip_pager),
            None => return Ok(()),
        };
        let a = self.atoms;
        let props = [d[1], d[2]];
        log::info!("_NET_WM_STATE {:#x} action={} properties={:?}", wid, d[0], props);
        let target = |cur: bool| match d[0] { 0 => false, 1 => true, 2 => !cur, _ => cur };

        if props.iter().any(|&p| {
            p == a._NET_WM_STATE_MAXIMIZED_VERT || p == a._NET_WM_STATE_MAXIMIZED_HORZ
        }) {
            self.set_maximized(wid, target(cur_max))?;
        }
        if props.contains(&a._NET_WM_STATE_FULLSCREEN) {
            self.set_fullscreen(wid, target(cur_full))?;
        }
        if props.contains(&a._NET_WM_STATE_ABOVE) {
            let above = target(cur_above);
            if let Some(ws) = self.state.windows.get_mut(&wid) { ws.above = above; }
            self.sync_wm_state(wid)?;
            if above { self.raise_window(wid)?; }
        }
        if props.contains(&a._NET_WM_STATE_DEMANDS_ATTENTION) {
            self.set_attention(wid, target(cur_attn))?;
        }
        if props.contains(&a._NET_WM_STATE_STICKY) {
            self.set_sticky(wid, target(cur_sticky))?;
        }
        if props.contains(&a._NET_WM_STATE_HIDDEN) {
            // Chromium/Electron minimiziraju ovom porukom (uz ili umjesto WM_CHANGE_STATE)
            let hidden = self.state.windows.get(&wid).is_some_and(|w| w.minimized);
            match target(hidden) {
                true if !hidden => self.minimize_window(wid)?,
                false if hidden => self.restore_window(wid)?,
                _ => {}
            }
        }
        let skip_tb = props.contains(&a._NET_WM_STATE_SKIP_TASKBAR);
        let skip_pg = props.contains(&a._NET_WM_STATE_SKIP_PAGER);
        if skip_tb || skip_pg {
            if let Some(ws) = self.state.windows.get_mut(&wid) {
                if skip_tb { ws.skip_taskbar = target(cur_skip_tb); }
                if skip_pg { ws.skip_pager = target(cur_skip_pg); }
            }
            self.sync_wm_state(wid)?;
        }
        Ok(())
    }

    pub(super) fn on_property_notify(&mut self, ev: PropertyNotifyEvent) -> anyhow::Result<()> {
        let a = self.atoms;

        // Aplikacija za postavke traži reload (promjena svojstva _WAVEWM_RELOAD na rootu)
        if ev.atom == a._WAVEWM_RELOAD && ev.window == self.conn.setup().roots[self.screen_num].root {
            return self.reload_all();
        }
        // `wavewm --wallpaper next`: sledeća slika pozadine
        if ev.atom == a._WAVEWM_WALLPAPER && ev.window == self.conn.setup().roots[self.screen_num].root {
            crate::wallpaper::next(&self.config.appearance.wallpaper);
            return Ok(());
        }
        // `wavewm --wallpaper set SLIKA` je već upisao izbor u stanje: iscrtaj trenutne slike ponovo
        if ev.atom == a._WAVEWM_WALLPAPER_SET && ev.window == self.conn.setup().roots[self.screen_num].root {
            crate::wallpaper::refresh(&self.config.appearance.wallpaper);
            return Ok(());
        }
        // `wavewm --screen saver` (Postavke → Ekran → Probaj)
        if ev.atom == a._WAVEWM_SAVER_NOW && ev.window == self.conn.setup().roots[self.screen_num].root {
            crate::screen::saver_now();
            return Ok(());
        }
        // istekao rok za odgovor na ping (tajmer-nit mijenja ovo svojstvo)
        if ev.atom == a._WAVEWM_PINGCHECK && ev.window == self.conn.setup().roots[self.screen_num].root {
            return self.check_pings();
        }
        // SIGTERM/SIGINT: nit sa signalima postavlja _WAVEWM_QUIT; izlaz je isti kao „quit“ prečica
        if ev.atom == a._WAVEWM_QUIT && ev.window == self.conn.setup().roots[self.screen_num].root {
            log::info!("Exit signal — shutting down.");
            self.quit = true;
            return Ok(());
        }

        // Panel promijenio strut (npr. druga visina ili ivica)
        if self.state.docks.contains_key(&ev.window) {
            if ev.atom == a._NET_WM_STRUT || ev.atom == a._NET_WM_STRUT_PARTIAL {
                let strut = ewmh::read_strut(&self.conn, &a, ev.window);
                self.state.docks.insert(ev.window, strut);
                if let Some(r) = self.window_rect(ev.window) { self.state.dock_rects.insert(ev.window, r); }
                self.refresh_work_area()?;
            }
            return Ok(());
        }

        if ev.atom == u32::from(AtomEnum::WM_HINTS) && self.state.windows.contains_key(&ev.window) {
            let urgent = ewmh::has_urgency_hint(&self.conn, ev.window);
            self.set_attention(ev.window, urgent)?;
            return Ok(());
        }

        // Program naknadno traži (ili odustaje od) vlastite naslovne trake
        if ev.atom == a._MOTIF_WM_HINTS && self.state.windows.contains_key(&ev.window) {
            if self.state.windows.get(&ev.window).is_some_and(|w| w.titlebar_forced.is_some()) {
                return Ok(());      // pravilo po aplikaciji ima prednost nad hintom programa
            }
            let undecorated = ewmh::read_undecorated(&self.conn, &a, ev.window);
            return self.set_undecorated(ev.window, undecorated);
        }

        if ev.atom == u32::from(AtomEnum::WM_NORMAL_HINTS) && self.state.windows.contains_key(&ev.window) {
            let hints = ewmh::read_size_hints(&self.conn, ev.window);
            if let Some(ws) = self.state.windows.get_mut(&ev.window) { ws.hints = hints; }
            return Ok(());
        }

        // Naslov: ostala svojstva (među njima i ona koja sam WM upisuje) ne traže iscrtavanje
        let is_title = ev.atom == a._NET_WM_NAME || ev.atom == u32::from(AtomEnum::WM_NAME);
        if is_title && self.state.windows.contains_key(&ev.window) {
            self.update_title(ev.window);
            let focused = self.state.focused == Some(ev.window);
            self.render_titlebar(ev.window, focused)?;
        }
        Ok(())
    }

    pub(super) fn on_focus_in(&mut self, ev: FocusInEvent) -> anyhow::Result<()> {
        let client = self.state.client_for_frame(ev.event).unwrap_or(ev.event);
        if self.state.windows.contains_key(&client) {
            self.state.focused = Some(client);
            self.render_titlebar(client, true)?;
        }
        Ok(())
    }

    pub(super) fn on_focus_out(&mut self, ev: FocusOutEvent) -> anyhow::Result<()> {
        // Qt popup meniji hvataju tastaturu (mode Grab/Ungrab): to nije stvarni gubitak fokusa
        if ev.mode != NotifyMode::NORMAL {
            return Ok(());
        }
        let client = self.state.client_for_frame(ev.event).unwrap_or(ev.event);
        if self.state.windows.contains_key(&client) {
            self.render_titlebar(client, false)?;
        }
        Ok(())
    }

    /// Dio frame-a je ponovo otkriven (workspace, restore, drugi prozor je otišao):
    /// titlebar se iscrtava iznova, a ne samo boja pozadine.
    pub(super) fn on_expose(&mut self, ev: ExposeEvent) -> anyhow::Result<()> {
        if ev.count != 0 {
            return Ok(());      // čekaj zadnji događaj iz niza
        }
        if self.runner.visible && self.runner.window() == Some(ev.window) {
            return self.runner.render(&self.conn, &self.theme);
        }
        if self.switcher.visible && self.switcher.window() == Some(ev.window) {
            return self.switcher.render(&self.conn, &self.theme);
        }
        if let Some(client) = self.state.client_for_frame(ev.window) {
            let focused = self.state.focused == Some(client);
            self.render_titlebar(client, focused)?;
        }
        Ok(())
    }

    pub(super) fn adopt_existing_windows(&mut self) -> anyhow::Result<()> {
        let root = self.root();
        let tree = self.conn.query_tree(root)?.reply()?;
        for &wid in &tree.children {
            let attrs = match self.conn.get_window_attributes(wid)?.reply() {
                Ok(a) => a, Err(_) => continue,
            };
            if attrs.override_redirect || attrs.map_state != MapState::VIEWABLE { continue; }
            log::info!("Adopting existing window {:#x}", wid);
            self.on_map_request(MapRequestEvent {
                response_type: 0, sequence: 0, parent: root, window: wid,
            })?;
        }
        Ok(())
    }

    pub(super) fn update_title(&mut self, wid: Window) {
        let title = read_title(&self.conn, &self.atoms, wid).unwrap_or_default();
        let class  = read_wm_class(&self.conn, wid).unwrap_or_default();
        if let Some(ws) = self.state.windows.get_mut(&wid) {
            ws.title = title; ws.wm_class = class;
        }
    }

    /// Ažuriraj _NET_CLIENT_LIST na root window-u.
    pub(super) fn update_ewmh_client_list(&self) {
        let root = self.root();
        // svi prozori, sa svih workspacea (EWMH); panel po _NET_WM_DESKTOP zna gdje je koji
        let windows: Vec<u32> = self.state
            .workspaces
            .iter()
            .flat_map(|w| w.windows.iter().copied())
            .filter(|id| self.state.windows.get(id).is_none_or(|w| !w.withdrawn))
            .collect();
        let _ = ewmh::update_client_list(&self.conn, root, &self.atoms, &windows);
        self.update_stacking();
        let _ = self.conn.flush();
    }

    /// `_NET_CLIENT_LIST_STACKING` po stvarnom redoslijedu na serveru (odozdo nagore).
    pub(super) fn update_stacking(&self) {
        let root = self.root();
        let Ok(reply) = self.conn.query_tree(root).map_err(anyhow::Error::from)
            .and_then(|c| Ok(c.reply()?)) else { return };
        let mut order = ewmh::stacking_from_children(&reply.children, &self.state.frame_to_client);
        order.retain(|id| self.state.windows.get(id).is_none_or(|w| !w.withdrawn));
        let _ = ewmh::update_client_stacking(&self.conn, root, &self.atoms, &order);
    }

    /// „Na svim radnim prostorima“ uključeno/isključeno. Prozor ostaje vidljiv pri promjeni prostora.
    pub(super) fn set_sticky(&mut self, wid: Window, on: bool) -> anyhow::Result<()> {
        match self.state.windows.get_mut(&wid) {
            Some(ws) if ws.sticky != on => ws.sticky = on,
            _ => return Ok(()),
        }
        let value = if on { ewmh::ALL_DESKTOPS } else { self.state.current_workspace as u32 };
        let _ = ewmh::set_wm_desktop_raw(&self.conn, wid, &self.atoms, value);
        log::info!("Window {:#x} {}", wid, if on { "na svim prostorima" } else { "samo na ovom prostoru" });
        self.sync_wm_state(wid)
    }

    /// Program je odgovorio na `_NET_WM_PING`.
    pub(super) fn on_pong(&mut self, client: Window) -> anyhow::Result<()> {
        let was_hung = match self.state.windows.get_mut(&client) {
            Some(ws) => { ws.ping_sent = None; std::mem::replace(&mut ws.unresponsive, false) }
            None => return Ok(()),
        };
        if was_hung {
            log::info!("Window {:#x} responds again", client);
            let focused = self.state.focused == Some(client);
            self.render_titlebar(client, focused)?;
        }
        Ok(())
    }

    /// Prozori kojima ping nije odgovoren u roku označavaju se kao „ne odgovara“.
    pub(super) fn check_pings(&mut self) -> anyhow::Result<()> {
        let now = std::time::Instant::now();
        let hung: Vec<Window> = self.state.windows.values()
            .filter(|w| !w.unresponsive && !w.withdrawn && w.ping_overdue(now, PING_TIMEOUT))
            .map(|w| w.id).collect();
        for wid in hung {
            if let Some(ws) = self.state.windows.get_mut(&wid) { ws.unresponsive = true; }
            log::warn!("Window {:#x} does not answer the ping — the next close kills it", wid);
            let focused = self.state.focused == Some(wid);
            self.render_titlebar(wid, focused)?;
        }
        Ok(())
    }
}
