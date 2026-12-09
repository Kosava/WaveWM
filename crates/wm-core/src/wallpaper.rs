//! wallpaper.rs — pozadina radne površine, bez feh-a.
//!
//! WM sam učita sliku (JPEG, PNG, WebP, BMP; EXIF rotacija), skalira je za svaki monitor po načinu
//! (`fill`, `scale`, `max`, `center`, `tile`) i postavi je kao pozadinu root prozora — isto kao feh/hsetroot:
//! pixmap na posebnoj X vezi koja ostaje posle zatvaranja (`RetainPermanent`), uz `_XROOTPMAP_ID` i
//! `ESETROOT_PMAP_ID`, pa je vide picom, prozirni terminali, panel i `wavewm-desktop`.
//!
//! Izvor je jedna slika ili folderi sa slikama: svaki folder i podfolder je kategorija, slike se biraju
//! nasumično ili redom, mogu se menjati na svakih N minuta, i može biti različita slika na svakom monitoru.
//! Sve se radi u posebnoj niti (velika fotografija se dekodira i skalira par stotina ms), pa WM ne staje.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use image::{ImageDecoder, RgbImage};
use wm_config::{expand_home, WallpaperConfig};
use x11rb::connection::Connection;
use x11rb::protocol::randr::ConnectionExt as _;
use x11rb::protocol::xproto::*;
use x11rb::wrapper::ConnectionExt as _;

/// Ekstenzije slika koje se čitaju iz foldera (isto i u postavkama).
pub const EXTENSIONS: &[&str] = &["jpg", "jpeg", "png", "webp", "bmp"];
/// Koliko duboko se ulazi u podfoldere.
const MAX_DEPTH: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mode { Fill, Scale, Max, Center, Tile }

impl Mode {
    pub fn parse(s: &str) -> Self {
        match s {
            "scale" => Self::Scale,
            "max" => Self::Max,
            "center" => Self::Center,
            "tile" => Self::Tile,
            _ => Self::Fill,
        }
    }
}

/// Monitor: x, y, širina, visina.
pub type Rect = (i32, i32, u32, u32);

/// Gde ide slika `iw`×`ih` na monitoru `mw`×`mh`: (širina, visina posle skaliranja, pomak x, pomak y).
/// Pomak je negativan kad se slika seče (fill, center veće slike).
pub fn placement(mode: Mode, iw: u32, ih: u32, mw: u32, mh: u32) -> (u32, u32, i32, i32) {
    let (iw, ih) = (iw.max(1), ih.max(1));
    let center = |w: u32, h: u32| (w, h, (mw as i32 - w as i32) / 2, (mh as i32 - h as i32) / 2);
    match mode {
        Mode::Scale => (mw, mh, 0, 0),
        Mode::Tile => (iw, ih, 0, 0),
        Mode::Center => center(iw, ih),
        Mode::Fill | Mode::Max => {
            let (sx, sy) = (mw as f64 / iw as f64, mh as f64 / ih as f64);
            let s = if mode == Mode::Fill { sx.max(sy) } else { sx.min(sy) };
            // zaokruživanje: fill mora pokriti ceo monitor, max mora stati
            let (w, h) = if mode == Mode::Fill {
                ((iw as f64 * s).ceil().max(mw as f64) as u32, (ih as f64 * s).ceil().max(mh as f64) as u32)
            } else {
                (((iw as f64 * s).round() as u32).clamp(1, mw.max(1)), ((ih as f64 * s).round() as u32).clamp(1, mh.max(1)))
            };
            center(w, h)
        }
    }
}

/// `#rrggbb` → RGB (crna ako ne valja).
pub fn parse_color(s: &str) -> [u8; 3] {
    let h = s.trim().trim_start_matches('#');
    if h.len() != 6 { return [0, 0, 0]; }
    let c = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).unwrap_or(0);
    [c(0), c(2), c(4)]
}

// ── Slike u folderima ──────────────────────────────────────────────────────────

pub fn is_image(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str())
        .is_some_and(|e| EXTENSIONS.iter().any(|x| x.eq_ignore_ascii_case(e)))
}

fn hidden(p: &Path) -> bool {
    p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with('.'))
}

/// Sve slike u folderu i podfolderima (do `MAX_DEPTH`), bez skrivenih, sortirano po putanji.
pub fn images_in(dir: &Path) -> Vec<PathBuf> {
    fn walk(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if hidden(&p) { continue; }
            let Ok(ft) = e.file_type() else { continue };
            // simbolički link na folder se prati samo do dubine (nema petlji preko MAX_DEPTH)
            let is_dir = ft.is_dir() || (ft.is_symlink() && p.is_dir());
            if is_dir {
                if depth < MAX_DEPTH { walk(&p, depth + 1, out); }
            } else if is_image(&p) {
                out.push(p);
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, 0, &mut out);
    out.sort_by_key(|p| p.to_string_lossy().to_lowercase());
    out
}

/// Kategorija: folder (ili podfolder) koji ima slike, sa brojem slika (računaju se i podfolderi).
#[derive(Debug, Clone, PartialEq)]
pub struct Category { pub label: String, pub path: PathBuf, pub count: usize }

/// Kategorije za izabrane foldere: svaki folder, pa njegovi podfolderi („Priroda / Planine“).
pub fn categories(folders: &[String]) -> Vec<Category> {
    fn walk(dir: &Path, label: String, depth: usize, out: &mut Vec<Category>) {
        let count = images_in(dir).len();
        if count == 0 { return; }
        out.push(Category { label: label.clone(), path: dir.to_path_buf(), count });
        if depth >= MAX_DEPTH { return; }
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        let mut subs: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.is_dir() && !hidden(p)).collect();
        subs.sort_by_key(|p| p.to_string_lossy().to_lowercase());
        for s in subs {
            let name = s.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            walk(&s, format!("{label} / {name}"), depth + 1, out);
        }
    }
    let mut out = Vec::new();
    for f in folders.iter().map(|f| f.trim()).filter(|f| !f.is_empty()) {
        let dir = PathBuf::from(expand_home(f));
        let name = dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| f.to_string());
        walk(&dir, name, 0, &mut out);
    }
    out
}

