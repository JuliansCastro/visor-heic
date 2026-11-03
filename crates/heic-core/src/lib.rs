//! Núcleo compartido por el visor y el proveedor de miniaturas: decodifica
//! HEIC/HEIF (Rust puro, sin el códec HEVC de Windows), normaliza el color a
//! sRGB y exporta a JPG conservando los metadatos EXIF.

mod color;
mod exif;
pub mod resize;

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;

/// Extensiones que el visor reconoce como HEIF.
pub const EXTENSIONS: &[&str] = &["heic", "heif", "hif"];

/// Una foto decodificada, lista para mostrarse: sRGB, 8 bits, orientación aplicada.
pub struct Photo {
    pub width: u32,
    pub height: u32,
    /// RGB intercalado, `width * 3` bytes por fila.
    pub rgb: Vec<u8>,
    /// Bloque TIFF del EXIF original, con la orientación ya normalizada a 1.
    pub exif: Option<Vec<u8>>,
}

pub fn is_heif_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| EXTENSIONS.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

pub fn decode_file(path: &Path) -> Result<Photo, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("No se pudo leer el archivo: {e}"))?;
    decode_bytes(&bytes)
}

/// Ancho y alto de la foto sin decodificar los píxeles.
pub fn dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    heic_rs::probe(bytes).ok().map(|i| (i.width, i.height))
}

pub fn decode_bytes(bytes: &[u8]) -> Result<Photo, String> {
    // Los decodificadores prometen no entrar en pánico, pero el proveedor de
    // miniaturas vive dentro de un proceso de Windows: mejor no arriesgar.
    catch_unwind(AssertUnwindSafe(|| decode_inner(bytes)))
        .unwrap_or_else(|_| Err("El decodificador falló de forma inesperada".into()))
}

fn decode_inner(bytes: &[u8]) -> Result<Photo, String> {
    let (icc, exif) = container_metadata(bytes);

    let opts = heic_rs::DecodeOptions::default().with_layout(heic_rs::PixelLayout::Rgb8);
    let (width, height, mut rgb) = match heic_rs::decode(bytes, &opts) {
        Ok(img) => (img.width, img.height, img.data),
        Err(primary) => {
            let img = heif_oxide::decode_bytes(bytes)
                .map_err(|e| format!("Formato no soportado: {primary} / {e}"))?;
            let rgba = img.to_rgba8();
            let rgb = rgba.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
            (img.width, img.height, rgb)
        }
    };

    if let Some(icc) = icc {
        color::to_srgb_in_place(&mut rgb, width as usize, &icc);
    }

    Ok(Photo {
        width,
        height,
        rgb,
        exif: exif.map(|mut e| {
            exif::reset_orientation(&mut e);
            e
        }),
    })
}

/// Perfil ICC y EXIF del elemento principal, si el contenedor los trae.
fn container_metadata(bytes: &[u8]) -> (Option<Vec<u8>>, Option<Vec<u8>>) {
    let Ok(ctx) = heic_rs::context::Context::open(bytes) else {
        return (None, None);
    };
    let primary = ctx.meta.primary;
    let icc = ctx.props(primary).ok().and_then(|p| p.icc.map(<[u8]>::to_vec));
    let exif = ctx.exif(primary).ok().flatten().map(<[u8]>::to_vec);
    (icc, exif)
}

/// Guarda la foto como JPG (calidad 1-100), con el EXIF original.
pub fn save_jpeg(photo: &Photo, path: &Path, quality: u8) -> Result<(), String> {
    if photo.width > u16::MAX as u32 || photo.height > u16::MAX as u32 {
        return Err("La imagen es demasiado grande para JPG".into());
    }
    let mut out = Vec::with_capacity(photo.rgb.len() / 6);
    let mut enc = jpeg_encoder::Encoder::new(&mut out, quality);
    enc.set_optimized_huffman_tables(true);
    if let Some(exif) = &photo.exif {
        // Un EXIF que no cabe en un segmento APP1 se omite en vez de fallar.
        let _ = enc.add_exif_metadata(exif);
    }
    enc.encode(&photo.rgb, photo.width as u16, photo.height as u16, jpeg_encoder::ColorType::Rgb)
        .map_err(|e| format!("No se pudo codificar el JPG: {e}"))?;

    // Escribir a un temporal y renombrar evita dejar JPG a medias.
    let tmp = path.with_extension("jpg.tmp");
    std::fs::write(&tmp, &out).map_err(|e| format!("No se pudo escribir {}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("No se pudo guardar {}: {e}", path.display())
    })
}
