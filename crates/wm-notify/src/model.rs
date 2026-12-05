// crates/wm-notify/src/model.rs

//! Obavještenje kako stiže preko D-Busa (hintovi, akcije, slika) i raspored na ekranu.

use std::collections::HashMap;
use std::time::Duration;

use zbus::zvariant::{OwnedValue, Value};

#[derive(Debug, Clone, PartialEq)]
pub struct Image {
    pub width: i32,
    pub height: i32,
    pub rowstride: i32,
    pub has_alpha: bool,
    pub channels: i32,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Note {
    pub id: u32,
    pub app: String,
    pub app_icon: String,
    pub summary: String,
    pub body: String,
    /// (ključ, natpis); "default" je klik na obavještenje
    pub actions: Vec<(String, String)>,
    /// 0 nisko, 1 normalno, 2 kritično
    pub urgency: u8,
    pub image: Option<Image>,
    pub image_path: Option<String>,
    pub desktop_entry: Option<String>,
    /// 0–100 (hint "value")
    pub progress: Option<i32>,
    pub resident: bool,
    pub transient: bool,
    /// ms iz Notify: -1 podrazumevano, 0 nikad
    pub expire: i32,
}

impl Note {
    pub fn has_default_action(&self) -> bool {
        self.actions.iter().any(|(k, _)| k == "default")
    }

    /// Dugmad (sve akcije osim "default").
    pub fn buttons(&self) -> Vec<&(String, String)> {
        self.actions.iter().filter(|(k, l)| k != "default" && !l.trim().is_empty()).take(3).collect()
    }

