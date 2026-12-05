//! Prevodi za Rust delove WaveWM-a.
//!
//! Izvorni tekst u kodu je engleski. Prevodi su isti gettext katalozi koje koriste Qt programi
//! (`po/<jezik>.po`, spisak u `po/LINGUAS`), ugrađeni u binarku (`build.rs` + `include_str!`), pa ništa ne
//! treba instalirati.
//!
//! ```ignore
//! use wm_i18n::{tr, trn};
//! let a = tr!("Lock screen");                       // "Zaključaj ekran"
//! let b = tr!("Saved to %1", path.display());       // %1, %2… se popunjavaju redom
//! let c = trn!("%n windows", count);                // oblik bira Plural-Forms kataloga (srpski: 1 / 2–4 / 5+)
//! ```
//!
//! Jezik (prvo što je zadato), isto kao `common/i18n.h`:
//!   1. `WAVEWM_LANG`
//!   2. `language = "…"` na vrhu `~/.config/wavewm/appearance.toml` (osim `"auto"`)
//!   3. isto u `$XDG_CONFIG_DIRS/wavewm/appearance.toml` (obično `/etc/xdg`; upisuje ga instaler/distribucija)
//!   4. `LANGUAGE`, `LC_ALL`, `LC_MESSAGES`, `LANG`
//!   5. engleski
use std::collections::HashMap;
use std::fmt::Display;
use std::path::{Path, PathBuf};
use std::sync::RwLock;

mod plural;
pub use plural::PluralRule;

// LANGUAGES i CATALOGS (iz po/LINGUAS)
include!(concat!(env!("OUT_DIR"), "/catalogs.rs"));

struct Catalog {
    lang: &'static str,
    rule: PluralRule,
    map: HashMap<String, Vec<String>>,
}

static CURRENT: RwLock<Option<Catalog>> = RwLock::new(None);

/// Da li postoji jezik sa tačno ovom oznakom (iz LANGUAGES)
fn known(code: &str) -> Option<&'static str> {
    LANGUAGES.iter().map(|(c, _)| *c).find(|c| *c == code)
}

/// Oznaka iz okruženja ili podešavanja → podržani jezik:
/// "de_AT.UTF-8" → "de", "pt_BR.UTF-8" → "pt_BR", "pt_PT" → "pt_BR" (isti jezik, drugi region),
/// "sr_RS.UTF-8@latin" → "sr@latin", "sr_RS" → "sr", "sh" → "sr@latin"; nepodržano → None
pub fn normalize(tag: &str) -> Option<&'static str> {
    let t = tag.trim();
    if t.is_empty() || t == "C" || t == "POSIX" {
        return None;
    }
    let (base, modifier) = match t.split_once('@') {
        Some((b, m)) => (b, Some(m.split('.').next().unwrap_or("").to_ascii_lowercase())),
        None => (t, None),
    };
    let base = base.split('.').next().unwrap_or("");
    let (lang, region) = match base.split_once(['_', '-']) {
        Some((l, r)) => (l.to_ascii_lowercase(), Some(r.to_ascii_uppercase())),
        None => (base.to_ascii_lowercase(), None),
    };
    if lang == "sh" {
        return known("sr@latin");
    }
    let mut candidates = Vec::with_capacity(4);
    if let (Some(r), Some(m)) = (&region, &modifier) {
        candidates.push(format!("{lang}_{r}@{m}"));
    }
    if let Some(m) = &modifier {
        candidates.push(format!("{lang}@{m}"));
    }
    if let Some(r) = &region {
        candidates.push(format!("{lang}_{r}"));
    }
    candidates.push(lang.clone());
    if let Some(c) = candidates.iter().find_map(|c| known(c)) {
        return Some(c);
    }
    // isti jezik u drugom regionu (pt_PT → pt_BR); varijanta sa modifikatorom (sr@latin) samo uz isti modifikator
    LANGUAGES.iter().map(|(c, _)| *c).find(|c| {
        c.split(['_', '@']).next() == Some(lang.as_str()) && !c.contains('@')
    })
}

