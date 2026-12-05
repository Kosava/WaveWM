// crates/wm-core/src/runner/model.rs

//! Pretraga u runneru, bez X-a (testira se): programi, otvoreni prozori, račun, komanda u
//! terminalu, fajlovi i akcije sistema; tolerantno na greške u kucanju i bez kvačica
//! (`cudo` nalazi „čudo“, latinica nalazi ćirilicu); češće korišćeno ide na vrh.

use std::collections::HashMap;
use std::path::PathBuf;

use super::apps::AppEntry;
use super::calc;

// ── normalizacija i ocjena poklapanja ────────────────────────────────────────

/// Mala slova, bez kvačica, ćirilica u latinicu: „Đurđevdan“ → „durdevdan“, „Љубав“ → „ljubav“.
pub fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars().flat_map(char::to_lowercase) {
        let r: &str = match c {
            'č' | 'ć' | 'ç' => "c", 'š' | 'ś' => "s", 'ž' | 'ź' | 'ż' => "z", 'đ' => "d",
            'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' | 'ą' => "a", 'é' | 'è' | 'ê' | 'ë' | 'ę' | 'ě' => "e",
            'í' | 'ì' | 'î' | 'ï' => "i", 'ó' | 'ò' | 'ô' | 'ö' | 'õ' | 'ő' | 'ø' => "o",
            'ú' | 'ù' | 'û' | 'ü' | 'ů' | 'ű' => "u", 'ý' | 'ÿ' => "y", 'ñ' | 'ń' | 'ň' => "n",
            'ł' => "l", 'ř' => "r", 'ť' => "t", 'ď' => "d", 'ß' => "ss",
            'а' => "a", 'б' => "b", 'в' => "v", 'г' => "g", 'д' => "d", 'ђ' => "dj", 'е' => "e",
            'ж' => "z", 'з' => "z", 'и' => "i", 'ј' => "j", 'к' => "k", 'л' => "l", 'љ' => "lj",
            'м' => "m", 'н' => "n", 'њ' => "nj", 'о' => "o", 'п' => "p", 'р' => "r", 'с' => "s",
            'т' => "t", 'ћ' => "c", 'у' => "u", 'ф' => "f", 'х' => "h", 'ц' => "c", 'ч' => "c",
            'џ' => "dz", 'ш' => "s", 'й' => "j", 'ы' => "y", 'э' => "e", 'ю' => "ju", 'я' => "ja",
            'ё' => "e", 'є' => "e", 'і' => "i", 'ї' => "i", 'ь' | 'ъ' => "",
            _ => { out.push(c); continue; }
        };
        out.push_str(r);
    }
    out
}

/// Broj izmjena (umetanje, brisanje, zamjena, zamjena susjednih) između dva kratka niza.
fn edit_distance(a: &[char], b: &[char]) -> usize {
    let (n, m) = (a.len(), b.len());
    let mut d = vec![vec![0usize; m + 1]; n + 1];
    for (i, row) in d.iter_mut().enumerate() { row[0] = i; }
    for (j, cell) in d[0].iter_mut().enumerate() { *cell = j; }
    for i in 1..=n {
        for j in 1..=m {
            let cost = (a[i - 1] != b[j - 1]) as usize;
            d[i][j] = (d[i - 1][j] + 1).min(d[i][j - 1] + 1).min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d[i][j] = d[i][j].min(d[i - 2][j - 2] + 1);
            }
        }
    }
    d[n][m]
}

