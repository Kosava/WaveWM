// crates/wm-core/src/wm/app_switch.rs

//! Alt+Tab i runner sa strane WM-a: lista prozora (ikone, sličice, grupisanje), koraci, potvrda,
//! zatvaranje prozora iz switchera, miš, i izvršavanje onoga što runner vrati.

use super::*;
use crate::runner::model::WindowInfo;
use crate::switcher::{group_by_app, SwitchEntry};

const THUMB_W: u16 = 420;
const THUMB_H: u16 = 300;
const ICON_PX: u32 = 64;

impl WindowManager {
    /// Zapamti trenutnu sliku prozora (dok je još prikazan) za Alt+Tab.
    pub(super) fn snapshot(&mut self, wid: Window) {
        if !self.composite_ok || !self.config.appearance.windows.switcher_previews { return; }
        let Some(frame) = self.state.windows.get(&wid).map(|w| w.frame) else { return };
        let root = self.root();
        if let Some(img) = crate::ui::thumbs::capture(&self.conn, root, frame, THUMB_W, THUMB_H) {
            self.thumbs.insert(wid, img);
        }
    }

    /// Ikona prozora: njegova `_NET_WM_ICON`, inače iz teme po klasi.
    pub(super) fn window_icon(&mut self, wid: Window, size: u32) -> Option<cairo::ImageSurface> {
        let words = self.conn.get_property(false, wid, self.atoms._NET_WM_ICON, AtomEnum::CARDINAL, 0, 1 << 20).ok()
            .and_then(|c| c.reply().ok())
            .and_then(|r| r.value32().map(|v| v.collect::<Vec<u32>>()))
            .unwrap_or_default();
        if let Some(i) = crate::ui::icons::from_net_wm_icon(&words, size) { return Some(i); }
        let class = self.state.windows.get(&wid).map(|w| w.wm_class.clone()).unwrap_or_default();
        let lower = class.to_lowercase();
        self.icons.load_any(&[&class, &lower, &lower.replace(' ', "-")], size)
    }

    fn desktop_name(&self, d: usize) -> String {
        self.state.workspaces.get(d).map(|w| w.name.clone()).filter(|n| !n.is_empty())
            .unwrap_or_else(|| format!("Prostor {}", d + 1))
    }

    /// Prozori za switcher po MRU redu: trenutni radni prostor ili svi (postavka).
    fn switcher_windows(&self) -> Vec<Window> {
        if !self.config.appearance.windows.switcher_all_workspaces {
            return self.state.switcher_list();
        }
        let mut out = self.state.switcher_list();
        let rest: Vec<Window> = self.state.mru.iter().copied()
            .chain(self.state.workspaces.iter().flat_map(|w| w.windows.iter().rev().copied()))
            .filter(|w| self.state.windows.get(w).is_some_and(|ws| !ws.skip_taskbar && !ws.withdrawn))
            .collect();
        for w in rest {
            if !out.contains(&w) { out.push(w); }
        }
        out
    }

