// crates/wm-core/src/weather.rs

//! Vrijeme (Open-Meteo, bez ključa): lokacija iz WavePanela ili iz postavki, preuzimanje preko
//! `curl`-a u pozadinskoj niti, keš u `~/.cache/wavewm/weather.json` (njega čita i widget na
//! radnoj površini), i stavka u runneru.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use wm_config::WeatherConfig;

/// Koliko je keš svjež (Open-Meteo osvježava podatke svakih 15 min).
pub const FRESH_SECS: u64 = 15 * 60;

#[derive(Debug, Clone, PartialEq)]
pub struct Location {
    pub name: String,
    pub lat: f64,
    pub lon: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Day {
    pub date: String,
    /// kratko ime dana („Pet“)
    pub day: String,
    pub code: u32,
    pub min: f64,
    pub max: f64,
    pub description: String,
    pub icon: String,
    pub symbol: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Weather {
    pub city: String,
    pub lat: f64,
    pub lon: f64,
    /// "C" ili "F"
    pub units: String,
    pub fetched: u64,
    pub temp: f64,
    pub feels: f64,
    pub humidity: f64,
    pub wind: f64,
    pub code: u32,
    pub is_day: bool,
    pub description: String,
    pub icon: String,
    pub symbol: String,
    pub daily: Vec<Day>,
}

impl Weather {
    pub fn deg(&self, v: f64) -> String {
        format!("{}°{}", v.round() as i64, self.units)
    }

    /// „Novi Sad: 7°C, oblačno“
    pub fn headline(&self) -> String {
        format!("{}: {}, {}", self.city, self.deg(self.temp), wm_i18n::tr(&self.description).to_lowercase())
    }

    /// „Osjeća se 4°C · vlažnost 80% · vjetar 12 km/h · Sub 3°/9°“
    pub fn details(&self) -> String {
        let wind = if self.units == "F" { format!("{} mph", self.wind.round()) } else { format!("{} km/h", self.wind.round()) };
        let mut s = tr!("Feels like %1 · humidity %2% · wind %3", self.deg(self.feels), self.humidity.round(), wind);
        for d in self.daily.iter().skip(1).take(2) {
            s.push_str(&format!(" · {} {}°/{}° {}", wm_i18n::tr(&d.day), d.min.round() as i64, d.max.round() as i64, d.symbol));
        }
        s
    }
}

/// WMO kod → (opis, ikona dan, ikona noć, simbol)
pub fn describe(code: u32) -> (&'static str, &'static str, &'static str, &'static str) {
    match code {
        0 => (n_!("Clear"), "weather-clear", "weather-clear-night", "☀"),
        1 => (n_!("Mostly clear"), "weather-few-clouds", "weather-few-clouds-night", "🌤"),
        2 => (n_!("Partly cloudy"), "weather-few-clouds", "weather-few-clouds-night", "⛅"),
        3 => (n_!("Overcast"), "weather-overcast", "weather-overcast", "☁"),
        45 | 48 => (n_!("Fog"), "weather-fog", "weather-fog", "🌫"),
        51 | 53 | 55 | 56 | 57 => (n_!("Drizzle"), "weather-showers-scattered", "weather-showers-scattered", "🌦"),
        61 | 63 | 66 => (n_!("Rain"), "weather-showers", "weather-showers", "🌧"),
        65 | 67 => (n_!("Heavy rain"), "weather-showers", "weather-showers", "🌧"),
        71 | 73 | 77 => (n_!("Snow"), "weather-snow", "weather-snow", "🌨"),
        75 => (n_!("Heavy snow"), "weather-snow", "weather-snow", "❄"),
        80 | 81 => (n_!("Showers"), "weather-showers", "weather-showers", "🌦"),
        82 => (n_!("Heavy showers"), "weather-showers", "weather-showers", "⛈"),
        85 | 86 => (n_!("Snow showers"), "weather-snow", "weather-snow", "🌨"),
        95 => (n_!("Thunderstorm"), "weather-storm", "weather-storm", "⛈"),
        96 | 99 => (n_!("Thunderstorm with hail"), "weather-storm", "weather-storm", "⛈"),
        _ => (n_!("Unknown"), "weather-severe-alert", "weather-severe-alert", "?"),
    }
}

/// Simbol za ime ikone (kad tema ikona nema vremenske ikone).
pub fn symbol_for_icon(icon: &str) -> &'static str {
    match icon {
        i if i.starts_with("weather-clear-night") => "☾",
        i if i.starts_with("weather-clear") => "☀",
        i if i.starts_with("weather-few-clouds") => "⛅",
        i if i.starts_with("weather-overcast") => "☁",
        i if i.starts_with("weather-fog") => "🌫",
        i if i.starts_with("weather-showers") => "🌧",
        i if i.starts_with("weather-snow") => "❄",
        i if i.starts_with("weather-storm") => "⛈",
        _ => "☁",
    }
}

// engleski (u kešu); prevodi se pri prikazu (runner, widget)
const DAYS: [&str; 7] = [n_!("Sun"), n_!("Mon"), n_!("Tue"), n_!("Wed"), n_!("Thu"), n_!("Fri"), n_!("Sat")];

/// Dan u sedmici za "GGGG-MM-DD" (Sakamoto).
fn weekday(date: &str) -> Option<usize> {
    let mut it = date.split('-').map(|p| p.parse::<i64>().ok());
    let (y, m, d) = (it.next()??, it.next()??, it.next()??);
    if !(1..=12).contains(&m) { return None; }
    const T: [i64; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let y = if m < 3 { y - 1 } else { y };
    Some(((y + y / 4 - y / 100 + y / 400 + T[(m - 1) as usize] + d).rem_euclid(7)) as usize)
}

fn url_encode(s: &str) -> String {
    s.bytes().map(|b| match b {
        b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
        _ => format!("%{b:02X}"),
    }).collect()
}

pub fn geocode_url(name: &str) -> String {
    let n = name.split(',').next().unwrap_or(name).trim();
    format!("https://geocoding-api.open-meteo.com/v1/search?name={}&count=1&language={}&format=json", url_encode(n), if wm_i18n::language().starts_with("sr") { "sr" } else { "en" })
}

pub fn forecast_url(loc: &Location, fahrenheit: bool) -> String {
    let mut u = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={:.4}&longitude={:.4}\
         &current=temperature_2m,apparent_temperature,relative_humidity_2m,weather_code,wind_speed_10m,is_day\
         &daily=weather_code,temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=4",
        loc.lat, loc.lon);
    if fahrenheit {
        u.push_str("&temperature_unit=fahrenheit&wind_speed_unit=mph");
    }
    u
}

pub fn parse_geocode(json: &str, asked: &str) -> Option<Location> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let r = v.get("results")?.as_array()?.first()?;
    let lat = r.get("latitude")?.as_f64()?;
    let lon = r.get("longitude")?.as_f64()?;
    let name = r.get("name").and_then(|n| n.as_str()).unwrap_or(asked).to_string();
    Some(Location { name, lat, lon })
}