/// `language` sa vrha appearance.toml (pre prve `[sekcije]`)
pub fn setting_from(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with('[') {
            break;
        }
        if let Some(rest) = l.strip_prefix("language") {
            let rest = rest.trim_start();
            if let Some(v) = rest.strip_prefix('=') {
                let v = v.trim();
                if let Some(inner) = v.strip_prefix('"').and_then(|x| x.split('"').next()) {
                    return Some(inner.trim().to_string());
                }
            }
        }
    }
    None
}

fn user_appearance() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("wavewm/appearance.toml"))
}

/// Podešavanje iz korisničkog fajla, a ako je "auto"/nema ga, iz sistemskog podrazumevanog
pub fn configured_setting(user: Option<&Path>) -> Option<String> {
    let user_value = user.and_then(setting_from);
    if let Some(v) = &user_value {
        if v != "auto" && !v.is_empty() {
            return user_value;
        }
    }
    let dirs = std::env::var("XDG_CONFIG_DIRS").ok().filter(|d| !d.is_empty()).unwrap_or_else(|| "/etc/xdg".into());
    for d in dirs.split(':').filter(|d| !d.is_empty()) {
        if let Some(v) = setting_from(&Path::new(d).join("wavewm/appearance.toml")) {
            return Some(v);
        }
    }
    user_value
}

/// Jezik sistema (LANGUAGE je lista „sr@latin:en“); zadat ali nepodržan → engleski
pub fn from_environment() -> &'static str {
    for var in ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"] {
        let Ok(v) = std::env::var(var) else { continue };
        if v.is_empty() {
            continue;
        }
        if let Some(n) = v.split(':').find_map(normalize) {
            return n;
        }
        if var != "LANGUAGE" {
            return "en";
        }
    }
    "en"
}

/// Konačni jezik: WAVEWM_LANG > podešavanje (osim "auto") > okruženje > engleski
pub fn resolve(setting: Option<&str>) -> &'static str {
    if let Some(n) = std::env::var("WAVEWM_LANG").ok().as_deref().and_then(normalize) {
        return n;
    }
    if let Some(n) = setting.filter(|s| *s != "auto").and_then(normalize) {
        return n;
    }
    from_environment()
}

/// Jezik koji je izričito zadat (`WAVEWM_LANG` ili `language` ≠ "auto" u podešavanjima), inače None —
/// tada se za nazive programa iz .desktop fajlova koristi sistemski `LANG` kakav jeste (npr. nemački).
pub fn explicit_language() -> Option<&'static str> {
    if let Some(n) = std::env::var("WAVEWM_LANG").ok().as_deref().and_then(normalize) {
        return Some(n);
    }
    let user = user_appearance();
    configured_setting(user.as_deref()).as_deref().filter(|s| *s != "auto").and_then(normalize)
}

/// Izaberi jezik prema podešavanjima i okruženju (poziva se na startu i posle promene podešavanja)
pub fn init() -> &'static str {
    let user = user_appearance();
    set_language(resolve(configured_setting(user.as_deref()).as_deref()))
}

/// Postavi jezik (oznaka iz LANGUAGES ili bilo šta što `normalize` prepoznaje); vraća onaj koji važi
pub fn set_language(lang: &str) -> &'static str {
    let lang = normalize(lang).unwrap_or("en");
    if language() == lang && CURRENT.read().map(|c| c.is_some()).unwrap_or(false) {
        return lang;
    }
    let text = CATALOGS.iter().find(|(c, _)| *c == lang).map(|(_, t)| *t);
    let rule = text.and_then(plural_forms).and_then(|p| PluralRule::parse(&p)).unwrap_or_default();
    let map = text.map(parse_po).unwrap_or_default();
    if let Ok(mut w) = CURRENT.write() {
        *w = Some(Catalog { lang, rule, map });
    }
    lang
}

/// Trenutni jezik ("en" dok se ne pozove init/set_language)
pub fn language() -> &'static str {
    CURRENT.read().ok().and_then(|c| c.as_ref().map(|c| c.lang)).unwrap_or("en")
}

/// Naziv jezika na tom jeziku ("de" → "Deutsch"); nepoznat → sama oznaka
pub fn language_name(code: &str) -> &str {
    LANGUAGES.iter().find(|(c, _)| *c == code).map(|(_, n)| *n).unwrap_or(code)
}

