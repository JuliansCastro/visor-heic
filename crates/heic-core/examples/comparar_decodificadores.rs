//! Prototipo con el que se eligió el decodificador: decodifica las fotos HEIC de
//! una carpeta con heic-rs y con heif-oxide, mide cada uno y guarda una versión
//! reducida de las dos primeras para compararlas a ojo.
//!
//!   cargo run --release -p heic-core --example comparar_decodificadores -- <carpeta> <salida> [n]

use std::path::{Path, PathBuf};
use std::time::Instant;

fn downscale_rgb(src: &[u8], w: u32, h: u32, ch: usize, max: u32) -> (Vec<u8>, u32, u32) {
    let f = w.max(h).div_ceil(max).max(1);
    let (nw, nh) = (w / f, h / f);
    let mut out = vec![0u8; (nw * nh * 3) as usize];
    for y in 0..nh {
        for x in 0..nw {
            let mut acc = [0u32; 3];
            for dy in 0..f {
                for dx in 0..f {
                    let i = (((y * f + dy) * w + (x * f + dx)) as usize) * ch;
                    for c in 0..3 {
                        acc[c] += src[i + c] as u32;
                    }
                }
            }
            let o = ((y * nw + x) * 3) as usize;
            for c in 0..3 {
                out[o + c] = (acc[c] / (f * f)) as u8;
            }
        }
    }
    (out, nw, nh)
}

fn save_jpg(path: &Path, rgb: &[u8], w: u32, h: u32) {
    let enc = jpeg_encoder::Encoder::new_file(path, 90).unwrap();
    enc.encode(rgb, w as u16, h as u16, jpeg_encoder::ColorType::Rgb).unwrap();
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("uso: comparar_decodificadores <carpeta con .heic> <carpeta de salida> [cantidad]");
        std::process::exit(2);
    }
    let dir = PathBuf::from(&args[1]);
    let out = PathBuf::from(&args[2]);
    let limit: usize = args.get(3).map(|s| s.parse().unwrap()).unwrap_or(usize::MAX);
    std::fs::create_dir_all(&out).unwrap();
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("heic")))
        .collect();
    files.sort();
    let (mut ok_a, mut ok_b, mut t_a, mut t_b) = (0, 0, 0f64, 0f64);
    for (n, p) in files.iter().take(limit).enumerate() {
        let name = p.file_name().unwrap().to_string_lossy().to_string();
        let bytes = std::fs::read(p).unwrap();
        if n == 0 {
            match heic_rs::probe(&bytes) {
                Ok(i) => println!("probe {name}: {}x{} depth={} chroma={:?} rot={} mirror={:?} grid={:?} exif={} icc={}",
                    i.width, i.height, i.bit_depth, i.chroma, i.rotation.degrees(), i.mirror, i.grid.map(|g| (g.rows, g.columns, g.tile_width)), i.has_exif, i.has_icc),
                Err(e) => println!("probe {name}: ERR {e}"),
            }
        }

        let t = Instant::now();
        let a = heic_rs::decode(&bytes, &heic_rs::DecodeOptions::default().with_layout(heic_rs::PixelLayout::Rgb8));
        let da = t.elapsed().as_secs_f64();
        let t = Instant::now();
        let b = std::panic::catch_unwind(|| heif_oxide::decode_bytes(&bytes));
        let db = t.elapsed().as_secs_f64();

        let sa = match &a {
            Ok(img) => { ok_a += 1; t_a += da; format!("{}x{} {:.2}s", img.width, img.height, da) }
            Err(e) => format!("ERR {e}"),
        };
        let sb = match &b {
            Ok(Ok(img)) => { ok_b += 1; t_b += db; format!("{}x{} ch={} bd={} {:.2}s", img.width, img.height, img.channels(), img.bit_depth(), db) }
            Ok(Err(e)) => format!("ERR {e}"),
            Err(_) => "PANIC".into(),
        };
        println!("{name:16} heic-rs: {sa:28} heif-oxide: {sb}");

        if n < 2 {
            if let Ok(img) = &a {
                let (s, w, h) = downscale_rgb(&img.data, img.width, img.height, 3, 1000);
                save_jpg(&out.join(format!("{name}.heic-rs.jpg")), &s, w, h);
            }
            if let Ok(Ok(img)) = &b {
                let rgba = img.to_rgba8();
                let (s, w, h) = downscale_rgb(&rgba, img.width, img.height, 4, 1000);
                save_jpg(&out.join(format!("{name}.heif-oxide.jpg")), &s, w, h);
            }
        }
    }
    println!("RESUMEN heic-rs ok={ok_a} t={t_a:.1}s | heif-oxide ok={ok_b} t={t_b:.1}s");
}
