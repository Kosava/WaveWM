// crates/wm-ui/src/thumbs.rs

//! Sličice prozora za Alt+Tab (XComposite + RENDER).
//!
//! Okviri prozora se preusmjeravaju „automatski“ (server ih i dalje sam iscrtava na ekranu, ali
//! za svaki čuva sliku van ekrana). Sličica se pravi na serveru: RENDER skalira tu sliku u mali
//! pixmap, pa se preko mreže prenosi samo mala slika. Prozor koji nije prikazan (minimizovan,
//! drugi radni prostor) nema sliku, pa se pamti zadnja sličica napravljena dok je bio vidljiv.

use cairo::{Format, ImageSurface};
use x11rb::connection::Connection;
use x11rb::protocol::composite::{self, ConnectionExt as _};
use x11rb::protocol::render::{self, ConnectionExt as _, PictType};
use x11rb::protocol::xproto::*;

/// Ima li server Composite ≥ 0.2 (NameWindowPixmap).
pub fn available<C: Connection>(conn: &C) -> bool {
    conn.extension_information(composite::X11_EXTENSION_NAME).ok().flatten().is_some()
        && conn.composite_query_version(0, 4).ok().and_then(|c| c.reply().ok())
            .is_some_and(|v| v.major_version > 0 || v.minor_version >= 2)
}

/// Okvir se preusmjerava (automatski): od sada ima sliku koju možemo umanjiti.
pub fn redirect<C: Connection>(conn: &C, frame: Window) {
    let _ = conn.composite_redirect_window(frame, composite::Redirect::AUTOMATIC);
}

fn pictformat<C: Connection>(conn: &C, depth: u8, need_alpha: bool) -> Option<render::Pictformat> {
    let r = conn.render_query_pict_formats().ok()?.reply().ok()?;
    r.formats.iter()
        .find(|f| f.type_ == PictType::DIRECT && f.depth == depth
            && (!need_alpha || f.direct.alpha_mask != 0)
            && f.direct.red_mask == 0xff && f.direct.green_mask == 0xff && f.direct.blue_mask == 0xff)
        .map(|f| f.id)
}

/// Veličina sličice: stane u max_w × max_h, nikad veća od originala.
pub fn fit(w: u16, h: u16, max_w: u16, max_h: u16) -> (u16, u16, f64) {
    if w == 0 || h == 0 { return (1, 1, 1.0); }
    let s = (max_w as f64 / w as f64).min(max_h as f64 / h as f64).min(1.0);
    (((w as f64 * s).round() as u16).max(1), ((h as f64 * s).round() as u16).max(1), s)
}

/// Umanjena slika okvira prozora (sa titlebarom), ili None ako prozor nema sliku.
pub fn capture<C: Connection>(conn: &C, root: Window, frame: Window, max_w: u16, max_h: u16) -> Option<ImageSurface> {
    let g = conn.get_geometry(frame).ok()?.reply().ok()?;
    let (w, h) = (g.width + 2 * g.border_width, g.height + 2 * g.border_width);
    let pix = conn.generate_id().ok()?;
    conn.composite_name_window_pixmap(frame, pix).ok()?.check().ok()?;
    let out = scaled(conn, root, pix, g.depth, w, h, max_w, max_h, false);
    let _ = conn.free_pixmap(pix);
    out
}

/// Umanjena slika cijelog ekrana (svi prozori), npr. za zamućenu pozadinu zaključanog ekrana.
pub fn capture_screen<C: Connection>(conn: &C, screen: &Screen, max_w: u16, max_h: u16) -> Option<ImageSurface> {
    scaled(conn, screen.root, screen.root, screen.root_depth, screen.width_in_pixels, screen.height_in_pixels,
           max_w, max_h, true)
}

/// RENDER umanji `drawable` (w × h) na serveru, pa se prenese samo mala slika.
#[allow(clippy::too_many_arguments)]
fn scaled<C: Connection>(conn: &C, root: Window, drawable: Drawable, depth: u8, w: u16, h: u16,
                         max_w: u16, max_h: u16, inferiors: bool) -> Option<ImageSurface> {
    let (tw, th, s) = fit(w, h, max_w, max_h);
    let src_fmt = pictformat(conn, depth, false)?;
    let dst_fmt = pictformat(conn, 32, true)?;
    let ids: Option<(u32, u32, u32)> = (|| Some((conn.generate_id().ok()?, conn.generate_id().ok()?, conn.generate_id().ok()?)))();
    let (src, dpix, dst) = ids?;

    let result = (|| -> Option<ImageSurface> {
        let mut aux = render::CreatePictureAux::new();
        if inferiors { aux = aux.subwindowmode(SubwindowMode::INCLUDE_INFERIORS); }
        conn.render_create_picture(src, drawable, src_fmt, &aux).ok()?.check().ok()?;
        let one = |v: f64| (v * 65536.0).round() as i32;
        let inv = if s > 0.0 { 1.0 / s } else { 1.0 };
        let t = render::Transform {
            matrix11: one(inv), matrix12: 0, matrix13: 0,
            matrix21: 0, matrix22: one(inv), matrix23: 0,
            matrix31: 0, matrix32: 0, matrix33: one(1.0),
        };
        conn.render_set_picture_transform(src, t).ok()?;
        conn.render_set_picture_filter(src, b"good", &[]).ok()?;
        conn.create_pixmap(32, dpix, root, tw, th).ok()?;
        conn.render_create_picture(dst, dpix, dst_fmt, &render::CreatePictureAux::new()).ok()?;
        conn.render_composite(render::PictOp::SRC, src, x11rb::NONE, dst, 0, 0, 0, 0, 0, 0, tw, th).ok()?;
        let img = conn.get_image(ImageFormat::Z_PIXMAP, dpix, 0, 0, tw, th, !0).ok()?.reply().ok()?;
        let mut surf = ImageSurface::create(Format::ARgb32, tw as i32, th as i32).ok()?;
        let stride = surf.stride() as usize;
        {
            let mut data = surf.data().ok()?;
            let row = tw as usize * 4;
            for y in 0..th as usize {
                let from = &img.data.get(y * row..(y + 1) * row)?;
                data[y * stride..y * stride + row].copy_from_slice(from);
                if depth != 32 {
                    for x in 0..tw as usize { data[y * stride + x * 4 + 3] = 255; }   // bez alfe = neprovidno
                }
            }
        }
        surf.mark_dirty();
        Some(surf)
    })();

    let _ = conn.render_free_picture(src);
    let _ = conn.render_free_picture(dst);
    let _ = conn.free_pixmap(dpix);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_keeps_aspect_and_never_upscales() {
        assert_eq!(fit(1920, 1080, 240, 160).0, 240);
        assert_eq!(fit(1920, 1080, 240, 160).1, 135);
        assert_eq!(fit(100, 400, 240, 160), (40, 160, 0.4));
        assert_eq!(fit(100, 50, 240, 160), (100, 50, 1.0));
        assert_eq!(fit(0, 50, 240, 160), (1, 1, 1.0));
    }
}
