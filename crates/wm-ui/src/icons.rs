// crates/wm-ui/src/icons.rs

//! Ikone: iz teme ikona (PNG i SVG, kao `Icon=` u .desktop fajlu) i iz `_NET_WM_ICON`
//! (ikona koju program sam pošalje). Rezultati se keširaju.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use cairo::{Format, ImageSurface};

/// Pretvori RGBA (nepremnoženo) u Cairo ARGB32 (premnoženo, BGRA u memoriji).
fn surface_from_rgba(w: u32, h: u32, rgba: &[u8], premultiplied: bool) -> Option<ImageSurface> {
    let mut s = ImageSurface::create(Format::ARgb32, w as i32, h as i32).ok()?;
    let stride = s.stride() as usize;
    {
        let mut data = s.data().ok()?;
        for y in 0..h as usize {
            for x in 0..w as usize {
                let i = (y * w as usize + x) * 4;
                let (mut r, mut g, mut b, a) = (rgba[i] as u32, rgba[i + 1] as u32, rgba[i + 2] as u32, rgba[i + 3] as u32);
                if !premultiplied {
                    r = r * a / 255; g = g * a / 255; b = b * a / 255;
                }
                let o = y * stride + x * 4;
                data[o] = b as u8; data[o + 1] = g as u8; data[o + 2] = r as u8; data[o + 3] = a as u8;
            }
        }
    }
    s.mark_dirty();
    Some(s)
}

/// `_NET_WM_ICON`: niz [širina, visina, w*h piksela ARGB]… Bira najmanju ikonu ≥ `size`
/// (ili najveću ako su sve manje).
pub fn from_net_wm_icon(words: &[u32], size: u32) -> Option<ImageSurface> {
    let mut best: Option<(u32, u32, usize)> = None;
    let mut i = 0usize;
    while i + 2 <= words.len() {
        let (w, h) = (words[i], words[i + 1]);
        let n = (w as usize).checked_mul(h as usize)?;
        if w == 0 || h == 0 || w > 1024 || h > 1024 || i + 2 + n > words.len() { break; }
        let better = match best {
            None => true,
            Some((bw, _, _)) => (bw < size && w > bw) || (w >= size && w < bw),
        };
        if better { best = Some((w, h, i + 2)); }
        i += 2 + n;
    }
    let (w, h, start) = best?;
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for &p in &words[start..start + (w * h) as usize] {
        rgba.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, p as u8, (p >> 24) as u8]);
    }
    surface_from_rgba(w, h, &rgba, false)
}

fn load_svg(path: &Path, size: u32) -> Option<ImageSurface> {
    let data = std::fs::read(path).ok()?;
    let tree = resvg::usvg::Tree::from_data(&data, &resvg::usvg::Options::default()).ok()?;
    let ts = tree.size();
    let scale = size as f32 / ts.width().max(ts.height()).max(1.0);
    let (w, h) = (((ts.width() * scale).ceil() as u32).max(1), ((ts.height() * scale).ceil() as u32).max(1));
    let mut pm = resvg::tiny_skia::Pixmap::new(w, h)?;
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(scale, scale), &mut pm.as_mut());
    surface_from_rgba(w, h, pm.data(), true)
}

fn load_file(path: &Path, size: u32) -> Option<ImageSurface> {
    match path.extension().and_then(|e| e.to_str()) {
        Some("svg") | Some("svgz") => load_svg(path, size),
        Some("png") => {
            let mut f = std::fs::File::open(path).ok()?;
            ImageSurface::create_from_png(&mut f).ok()
        }
        _ => None,
    }
}

/// Folderi u kojima se traže teme ikona (XDG).
fn icon_base_dirs() -> Vec<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let mut v = vec![home.join(".local/share/icons"), home.join(".icons")];
    let data_dirs = std::env::var("XDG_DATA_DIRS").ok().filter(|s| !s.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    v.extend(data_dirs.split(':').filter(|d| !d.is_empty()).map(|d| PathBuf::from(d).join("icons")));
    v
}