    /// Otvori switcher. `reverse` = Shift (počinje od kraja), `app_only` = Alt+` (samo prozori
    /// programa koji je u fokusu).
    pub(super) fn show_switcher(&mut self, mods: u16, reverse: bool, app_only: bool) -> anyhow::Result<()> {
        if self.switcher.visible {
            self.switcher_step(reverse)?;
            return Ok(());
        }
        let mut list = self.switcher_windows();
        if app_only {
            let class = self.state.focused.and_then(|f| self.state.windows.get(&f)).map(|w| w.wm_class.to_lowercase());
            let Some(class) = class.filter(|c| !c.is_empty()) else { return Ok(()) };
            // Alt+` gleda prozore programa na svim prostorima
            let all: Vec<Window> = self.state.mru.iter().copied()
                .chain(self.state.workspaces.iter().flat_map(|w| w.windows.iter().copied()))
                .collect();
            list = Vec::new();
            for w in all {
                if !list.contains(&w) && self.state.windows.get(&w).is_some_and(|ws|
                    ws.wm_class.to_lowercase() == class && !ws.withdrawn && !ws.skip_taskbar) {
                    list.push(w);
                }
            }
        }
        if list.is_empty() { return Ok(()); }

        let previews = self.composite_ok && self.config.appearance.windows.switcher_previews;
        let mut entries = Vec::with_capacity(list.len());
        for wid in list {
            let Some(ws) = self.state.windows.get(&wid) else { continue };
            let (title, class, desktop, minimized, sticky) = (ws.title.clone(), ws.wm_class.clone(), ws.desktop, ws.minimized, ws.sticky);
            let visible = !minimized && (desktop == self.state.current_workspace || sticky) && !self.state.showing_desktop;
            if previews && visible {
                self.snapshot(wid);         // prikazan prozor: svježa slika
            }
            let icon = self.window_icon(wid, ICON_PX);
            entries.push(SwitchEntry {
                window: wid, title, app: class, desktop, desktop_name: self.desktop_name(desktop),
                minimized, sticky, count: 1, icon, thumb: if previews { self.thumbs.get(&wid).cloned() } else { None },
            });
        }
        let grouped = !app_only && self.config.appearance.windows.switcher_group_apps;
        if grouped {
            entries = group_by_app(entries);
        }

        let screen = self.conn.setup().roots[self.screen_num].clone();
        let area = self.pointer_work_area();
        let animate = self.config.appearance.windows.animations;
        let cur = self.state.current_workspace;
        self.switcher.show(&self.conn, &screen, self.screen_num, &self.theme, area, entries, previews, cur, grouped, animate)?;
        if reverse {
            self.switcher.select_last();
            self.switcher.render(&self.conn, &self.theme)?;
        }
        self.switcher_mods = mods;

        // Grab tastature da stigne otpuštanje Alta. Ako ne uspije, switcher se ne smije ostaviti
        // otvoren (nikad ne bi dobio otpuštanje).
        let granted = self.conn.grab_keyboard(false, screen.root, CURRENT_TIME, GrabMode::ASYNC, GrabMode::ASYNC)?
            .reply()?.status == GrabStatus::SUCCESS;
        if !granted {
            log::warn!("Switcher: keyboard grab refused");
            self.switcher.hide(&self.conn)?;
            return Ok(());
        }
        // Modifier je možda pušten prije nego što je grab počeo (brzi dodir Alt+Tab)
        if mods != 0 {
            let held = self.conn.query_pointer(screen.root)?.reply()?.mask.bits();
            if held & mods != mods {
                return self.confirm_switcher();
            }
        }
        log::info!("Switcher opened");
        Ok(())
    }

    pub(super) fn switcher_step(&mut self, backwards: bool) -> anyhow::Result<()> {
        if backwards { self.switcher.prev() } else { self.switcher.next() }
        self.switcher.render(&self.conn, &self.theme)?;
        Ok(())
    }

    pub(super) fn switcher_arrow(&mut self, dx: isize, dy: isize) -> anyhow::Result<()> {
        self.switcher.step(dx, dy);
        self.switcher.render(&self.conn, &self.theme)
    }

    /// Q u switcheru: zatvori izabrani prozor, switcher ostaje otvoren.
    pub(super) fn switcher_close_selected(&mut self) -> anyhow::Result<()> {
        let Some(wid) = self.switcher.selected_window() else { return Ok(()) };
        self.close_window(wid)?;
        if !self.switcher.remove(&self.conn, &self.theme, wid)? {
            self.cancel_switcher()?;
        }
        Ok(())
    }

    pub(super) fn cancel_switcher(&mut self) -> anyhow::Result<()> {
        self.switcher.hide(&self.conn)?;
        let _ = self.conn.ungrab_keyboard(CURRENT_TIME);
        Ok(())
    }

    pub(super) fn confirm_switcher(&mut self) -> anyhow::Result<()> {
        let selected = self.switcher.selected_window();
        self.switcher.hide(&self.conn)?;
        let _ = self.conn.ungrab_keyboard(CURRENT_TIME);
        if let Some(wid) = selected {
            log::info!("Switcher: focusing {:#x}", wid);
            // isto što i klik na taskbaru: vrati iz minimizacije, podigni, fokusiraj
            self.activate_window(wid)?;
        }
        Ok(())
    }

