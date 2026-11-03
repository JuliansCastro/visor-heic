//! Utilidades Win32 compartidas.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const MB_ERROR: u32 = MB_OK | MB_ICONERROR;
pub const MB_INFO: u32 = MB_OK | MB_ICONINFORMATION;
pub const MB_ASK: u32 = MB_YESNO | MB_ICONQUESTION;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

pub fn wide_os(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(Some(0)).collect()
}

pub fn init_process() {
    // El manifiesto ya lo declara; esto cubre un ejecutable sin recursos.
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

/// Devuelve el botón pulsado (IDYES, IDOK…).
pub fn message_box(owner: Option<HWND>, text: &str, flags: u32) -> i32 {
    let (text, caption) = (wide(text), wide(crate::APP_NAME));
    unsafe { MessageBoxW(owner.unwrap_or(null_mut()), text.as_ptr(), caption.as_ptr(), flags | MB_SETFOREGROUND) }
}

pub fn shell_open(target: &OsStr, params: Option<&OsStr>) {
    let (verb, target) = (wide("open"), wide_os(target));
    let params = params.map(wide_os);
    unsafe {
        ShellExecuteW(
            null_mut(),
            verb.as_ptr(),
            target.as_ptr(),
            params.as_ref().map_or(null(), |p| p.as_ptr()),
            null(),
            SW_SHOWNORMAL,
        )
    };
}

/// Abre el Explorador con el archivo seleccionado.
pub fn reveal_in_explorer(path: &Path) {
    let mut arg = std::ffi::OsString::from("/select,\"");
    arg.push(path.as_os_str());
    arg.push("\"");
    shell_open(OsStr::new("explorer.exe"), Some(&arg));
}

/// Sección DIB de 32 bits de arriba hacia abajo, con acceso directo a los píxeles.
pub struct Dib {
    pub hbmp: HBITMAP,
    pub bits: *mut u8,
    pub width: u32,
    pub height: u32,
}

// Los objetos GDI pertenecen al proceso; el hilo que decodifica los crea y la
// ventana los usa.
unsafe impl Send for Dib {}

impl Dib {
    pub fn new(width: u32, height: u32) -> Option<Dib> {
        let bmi = BITMAPINFO {
            bmiHeader: bitmap_header(width as i32, -(height as i32), 32),
            bmiColors: [RGBQUAD { rgbBlue: 0, rgbGreen: 0, rgbRed: 0, rgbReserved: 0 }],
        };
        let mut bits = null_mut();
        let hbmp = unsafe { CreateDIBSection(null_mut(), &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0) };
        if hbmp.is_null() || bits.is_null() {
            return None;
        }
        Some(Dib { hbmp, bits: bits.cast(), width, height })
    }

    pub fn from_bgra(data: &[u8], width: u32, height: u32) -> Option<Dib> {
        let dib = Dib::new(width, height)?;
        dib.pixels_mut().copy_from_slice(&data[..dib.len()]);
        Some(dib)
    }

    pub fn len(&self) -> usize {
        self.width as usize * self.height as usize * 4
    }

    pub fn pixels(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.bits, self.len()) }
    }

    #[allow(clippy::mut_from_ref)]
    pub fn pixels_mut(&self) -> &mut [u8] {
        unsafe { std::slice::from_raw_parts_mut(self.bits, self.len()) }
    }
}

impl Drop for Dib {
    fn drop(&mut self) {
        unsafe { DeleteObject(self.hbmp) };
    }
}

pub fn bitmap_header(width: i32, height: i32, bits: u16) -> BITMAPINFOHEADER {
    BITMAPINFOHEADER {
        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: width,
        biHeight: height,
        biPlanes: 1,
        biBitCount: bits,
        biCompression: BI_RGB,
        biSizeImage: 0,
        biXPelsPerMeter: 0,
        biYPelsPerMeter: 0,
        biClrUsed: 0,
        biClrImportant: 0,
    }
}

pub const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    r as u32 | (g as u32) << 8 | (b as u32) << 16
}
