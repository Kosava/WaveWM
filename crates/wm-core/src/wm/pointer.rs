// crates/wm-core/src/wm/pointer.rs

//! Miš: klikovi na titlebar i ivice, pomeranje i promena veličine, kursori ivica.

use super::*;

impl WindowManager {
    pub(super) fn on_button_press(&mut self, ev: ButtonPressEvent) -> anyhow::Result<()> {
        // runner / Alt+Tab su otvoreni: klik je njihov (ili ih zatvara)
        if (self.runner.visible || self.switcher.visible) && self.overlay_click(&ev)? {
            // klik u prozoru sa SYNC grabom (frame) mora se pustiti dalje ili bi miš stao
            let _ = self.conn.allow_events(Allow::REPLAY_POINTER, ev.time);
            return Ok(());
        }
        // Desni klik na prazan root (ne na prozor, ne na ikonicu): meni radne površine.
        // Otvoren meni se zatvara na svaki sljedeći klik bilo gdje (Qt popup to ne radi uvijek
        // pouzdano kad klik završi kod drugog klijenta); desni klik na root tada samo zatvara meni.
        let root_menu_click = ev.event == self.root() && ev.child == x11rb::NONE && ev.detail == 3;
        if self.menu_open {
            self.menu_open = false;
            let _ = spawn_shell("pkill -x wavewm-menu");
            if root_menu_click { return Ok(()); }
        }
        if root_menu_click {
            let cmd = self.config.general.root_menu_command.trim().to_string();
            if !cmd.is_empty() && !self.runner.visible && !self.switcher.visible {
                log::debug!("Root menu: {}", cmd);
                let _ = spawn_shell(&cmd);
                self.menu_open = true;
            }
            return Ok(());
        }
        // Klik u klijentskom dijelu stiže kroz pasivni grab (vidi grab_button): fokusiraj
        // prozor pa klik ponovi klijentu. Sve ostalo (titlebar, ivice) obradi WM, pointer se
        // samo odmrzne.
        let in_client = self.state.client_for_frame(ev.event) == Some(ev.child);
        // Alt + lijevi klik pomjera prozor, Alt + desni mijenja veličinu (bilo gdje u prozoru).
        let mods = ev.state.bits() & 0xff;
        let alt_only = mods & Mods::ALT != 0 && mods & (Mods::SUPER | Mods::CTRL | Mods::SHIFT) == 0;
        if alt_only && (ev.detail == 1 || ev.detail == 3) {
            let result = self.on_alt_drag(ev);
            let _ = self.conn.allow_events(Allow::ASYNC_POINTER, CURRENT_TIME);
            return result;
        }
        let result = if in_client {
            self.on_client_area_click(ev.event, ev.detail)
        } else {
            self.handle_button_press(ev)
        };
        let mode = if in_client { Allow::REPLAY_POINTER } else { Allow::ASYNC_POINTER };
        let _ = self.conn.allow_events(mode, CURRENT_TIME);
        result
    }

    /// Alt+klik: pomjeranje (lijevi) ili promjena veličine (desni, od najbližeg ugla).
    fn on_alt_drag(&mut self, ev: ButtonPressEvent) -> anyhow::Result<()> {
        let Some(client) = self.state.client_for_frame(ev.event) else { return Ok(()) };
        self.focus_window(client)?;
        self.raise_window(client)?;
        let (fw, fh, restore) = match self.state.windows.get(&client) {
            Some(ws) => {
                let th = if ws.undecorated { 0 } else { self.theme.titlebar_height as i16 };
                (ws.width as i16 + 2 * FRAME_PAD as i16,
                 ws.height as i16 + th + FRAME_PAD as i16,
                 ws.maximized || ws.snap.is_some())
            }
            None => return Ok(()),
        };
        if ev.detail == 1 {
            if restore {
                // maksimizovan/zalijepljen prozor se vraća čim se miš pomakne
                let (fx, fy) = self.state.windows.get(&client).map_or((0, 0), |w| (w.x, w.y));
                self.begin_drag(client, ev.event, ev.root_x, ev.root_y, fx, fy, Some((ev.event_x, ev.event_y)))?;
                return Ok(());
            }
            self.start_move_resize(client, ev.root_x, ev.root_y, 8)
        } else {
            self.detach_snap(client);
            let right = ev.event_x * 2 >= fw;
            let bottom = ev.event_y * 2 >= fh;
            let dir = match (right, bottom) {
                (false, false) => 0,   // TopLeft
                (true, false)  => 2,   // TopRight
                (true, true)   => 4,   // BottomRight
                (false, true)  => 6,   // BottomLeft
            };
            self.start_move_resize(client, ev.root_x, ev.root_y, dir)
        }
    }

