//! Incrusta recursos en un ejecutable o DLL ya compilado con la API
//! UpdateResource de Windows. La toolchain GNU de Rust no trae compilador de
//! recursos, y así no hace falta instalar Visual Studio.
//!
//!   winres <archivo.exe|dll> <versión> <descripción> [--app] [--ico salida.ico]
//!
//! `--app` añade además el ícono y el manifiesto (DPI por monitor, estilos
//! visuales modernos, sin elevación).

use std::path::Path;

use windows_sys::Win32::System::LibraryLoader::{BeginUpdateResourceW, EndUpdateResourceW, UpdateResourceW};

const RT_ICON: u16 = 3;
const RT_GROUP_ICON: u16 = 14;
const RT_VERSION: u16 = 16;
const RT_MANIFEST: u16 = 24;
const ICON_SIZES: [u32; 7] = [16, 20, 24, 32, 48, 64, 256];

const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity type="win32" name="VisorHEIC" version="1.0.0.0"/>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security><requestedPrivileges><requestedExecutionLevel level="asInvoker" uiAccess="false"/></requestedPrivileges></security>
  </trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application><supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/></application>
  </compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
      <activeCodePage xmlns="http://schemas.microsoft.com/SMI/2019/WindowsSettings">UTF-8</activeCodePage>
    </windowsSettings>
  </application>
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
    </dependentAssembly>
  </dependency>
</assembly>
"#;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("uso: winres <archivo> <versión x.y.z> <descripción> [--app] [--ico salida.ico]");
        std::process::exit(2);
    }
    let (target, version, description) = (&args[1], &args[2], &args[3]);
    let app = args.iter().any(|a| a == "--app");
    let ico_out = args.iter().position(|a| a == "--ico").and_then(|i| args.get(i + 1));

    let icons: Vec<(u32, Vec<u8>)> = ICON_SIZES.iter().map(|&s| (s, icon_image(s))).collect();
    if let Some(out) = ico_out {
        std::fs::write(out, ico_file(&icons)).expect("no se pudo escribir el .ico");
    }

    let mut res = Resources::open(Path::new(target));
    res.put(RT_VERSION, 1, &version_info(version, description, app));
    if app {
        for (i, (_, img)) in icons.iter().enumerate() {
            res.put(RT_ICON, i as u16 + 1, img);
        }
        res.put(RT_GROUP_ICON, 1, &group_icon(&icons));
        res.put(RT_MANIFEST, 1, MANIFEST.as_bytes());
    }
    res.commit();
    println!("recursos incrustados en {target}");
}

struct Resources(windows_sys::Win32::Foundation::HANDLE);

impl Resources {
    fn open(path: &Path) -> Resources {
        let w: Vec<u16> = path.as_os_str().to_string_lossy().encode_utf16().chain(Some(0)).collect();
        let h = unsafe { BeginUpdateResourceW(w.as_ptr(), 0) };
        assert!(!h.is_null(), "BeginUpdateResource falló: {}", std::io::Error::last_os_error());
        Resources(h)
    }

    fn put(&mut self, kind: u16, id: u16, data: &[u8]) {
        let ok = unsafe { UpdateResourceW(self.0, kind as usize as _, id as usize as _, 0, data.as_ptr().cast(), data.len() as u32) };
        assert!(ok != 0, "UpdateResource falló: {}", std::io::Error::last_os_error());
    }

    fn commit(self) {
        let ok = unsafe { EndUpdateResourceW(self.0, 0) };
        assert!(ok != 0, "EndUpdateResource falló: {}", std::io::Error::last_os_error());
    }
}

// ---------- Ícono ----------

/// Dibuja el ícono (BGRA, de arriba hacia abajo) con supermuestreo 4×4.
fn render(size: u32) -> Vec<u8> {
    const SS: u32 = 4;
    let mut out = vec![0u8; (size * size * 4) as usize];
    for py in 0..size {
        for px in 0..size {
            let mut acc = [0f32; 4]; // premultiplicado
            for sy in 0..SS {
                for sx in 0..SS {
                    let x = (px as f32 + (sx as f32 + 0.5) / SS as f32) / size as f32;
                    let y = (py as f32 + (sy as f32 + 0.5) / SS as f32) / size as f32;
                    if let Some([r, g, b]) = shade(x, y) {
                        acc[0] += r;
                        acc[1] += g;
                        acc[2] += b;
                        acc[3] += 1.0;
                    }
                }
            }
            let n = (SS * SS) as f32;
            let a = acc[3] / n;
            let i = ((py * size + px) * 4) as usize;
            if a > 0.0 {
                out[i] = (acc[2] / acc[3] * 255.0).round() as u8;
                out[i + 1] = (acc[1] / acc[3] * 255.0).round() as u8;
                out[i + 2] = (acc[0] / acc[3] * 255.0).round() as u8;
            }
            out[i + 3] = (a * 255.0).round() as u8;
        }
    }
    out
}

