// crates/wm-core/src/state.rs

//! state.rs — Kompletno stanje WM-a u jednoj strukturi.

use std::collections::HashMap;
use x11rb::protocol::xproto::Window;

use crate::ewmh::{SizeHints, Strut};

/// Geometrija (x, y, širina, visina) kakva je bila prije maximize/fullscreen.
pub type Geometry = (i16, i16, u16, u16);

/// Informacije o jednom prozoru kojim WM upravlja.
#[derive(Debug, Clone)]
pub struct WindowState {
    pub id:          Window,
    pub frame:       Window,   // naš reparent frame prozor
    pub depth:       u8,       // dubina okvira: 32 za providne (ARGB) prozore, inače dubina ekrana
    pub x:           i16,      // pozicija frame-a
    pub y:           i16,
    pub width:       u16,      // veličina klijenta
    pub height:      u16,
    pub title:       String,
    pub wm_class:    String,
    pub desktop:     usize,
    pub minimized:   bool,
    pub maximized:   bool,
    pub fullscreen:  bool,
    /// Geometrija za povratak kad prozor izađe iz maximize/fullscreen.
    pub normal:      Option<Geometry>,
    /// Koliko sljedećih UnmapNotify događaja za klijenta treba ignorisati (reparent već
    /// mapiranog prozora pri adopt-u šalje jedan, a to nije minimizacija).
    pub ignore_unmaps: u32,
    /// Ograničenja veličine iz WM_NORMAL_HINTS
    pub hints:       SizeHints,
    /// `_NET_WM_STATE_ABOVE`: prozor ostaje iznad običnih
    pub above:       bool,
    /// Program traži pažnju (`DEMANDS_ATTENTION` ili urgency hint)
    pub attention:   bool,
    /// `WM_TRANSIENT_FOR`: roditelj dijaloga
    pub transient_for: Option<Window>,
    /// Prozor je „zalepljen“ uz pola/četvrtinu radne površine (Super+strelice, vučenje do ivice)
    pub snap:        Option<Snap>,
    /// `_NET_WM_STATE_STICKY`: prozor je na svim radnim prostorima (prati trenutni)
    pub sticky:      bool,
    /// `SKIP_TASKBAR` / `SKIP_PAGER`: panel ga ne prikazuje; Alt+Tab ga preskače (skip_taskbar)
    pub skip_taskbar: bool,
    pub skip_pager:  bool,
    /// Poslat je `_NET_WM_PING` na koji još nema odgovora (trenutak slanja)
    pub ping_sent:   Option<std::time::Instant>,
    /// Program nije odgovorio na ping: sljedeće zatvaranje ga ubija
    pub unresponsive: bool,
    /// Program crta sam naslovnu traku (`_MOTIF_WM_HINTS`): frame ostaje bez našeg titlebara
    pub undecorated: bool,
    /// Pravilo po aplikaciji traži titlebar (`Some(true)`) ili ne (`Some(false)`): `_MOTIF_WM_HINTS` se ne sluša
    pub titlebar_forced: Option<bool>,
    /// Program je sam sakrio prozor (unmap; npr. „zatvori u tray“): nije minimizacija, ne vidi se u panelu/Alt+Tab-u
    pub withdrawn: bool,
}

impl WindowState {
    /// Ping je poslat prije više od `timeout`, a odgovora nema.
    pub fn ping_overdue(&self, now: std::time::Instant, timeout: std::time::Duration) -> bool {
        self.ping_sent.is_some_and(|t| now.saturating_duration_since(t) >= timeout)
    }

    pub fn new(id: Window, frame: Window, x: i16, y: i16, w: u16, h: u16) -> Self {
        Self {
            id,
            frame,
            depth: 24,
            x, y,
            width: w,
            height: h,
            title:      String::new(),
            wm_class:   String::new(),
            desktop:    0,
            minimized:  false,
            maximized:  false,
            fullscreen: false,
            normal:     None,
            ignore_unmaps: 0,
            hints:      SizeHints::default(),
            above:      false,
            attention:  false,
            transient_for: None,
            sticky: false,
            skip_taskbar: false,
            skip_pager: false,
            ping_sent: None,
            unresponsive: false,
            undecorated: false,
            titlebar_forced: None,
            withdrawn: false,
            snap:       None,
        }
    }
}