/// `Plural-Forms` iz zaglavlja .po teksta
pub fn plural_forms(po: &str) -> Option<String> {
    po.lines().take_while(|l| !l.trim().is_empty()).find_map(|l| {
        let v = l.trim().strip_prefix("\"Plural-Forms:")?;
        Some(v.trim_end_matches('"').trim_end_matches("\\n").trim().to_string())
    })
}

/// Prevod (ili izvorni engleski tekst)
pub fn tr(source: &str) -> String {
    lookup(source, None).unwrap_or_else(|| source.to_string())
}

/// Prevod sa množinom; `%n` se menja brojem
pub fn trn(source: &str, n: i64) -> String {
    lookup(source, Some(n)).unwrap_or_else(|| source.to_string()).replace("%n", &n.to_string())
}

fn lookup(source: &str, n: Option<i64>) -> Option<String> {
    let guard = CURRENT.read().ok()?;
    let cat = guard.as_ref()?;
    let forms = cat.map.get(source)?;
    let idx = match n {
        Some(n) if forms.len() > 1 => cat.rule.index(n),
        _ => 0,
    };
    forms.get(idx.min(forms.len() - 1)).filter(|s| !s.is_empty()).cloned()
}

/// "%1 od %2" + [a, b] → "a od b" (od većeg broja ka manjem, da %1 ne pojede %10)
pub fn fill(text: String, args: &[&dyn Display]) -> String {
    let mut out = text;
    for (i, a) in args.iter().enumerate().rev() {
        out = out.replace(&format!("%{}", i + 1), &a.to_string());
    }
    out
}

/// gettext .po → msgid → [msgstr…] (bez zaglavlja i praznih prevoda); unos sa msgctxt ima ključ "ctx\u{4}msgid"
pub fn parse_po(text: &str) -> HashMap<String, Vec<String>> {
    fn unquote(s: &str) -> String {
        let s = s.trim();
        let inner = s.strip_prefix('"').and_then(|x| x.strip_suffix('"')).unwrap_or("");
        let mut out = String::with_capacity(inner.len());
        let mut chars = inner.chars();
        while let Some(c) = chars.next() {
            if c == '\\' {
                match chars.next() {
                    Some('n') => out.push('\n'),
                    Some('t') => out.push('\t'),
                    Some(o) => out.push(o),
                    None => {}
                }
            } else {
                out.push(c);
            }
        }
        out
    }
    #[derive(PartialEq)]
    enum Field {
        None,
        Ctx,
        Id,
        Plural,
        Str(usize),
    }
    let mut map = HashMap::new();
    let (mut id, mut forms, mut field) = (String::new(), Vec::<String>::new(), Field::None);
    let mut ctx = String::new();
    let mut flush = |id: &mut String, forms: &mut Vec<String>, ctx: &mut String| {
        if !id.is_empty() && forms.iter().any(|f| !f.is_empty()) {
            let key = if ctx.is_empty() { std::mem::take(id) } else { format!("{ctx}\u{4}{id}") };
            map.insert(key, std::mem::take(forms));
        }
        id.clear();
        forms.clear();
        ctx.clear();
    };
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() {
            flush(&mut id, &mut forms, &mut ctx);
            field = Field::None;
            continue;
        }
        if line.starts_with('#') {
            continue;
        }
        if let Some(rest) = line.strip_prefix("msgctxt ") {
            flush(&mut id, &mut forms, &mut ctx);
            ctx = unquote(rest);
            field = Field::Ctx;
        } else if let Some(rest) = line.strip_prefix("msgid_plural ") {
            let _ = unquote(rest);
            field = Field::Plural;
        } else if let Some(rest) = line.strip_prefix("msgid ") {
            if !forms.is_empty() {
                flush(&mut id, &mut forms, &mut ctx);
            }
            id = unquote(rest);
            field = Field::Id;
        } else if let Some(rest) = line.strip_prefix("msgstr") {
            let (idx, value) = match rest.strip_prefix('[') {
                Some(r) => {
                    let close = r.find(']').unwrap_or(0);
                    (r[..close].parse().unwrap_or(0), &r[close + 1..])
                }
                None => (0, rest),
            };
            while forms.len() <= idx {
                forms.push(String::new());
            }
            forms[idx] = unquote(value);
            field = Field::Str(idx);
        } else if line.starts_with('"') {
            match field {
                Field::Ctx => ctx.push_str(&unquote(line)),
                Field::Id => id.push_str(&unquote(line)),
                Field::Str(i) => forms[i].push_str(&unquote(line)),
                _ => {}
            }
        }
    }
    flush(&mut id, &mut forms, &mut ctx);
    map
}