/// Ocjena poklapanja upita `q` sa tekstom `t` (oba već `fold`-ovana); None = ne poklapa se.
/// Početak imena > početak riječi > inicijali > sadrži > greška u kucanju > razbacana slova.
pub fn score(q: &str, t: &str) -> Option<i32> {
    if q.is_empty() || t.is_empty() { return None; }
    let qlen = q.chars().count() as i32;
    let tlen = t.chars().count() as i32;
    if t.starts_with(q) {
        return Some(1000 - (tlen - qlen).min(100));
    }
    let words: Vec<&str> = t.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    if words.iter().any(|w| w.starts_with(q)) {
        return Some(820 - (tlen - qlen).min(100));
    }
    if qlen >= 2 && words.len() >= 2 {
        let initials: String = words.iter().filter_map(|w| w.chars().next()).collect();
        if initials.starts_with(q) { return Some(760); }
    }
    if t.contains(q) {
        return Some(640 - (tlen - qlen).min(100));
    }
    // jedna greška (dva za duže upite) u odnosu na početak neke riječi: „firfox“, „fierfox“
    if qlen >= 4 {
        let qc: Vec<char> = q.chars().collect();
        let allowed = if qlen >= 7 { 2 } else { 1 };
        let best = words.iter().map(|w| {
            let wc: Vec<char> = w.chars().collect();
            (qc.len().saturating_sub(1)..=qc.len() + 1)
                .filter(|&l| l <= wc.len())
                .map(|l| edit_distance(&qc, &wc[..l]))
                .min().unwrap_or(usize::MAX)
        }).min().unwrap_or(usize::MAX);
        if best <= allowed {
            return Some(480 - 40 * best as i32);
        }
    }
    // razbacana slova po redu („gmp“ → gimp, „lbrwr“ → libreoffice writer)
    if qlen >= 2 {
        let mut ti = t.chars().peekable();
        let mut gaps = 0;
        let mut first = true;
        for qc in q.chars() {
            let mut skipped = 0;
            loop {
                match ti.next() {
                    Some(c) if c == qc => break,
                    Some(_) => skipped += 1,
                    None => return None,
                }
            }
            if !first { gaps += skipped; }
            first = false;
        }
        return Some((360 - gaps * 12).max(150));
    }
    None
}

// ── istorija (češće i skorije korišćeno ide na vrh) ──────────────────────────

#[derive(Debug, Default, Clone)]
pub struct History {
    entries: HashMap<String, (u32, u64)>,   // ključ → (broj pokretanja, zadnje vrijeme u s)
}

impl History {
    pub fn path() -> PathBuf {
        let base = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).filter(|p| p.is_absolute())
            .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/state"));
        base.join("wavewm/runner-history")
    }

    pub fn parse(text: &str) -> Self {
        let mut entries = HashMap::new();
        for line in text.lines() {
            let mut p = line.splitn(3, '\t');
            if let (Some(c), Some(t), Some(k)) = (p.next(), p.next(), p.next()) {
                if let (Ok(c), Ok(t)) = (c.parse(), t.parse()) {
                    if !k.is_empty() { entries.insert(k.to_string(), (c, t)); }
                }
            }
        }
        Self { entries }
    }

    pub fn load() -> Self {
        Self::parse(&std::fs::read_to_string(Self::path()).unwrap_or_default())
    }

    pub fn serialize(&self) -> String {
        let mut v: Vec<_> = self.entries.iter().collect();
        v.sort_by_key(|e| std::cmp::Reverse(e.1 .1));
        v.into_iter().take(300).map(|(k, (c, t))| format!("{c}\t{t}\t{k}\n")).collect()
    }

    pub fn record(&mut self, key: &str, now: u64) {
        if key.is_empty() || key.contains('\n') { return; }
        let e = self.entries.entry(key.to_string()).or_insert((0, now));
        e.0 = e.0.saturating_add(1);
        e.1 = now;
    }

    pub fn save(&self) {
        let p = Self::path();
        if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); }
        let _ = std::fs::write(p, self.serialize());
    }

    /// Dodatak ocjeni: broj pokretanja (do +250) i svježina (dan +80, sedmica +40).
    pub fn boost(&self, key: &str, now: u64) -> i32 {
        let Some(&(count, last)) = self.entries.get(key) else { return 0 };
        let age = now.saturating_sub(last);
        let fresh = if age < 86_400 { 80 } else if age < 7 * 86_400 { 40 } else { 0 };
        (count as i32 * 25).min(250) + fresh
    }

    /// Ključevi po „frecency“ (za prazan upit: nedavno korišćeno).
    pub fn recent(&self, now: u64) -> Vec<String> {
        let mut v: Vec<(&String, i32)> = self.entries.keys().map(|k| (k, self.boost(k, now))).collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
        v.into_iter().map(|(k, _)| k.clone()).collect()
    }
}