pub fn parse_forecast(json: &str, loc: &Location, fahrenheit: bool, now: u64) -> Option<Weather> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let c = v.get("current")?;
    let f = |k: &str| c.get(k).and_then(|x| x.as_f64());
    let code = f("weather_code")? as u32;
    let is_day = f("is_day") != Some(0.0);
    let (desc, icon_d, icon_n, sym) = describe(code);
    let d = v.get("daily");
    let arr = |k: &str| d.and_then(|d| d.get(k)).and_then(|x| x.as_array()).cloned().unwrap_or_default();
    let (dates, codes, maxs, mins) = (arr("time"), arr("weather_code"), arr("temperature_2m_max"), arr("temperature_2m_min"));
    let daily = dates.iter().enumerate().filter_map(|(i, date)| {
        let date = date.as_str()?.to_string();
        let code = codes.get(i)?.as_f64()? as u32;
        let (desc, icon, _, sym) = describe(code);
        Some(Day {
            day: weekday(&date).map(|w| DAYS[w].to_string()).unwrap_or_default(),
            date, code,
            min: mins.get(i)?.as_f64()?, max: maxs.get(i)?.as_f64()?,
            description: desc.into(), icon: icon.into(), symbol: sym.into(),
        })
    }).collect();
    Some(Weather {
        city: loc.name.clone(), lat: loc.lat, lon: loc.lon,
        units: if fahrenheit { "F".into() } else { "C".into() },
        fetched: now,
        temp: f("temperature_2m")?, feels: f("apparent_temperature").unwrap_or(f64::NAN),
        humidity: f("relative_humidity_2m").unwrap_or(0.0), wind: f("wind_speed_10m").unwrap_or(0.0),
        code, is_day, description: desc.into(),
        icon: if is_day { icon_d.into() } else { icon_n.into() }, symbol: sym.into(),
        daily,
    })
}

// ── WavePanel ────────────────────────────────────────────────────────────────

/// Šta je nađeno u podešavanjima WavePanela.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PanelWeather {
    pub city: Option<String>,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    pub fahrenheit: Option<bool>,
    pub file: PathBuf,
}

/// Vrijednost ključa u tekstu bilo kog formata (JSON, TOML, INI, YAML): `key: "x"`, `"key": 1.5`,
/// `key = x`. Ključ se traži kao cijela riječ, bez obzira na velika slova.
pub fn find_value(text: &str, keys: &[&str]) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    for key in keys {
        let mut from = 0;
        while let Some(off) = lower[from..].find(key) {
            let start = from + off;
            let end = start + key.len();
            from = end;
            let before = if start == 0 { b' ' } else { bytes[start - 1] };
            if before.is_ascii_alphanumeric() || before == b'_' || before == b'-' {
                continue;
            }
            let mut i = end;
            if i < bytes.len() && (bytes[i] == b'"' || bytes[i] == b'\'') { i += 1; }
            while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') { i += 1; }
            if i >= bytes.len() || (bytes[i] != b':' && bytes[i] != b'=') {
                continue;
            }
            i += 1;
            while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') { i += 1; }
            let raw = &text[i..];
            let value = match raw.chars().next() {
                Some(q @ ('"' | '\'')) => raw[1..].split(q).next().unwrap_or("").to_string(),
                Some('{') | Some('[') | None => continue,
                Some(_) => raw.split([',', '\n', '\r', '}', ']', '#', ';'])
                    .next().unwrap_or("").trim().to_string(),
            };
            if !value.trim().is_empty() {
                return Some(value.trim().to_string());
            }
        }
    }
    None
}

