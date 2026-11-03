//! Ajustes mínimos sobre el bloque TIFF del EXIF.

/// Pone la etiqueta Orientation (0x0112) del IFD0 en 1.
///
/// Los píxeles ya salen del decodificador con la rotación aplicada; si el JPG
/// conservara la orientación original del iPhone, los visores la girarían dos veces.
pub fn reset_orientation(tiff: &mut [u8]) {
    let little = match tiff.get(0..2) {
        Some(b"II") => true,
        Some(b"MM") => false,
        _ => return,
    };
    let u16_at = |t: &[u8], o: usize| {
        t.get(o..o + 2).map(|b| if little { u16::from_le_bytes([b[0], b[1]]) } else { u16::from_be_bytes([b[0], b[1]]) })
    };
    let u32_at = |t: &[u8], o: usize| {
        t.get(o..o + 4).map(|b| {
            let a = [b[0], b[1], b[2], b[3]];
            if little { u32::from_le_bytes(a) } else { u32::from_be_bytes(a) }
        })
    };
    let Some(ifd) = u32_at(tiff, 4).map(|v| v as usize) else { return };
    let Some(count) = u16_at(tiff, ifd) else { return };
    for i in 0..count as usize {
        let entry = ifd + 2 + i * 12;
        if u16_at(tiff, entry) == Some(0x0112) && u16_at(tiff, entry + 2) == Some(3) {
            let one = if little { 1u16.to_le_bytes() } else { 1u16.to_be_bytes() };
            if let Some(v) = tiff.get_mut(entry + 8..entry + 10) {
                v.copy_from_slice(&one);
            }
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn resets_little_endian_orientation() {
        // Cabecera II, IFD0 en 8, una entrada: Orientation SHORT = 6.
        let mut t = vec![b'I', b'I', 42, 0, 8, 0, 0, 0, 1, 0, 0x12, 0x01, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0, 0, 0, 0, 0];
        super::reset_orientation(&mut t);
        assert_eq!(&t[18..20], &[1, 0]);
    }
}