    /// Pokreni drag prozora (pointer grab + stanje).
    fn begin_drag(&mut self, client: Window, frame: Window, x_root: i16, y_root: i16, frame_x: i16, frame_y: i16,
                  restore: Option<(i16, i16)>)
        -> anyhow::Result<()>
    {
        self.conn.grab_pointer(
            false, frame,
            EventMask::BUTTON_RELEASE | EventMask::POINTER_MOTION,
            GrabMode::ASYNC, GrabMode::ASYNC,
            x11rb::NONE, x11rb::NONE, CURRENT_TIME,
        )?;
        self.drag = Some(DragState { client, frame, start_x: x_root, start_y: y_root, frame_x, frame_y, restore });
        let drag_cur = self.cursors.drag;
        self.set_frame_cursor(frame, drag_cur);
        log::debug!("Drag started for {:#x}", client);
        Ok(())
    }

    pub(super) fn on_client_area_click(&mut self, frame: Window, btn: u8) -> anyhow::Result<()> {
        // točkić (4–7) ne mijenja fokus
        if btn > 3 || !self.config.general.click_to_focus {
            return Ok(());
        }
        if let Some(client) = self.state.client_for_frame(frame) {
            if self.state.focused != Some(client) {
                self.focus_window(client)?;
            }
            self.raise_window(client)?;
        }
        Ok(())
    }

    pub(super) fn handle_button_press(&mut self, ev: ButtonPressEvent) -> anyhow::Result<()> {
        let frame  = ev.event;
        let btn    = ev.detail;
        let x_root = ev.root_x;
        let y_root = ev.root_y;
        let x_win  = ev.event_x;
        let y_win  = ev.event_y;

        // Pronađi client za ovaj frame
        let client = match self.state.client_for_frame(frame) {
            Some(c) => c,
            None => {
                if self.state.windows.contains_key(&frame) {
                    self.focus_window(frame)?;
                    self.raise_window(frame)?;
                }
                return Ok(());
            }
        };

        self.focus_window(client)?;
        self.raise_window(client)?;

        let th = self.tb_h(client) as i16;

        // ── Provjeri resize zonu (ivice frame-a) ──────────────────────────────
        if btn == 1 {
            if let Some(ws) = self.state.windows.get(&client) {
                let fw = ws.width as i16 + 2 * FRAME_PAD as i16;
                let fh = ws.height as i16 + th + FRAME_PAD as i16;
                let fixed = ws.maximized || ws.fullscreen || ws.hints.is_fixed();

                if let Some(edge) = detect_resize_edge(x_win, y_win, fw, fh)
                    .filter(|_| !fixed)
                {
                    self.detach_snap(client);
                    let ws = self.state.windows.get(&client).expect("prozor postoji");
                    // Počni resize
                    self.conn.grab_pointer(
                        false, frame,
                        EventMask::BUTTON_RELEASE | EventMask::POINTER_MOTION,
                        GrabMode::ASYNC, GrabMode::ASYNC,
                        x11rb::NONE, x11rb::NONE, CURRENT_TIME,
                    )?;

                    self.resize = Some(ResizeState {
                        client, frame, edge,
                        start_x: x_root, start_y: y_root,
                        start_frame_x: ws.x, start_frame_y: ws.y,
                        start_w: ws.width, start_h: ws.height,
                    });
                    log::debug!("Resize started: {:?} for {:#x}", edge, client);
                    return Ok(());
                }
            }
        }

        // ── Titlebar zona ─────────────────────────────────────────────────────
        if y_win < th {
            if let Some(ws) = self.state.windows.get(&client) {
                let w = (ws.width + 2 * FRAME_PAD) as f64;   // titlebar je široka koliko frame
                if btn == 1 {
                    match wm_titlebar::button_at(w, th as f64, x_win as f64, y_win as f64) {
                        Some(TitleButton::Close) => {
                            log::info!("Close button clicked for {:#x}", client);
                            self.close_window(client)?;
                            return Ok(());
                        }
                        Some(TitleButton::Minimize) => {
                            log::info!("Minimize button clicked for {:#x}", client);
                            self.minimize_window(client)?;
                            return Ok(());
                        }
                        Some(TitleButton::Maximize) => {
                            log::info!("Maximize button clicked for {:#x}", client);
                            self.toggle_maximize(client)?;
                            return Ok(());
                        }
                        None => {}
                    }
                }
            }

            if btn == 1 {
                // Dvoklik na titlebar: maksimizuj / vrati
                let dbl = matches!(self.last_click, Some((f, t)) if f == frame && ev.time.wrapping_sub(t) <= DOUBLE_CLICK_MS);
                if dbl {
                    self.last_click = None;
                    return self.toggle_maximize(client);
                }
                self.last_click = Some((frame, ev.time));

                // Drag po titlebaru; fullscreen se ne pomjera, a maksimizovan/zalijepljen se prvo vraća
                let (fullscreen, restore, fx, fy) = match self.state.windows.get(&client) {
                    Some(ws) => (ws.fullscreen, ws.maximized || ws.snap.is_some(), ws.x, ws.y),
                    None => return Ok(()),
                };
                if fullscreen {
                    return Ok(());
                }
                let pending = if restore { Some((x_win, y_win)) } else { None };
                self.begin_drag(client, frame, x_root, y_root, fx, fy, pending)?;
            } else if btn == 3 {
                self.open_window_menu(client);
            }
        }
        Ok(())
    }