// ── stavke rezultata ─────────────────────────────────────────────────────────

/// Otvoren prozor (WM ga daje runneru).
#[derive(Debug, Clone, PartialEq)]
pub struct WindowInfo {
    pub id: u32,
    pub title: String,
    pub class: String,
    pub desktop: usize,
    pub desktop_name: String,
    pub minimized: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemAction { Logout, Lock, Settings, Reload, Screenshot, Suspend, Reboot, Poweroff }

pub const SYSTEM_ACTIONS: &[(SystemAction, &str, &str, &str, &[&str])] = &[
    // (akcija, naziv, opis, ikona, ključne reči); naziv i opis su engleski i prevode se pri prikazu
    (SystemAction::Settings, n_!("Settings"), n_!("Themes, shortcuts, mouse, keyboard…"), "preferences-system", &["postavke", "podesavanja", "settings", "opcije", "preferences", "options"]),
    (SystemAction::Screenshot, n_!("Screenshot"), n_!("Whole screen, window or area"), "applets-screenshooter", &["snimak", "screenshot", "print", "slika ekrana", "video"]),
    (SystemAction::Reload, n_!("Reload settings"), n_!("Reload the theme and settings"), "view-refresh", &["osvezi", "ponovo ucitaj", "reload", "refresh"]),
    (SystemAction::Lock, n_!("Lock screen"), "Win+L", "system-lock-screen", &["zakljucaj", "lock", "lock screen"]),
    (SystemAction::Logout, n_!("Log out"), n_!("End the WaveWM session"), "system-log-out", &["odjava", "odjavi", "logout", "log out", "izlaz", "izadji", "exit", "quit"]),
    (SystemAction::Suspend, n_!("Suspend"), "systemctl suspend", "system-suspend", &["spavanje", "suspend", "sleep", "uspavaj"]),
    (SystemAction::Reboot, n_!("Restart"), "systemctl reboot", "system-reboot", &["restart", "reboot", "ponovo pokreni", "resetuj"]),
    (SystemAction::Poweroff, n_!("Shut down"), "systemctl poweroff", "system-shutdown", &["iskljuci", "ugasi", "shutdown", "shut down", "poweroff", "gasenje", "power off"]),
];

#[derive(Debug, Clone, PartialEq)]
pub enum ItemKind {
    App(usize),
    /// akcija programa (`[Desktop Action]`): (program, akcija)
    Action(usize, usize),
    Window(u32),
    Calc(String),
    CalcError,
    /// komanda; `true` = u terminalu
    Command(String, bool),
    File(PathBuf, bool),
    System(SystemAction),
    /// vrijeme: tekst koji Enter kopira
    Weather(String),
    /// vrijeme za drugi grad: Enter ga traži
    WeatherLookup(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub kind: ItemKind,
    pub title: String,
    pub subtitle: String,
    /// ime ikone iz teme (ili apsolutna putanja); prozori koriste svoju `_NET_WM_ICON`
    pub icon: String,
    /// kratka oznaka desno
    pub badge: String,
    pub score: i32,
}

impl Item {
    /// Ključ u istoriji.
    pub fn history_key(&self, apps: &[AppEntry]) -> Option<String> {
        match &self.kind {
            ItemKind::App(i) | ItemKind::Action(i, _) => apps.get(*i).map(|a| format!("app:{}", a.id)),
            ItemKind::Command(c, _) => Some(format!("cmd:{c}")),
            ItemKind::System(a) => SYSTEM_ACTIONS.iter().find(|s| s.0 == *a).map(|s| format!("sys:{}", s.1)),   // isti ključ na svakom jeziku
            _ => None,
        }
    }
}

fn app_item(apps: &[AppEntry], i: usize, score: i32) -> Item {
    let a = &apps[i];
    let sub = if !a.comment.is_empty() { a.comment.clone() }
        else if !a.generic.is_empty() { a.generic.clone() }
        else { a.exec.clone() };
    Item {
        kind: ItemKind::App(i),
        title: a.name.clone(),
        subtitle: sub,
        icon: a.icon.clone(),
        badge: if a.actions.is_empty() { tr!("Application") } else { tr!("Application") + "  ›" },
        score,
    }
}

/// Akcije jednog programa (strelica desno na programu).
pub fn actions_of(apps: &[AppEntry], i: usize) -> Vec<Item> {
    let Some(a) = apps.get(i) else { return Vec::new() };
    let mut v = vec![Item {
        kind: ItemKind::App(i),
        title: tr!("Launch %1", a.name),
        subtitle: a.exec.clone(),
        icon: a.icon.clone(),
        badge: tr!("Application"),
        score: 0,
    }];
    v.extend(a.actions.iter().enumerate().map(|(j, act)| Item {
        kind: ItemKind::Action(i, j),
        title: act.name.clone(),
        subtitle: act.exec.clone(),
        icon: a.icon.clone(),
        badge: tr!("Action"),
        score: 0,
    }));
    v
}

fn expand_home(p: &str) -> PathBuf {
    if p == "~" { return PathBuf::from(std::env::var_os("HOME").unwrap_or_default()); }
    match p.strip_prefix("~/") {
        Some(rest) => PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(rest),
        None => PathBuf::from(p),
    }
}

/// Fajlovi i folderi za upit koji počinje sa `/` ili `~`: sadržaj foldera čije ime počinje
/// posljednjim dijelom upita (bez obzira na kvačice i velika slova). Folderi prvi.
pub fn files(query: &str, limit: usize) -> Vec<Item> {
    let (dir_part, prefix) = match query.rfind('/') {
        Some(i) => (&query[..=i], &query[i + 1..]),
        None => (query, ""),            // samo "~"
    };
    let dir = expand_home(if dir_part == "~" { "~" } else { dir_part });
    let pf = fold(prefix);
    let Ok(read) = std::fs::read_dir(&dir) else { return Vec::new() };
    let mut v: Vec<(bool, String, PathBuf)> = read.flatten().filter_map(|e| {
        let name = e.file_name().to_string_lossy().to_string();
        if name.starts_with('.') && !prefix.starts_with('.') { return None; }
        if !fold(&name).starts_with(&pf) { return None; }
        let p = e.path();
        Some((p.is_dir(), name, p))
    }).collect();
    v.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| fold(&a.1).cmp(&fold(&b.1))));
    v.into_iter().take(limit).map(|(is_dir, name, p)| Item {
        title: if is_dir { format!("{name}/") } else { name },
        subtitle: p.parent().map(|d| d.display().to_string()).unwrap_or_default(),
        icon: if is_dir { "folder".into() } else { "text-x-generic".into() },
        badge: if is_dir { tr!("Folder") } else { tr!("File") },
        kind: ItemKind::File(p, is_dir),
        score: 0,
    }).collect()
}