    /// Koliko ostaje na ekranu. None = dok ga korisnik ne zatvori.
    pub fn timeout(&self, default_secs: u32) -> Option<Duration> {
        match self.expire {
            0 => None,
            e if e > 0 => Some(Duration::from_millis(e.clamp(1000, 3_600_000) as u64)),
            _ if self.urgency >= 2 => None,                                    // kritično ostaje
            _ if default_secs == 0 => None,
            _ => Some(Duration::from_secs(default_secs as u64 + if self.actions.is_empty() { 0 } else { 4 })),
        }
    }
}

/// Akcije stižu kao ravna lista [ključ, natpis, ključ, natpis…].
pub fn pair_actions(flat: &[String]) -> Vec<(String, String)> {
    flat.chunks(2).filter(|c| c.len() == 2 && !c[0].is_empty()).map(|c| (c[0].clone(), c[1].clone())).collect()
}

fn as_i64(v: &Value) -> Option<i64> {
    match v {
        Value::U8(x) => Some(*x as i64),
        Value::I16(x) => Some(*x as i64),
        Value::U16(x) => Some(*x as i64),
        Value::I32(x) => Some(*x as i64),
        Value::U32(x) => Some(*x as i64),
        Value::I64(x) => Some(*x),
        Value::U64(x) => i64::try_from(*x).ok(),
        Value::Value(b) => as_i64(b),
        _ => None,
    }
}

fn as_bool(v: &Value) -> Option<bool> {
    match v {
        Value::Bool(b) => Some(*b),
        Value::Value(b) => as_bool(b),
        other => as_i64(other).map(|x| x != 0),
    }
}

fn as_str(v: &Value) -> Option<String> {
    match v {
        Value::Str(s) => Some(s.to_string()),
        Value::ObjectPath(p) => Some(p.to_string()),
        Value::Value(b) => as_str(b),
        _ => None,
    }
}

/// image-data: (iiibiiay) — širina, visina, rowstride, alfa, bitova po kanalu, kanala, bajtovi.
fn as_image(v: &Value) -> Option<Image> {
    let Value::Structure(s) = v else {
        return if let Value::Value(b) = v { as_image(b) } else { None };
    };
    let f = s.fields();
    if f.len() != 7 {
        return None;
    }
    let data: Vec<u8> = match &f[6] {
        Value::Array(a) => a.inner().iter().map(|x| if let Value::U8(b) = x { Some(*b) } else { None }).collect::<Option<_>>()?,
        _ => return None,
    };
    let img = Image {
        width: as_i64(&f[0])? as i32,
        height: as_i64(&f[1])? as i32,
        rowstride: as_i64(&f[2])? as i32,
        has_alpha: as_bool(&f[3])?,
        channels: as_i64(&f[5])? as i32,
        data,
    };
    let bits = as_i64(&f[4])?;
    let ok = bits == 8 && (img.channels == 3 || img.channels == 4) && (1..=1024).contains(&img.width)
        && (1..=1024).contains(&img.height) && img.rowstride >= img.width * img.channels
        && img.data.len() >= ((img.height - 1) * img.rowstride + img.width * img.channels) as usize;
    ok.then_some(img)
}

pub fn apply_hints(n: &mut Note, hints: &HashMap<String, OwnedValue>) {
    for (k, v) in hints {
        let v: &Value = v;
        match k.as_str() {
            "urgency" => n.urgency = as_i64(v).unwrap_or(1).clamp(0, 2) as u8,
            "image-data" | "image_data" => n.image = as_image(v),
            "icon_data" if n.image.is_none() => n.image = as_image(v),
            "image-path" | "image_path" => n.image_path = as_str(v).filter(|s| !s.is_empty()),
            "desktop-entry" => n.desktop_entry = as_str(v).filter(|s| !s.is_empty()),
            "value" => n.progress = as_i64(v).map(|x| x.clamp(0, 100) as i32),
            "resident" => n.resident = as_bool(v).unwrap_or(false),
            "transient" => n.transient = as_bool(v).unwrap_or(false),
            _ => {}
        }
    }
    // image-data ima prednost nad icon_data (stariji naziv)
    if let Some(v) = hints.get("image-data").or_else(|| hints.get("image_data")) {
        if let Some(img) = as_image(v) { n.image = Some(img); }
    }
}

/// Slika iz image-data → cairo (premultiplied ARGB32).
pub fn image_surface(img: &Image) -> Option<cairo::ImageSurface> {
    let mut surf = cairo::ImageSurface::create(cairo::Format::ARgb32, img.width, img.height).ok()?;
    let stride = surf.stride() as usize;
    {
        let mut data = surf.data().ok()?;
        for y in 0..img.height as usize {
            for x in 0..img.width as usize {
                let i = y * img.rowstride as usize + x * img.channels as usize;
                let (r, g, b) = (img.data[i] as u32, img.data[i + 1] as u32, img.data[i + 2] as u32);
                let a = if img.channels == 4 && img.has_alpha { img.data[i + 3] as u32 } else { 255 };
                let o = y * stride + x * 4;
                let px = (a << 24) | ((r * a / 255) << 16) | ((g * a / 255) << 8) | (b * a / 255);
                data[o..o + 4].copy_from_slice(&px.to_ne_bytes());
            }
        }
    }
    surf.mark_dirty();
    Some(surf)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Area {
    pub fn intersect(&self, o: &Area) -> Option<Area> {
        let x0 = self.x.max(o.x);
        let y0 = self.y.max(o.y);
        let x1 = (self.x + self.w).min(o.x + o.w);
        let y1 = (self.y + self.h).min(o.y + o.h);
        (x1 > x0 && y1 > y0).then_some(Area { x: x0, y: y0, w: x1 - x0, h: y1 - y0 })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Corner {
    TopRight,
    TopLeft,
    BottomRight,
    BottomLeft,
}

impl Corner {
    pub fn parse(s: &str) -> Corner {
        match s.trim().to_ascii_lowercase().replace('_', "-").as_str() {
            "top-left" => Corner::TopLeft,
            "bottom-right" => Corner::BottomRight,
            "bottom-left" => Corner::BottomLeft,
            "top-right" => Corner::TopRight,
            _ => Corner::BottomRight,          // podrazumevano: dole desno, iznad panela
        }
    }
}

/// razmak od bočne ivice ekrana
pub const MARGIN: i32 = 12;
/// razmak od panela (ivica radne površine): kartica iskače tik iznad/ispod njega
pub const EDGE: i32 = 8;
pub const GAP: i32 = 8;

/// Pozicije kartica (najnovija najbliže uglu). Vraća (x, y) za svaku visinu; kartice koje ne
/// stanu u radnu površinu dobijaju None (čekaju u redu).
pub fn stack(area: Area, corner: Corner, width: i32, heights: &[i32]) -> Vec<Option<(i32, i32)>> {
    let x = match corner {
        Corner::TopRight | Corner::BottomRight => area.x + area.w - MARGIN - width,
        _ => area.x + MARGIN,
    };
    let mut used = EDGE;
    heights.iter().map(|&h| {
        if used + h + EDGE > area.h && used > EDGE {
            used = i32::MAX / 2;               // sve dalje ne staje
            return None;
        }
        let y = match corner {
            Corner::TopRight | Corner::TopLeft => area.y + used,
            _ => area.y + area.h - used - h,
        };
        used += h + GAP;
        Some((x, y))
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use zbus::zvariant::{Array, StructureBuilder};

    #[test]
    fn actions_pair_up() {
        let a = pair_actions(&["default".into(), "Otvori".into(), "reply".into(), "Odgovori".into(), "visak".into()]);
        assert_eq!(a, vec![("default".to_string(), "Otvori".to_string()), ("reply".to_string(), "Odgovori".to_string())]);
        let n = Note { actions: a, ..Default::default() };
        assert!(n.has_default_action());
        assert_eq!(n.buttons().len(), 1);
    }

    #[test]
    fn timeouts_follow_spec() {
        let n = Note { expire: -1, urgency: 1, ..Default::default() };
        assert_eq!(n.timeout(6), Some(Duration::from_secs(6)));
        assert_eq!(Note { expire: 0, ..n.clone() }.timeout(6), None);
        assert_eq!(Note { expire: 2500, ..n.clone() }.timeout(6), Some(Duration::from_millis(2500)));
        assert_eq!(Note { expire: 10, ..n.clone() }.timeout(6), Some(Duration::from_millis(1000)));   // prekratko
        assert_eq!(Note { urgency: 2, ..n.clone() }.timeout(6), None);                               // kritično
        assert_eq!(Note { urgency: 2, expire: 3000, ..n.clone() }.timeout(6), Some(Duration::from_secs(3)));
        assert_eq!(n.timeout(0), None);
        let with_actions = Note { actions: vec![("a".into(), "A".into())], ..n };
        assert_eq!(with_actions.timeout(6), Some(Duration::from_secs(10)));
    }

    #[test]
    fn hints_are_read() {
        let mut h: HashMap<String, OwnedValue> = HashMap::new();
        h.insert("urgency".into(), OwnedValue::from(2u8));
        h.insert("value".into(), OwnedValue::from(140i32));
        h.insert("image-path".into(), Value::from("/tmp/x.png").try_into().unwrap());
        h.insert("transient".into(), OwnedValue::from(true));
        let pixels: Vec<u8> = vec![255, 0, 0, 128, 0, 255, 0, 255, 0, 0, 255, 255, 9, 9, 9, 0];
        let img = StructureBuilder::new()
            .add_field(2i32).add_field(2i32).add_field(8i32).add_field(true).add_field(8i32).add_field(4i32)
            .append_field(Value::Array(Array::from(pixels)))
            .build().unwrap();
        h.insert("image-data".into(), Value::Structure(img).try_into().unwrap());
        let mut n = Note::default();
        apply_hints(&mut n, &h);
        assert_eq!(n.urgency, 2);
        assert_eq!(n.progress, Some(100));
        assert_eq!(n.image_path.as_deref(), Some("/tmp/x.png"));
        assert!(n.transient);
        let img = n.image.clone().expect("image-data");
        assert_eq!((img.width, img.height, img.channels), (2, 2, 4));
        let mut s = image_surface(&img).unwrap();
        let d = s.data().unwrap();
        let px = u32::from_ne_bytes([d[0], d[1], d[2], d[3]]);
        assert_eq!(px >> 24, 128);                       // alfa
        assert_eq!((px >> 16) & 0xff, 128);              // premultiplied crvena

        // neispravna slika (premalo bajtova) se odbacuje
        let bad = StructureBuilder::new()
            .add_field(50i32).add_field(50i32).add_field(200i32).add_field(true).add_field(8i32).add_field(4i32)
            .append_field(Value::Array(Array::from(vec![1u8, 2, 3])))
            .build().unwrap();
        let mut h2: HashMap<String, OwnedValue> = HashMap::new();
        h2.insert("image-data".into(), Value::Structure(bad).try_into().unwrap());
        let mut n2 = Note::default();
        apply_hints(&mut n2, &h2);
        assert!(n2.image.is_none());
    }

    #[test]
    fn stacking_from_corner() {
        let area = Area { x: 0, y: 32, w: 1920, h: 1048 };
        let p = stack(area, Corner::TopRight, 360, &[100, 80]);
        assert_eq!(p[0], Some((1920 - 12 - 360, 32 + 8)));
        assert_eq!(p[1], Some((1548, 32 + 8 + 100 + 8)));
        let p = stack(area, Corner::BottomLeft, 360, &[100]);
        assert_eq!(p[0], Some((12, 32 + 1048 - 8 - 100)));
        // panel dole (radna površina do 1040): najnovije tik iznad panela, starije iznad njega
        let p = stack(Area { x: 0, y: 0, w: 1920, h: 1040 }, Corner::BottomRight, 360, &[90, 120]);
        assert_eq!(p[0], Some((1548, 1040 - 8 - 90)));
        assert_eq!(p[1], Some((1548, 1040 - 8 - 90 - 8 - 120)));
        // ne staje sve: ostatak čeka
        let p = stack(Area { x: 0, y: 0, w: 800, h: 300 }, Corner::TopRight, 360, &[120, 120, 120]);
        assert!(p[0].is_some() && p[1].is_some() && p[2].is_none());
        // jedna previsoka kartica se ipak prikaže
        assert!(stack(Area { x: 0, y: 0, w: 800, h: 100 }, Corner::TopRight, 360, &[400])[0].is_some());
        assert_eq!(Corner::parse("bottom_left"), Corner::BottomLeft);
        assert_eq!(Corner::parse("??"), Corner::BottomRight);
        assert_eq!(Corner::parse("top-right"), Corner::TopRight);
        assert_eq!(Area { x: 0, y: 0, w: 10, h: 10 }.intersect(&Area { x: 20, y: 0, w: 5, h: 5 }), None);
    }
}