    /// Meni desnog klika na titlebar: `wavewm-menu` sa stavkama koje zovu `wavewm --ctl …`
    /// (standardne EWMH poruke), pa meni ne treba poseban kanal prema WM-u.
    fn open_window_menu(&mut self, client: Window) {
        let Some(ws) = self.state.windows.get(&client) else { return };
        let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_else(|_| "wavewm".into());
        let q = |s: &str| format!("'{}'", s.replace('\'', "'\\''"));
        let ctl = |args: &str| format!("{} --ctl {} {:#x}", q(&exe), args, client);
        let mark = |on: bool| if on { "✓ " } else { "" };
        let mut entries = vec![
            format!("{}|{}", tr!("Minimize"), ctl("minimize")),
            format!("{}|{}", if ws.maximized { "Vrati" } else { "Maksimizuj" }, ctl("maximize")),
            format!("{}Uvijek iznad|{}", mark(ws.above), ctl("above")),
            format!("{}Na svim radnim prostorima|{}", mark(ws.sticky), ctl("sticky")),
        ];
        if self.state.workspaces.len() > 1 {
            entries.push("-".into());
            for (i, w) in self.state.workspaces.iter().enumerate() {
                if i != ws.desktop {
                    // „|“ dijeli naziv i komandu u stavci menija: u imenu prostora se zamjenjuje
                    entries.push(format!("{}|{}", tr!("Move to: %1", w.name.replace('|', "¦")), ctl(&format!("desktop {}", i + 1))));
                }
            }
        }
        entries.push("-".into());
        entries.push(format!("{}|{}", tr!("Close"), ctl("close")));

        let args: Vec<String> = entries.iter().map(|e| format!("--entry {}", q(e))).collect();
        let _ = spawn_shell(&format!("pkill -x wavewm-menu; exec wavewm-menu {}", args.join(" ")));
        self.menu_open = true;
    }

    pub(super) fn on_enter_notify(&mut self, ev: EnterNotifyEvent) -> anyhow::Result<()> {
        if !self.config.general.focus_follows_mouse
            || ev.mode != NotifyMode::NORMAL
            || ev.detail == NotifyDetail::INFERIOR
            || self.drag.is_some() || self.resize.is_some()
            || self.switcher.visible || self.runner.visible
            || self.state.showing_desktop
        {
            return Ok(());
        }
        if let Some(client) = self.state.client_for_frame(ev.event) {
            // skriven prozor (minimizovan ili sa drugog radnog prostora) ne može dobiti fokus
            let hidden = self.state.windows.get(&client)
                .is_none_or(|w| w.minimized || (w.desktop != self.state.current_workspace && !w.sticky));
            if !hidden && self.state.focused != Some(client) {
                self.focus_window(client)?;
            }
        }
        Ok(())
    }

