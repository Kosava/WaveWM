// crates/wm-core/src/wm/monitors.rs

//! Monitori (RandR): otkrivanje, promena rasporeda i spašavanje prozora.

use super::*;

impl WindowManager {
    /// Učitaj monitore (RandR 1.5) i pretplati se na promjene. Bez RandR-a ostaje jedan monitor.
    pub(super) fn init_randr(&mut self) -> anyhow::Result<()> {
        let root = self.root();
        if self.conn.randr_select_input(root, randr::NotifyMask::SCREEN_CHANGE | randr::NotifyMask::CRTC_CHANGE | randr::NotifyMask::OUTPUT_CHANGE).is_err() {
            log::info!("RandR not available — one monitor");
            return Ok(());
        }
        self.refresh_monitors();
        Ok(())
    }

    /// Ponovo pročitaj monitore i veličinu ekrana. Vraća true ako se nešto promijenilo.
    pub(super) fn refresh_monitors(&mut self) -> bool {
        let root = self.root();
        if let Ok(g) = self.conn.get_geometry(root).map_err(anyhow::Error::from).and_then(|c| Ok(c.reply()?)) {
            self.state.screen_width = g.width;
            self.state.screen_height = g.height;
        }
        let mut mons: Vec<(bool, (i16, i16, u16, u16))> = Vec::new();
        if let Ok(reply) = self.conn.randr_get_monitors(root, true).map_err(anyhow::Error::from).and_then(|c| Ok(c.reply()?)) {
            for m in reply.monitors {
                mons.push((m.primary, (m.x, m.y, m.width, m.height)));
            }
        }
        // primarni prvi, ostali slijeva nadesno
        mons.sort_by_key(|(primary, r)| (!*primary, r.0, r.1));
        let before = self.state.monitors.clone();
        self.state.set_monitors(mons.into_iter().map(|(_, r)| r).collect());
        let changed = before != self.state.monitors;
        if changed {
            log::info!("Monitors: {:?}", self.state.monitors);
        }
        changed
    }

    /// RandR: monitor dodan/uklonjen ili promijenjena rezolucija.
    pub(super) fn on_screen_change(&mut self) -> anyhow::Result<()> {
        self.refresh_monitors();
        let root = self.root();
        let _ = ewmh::update_desktop_geometry(&self.conn, root, &self.atoms,
            self.state.screen_width, self.state.screen_height);
        self.rescue_windows()?;
        self.refresh_work_area()?;
        crate::wallpaper::refresh(&self.config.appearance.wallpaper);   // isti izbor, novi raspored monitora
        Ok(())
    }

    /// Prozore čiji je centar izvan svih monitora (monitor je nestao) prebaci na najbliži monitor.
    pub(super) fn rescue_windows(&mut self) -> anyhow::Result<()> {
        let mut moved: Vec<Window> = Vec::new();
        let ids: Vec<Window> = self.state.windows.keys().copied().collect();
        for id in ids {
            let th = self.tb_h(id);
            let (cx, cy) = match self.state.windows.get(&id) {
                Some(ws) => (
                    ws.x as i32 + (ws.width + 2 * FRAME_PAD) as i32 / 2,
                    ws.y as i32 + (ws.height + th + FRAME_PAD) as i32 / 2,
                ),
                None => continue,
            };
            let inside = self.state.monitors.iter().any(|m| {
                cx >= m.0 as i32 && cx < m.0 as i32 + m.2 as i32 && cy >= m.1 as i32 && cy < m.1 as i32 + m.3 as i32
            });
            if inside { continue; }
            let (wx, wy, ww, wh) = self.state.work_area_at(cx, cy);
            if let Some(ws) = self.state.windows.get_mut(&id) {
                let fw = ws.width + 2 * FRAME_PAD;
                let fh = ws.height + th + FRAME_PAD;
                ws.x = (wx + 30).min(wx + ww as i16 - fw.min(ww) as i16).max(wx);
                ws.y = (wy + 30).min(wy + wh as i16 - fh.min(wh) as i16).max(wy);
                if let Some(n) = ws.normal.as_mut() { n.0 = ws.x; n.1 = ws.y; }
                self.conn.configure_window(ws.frame,
                    &ConfigureWindowAux::new().x(ws.x as i32).y(ws.y as i32))?;
                moved.push(id);
            }
        }
        if !moved.is_empty() {
            log::info!("Monitor removed: {} windows moved", moved.len());
        }
        // maximizirani i fullscreen prozori se ponovo slažu prema svom (novom) monitoru
        let relayout: Vec<Window> = self.state.windows.values()
            .filter(|w| w.maximized || w.fullscreen).map(|w| w.id).collect();
        for id in relayout {
            self.apply_layout(id)?;
        }
        Ok(())
    }
}