pub fn scan_panel_text(text: &str) -> PanelWeather {
    let city = find_value(text, &["city", "city_name", "location_name", "location", "town", "place", "grad"])
        .filter(|c| c.len() < 80 && c.parse::<f64>().is_err() && !c.starts_with("http"));
    let num = |keys: &[&str], lim: f64| find_value(text, keys).and_then(|v| v.parse::<f64>().ok()).filter(|x| x.abs() <= lim && *x != 0.0);
    let lat = num(&["latitude", "lat"], 90.0);
    let lon = num(&["longitude", "lon", "lng"], 180.0);
    let fahrenheit = find_value(text, &["temperature_unit", "temp_unit", "units", "unit"]).map(|u| {
        let u = u.to_ascii_lowercase();
        u.starts_with('f') || u.contains("imperial")
    });
    PanelWeather { city, lat, lon, fahrenheit, file: PathBuf::new() }
}

fn panel_dirs(home: &Path) -> Vec<PathBuf> {
    ["wavepanel", "WavePanel"].iter()
        .flat_map(|n| [home.join(".config").join(n), home.join(".local/share").join(n)])
        .collect()
}

/// `XDG_*` folder ako je `home` stvarni HOME (testovi sa privremenim HOME-om ga ne diraju).
fn xdg_dir(home: &Path, var: &str, fallback: &str) -> PathBuf {
    let real_home = std::env::var_os("HOME").map(PathBuf::from);
    match std::env::var_os(var).map(PathBuf::from).filter(|p| p.is_absolute()) {
        Some(p) if real_home.as_deref() == Some(home) => p,
        _ => home.join(fallback),
    }
}

/// WavePanel (wavepanel-qt): `~/.config/wavepanel-qt/config.toml`, `[plugins.weather]`
/// (`city`, `latitude`/`longitude`, `units = "celsius" | "fahrenheit"`; instanca iz `[layout]`,
/// npr. `weather#posao`, nadjačava osnovnu) i mjesto izabrano klikom u prozoru prognoze, koje
/// panel pamti u `~/.local/state/wavepanel-qt/state.json` (`weather:<instanca>`, važi dok je
/// `forCity` isti grad). Isti redoslijed kao `resolvePlace()` u panelovom Weather.qml.
pub fn wavepanel_qt(config_dir: &Path, state_dir: &Path) -> Option<PanelWeather> {
    let file = config_dir.join("wavepanel-qt/config.toml");
    let doc: toml::Table = std::fs::read_to_string(&file).ok()?.parse().ok()?;
    let instance = doc.get("layout").and_then(|l| l.as_table()).and_then(|l| {
        ["start", "center", "end"].iter()
            .filter_map(|k| l.get(*k).and_then(|v| v.as_array()))
            .flatten()
            .filter_map(|v| v.as_str())
            .find(|s| s.split('#').next() == Some("weather"))
            .map(str::to_string)
    }).unwrap_or_else(|| "weather".into());
    let plugins = doc.get("plugins").and_then(|p| p.as_table());
    let mut opts = toml::Table::new();
    for key in ["weather", instance.as_str()] {
        if let Some(t) = plugins.and_then(|p| p.get(key)).and_then(|v| v.as_table()) {
            for (k, v) in t { opts.insert(k.clone(), v.clone()); }
        }
    }
    // panelov podrazumijevani grad je Beograd (kao u njegovom config.toml)
    let city = opts.get("city").and_then(|v| v.as_str()).map(|c| c.trim().to_string())
        .filter(|c| !c.is_empty()).unwrap_or_else(|| "Beograd".into());
    let num = |v: Option<&toml::Value>| v.and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64)));
    let fahrenheit = opts.get("units").and_then(|v| v.as_str()).map(|u| u.trim().eq_ignore_ascii_case("fahrenheit"));
    let mut w = PanelWeather { city: Some(city.clone()), lat: None, lon: None, fahrenheit, file };

    let state: serde_json::Value = std::fs::read_to_string(state_dir.join("wavepanel-qt/state.json")).ok()
        .and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let jnum = |v: &serde_json::Value, k: &str| v.get(k).and_then(|x| x.as_f64());
    // 1) mjesto izabrano u prozoru prognoze
    if let Some(ch) = state.get(format!("weather:{instance}")) {
        if ch.get("forCity").and_then(|x| x.as_str()) == Some(city.as_str()) {
            if let (Some(lat), Some(lon)) = (jnum(ch, "lat"), jnum(ch, "lon")) {
                w.city = ch.get("name").and_then(|x| x.as_str()).map(str::to_string).or(w.city);
                w.lat = Some(lat);
                w.lon = Some(lon);
                return Some(w);
            }
        }
    }
    // 2) koordinate iz configa
    if let (Some(lat), Some(lon)) = (num(opts.get("latitude")), num(opts.get("longitude"))) {
        w.lat = Some(lat);
        w.lon = Some(lon);
        return Some(w);
    }
    // 3) panel je već našao grad (njegov keš pretrage)
    if let Some(g) = state.get("geocode").and_then(|g| g.get(&city)) {
        if let (Some(lat), Some(lon)) = (jnum(g, "lat"), jnum(g, "lon")) {
            w.city = g.get("name").and_then(|x| x.as_str()).map(str::to_string).or(w.city);
            w.lat = Some(lat);
            w.lon = Some(lon);
        }
    }
    Some(w)
}

