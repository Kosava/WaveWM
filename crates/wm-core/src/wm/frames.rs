// crates/wm-core/src/wm/frames.rs

//! Crtanje frame-a: ivice i titlebar.

use super::*;

impl WindowManager {
    /// Visina našeg titlebara za ovaj prozor: 0 ako program crta sam (`_MOTIF_WM_HINTS`).
    pub(super) fn tb_h(&self, client: Window) -> u16 {
        match self.state.windows.get(&client) {
            Some(ws) if ws.undecorated => 0,
            _ => self.theme.titlebar_height as u16,
        }
    }

    /// Program je promijenio ili tek objavio da ne želi titlebar: pomjeri klijenta u frameu,
    /// prilagodi frame, `_NET_FRAME_EXTENTS` i iscrtavanje.
    pub(super) fn set_undecorated(&mut self, client: Window, on: bool) -> anyhow::Result<()> {
        match self.state.windows.get_mut(&client) {
            Some(ws) if ws.undecorated != on => ws.undecorated = on,
            _ => return Ok(()),
        }
        log::info!("Window {:#x}: {}", client, if on { "no title bar (the program draws its own)" } else { "title bar restored" });
        let th = self.tb_h(client);
        self.conn.configure_window(client, &ConfigureWindowAux::new()
            .x(FRAME_PAD as i32).y(th as i32))?;
        let bw = self.theme.border_width;
        let _ = ewmh::set_frame_extents(&self.conn, client, &self.atoms,
            FRAME_PAD as u32 + bw, FRAME_PAD as u32 + bw,
            th as u32 + bw, FRAME_PAD as u32 + bw);
        // frame ponovo dobija visinu i oblik; titlebar se briše ili crta iznova
        if let Some(ws) = self.state.windows.get(&client) {
            self.shaped.remove(&ws.frame);
        }
        self.apply_layout(client)?;
        let focused = self.state.focused == Some(client);
        self.paint_frame_edges(client, focused)
    }

    /// Okvir oko klijenta (lijevo, desno, ispod) dobija boju ivice prema fokusu.
    pub(super) fn paint_frame_edges(&self, wid: Window, focused: bool) -> anyhow::Result<()> {
        let ws = match self.state.windows.get(&wid) {
            Some(w) => w,
            None => return Ok(()),
        };
        let th  = if ws.undecorated { 0 } else { self.theme.titlebar_height as i16 };
        let pad = FRAME_PAD as i16;
        let fw  = ws.width as i16 + 2 * pad;
        let fh  = ws.height as i16 + th + pad;

        self.conn.change_window_attributes(
            ws.frame,
            &ChangeWindowAttributesAux::new()
                .background_pixel(frame_pixel(&self.theme.window_border(focused), ws.depth)),
        )?;
        for (x, y, w, h) in [(0, th, pad, fh - th), (fw - pad, th, pad, fh - th), (0, fh - pad, fw, pad)] {
            if w > 0 && h > 0 {
                self.conn.clear_area(false, ws.frame, x, y, w as u16, h as u16)?;
            }
        }
        Ok(())
    }

    pub(super) fn render_titlebar(&mut self, client: Window, focused: bool) -> anyhow::Result<()> {
        if let Some(ws) = self.state.windows.get(&client) {
            let title = if ws.unresponsive { tr!("%1 (not responding)", ws.title) } else { ws.title.clone() };
            let (frame, w) = (ws.frame, ws.width + 2 * FRAME_PAD);
            let attention = ws.attention;
            let undecorated = ws.undecorated;
            let th = if undecorated { 0 } else { self.theme.titlebar_height as u16 };
            let h = ws.height + th + FRAME_PAD;
            // maximizirani i fullscreen prozori idu do rubova ekrana: bez zaobljenja; ni prozor
            // bez titlebara nema zaobljen frame (program sam odlučuje o svom obliku)
            let r = if ws.maximized || ws.fullscreen || undecorated { 0 } else { self.theme.corner_radius as u16 };
            if self.has_shape && self.shaped.get(&frame) != Some(&(w, h, r)) {
                let bw = self.theme.border_width as u16;
                match wm_titlebar::apply_shape(&self.conn, frame, w, h, r, bw) {
                    Ok(()) => { self.shaped.insert(frame, (w, h, r)); }
                    Err(e) => log::warn!("XShape za {:#x}: {}", frame, e),
                }
            }
            if undecorated {
                return self.paint_frame_edges(client, focused);
            }
            let depth = ws.depth;
            self.titlebar.render(&self.conn, frame, depth, w, focused, attention, &title)?;
        }
        Ok(())
    }
}
