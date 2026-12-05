// crates/wm-core/src/wm/input.rs

//! Tastatura: hvatanje prečica, izvršavanje akcija, ponovno hvatanje pri promeni rasporeda.

use super::*;

impl WindowManager {
    pub(super) fn on_key_press(&mut self, ev: KeyPressEvent) -> anyhow::Result<()> {
        let keysym = match self.kbd.keysym(ev.detail) {
            Some(ks) => ks, None => return Ok(()),
        };
        let action = self.keymap.as_ref()
            .and_then(|km| km.lookup(ev.state.bits(), keysym))
            .cloned();

        // Runner je otvoren — sve tipke idu njemu (znak uz Shift i raspored: š, ć, ćirilica, '>'…)
        if self.runner.visible {
            let state = ev.state.bits();
            let ch = self.kbd.keysym_for(ev.detail, state).and_then(keysym_to_char);
            let action = self.runner.handle_key(&self.conn, &self.theme, keysym, ch, state)?;
            return self.run_runner_action(action);
        }

        // Switcher je otvoren — tastatura je grabbed, pa sve tipke idu ovdje
        if self.switcher.visible {
            log::debug!("Switcher key: keysym {:#x} state {:#x} action {:?}", keysym, ev.state.bits(), action);
            match keysym {
                0xff0d | 0xff8d => self.confirm_switcher()?,          // Enter
                0xff1b => self.cancel_switcher()?,                    // Escape
                0xff51 => self.switcher_arrow(-1, 0)?,                // lijevo
                0xff53 => self.switcher_arrow(1, 0)?,                 // desno
                0xff52 => self.switcher_arrow(0, -1)?,                // gore
                0xff54 => self.switcher_arrow(0, 1)?,                 // dolje
                0x71 | 0xffff => self.switcher_close_selected()?,     // Q / Delete: zatvori prozor
                // Tab / ` uvijek listaju, bez obzira na modifikatore koje tastatura prijavi uz Alt
                // (AltGr, Mod5, grupa rasporeda…): ne smije zavisiti od tačnog poklapanja prečice
                0xff09 | 0x60 if ev.state.bits() & Mods::SHIFT == 0 => self.switcher_step(false)?,
                0xff09 | 0xfe20 | 0x60 | 0x7e => self.switcher_step(true)?,
                _ => match action {
                    Some(KeyAction::Switcher) | Some(KeyAction::SwitcherApp) => self.switcher_step(false)?,
                    Some(KeyAction::SwitcherPrev) | Some(KeyAction::SwitcherAppPrev) => self.switcher_step(true)?,
                    _ => {}   // ostalo se ignoriše dok je izbor otvoren
                },
            }
            return Ok(());
        }

        match action {
            Some(KeyAction::Exec(cmd)) => {
                log::info!("Exec: {}", cmd);
                match crate::osd::classify(&cmd).filter(|_| self.config.appearance.windows.osd) {
                    // glasnoća/svjetlina: izvrši pa pokaži traku sa novom vrijednošću
                    Some(kind) => crate::osd::run_and_report(cmd, kind),
                    None => { let _ = spawn_shell(&cmd); }
                }
            }
            Some(KeyAction::Capture { video, mode, delay }) => {
                let exe = std::env::current_exe().unwrap_or_else(|_| "wavewm".into());
                let q = |p: &std::path::Path| format!("'{}'", p.display().to_string().replace('\'', "'\\''"));
                let cmd = if mode == "dialog" {
                    // dijalog (Rust/Slint) iz istog foldera kao WM, inače iz PATH-a
                    let dialog = exe.with_file_name("wavewm-capture");
                    if dialog.is_file() { q(&dialog) } else { "wavewm-capture".to_string() }
                } else {
                    let mut c = format!("{} {} {}", q(&exe), if video { "--record" } else { "--shot" }, mode);
                    if let Some(d) = delay { c.push_str(&format!(" --delay {d}")); }
                    c
                };
                log::info!("Capture: {}", cmd);
                let _ = spawn_shell(&cmd);
            }
            Some(KeyAction::Workspace(idx)) => {
                self.switch_workspace(idx)?;
            }
            Some(KeyAction::MoveToWorkspace(idx)) => {
                if let Some(f) = self.state.focused { self.move_to_workspace(f, idx)?; }
            }
            Some(KeyAction::WorkspaceNext) => self.cycle_workspace(true)?,
            Some(KeyAction::WorkspacePrev) => self.cycle_workspace(false)?,
            Some(KeyAction::Snap(cmd)) => {
                if let Some(f) = self.state.focused { self.snap_command(f, cmd)?; }
            }
            Some(KeyAction::Close) => {
                if let Some(f) = self.state.focused { self.close_window(f)?; }
            }
            Some(KeyAction::Minimize) => {
                if let Some(f) = self.state.focused { self.minimize_window(f)?; }
            }
            Some(KeyAction::Maximize) => {
                if let Some(f) = self.state.focused { self.toggle_maximize(f)?; }
            }
            Some(KeyAction::Sticky) => {
                if let Some(f) = self.state.focused {
                    let on = !self.state.windows.get(&f).is_some_and(|w| w.sticky);
                    self.set_sticky(f, on)?;
                }
            }
            Some(KeyAction::Fullscreen) => {
                if let Some(f) = self.state.focused {
                    let on = !self.state.windows.get(&f).is_some_and(|w| w.fullscreen);
                    self.set_fullscreen(f, on)?;
                }
            }
            Some(KeyAction::ReloadTheme) => self.reload_all()?,
            Some(KeyAction::WallpaperNext) => crate::wallpaper::next(&self.config.appearance.wallpaper),
            Some(KeyAction::Quit) => {
                log::info!("Quit requested.");
                self.quit = true;
            }
            Some(KeyAction::Runner) => self.open_runner()?,
            Some(KeyAction::ShowDesktop) => {
                let on = !self.state.showing_desktop;
                self.set_showing_desktop(on)?;
            }
            Some(KeyAction::App(role)) => {
                match crate::defaults::command(role, &self.config.appearance.apps.terminal) {
                    Some(cmd) => {
                        log::info!("Default application {:?}: {}", role, cmd);
                        let _ = spawn_shell(&cmd);
                    }
                    None => log::warn!("No default application found for {:?}", role),
                }
            }
            Some(KeyAction::Lock) => {
                log::info!("Locking the screen");
                let _ = spawn_shell(&crate::runner::lock_command());
                crate::screen::after_lock(&self.config.appearance.screen);
            }
            Some(KeyAction::Switcher) | Some(KeyAction::SwitcherPrev)
            | Some(KeyAction::SwitcherApp) | Some(KeyAction::SwitcherAppPrev) => {
                let reverse = matches!(action, Some(KeyAction::SwitcherPrev) | Some(KeyAction::SwitcherAppPrev));
                let app_only = matches!(action, Some(KeyAction::SwitcherApp) | Some(KeyAction::SwitcherAppPrev));
                let mods = ev.state.bits() & (Mods::ALT | Mods::SUPER | Mods::CTRL);
                self.show_switcher(mods, reverse, app_only)?;
            }
            _ => {}
        }
        Ok(())
    }