/// Lokacija iz WavePanela: tačno iz wavepanel-qt podešavanja, inače (starije verzije, drugi
/// format) pretraga ključeva u `~/.config/wavepanel*` (prvo fajlovi sa „weather“ u imenu).
pub fn panel_weather(home: &Path) -> Option<PanelWeather> {
    if let Some(w) = wavepanel_qt(&xdg_dir(home, "XDG_CONFIG_HOME", ".config"), &xdg_dir(home, "XDG_STATE_HOME", ".local/state")) {
        return Some(w);
    }
    let mut files: Vec<PathBuf> = Vec::new();
    fn walk(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                if depth < 3 { walk(&p, depth + 1, out); }
            } else if matches!(p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref(),
                               Some("json" | "toml" | "conf" | "ini" | "cfg" | "yaml" | "yml")) {
                out.push(p);
            }
        }
    }
    for d in panel_dirs(home) {
        walk(&d, 0, &mut files);
    }
    files.sort_by_key(|p| !p.to_string_lossy().to_ascii_lowercase().contains("weather"));
    for f in files {
        if std::fs::metadata(&f).map_or(true, |m| m.len() > 512 * 1024) { continue; }
        let Ok(text) = std::fs::read_to_string(&f) else { continue };
        let mut w = scan_panel_text(&text);
        if w.city.is_some() || (w.lat.is_some() && w.lon.is_some()) {
            w.file = f;
            return Some(w);
        }
    }
    None
}

// ── lokacija i preuzimanje ───────────────────────────────────────────────────

/// Gdje i u kojim jedinicama; `None` ako nije ništa podešeno. `geocode` se zove samo kad treba
/// koordinate za ime grada.
#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    pub city: Option<String>,
    pub coords: Option<(f64, f64)>,
    pub fahrenheit: bool,
    /// "wavepanel" ili "postavke"
    pub from: &'static str,
}

pub fn target(cfg: &WeatherConfig, home: &Path) -> Option<Target> {
    let own_f = cfg.units.trim().eq_ignore_ascii_case("f");
    if cfg.source.trim() != "own" {
        if let Some(p) = panel_weather(home) {
            let coords = p.lat.zip(p.lon);
            return Some(Target { city: p.city, coords, fahrenheit: p.fahrenheit.unwrap_or(own_f), from: "wavepanel" });
        }
    }
    let city = Some(cfg.city.trim().to_string()).filter(|c| !c.is_empty());
    let coords = cfg.latitude.zip(cfg.longitude);
    (city.is_some() || coords.is_some()).then_some(Target { city, coords, fahrenheit: own_f, from: "postavke" })
}