/// `tr!("Text")`, `tr!("Saved to %1", path)` — prevod, pa popunjavanje %1, %2…
#[macro_export]
macro_rules! tr {
    ($s:literal) => {
        $crate::tr($s)
    };
    ($s:literal, $($a:expr),+ $(,)?) => {
        $crate::fill($crate::tr($s), &[$(&$a as &dyn ::std::fmt::Display),+])
    };
}

/// `trn!("%n windows", n)`, `trn!("%n files in %1", n, dir)` — množina po pravilu jezika (Plural-Forms)
#[macro_export]
macro_rules! trn {
    ($s:literal, $n:expr) => {
        $crate::trn($s, ($n) as i64)
    };
    ($s:literal, $n:expr, $($a:expr),+ $(,)?) => {
        $crate::fill($crate::trn($s, ($n) as i64), &[$(&$a as &dyn ::std::fmt::Display),+])
    };
}

/// Označava tekst za `tools/i18n/extract.py` bez prevođenja (tabele); prevodi se kasnije sa `wm_i18n::tr(x)`.
#[macro_export]
macro_rules! n_ {
    ($s:literal) => {
        $s
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    // testovi menjaju globalni jezik i okruženje: jedan po jedan
    static LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn normalize_locale_tags() {
        assert_eq!(normalize("sr_RS.UTF-8@latin"), Some("sr@latin"));
        assert_eq!(normalize("sr_ME@latin"), Some("sr@latin"));
        assert_eq!(normalize("sr_RS.UTF-8"), Some("sr"));
        assert_eq!(normalize("sh_BA"), Some("sr@latin"));
        assert_eq!(normalize("en_GB"), Some("en"));
        assert_eq!(normalize("de_DE.UTF-8"), Some("de"));
        assert_eq!(normalize("de-AT"), Some("de"));
        assert_eq!(normalize("pt_BR.UTF-8"), Some("pt_BR"));
        assert_eq!(normalize("pt_PT.UTF-8"), Some("pt_BR"));
        assert_eq!(normalize("pt"), Some("pt_BR"));
        assert_eq!(normalize("uk_UA.UTF-8"), Some("uk"));
        assert_eq!(normalize("ru_UA"), Some("ru"));
        assert_eq!(normalize("ja_JP.UTF-8"), None);
        assert_eq!(normalize("C"), None);
        assert_eq!(normalize(""), None);
    }

    #[test]
    fn every_catalog_is_listed_named_and_has_a_plural_rule() {
        assert_eq!(LANGUAGES[0], ("en", "English"));
        assert_eq!(LANGUAGES.len(), CATALOGS.len() + 1);
        for (code, text) in CATALOGS {
            let name = language_name(code);
            assert!(name != *code, "{code}: nema X-Language-Name");
            let rule = PluralRule::parse(&plural_forms(text).unwrap()).unwrap_or_else(|| panic!("{code}: Plural-Forms"));
            assert_eq!(normalize(code), Some(*code));
            // svaki prevod množine ima onoliko oblika koliko kaže zaglavlje
            for (id, forms) in parse_po(text) {
                if forms.len() > 1 {
                    assert_eq!(forms.len(), rule.nplurals(), "{code}: {id}");
                }
            }
        }
    }

    #[test]
    fn po_parser_handles_context_and_continuation_lines() {
        let po = "msgid \"\"\nmsgstr \"\"\n\"Language: x\\n\"\n\nmsgctxt \"shift\"\nmsgid \"D\"\nmsgstr \"T\"\n\nmsgid \"D\"\nmsgstr \"\"\n\"Dee\"\n\nmsgid \"%n x\"\nmsgid_plural \"%n x\"\nmsgstr[0] \"a\"\nmsgstr[1] \"b\"\n";
        let m = parse_po(po);
        assert_eq!(m.get("shift\u{4}D"), Some(&vec!["T".to_string()]));
        assert_eq!(m.get("D"), Some(&vec!["Dee".to_string()]));
        assert_eq!(m.get("%n x").map(Vec::len), Some(2));
        assert_eq!(m.len(), 3);
    }

    #[test]
    fn catalogs_translate_and_fill() {
        let _g = LOCK.lock().unwrap();
        assert_eq!(set_language("en"), "en");
        assert_eq!(tr!("Apply"), "Apply");
        assert_eq!(trn!("%n open", 2), "2 open");
        assert_eq!(set_language("sr_RS.UTF-8@latin"), "sr@latin");
        assert_eq!(tr!("Apply"), "Primeni");
        assert_eq!(trn!("%n open", 1), "1 otvoren");
        assert_eq!(trn!("%n open", 3), "3 otvorena");
        assert_eq!(trn!("%n open", 7), "7 otvorenih");
        assert_eq!(tr!("Save failed: %1", "x"), "Greška pri čuvanju: x");
        assert_eq!(tr!("never translated %1", 5), "never translated 5");
        assert_eq!(set_language("sr"), "sr");
        assert_eq!(tr!("Apply"), "Примени");
        // poljski: 21 je „5+“ oblik (u srpskom je kao 1)
        assert_eq!(set_language("pl_PL.UTF-8"), "pl");
        assert_eq!(trn!("%n open", 1), "1 otwarte");
        assert_eq!(trn!("%n open", 3), "3 otwarte");
        assert_eq!(trn!("%n open", 21), "21 otwartych");
        assert_eq!(set_language("fr"), "fr");
        assert_eq!(trn!("%n open", 0), "0 ouverte");        // francuski: 0 je jednina
        assert_eq!(trn!("%n open", 2), "2 ouvertes");
        assert_eq!(set_language("de_AT.UTF-8"), "de");
        assert_eq!(tr!("Apply"), "Anwenden");
        assert_eq!(set_language("uk"), "uk");
        assert_eq!(trn!("%n open", 21), "21 відкрите");
        assert_eq!(fill("%1 i %10".into(), &[&"a", &2, &3, &4, &5, &6, &7, &8, &9, &"X"]), "a i X");
        set_language("en");
    }

    #[test]
    fn setting_and_resolution_order() {
        let _g = LOCK.lock().unwrap();
        let dir = std::env::temp_dir().join(format!("wm-i18n-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("etc/wavewm")).unwrap();
        std::fs::write(dir.join("etc/wavewm/appearance.toml"), "language = \"sr\"\n").unwrap();
        std::fs::write(dir.join("user.toml"), "theme = \"x\"\nlanguage = \"auto\"\n[desktop]\nlanguage = \"en\"\n").unwrap();
        std::env::set_var("XDG_CONFIG_DIRS", dir.join("etc"));
        assert_eq!(setting_from(&dir.join("user.toml")).as_deref(), Some("auto"));
        assert_eq!(configured_setting(Some(&dir.join("user.toml"))).as_deref(), Some("sr"));
        std::fs::write(dir.join("user.toml"), "language = \"en\"\n").unwrap();
        assert_eq!(configured_setting(Some(&dir.join("user.toml"))).as_deref(), Some("en"));
        std::env::remove_var("XDG_CONFIG_DIRS");

        for v in ["WAVEWM_LANG", "LANGUAGE", "LC_ALL", "LC_MESSAGES"] {
            std::env::remove_var(v);
        }
        std::env::set_var("LANG", "ja_JP.UTF-8");
        assert_eq!(resolve(None), "en");
        std::env::set_var("LANG", "de_DE.UTF-8");
        assert_eq!(resolve(None), "de");
        std::env::set_var("LANG", "sr_RS.UTF-8");
        assert_eq!(resolve(Some("auto")), "sr");
        assert_eq!(resolve(Some("en")), "en");
        std::env::set_var("WAVEWM_LANG", "sr@latin");
        assert_eq!(resolve(Some("en")), "sr@latin");
        std::env::remove_var("WAVEWM_LANG");
        std::env::remove_var("LANG");
        let _ = std::fs::remove_dir_all(dir);
    }
}