/// Zona uz koju se prozor može zalepiti.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Snap {
    Left,
    Right,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl Snap {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "left"        => Some(Self::Left),
            "right"       => Some(Self::Right),
            "topleft"     => Some(Self::TopLeft),
            "topright"    => Some(Self::TopRight),
            "bottomleft"  => Some(Self::BottomLeft),
            "bottomright" => Some(Self::BottomRight),
            _ => None,
        }
    }

    /// Spoljni pravougaonik zone (x, y, širina, visina) unutar radne površine `area`.
    /// Dimenzije se dele tako da se dvije susjedne zone ne preklapaju (neparan piksel ide desnoj/donjoj).
    pub fn rect(self, area: (i16, i16, u16, u16)) -> (i16, i16, u16, u16) {
        let (ax, ay, aw, ah) = area;
        let lw = aw / 2;
        let rw = aw - lw;
        let th = ah / 2;
        let bh = ah - th;
        let (rx, by) = (ax + lw as i16, ay + th as i16);
        match self {
            Self::Left        => (ax, ay, lw, ah),
            Self::Right       => (rx, ay, rw, ah),
            Self::TopLeft     => (ax, ay, lw, th),
            Self::TopRight    => (rx, ay, rw, th),
            Self::BottomLeft  => (ax, by, lw, bh),
            Self::BottomRight => (rx, by, rw, bh),
        }
    }

    /// Zona za položaj pokazivača pri otpuštanju prozora: uz ivicu monitora (≤ `edge` px).
    /// `None` znači da nema zone, a `Some(None)` — gornja ivica (maksimizuj).
    pub fn for_pointer(px: i16, py: i16, mon: (i16, i16, u16, u16), edge: i16) -> Option<Option<Snap>> {
        let (mx, my, mw, mh) = mon;
        let left   = px <= mx + edge;
        let right  = px >= mx + mw as i16 - 1 - edge;
        let top    = py <= my + edge;
        let bottom = py >= my + mh as i16 - 1 - edge;
        match (left, right, top, bottom) {
            (true, _, true, _)  => Some(Some(Snap::TopLeft)),
            (_, true, true, _)  => Some(Some(Snap::TopRight)),
            (true, _, _, true)  => Some(Some(Snap::BottomLeft)),
            (_, true, _, true)  => Some(Some(Snap::BottomRight)),
            (true, ..)          => Some(Some(Snap::Left)),
            (_, true, ..)       => Some(Some(Snap::Right)),
            (_, _, true, _)     => Some(None),
            _ => None,
        }
    }
}

/// Stanje jednog workspacea.
#[derive(Debug, Clone)]
pub struct Workspace {
    pub name:   String,
    pub windows: Vec<Window>,  // redosljed = z-order
}

impl Workspace {
    pub fn new(_index: usize, name: &str) -> Self {
        Self { name: name.to_string(), windows: Vec::new() }
    }

    pub fn add(&mut self, wid: Window) {
        if !self.windows.contains(&wid) {
            self.windows.push(wid);
        }
    }

    pub fn remove(&mut self, wid: Window) {
        self.windows.retain(|&w| w != wid);
    }
}