/// Slike iz kojih se bira: izabrana kategorija (folder sa podfolderima) ili svi folderi.
pub fn candidates(cfg: &WallpaperConfig) -> Vec<PathBuf> {
    let cat = cfg.category.trim();
    let active = cfg.active_folders();
    // kategorija važi samo ako je u nekom uključenom folderu (isključen folder = ni njegove kategorije)
    let in_active = |dir: &Path| active.iter().any(|f| dir.starts_with(expand_home(f)));
    if !cat.is_empty() {
        let dir = PathBuf::from(expand_home(cat));
        if dir.is_dir() && in_active(&dir) { return images_in(&dir); }
        log::warn!("Wallpaper: category '{}' does not exist — using all folders", cat);
    }
    let mut all: Vec<PathBuf> = active.iter()
        .flat_map(|f| images_in(Path::new(&expand_home(f)))).collect();
    all.sort_by_key(|p| p.to_string_lossy().to_lowercase());
    all.dedup();
    all
}

/// Jednostavan generator slučajnih brojeva (xorshift); seme iz vremena.
pub struct Rng(u64);
impl Rng {
    pub fn new(seed: u64) -> Self { Self(seed | 1) }
    pub fn from_time() -> Self {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
        Self::new(t.as_nanos() as u64 ^ (std::process::id() as u64).rotate_left(32))
    }
    pub fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17;
        (self.0 % n.max(1) as u64) as usize
    }
}

/// Izbor `n` slika (jedna po monitoru, ili jedna za sve).
/// - bez `advance`: trenutne slike ostaju ako i dalje važe (reload postavki ne menja pozadinu); kad se
///   broj monitora promeni, monitori zadržavaju svoje slike, a novi dobija sledeću;
/// - `sequential`: sledeće posle poslednje trenutne, redom (ukrug);
/// - `random`: nasumično, različite međusobno i od trenutnih kad ima dovoljno slika.
pub fn choose(cands: &[PathBuf], current: &[PathBuf], n: usize, sequential: bool, advance: bool, rng: &mut Rng)
    -> Vec<PathBuf>
{
    if cands.is_empty() || n == 0 { return Vec::new(); }
    let valid = !current.is_empty() && current.iter().all(|c| cands.contains(c));
    if !advance && valid {
        let mut out: Vec<PathBuf> = current.iter().take(n).cloned().collect();
        let more = pick(cands, &out, &out, n - out.len(), sequential, rng);
        out.extend(more);
        return out;
    }
    pick(cands, current, current, n, sequential, rng)
}

/// `n` slika posle `after` (redom) ili nasumično, izbegavajući `avoid` i međusobno ponavljanje.
fn pick(cands: &[PathBuf], after: &[PathBuf], avoid: &[PathBuf], n: usize, sequential: bool, rng: &mut Rng)
    -> Vec<PathBuf>
{
    if n == 0 { return Vec::new(); }
    if sequential {
        let start = after.last().and_then(|c| cands.iter().position(|x| x == c)).map_or(0, |i| i + 1);
        return (0..n).map(|k| cands[(start + k) % cands.len()].clone()).collect();
    }
    let mut out: Vec<PathBuf> = Vec::with_capacity(n);
    for _ in 0..n {
        // prednost: nije trenutna i nije već izabrana; ako nema takvih, bar nije već izabrana
        let fresh: Vec<&PathBuf> = cands.iter().filter(|c| !out.contains(c) && !avoid.contains(c)).collect();
        let pool: Vec<&PathBuf> = if !fresh.is_empty() { fresh } else {
            let unused: Vec<&PathBuf> = cands.iter().filter(|c| !out.contains(c)).collect();
            if unused.is_empty() { cands.iter().collect() } else { unused }
        };
        out.push(pool[rng.below(pool.len())].clone());
    }
    out
}

// ── Stanje (trenutne slike) ────────────────────────────────────────────────────

fn state_path() -> PathBuf {
    let base = std::env::var("XDG_STATE_HOME").ok().filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("{}/.local/state", std::env::var("HOME").unwrap_or_default()));
    PathBuf::from(base).join("wavewm/wallpaper-state")
}

/// Ključ izbora: kad se promene folderi, kategorija, redosled ili „po monitoru“, trenutne slike ne važe.
fn selection_key(cfg: &WallpaperConfig) -> String {
    format!("{}|{}|{}|{}", cfg.active_folders().join(":"), cfg.category.trim(), cfg.order, cfg.per_monitor)
}

