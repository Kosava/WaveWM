// crates/wm-core/src/wm/reload.rs

//! Ponovno učitavanje konfiguracije i teme u hodu.

use super::*;

impl WindowManager {
    /// Ponovo učitaj teme i prebojaj sve prozore; promjena visine titlebara/debljine ivice
    /// primjenjuje se odmah (`relayout_frame`).
    /// Ponovo učitaj config.toml + appearance.toml: tema, font, pozadina, miš, kursori.
    /// Prečice se ponovo hvataju (vidi `regrab_keys`).
    pub(super) fn reload_all(&mut self) -> anyhow::Result<()> {
        // tema ikona je možda promijenjena
        self.icons.reset();
        self.runner.reset_icons();
        match wm_config::ConfigLoader::load() {
            Ok(l) => {
                self.config.theme = l.config.theme.clone();
                self.config.general = l.config.general.clone();
                self.config.appearance = l.config.appearance.clone();
                self.config.keybinds = l.config.keybinds.clone();
                self.config.workspaces = l.config.workspaces.clone();
            }
            Err(e) => log::warn!("Settings reload: config cannot be loaded ({:#}) — keeping the old one", e),
        }
        log::info!("Reloading appearance settings");
        let lang = wm_i18n::init();                 // jezik je možda promenjen u postavkama
        log::info!("Language: {lang}");
        crate::appearance::merge_cursor_resources(&self.config.appearance.cursor);
        crate::defaults::export_terminal(&self.config.appearance.apps.terminal);
        crate::appearance::apply_fonts_and_toolkits(&self.config.appearance);
        if let Ok(c) = load_cursors(&self.conn, self.screen_num) {
            let old = std::mem::replace(&mut self.cursors, c);
            self.frame_cursor.clear();
            let root = self.conn.setup().roots[self.screen_num].root;
            self.conn.change_window_attributes(root,
                &ChangeWindowAttributesAux::new().cursor(self.cursors.normal))?;
            // stari kursori: X ih stvarno oslobodi tek kad ih nijedan prozor više ne koristi, pa je bezbedno
            // i dok okviri još imaju stari kursor (bez ovoga +10 kursora u X serveru po svakom reload-u)
            for id in old.all() { let _ = self.conn.free_cursor(id); }
        }
        crate::appearance::apply_desktop(&self.config.appearance);
        self.weather.configure(self.config.appearance.weather.clone(), super::weather_active(&self.config.appearance));
        self.regrab_keys()?;
        self.sync_xsettings();
        self.apply_workspaces()?;
        self.reload_theme()
    }

    /// Uključi/isključi XSETTINGS prema postavkama i objavi trenutne vrijednosti.
    pub(super) fn sync_xsettings(&mut self) {
        if !self.config.appearance.toolkit.xsettings {
            if let Some(x) = self.xsettings.take() {
                x.release(&self.conn);
            }
            return;
        }
        if self.xsettings.is_none() {
            self.xsettings = crate::xsettings::XSettings::acquire(&self.conn, self.screen_num);
        }
        let pairs = crate::appearance::gtk_settings_pairs(&self.config.appearance);
        if let Some(x) = self.xsettings.as_mut() {
            x.update(&self.conn, crate::xsettings::from_gtk_pairs(&pairs));
        }
    }

    /// Visina titlebara ili debljina ivice su se promijenile: klijent ide na novi pomak u frameu,
    /// frame dobija novu visinu, a `_NET_FRAME_EXTENTS` se ponovo objavljuje.
    fn relayout_frame(&mut self, client: Window) -> anyhow::Result<()> {
        let th = self.tb_h(client) as u32;
        self.conn.configure_window(client, &ConfigureWindowAux::new()
            .x(FRAME_PAD as i32).y(th as i32))?;
        let bw = self.theme.border_width;
        let _ = ewmh::set_frame_extents(&self.conn, client, &self.atoms,
            FRAME_PAD as u32 + bw, FRAME_PAD as u32 + bw,
            th + bw, FRAME_PAD as u32 + bw);
        self.apply_layout(client)
    }

    pub(super) fn reload_theme(&mut self) -> anyhow::Result<()> {
        let loader = wm_theme::ThemeLoader::load();
        if loader.loaded_from().is_none() {
            // fajl je nestao ili je pokvaren: ostaje trenutna tema umjesto ugrađene
            log::warn!("Theme reload: themes.toml cannot be loaded — keeping the current theme");
            return Ok(());
        }
        let mut theme = loader.get(&self.config.theme.name).clone();
        crate::appearance::apply_theme_overrides(&mut theme, &self.config.appearance);
        let dims_changed = theme.titlebar_height != self.theme.titlebar_height
            || theme.border_width != self.theme.border_width;
        log::info!("Theme reloaded: {}", theme.display_name);
        self.theme = theme.clone();
        self.titlebar.update_theme(theme);
        self.shaped.clear();        // radijus ugla se možda promijenio

        let focused = self.state.focused;
        let clients: Vec<Window> = self.state.windows.keys().copied().collect();
        for client in clients {
            let is_focused = focused == Some(client);
            let (frame, depth) = match self.state.windows.get(&client) { Some(ws) => (ws.frame, ws.depth), None => continue };
            self.conn.change_window_attributes(frame, &ChangeWindowAttributesAux::new()
                .border_pixel(frame_pixel(&self.theme.window_border(is_focused), depth))
                .background_pixel(frame_pixel(&self.theme.window_border(is_focused), depth)))?;
            if dims_changed {
                self.relayout_frame(client)?;
            } else {
                self.render_titlebar(client, is_focused)?;
            }
            self.paint_frame_edges(client, is_focused)?;
        }
        if dims_changed {
            log::info!("Title bar {} px, border {} px", self.theme.titlebar_height, self.theme.border_width);
            self.refresh_work_area()?;
        }
        self.conn.flush()?;
        Ok(())
    }
}