/// Globalno stanje WM-a.
pub struct WmState {
    /// Svi upravljani prozori: client_id → WindowState
    pub windows:          HashMap<Window, WindowState>,
    /// Frame → client mapiranje (za pronalazak po frame ID-u)
    pub frame_to_client:  HashMap<Window, Window>,
    /// Dock prozori (paneli) koje WM ne stavlja u frame: prozor → strut
    pub docks:            HashMap<Window, Strut>,
    /// Trenutno aktivni prozor
    pub focused:          Option<Window>,
    /// Redoslijed fokusa, najskorije fokusirani prvi (za Alt+Tab i izbor sljedećeg fokusa)
    pub mru:              Vec<Window>,
    /// Workspacesi
    pub workspaces:       Vec<Workspace>,
    /// Aktivni workspace (0-indexed)
    pub current_workspace: usize,
    /// "Prikaži radnu površinu" je uključeno (`_NET_SHOWING_DESKTOP`)
    pub showing_desktop:  bool,
    /// Dimenzije screena
    pub screen_width:     u16,
    pub screen_height:    u16,
    /// Najmanje što se rezerviše uz donju ivicu, bez obzira na dockove (0 = ništa)
    pub panel_height:     u16,
    /// Monitori (RandR), primarni prvi; uvijek bar jedan (cijeli ekran ako RandR nije dostupan)
    pub monitors:         Vec<Rect>,
    /// Geometrija dock prozora: strut se oduzima samo od monitora koje dock dodiruje
    pub dock_rects:       HashMap<Window, Rect>,
}

/// Pravougaonik: x, y, širina, visina.
pub type Rect = (i16, i16, u16, u16);

fn rects_intersect(a: Rect, b: Rect) -> bool {
    let (ax, ay, aw, ah) = (a.0 as i32, a.1 as i32, a.2 as i32, a.3 as i32);
    let (bx, by, bw, bh) = (b.0 as i32, b.1 as i32, b.2 as i32, b.3 as i32);
    ax < bx + bw && bx < ax + aw && ay < by + bh && by < ay + ah
}

impl WmState {
    pub fn new(
        screen_width: u16,
        screen_height: u16,
        panel_height: u16,
        workspace_names: &[String],
    ) -> Self {
        let count = if workspace_names.is_empty() { 4 } else { workspace_names.len() };
        let workspaces = (0..count)
            .map(|i| {
                let name = workspace_names.get(i)
                    .cloned()
                    .unwrap_or_else(|| format!("{}", i + 1));
                Workspace::new(i, &name)
            })
            .collect();

        Self {
            windows:           HashMap::new(),
            frame_to_client:   HashMap::new(),
            docks:             HashMap::new(),
            focused:           None,
            mru:               Vec::new(),
            workspaces,
            current_workspace: 0,
            showing_desktop:   false,
            screen_width,
            screen_height,
            panel_height,
            monitors:          vec![(0, 0, screen_width, screen_height)],
            dock_rects:        HashMap::new(),
        }
    }

    // ── Window helpers ────────────────────────────────────────────────────

    pub fn add_window(&mut self, ws: WindowState) {
        let desktop = self.current_workspace;
        let id = ws.id;
        let frame = ws.frame;
        let mut ws = ws;
        ws.desktop = desktop;

        self.frame_to_client.insert(frame, id);
        self.workspaces[desktop].add(id);
        self.windows.insert(id, ws);
    }

    pub fn remove_window(&mut self, id: Window) -> Option<WindowState> {
        if let Some(ws) = self.windows.remove(&id) {
            self.frame_to_client.remove(&ws.frame);
            for workspace in &mut self.workspaces {
                workspace.remove(id);
            }
            self.mru.retain(|&w| w != id);
            if self.focused == Some(id) {
                self.focused = None;
            }
            Some(ws)
        } else {
            None
        }
    }

    /// Nova lista radnih prostora (imena i broj). Prozori sa ukinutih prostora prelaze na
    /// zadnji preostali. Vraća klijente čiji se `desktop` promijenio.
    pub fn set_workspaces(&mut self, names: &[String]) -> Vec<Window> {
        let count = names.len().max(1);
        let mut moved = Vec::new();
        while self.workspaces.len() > count {
            let gone = self.workspaces.pop().unwrap();
            let last = count - 1;
            for wid in gone.windows {
                self.workspaces[last].add(wid);
                if let Some(w) = self.windows.get_mut(&wid) {
                    w.desktop = last;
                }
                moved.push(wid);
            }
        }
        while self.workspaces.len() < count {
            let i = self.workspaces.len();
            self.workspaces.push(Workspace::new(i, ""));
        }
        for (i, w) in self.workspaces.iter_mut().enumerate() {
            w.name = names.get(i).cloned().unwrap_or_else(|| (i + 1).to_string());
        }
        if self.current_workspace >= count {
            self.current_workspace = count - 1;
        }
        moved
    }