/// Tema ikona: iz postavki (WM je postavlja u WAVEWM_ICON_THEME), iz GTK-a, ili ništa.
fn user_icon_theme() -> Option<String> {
    if let Ok(t) = std::env::var("WAVEWM_ICON_THEME") {
        if !t.trim().is_empty() { return Some(t.trim().to_string()); }
    }
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let ini = std::fs::read_to_string(home.join(".config/gtk-3.0/settings.ini")).ok()?;
    ini.lines().find_map(|l| l.trim().strip_prefix("gtk-icon-theme-name").map(|r| r.trim_start_matches([' ', '=']).trim().to_string()))
        .filter(|t| !t.is_empty())
}

/// Podfolderi teme sa veličinom: (putanja, veličina, skalabilan).
fn theme_dirs(theme_root: &Path) -> Vec<(PathBuf, u32, bool)> {
    let mut out = Vec::new();
    let Ok(index) = std::fs::read_to_string(theme_root.join("index.theme")) else { return out };
    let mut current: Option<(String, u32, bool)> = None;
    let push = |c: Option<(String, u32, bool)>, out: &mut Vec<(PathBuf, u32, bool)>| {
        if let Some((d, s, sc)) = c { out.push((theme_root.join(d), s, sc)); }
    };
    for line in index.lines() {
        let l = line.trim();
        if l.starts_with('[') {
            push(current.take(), &mut out);
            let name = l.trim_matches(|c| c == '[' || c == ']');
            if name != "Icon Theme" { current = Some((name.to_string(), 0, false)); }
        } else if let Some(c) = current.as_mut() {
            if let Some(v) = l.strip_prefix("Size=") { c.1 = v.trim().parse().unwrap_or(0); }
            if let Some(v) = l.strip_prefix("Type=") { c.2 = v.trim() == "Scalable"; }
        }
    }
    push(current.take(), &mut out);
    out
}

fn theme_inherits(theme_root: &Path) -> Vec<String> {
    std::fs::read_to_string(theme_root.join("index.theme")).ok()
        .and_then(|t| t.lines().find_map(|l| l.trim().strip_prefix("Inherits=").map(|v| v.to_string())))
        .map(|v| v.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect())
        .unwrap_or_default()
}

/// Keš ikona po (ime, veličina).
#[derive(Default)]
pub struct IconLoader {
    cache: HashMap<(String, u32), Option<ImageSurface>>,
    /// teme po redu traženja (korisnikova, njene nasljednice, hicolor) sa folderima
    themes: Option<Vec<Vec<(PathBuf, u32, bool)>>>,
}

impl IconLoader {
    pub fn new() -> Self { Self::default() }

    /// Tema ikona je možda promijenjena u postavkama.
    pub fn reset(&mut self) {
        self.cache.clear();
        self.themes = None;
    }

    fn themes(&mut self) -> &Vec<Vec<(PathBuf, u32, bool)>> {
        if self.themes.is_none() {
            let bases = icon_base_dirs();
            let mut order: Vec<String> = Vec::new();
            let mut queue: Vec<String> = user_icon_theme().into_iter().collect();
            queue.extend(["Adwaita".to_string(), "hicolor".to_string()]);
            while let Some(t) = queue.first().cloned() {
                queue.remove(0);
                if order.contains(&t) || order.len() > 12 { continue; }
                order.push(t.clone());
                for b in &bases {
                    let root = b.join(&t);
                    if root.join("index.theme").is_file() {
                        // nasljednice idu prije zajedničkih rezervnih tema
                        for (i, inh) in theme_inherits(&root).into_iter().enumerate() {
                            queue.insert(i, inh);
                        }
                        break;
                    }
                }
            }
            let mut themes = Vec::new();
            for t in &order {
                let mut dirs = Vec::new();
                for b in &bases {
                    let root = b.join(t);
                    if root.is_dir() { dirs.extend(theme_dirs(&root)); }
                }
                if !dirs.is_empty() { themes.push(dirs); }
            }
            self.themes = Some(themes);
        }
        self.themes.as_ref().unwrap()
    }