pub fn parse_state(text: &str) -> (String, Vec<PathBuf>) {
    let mut key = String::new();
    let mut cur = Vec::new();
    for l in text.lines() {
        if let Some(k) = l.strip_prefix("key=") { key = k.to_string(); }
        if let Some(c) = l.strip_prefix("current=") { cur.push(PathBuf::from(c)); }
    }
    (key, cur)
}

fn load_state() -> (String, Vec<PathBuf>) {
    parse_state(&std::fs::read_to_string(state_path()).unwrap_or_default())
}

fn save_state(key: &str, current: &[PathBuf]) {
    let p = state_path();
    if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); }
    let mut s = format!("key={key}\n");
    for c in current { s.push_str(&format!("current={}\n", c.display())); }
    let tmp = p.with_extension("tmp");
    if std::fs::write(&tmp, s).is_ok() { let _ = std::fs::rename(&tmp, &p); }
}

/// Trenutne slike (za `wavewm --wallpaper current` i postavke).
pub fn current_images() -> Vec<PathBuf> { load_state().1 }

// ── Učitavanje i crtanje ───────────────────────────────────────────────────────

/// Učitaj sliku i okreni je po EXIF-u (fotografije sa telefona).
pub fn load(path: &Path) -> anyhow::Result<RgbImage> {
    let reader = image::ImageReader::open(path)?.with_guessed_format()?;
    let mut dec = reader.into_decoder()?;
    let orient = dec.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut img = image::DynamicImage::from_decoder(dec)?;
    img.apply_orientation(orient);
    Ok(img.to_rgb8())
}

/// Nacrtaj pozadinu celog ekrana (`sw`×`sh`) kao BGRX (32 bita po pikselu, X redosled LSB).
/// `images[i]` ide na monitor `i` (ako ih je manje, ponavljaju se); `None` = samo boja.
pub fn render(sw: u32, sh: u32, monitors: &[Rect], images: &[Option<&RgbImage>], mode: Mode, bg: [u8; 3]) -> Vec<u8> {
    let mut buf = vec![0u8; sw as usize * sh as usize * 4];
    for px in buf.chunks_exact_mut(4) { px[0] = bg[2]; px[1] = bg[1]; px[2] = bg[0]; }
    if images.is_empty() { return buf; }
    for (i, &(mx, my, mw, mh)) in monitors.iter().enumerate() {
        let Some(img) = images[i % images.len()] else { continue };
        let (w, h, dx, dy) = placement(mode, img.width(), img.height(), mw, mh);
        let scaled;
        let src: &RgbImage = if (w, h) == img.dimensions() { img } else {
            scaled = image::imageops::resize(img, w.max(1), h.max(1), image::imageops::FilterType::Triangle);
            &scaled
        };
        // vidljivi deo monitora (monitor može biti delom van ekrana)
        let x0 = mx.max(0); let y0 = my.max(0);
        let x1 = (mx + mw as i32).min(sw as i32); let y1 = (my + mh as i32).min(sh as i32);
        let (iw, ih) = (src.width() as i32, src.height() as i32);
        for y in y0..y1 {
            let ry = y - my - dy;                   // red slike za ovaj red monitora
            let sy = if mode == Mode::Tile { ry.rem_euclid(ih) } else { ry };
            if sy < 0 || sy >= ih { continue; }
            let row = &src.as_raw()[(sy as usize * iw as usize * 3)..][..iw as usize * 3];
            let out = &mut buf[(y as usize * sw as usize * 4)..][..sw as usize * 4];
            for x in x0..x1 {
                let rx = x - mx - dx;
                let sx = if mode == Mode::Tile { rx.rem_euclid(iw) } else { rx };
                if sx < 0 || sx >= iw { continue; }
                let p = &row[sx as usize * 3..sx as usize * 3 + 3];
                let o = &mut out[x as usize * 4..x as usize * 4 + 4];
                o[0] = p[2]; o[1] = p[1]; o[2] = p[0]; o[3] = 0;
            }
        }
    }
    buf
}

/// Monitori iz RandR-a (1.5), inače ceo ekran.
fn monitors<C: Connection>(conn: &C, root: Window, sw: u16, sh: u16) -> Vec<Rect> {
    let full = vec![(0, 0, sw as u32, sh as u32)];
    let Ok(reply) = conn.randr_get_monitors(root, true).map_err(anyhow::Error::from)
        .and_then(|c| c.reply().map_err(anyhow::Error::from)) else { return full };
    let mut m: Vec<Rect> = reply.monitors.iter()
        .filter(|m| m.width > 0 && m.height > 0)
        .map(|m| (m.x as i32, m.y as i32, m.width as u32, m.height as u32)).collect();
    if m.is_empty() { return full; }
    m.sort_by_key(|r| (!reply.monitors.iter().any(|x| x.primary && (x.x as i32, x.y as i32) == (r.0, r.1)), r.0, r.1));
    m
}