/// Color en (x, y) ∈ [0,1]²: cuadro redondeado azul→turquesa con montañas y sol.
fn shade(x: f32, y: f32) -> Option<[f32; 3]> {
    let (m, r) = (0.06, 0.2);
    let (cx, cy) = (x.clamp(m + r, 1.0 - m - r), y.clamp(m + r, 1.0 - m - r));
    if x < m || x > 1.0 - m || y < m || y > 1.0 - m || (x - cx).hypot(y - cy) > r {
        return None;
    }
    let t = ((x + y) / 2.0).clamp(0.0, 1.0);
    let mix = |a: [f32; 3], b: [f32; 3], t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
    let bg = mix([0.10, 0.42, 0.98], [0.0, 0.72, 0.66], t);

    if (x - 0.68).hypot(y - 0.33) < 0.105 {
        return Some([1.0, 0.82, 0.29]);
    }
    let in_tri = |a: (f32, f32), b: (f32, f32), c: (f32, f32)| {
        let s = |p: (f32, f32), q: (f32, f32)| (x - q.0) * (p.1 - q.1) - (p.0 - q.0) * (y - q.1);
        let (d1, d2, d3) = (s(a, b), s(b, c), s(c, a));
        !((d1 < 0.0 || d2 < 0.0 || d3 < 0.0) && (d1 > 0.0 || d2 > 0.0 || d3 > 0.0))
    };
    if in_tri((0.14, 0.80), (0.43, 0.40), (0.72, 0.80)) {
        return Some([1.0, 1.0, 1.0]);
    }
    if in_tri((0.50, 0.80), (0.68, 0.54), (0.87, 0.80)) {
        return Some(mix(bg, [1.0, 1.0, 1.0], 0.78));
    }
    Some(bg)
}

/// Imagen de ícono en formato DIB: cabecera, BGRA de abajo hacia arriba y máscara AND.
fn icon_image(size: u32) -> Vec<u8> {
    let px = render(size);
    let mask_stride = (size.div_ceil(32) * 4) as usize;
    let mut out = Vec::new();
    for v in [40u32, size, size * 2] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(&[0u8; 24]);
    for row in (0..size as usize).rev() {
        out.extend_from_slice(&px[row * size as usize * 4..][..size as usize * 4]);
    }
    out.resize(out.len() + mask_stride * size as usize, 0);
    out
}

fn dir_entry(size: u32, len: usize) -> Vec<u8> {
    let s = if size >= 256 { 0 } else { size as u8 };
    let mut e = vec![s, s, 0, 0];
    e.extend_from_slice(&1u16.to_le_bytes());
    e.extend_from_slice(&32u16.to_le_bytes());
    e.extend_from_slice(&(len as u32).to_le_bytes());
    e
}

fn group_icon(icons: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let mut out = vec![0, 0, 1, 0];
    out.extend_from_slice(&(icons.len() as u16).to_le_bytes());
    for (i, (size, img)) in icons.iter().enumerate() {
        out.extend(dir_entry(*size, img.len()));
        out.extend_from_slice(&(i as u16 + 1).to_le_bytes());
    }
    out
}

fn ico_file(icons: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let mut out = vec![0, 0, 1, 0];
    out.extend_from_slice(&(icons.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * icons.len();
    for (size, img) in icons {
        out.extend(dir_entry(*size, img.len()));
        out.extend_from_slice(&(offset as u32).to_le_bytes());
        offset += img.len();
    }
    for (_, img) in icons {
        out.extend_from_slice(img);
    }
    out
}

// ---------- Información de versión ----------

fn utf16z(s: &str) -> Vec<u8> {
    s.encode_utf16().chain(Some(0)).flat_map(u16::to_le_bytes).collect()
}

fn pad4(v: &mut Vec<u8>) {
    while v.len() % 4 != 0 {
        v.push(0);
    }
}

/// Un nodo de VS_VERSIONINFO: wLength, wValueLength, wType, clave, valor, hijos.
fn node(key: &str, value: &[u8], value_len: u16, text: bool, children: &[Vec<u8>]) -> Vec<u8> {
    let mut out = vec![0, 0];
    out.extend_from_slice(&value_len.to_le_bytes());
    out.extend_from_slice(&(text as u16).to_le_bytes());
    out.extend(utf16z(key));
    pad4(&mut out);
    out.extend_from_slice(value);
    for child in children {
        pad4(&mut out);
        out.extend_from_slice(child);
    }
    let len = out.len() as u16;
    out[..2].copy_from_slice(&len.to_le_bytes());
    out
}

fn version_info(version: &str, description: &str, app: bool) -> Vec<u8> {
    let parts: Vec<u32> = version.split('.').map(|p| p.parse().unwrap_or(0)).chain([0; 4]).take(4).collect();
    let (ms, ls) = (parts[0] << 16 | parts[1], parts[2] << 16 | parts[3]);
    let mut fixed = Vec::new();
    for v in [0xFEEF04BDu32, 0x0001_0000, ms, ls, ms, ls, 0x3F, 0, 0x0004_0004, if app { 1 } else { 2 }, 0, 0, 0] {
        fixed.extend_from_slice(&v.to_le_bytes());
    }
    let string = |k: &str, v: &str| {
        let value = utf16z(v);
        node(k, &value, (value.len() / 2) as u16, true, &[])
    };
    let strings = [
        string("CompanyName", "Visor HEIC"),
        string("FileDescription", description),
        string("FileVersion", version),
        string("ProductName", "Visor HEIC"),
        string("ProductVersion", version),
        string("LegalCopyright", "MIT OR Apache-2.0"),
    ];
    let table = node("040904B0", &[], 0, true, &strings);
    let string_info = node("StringFileInfo", &[], 0, true, &[table]);
    let translation = node("Translation", &0x04B0_0409u32.to_le_bytes(), 4, false, &[]);
    let var_info = node("VarFileInfo", &[], 0, true, &[translation]);
    node("VS_VERSION_INFO", &fixed, fixed.len() as u16, false, &[string_info, var_info])
}