    /// Putanja do fajla ikone najbliže veličine (prvo tačna veličina, pa SVG, pa najbliža).
    pub fn find(&mut self, name: &str, size: u32) -> Option<PathBuf> {
        if name.is_empty() { return None; }
        if name.starts_with('/') {
            return Path::new(name).is_file().then(|| PathBuf::from(name));
        }
        let name = name.trim_end_matches(".png").trim_end_matches(".svg");
        for dirs in self.themes().clone() {
            let mut best: Option<(u32, PathBuf)> = None;
            for (dir, dsize, scalable) in &dirs {
                for ext in ["png", "svg"] {
                    let p = dir.join(format!("{name}.{ext}"));
                    if !p.is_file() { continue; }
                    let dist = if *scalable { 1 } else if *dsize == size { 0 } else { dsize.abs_diff(size) + 2 + if *dsize < size { 64 } else { 0 } };
                    if best.as_ref().is_none_or(|(d, _)| dist < *d) { best = Some((dist, p)); }
                }
            }
            if let Some((_, p)) = best { return Some(p); }
        }
        for dir in ["/usr/share/pixmaps", "/usr/local/share/pixmaps"] {
            for ext in ["png", "svg"] {
                let p = PathBuf::from(dir).join(format!("{name}.{ext}"));
                if p.is_file() { return Some(p); }
            }
        }
        None
    }

    /// Ikona iz teme (ili apsolutna putanja), keširana.
    pub fn load(&mut self, name: &str, size: u32) -> Option<ImageSurface> {
        let key = (name.to_string(), size);
        if let Some(c) = self.cache.get(&key) { return c.clone(); }
        let surf = self.find(name, size).and_then(|p| load_file(&p, size));
        self.cache.insert(key, surf.clone());
        surf
    }

    /// Prva ikona koja postoji iz liste imena (npr. klasa prozora, pa rezervna).
    pub fn load_any(&mut self, names: &[&str], size: u32) -> Option<ImageSurface> {
        names.iter().find_map(|n| self.load(n, size))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn net_wm_icon_picks_best_size_and_premultiplies() {
        // 2x2 crvena poluprovidna, pa 4x4 zelena
        let mut w = vec![2, 2];
        w.extend(std::iter::repeat_n(0x80ff0000u32, 4));
        w.extend([4, 4]);
        w.extend(std::iter::repeat_n(0xff00ff00u32, 16));
        let mut s = from_net_wm_icon(&w, 3).unwrap();
        assert_eq!(s.width(), 4);                       // najmanja ≥ 3
        let mut s2 = from_net_wm_icon(&w, 1).unwrap();
        assert_eq!(s2.width(), 2);
        let d = s2.data().unwrap();
        assert_eq!(&d[0..4], &[0, 0, 128, 128]);       // BGRA, premnoženo
        assert_eq!(s.data().unwrap()[1], 255);
        assert!(from_net_wm_icon(&[5, 5, 1, 2], 16).is_none());   // skraćeni podaci
        assert!(from_net_wm_icon(&[], 16).is_none());
    }

    #[test]
    fn finds_png_and_svg_in_theme_by_size() {
        let dir = std::env::temp_dir().join(format!("wavewm-icons-{}", std::process::id()));
        let theme = dir.join("icons/Proba");
        std::fs::create_dir_all(theme.join("48x48/apps")).unwrap();
        std::fs::create_dir_all(theme.join("16x16/apps")).unwrap();
        std::fs::create_dir_all(theme.join("scalable/apps")).unwrap();
        std::fs::write(theme.join("index.theme"),
            "[Icon Theme]\nName=Proba\nDirectories=48x48/apps,16x16/apps,scalable/apps\n\n[48x48/apps]\nSize=48\n\n[16x16/apps]\nSize=16\n\n[scalable/apps]\nSize=48\nType=Scalable\n").unwrap();
        // PNG 48 i 16
        for (s, d) in [(48, "48x48"), (16, "16x16")] {
            let surf = ImageSurface::create(Format::ARgb32, s, s).unwrap();
            let mut f = std::fs::File::create(theme.join(format!("{d}/apps/alat.png"))).unwrap();
            surf.write_to_png(&mut f).unwrap();
        }
        std::fs::write(theme.join("scalable/apps/vektor.svg"),
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10" height="10" fill="red"/></svg>"#).unwrap();
        std::env::set_var("XDG_DATA_DIRS", dir.display().to_string());
        std::env::set_var("WAVEWM_ICON_THEME", "Proba");
        let mut l = IconLoader::new();
        assert!(l.find("alat", 48).unwrap().ends_with("48x48/apps/alat.png"));
        assert!(l.find("alat", 16).unwrap().ends_with("16x16/apps/alat.png"));
        let svg = l.load("vektor", 32).unwrap();
        assert_eq!(svg.width(), 32);                    // SVG se iscrtava u traženoj veličini
        assert!(l.load("nepostoji", 32).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