    /// Prelazak sa radnog prostora `old` na `new`: „sticky“ prozori idu sa nama.
    /// Vraća prozore koji su prešli.
    pub fn carry_sticky(&mut self, old: usize, new: usize) -> Vec<Window> {
        if old == new || old >= self.workspaces.len() || new >= self.workspaces.len() {
            return Vec::new();
        }
        let carried: Vec<Window> = self.workspaces[old].windows.iter().copied()
            .filter(|w| self.windows.get(w).is_some_and(|ws| ws.sticky)).collect();
        for &w in &carried {
            self.workspaces[old].remove(w);
            self.workspaces[new].add(w);
            if let Some(ws) = self.windows.get_mut(&w) { ws.desktop = new; }
        }
        carried
    }

    /// Prozori za Alt+Tab: kao `visible_mru`, bez onih koji su označeni `SKIP_TASKBAR`.
    pub fn switcher_list(&self) -> Vec<Window> {
        self.visible_mru().into_iter()
            .filter(|w| self.windows.get(w).is_none_or(|ws| !ws.skip_taskbar && !ws.withdrawn))
            .collect()
    }

    pub fn client_for_frame(&self, frame: Window) -> Option<Window> {
        self.frame_to_client.get(&frame).copied()
    }

    #[cfg(test)]
    pub fn get_mut(&mut self, id: Window) -> Option<&mut WindowState> {
        self.windows.get_mut(&id)
    }

    // ── Workspace helpers ─────────────────────────────────────────────────

    /// Prozor je upravo fokusiran: ide na početak MRU liste.
    pub fn touch(&mut self, id: Window) {
        self.mru.retain(|&w| w != id);
        self.mru.insert(0, id);
    }

    /// Prozori trenutnog workspacea, najskorije korišteni prvi.
    pub fn visible_mru(&self) -> Vec<Window> {
        let on_ws = &self.workspaces[self.current_workspace].windows;
        let mut out: Vec<Window> = self.mru.iter().copied().filter(|w| on_ws.contains(w)).collect();
        // prozori koji još nisu bili fokusirani idu na kraj, od najnovijeg
        let rest: Vec<Window> = on_ws.iter().rev().copied().filter(|w| !out.contains(w)).collect();
        out.extend(rest);
        out
    }

    /// Prvi neminimizirani prozor trenutnog workspacea po MRU redoslijedu.
    pub fn next_focus_target(&self) -> Option<Window> {
        self.visible_mru().into_iter()
            .find(|w| self.windows.get(w).is_some_and(|ws| !ws.minimized))
    }

    pub fn visible_windows(&self) -> Vec<Window> {
        self.workspaces[self.current_workspace].windows.clone()
    }

    /// Radna površina (x, y, širina, visina): ekran bez onoga što rezervišu dock prozori.
    /// Uz svaku ivicu važi najveći strut među dockovima.
    /// Radna površina primarnog monitora.
    pub fn work_area(&self) -> Rect {
        self.work_area_of(0)
    }

    /// Postavi listu monitora; prazna ili besmislena lista znači jedan monitor preko cijelog ekrana.
    pub fn set_monitors(&mut self, mut monitors: Vec<Rect>) {
        monitors.retain(|m| m.2 > 0 && m.3 > 0);
        if monitors.is_empty() {
            monitors.push((0, 0, self.screen_width, self.screen_height));
        }
        self.monitors = monitors;
    }

    /// Indeks monitora koji sadrži tačku, inače najbližeg.
    pub fn monitor_at(&self, x: i32, y: i32) -> usize {
        let dist = |m: &Rect| -> i64 {
            let dx = (m.0 as i32 - x).max(0).max(x - (m.0 as i32 + m.2 as i32 - 1)) as i64;
            let dy = (m.1 as i32 - y).max(0).max(y - (m.1 as i32 + m.3 as i32 - 1)) as i64;
            dx * dx + dy * dy
        };
        self.monitors.iter().enumerate()
            .min_by_key(|(_, m)| dist(m))
            .map_or(0, |(i, _)| i)
    }

