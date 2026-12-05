// crates/wm-lock/src/auth.rs

//! Provjera lozinke preko PAM-a (kao i3lock/swaylock). libpam se učitava pri pokretanju
//! (dlopen), pa za build ne trebaju PAM zaglavlja; ako biblioteke nema, ekran se uopšte ne
//! zaključava — bolje nego zaključan ekran koji se ne može otključati.

use std::ffi::{c_char, c_int, c_void, CString};
use std::path::Path;

const PAM_SUCCESS: c_int = 0;
const PAM_BUF_ERR: c_int = 5;
const PAM_CONV_ERR: c_int = 19;
const PAM_PROMPT_ECHO_OFF: c_int = 1;
const PAM_PROMPT_ECHO_ON: c_int = 2;
const PAM_ERROR_MSG: c_int = 3;
const PAM_TEXT_INFO: c_int = 4;
const PAM_REFRESH_CRED: c_int = 0x0010;

/// Podaci za razgovor sa PAM-om: lozinka i poruke koje PAM javi (npr. pam_faillock:
/// „nalog je zaključan zbog previše pokušaja“).
struct ConvData {
    password: *const c_char,
    messages: Vec<String>,
}

/// Ishod provjere: tačna lozinka, i zadnja poruka PAM-a (ako je bilo).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub ok: bool,
    pub message: Option<String>,
}

#[repr(C)]
struct PamMessage {
    msg_style: c_int,
    msg: *const c_char,
}

#[repr(C)]
struct PamResponse {
    resp: *mut c_char,
    resp_retcode: c_int,
}

type ConvFn = unsafe extern "C" fn(c_int, *mut *const PamMessage, *mut *mut PamResponse, *mut c_void) -> c_int;

#[repr(C)]
struct PamConv {
    conv: ConvFn,
    appdata_ptr: *mut c_void,
}

type StartFn = unsafe extern "C" fn(*const c_char, *const c_char, *const PamConv, *mut *mut c_void) -> c_int;
type HandleFn = unsafe extern "C" fn(*mut c_void, c_int) -> c_int;

pub struct Pam {
    start: StartFn,
    authenticate: HandleFn,
    setcred: HandleFn,
    end: HandleFn,
}

// funkcije iz libpam su obični pokazivači; biblioteka ostaje učitana do kraja procesa
unsafe impl Send for Pam {}
unsafe impl Sync for Pam {}

