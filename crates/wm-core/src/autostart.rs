// crates/wm-core/src/autostart.rs

//! autostart.rs — Pokretanje aplikacija pri startu WM-a.

use std::process::{Command, Stdio};

/// Pokreni `sh -c cmd` odvojeno od WM-a. Dijete se čeka u zasebnoj niti, pa kad završi
/// ne ostaje zombie. (SIGCHLD=SIG_IGN bi to riješio, ali ga nasljeđuju i pokrenuti programi
/// i kvari im wait().)
pub fn spawn_shell(cmd: &str) -> std::io::Result<()> {
    let mut child = Command::new("sh")
        .arg("-c")
        .arg(cmd)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

/// Pokreni sve autostart aplikacije.
pub fn run(apps: &[String]) {
    for app in apps {
        let app = app.trim();
        if app.is_empty() || app.starts_with('#') {
            continue;
        }

        log::info!("Autostart: {}", app);
        match spawn_shell(app) {
            Ok(_)    => log::debug!("Autostart OK: {}", app),
            Err(e)   => log::warn!("Autostart ERROR '{}': {}", app, e),
        }
    }
}