    /// Miš je napustio ivicu okvira (ušao u program ili izašao napolje): okvir vraća običan kursor.
    /// Program koji ne postavlja svoj kursor nasleđuje kursor okvira — bez ovoga bi strelica za
    /// promenu veličine ostala i unutar prozora (BUG-005). Za vreme vučenja kursor ostaje.
    pub(super) fn on_leave_notify(&mut self, ev: LeaveNotifyEvent) -> anyhow::Result<()> {
        if self.drag.is_some() || self.resize.is_some() || ev.mode != NotifyMode::NORMAL {
            return Ok(());
        }
        if self.state.client_for_frame(ev.event).is_some() {
            let normal = self.cursors.normal;
            self.set_frame_cursor(ev.event, normal);
        }
        Ok(())
    }

    pub(super) fn on_button_release(&mut self, ev: ButtonReleaseEvent) -> anyhow::Result<()> {
        // Prozor pušten uz ivicu monitora: zalijepi ga (ili maksimizuj pri vrhu)
        let dragged = self.drag.as_ref().filter(|_| self.motions > 0).map(|d| d.client);
        self.end_pointer_operation()?;
        if let (Some(client), true) = (dragged, self.config.general.snap_on_drag) {
            let mon = self.state.monitor_at(ev.root_x as i32, ev.root_y as i32);
            let rect = self.state.monitors[mon];
            match Snap::for_pointer(ev.root_x, ev.root_y, rect, SNAP_EDGE) {
                Some(Some(zone)) => self.snap_window(client, zone)?,
                Some(None)       => self.set_maximized(client, true)?,
                None => {}
            }
        }
        Ok(())
    }

    /// Prozor koji je maksimizovan ili zalijepljen vraća se na zapamćenu veličinu tako da
    /// pokazivač ostane na istom relativnom mjestu titlebara. Vraća novi položaj frame-a.
    fn restore_for_drag(&mut self, client: Window, x_root: i16, y_root: i16, x_win: i16, y_win: i16)
        -> anyhow::Result<(i16, i16)>
    {
        let (fx, fy) = match self.state.windows.get_mut(&client) {
            Some(ws) => {
                let old_fw = (ws.width + 2 * FRAME_PAD).max(1) as f64;
                let (_, _, nw, nh) = ws.normal.unwrap_or((ws.x, ws.y, ws.width, ws.height));
                let new_fw = (nw + 2 * FRAME_PAD) as f64;
                let fx = x_root - ((x_win.max(0) as f64 / old_fw) * new_fw) as i16;
                let fy = y_root - y_win;
                ws.normal = Some((fx, fy, nw, nh));
                ws.maximized = false;
                ws.snap = None;
                (fx, fy)
            }
            None => return Ok((0, 0)),
        };
        self.apply_layout(client)?;
        Ok((fx, fy))
    }

    /// Ručna promjena veličine zalijepljenog prozora: sadašnja geometrija postaje „normalna“.
    fn detach_snap(&mut self, client: Window) {
        if let Some(ws) = self.state.windows.get_mut(&client) {
            if ws.snap.take().is_some() {
                ws.normal = Some((ws.x, ws.y, ws.width, ws.height));
            }
        }
    }

    /// Završi pomjeranje/promjenu veličine (otpuštena tipka ili `_NET_WM_MOVERESIZE` cancel).
    pub(super) fn end_pointer_operation(&mut self) -> anyhow::Result<()> {
        if let Some(drag) = self.drag.take() {
            // Vrati normalni cursor nakon draga
            let normal = self.cursors.normal;
            self.set_frame_cursor(drag.frame, normal);
            self.conn.ungrab_pointer(CURRENT_TIME)?;
            log::debug!("Drag finished ({} motion events handled)", self.motions);
            self.motions = 0;
        }
        if let Some(rs) = self.resize.take() {
            // Vrati normalni cursor nakon resizea
            let normal = self.cursors.normal;
            self.set_frame_cursor(rs.frame, normal);
            self.conn.ungrab_pointer(CURRENT_TIME)?;
            log::debug!("Resize finished ({} motion events handled)", self.motions);
            self.motions = 0;
        }
        Ok(())
    }

