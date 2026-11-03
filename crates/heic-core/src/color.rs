//! Conversión de perfiles ICC matriz/TRC (Display P3 del iPhone) a sRGB.
//!
//! Los iPhone guardan las fotos en Display P3. Mostrar esos valores tal cual en
//! una pantalla sRGB apaga los colores, así que se pasan a luz lineal, se aplica
//! la matriz de primarios del perfil hacia sRGB y se vuelven a codificar.
//! Display P3 usa la misma curva de transferencia que sRGB.

use rayon::prelude::*;

/// Colorantes de sRGB adaptados a D50 (los que trae el perfil sRGB estándar).
const SRGB_D50: [[f64; 3]; 3] = [
    [0.4360747, 0.3850649, 0.1430804],
    [0.2225045, 0.7168786, 0.0606169],
    [0.0139322, 0.0971045, 0.7141733],
];

const ENCODE_LUT_SIZE: usize = 16384;

pub fn to_srgb_in_place(rgb: &mut [u8], width: usize, icc: &[u8]) {
    let Some(src) = colorants(icc) else { return };
    let m = mul(&invert(&SRGB_D50), &src);
    let identity = (0..3).all(|r| (0..3).all(|c| (m[r][c] - if r == c { 1.0 } else { 0.0 }).abs() < 0.002));
    if identity {
        return;
    }
    let m: [[f32; 3]; 3] = m.map(|row| row.map(|v| v as f32));

    let decode: Vec<f32> = (0..256).map(|v| srgb_to_linear(v as f32 / 255.0)).collect();
    let encode: Vec<u8> = (0..ENCODE_LUT_SIZE)
        .map(|i| (linear_to_srgb(i as f32 / (ENCODE_LUT_SIZE - 1) as f32) * 255.0).round() as u8)
        .collect();
    let to_index = |v: f32| (v.clamp(0.0, 1.0) * (ENCODE_LUT_SIZE - 1) as f32 + 0.5) as usize;

    rgb.par_chunks_mut(width * 3).for_each(|row| {
        for px in row.chunks_exact_mut(3) {
            let (r, g, b) = (decode[px[0] as usize], decode[px[1] as usize], decode[px[2] as usize]);
            px[0] = encode[to_index(m[0][0] * r + m[0][1] * g + m[0][2] * b)];
            px[1] = encode[to_index(m[1][0] * r + m[1][1] * g + m[1][2] * b)];
            px[2] = encode[to_index(m[2][0] * r + m[2][1] * g + m[2][2] * b)];
        }
    });
}

fn srgb_to_linear(v: f32) -> f32 {
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

fn linear_to_srgb(v: f32) -> f32 {
    if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
}

/// Matriz RGB→XYZ(D50) del perfil, a partir de las etiquetas rXYZ/gXYZ/bXYZ.
fn colorants(icc: &[u8]) -> Option<[[f64; 3]; 3]> {
    let be32 = |o: usize| icc.get(o..o + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]));
    // Solo perfiles RGB con PCS XYZ; los demás se dejan como vienen.
    if icc.get(16..20)? != b"RGB " || icc.get(20..24)? != b"XYZ " {
        return None;
    }
    let count = be32(128)? as usize;
    let mut cols = [None; 3];
    for i in 0..count.min(256) {
        let e = 132 + i * 12;
        let sig = icc.get(e..e + 4)?;
        let slot = match sig {
            b"rXYZ" => 0,
            b"gXYZ" => 1,
            b"bXYZ" => 2,
            _ => continue,
        };
        let off = be32(e + 4)? as usize;
        if icc.get(off..off + 4)? != b"XYZ " {
            return None;
        }
        let s15 = |o: usize| be32(o).map(|v| v as i32 as f64 / 65536.0);
        cols[slot] = Some([s15(off + 8)?, s15(off + 12)?, s15(off + 16)?]);
    }
    let [r, g, b] = [cols[0]?, cols[1]?, cols[2]?];
    Some([[r[0], g[0], b[0]], [r[1], g[1], b[1]], [r[2], g[2], b[2]]])
}

fn mul(a: &[[f64; 3]; 3], b: &[[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let mut out = [[0.0; 3]; 3];
    for r in 0..3 {
        for c in 0..3 {
            out[r][c] = (0..3).map(|k| a[r][k] * b[k][c]).sum();
        }
    }
    out
}

fn invert(m: &[[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let [[a, b, c], [d, e, f], [g, h, i]] = *m;
    let det = a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g);
    [
        [(e * i - f * h) / det, (c * h - b * i) / det, (b * f - c * e) / det],
        [(f * g - d * i) / det, (a * i - c * g) / det, (c * d - a * f) / det],
        [(d * h - e * g) / det, (b * g - a * h) / det, (a * e - b * d) / det],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inverse_roundtrip() {
        let p = mul(&invert(&SRGB_D50), &SRGB_D50);
        for r in 0..3 {
            for c in 0..3 {
                assert!((p[r][c] - if r == c { 1.0 } else { 0.0 }).abs() < 1e-9);
            }
        }
    }
}
