// crates/wm-core/src/workspaces.rs

//! workspaces.rs — Prebacivanje između workspacesa.

use x11rb::connection::Connection;
use x11rb::protocol::xproto::*;

use crate::state::WmState;

/// Prebaci na workspace `index`. Sakrij prozore starog, prikaži novog.
/// Fokus ide na klijenta (ne na frame) zadnjeg neminimiziranog prozora novog workspacea;
/// `state.focused` je `None` ako takvog nema. Pozivalac je zadužen za EWMH i iscrtavanje.
pub fn switch_to<C: Connection>(
    conn: &C,
    state: &mut WmState,
    index: usize,
) -> anyhow::Result<()> {
    if index >= state.workspaces.len() || index == state.current_workspace {
        return Ok(());
    }

    let old = state.current_workspace;
    log::info!("Workspace: {} → {}", old + 1, index + 1);

    // Sakrij prozore starog workspacea
    let old_windows: Vec<_> = state.workspaces[old].windows.clone();
    for wid in &old_windows {
        if let Some(ws) = state.windows.get(wid) {
            if !ws.sticky {
                conn.unmap_window(ws.frame)?;
            }
        }
    }

    state.current_workspace = index;
    state.carry_sticky(old, index);

    // Prikaži prozore novog workspacea
    let new_windows: Vec<_> = state.workspaces[index].windows.clone();
    for wid in &new_windows {
        if let Some(ws) = state.windows.get(wid) {
            if !ws.minimized {
                conn.map_window(ws.frame)?;
            }
        }
    }

    conn.flush()?;

    // Fokusiraj zadnji neminimizirani prozor na novom workspaceu
    let target = state.next_focus_target();

    match target {
        Some(wid) => {
            conn.set_input_focus(InputFocus::POINTER_ROOT, wid, x11rb::CURRENT_TIME)?;
            state.focused = Some(wid);
            state.touch(wid);
        }
        None => {
            // Nema prozora — fokusiraj root
            if let Some(screen) = conn.setup().roots.first() {
                conn.set_input_focus(InputFocus::POINTER_ROOT, screen.root, x11rb::CURRENT_TIME)?;
            }
            state.focused = None;
        }
    }

    conn.flush()?;
    Ok(())
}

/// Pomjeri prozor na drugi workspace (ne pratimo ga vizualno).
pub fn move_window_to<C: Connection>(
    conn: &C,
    state: &mut WmState,
    wid: u32,
    target: usize,
) -> anyhow::Result<()> {
    if target >= state.workspaces.len() {
        return Ok(());
    }

    // Pronađi trenutni workspace prozora
    let current = state.windows.get(&wid).map(|w| w.desktop);
    if let Some(src) = current {
        if src == target {
            return Ok(());
        }
        state.workspaces[src].remove(wid);
        // Sakrij ako je na trenutnom
        if src == state.current_workspace {
            if let Some(ws) = state.windows.get(&wid) {
                conn.unmap_window(ws.frame)?;
            }
        }
    }

    state.workspaces[target].add(wid);
    if let Some(ws) = state.windows.get_mut(&wid) {
        ws.desktop = target;
    }

    conn.flush()?;
    log::debug!("Window {:x} moved to workspace {}", wid, target + 1);
    Ok(())
}