    pub(super) fn on_motion_notify(&mut self, ev: MotionNotifyEvent) -> anyhow::Result<()> {
        if (self.runner.visible || self.switcher.visible) && self.overlay_motion(&ev)? {
            return Ok(());
        }
        // ── Drag ──────────────────────────────────────────────────────────────
        if self.drag.is_some() || self.resize.is_some() {
            self.motions += 1;
        }
        if let Some(mut drag) = self.drag.clone() {
            if let Some((x_win, y_win)) = drag.restore {
                if (ev.root_x - drag.start_x).abs() + (ev.root_y - drag.start_y).abs() < DRAG_THRESHOLD {
                    return Ok(());       // još je klik, ne vučenje
                }
                let (fx, fy) = self.restore_for_drag(drag.client, drag.start_x, drag.start_y, x_win, y_win)?;
                drag.restore = None;
                drag.frame_x = fx;
                drag.frame_y = fy;
                self.drag = Some(drag.clone());
            }
            let dx    = ev.root_x - drag.start_x;
            let dy    = ev.root_y - drag.start_y;
            let (wax, way, waw, wah) = self.state.work_bounds();
            // prozor ostaje dokle god se vidi dio titlebara unutar radne površine
            let new_x = (drag.frame_x + dx)
                .max(wax)
                .min(wax + waw as i16 - 50);
            let new_y = (drag.frame_y + dy)
                .max(way)
                .min(way + wah as i16 - 20);

            self.conn.configure_window(
                drag.frame,
                &ConfigureWindowAux::new().x(new_x as i32).y(new_y as i32),
            )?;
            if let Some(ws) = self.state.windows.get_mut(&drag.client) {
                ws.x = new_x; ws.y = new_y;
            }
            return Ok(());
        }

        // ── Cursor update (bez drag/resize) ──────────────────────────────────
        // Provjeri da li smo na ivici nekog frame-a i promijeni cursor
        let hovered_frame = ev.event;
        if let Some(client) = self.state.client_for_frame(hovered_frame) {
            if let Some(ws) = self.state.windows.get(&client) {
                let th  = if ws.undecorated { 0 } else { self.theme.titlebar_height as i16 };
                let fw  = ws.width as i16 + 2 * FRAME_PAD as i16;
                let fh  = ws.height as i16 + th + FRAME_PAD as i16;
                let mx  = ev.event_x;
                let my  = ev.event_y;
                let cur = if ws.maximized || ws.fullscreen {
                    self.cursors.normal
                } else {
                    self.cursor_for_position(mx, my, fw, fh)
                };
                self.set_frame_cursor(hovered_frame, cur);
            }
        }

        // ── Resize ────────────────────────────────────────────────────────────
        if let Some(rs) = self.resize.clone() {
            let dx = ev.root_x - rs.start_x;
            let dy = ev.root_y - rs.start_y;
            let th = self.tb_h(rs.client);
            let min_size: u16 = 80;

            let (new_x, new_y, new_w, new_h) = calc_resize(
                rs.edge,
                rs.start_frame_x, rs.start_frame_y,
                rs.start_w, rs.start_h,
                dx, dy, min_size,
            );
            // min/max i korak iz WM_NORMAL_HINTS; pri vučenju lijeve/gornje ivice frame se
            // pomjera tako da suprotna ivica ostane na mjestu
            let hints = self.state.windows.get(&rs.client).map(|w| w.hints).unwrap_or_default();
            let (hw, hh) = hints.constrain(new_w, new_h, min_size);
            let new_x = new_x + (new_w as i16 - hw as i16) * rs.edge.moves_left();
            let new_y = new_y + (new_h as i16 - hh as i16) * rs.edge.moves_top();
            let (new_w, new_h) = (hw, hh);

            let frame_w = new_w + 2 * FRAME_PAD;
            let frame_h = new_h + th + FRAME_PAD;

            // Pomjeri i resize frame
            self.conn.configure_window(
                rs.frame,
                &ConfigureWindowAux::new()
                    .x(new_x as i32).y(new_y as i32)
                    .width(frame_w as u32).height(frame_h as u32),
            )?;
            // Resize klijent
            self.conn.configure_window(
                rs.client,
                &ConfigureWindowAux::new()
                    .width(new_w as u32).height(new_h as u32),
            )?;
            // Ažuriraj state
            if let Some(ws) = self.state.windows.get_mut(&rs.client) {
                ws.x = new_x; ws.y = new_y;
                ws.width = new_w; ws.height = new_h;
            }
            // Re-render titlebar sa novom širinom
            self.render_titlebar(rs.client, true)?;
        }
        Ok(())
    }