fn curl(url: &str) -> Option<String> {
    let out = std::process::Command::new("curl")
        .args(["-fsSL", "--max-time", "10", "-A", "wavewm", url])
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

pub fn cache_dir() -> PathBuf {
    std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .unwrap_or_else(std::env::temp_dir)
        .join("wavewm")
}

pub fn cache_path() -> PathBuf {
    cache_dir().join("weather.json")
}

pub fn read_cache() -> Option<Weather> {
    serde_json::from_str(&std::fs::read_to_string(cache_path()).ok()?).ok()
}

fn write_cache(w: &Weather) {
    let _ = std::fs::create_dir_all(cache_dir());
    if let Ok(s) = serde_json::to_string_pretty(w) {
        let _ = crate::appearance::write_atomic(&cache_path(), &s);
    }
}

/// Koordinate za ime grada (pamte se u `geocode.json`, pa se mreža pita samo prvi put).
pub fn geocode(name: &str) -> Option<Location> {
    let path = cache_dir().join("geocode.json");
    let key = crate::runner::model::fold(name);
    let mut map: HashMap<String, (String, f64, f64)> =
        std::fs::read_to_string(&path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    if let Some((n, lat, lon)) = map.get(&key) {
        return Some(Location { name: n.clone(), lat: *lat, lon: *lon });
    }
    let loc = parse_geocode(&curl(&geocode_url(name))?, name)?;
    map.insert(key, (loc.name.clone(), loc.lat, loc.lon));
    let _ = std::fs::create_dir_all(cache_dir());
    if let Ok(s) = serde_json::to_string(&map) { let _ = crate::appearance::write_atomic(&path, &s); }
    Some(loc)
}

pub fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Lokacija za cilj (ime grada iz WavePanela ima prednost nad koordinatama samo za prikaz).
pub fn locate(t: &Target) -> Option<Location> {
    match (&t.city, t.coords) {
        (city, Some((lat, lon))) => Some(Location { name: city.clone().unwrap_or_else(|| format!("{lat:.2}, {lon:.2}")), lat, lon }),
        (Some(c), None) => geocode(c).map(|mut l| { l.name = c.split(',').next().unwrap_or(c).trim().to_string(); l }),
        (None, None) => None,
    }
}

pub fn fetch(loc: &Location, fahrenheit: bool) -> Option<Weather> {
    parse_forecast(&curl(&forecast_url(loc, fahrenheit))?, loc, fahrenheit, now_secs())
}

/// Je li keš za ovu lokaciju i jedinice još dobar.
pub fn cache_fresh(w: &Weather, loc: &Location, fahrenheit: bool, now: u64) -> bool {
    (w.lat - loc.lat).abs() < 0.01 && (w.lon - loc.lon).abs() < 0.01
        && (w.units == "F") == fahrenheit && now.saturating_sub(w.fetched) < FRESH_SECS
}

// ── pozadinska nit ───────────────────────────────────────────────────────────

/// Stanje traženja vremena za neki drugi grad iz runnera („vrijeme Kragujevac“).
#[derive(Debug, Clone, PartialEq)]
pub enum Lookup {
    Pending,
    Found(Box<Weather>),
    NotFound,
}

pub enum Request {
    /// nova podešavanja (reload) ili „osvježi sada“
    Config(WeatherConfig, bool),
    Lookup(String),
}

/// Pozadinska nit: osvježava keš svakih 15 min dok je vrijeme uključeno (runner ili widget),
/// i odgovara na traženja iz runnera. Kad stigne nešto novo, javi WM-u (`_WAVEWM_WEATHER` na root).
pub struct Updater {
    tx: mpsc::Sender<Request>,
    pub lookups: Arc<Mutex<HashMap<String, Lookup>>>,
}

fn poke_wm() {
    use x11rb::connection::Connection as _;
    use x11rb::protocol::xproto::{ClientMessageEvent, ConnectionExt as _, EventMask};
    let Ok((conn, n)) = x11rb::connect(None) else { return };
    let root = conn.setup().roots[n].root;
    let Ok(atom) = conn.intern_atom(false, b"_WAVEWM_WEATHER").map(|c| c.reply()) else { return };
    let Ok(atom) = atom else { return };
    let ev = ClientMessageEvent::new(32, root, atom.atom, [0u32; 5]);
    let _ = conn.send_event(false, root, EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY, ev);
    // povratni upit: poruka je obrađena na serveru prije nego što se veza zatvori
    let _ = conn.get_input_focus().map(|c| c.reply());
}

impl Updater {
    pub fn start(cfg: WeatherConfig, active: bool) -> Updater {
        let (tx, rx) = mpsc::channel::<Request>();
        let lookups: Arc<Mutex<HashMap<String, Lookup>>> = Arc::default();
        let lk = lookups.clone();
        let _ = tx.send(Request::Config(cfg, active));
        std::thread::Builder::new().name("vrijeme".into()).spawn(move || {
            let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
            let mut cfg = WeatherConfig::default();
            let mut active = false;
            let mut wait = Duration::from_secs(0);
            loop {
                let mut force = false;
                match rx.recv_timeout(wait) {
                    Ok(Request::Config(c, a)) => { force = c != cfg; cfg = c; active = a; }
                    Ok(Request::Lookup(name)) => {
                        let key = crate::runner::model::fold(&name);
                        let res = geocode(&name)
                            .and_then(|loc| fetch(&loc, cfg.units.eq_ignore_ascii_case("f")))
                            .map(|w| Lookup::Found(Box::new(w))).unwrap_or(Lookup::NotFound);
                        if let Ok(mut m) = lk.lock() { m.insert(key, res); }
                        poke_wm();
                        continue;
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Err(mpsc::RecvTimeoutError::Disconnected) => return,
                }
                if !active {
                    wait = Duration::from_secs(3600);
                    continue;
                }
                let loc = target(&cfg, &home).and_then(|t| locate(&t).map(|l| (l, t.fahrenheit)));
                match loc {
                    Some((loc, f)) => {
                        let fresh = read_cache().is_some_and(|w| cache_fresh(&w, &loc, f, now_secs()));
                        if force || !fresh {
                            match fetch(&loc, f) {
                                Some(w) => {
                                    log::info!("Weather: {}", w.headline());
                                    write_cache(&w);
                                    poke_wm();
                                    wait = Duration::from_secs(FRESH_SECS);
                                }
                                None => {
                                    log::warn!("Weather: download failed (curl, network?) — retrying in 2 min");
                                    wait = Duration::from_secs(120);
                                }
                            }
                        } else {
                            wait = Duration::from_secs(FRESH_SECS / 3);
                        }
                    }
                    None if target(&cfg, &home).is_some() => {
                        log::warn!("Weather: cannot find the city coordinates (network?) — retrying in 2 min");
                        wait = Duration::from_secs(120);
                    }
                    None => {
                        log::info!("Weather: no location (neither WavePanel nor [weather] city)");
                        wait = Duration::from_secs(600);
                    }
                }
            }
        }).ok();
        Updater { tx, lookups }
    }

    pub fn configure(&self, cfg: WeatherConfig, active: bool) {
        let _ = self.tx.send(Request::Config(cfg, active));
    }

    pub fn lookup(&self, name: &str) {
        let key = crate::runner::model::fold(name);
        if let Ok(mut m) = self.lookups.lock() {
            if matches!(m.get(&key), Some(Lookup::Pending)) { return; }
            m.insert(key, Lookup::Pending);
        }
        let _ = self.tx.send(Request::Lookup(name.to_string()));
    }
}

// ── komandna linija ──────────────────────────────────────────────────────────

fn appearance() -> wm_config::Appearance {
    wm_config::ConfigLoader::load().map(|l| l.config.appearance).unwrap_or_default()
}

/// `wavewm --weather [GRAD]`: ispiše vrijeme (i osvježi keš za grad iz postavki).
pub fn cli(args: &[String]) -> i32 {
    let a = appearance();
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let asked = args.join(" ");
    let (loc, f, own) = if asked.trim().is_empty() {
        let Some(t) = target(&a.weather, &home) else {
            eprintln!("{}", tr!("No location: enter a city in Settings → Weather (or in the WavePanel weather applet)."));
            return 1;
        };
        (locate(&t), t.fahrenheit, true)
    } else {
        (geocode(&asked), a.weather.units.eq_ignore_ascii_case("f"), false)
    };
    let Some(loc) = loc else { eprintln!("{}", tr!("City not found (or no internet).")); return 1 };
    let w = match read_cache().filter(|w| own && cache_fresh(w, &loc, f, now_secs())) {
        Some(w) => w,
        None => match fetch(&loc, f) {
            Some(w) => { if own { write_cache(&w); } w }
            None => { eprintln!("{}", tr!("Download failed (needs curl and internet).")); return 1; }
        },
    };
    println!("{} {}", w.symbol, w.headline());
    println!("{}", w.details());
    for d in &w.daily {
        println!("  {} {}  {}°/{}°  {}", wm_i18n::tr(&d.day), d.symbol, d.min.round() as i64, d.max.round() as i64, wm_i18n::tr(&d.description));
    }
    0
}

/// `wavewm --weather-info`: „izvor|grad|šir|duž|jedinice|fajl“ za postavke (bez mreže).
pub fn cli_info() -> i32 {
    let a = appearance();
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let panel = panel_weather(&home);
    match target(&a.weather, &home) {
        Some(t) => {
            let (lat, lon) = t.coords.map(|(a, b)| (format!("{a}"), format!("{b}"))).unwrap_or_default();
            let file = if t.from == "wavepanel" { panel.map(|p| p.file.display().to_string()).unwrap_or_default() } else { String::new() };
            println!("{}|{}|{}|{}|{}|{}", t.from, t.city.unwrap_or_default(), lat, lon, if t.fahrenheit { "F" } else { "C" }, file);
            0
        }
        None => { println!("none|||||"); 1 }
    }
}

// ── runner ───────────────────────────────────────────────────────────────────

// posle `fold` (mala slova, bez kvačica, ćirilica → latinica): srpski, engleski, nemački, španski, francuski,
// poljski, portugalski, ruski i ukrajinski („погода“ → "pogoda") — radi bez obzira na izabrani jezik
const WORDS: &[&str] = &["vrijeme", "vreme", "weather", "prognoza", "temperatura", "wetter", "tiempo", "clima",
                         "meteo", "pogoda", "tempo", "previsao", "prevision"];

/// Šta korisnik traži: `None` = nije vrijeme; `Some(None)` = trenutni grad; `Some(Some(x))` = grad x.
pub fn query_city(query: &str, home_city: Option<&str>) -> Option<Option<String>> {
    let q = crate::runner::model::fold(query.trim());
    if q.len() < 3 {
        return None;
    }
    for w in WORDS {
        if let Some(rest) = q.strip_prefix(w) {
            if rest.is_empty() || rest.starts_with(' ') {
                let original = query.trim().split_once(char::is_whitespace).map(|x| x.1.trim().to_string()).unwrap_or_default();
                let same = home_city.is_some_and(|c| crate::runner::model::fold(c) == crate::runner::model::fold(&original));
                return Some(if original.is_empty() || same { None } else { Some(original) });
            }
        }
        // „vrij“, „vre“… dok se kuca
        if w.starts_with(&q) && q.len() >= 3 {
            return Some(None);
        }
    }
    if let Some(c) = home_city {
        let c = crate::runner::model::fold(c);
        if c.starts_with(&q) || (q.starts_with(&c) && q.len() == c.len()) {
            return Some(None);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const FORECAST: &str = r#"{"latitude":45.25,"longitude":19.84,
      "current":{"time":"2026-11-19T08:00","temperature_2m":7.4,"apparent_temperature":4.2,"relative_humidity_2m":81,
                 "weather_code":3,"wind_speed_10m":12.3,"is_day":1},
      "daily":{"time":["2026-11-19","2026-11-20","2026-11-21","2026-11-22"],
               "weather_code":[3,61,0,71],"temperature_2m_max":[9.1,8.0,11.6,2.0],"temperature_2m_min":[2.2,4.9,1.0,-3.4]}}"#;

    fn ns() -> Location { Location { name: "Novi Sad".into(), lat: 45.25, lon: 19.84 } }

    #[test]
    fn parses_open_meteo() {
        let w = parse_forecast(FORECAST, &ns(), false, 1000).unwrap();
        assert_eq!(w.headline(), "Novi Sad: 7°C, overcast");                 // testovi rade na engleskom
        assert_eq!(w.icon, "weather-overcast");
        assert_eq!(w.daily.len(), 4);
        assert_eq!((w.daily[0].day.as_str(), w.daily[1].day.as_str()), ("Thu", "Fri"));   // 19. 11. 2026 je četvrtak
        assert_eq!(w.daily[3].min, -3.4);
        let d = w.details();
        assert!(d.contains("Feels like 4°C") && d.contains("humidity 81%") && d.contains("12 km/h") && d.contains("Fri 5°/8°"), "{d}");
        let wf = parse_forecast(FORECAST, &ns(), true, 1000).unwrap();
        assert_eq!(wf.units, "F");
        assert!(parse_forecast("{}", &ns(), false, 0).is_none());
        assert!(parse_forecast("nije json", &ns(), false, 0).is_none());
        // keš: ista lokacija i jedinice, mlađi od 15 min
        assert!(cache_fresh(&w, &ns(), false, 1000 + 60));
        assert!(!cache_fresh(&w, &ns(), true, 1000 + 60));
        assert!(!cache_fresh(&w, &ns(), false, 1000 + FRESH_SECS + 1));
        assert!(!cache_fresh(&w, &Location { lat: 44.8, ..ns() }, false, 1000));
        // keš se čita nazad isto
        let back: Weather = serde_json::from_str(&serde_json::to_string(&w).unwrap()).unwrap();
        assert_eq!(back, w);
    }

    #[test]
    fn geocode_and_urls() {
        let j = r#"{"results":[{"name":"Kragujevac","latitude":44.01667,"longitude":20.91667,"country":"Srbija"}]}"#;
        assert_eq!(parse_geocode(j, "kragujevac"), Some(Location { name: "Kragujevac".into(), lat: 44.01667, lon: 20.91667 }));
        assert_eq!(parse_geocode(r#"{"generationtime_ms":0.3}"#, "x"), None);
        assert!(geocode_url("Novi Sad, RS").ends_with("name=Novi%20Sad&count=1&language=en&format=json"));
        assert!(geocode_url("Čačak").contains("name=%C4%8Ca%C4%8Dak"));
        let u = forecast_url(&ns(), true);
        assert!(u.contains("latitude=45.2500") && u.contains("temperature_unit=fahrenheit"));
        assert!(!forecast_url(&ns(), false).contains("fahrenheit"));
        assert_eq!(describe(95).0, "Thunderstorm");
        assert_eq!(symbol_for_icon("weather-clear-night"), "☾");
        assert_eq!(symbol_for_icon("weather-showers-scattered"), "🌧");
        assert_eq!(describe(1234).0, "Unknown");
        assert_eq!(weekday("2026-11-19"), Some(4));
        assert_eq!(weekday("2024-02-29"), Some(4));
        assert_eq!(weekday("x"), None);
    }

    #[test]
    fn finds_panel_settings_in_any_format() {
        let json = r#"{"plugins":[{"type":"clock"},{"type":"weather","config":{"city":"Novi Sad","units":"metric","lat":45.2671,"lon":19.8335}}]}"#;
        let p = scan_panel_text(json);
        assert_eq!((p.city.as_deref(), p.lat, p.lon, p.fahrenheit), (Some("Novi Sad"), Some(45.2671), Some(19.8335), Some(false)));
        let toml = "[weather]\nlocation = \"Beograd\"\ntemperature_unit = \"fahrenheit\"\n";
        let p = scan_panel_text(toml);
        assert_eq!((p.city.as_deref(), p.fahrenheit), (Some("Beograd"), Some(true)));
        let ini = "[Weather]\nCity=Niš\nLatitude=43.32\nLongitude=21.9\n";
        let p = scan_panel_text(ini);
        assert_eq!((p.city.as_deref(), p.lat), (Some("Niš"), Some(43.32)));
        // "location" kao objekat ili ključ unutar druge riječi se ne uzima
        let p = scan_panel_text(r#"{"location":{"name":"x"},"relocation":"ne","platform":"x11"}"#);
        assert_eq!(p.city, None);
        assert_eq!(p.lat, None);
        assert_eq!(find_value("a: 'jednostruki'", &["a"]).as_deref(), Some("jednostruki"));

        let home = std::env::temp_dir().join(format!("wavewm-wp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join(".config/wavepanel/plugins")).unwrap();
        std::fs::write(home.join(".config/wavepanel/panel.json"), r#"{"height":36,"position":"bottom"}"#).unwrap();
        std::fs::write(home.join(".config/wavepanel/plugins/weather.json"), r#"{"city":"Subotica"}"#).unwrap();
        let p = panel_weather(&home).unwrap();
        assert_eq!(p.city.as_deref(), Some("Subotica"));
        // izvor: WavePanel; "own" ga preskače
        let mut cfg = WeatherConfig { city: "Sombor".into(), ..Default::default() };
        let t = target(&cfg, &home).unwrap();
        assert_eq!((t.city.as_deref(), t.from), (Some("Subotica"), "wavepanel"));
        cfg.source = "own".into();
        assert_eq!(target(&cfg, &home).unwrap().city.as_deref(), Some("Sombor"));
        std::fs::remove_dir_all(&home).unwrap();
        // ništa podešeno
        assert_eq!(target(&WeatherConfig::default(), Path::new("/nema")), None);
        let t = target(&WeatherConfig { latitude: Some(1.0), longitude: Some(2.0), ..Default::default() }, Path::new("/nema")).unwrap();
        assert_eq!(locate(&t).unwrap().lat, 1.0);
    }

    #[test]
    fn reads_wavepanel_qt_exactly() {
        let root = std::env::temp_dir().join(format!("wavewm-wpqt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (cfg, st) = (root.join("config"), root.join("state"));
        std::fs::create_dir_all(cfg.join("wavepanel-qt")).unwrap();
        std::fs::create_dir_all(st.join("wavepanel-qt")).unwrap();
        // isto kao panelov podrazumijevani config.toml, sa drugim gradom
        let conf = "theme = \"x\"\n[layout]\nstart = [\"menu\"]\nend = [\"tray\", \"weather\", \"clock\"]\n\
                    [plugins.menu]\nicon = \"auto\"\n[plugins.weather]\ncity = \"Novi Sad\"\n# latitude = 44.82\nunits = \"celsius\"\ninterval = 15\n";
        std::fs::write(cfg.join("wavepanel-qt/config.toml"), conf).unwrap();
        let w = wavepanel_qt(&cfg, &st).unwrap();
        assert_eq!((w.city.as_deref(), w.lat, w.fahrenheit), (Some("Novi Sad"), None, Some(false)));
        // panelov keš pretrage daje koordinate
        std::fs::write(st.join("wavepanel-qt/state.json"),
            r#"{"geocode":{"Novi Sad":{"name":"Novi Sad","lat":45.2517,"lon":19.8369}},"weather:weather":{"name":"Petrovaradin","lat":45.24,"lon":19.88,"forCity":"Beograd"}}"#).unwrap();
        let w = wavepanel_qt(&cfg, &st).unwrap();
        assert_eq!((w.lat, w.lon), (Some(45.2517), Some(19.8369)));
        // izbor iz prozora prognoze važi samo za isti grad iz configa
        std::fs::write(st.join("wavepanel-qt/state.json"),
            r#"{"weather:weather":{"name":"Petrovaradin","lat":45.24,"lon":19.88,"forCity":"Novi Sad"}}"#).unwrap();
        let w = wavepanel_qt(&cfg, &st).unwrap();
        assert_eq!((w.city.as_deref(), w.lat), (Some("Petrovaradin"), Some(45.24)));
        // instanca iz rasporeda nadjačava osnovu; koordinate iz configa i °F
        let conf2 = "[layout]\nend = [\"weather#kuca\"]\n[plugins.weather]\ncity = \"Novi Sad\"\n\
                     [plugins.\"weather#kuca\"]\ncity = \"Sombor\"\nlatitude = 45.77\nlongitude = 19\nunits = \"fahrenheit\"\n";
        std::fs::write(cfg.join("wavepanel-qt/config.toml"), conf2).unwrap();
        let w = wavepanel_qt(&cfg, &st).unwrap();
        assert_eq!((w.city.as_deref(), w.lat, w.lon, w.fahrenheit), (Some("Sombor"), Some(45.77), Some(19.0), Some(true)));
        // bez grada: panelov podrazumijevani Beograd
        std::fs::write(cfg.join("wavepanel-qt/config.toml"), "[plugins.weather]\ninterval = 15\n").unwrap();
        assert_eq!(wavepanel_qt(&cfg, &st).unwrap().city.as_deref(), Some("Beograd"));
        // neispravan TOML ili nema fajla: ništa
        std::fs::write(cfg.join("wavepanel-qt/config.toml"), "[[[").unwrap();
        assert!(wavepanel_qt(&cfg, &st).is_none());
        assert!(wavepanel_qt(&root.join("nema"), &st).is_none());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn runner_queries() {
        let home = Some("Novi Sad");
        assert_eq!(query_city("vrijeme", home), Some(None));
        assert_eq!(query_city("vre", home), Some(None));
        assert_eq!(query_city("Vreme Kragujevac", home), Some(Some("Kragujevac".into())));
        assert_eq!(query_city("Wetter München", home), Some(Some("München".into())));
        assert_eq!(query_city("погода Київ", home), Some(Some("Київ".into())));
        assert_eq!(query_city("météo Lyon", home), Some(Some("Lyon".into())));
        assert_eq!(query_city("vrijeme novi sad", home), Some(None));
        assert_eq!(query_city("novi s", home), Some(None));
        assert_eq!(query_city("novi sad", home), Some(None));
        assert_eq!(query_city("weather Paris", home), Some(Some("Paris".into())));
        assert_eq!(query_city("firefox", home), None);
        assert_eq!(query_city("no", home), None);                 // prekratko
        assert_eq!(query_city("vremenski", home), None);
        assert_eq!(query_city("novi sad centar", home), None);
    }
}