/// Postavi `buf` (BGRX, `w`×`h`) kao pozadinu roota. Pixmap ostaje posle zatvaranja ove veze; prethodni
/// (ako ga je postavio neki „setroot“ — feh, hsetroot, mi) se oslobađa kao kod feh-a.
fn set_root<C: Connection>(conn: &C, screen_num: usize, buf: &[u8], w: u16, h: u16) -> anyhow::Result<()> {
    let screen = &conn.setup().roots[screen_num];
    let root = screen.root;
    let depth = screen.root_depth;
    let bpp = conn.setup().pixmap_formats.iter().find(|f| f.depth == depth).map(|f| f.bits_per_pixel);
    if !(depth == 24 || depth == 32) || bpp != Some(32) {
        anyhow::bail!("unsupported screen format (depth {depth}, {bpp:?} bits per pixel)");
    }
    let intern = |n: &str| -> anyhow::Result<Atom> { Ok(conn.intern_atom(false, n.as_bytes())?.reply()?.atom) };
    let (xroot, esetroot) = (intern("_XROOTPMAP_ID")?, intern("ESETROOT_PMAP_ID")?);

    let pix = conn.generate_id()?;
    conn.create_pixmap(depth, pix, root, w, h)?;
    let gc = conn.generate_id()?;
    conn.create_gc(gc, pix, &CreateGCAux::new())?;
    // X server sa MSB redosledom bajtova (retko): XRGB
    let msb = conn.setup().image_byte_order == ImageOrder::MSB_FIRST;
    let row_bytes = w as usize * 4;
    let max = conn.maximum_request_bytes().saturating_sub(64);
    let rows_per = (max / row_bytes.max(1)).clamp(1, h as usize);
    let mut y = 0usize;
    while y < h as usize {
        let n = rows_per.min(h as usize - y);
        let chunk = &buf[y * row_bytes..(y + n) * row_bytes];
        let data: std::borrow::Cow<[u8]> = if msb {
            chunk.chunks_exact(4).flat_map(|p| [p[3], p[2], p[1], p[0]]).collect::<Vec<u8>>().into()
        } else { chunk.into() };
        conn.put_image(ImageFormat::Z_PIXMAP, pix, gc, w, n as u16, 0, y as i16, 0, depth, &data)?;
        y += n;
    }
    conn.free_gc(gc)?;

    // stari pixmap: oslobodi ga samo ako je to „setroot“ pixmap (isti u oba svojstva), kao feh
    let get = |a: Atom| -> Option<u32> {
        conn.get_property(false, root, a, AtomEnum::PIXMAP, 0, 1).ok()?.reply().ok()?.value32()?.next()
    };
    if let (Some(old_x), Some(old_e)) = (get(xroot), get(esetroot)) {
        if old_x == old_e && old_e != 0 {
            let _ = conn.kill_client(old_e);
        }
    }
    conn.change_property32(PropMode::REPLACE, root, xroot, AtomEnum::PIXMAP, &[pix])?;
    conn.change_property32(PropMode::REPLACE, root, esetroot, AtomEnum::PIXMAP, &[pix])?;
    conn.change_window_attributes(root, &ChangeWindowAttributesAux::new().background_pixmap(pix))?;
    conn.clear_area(false, root, 0, 0, 0, 0)?;
    conn.set_close_down_mode(CloseDown::RETAIN_PERMANENT)?;
    conn.get_input_focus()?.reply()?;          // sve obrađeno pre zatvaranja veze
    Ok(())
}

// ── Nit koja postavlja i menja pozadinu ────────────────────────────────────────

/// Svako novo postavljanje dobija novi broj; stara nit (slajd-šou) vidi da više nije aktuelna i staje.
static GENERATION: AtomicU64 = AtomicU64::new(0);
/// Poslednja generacija čiji je prvi pokušaj gotov (postavljena slika, greška ili „nije zadato“).
static DONE: AtomicU64 = AtomicU64::new(0);
/// Šta je poslednje nacrtano (slike, način, monitori…): isti zahtev se ne crta ponovo.
static LAST: Mutex<Option<String>> = Mutex::new(None);

fn current_gen(g: u64) -> bool { GENERATION.load(Ordering::SeqCst) == g }

/// Pri startu i reloadu: postavi pozadinu iz postavki (trenutne slike ostaju) i pokreni slajd-šou.
/// Vraća generaciju zahteva (za `wait_applied`).
pub fn apply(cfg: &WallpaperConfig) -> u64 { start(cfg, false) }
/// `wallpaper:next` / `wavewm --wallpaper next`: sledeća slika odmah.
pub fn next(cfg: &WallpaperConfig) { start(cfg, true); }
/// Promena monitora (RandR): ponovo iscrtaj iste slike za novi raspored.
pub fn refresh(cfg: &WallpaperConfig) { start(cfg, false); }

fn mark_done(g: u64) {
    DONE.fetch_max(g, Ordering::SeqCst);
}