    /// `_NET_WM_MOVERESIZE`: program traži da WM započne pomjeranje ili promjenu veličine
    /// (npr. aplikacije sa vlastitim titlebarom). direction: 0..7 = ivice/uglovi, 8 = pomjeranje,
    /// 11 = prekini.
    pub(super) fn start_move_resize(&mut self, wid: Window, x_root: i16, y_root: i16, direction: u32) -> anyhow::Result<()> {
        if direction == 11 {
            return self.end_pointer_operation();
        }
        if self.drag.is_some() || self.resize.is_some() {
            return Ok(());
        }
        let (frame, fx, fy, w, h, blocked, fixed) = match self.state.windows.get(&wid) {
            Some(ws) => (ws.frame, ws.x, ws.y, ws.width, ws.height,
                         ws.maximized || ws.fullscreen, ws.hints.is_fixed()),
            None => return Ok(()),
        };
        if blocked { return Ok(()); }
        let edge = match direction {
            0 => Some(ResizeEdge::TopLeft),
            1 => Some(ResizeEdge::Top),
            2 => Some(ResizeEdge::TopRight),
            3 => Some(ResizeEdge::Right),
            4 => Some(ResizeEdge::BottomRight),
            5 => Some(ResizeEdge::Bottom),
            6 => Some(ResizeEdge::BottomLeft),
            7 => Some(ResizeEdge::Left),
            8 => None,
            _ => return Ok(()),         // tastatura (9, 10) se ne podržava
        };
        if edge.is_some() && fixed { return Ok(()); }
        let status = self.conn.grab_pointer(
            false, frame,
            EventMask::BUTTON_RELEASE | EventMask::POINTER_MOTION,
            GrabMode::ASYNC, GrabMode::ASYNC,
            x11rb::NONE, x11rb::NONE, CURRENT_TIME,
        )?.reply()?.status;
        if status != GrabStatus::SUCCESS {
            log::debug!("MOVERESIZE: pointer grab failed ({:?})", status);
            return Ok(());
        }
        match edge {
            Some(edge) => {
                self.resize = Some(ResizeState {
                    client: wid, frame, edge,
                    start_x: x_root, start_y: y_root,
                    start_frame_x: fx, start_frame_y: fy,
                    start_w: w, start_h: h,
                });
            }
            None => {
                self.drag = Some(DragState {
                    client: wid, frame,
                    start_x: x_root, start_y: y_root,
                    frame_x: fx, frame_y: fy,
                    restore: None,
                });
            }
        }
        log::debug!("MOVERESIZE: direction {} for {:#x} @ ({}, {})", direction, wid, x_root, y_root);
        Ok(())
    }

    /// Vrati pravi cursor za poziciju miša unutar frame-a.
    /// Postavi kursor na frame samo ako se razlikuje od zadnjeg postavljenog.
    pub(super) fn set_frame_cursor(&mut self, frame: Window, cursor: u32) {
        if self.frame_cursor.get(&frame) == Some(&cursor) { return; }
        let _ = self.conn.change_window_attributes(frame,
            &ChangeWindowAttributesAux::new().cursor(cursor));
        self.frame_cursor.insert(frame, cursor);
    }

    pub(super) fn cursor_for_position(&self, x: i16, y: i16, fw: i16, fh: i16) -> u32 {
        match detect_resize_edge(x, y, fw, fh) {
            Some(ResizeEdge::TopLeft)     => self.cursors.top_left,
            Some(ResizeEdge::TopRight)    => self.cursors.top_right,
            Some(ResizeEdge::BottomLeft)  => self.cursors.bottom_left,
            Some(ResizeEdge::BottomRight) => self.cursors.bottom_right,
            Some(ResizeEdge::Left)        => self.cursors.left,
            Some(ResizeEdge::Right)       => self.cursors.right,
            Some(ResizeEdge::Top)         => self.cursors.top,
            Some(ResizeEdge::Bottom)      => self.cursors.bottom,
            None                          => self.cursors.normal,
        }
    }
}

/// Ako je `event` pomak miša, preskoči sve neposredno sljedeće pomake istog prozora koji su
/// već u redu i vrati zadnji. Prvi događaj druge vrste ostaje u `next` i obrađuje se sljedeći.
pub(super) fn coalesce_motion<C: Connection>(
    conn: &C,
    event: Event,
    next: &mut Option<Event>,
) -> anyhow::Result<Event> {
    let mut last = match event {
        Event::MotionNotify(m) => m,
        other => return Ok(other),
    };
    while let Some(ev) = conn.poll_for_event()? {
        match ev {
            Event::MotionNotify(m) if m.event == last.event => last = m,
            other => { *next = Some(other); break; }
        }
    }
    Ok(Event::MotionNotify(last))
}

