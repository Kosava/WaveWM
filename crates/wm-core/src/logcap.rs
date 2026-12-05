//! Ograničenje veličine loga dok sesija traje (AUDIT R8).
//!
//! `wavewm-session` šalje izlaz WM-a i svih programa iz autostarta u
//! `~/.local/state/wavewm/wavewm.log` (otvoren sa `>>`, tj. O_APPEND) i skraćuje ga samo pri
//! prijavi. Sesija koja traje sedmicama, sa programom koji puno piše, mogla bi napuniti disk.
//! Zato WM jednom u minuti provjeri log: kad pređe granicu, sadržaj se kopira u `wavewm.log.old`
//! i log se skrati na nulu („copytruncate“, kao logrotate). Svi procesi pišu sa O_APPEND, pa
//! nastavljaju od početka bez ikakve promjene kod sebe. Ako stderr nije običan fajl (terminal,
//! journald, pipe), ne radi se ništa.

use std::path::{Path, PathBuf};
use std::time::Duration;

/// Podrazumijevana granica: 5 MB (promjenjivo sa `WAVEWM_LOG_MAX_MB`).
pub const DEFAULT_MAX: u64 = 5 * 1024 * 1024;

/// Ako je `path` običan fajl veći od `max`: kopija u `<path>.old`, pa skraćivanje. Vraća je li skraćen.
pub fn cap_file(path: &Path, max: u64) -> std::io::Result<bool> {
    let meta = std::fs::metadata(path)?;
    if !meta.is_file() || meta.len() <= max {
        return Ok(false);
    }
    let mut old = path.as_os_str().to_owned();
    old.push(".old");
    std::fs::copy(path, PathBuf::from(old))?;
    std::fs::OpenOptions::new().write(true).open(path)?.set_len(0)?;
    Ok(true)
}

/// Fajl na koji ide stderr ovog procesa, ako je to običan fajl.
fn stderr_file() -> Option<PathBuf> {
    let p = std::fs::read_link("/proc/self/fd/2").ok()?;
    std::fs::metadata(&p).ok()?.is_file().then_some(p)
}

/// Pokreni nadzor u pozadini (ne radi ništa kad stderr nije fajl).
pub fn start() {
    let Some(path) = stderr_file() else { return };
    let max = std::env::var("WAVEWM_LOG_MAX_MB").ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .filter(|&mb| mb > 0)
        .map_or(DEFAULT_MAX, |mb| mb * 1024 * 1024);
    let _ = std::thread::Builder::new().name("logcap".into()).spawn(move || loop {
        std::thread::sleep(Duration::from_secs(60));
        match cap_file(&path, max) {
            Ok(true) => log::info!("Log exceeded {} MB: the old content is in {}.old", max / 1024 / 1024, path.display()),
            Ok(false) => {}
            Err(_) => return,       // fajl je obrisan/premješten: nadzor nema smisla
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn truncates_big_log_and_keeps_appending() {
        let dir = std::env::temp_dir().join(format!("logcap-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("wavewm.log");
        let mut writer = std::fs::OpenOptions::new().create(true).append(true).open(&log).unwrap();
        writer.write_all(&vec![b'x'; 2000]).unwrap();
        assert!(!cap_file(&log, 4000).unwrap(), "ispod granice se ne dira");
        writer.write_all(&vec![b'y'; 3000]).unwrap();
        assert!(cap_file(&log, 4000).unwrap());
        assert_eq!(std::fs::metadata(dir.join("wavewm.log.old")).unwrap().len(), 5000);
        assert_eq!(std::fs::metadata(&log).unwrap().len(), 0);
        // proces koji već piše (O_APPEND) nastavlja od početka, bez rupe
        writer.write_all(b"novo\n").unwrap();
        assert_eq!(std::fs::read(&log).unwrap(), b"novo\n");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