/// Upit u koji Tab dopunjava izabrani fajl/folder (`~` ostaje `~`).
pub fn complete_path(query: &str, item: &Item) -> Option<String> {
    let ItemKind::File(_, is_dir) = &item.kind else { return None };
    let dir = match query.rfind('/') { Some(i) => &query[..=i], None => "~/" };
    let name = item.title.trim_end_matches('/');
    Some(format!("{dir}{name}{}", if *is_dir { "/" } else { "" }))
}

/// Svi rezultati za upit.
pub fn search(query: &str, apps: &[AppEntry], windows: &[WindowInfo], hist: &History, now: u64) -> Vec<Item> {
    let raw = query.trim_start();
    // = račun
    if let Some(expr) = raw.strip_prefix('=') {
        return vec![calc_item(expr.trim())];
    }
    // > komanda
    if let Some(cmd) = raw.strip_prefix('>') {
        let cmd = cmd.trim();
        if cmd.is_empty() {
            return vec![Item { kind: ItemKind::CalcError, title: tr!("Type a command"),
                subtitle: tr!("e.g. > htop  (Enter = in a terminal, Shift+Enter = without a terminal)"),
                icon: "utilities-terminal".into(), badge: tr!("Command"), score: 0 }];
        }
        return vec![
            Item { kind: ItemKind::Command(cmd.into(), true), title: cmd.into(), subtitle: tr!("Run in a terminal"),
                icon: "utilities-terminal".into(), badge: tr!("Command"), score: 0 },
            Item { kind: ItemKind::Command(cmd.into(), false), title: cmd.into(), subtitle: tr!("Run without a terminal"),
                icon: "system-run".into(), badge: tr!("Command"), score: 0 },
        ];
    }
    // / ili ~ fajlovi
    if raw.starts_with('/') || raw.starts_with('~') {
        return files(raw, 50);
    }

    let q = fold(raw.trim());
    let mut out: Vec<Item> = Vec::new();

    if q.is_empty() {
        // prazan upit: nedavno korišćeno
        for key in hist.recent(now).into_iter().take(8) {
            if let Some(id) = key.strip_prefix("app:") {
                if let Some(i) = apps.iter().position(|a| a.id == id) {
                    out.push(app_item(apps, i, 0));
                }
            } else if let Some(cmd) = key.strip_prefix("cmd:") {
                out.push(Item { kind: ItemKind::Command(cmd.into(), true), title: cmd.into(),
                    subtitle: tr!("Recent command (in a terminal)"), icon: "utilities-terminal".into(),
                    badge: tr!("Command"), score: 0 });
            }
        }
        return out;
    }

    if calc::looks_like_math(raw) {
        let mut c = calc_item(raw.trim());
        c.score = 5000;
        out.push(c);
    }

    for (i, a) in apps.iter().enumerate() {
        let name = score(&q, &fold(&a.name));
        let name_en = if a.name_en != a.name { score(&q, &fold(&a.name_en)) } else { None };
        let generic = score(&q, &fold(&a.generic)).map(|s| s - 250);
        let kw = a.keywords.iter().filter_map(|k| score(&q, &fold(k))).max().map(|s| s - 280);
        let exec_bin = a.exec.split_whitespace().next().unwrap_or("").rsplit('/').next().unwrap_or("");
        let exec = score(&q, &fold(exec_bin)).map(|s| s - 200);
        let comment = if q.chars().count() >= 3 { fold(&a.comment).contains(&q).then_some(300) } else { None };
        let best = [name, name_en.map(|s| s - 20), generic, kw, exec, comment].into_iter().flatten().max();
        if let Some(s) = best {
            out.push(app_item(apps, i, s + hist.boost(&format!("app:{}", a.id), now)));
        }
    }

    for w in windows {
        let best = [score(&q, &fold(&w.title)), score(&q, &fold(&w.class))].into_iter().flatten().max();
        if let Some(s) = best {
            out.push(Item {
                kind: ItemKind::Window(w.id),
                title: if w.title.is_empty() { w.class.clone() } else { w.title.clone() },
                subtitle: if w.minimized { tr!("Open window · %1 · minimized", w.desktop_name) }
                          else { tr!("Open window · %1", w.desktop_name) },
                icon: w.class.to_lowercase(),
                badge: tr!("Window"),
                score: s - 30,
            });
        }
    }

    for (act, title, sub, icon, keys) in SYSTEM_ACTIONS {
        let shown = wm_i18n::tr(title);
        let best = [fold(&shown), fold(title)].into_iter().chain(keys.iter().map(|k| fold(k)))
            .filter_map(|k| score(&q, &k)).max();
        if let Some(s) = best {
            let key = format!("sys:{title}");
            out.push(Item { kind: ItemKind::System(*act), title: shown, subtitle: wm_i18n::tr(sub),
                icon: icon.to_string(), badge: tr!("System"), score: s - 120 + hist.boost(&key, now) });
        }
    }

    out.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase())));
    out.truncate(60);
    out
}