/// Kursori iz Xcursor teme (X resursi `Xcursor.theme` / `Xcursor.size`); None ako nisu dostupni.
pub(super) fn load_xcursors<C: Connection>(conn: &C, screen_num: usize) -> Option<Cursors> {
    let db = x11rb::resource_manager::new_from_default(conn).ok()?;
    let handle = x11rb::cursor::Handle::new(conn, screen_num, &db).ok()?.reply().ok()?;
    let names = ["left_ptr", "fleur", "top_side", "bottom_side", "left_side", "right_side",
                 "top_left_corner", "top_right_corner", "bottom_left_corner", "bottom_right_corner"];
    let mut ids = Vec::with_capacity(names.len());
    for name in names {
        match handle.load_cursor(conn, name) {
            Ok(id) => ids.push(id),
            Err(_) => {                     // tema je nepotpuna: već napravljeni ne smeju ostati u X serveru
                for id in ids { let _ = conn.free_cursor(id); }
                return None;
            }
        }
    }
    Some(Cursors {
        normal: ids[0], drag: ids[1], top: ids[2], bottom: ids[3], left: ids[4], right: ids[5],
        top_left: ids[6], top_right: ids[7], bottom_left: ids[8], bottom_right: ids[9],
    })
}

pub(super) fn load_cursors<C: Connection>(conn: &C, screen_num: usize) -> anyhow::Result<Cursors> {
    if let Some(c) = load_xcursors(conn, screen_num) {
        log::info!("Cursors loaded (Xcursor).");
        return Ok(c);
    }
    log::info!("Xcursor not available — using built-in cursors.");
    let font = conn.generate_id()?;
    conn.open_font(font, b"cursor").map_err(anyhow::Error::from)?;

    let make = |glyph: u16| -> anyhow::Result<u32> {
        let id = conn.generate_id()?;
        conn.create_glyph_cursor(
            id, font, font,
            glyph, glyph + 1,
            0, 0, 0,
            u16::MAX, u16::MAX, u16::MAX,
        ).map_err(anyhow::Error::from)?;
        Ok(id)
    };

    let cursors = Cursors {
        normal:       make(CURSOR_LEFT_PTR)?,
        drag:         make(CURSOR_FLEUR)?,
        top:          make(CURSOR_TOP_SIDE)?,
        bottom:       make(CURSOR_BOTTOM_SIDE)?,
        left:         make(CURSOR_LEFT_SIDE)?,
        right:        make(CURSOR_RIGHT_SIDE)?,
        top_left:     make(CURSOR_TOP_LEFT)?,
        top_right:    make(CURSOR_TOP_RIGHT)?,
        bottom_left:  make(CURSOR_BOTTOM_LEFT)?,
        bottom_right: make(CURSOR_BOTTOM_RIGHT)?,
    };

    conn.close_font(font).map_err(anyhow::Error::from)?;
    log::info!("Cursors loaded.");
    Ok(cursors)
}

/// Koja ivica ili ugao frame-a je ispod pokazivača (`None` = unutrašnjost). Pozicija je
/// relativna na frame, a `fw`/`fh` su njegove mjere. Ivica je debela `RESIZE_MARGIN`; ugao je
/// dio ivice koji je bliži od `RESIZE_CORNER` susjednoj ivici, pa se hvata i bez pogađanja
/// kvadrata od nekoliko piksela.
pub(super) fn detect_resize_edge(x: i16, y: i16, fw: i16, fh: i16) -> Option<ResizeEdge> {
    let m = RESIZE_MARGIN;
    let c = RESIZE_CORNER;
    let (l, r, t, b)     = (x < m, x > fw - m, y < m, y > fh - m);
    let (cl, cr, ct, cb) = (x < c, x > fw - c, y < c, y > fh - c);

    if (t && cl) || (l && ct) { return Some(ResizeEdge::TopLeft); }
    if (t && cr) || (r && ct) { return Some(ResizeEdge::TopRight); }
    if (b && cl) || (l && cb) { return Some(ResizeEdge::BottomLeft); }
    if (b && cr) || (r && cb) { return Some(ResizeEdge::BottomRight); }

    if l { Some(ResizeEdge::Left) }
    else if r { Some(ResizeEdge::Right) }
    else if t { Some(ResizeEdge::Top) }
    else if b { Some(ResizeEdge::Bottom) }
    else { None }
}

