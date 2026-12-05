// crates/wm-core/src/wm/workspace.rs

//! Radni prostori: prebacivanje i premeštanje prozora.

use super::*;

impl WindowManager {
    /// Premjesti prozor na workspace `idx` (ostaješ gdje si; fokus prelazi na sljedeći prozor).
    pub(super) fn move_to_workspace(&mut self, wid: Window, idx: usize) -> anyhow::Result<()> {
        let from = match self.state.windows.get(&wid) {
            Some(ws) if idx < self.state.workspaces.len() && ws.desktop != idx => ws.desktop,
            _ => return Ok(()),
        };
        workspaces::move_window_to(&self.conn, &mut self.state, wid, idx)?;
        // dolazi na workspace koji je trenutno prikazan: treba ga i prikazati
        if idx == self.state.current_workspace && !self.state.showing_desktop {
            if let Some(ws) = self.state.windows.get(&wid) {
                if !ws.minimized { self.conn.map_window(ws.frame)?; }
            }
        }
        let _ = ewmh::set_wm_desktop(&self.conn, wid, &self.atoms, idx);
        self.update_ewmh_client_list();
        if from == self.state.current_workspace && self.state.focused == Some(wid) {
            self.state.focused = None;
            self.focus_next()?;
        }
        Ok(())
    }

    /// Prebaci na workspace `idx` i uskladi EWMH.
    pub(super) fn switch_workspace(&mut self, idx: usize) -> anyhow::Result<()> {
        if idx >= self.state.workspaces.len() || idx == self.state.current_workspace {
            return Ok(());
        }
        self.set_showing_desktop(false)?;
        // sličice prozora koji se sada skrivaju (za Alt+Tab sa svih prostora)
        for wid in self.state.workspaces[self.state.current_workspace].windows.clone() {
            if self.state.windows.get(&wid).is_some_and(|w| !w.minimized && !w.sticky) {
                self.snapshot(wid);
            }
        }
        workspaces::switch_to(&self.conn, &mut self.state, idx)?;

        let root = self.root();
        let _ = ewmh::update_current_desktop(&self.conn, root, &self.atoms, idx);
        self.update_ewmh_client_list();
        match self.state.focused {
            Some(f) => self.focus_window(f)?,
            None => {
                let _ = ewmh::update_active_window(&self.conn, root, &self.atoms, x11rb::NONE);
            }
        }
        Ok(())
    }

    /// Uskladi broj i imena radnih prostora sa postavkama (poziva se pri reloadu).
    /// Prozori sa ukinutih prostora prelaze na zadnji preostali.
    pub(super) fn apply_workspaces(&mut self) -> anyhow::Result<()> {
        let names = self.config.workspace_names();
        let same = names.len() == self.state.workspaces.len()
            && names.iter().zip(&self.state.workspaces).all(|(n, w)| *n == w.name);
        if same {
            return Ok(());
        }
        log::info!("Workspaces: {} ({})", names.len(), names.join(", "));
        let moved = self.state.set_workspaces(&names);

        // vidljivi su samo prozori trenutnog prostora
        let cur = self.state.current_workspace;
        let show = !self.state.showing_desktop;
        for (i, ws) in self.state.workspaces.iter().enumerate() {
            for wid in &ws.windows {
                if let Some(w) = self.state.windows.get(wid) {
                    if i == cur && show && !w.minimized {
                        self.conn.map_window(w.frame)?;
                    } else if i != cur {
                        self.conn.unmap_window(w.frame)?;
                    }
                }
            }
        }
        let root = self.root();
        ewmh::update_desktop_count(&self.conn, root, &self.atoms, names.len())?;
        ewmh::update_desktop_names(&self.conn, root, &self.atoms, &names)?;
        ewmh::update_current_desktop(&self.conn, root, &self.atoms, cur)?;
        for wid in moved {
            let d = self.state.windows.get(&wid).map_or(cur, |w| w.desktop);
            let _ = ewmh::set_wm_desktop(&self.conn, wid, &self.atoms, d);
        }
        self.update_ewmh_client_list();
        let _ = self.refresh_work_area();
        if let Some(f) = self.state.focused {
            if !self.state.workspaces[cur].windows.contains(&f) {
                self.state.focused = None;
            }
        }
        if self.state.focused.is_none() {
            self.focus_next()?;
        }
        self.conn.flush()?;
        Ok(())
    }
}