    /// Miš preko switchera ili runnera (pomjeranje). Vraća true ako je događaj njihov.
    pub(super) fn overlay_motion(&mut self, ev: &MotionNotifyEvent) -> anyhow::Result<bool> {
        if self.switcher.visible && self.switcher.window() == Some(ev.event) {
            self.switcher.hover(&self.conn, &self.theme, ev.event_x, ev.event_y)?;
            return Ok(true);
        }
        if self.runner.visible && self.runner.window() == Some(ev.event) {
            self.runner.handle_motion(&self.conn, &self.theme, ev.event_y)?;
            return Ok(true);
        }
        Ok(false)
    }

    /// Klik dok je switcher ili runner otvoren. Vraća true ako je klik potrošen.
    pub(super) fn overlay_click(&mut self, ev: &ButtonPressEvent) -> anyhow::Result<bool> {
        if self.switcher.visible {
            if self.switcher.window() == Some(ev.event) {
                if ev.detail == 1 {
                    if let Some(i) = self.switcher.index_at(ev.event_x, ev.event_y) {
                        self.switcher.select(i);
                        self.confirm_switcher()?;
                    }
                }
            } else {
                self.cancel_switcher()?;
            }
            return Ok(true);
        }
        if self.runner.visible {
            let inside = self.runner.window() == Some(ev.event);
            let action = self.runner.handle_click(&self.conn, &self.theme, ev.detail, inside, ev.event_y)?;
            self.run_runner_action(action)?;
            return Ok(inside);       // klik van runnera ga zatvara, ali stiže i prozoru
        }
        Ok(false)
    }

    /// Otvori runner sa listom otvorenih prozora.
    pub(super) fn open_runner(&mut self) -> anyhow::Result<()> {
        let screen = self.conn.setup().roots[self.screen_num].clone();
        let area = self.pointer_work_area();
        let ids: Vec<Window> = self.state.mru.iter().copied()
            .chain(self.state.workspaces.iter().flat_map(|w| w.windows.iter().copied()))
            .collect();
        let mut seen = std::collections::HashSet::new();
        let mut windows = Vec::new();
        for wid in ids {
            if !seen.insert(wid) { continue; }
            let Some(ws) = self.state.windows.get(&wid) else { continue };
            if ws.withdrawn || ws.skip_taskbar { continue; }
            let info = WindowInfo {
                id: wid, title: ws.title.clone(), class: ws.wm_class.clone(), desktop: ws.desktop,
                desktop_name: self.desktop_name(ws.desktop), minimized: ws.minimized,
            };
            let icon = self.window_icon(wid, 32);
            windows.push((info, icon));
        }
        let animate = self.config.appearance.windows.animations;
        let wcfg = &self.config.appearance.weather;
        let home = std::env::var_os("HOME").map(std::path::PathBuf::from).unwrap_or_default();
        let city = crate::weather::target(wcfg, &home).and_then(|t| t.city);
        self.runner.set_weather(wcfg.runner, city, Some(self.weather.lookups.clone()));
        self.runner.show(&self.conn, &screen, self.screen_num, &self.theme, area, windows, animate)
    }

    /// Ono što runner vrati poslije tastera ili klika.
    pub(super) fn run_runner_action(&mut self, action: RunnerAction) -> anyhow::Result<()> {
        match action {
            RunnerAction::None | RunnerAction::Close => {}
            RunnerAction::Launch(cmd) => {
                log::info!("Runner: {}", cmd);
                let _ = spawn_shell(&cmd);
            }
            RunnerAction::Activate(w) => self.activate_window(w)?,
            RunnerAction::WeatherLookup(city) => {
                self.weather.lookup(&city);
                self.runner.weather_updated(&self.conn, &self.theme)?;
            }
            RunnerAction::Copy(text) => {
                let q = format!("'{}'", text.replace('\'', "'\\''"));
                let _ = spawn_shell(&format!(
                    "printf %s {q} | xclip -selection clipboard 2>/dev/null || printf %s {q} | xsel -b 2>/dev/null; \
                     command -v notify-send >/dev/null && notify-send -a WaveWM -i accessories-calculator 'Kopirano' {q}"));
            }
            RunnerAction::Quit => {
                log::info!("Runner: odjava");
                self.quit = true;
            }
            RunnerAction::Reload => self.reload_all()?,
        }
        Ok(())
    }
}
