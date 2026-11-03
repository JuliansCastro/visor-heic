//! Operaciones de píxeles para mostrar fotos con GDI (BGRA de 32 bits).

use rayon::prelude::*;

/// RGB → BGRA opaco, el formato que entienden las DIB de 32 bits.
pub fn rgb_to_bgra(rgb: &[u8]) -> Vec<u8> {
    let mut out = vec![0u8; rgb.len() / 3 * 4];
    out.par_chunks_mut(4 * 4096).zip(rgb.par_chunks(3 * 4096)).for_each(|(o, i)| {
        for (d, s) in o.chunks_exact_mut(4).zip(i.chunks_exact(3)) {
            d.copy_from_slice(&[s[2], s[1], s[0], 255]);
        }
    });
    out
}

/// Reduce a la mitad promediando bloques de 2×2 (BGRA).
pub fn half_bgra(src: &[u8], w: u32, h: u32) -> (Vec<u8>, u32, u32) {
    let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
    let (w, nw_us) = (w as usize, nw as usize);
    let mut out = vec![0u8; nw_us * nh as usize * 4];
    out.par_chunks_mut(nw_us * 4).enumerate().for_each(|(y, row)| {
        let y0 = (2 * y).min(h as usize - 1);
        let y1 = (2 * y + 1).min(h as usize - 1);
        for x in 0..nw_us {
            let x0 = (2 * x).min(w - 1);
            let x1 = (2 * x + 1).min(w - 1);
            for c in 0..4 {
                let s = src[(y0 * w + x0) * 4 + c] as u32
                    + src[(y0 * w + x1) * 4 + c] as u32
                    + src[(y1 * w + x0) * 4 + c] as u32
                    + src[(y1 * w + x1) * 4 + c] as u32;
                row[x * 4 + c] = ((s + 2) / 4) as u8;
            }
        }
    });
    (out, nw, nh)
}

/// Redimensiona BGRA para que el lado mayor mida `max` píxeles, sin ampliar.
pub fn fit_bgra(src: Vec<u8>, w: u32, h: u32, max: u32) -> (Vec<u8>, u32, u32) {
    let scale = (max as f64 / w.max(h) as f64).min(1.0);
    let (tw, th) = (((w as f64 * scale).round() as u32).max(1), ((h as f64 * scale).round() as u32).max(1));
    let (mut buf, mut cw, mut ch) = (src, w, h);
    while cw / 2 >= tw && ch / 2 >= th {
        (buf, cw, ch) = half_bgra(&buf, cw, ch);
    }
    if (cw, ch) == (tw, th) {
        return (buf, cw, ch);
    }
    (bilinear_bgra(&buf, cw, ch, tw, th), tw, th)
}

fn bilinear_bgra(src: &[u8], w: u32, h: u32, nw: u32, nh: u32) -> Vec<u8> {
    let (w, h) = (w as usize, h as usize);
    let mut out = vec![0u8; nw as usize * nh as usize * 4];
    let sx = w as f32 / nw as f32;
    let sy = h as f32 / nh as f32;
    out.par_chunks_mut(nw as usize * 4).enumerate().for_each(|(y, row)| {
        let fy = ((y as f32 + 0.5) * sy - 0.5).clamp(0.0, (h - 1) as f32);
        let (y0, ty) = (fy as usize, fy.fract());
        let y1 = (y0 + 1).min(h - 1);
        for x in 0..nw as usize {
            let fx = ((x as f32 + 0.5) * sx - 0.5).clamp(0.0, (w - 1) as f32);
            let (x0, tx) = (fx as usize, fx.fract());
            let x1 = (x0 + 1).min(w - 1);
            for c in 0..4 {
                let p = |xx: usize, yy: usize| src[(yy * w + xx) * 4 + c] as f32;
                let top = p(x0, y0) + (p(x1, y0) - p(x0, y0)) * tx;
                let bot = p(x0, y1) + (p(x1, y1) - p(x0, y1)) * tx;
                row[x * 4 + c] = (top + (bot - top) * ty + 0.5) as u8;
            }
        }
    });
    out
}
