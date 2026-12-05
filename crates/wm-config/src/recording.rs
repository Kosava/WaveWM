//! PID fajl snimanja ekrana (`wavewm --record` ga piše, isti poziv ponovo i `wavewm-capture` ga čitaju).
//!
//! Fajl je u `$XDG_RUNTIME_DIR` (samo vlasnik može da piše). Bez njega ide u `/tmp`, gde svako može da napravi
//! fajl ili simboličku vezu sa istim imenom; zato tamo ime nosi UID, upis ne prati simboličke veze, a čita se
//! samo običan fajl čiji je vlasnik ovaj korisnik. I sam proces mora biti NAŠ `ffmpeg`: PID iz starog fajla
//! je mogao dobiti neki drugi program (posle pada ili restarta), a njemu se SIGINT ne sme poslati.

use std::io::Write;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::PathBuf;

/// UID ovog procesa (vlasnik `/proc/self`), bez libc-a.
fn my_uid() -> Option<u32> {
    std::fs::metadata("/proc/self").ok().map(|m| m.uid())
}

pub fn pid_file() -> PathBuf {
    match std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).filter(|p| p.is_absolute()) {
        Some(dir) => dir.join("wavewm-record.pid"),
        None => std::env::temp_dir().join(format!("wavewm-record-{}.pid", my_uid().unwrap_or(0))),
    }
}

/// PID iz fajla, samo ako je fajl običan (ne veza) i naš.
pub fn read_pid() -> Option<u32> {
    let path = pid_file();
    let meta = std::fs::symlink_metadata(&path).ok()?;
    if !meta.file_type().is_file() || Some(meta.uid()) != my_uid() { return None; }
    std::fs::read_to_string(&path).ok()?.trim().parse().ok().filter(|&p| p > 1)
}

pub fn write_pid(pid: u32) -> std::io::Result<()> {
    let path = pid_file();
    let _ = std::fs::remove_file(&path);       // stara veza ili fajl: novi se pravi ispočetka
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600)
        .custom_flags(0o400000 /* O_NOFOLLOW */).open(&path)?;
    f.write_all(pid.to_string().as_bytes())
}

pub fn remove_pid() {
    let _ = std::fs::remove_file(pid_file());
}

/// Radi li proces `pid` kao `ffmpeg` ovog korisnika.
pub fn recorder_alive(pid: u32) -> bool {
    let ours = std::fs::metadata(format!("/proc/{pid}")).ok().map(|m| m.uid()) == my_uid();
    ours && std::fs::read_to_string(format!("/proc/{pid}/comm")).is_ok_and(|c| c.trim() == "ffmpeg")
}

/// Snimanje traje (naš živ `ffmpeg` iz PID fajla).
pub fn active() -> Option<u32> {
    read_pid().filter(|&p| recorder_alive(p))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pid_file_is_private_and_ignores_foreign_or_linked_files() {
        let dir = std::env::temp_dir().join(format!("wavewm-rec-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("XDG_RUNTIME_DIR", &dir);
        assert_eq!(pid_file(), dir.join("wavewm-record.pid"));
        assert_eq!(read_pid(), None);
        write_pid(4242).unwrap();
        assert_eq!(read_pid(), Some(4242));
        assert_eq!(std::fs::metadata(pid_file()).unwrap().mode() & 0o777, 0o600);
        assert!(!recorder_alive(std::process::id()), "ovaj test nije ffmpeg");
        assert_eq!(active(), None);

        // simbolička veza na tuđi fajl: ne čita se, a upis je zamenjuje novim fajlom (ne piše kroz nju)
        let target = dir.join("tudji");
        std::fs::write(&target, "1234").unwrap();
        remove_pid();
        std::os::unix::fs::symlink(&target, pid_file()).unwrap();
        assert_eq!(read_pid(), None);
        write_pid(77).unwrap();
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "1234");
        assert_eq!(read_pid(), Some(77));

        // bez XDG_RUNTIME_DIR: /tmp, ali ime nosi UID
        std::env::remove_var("XDG_RUNTIME_DIR");
        let name = pid_file().file_name().unwrap().to_string_lossy().into_owned();
        assert_eq!(name, format!("wavewm-record-{}.pid", my_uid().unwrap()));
        std::fs::remove_dir_all(&dir).ok();
    }
}
