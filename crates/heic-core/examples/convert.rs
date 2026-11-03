//! Convierte HEIC a JPG desde la terminal: `convert <entrada.heic> <salida.jpg>`.

use std::path::Path;
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (Some(input), Some(output)) = (args.get(1), args.get(2)) else {
        eprintln!("uso: convert <entrada.heic> <salida.jpg>");
        std::process::exit(2);
    };
    let t = Instant::now();
    let photo = heic_core::decode_file(Path::new(input)).unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(1);
    });
    let decoded = t.elapsed();
    heic_core::save_jpeg(&photo, Path::new(output), 92).unwrap();
    println!(
        "{}x{} exif={} bytes | decodificar {:.2}s, total {:.2}s",
        photo.width,
        photo.height,
        photo.exif.as_ref().map_or(0, Vec::len),
        decoded.as_secs_f64(),
        t.elapsed().as_secs_f64()
    );
}