/// Izračunava novu poziciju i veličinu frame-a tokom resizea.
pub(super) fn calc_resize(
    edge: ResizeEdge,
    sx: i16, sy: i16,   // početna pozicija frame-a
    sw: u16, sh: u16,   // početna veličina klijenta
    dx: i16, dy: i16,   // pomak miša
    min: u16,           // minimalna veličina
) -> (i16, i16, u16, u16) {
    let sw = sw as i16;
    let sh = sh as i16;
    let min = min as i16;

    let (new_x, new_y, new_w, new_h) = match edge {
        ResizeEdge::Right       => (sx,      sy,      (sw + dx).max(min), sh),
        ResizeEdge::Bottom      => (sx,      sy,      sw,      (sh + dy).max(min)),
        ResizeEdge::BottomRight => (sx,      sy,      (sw + dx).max(min), (sh + dy).max(min)),
        ResizeEdge::Left        => {
            let nw = (sw - dx).max(min);
            (sx + sw - nw, sy, nw, sh)
        }
        ResizeEdge::Top         => {
            let nh = (sh - dy).max(min);
            (sx, sy + sh - nh, sw, nh)
        }
        ResizeEdge::TopLeft     => {
            let nw = (sw - dx).max(min);
            let nh = (sh - dy).max(min);
            (sx + sw - nw, sy + sh - nh, nw, nh)
        }
        ResizeEdge::TopRight    => {
            let nh = (sh - dy).max(min);
            (sx, sy + sh - nh, (sw + dx).max(min), nh)
        }
        ResizeEdge::BottomLeft  => {
            let nw = (sw - dx).max(min);
            (sx + sw - nw, sy, nw, (sh + dy).max(min))
        }
    };

    (new_x, new_y, new_w as u16, new_h as u16)
}

#[cfg(test)]
mod tests {
    use super::*;

    // frame 300×200
    const FW: i16 = 300;
    const FH: i16 = 200;

    #[test]
    fn interior_is_not_a_resize_zone() {
        assert_eq!(detect_resize_edge(150, 100, FW, FH), None);
    }
    #[test]
    fn side_and_bottom_padding_resize() {
        // okvir od FRAME_PAD px uz lijevu, desnu i donju ivicu hvata miš
        assert_eq!(detect_resize_edge(1, 100, FW, FH), Some(ResizeEdge::Left));
        assert_eq!(detect_resize_edge(FW - 2, 100, FW, FH), Some(ResizeEdge::Right));
        assert_eq!(detect_resize_edge(150, FH - 2, FW, FH), Some(ResizeEdge::Bottom));
        assert_eq!(detect_resize_edge(150, 1, FW, FH), Some(ResizeEdge::Top));
    }
    #[test]
    fn corners_are_grabbable_along_the_edge() {
        // donji uglovi: 4px visok okvir, ali ugao važi do RESIZE_CORNER duž ivice
        assert_eq!(detect_resize_edge(10, FH - 2, FW, FH), Some(ResizeEdge::BottomLeft));
        assert_eq!(detect_resize_edge(1, FH - 10, FW, FH), Some(ResizeEdge::BottomLeft));
        assert_eq!(detect_resize_edge(FW - 10, FH - 2, FW, FH), Some(ResizeEdge::BottomRight));
        assert_eq!(detect_resize_edge(FW - 2, FH - 10, FW, FH), Some(ResizeEdge::BottomRight));
        assert_eq!(detect_resize_edge(2, 2, FW, FH), Some(ResizeEdge::TopLeft));
        assert_eq!(detect_resize_edge(FW - 3, 8, FW, FH), Some(ResizeEdge::TopRight));
    }
    #[test]
    fn calc_resize_left_edge_moves_frame() {
        // povuci lijevu ivicu 30px ulijevo: prozor je 30px širi i počinje 30px ranije
        let (x, y, w, h) = calc_resize(ResizeEdge::Left, 100, 50, 400, 300, -30, 0, 80);
        assert_eq!((x, y, w, h), (70, 50, 430, 300));
    }
}
