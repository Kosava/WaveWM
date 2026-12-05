// crates/wm-lock/src/blur.rs

//! Zamućenje pozadine: box blur (3 prolaza ≈ Gauss) na umanjenoj slici ekrana.

/// Zamuti ARGB32 sliku na mjestu. `stride` u bajtovima, `r` poluprečnik u pikselima.
pub fn box_blur(data: &mut [u8], w: usize, h: usize, stride: usize, r: usize, passes: usize) {
    if r == 0 || w == 0 || h == 0 || data.len() < (h - 1) * stride + w * 4 {
        return;
    }
    let mut tmp = vec![0u8; data.len()];
    for _ in 0..passes {
        for y in 0..h {
            blur_1d(&data[y * stride..], &mut tmp[y * stride..], w, 4, r);
        }
        for x in 0..w {
            blur_1d(&tmp[x * 4..], &mut data[x * 4..], h, stride, r);
        }
    }
}

/// Klizni prosjek preko `n` piksela razmaknutih `step` bajtova (ivice se ponavljaju).
fn blur_1d(src: &[u8], dst: &mut [u8], n: usize, step: usize, r: usize) {
    let div = (2 * r + 1) as u32;
    let last = n as isize - 1;
    for c in 0..4 {
        let get = |i: isize| src[i.clamp(0, last) as usize * step + c] as u32;
        let mut sum: u32 = (-(r as isize)..=r as isize).map(get).sum();
        for i in 0..n {
            dst[i * step + c] = ((sum + div / 2) / div) as u8;
            sum += get(i as isize + r as isize + 1);
            sum -= get(i as isize - r as isize);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uniform_stays_uniform_and_point_spreads() {
        let (w, h, stride) = (9usize, 7usize, 40usize);
        let mut d = vec![0u8; stride * h];
        for y in 0..h { for x in 0..w { d[y * stride + x * 4..y * stride + x * 4 + 4].copy_from_slice(&[50, 60, 70, 255]); } }
        box_blur(&mut d, w, h, stride, 2, 3);
        for y in 0..h { for x in 0..w { assert_eq!(&d[y * stride + x * 4..y * stride + x * 4 + 4], &[50, 60, 70, 255]); } }

        let mut d = vec![0u8; stride * h];
        d[3 * stride + 4 * 4] = 250;                       // jedna svijetla tačka u sredini
        box_blur(&mut d, w, h, stride, 1, 1);
        assert!(d[3 * stride + 4 * 4] < 250);
        assert!(d[3 * stride + 3 * 4] > 0 && d[2 * stride + 4 * 4] > 0);
        assert_eq!(d[0], 0);                               // daleki ugao netaknut
        box_blur(&mut d, 0, 0, stride, 1, 1);              // prazna slika: ništa
    }
}