/// Čeka da zahtev `g` postavi pozadinu (ili da ne uspe, ili da ga zameni noviji), najduže `timeout`.
/// Radna površina se pokreće tek posle toga, da se pri prijavi ikonice ne pojave na praznoj pozadini.
pub fn wait_applied(g: u64, timeout: Duration) -> bool {
    let end = std::time::Instant::now() + timeout;
    loop {
        if DONE.load(Ordering::SeqCst) >= g || !current_gen(g) {
            return true;
        }
        if std::time::Instant::now() >= end {
            return false;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
}

fn start(cfg: &WallpaperConfig, advance: bool) -> u64 {
    let g = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    if !cfg.is_set() {
        log::debug!("Wallpaper: not set — the WM leaves it alone");
        mark_done(g);
        return g;
    }
    let cfg = cfg.clone();
    let res = std::thread::Builder::new().name("pozadina".into()).spawn(move || worker(cfg, advance, g));
    if let Err(e) = res {
        log::warn!("Wallpaper: thread not started: {e}");
        mark_done(g);
    }
    g
}

/// Sekunde po „minutu“ intervala (samo za testove: `WAVEWM_WALLPAPER_MINUTE=1`).
fn minute() -> u64 {
    std::env::var("WAVEWM_WALLPAPER_MINUTE").ok().and_then(|v| v.parse().ok()).filter(|&v| v > 0).unwrap_or(60)
}

fn worker(cfg: WallpaperConfig, mut advance: bool, g: u64) {
    loop {
        if let Err(e) = run_once(&cfg, advance, g) {
            log::warn!("Wallpaper not set: {e:#}");
        }
        mark_done(g);
        if cfg.source != "folder" || cfg.interval == 0 { return; }
        let wait = cfg.interval as u64 * minute();
        for _ in 0..wait {
            std::thread::sleep(Duration::from_secs(1));
            if !current_gen(g) { return; }
        }
        advance = true;
    }
}

/// Dekodirana slika, međubaferi skaliranja i bafer korena zajedno imaju desetine MB, a prave se u kratkim
/// nitima „pozadina“. glibc podrazumevano diže prag za mmap posle prvog velikog `free`, pa sledeći takvi
/// baferi idu u arenu niti; slobodan vrh arene (ispod praga za trim) ostaje u RSS-u, i to po jedna arena
/// za svaku nit koja se preklopila sa drugom. Posle nekoliko promena pozadine i reload-a WM je tako držao
/// 40 MB više po koraku (izmereno: 53 → 266 MB). Nije curenje — `malloc_trim` ne dira vrh ne-glavnih arena —
/// ali se ne vraća. Fiksan prag (bez dinamičkog podizanja) znači: sve veće od 1 MB ide preko mmap-a i
/// vraća se sistemu odmah pri `free`.
pub fn tune_allocator() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    // SAFETY: mallopt samo menja parametre alokatora; poziva se na početku, pre ostalih niti.
    unsafe {
        libc::mallopt(libc::M_MMAP_THRESHOLD, 1 << 20);
        libc::mallopt(libc::M_TRIM_THRESHOLD, 4 << 20);
    }
}

fn run_once(cfg: &WallpaperConfig, advance: bool, g: u64) -> anyhow::Result<()> {
    let (conn, screen_num) = x11rb::connect(None)?;
    let screen = conn.setup().roots[screen_num].clone();
    let (sw, sh) = (screen.width_in_pixels, screen.height_in_pixels);
    let mons = monitors(&conn, screen.root, sw, sh);
    let mode = Mode::parse(&cfg.mode);
    let folder = cfg.source == "folder";

    let (chosen, key) = if folder {
        let cands = candidates(cfg);
        if cands.is_empty() { anyhow::bail!("no pictures in the chosen folders ({})", EXTENSIONS.join(", ")); }
        let n = if cfg.per_monitor { mons.len() } else { 1 };
        let key = selection_key(cfg);
        let (old_key, old_cur) = load_state();
        let cur = if old_key == key { old_cur } else { Vec::new() };
        (choose(&cands, &cur, n, cfg.order == "sequential", advance, &mut Rng::from_time()), Some(key))
    } else {
        let p = PathBuf::from(expand_home(cfg.path.trim()));
        if !p.is_file() { anyhow::bail!("picture '{}' does not exist", p.display()); }
        (vec![p], None)
    };

    let render_key = format!("{:?}|{:?}|{}|{:?}|{}x{}", chosen, mode, cfg.color, mons, sw, sh);
    if !advance && LAST.lock().map(|l| l.as_deref() == Some(render_key.as_str())).unwrap_or(false) {
        log::debug!("Wallpaper: same as the current one — skipping");
        return Ok(());
    }
    if !current_gen(g) { return Ok(()); }

    let t0 = std::time::Instant::now();
    let loaded: Vec<Option<RgbImage>> = chosen.iter().map(|p| match load(p) {
        Ok(img) => Some(img),
        Err(e) => { log::warn!("Wallpaper: '{}' cannot be loaded: {e}", p.display()); None }
    }).collect();
    if loaded.iter().all(Option::is_none) { anyhow::bail!("none of the pictures can be loaded"); }
    let refs: Vec<Option<&RgbImage>> = loaded.iter().map(Option::as_ref).collect();
    let buf = render(sw as u32, sh as u32, &mons, &refs, mode, parse_color(&cfg.color));
    if !current_gen(g) { return Ok(()); }

    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if !current_gen(g) { return Ok(()); }            // za vreme crtanja stigao je noviji zahtev
    set_root(&conn, screen_num, &buf, sw, sh)?;
    *last = Some(render_key);
    if let Some(k) = key { save_state(&k, &chosen); }
    log::info!("Wallpaper: {} ({:?}, {} monitor(s), {} ms)",
        chosen.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join(", "),
        mode, mons.len(), t0.elapsed().as_millis());
    Ok(())
}

// ── Komandna linija ────────────────────────────────────────────────────────────

const CLI_HELP: &str = "wavewm --wallpaper next       sledeća slika (izvor „folder“; WM mora da radi)
wavewm --wallpaper current    trenutne slike
wavewm --wallpaper list       kategorije iz postavki, sa brojem slika
wavewm --wallpaper set SLIKA  ova slika odmah (izvor „folder“: slajd-šou nastavlja od nje)
";

/// Novo stanje kad korisnik izabere sliku iz foldera: ona ide na prvi monitor, ostali zadržavaju svoje.
/// `None` ako slika nije među slikama izabranih foldera/kategorije (WM bi je ionako odbacio).
pub fn state_with_image(cfg: &WallpaperConfig, old_key: &str, old_cur: &[PathBuf], img: &Path) -> Option<(String, Vec<PathBuf>)> {
    let cands = candidates(cfg);
    // ista slika i kad je putanja zadata drugačije (simbolička veza, `..`): u stanje ide oblik iz foldera
    let canon = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let wanted = canon(img);
    let img = cands.iter().find(|c| c.as_path() == img || canon(c) == wanted)?.clone();
    let key = selection_key(cfg);
    let mut cur: Vec<PathBuf> = if old_key == key { old_cur.to_vec() } else { Vec::new() };
    cur.retain(|c| cands.contains(c) && *c != img);
    cur.insert(0, img);
    Some((key, cur))
}

pub fn cli(args: &[String]) -> i32 {
    match args.first().map(String::as_str) {
        Some("next") => {
            crate::signals::poke_now("_WAVEWM_WALLPAPER");
            0
        }
        Some("set") => {
            let Some(arg) = args.get(1) else { eprint!("{CLI_HELP}"); return 2 };
            let img = PathBuf::from(expand_home(arg));
            if !img.is_file() || !is_image(&img) {
                eprintln!("wavewm --wallpaper set: '{}' is not an image ({})", img.display(), EXTENSIONS.join(", "));
                return 1;
            }
            let cfg = wm_config::Appearance::load_from(&wm_config::Appearance::path()).wallpaper;
            if cfg.source != "folder" {
                eprintln!("wavewm --wallpaper set: the source is a single image — set `path` in appearance.toml (Settings → Wallpaper)");
                return 1;
            }
            let (old_key, old_cur) = load_state();
            let Some((key, cur)) = state_with_image(&cfg, &old_key, &old_cur, &img) else {
                eprintln!("wavewm --wallpaper set: '{}' is not in the chosen folders/category", img.display());
                return 1;
            };
            save_state(&key, &cur);
            crate::signals::poke_now("_WAVEWM_WALLPAPER_SET");
            0
        }
        Some("current") => {
            for p in current_images() { println!("{}", p.display()); }
            0
        }
        Some("list") => {
            let cfg = wm_config::Appearance::load_from(&wm_config::Appearance::path()).wallpaper;
            if cfg.active_folders().is_empty() { eprintln!("No wallpaper folders (Settings → Wallpaper)."); return 1; }
            for c in categories(&cfg.active_folders()) { println!("{:5}  {}  ({})", c.count, c.label, c.path.display()); }
            0
        }
        _ => { eprint!("{CLI_HELP}"); 2 }
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn waiting_for_the_wallpaper_ends_when_done_superseded_or_timed_out() {
        // nije zadata pozadina: odmah gotovo
        let g = start(&WallpaperConfig::default(), false);
        assert!(wait_applied(g, Duration::from_millis(0)));
        // zahtev koji još radi: ističe vreme
        let g2 = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
        let t = std::time::Instant::now();
        assert!(!wait_applied(g2, Duration::from_millis(60)));
        assert!(t.elapsed() >= Duration::from_millis(60));
        // noviji zahtev ga zamenio: ne čeka se
        GENERATION.fetch_add(1, Ordering::SeqCst);
        assert!(wait_applied(g2, Duration::from_secs(5)));
        // gotov
        let g3 = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
        mark_done(g3);
        assert!(wait_applied(g3, Duration::from_millis(0)));
    }

    use super::*;

    #[test]
    fn placement_per_mode() {
        // 4000×2000 na 1920×1080
        assert_eq!(placement(Mode::Fill, 4000, 2000, 1920, 1080), (2160, 1080, -120, 0));   // seče levo/desno
        assert_eq!(placement(Mode::Max, 4000, 2000, 1920, 1080), (1920, 960, 0, 60));      // trake gore/dole
        assert_eq!(placement(Mode::Scale, 4000, 2000, 1920, 1080), (1920, 1080, 0, 0));
        assert_eq!(placement(Mode::Center, 800, 600, 1920, 1080), (800, 600, 560, 240));
        assert_eq!(placement(Mode::Center, 4000, 2000, 1920, 1080), (4000, 2000, -1040, -460));
        assert_eq!(placement(Mode::Tile, 64, 64, 1920, 1080), (64, 64, 0, 0));
        // uspravna slika na širokom monitoru, i slika 1×1
        assert_eq!(placement(Mode::Fill, 1080, 1920, 1920, 1080), (1920, 3414, 0, -1167));
        assert_eq!(placement(Mode::Fill, 1, 1, 1920, 1080), (1920, 1920, 0, -420));
        assert_eq!(Mode::parse("nesto"), Mode::Fill);
    }

    fn solid(w: u32, h: u32, c: [u8; 3]) -> RgbImage { RgbImage::from_pixel(w, h, image::Rgb(c)) }
    fn px(buf: &[u8], sw: u32, x: u32, y: u32) -> [u8; 3] {
        let i = ((y * sw + x) * 4) as usize; [buf[i + 2], buf[i + 1], buf[i]]
    }

    #[test]
    fn render_two_monitors_and_modes() {
        let red = solid(10, 10, [255, 0, 0]);
        let blue = solid(20, 10, [0, 0, 255]);
        let mons = [(0, 0, 100, 50), (100, 0, 60, 50)];
        // različita slika po monitoru, fill: svaki monitor ceo svoje boje
        let b = render(160, 50, &mons, &[Some(&red), Some(&blue)], Mode::Fill, [9, 9, 9]);
        assert_eq!(px(&b, 160, 0, 0), [255, 0, 0]);
        assert_eq!(px(&b, 160, 99, 49), [255, 0, 0]);
        assert_eq!(px(&b, 160, 100, 0), [0, 0, 255]);
        assert_eq!(px(&b, 160, 159, 49), [0, 0, 255]);
        // ista slika na oba, max: plava 2:1 na 60×50 → 60×30, trake boje pozadine gore/dole
        let b = render(160, 50, &mons, &[Some(&blue)], Mode::Max, [9, 9, 9]);
        assert_eq!(px(&b, 160, 130, 2), [9, 9, 9]);
        assert_eq!(px(&b, 160, 130, 25), [0, 0, 255]);
        // center: mala slika u sredini, ostalo boja
        let b = render(100, 50, &mons[..1], &[Some(&red)], Mode::Center, [1, 2, 3]);
        assert_eq!(px(&b, 100, 50, 25), [255, 0, 0]);
        assert_eq!(px(&b, 100, 0, 0), [1, 2, 3]);
        // tile: šahovsko polje se ponavlja od ugla monitora
        let mut chk = solid(2, 2, [0, 0, 0]);
        chk.put_pixel(1, 0, image::Rgb([255, 255, 255]));
        let b = render(100, 50, &mons[..1], &[Some(&chk)], Mode::Tile, [0, 0, 0]);
        assert_eq!((px(&b, 100, 0, 0), px(&b, 100, 1, 0), px(&b, 100, 2, 0), px(&b, 100, 3, 0)),
                   ([0, 0, 0], [255, 255, 255], [0, 0, 0], [255, 255, 255]));
        // bez slike (nije se učitala): samo boja; monitor delom van ekrana ne ruši
        let b = render(50, 50, &[(-20, -20, 100, 100)], &[None], Mode::Fill, [7, 7, 7]);
        assert_eq!(px(&b, 50, 10, 10), [7, 7, 7]);
        let b = render(50, 50, &[(-20, -20, 100, 100)], &[Some(&red)], Mode::Fill, [7, 7, 7]);
        assert_eq!(px(&b, 50, 49, 49), [255, 0, 0]);
    }

    fn tmpdir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("lwm_wp_{}_{}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn folders_categories_and_candidates() {
        let d = tmpdir("cat");
        for f in ["a.jpg", "B.PNG", "nije.txt", ".skrivena.png", "Planine/v1.webp", "Planine/v2.jpeg",
                  "Planine/Alpi/x.bmp", "Prazno/readme.md", ".git/y.png"] {
            let p = d.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, b"x").unwrap();
        }
        let all = images_in(&d);
        let names: Vec<String> = all.iter().map(|p| p.strip_prefix(&d).unwrap().display().to_string()).collect();
        assert_eq!(names, ["a.jpg", "B.PNG", "Planine/Alpi/x.bmp", "Planine/v1.webp", "Planine/v2.jpeg"]);
        let root = d.display().to_string();
        let cats = categories(&[root.clone(), String::new()]);
        let name = d.file_name().unwrap().to_string_lossy().to_string();
        let labels: Vec<(String, usize)> = cats.iter().map(|c| (c.label.clone(), c.count)).collect();
        assert_eq!(labels, [(name.clone(), 5), (format!("{name} / Planine"), 3), (format!("{name} / Planine / Alpi"), 1)]);
        let mut cfg = WallpaperConfig { source: "folder".into(), folders: vec![root.clone()], ..Default::default() };
        assert_eq!(candidates(&cfg).len(), 5);
        cfg.category = d.join("Planine").display().to_string();
        assert_eq!(candidates(&cfg).len(), 3);
        cfg.category = "/nema/kategorije".into();               // obrisana kategorija → svi folderi
        assert_eq!(candidates(&cfg).len(), 5);
        cfg.folders.push(root.clone());                          // isti folder dvaput: bez duplikata
        cfg.category.clear();
        assert_eq!(candidates(&cfg).len(), 5);
        // isključen folder: ni njegove slike ni kategorije (folders_off, `/` na kraju ne smeta)
        cfg.folders = vec![root.clone(), d.join("Planine").display().to_string()];
        cfg.folders_off = vec![format!("{root}/")];
        assert_eq!(cfg.active_folders(), [d.join("Planine").display().to_string()]);
        assert_eq!(candidates(&cfg).len(), 3);
        cfg.category = root.clone();                             // kategorija iz isključenog foldera se ne koristi
        assert_eq!(candidates(&cfg).len(), 3);
        cfg.folders_off.push(d.join("Planine").display().to_string());
        cfg.source = "folder".into();
        assert!(candidates(&cfg).is_empty() && !cfg.is_set(), "svi isključeni: WM ne dira pozadinu");
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn choosing_images() {
        let c: Vec<PathBuf> = (0..5).map(|i| PathBuf::from(format!("/s/{i}.jpg"))).collect();
        let mut rng = Rng::new(42);
        // redom: od početka, pa dalje ukrug; bez advance trenutna ostaje
        assert_eq!(choose(&c, &[], 1, true, false, &mut rng), [c[0].clone()]);
        assert_eq!(choose(&c, &[c[0].clone()], 1, true, false, &mut rng), [c[0].clone()]);
        assert_eq!(choose(&c, &[c[0].clone()], 1, true, true, &mut rng), [c[1].clone()]);
        assert_eq!(choose(&c, &[c[4].clone()], 1, true, true, &mut rng), [c[0].clone()]);
        // dva monitora redom: sledeći par
        assert_eq!(choose(&c, &[c[1].clone(), c[2].clone()], 2, true, true, &mut rng), [c[3].clone(), c[4].clone()]);
        // monitor iskopčan: ostaje slika prvog; priključen: prvi zadržava svoju, novi dobija sledeću
        assert_eq!(choose(&c, &[c[2].clone(), c[3].clone()], 1, true, false, &mut rng), [c[2].clone()]);
        assert_eq!(choose(&c, &[c[2].clone()], 2, true, false, &mut rng), [c[2].clone(), c[3].clone()]);
        let two = choose(&c, &[c[2].clone()], 2, false, false, &mut rng);
        assert!(two[0] == c[2] && two[1] != c[2], "{two:?}");
        // trenutna slika više nije u listi: nova
        assert_eq!(choose(&c, &[PathBuf::from("/obrisana.jpg")], 1, true, false, &mut rng), [c[0].clone()]);
        // nasumično: različite od trenutnih i međusobno
        for _ in 0..50 {
            let cur = vec![c[0].clone(), c[1].clone()];
            let n = choose(&c, &cur, 2, false, true, &mut rng);
            assert_eq!(n.len(), 2);
            assert!(n[0] != n[1] && !cur.contains(&n[0]) && !cur.contains(&n[1]), "{n:?}");
        }
        // samo jedna slika, tri monitora: ponavlja se
        assert_eq!(choose(&c[..1], &[], 3, false, true, &mut rng).len(), 3);
        assert!(choose(&[], &[], 1, false, true, &mut rng).is_empty());
    }

    #[test]
    fn choosing_an_image_by_hand_keeps_the_slideshow_and_other_monitors() {
        let d = tmpdir("set");
        for f in ["a.jpg", "b.jpg", "c.jpg", "Druga/x.jpg"] {
            let p = d.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, b"x").unwrap();
        }
        let mut cfg = WallpaperConfig { source: "folder".into(), folders: vec![d.display().to_string()],
                                        per_monitor: true, ..Default::default() };
        let key = selection_key(&cfg);
        let (a, b, c) = (d.join("a.jpg"), d.join("b.jpg"), d.join("c.jpg"));
        // drugi monitor zadržava svoju sliku, izabrana ide na prvi; bez duplikata
        assert_eq!(state_with_image(&cfg, &key, &[a.clone(), b.clone()], &c), Some((key.clone(), vec![c.clone(), a.clone(), b.clone()])));
        assert_eq!(state_with_image(&cfg, &key, &[a.clone(), b.clone()], &b), Some((key.clone(), vec![b.clone(), a.clone()])));
        // promenjeni folderi/kategorija: staro stanje ne važi
        assert_eq!(state_with_image(&cfg, "drugi kljuc", std::slice::from_ref(&a), &c), Some((key.clone(), vec![c.clone()])));
        // slika van izabrane kategorije se odbija
        cfg.category = d.join("Druga").display().to_string();
        assert_eq!(state_with_image(&cfg, &key, &[], &a), None);
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn state_roundtrip_and_colors() {
        let (k, cur) = parse_state("key=a|b\ncurrent=/x/1.jpg\ncurrent=/y z/2.png\nsmece\n");
        assert_eq!(k, "a|b");
        assert_eq!(cur, [PathBuf::from("/x/1.jpg"), PathBuf::from("/y z/2.png")]);
        assert_eq!(parse_color("#ff8000"), [255, 128, 0]);
        assert_eq!(parse_color("bla"), [0, 0, 0]);
    }

    #[test]
    fn loads_real_images_with_exif_orientation() {
        let d = tmpdir("load");
        let img = RgbImage::from_fn(4, 2, |x, _| if x < 2 { image::Rgb([255, 0, 0]) } else { image::Rgb([0, 255, 0]) });
        for ext in ["png", "jpg", "bmp", "webp"] {
            let p = d.join(format!("t.{ext}"));
            img.save(&p).unwrap();
            let l = load(&p).unwrap();
            assert_eq!(l.dimensions(), (4, 2), "{ext}");
        }
        // pogrešna ekstenzija (PNG nazvan .jpg) se ipak čita; smeće daje grešku, ne paniku
        std::fs::copy(d.join("t.png"), d.join("png.jpg")).unwrap();
        assert!(load(&d.join("png.jpg")).is_ok());
        std::fs::write(d.join("lose.jpg"), b"nije slika").unwrap();
        assert!(load(&d.join("lose.jpg")).is_err());
        std::fs::remove_dir_all(&d).ok();
    }
}