impl Pam {
    pub fn open() -> Result<Pam, String> {
        for name in ["libpam.so.0", "libpam.so"] {
            let cname = CString::new(name).unwrap_or_default();
            let lib = unsafe { libc::dlopen(cname.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
            if lib.is_null() {
                continue;
            }
            let sym = |s: &str| -> Option<*mut c_void> {
                let c = CString::new(s).ok()?;
                let p = unsafe { libc::dlsym(lib, c.as_ptr()) };
                (!p.is_null()).then_some(p)
            };
            let (Some(st), Some(au), Some(sc), Some(en)) =
                (sym("pam_start"), sym("pam_authenticate"), sym("pam_setcred"), sym("pam_end"))
            else {
                return Err(tr!("%1 lacks the required functions", name));
            };
            unsafe {
                return Ok(Pam {
                    start: std::mem::transmute::<*mut c_void, StartFn>(st),
                    authenticate: std::mem::transmute::<*mut c_void, HandleFn>(au),
                    setcred: std::mem::transmute::<*mut c_void, HandleFn>(sc),
                    end: std::mem::transmute::<*mut c_void, HandleFn>(en),
                });
            }
        }
        Err(tr!("libpam not found (package pam)"))
    }

    /// Ok(true) = lozinka tačna. Lozinka se poslije provjere briše iz memorije.
    pub fn check(&self, service: &str, user: &str, password: &mut String) -> Result<Outcome, String> {
        let svc = CString::new(service).map_err(|_| "invalid PAM service name".to_string())?;
        let usr = CString::new(user).map_err(|_| tr!("invalid user name"))?;
        let mut buf: Vec<u8> = Vec::with_capacity(password.len() + 1);
        buf.extend_from_slice(password.as_bytes());
        wipe(password);
        if buf.contains(&0) {
            buf.fill(0);
            return Ok(Outcome { ok: false, message: None });
        }
        buf.push(0);
        let mut data = ConvData { password: buf.as_ptr() as *const c_char, messages: Vec::new() };
        let conv = PamConv { conv: converse, appdata_ptr: &mut data as *mut ConvData as *mut c_void };
        let mut handle: *mut c_void = std::ptr::null_mut();
        let r = unsafe { (self.start)(svc.as_ptr(), usr.as_ptr(), &conv, &mut handle) };
        if r != PAM_SUCCESS || handle.is_null() {
            buf.fill(0);
            return Err(tr!("pam_start failed (%1)", r));
        }
        let r = unsafe { (self.authenticate)(handle, 0) };
        if r == PAM_SUCCESS {
            unsafe { (self.setcred)(handle, PAM_REFRESH_CRED) };
        }
        unsafe { (self.end)(handle, r) };
        buf.fill(0);
        let message = data.messages.iter().rev().find(|m| !m.trim().is_empty()).map(|m| m.trim().to_string());
        Ok(Outcome { ok: r == PAM_SUCCESS, message })
    }
}

/// PAM pita za lozinku: odgovori se kopijom (PAM je sam oslobađa).
unsafe extern "C" fn converse(n: c_int, msgs: *mut *const PamMessage, resp: *mut *mut PamResponse,
                              data: *mut c_void) -> c_int {
    if n <= 0 || n > 64 || msgs.is_null() || resp.is_null() {
        return PAM_CONV_ERR;
    }
    let out = libc::calloc(n as usize, std::mem::size_of::<PamResponse>()) as *mut PamResponse;
    if out.is_null() {
        return PAM_BUF_ERR;
    }
    let data = &mut *(data as *mut ConvData);
    for i in 0..n as usize {
        let m = *msgs.add(i);
        if m.is_null() {
            continue;
        }
        let style = (*m).msg_style;
        if style == PAM_PROMPT_ECHO_OFF || style == PAM_PROMPT_ECHO_ON {
            (*out.add(i)).resp = libc::strdup(data.password);
            (*out.add(i)).resp_retcode = 0;
        } else if (style == PAM_ERROR_MSG || style == PAM_TEXT_INFO) && !(*m).msg.is_null() && data.messages.len() < 16 {
            data.messages.push(std::ffi::CStr::from_ptr((*m).msg).to_string_lossy().into_owned());
        }
    }
    *resp = out;
    PAM_SUCCESS
}

/// Obriši sadržaj stringa (ne ostavlja lozinku u memoriji).
pub fn wipe(s: &mut String) {
    unsafe { s.as_mut_vec().fill(0) };
    s.clear();
}

/// Ukloni zadnji znak i obriši njegove bajtove.
pub fn pop_wipe(s: &mut String) {
    if let Some(c) = s.pop() {
        let n = s.len();
        unsafe {
            let v = s.as_mut_vec();
            std::ptr::write_bytes(v.as_mut_ptr().add(n), 0, c.len_utf8());
        }
    }
}

/// PAM servis: /etc/pam.d/wavewm-lock (instalira paket), inače `login` koji postoji svuda.
pub fn default_service() -> String {
    if Path::new("/etc/pam.d/wavewm-lock").exists() || Path::new("/usr/lib/pam.d/wavewm-lock").exists() {
        "wavewm-lock".into()
    } else {
        "login".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wipe_and_pop_clear_bytes() {
        let mut s = String::with_capacity(32);
        s.push_str("tajnač");
        pop_wipe(&mut s);
        assert_eq!(s, "tajna");
        let tail = unsafe { std::slice::from_raw_parts(s.as_ptr().add(5), 2) };
        assert_eq!(tail, &[0, 0]);                     // „č“ je obrisano, ne samo skraćeno
        wipe(&mut s);
        assert!(s.is_empty());
        let raw = unsafe { std::slice::from_raw_parts(s.as_ptr(), 5) };
        assert_eq!(raw, &[0; 5]);
        pop_wipe(&mut s);                              // prazan string: ništa
    }

    #[test]
    fn service_falls_back_to_login() {
        let s = default_service();
        assert!(s == "wavewm-lock" || s == "login");
    }
}