fn calc_item(expr: &str) -> Item {
    match calc::eval(expr) {
        Ok(v) => {
            let r = calc::format(v);
            Item { kind: ItemKind::Calc(r.clone()), title: format!("= {r}"), subtitle: tr!("%1   ·   Enter copies the result", expr),
                icon: "accessories-calculator".into(), badge: tr!("Calculator"), score: 0 }
        }
        Err(e) => Item { kind: ItemKind::CalcError, title: if expr.is_empty() { tr!("Type a calculation") } else { "…".into() },
            subtitle: if expr.is_empty() { tr!("e.g. = 15*1.2   (3+4)^2   20% of 150   sqrt(2)") } else { e },
            icon: "accessories-calculator".into(), badge: tr!("Calculator"), score: 0 },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(id: &str, name: &str) -> AppEntry {
        AppEntry { id: id.into(), name: name.into(), name_en: name.into(), exec: id.trim_end_matches(".desktop").into(), ..Default::default() }
    }

    #[test]
    fn folding_removes_diacritics_and_transliterates() {
        assert_eq!(fold("Čudo Šuma Žaba Ćup Đak"), "cudo suma zaba cup dak");
        assert_eq!(fold("Љубав и Ђорђе"), "ljubav i djordje");
        assert_eq!(fold("Терминал"), "terminal");
    }

    #[test]
    fn scoring_order() {
        let s = |q: &str, t: &str| score(&fold(q), &fold(t));
        assert!(s("fire", "Firefox").unwrap() > s("fire", "Bonfire Tool").unwrap());   // početak > riječ
        assert!(s("tool", "Bonfire Tool").unwrap() > s("ool", "Bonfire Tool").unwrap()); // riječ > sadrži
        assert!(s("lw", "LibreOffice Writer").is_some());                                  // inicijali
        assert!(s("firfox", "Firefox").is_some());                                         // greška
        assert!(s("fierfox", "Firefox").is_some());                                        // zamjena slova
        assert!(s("gmp", "GNU Image Manipulation Program gimp").is_some());               // razbacano
        assert!(s("cudo", "Čudo").unwrap() >= 900);                                        // bez kvačica
        assert!(s("terminal", "Терминал").unwrap() >= 900);                                // ćirilica
        assert_eq!(s("xyz", "Firefox"), None);
        assert_eq!(s("", "Firefox"), None);
    }

    #[test]
    fn search_ranks_apps_windows_system_and_history() {
        let mut apps = vec![app("gimp.desktop", "GIMP"), app("firefox.desktop", "Firefox"), app("fish.desktop", "Fish shell")];
        apps[1].keywords = vec!["browser".into()];
        apps[1].name = "Fajerfoks".into();
        let wins = vec![WindowInfo { id: 7, title: "Firefox — GitHub".into(), class: "firefox".into(), desktop: 1, desktop_name: "Web".into(), minimized: false }];
        let mut h = History::default();
        let now = 1_000_000;

        let r = search("fi", &apps, &wins, &h, now);
        assert!(matches!(r[0].kind, ItemKind::App(_)));
        assert!(r.iter().any(|i| i.kind == ItemKind::Window(7)));
        // engleski naziv i ključne riječi takođe nalaze program
        assert!(search("firefox", &apps, &[], &h, now).iter().any(|i| i.kind == ItemKind::App(1)));
        assert!(search("browser", &apps, &[], &h, now).iter().any(|i| i.kind == ItemKind::App(1)));
        // istorija gura češće korišćeno naprijed
        let before: Vec<_> = search("f", &apps, &[], &h, now).iter().map(|i| i.title.clone()).collect();
        for _ in 0..5 { h.record("app:fish.desktop", now); }
        let after: Vec<_> = search("f", &apps, &[], &h, now).iter().map(|i| i.title.clone()).collect();
        assert_eq!(after[0], "Fish shell", "prije: {before:?} poslije: {after:?}");
        // prazan upit = nedavno
        let recent = search("", &apps, &[], &h, now);
        assert_eq!(recent[0].title, "Fish shell");
        // sistem
        assert!(search("odjava", &apps, &[], &h, now).iter().any(|i| i.kind == ItemKind::System(SystemAction::Logout)));
        assert!(search("ugasi", &apps, &[], &h, now).iter().any(|i| i.kind == ItemKind::System(SystemAction::Poweroff)));
    }

    #[test]
    fn prefixes_calc_command_files() {
        let h = History::default();
        let r = search("= 2+2*2", &[], &[], &h, 0);
        assert_eq!(r[0].kind, ItemKind::Calc("6".into()));
        assert_eq!(search("=1/0", &[], &[], &h, 0)[0].kind, ItemKind::CalcError);
        // račun i bez = kad upit liči na račun, i to prvi
        assert_eq!(search("15*1,2", &[app("x.desktop", "X")], &[], &h, 0)[0].kind, ItemKind::Calc("18".into()));
        let c = search("> htop -d 5", &[], &[], &h, 0);
        assert_eq!(c[0].kind, ItemKind::Command("htop -d 5".into(), true));
        assert_eq!(c[1].kind, ItemKind::Command("htop -d 5".into(), false));

        let dir = std::env::temp_dir().join(format!("runner-files-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("Dokumenti")).unwrap();
        std::fs::create_dir_all(dir.join("Desktop")).unwrap();
        std::fs::write(dir.join("dnevnik.txt"), "x").unwrap();
        std::fs::write(dir.join(".skriven"), "x").unwrap();
        let q = format!("{}/d", dir.display());
        let f = search(&q, &[], &[], &h, 0);
        let titles: Vec<_> = f.iter().map(|i| i.title.as_str()).collect();
        assert_eq!(titles, vec!["Desktop/", "Dokumenti/", "dnevnik.txt"]);       // folderi prvi
        assert_eq!(complete_path(&q, &f[1]).unwrap(), format!("{}/Dokumenti/", dir.display()));
        assert!(search(&format!("{}/", dir.display()), &[], &[], &h, 0).iter().all(|i| !i.title.starts_with('.')));
        assert_eq!(search(&format!("{}/.s", dir.display()), &[], &[], &h, 0).len(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn app_actions_listed() {
        let mut a = app("firefox.desktop", "Firefox");
        a.actions = vec![super::super::apps::AppAction { name: "Novi privatni prozor".into(), exec: "firefox --private-window".into() }];
        let v = actions_of(&[a], 0);
        assert_eq!(v.len(), 2);
        assert_eq!(v[1].kind, ItemKind::Action(0, 0));
        assert_eq!(v[1].title, "Novi privatni prozor");
    }

    #[test]
    fn history_roundtrip_and_garbage() {
        let mut h = History::default();
        h.record("app:a.desktop", 100);
        h.record("app:a.desktop", 200);
        h.record("cmd:htop", 150);
        h.record("bad\nkey", 1);
        let p = History::parse(&h.serialize());
        assert_eq!(p.boost("app:a.desktop", 200), 2 * 25 + 80);
        assert_eq!(p.recent(200)[0], "app:a.desktop");
        assert_eq!(History::parse("smeće\nx\ty\tz\n1\t2\t\n").entries.len(), 0);
    }
}