    pub(super) fn on_key_release(&mut self, ev: KeyReleaseEvent) -> anyhow::Result<()> {
        if self.switcher.visible {
            let keysym = self.kbd.keysym(ev.detail).unwrap_or(0);
            // otpušten je modifier kojim je switcher otvoren (Alt, Super ili Ctrl)
            if modifier_of_keysym(keysym) & self.switcher_mods != 0 {
                self.confirm_switcher()?;
            }
        }
        Ok(())
    }

    /// setxkbmap/xmodmap su promijenili keycodeove: osvježi keš i ponovo registruj prečice,
    /// jer su stari grabovi vezani za stare keycodeove.
    pub(super) fn on_mapping_notify(&mut self, ev: MappingNotifyEvent) -> anyhow::Result<()> {
        if ev.request == Mapping::POINTER {
            return Ok(());
        }
        log::info!("Keyboard mapping changed — registering shortcuts again");
        if let Some(kbd) = KeyboardMap::load(&self.conn) {
            self.kbd = kbd;
        }
        self.regrab_keys()
    }

    /// Ukloni sve hvatanje tastera i registruj prečice iz trenutne konfiguracije
    /// (config.toml + `[shortcuts]` iz appearance.toml).
    pub(super) fn regrab_keys(&mut self) -> anyhow::Result<()> {
        let screen = self.conn.setup().roots[self.screen_num].clone();
        self.conn.ungrab_key(Grab::ANY, screen.root, ModMask::ANY)?;
        let keybinds = self.config.effective_keybinds();
        log::info!("Shortcuts: {} registered", keybinds.len());
        self.keymap = Some(KeyMap::from_config(&self.conn, &screen, &self.kbd, &keybinds));
        Ok(())
    }
}