    /// Radna površina monitora ispod tačke.
    pub fn work_area_at(&self, x: i32, y: i32) -> Rect {
        self.work_area_of(self.monitor_at(x, y))
    }

    /// Obuhvat radnih površina svih monitora (za ograničavanje vučenja prozora).
    pub fn work_bounds(&self) -> Rect {
        let areas: Vec<Rect> = (0..self.monitors.len()).map(|i| self.work_area_of(i)).collect();
        let l = areas.iter().map(|m| m.0 as i32).min().unwrap_or(0);
        let t = areas.iter().map(|m| m.1 as i32).min().unwrap_or(0);
        let r = areas.iter().map(|m| m.0 as i32 + m.2 as i32).max().unwrap_or(0);
        let b = areas.iter().map(|m| m.1 as i32 + m.3 as i32).max().unwrap_or(0);
        (l as i16, t as i16, (r - l) as u16, (b - t) as u16)
    }

    /// Radna površina jednog monitora: monitor minus prostor koji rezervišu dockovi.
    /// Strut je mjeren od ivice cijelog ekrana, pa se na monitoru koji nije uz tu ivicu gubi manje.
    pub fn work_area_of(&self, mon: usize) -> Rect {
        let full = (0, 0, self.screen_width, self.screen_height);
        let m = self.monitors.get(mon).copied().unwrap_or(full);
        let (mx, my, mw, mh) = (m.0 as i32, m.1 as i32, m.2 as i32, m.3 as i32);
        let (sw, sh) = (self.screen_width as i32, self.screen_height as i32);
        let (mut l, mut r, mut t, mut b) = (0i32, 0i32, 0i32, 0i32);
        if my + mh >= sh {
            b = self.panel_height as i32;
        }
        for (win, s) in &self.docks {
            if let Some(&dr) = self.dock_rects.get(win) {
                if !rects_intersect(dr, m) { continue; }
            }
            l = l.max(s.left as i32 - mx);
            r = r.max(s.right as i32 - (sw - (mx + mw)));
            t = t.max(s.top as i32 - my);
            b = b.max(s.bottom as i32 - (sh - (my + mh)));
        }
        // pogrešan strut ne smije da pojede cijeli monitor
        let l = l.clamp(0, mw);
        let r = r.clamp(0, mw - l);
        let t = t.clamp(0, mh);
        let b = b.clamp(0, mh - t);
        ((mx + l) as i16, (my + t) as i16, (mw - l - r) as u16, (mh - t - b) as u16)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> WmState {
        WmState::new(1000, 800, 0, &[])
    }

    fn add(s: &mut WmState, id: Window) {
        s.add_window(WindowState::new(id, id + 1000, 0, 0, 10, 10));
    }

    #[test]
    fn set_workspaces_shrinks_moves_windows_and_renames() {
        let mut s = state();
        for id in [1, 2] { add(&mut s, id); }
        s.workspaces[3].add(9);
        s.windows.insert(9, WindowState::new(9, 1009, 0, 0, 10, 10));
        s.windows.get_mut(&9).unwrap().desktop = 3;
        s.current_workspace = 3;
        let names: Vec<String> = ["a", "b"].iter().map(|x| x.to_string()).collect();
        let moved = s.set_workspaces(&names);
        assert_eq!(s.workspaces.len(), 2);
        assert_eq!(s.workspaces[1].name, "b");
        assert_eq!(moved, vec![9]);
        assert_eq!(s.windows[&9].desktop, 1);
        assert!(s.workspaces[1].windows.contains(&9));
        assert_eq!(s.current_workspace, 1);
        assert!(s.workspaces[0].windows.contains(&1));       // prozori na ostalim prostorima ostaju
    }

    #[test]
    fn set_workspaces_grows() {
        let mut s = state();
        let names: Vec<String> = (1..=6).map(|i| format!("w{i}")).collect();
        assert!(s.set_workspaces(&names).is_empty());
        assert_eq!(s.workspaces.len(), 6);
        assert_eq!(s.workspaces[5].name, "w6");
    }

    #[test]
    fn sticky_windows_follow_workspace_switch() {
        let mut s = state();
        for id in [1, 2, 3] { add(&mut s, id); }
        s.get_mut(2).unwrap().sticky = true;
        let moved = s.carry_sticky(0, 2);
        assert_eq!(moved, vec![2]);
        assert_eq!(s.workspaces[2].windows, vec![2]);
        assert_eq!(s.workspaces[0].windows, vec![1, 3]);
        assert_eq!(s.windows[&2].desktop, 2);
        assert!(s.carry_sticky(0, 0).is_empty());
        assert!(s.carry_sticky(0, 99).is_empty());
    }

    #[test]
    fn switcher_skips_skip_taskbar_windows() {
        let mut s = state();
        for id in [1, 2, 3] { add(&mut s, id); }
        s.touch(1); s.touch(2); s.touch(3);
        s.get_mut(2).unwrap().skip_taskbar = true;
        assert_eq!(s.switcher_list(), vec![3, 1]);
        assert_eq!(s.visible_mru(), vec![3, 2, 1]);       // fokus i dalje može na njega
    }

    #[test]
    fn ping_overdue_needs_timeout_and_pending_ping() {
        use std::time::{Duration, Instant};
        let mut w = WindowState::new(1, 2, 0, 0, 10, 10);
        let t0 = Instant::now();
        assert!(!w.ping_overdue(t0 + Duration::from_secs(60), Duration::from_secs(5)));   // nema pinga
        w.ping_sent = Some(t0);
        assert!(!w.ping_overdue(t0 + Duration::from_secs(4), Duration::from_secs(5)));
        assert!(w.ping_overdue(t0 + Duration::from_secs(5), Duration::from_secs(5)));
        assert!(!w.ping_overdue(t0 - Duration::from_secs(1), Duration::from_secs(5)));    // sat unazad ne pravi paniku
    }

    #[test]
    fn mru_orders_by_last_focus() {
        let mut s = state();
        for id in [1, 2, 3] { add(&mut s, id); }
        s.touch(1); s.touch(2); s.touch(3); s.touch(1);
        assert_eq!(s.visible_mru(), vec![1, 3, 2]);
    }

    #[test]
    fn mru_puts_never_focused_last_and_drops_removed() {
        let mut s = state();
        for id in [1, 2, 3] { add(&mut s, id); }
        s.touch(2);
        assert_eq!(s.visible_mru(), vec![2, 3, 1]);
        s.remove_window(2);
        assert_eq!(s.visible_mru(), vec![3, 1]);
    }

    #[test]
    fn focus_target_skips_minimized() {
        let mut s = state();
        for id in [1, 2] { add(&mut s, id); }
        s.touch(1); s.touch(2);
        s.get_mut(2).unwrap().minimized = true;
        assert_eq!(s.next_focus_target(), Some(1));
    }

    #[test]
    fn work_area_without_docks_is_whole_screen() {
        assert_eq!(state().work_area(), (0, 0, 1000, 800));
    }

    #[test]
    fn work_area_uses_largest_strut_per_edge() {
        let mut s = state();
        s.docks.insert(1, Strut { bottom: 40, ..Default::default() });
        s.docks.insert(2, Strut { bottom: 30, top: 20, ..Default::default() });
        assert_eq!(s.work_area(), (0, 20, 1000, 740));
    }

    #[test]
    fn work_area_survives_absurd_strut() {
        let mut s = state();
        s.docks.insert(1, Strut { left: 5000, right: 5000, top: 5000, bottom: 5000 });
        let (_, _, w, h) = s.work_area();
        assert_eq!((w, h), (0, 0));
    }

    fn two_monitors() -> WmState {
        let mut s = WmState::new(2000, 800, 0, &[]);
        s.set_monitors(vec![(0, 0, 1000, 800), (1000, 0, 1000, 800)]);
        s
    }

    #[test]
    fn dock_only_reduces_monitor_it_sits_on() {
        let mut s = two_monitors();
        s.docks.insert(7, Strut { bottom: 40, ..Default::default() });
        s.dock_rects.insert(7, (1000, 760, 1000, 40));          // panel na drugom monitoru
        assert_eq!(s.work_area_of(0), (0, 0, 1000, 800));
        assert_eq!(s.work_area_of(1), (1000, 0, 1000, 760));
    }

    #[test]
    fn strut_without_known_rect_uses_screen_edges() {
        let mut s = two_monitors();
        // lijevi strut od 30 px važi samo za monitor uz lijevu ivicu ekrana
        s.docks.insert(1, Strut { left: 30, ..Default::default() });
        assert_eq!(s.work_area_of(0), (30, 0, 970, 800));
        assert_eq!(s.work_area_of(1), (1000, 0, 1000, 800));
    }

    #[test]
    fn monitor_at_picks_containing_or_nearest() {
        let s = two_monitors();
        assert_eq!(s.monitor_at(10, 10), 0);
        assert_eq!(s.monitor_at(1500, 700), 1);
        assert_eq!(s.monitor_at(5000, 400), 1);     // izvan svih: najbliži
        assert_eq!(s.monitor_at(-50, 900), 0);
        assert_eq!(s.work_bounds(), (0, 0, 2000, 800));
    }

    #[test]
    fn empty_monitor_list_falls_back_to_screen() {
        let mut s = WmState::new(1280, 720, 0, &[]);
        s.set_monitors(vec![(0, 0, 0, 0)]);
        assert_eq!(s.monitors, vec![(0, 0, 1280, 720)]);
    }
}

#[cfg(test)]
mod snap_tests {
    use super::*;

    #[test]
    fn halves_cover_area_without_overlap() {
        let area = (10, 20, 1001, 701);
        let l = Snap::Left.rect(area);
        let r = Snap::Right.rect(area);
        assert_eq!(l, (10, 20, 500, 701));
        assert_eq!(r, (510, 20, 501, 701));
        assert_eq!(l.0 as i32 + l.2 as i32, r.0 as i32);           // bez rupe i preklapanja
        assert_eq!(r.0 as i32 + r.2 as i32, area.0 as i32 + area.2 as i32);
    }

    #[test]
    fn quarters_tile_the_area() {
        let area = (0, 0, 1000, 700);
        assert_eq!(Snap::TopLeft.rect(area), (0, 0, 500, 350));
        assert_eq!(Snap::TopRight.rect(area), (500, 0, 500, 350));
        assert_eq!(Snap::BottomLeft.rect(area), (0, 350, 500, 350));
        assert_eq!(Snap::BottomRight.rect(area), (500, 350, 500, 350));
    }

    #[test]
    fn pointer_edges_pick_zone() {
        let mon = (0, 0, 1920, 1080);
        assert_eq!(Snap::for_pointer(960, 540, mon, 2), None);
        assert_eq!(Snap::for_pointer(0, 540, mon, 2), Some(Some(Snap::Left)));
        assert_eq!(Snap::for_pointer(1919, 540, mon, 2), Some(Some(Snap::Right)));
        assert_eq!(Snap::for_pointer(960, 0, mon, 2), Some(None));                 // vrh = maksimizuj
        assert_eq!(Snap::for_pointer(0, 0, mon, 2), Some(Some(Snap::TopLeft)));
        assert_eq!(Snap::for_pointer(1919, 1079, mon, 2), Some(Some(Snap::BottomRight)));
        assert_eq!(Snap::for_pointer(960, 1079, mon, 2), None);                    // dno samo po sebi ništa ne radi
        // drugi monitor sa pomakom
        assert_eq!(Snap::for_pointer(1920, 500, (1920, 0, 1280, 1024), 2), Some(Some(Snap::Left)));
    }

    #[test]
    fn parse_names() {
        assert_eq!(Snap::parse("left"), Some(Snap::Left));
        assert_eq!(Snap::parse("bottomright"), Some(Snap::BottomRight));
        assert_eq!(Snap::parse("up"), None);
    }
}

