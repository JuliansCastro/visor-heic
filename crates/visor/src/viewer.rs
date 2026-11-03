//! La ventana del visor.
//!
//! El estado vive en un `RefCell` del hilo de la interfaz. Win32 reentra en el
//! procedimiento de ventana durante cuadros modales y algunos `SetWindowPos`,
//! así que esas llamadas se hacen siempre fuera del préstamo (ver `run_cmd`).

use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering as AtomicOrdering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Mutex;

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows_sys::Win32::System::Ole::CF_DIB;
use windows_sys::Win32::UI::Controls::Dialogs::*;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, HDROP};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::loader::{Loader, Prepared, WM_LOADED};
use crate::win::{self, rgb, wide, wide_os};
use crate::APP_NAME;

const WM_CONVERT_PROGRESS: u32 = WM_APP + 2;
const WM_CONVERT_DONE: u32 = WM_APP + 3;

const BACKGROUND: u32 = rgb(24, 24, 24);
const TEXT: u32 = rgb(230, 230, 230);
const TEXT_DIM: u32 = rgb(150, 150, 150);
const PILL: u32 = rgb(52, 52, 52);
const MAX_ZOOM: f64 = 16.0;

thread_local! {
    static APP: RefCell<Option<Viewer>> = const { RefCell::new(None) };
}

/// Ejecuta `f` con el estado del visor, salvo que ya esté prestado (reentrada).
fn with<R>(f: impl FnOnce(&mut Viewer) -> R) -> Option<R> {
    APP.with(|cell| {
        let mut guard = cell.try_borrow_mut().ok()?;
        Some(f(guard.as_mut()?))
    })
}

#[derive(Clone, Copy, PartialEq)]
enum Cmd {
    Open = 1,
    SaveJpg,
    ConvertFolder,
    Copy,
    Reveal,
    Prev,
    Next,
    First,
    Last,
    Fit,
    Actual,
    ZoomIn,
    ZoomOut,
    Fullscreen,
    SetDefault,
    About,
    Close,
}

impl Cmd {
    const ALL: [Cmd; 17] = [
        Cmd::Open, Cmd::SaveJpg, Cmd::ConvertFolder, Cmd::Copy, Cmd::Reveal, Cmd::Prev, Cmd::Next, Cmd::First,
        Cmd::Last, Cmd::Fit, Cmd::Actual, Cmd::ZoomIn, Cmd::ZoomOut, Cmd::Fullscreen, Cmd::SetDefault, Cmd::About,
        Cmd::Close,
    ];

    fn from_id(id: i32) -> Option<Cmd> {
        Cmd::ALL.into_iter().find(|c| *c as i32 == id)
    }
}

struct View {
    fit: bool,
    scale: f64,
    cx: f64,
    cy: f64,
}

struct ConvertReport {
    dir: PathBuf,
    converted: usize,
    skipped: usize,
    errors: Vec<String>,
}

struct Viewer {
    hwnd: HWND,
    loader: Loader,
    files: Vec<PathBuf>,
    index: usize,
    cache: HashMap<PathBuf, Rc<Prepared>>,
    /// Lo que se está pintando; puede ir una foto atrás mientras carga la actual.
    shown: Option<(PathBuf, Rc<Prepared>)>,
    error: Option<String>,
    view: View,
    drag: Option<(i32, i32, f64, f64)>,
    font: HFONT,
    font_big: HFONT,
    background: HBRUSH,
    pill: HBRUSH,
    converting: Option<(usize, usize)>,
    convert_rx: Option<Receiver<ConvertReport>>,
    windowed: Option<WINDOWPLACEMENT>,
}

pub fn run(initial: Option<PathBuf>) {
    unsafe {
        let hinstance = GetModuleHandleW(null());
        let class = wide("VisorHEIC.Window");
        let mut icon = LoadIconW(hinstance, 1 as _);
        if icon.is_null() {
            icon = LoadIconW(null_mut(), IDI_APPLICATION);
        }
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
            lpfnWndProc: Some(wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: icon,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: class.as_ptr(),
            hIconSm: icon,
        };
        RegisterClassExW(&wc);

        let mut work = RECT { left: 0, top: 0, right: 1280, bottom: 800 };
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut work as *mut RECT).cast(), 0);
        let (ww, wh) = ((work.right - work.left) * 4 / 5, (work.bottom - work.top) * 17 / 20);
        let title = wide(APP_NAME);
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPEDWINDOW,
            work.left + (work.right - work.left - ww) / 2,
            work.top + (work.bottom - work.top - wh) / 2,
            ww,
            wh,
            null_mut(),
            null_mut(),
            hinstance,
            null(),
        );
        if hwnd.is_null() {
            win::message_box(None, "No se pudo crear la ventana.", win::MB_ERROR);
            return;
        }
        let dark: i32 = 1;
        DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE as u32, (&dark as *const i32).cast(), 4);
        DragAcceptFiles(hwnd, 1);

        APP.with(|cell| *cell.borrow_mut() = Some(Viewer::new(hwnd)));
        if let Some(path) = initial {
            with(|v| v.open(path));
        }
        ShowWindow(hwnd, SW_SHOWNORMAL);
        UpdateWindow(hwnd);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let x = (lp & 0xFFFF) as i16 as i32;
    let y = ((lp >> 16) & 0xFFFF) as i16 as i32;
    match msg {
        WM_PAINT => {
            if with(|v| v.paint()).is_none() {
                ValidateRect(hwnd, null());
            }
            return 0;
        }
        WM_ERASEBKGND => return 1,
        WM_SIZE => {
            with(|v| {
                v.clamp_view();
                v.refresh();
            });
        }
        WM_GETMINMAXINFO => {
            let info = &mut *(lp as *mut MINMAXINFO);
            info.ptMinTrackSize = POINT { x: 420, y: 320 };
            return 0;
        }
        WM_DPICHANGED => {
            let r = &*(lp as *const RECT);
            with(|v| v.create_fonts());
            SetWindowPos(hwnd, null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
            return 0;
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            if let Some(cmd) = key_command(wp as u16) {
                run_cmd(hwnd, cmd);
                return 0;
            }
        }
        WM_MOUSEWHEEL => {
            let delta = ((wp >> 16) & 0xFFFF) as i16 as f64 / WHEEL_DELTA as f64;
            let mut pt = POINT { x, y };
            ScreenToClient(hwnd, &mut pt);
            with(|v| v.zoom_at(1.25f64.powf(delta), pt.x as f64, pt.y as f64));
            return 0;
        }
        WM_LBUTTONDBLCLK => {
            with(|v| {
                if v.view.fit {
                    let s = v.scale();
                    v.zoom_at(1.0 / s, x as f64, y as f64);
                } else {
                    v.view.fit = true;
                    v.refresh();
                }
            });
            return 0;
        }
        WM_LBUTTONDOWN => {
            if with(|v| v.begin_drag(x, y)) == Some(true) {
                SetCapture(hwnd);
            }
            return 0;
        }
        WM_MOUSEMOVE => {
            with(|v| v.drag_to(x, y));
            return 0;
        }
        WM_LBUTTONUP => {
            if with(|v| v.drag.take().is_some()) == Some(true) {
                ReleaseCapture();
            }
            return 0;
        }
        WM_SETCURSOR if (lp & 0xFFFF) as u32 == HTCLIENT => {
            if with(|v| v.pannable()) == Some(true) {
                SetCursor(LoadCursorW(null_mut(), IDC_SIZEALL));
                return 1;
            }
        }
        WM_XBUTTONUP => {
            let button = ((wp >> 16) & 0xFFFF) as u16;
            run_cmd(hwnd, if button == XBUTTON1 { Cmd::Prev } else { Cmd::Next });
            return 1;
        }
        WM_CONTEXTMENU => {
            let (mut px, mut py) = (x, y);
            if lp == -1 {
                let mut pt = POINT { x: 0, y: 0 };
                GetCursorPos(&mut pt);
                (px, py) = (pt.x, pt.y);
            }
            context_menu(hwnd, px, py);
            return 0;
        }
        WM_DROPFILES => {
            let drop = wp as HDROP;
            let len = DragQueryFileW(drop, 0, null_mut(), 0);
            let mut buf = vec![0u16; len as usize + 1];
            DragQueryFileW(drop, 0, buf.as_mut_ptr(), len + 1);
            DragFinish(drop);
            let path = PathBuf::from(OsString::from_wide(&buf[..len as usize]));
            with(|v| v.open(path));
            SetForegroundWindow(hwnd);
            return 0;
        }
        WM_LOADED => {
            with(|v| v.on_loaded());
            return 0;
        }
        WM_CONVERT_PROGRESS => {
            with(|v| {
                v.converting = Some((wp, lp as usize));
                v.update_title();
            });
            return 0;
        }
        WM_CONVERT_DONE => {
            if let Some(report) = with(|v| v.finish_convert()).flatten() {
                report_conversion(hwnd, report);
            }
            return 0;
        }
        WM_DESTROY => {
            APP.with(|cell| cell.borrow_mut().take());
            PostQuitMessage(0);
            return 0;
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}

fn key_command(vk: u16) -> Option<Cmd> {
    let ctrl = unsafe { GetKeyState(VK_CONTROL as i32) } < 0;
    let shift = unsafe { GetKeyState(VK_SHIFT as i32) } < 0;
    Some(match vk {
        k if ctrl && k == b'O' as u16 => Cmd::Open,
        k if ctrl && shift && k == b'S' as u16 => Cmd::ConvertFolder,
        k if ctrl && k == b'S' as u16 => Cmd::SaveJpg,
        k if ctrl && k == b'C' as u16 => Cmd::Copy,
        k if ctrl && k == b'W' as u16 => Cmd::Close,
        VK_LEFT | VK_PRIOR | VK_BACK => Cmd::Prev,
        VK_RIGHT | VK_NEXT | VK_SPACE => Cmd::Next,
        VK_HOME => Cmd::First,
        VK_END => Cmd::Last,
        VK_NUMPAD0 => Cmd::Fit,
        k if k == b'0' as u16 => Cmd::Fit,
        VK_NUMPAD1 => Cmd::Actual,
        k if k == b'1' as u16 => Cmd::Actual,
        VK_ADD | VK_OEM_PLUS => Cmd::ZoomIn,
        VK_SUBTRACT | VK_OEM_MINUS => Cmd::ZoomOut,
        VK_F11 | VK_RETURN => Cmd::Fullscreen,
        VK_ESCAPE => Cmd::Close,
        VK_F1 => Cmd::About,
        _ => return None,
    })
}

/// Ejecuta una orden. Las que abren cuadros modales lo hacen fuera del préstamo.
fn run_cmd(hwnd: HWND, cmd: Cmd) {
    match cmd {
        Cmd::Open => {
            let dir = with(|v| v.current().and_then(|p| p.parent().map(Path::to_path_buf))).flatten();
            if let Some(path) = open_dialog(hwnd, dir.as_deref()) {
                with(|v| v.open(path));
            }
        }
        Cmd::SaveJpg => {
            let Some(src) = with(|v| v.current().cloned()).flatten() else { return };
            let Some(dst) = save_dialog(hwnd, &src) else { return };
            let wait = unsafe { SetCursor(LoadCursorW(null_mut(), IDC_WAIT)) };
            let result = heic_core::decode_file(&src).and_then(|p| heic_core::save_jpeg(&p, &dst, 92));
            unsafe { SetCursor(wait) };
            if let Err(e) = result {
                win::message_box(Some(hwnd), &e, win::MB_ERROR);
            }
        }
        Cmd::ConvertFolder => {
            let Some((dir, count, busy)) = with(|v| v.folder_summary()).flatten() else { return };
            if busy {
                win::message_box(Some(hwnd), "Ya hay una conversión en curso.", win::MB_INFO);
                return;
            }
            let text = format!(
                "Se convertirán {count} fotos HEIC a JPG en:\n{}\n\nLas fotos originales no se modifican. ¿Continuar?",
                dir.join("JPG").display()
            );
            if win::message_box(Some(hwnd), &text, win::MB_ASK) == IDYES {
                with(|v| v.start_convert());
            }
        }
        Cmd::Copy => {
            if let Some(Err(e)) = with(|v| v.copy_to_clipboard()) {
                win::message_box(Some(hwnd), &e, win::MB_ERROR);
            }
        }
        Cmd::Reveal => {
            if let Some(path) = with(|v| v.current().cloned()).flatten() {
                win::reveal_in_explorer(&path);
            }
        }
        Cmd::Fullscreen => toggle_fullscreen(hwnd),
        Cmd::SetDefault => {
            let file = with(|v| v.current().cloned()).flatten();
            crate::install::choose_default(hwnd, file.as_deref());
        }
        Cmd::Close => {
            if with(|v| v.windowed.is_some()) == Some(true) {
                toggle_fullscreen(hwnd);
            } else {
                unsafe { DestroyWindow(hwnd) };
            }
        }
        Cmd::About => {
            let text = format!(
                "{APP_NAME} {}\n\n\
                 Abre fotos HEIC/HEIF del iPhone sin la extensión HEVC de pago.\n\
                 Decodificador escrito 100% en Rust (heic-rs y heif-oxide).\n\n\
                 ←  →\tfoto anterior / siguiente\n\
                 Rueda\tacercar / alejar\n\
                 Doble clic\t100% / ajustar\n\
                 Arrastrar\tmover la foto ampliada\n\
                 F11\tpantalla completa\n\
                 Ctrl+S\tguardar como JPG\n\
                 Ctrl+Mayús+S\tconvertir la carpeta a JPG\n\
                 Ctrl+C\tcopiar la imagen",
                env!("CARGO_PKG_VERSION")
            );
            win::message_box(Some(hwnd), &text, win::MB_INFO);
        }
        nav => {
            with(|v| v.navigate(nav));
        }
    }
}

fn context_menu(hwnd: HWND, x: i32, y: i32) {
    let (has_image, has_files, fullscreen) =
        with(|v| (v.shown.is_some(), !v.files.is_empty(), v.windowed.is_some())).unwrap_or((false, false, false));
    let items: &[(Option<Cmd>, &str, bool)] = &[
        (Some(Cmd::Open), "Abrir…\tCtrl+O", true),
        (Some(Cmd::SaveJpg), "Guardar como JPG…\tCtrl+S", has_files),
        (Some(Cmd::ConvertFolder), "Convertir toda la carpeta a JPG…\tCtrl+Mayús+S", has_files),
        (Some(Cmd::Copy), "Copiar imagen\tCtrl+C", has_image),
        (Some(Cmd::Reveal), "Mostrar en el Explorador", has_files),
        (None, "", true),
        (Some(Cmd::Prev), "Foto anterior\t←", has_files),
        (Some(Cmd::Next), "Foto siguiente\t→", has_files),
        (None, "", true),
        (Some(Cmd::Fit), "Ajustar a la ventana\t0", has_image),
        (Some(Cmd::Actual), "Tamaño real (100 %)\t1", has_image),
        (Some(Cmd::Fullscreen), if fullscreen { "Salir de pantalla completa\tF11" } else { "Pantalla completa\tF11" }, true),
        (None, "", true),
        (Some(Cmd::SetDefault), "Abrir siempre las fotos HEIC con Visor HEIC…", true),
        (Some(Cmd::About), "Acerca de Visor HEIC\tF1", true),
    ];
    unsafe {
        let menu = CreatePopupMenu();
        for (cmd, label, enabled) in items {
            match cmd {
                None => AppendMenuW(menu, MF_SEPARATOR, 0, null()),
                Some(c) => {
                    let text = wide(label);
                    let flags = MF_STRING | if *enabled { MF_ENABLED } else { MF_GRAYED };
                    AppendMenuW(menu, flags, *c as usize, text.as_ptr())
                }
            };
        }
        SetForegroundWindow(hwnd);
        let id = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, x, y, 0, hwnd, null());
        DestroyMenu(menu);
        if let Some(cmd) = Cmd::from_id(id) {
            run_cmd(hwnd, cmd);
        }
    }
}

fn toggle_fullscreen(hwnd: HWND) {
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        let overlapped = WS_OVERLAPPEDWINDOW as isize;
        if let Some(placement) = with(|v| v.windowed.take()).flatten() {
            SetWindowLongPtrW(hwnd, GWL_STYLE, style | overlapped);
            SetWindowPlacement(hwnd, &placement);
            SetWindowPos(hwnd, null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_FRAMECHANGED);
        } else {
            let mut placement: WINDOWPLACEMENT = std::mem::zeroed();
            placement.length = std::mem::size_of::<WINDOWPLACEMENT>() as u32;
            let mut mi: MONITORINFO = std::mem::zeroed();
            mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            if GetWindowPlacement(hwnd, &mut placement) == 0
                || GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTOPRIMARY), &mut mi) == 0
            {
                return;
            }
            with(|v| v.windowed = Some(placement));
            let r = mi.rcMonitor;
            SetWindowLongPtrW(hwnd, GWL_STYLE, style & !overlapped);
            SetWindowPos(hwnd, HWND_TOP, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOOWNERZORDER | SWP_FRAMECHANGED);
        }
    }
}

fn report_conversion(hwnd: HWND, r: ConvertReport) {
    let mut text = format!("Listo: {} fotos convertidas a JPG", r.converted);
    if r.skipped > 0 {
        text += &format!(" ({} ya existían y se dejaron igual)", r.skipped);
    }
    text += &format!(".\n\nCarpeta: {}", r.dir.display());
    if !r.errors.is_empty() {
        text += &format!("\n\nNo se pudieron convertir {}:\n{}", r.errors.len(), r.errors.join("\n"));
    }
    text += "\n\n¿Abrir la carpeta?";
    if win::message_box(Some(hwnd), &text, win::MB_ASK) == IDYES {
        win::shell_open(r.dir.as_os_str(), None);
    }
}

fn open_dialog(owner: HWND, dir: Option<&Path>) -> Option<PathBuf> {
    let filter = wide("Fotos HEIC (*.heic, *.heif)\0*.heic;*.heif;*.hif\0Todos los archivos\0*.*\0");
    file_dialog(owner, &filter, dir, None, false)
}

fn save_dialog(owner: HWND, src: &Path) -> Option<PathBuf> {
    let filter = wide("Imagen JPG (*.jpg)\0*.jpg\0");
    let name = src.with_extension("jpg");
    file_dialog(owner, &filter, src.parent(), name.file_name().map(PathBuf::from), true)
}

fn file_dialog(owner: HWND, filter: &[u16], dir: Option<&Path>, name: Option<PathBuf>, save: bool) -> Option<PathBuf> {
    let mut buf = vec![0u16; 32768];
    if let Some(name) = name {
        let w = wide_os(name.as_os_str());
        buf[..w.len()].copy_from_slice(&w);
    }
    let dir = dir.map(|d| wide_os(d.as_os_str()));
    let ext = wide("jpg");
    let mut ofn: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    ofn.hwndOwner = owner;
    ofn.lpstrFilter = filter.as_ptr();
    ofn.lpstrFile = buf.as_mut_ptr();
    ofn.nMaxFile = buf.len() as u32;
    ofn.lpstrInitialDir = dir.as_ref().map_or(null(), |d| d.as_ptr());
    ofn.Flags = OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST | OFN_EXPLORER;
    let ok = unsafe {
        if save {
            ofn.lpstrDefExt = ext.as_ptr();
            ofn.Flags |= OFN_OVERWRITEPROMPT;
            GetSaveFileNameW(&mut ofn)
        } else {
            ofn.Flags |= OFN_FILEMUSTEXIST;
            GetOpenFileNameW(&mut ofn)
        }
    };
    if ok == 0 {
        return None;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(PathBuf::from(OsString::from_wide(&buf[..len])))
}

/// Orden "natural": IMG_2 antes que IMG_10, sin distinguir mayúsculas.
fn natural_cmp(a: &Path, b: &Path) -> Ordering {
    let (a, b) = (a.to_string_lossy().to_lowercase(), b.to_string_lossy().to_lowercase());
    let (mut a, mut b) = (a.as_str(), b.as_str());
    loop {
        match (a.chars().next(), b.chars().next()) {
            (None, None) => return Ordering::Equal,
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let na = a.find(|c: char| !c.is_ascii_digit()).unwrap_or(a.len());
                let nb = b.find(|c: char| !c.is_ascii_digit()).unwrap_or(b.len());
                let (da, db) = (a[..na].trim_start_matches('0'), b[..nb].trim_start_matches('0'));
                let ord = da.len().cmp(&db.len()).then_with(|| da.cmp(db));
                if ord != Ordering::Equal {
                    return ord;
                }
                (a, b) = (&a[na..], &b[nb..]);
            }
            (Some(x), Some(y)) => {
                if x != y {
                    return x.cmp(&y);
                }
                (a, b) = (&a[x.len_utf8()..], &b[y.len_utf8()..]);
            }
        }
    }
}

impl Viewer {
    fn new(hwnd: HWND) -> Viewer {
        let mut v = Viewer {
            hwnd,
            loader: Loader::new(hwnd),
            files: Vec::new(),
            index: 0,
            cache: HashMap::new(),
            shown: None,
            error: None,
            view: View { fit: true, scale: 1.0, cx: 0.0, cy: 0.0 },
            drag: None,
            font: null_mut(),
            font_big: null_mut(),
            background: unsafe { CreateSolidBrush(BACKGROUND) },
            pill: unsafe { CreateSolidBrush(PILL) },
            converting: None,
            convert_rx: None,
            windowed: None,
        };
        v.create_fonts();
        v
    }

    fn create_fonts(&mut self) {
        let dpi = unsafe { GetDpiForWindow(self.hwnd) }.max(96) as i32;
        let face = wide("Segoe UI");
        let make = |pt: i32, weight: i32| unsafe {
            CreateFontW(-(pt * dpi / 72), 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET as u32, OUT_DEFAULT_PRECIS as u32, CLIP_DEFAULT_PRECIS as u32, CLEARTYPE_QUALITY as u32, DEFAULT_PITCH as u32, face.as_ptr())
        };
        unsafe {
            DeleteObject(self.font);
            DeleteObject(self.font_big);
        }
        self.font = make(10, FW_NORMAL as i32);
        self.font_big = make(14, FW_SEMIBOLD as i32);
    }

    fn current(&self) -> Option<&PathBuf> {
        self.files.get(self.index)
    }

    fn image(&self) -> Option<&Prepared> {
        self.shown.as_ref().map(|(_, p)| p.as_ref())
    }

    fn open(&mut self, path: PathBuf) {
        let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
        let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
            .map(|rd| rd.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| heic_core::is_heif_path(p)).collect())
            .unwrap_or_default();
        if !files.iter().any(|f| f == &path) {
            files.push(path.clone());
        }
        files.sort_by(|a, b| natural_cmp(a, b));
        self.index = files.iter().position(|f| f == &path).unwrap_or(0);
        self.files = files;
        self.cache.clear();
        self.go(self.index);
    }

    fn navigate(&mut self, cmd: Cmd) {
        let n = self.files.len();
        if n == 0 && !matches!(cmd, Cmd::Fit | Cmd::Actual | Cmd::ZoomIn | Cmd::ZoomOut) {
            return;
        }
        let (cw, ch) = self.client_size();
        match cmd {
            Cmd::Prev => self.go((self.index + n - 1) % n),
            Cmd::Next => self.go((self.index + 1) % n),
            Cmd::First => self.go(0),
            Cmd::Last => self.go(n - 1),
            Cmd::Fit => {
                self.view.fit = true;
                self.refresh();
            }
            Cmd::Actual => {
                let s = self.scale();
                self.zoom_at(1.0 / s, cw / 2.0, ch / 2.0);
            }
            Cmd::ZoomIn => self.zoom_at(1.25, cw / 2.0, ch / 2.0),
            Cmd::ZoomOut => self.zoom_at(0.8, cw / 2.0, ch / 2.0),
            _ => {}
        }
    }

    fn go(&mut self, index: usize) {
        self.index = index;
        self.error = None;
        if let Some(path) = self.current().cloned() {
            if let Some(p) = self.cache.get(&path).cloned() {
                self.show(path, p);
            }
        }
        self.schedule();
        self.refresh();
    }

    /// La actual, la siguiente y la anterior, en ese orden de prioridad.
    fn wanted(&self) -> Vec<PathBuf> {
        let n = self.files.len();
        let mut out: Vec<PathBuf> = Vec::new();
        if n > 0 {
            for i in [self.index, (self.index + 1) % n, (self.index + n - 1) % n] {
                if !out.contains(&self.files[i]) {
                    out.push(self.files[i].clone());
                }
            }
        }
        out
    }

    fn schedule(&mut self) {
        let wanted = self.wanted();
        self.cache.retain(|k, _| wanted.contains(k));
        let missing = wanted.into_iter().filter(|p| !self.cache.contains_key(p)).collect();
        self.loader.request(missing);
    }

    fn on_loaded(&mut self) {
        let wanted = self.wanted();
        for (path, result) in self.loader.drain() {
            if !wanted.contains(&path) {
                continue;
            }
            let is_current = self.current() == Some(&path);
            match result {
                Ok(p) => {
                    let p = Rc::new(p);
                    self.cache.insert(path.clone(), p.clone());
                    if is_current {
                        self.show(path, p);
                    }
                }
                Err(e) if is_current => {
                    self.shown = None;
                    self.error = Some(e);
                }
                Err(_) => {}
            }
        }
        self.refresh();
    }

    fn show(&mut self, path: PathBuf, p: Rc<Prepared>) {
        self.shown = Some((path, p));
        self.view.fit = true;
        self.drag = None;
    }

    fn loading(&self) -> bool {
        self.error.is_none() && self.current().is_some() && self.shown.as_ref().map(|(p, _)| p) != self.current()
    }

    fn refresh(&self) {
        self.update_title();
        unsafe { InvalidateRect(self.hwnd, null(), 0) };
    }

    fn update_title(&self) {
        let mut title = String::new();
        if let Some(path) = self.current() {
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            title = format!("{name}  ·  {} de {}", self.index + 1, self.files.len());
            if let Some(img) = self.image().filter(|_| !self.loading()) {
                title += &format!("  ·  {} × {}  ·  {:.0} %", img.width, img.height, self.scale() * 100.0);
            }
            title += "  —  ";
        }
        if let Some((done, total)) = self.converting {
            title += &format!("Convirtiendo a JPG {done} de {total}…  —  ");
        }
        title += APP_NAME;
        let w = wide(&title);
        unsafe { SetWindowTextW(self.hwnd, w.as_ptr()) };
    }

    fn client_size(&self) -> (f64, f64) {
        let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        unsafe { GetClientRect(self.hwnd, &mut rc) };
        (rc.right.max(1) as f64, rc.bottom.max(1) as f64)
    }

    fn fit_scale(&self) -> f64 {
        let Some(img) = self.image() else { return 1.0 };
        let (cw, ch) = self.client_size();
        (cw / img.width as f64).min(ch / img.height as f64).min(1.0)
    }

    fn scale(&self) -> f64 {
        if self.view.fit { self.fit_scale() } else { self.view.scale }
    }

    fn center(&self) -> (f64, f64) {
        match self.image() {
            Some(img) if self.view.fit => (img.width as f64 / 2.0, img.height as f64 / 2.0),
            _ => (self.view.cx, self.view.cy),
        }
    }

    /// Acerca o aleja manteniendo fijo el punto de la foto bajo (mx, my).
    fn zoom_at(&mut self, factor: f64, mx: f64, my: f64) {
        if self.image().is_none() {
            return;
        }
        let (s, (cx, cy), (cw, ch)) = (self.scale(), self.center(), self.client_size());
        let (px, py) = (cx + (mx - cw / 2.0) / s, cy + (my - ch / 2.0) / s);
        let fit = self.fit_scale();
        let ns = (s * factor).min(MAX_ZOOM);
        if ns <= fit * 1.001 {
            self.view.fit = true;
        } else {
            self.view = View { fit: false, scale: ns, cx: px - (mx - cw / 2.0) / ns, cy: py - (my - ch / 2.0) / ns };
            self.clamp_view();
        }
        self.refresh();
    }

    /// Evita que la foto ampliada se salga de la ventana.
    fn clamp_view(&mut self) {
        let Some((w, h)) = self.image().map(|i| (i.width as f64, i.height as f64)) else { return };
        if self.view.fit {
            return;
        }
        if self.view.scale <= self.fit_scale() * 1.001 {
            self.view.fit = true;
            return;
        }
        let (s, (cw, ch)) = (self.view.scale, self.client_size());
        let clamp = |c: f64, img: f64, client: f64| {
            let half = client / 2.0 / s;
            if img * s <= client { img / 2.0 } else { c.clamp(half, img - half) }
        };
        self.view.cx = clamp(self.view.cx, w, cw);
        self.view.cy = clamp(self.view.cy, h, ch);
    }

    fn pannable(&self) -> bool {
        self.image().is_some() && !self.view.fit
    }

    fn begin_drag(&mut self, x: i32, y: i32) -> bool {
        if !self.pannable() {
            return false;
        }
        self.drag = Some((x, y, self.view.cx, self.view.cy));
        true
    }

    fn drag_to(&mut self, x: i32, y: i32) {
        let Some((sx, sy, cx, cy)) = self.drag else { return };
        let s = self.view.scale;
        self.view.cx = cx - (x - sx) as f64 / s;
        self.view.cy = cy - (y - sy) as f64 / s;
        self.clamp_view();
        unsafe { InvalidateRect(self.hwnd, null(), 0) };
    }

    fn paint(&self) {
        unsafe {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(self.hwnd, &mut ps);
            let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            GetClientRect(self.hwnd, &mut rc);
            let (cw, ch) = (rc.right, rc.bottom);
            let mem = CreateCompatibleDC(hdc);
            let back = CreateCompatibleBitmap(hdc, cw.max(1), ch.max(1));
            let old = SelectObject(mem, back);
            FillRect(mem, &rc, self.background);

            if let Some(img) = self.image() {
                self.draw_image(mem, hdc, img, cw as f64, ch as f64);
            }
            SetBkMode(mem, TRANSPARENT as i32);
            if let Some(e) = &self.error {
                let name = self.current().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned());
                let text = format!("No se pudo abrir {}\n\n{e}", name.unwrap_or_default());
                self.draw_centered(mem, &rc, &text, self.font_big, TEXT);
            } else if self.files.is_empty() {
                let text = "Arrastra aquí una foto HEIC\no pulsa Ctrl+O para abrir una\n\nClic derecho para ver todas las opciones";
                self.draw_centered(mem, &rc, text, self.font_big, TEXT_DIM);
            } else if self.loading() {
                self.draw_pill(mem, &rc, "Cargando…");
            }

            BitBlt(hdc, 0, 0, cw, ch, mem, 0, 0, SRCCOPY);
            SelectObject(mem, old);
            DeleteObject(back);
            DeleteDC(mem);
            EndPaint(self.hwnd, &ps);
        }
    }

    unsafe fn draw_image(&self, mem: HDC, screen: HDC, img: &Prepared, cw: f64, ch: f64) {
        let s = self.scale();
        let (cx, cy) = self.center();
        let (dl, dt) = (cw / 2.0 - cx * s, ch / 2.0 - cy * s);
        let (dw, dh) = (img.width as f64 * s, img.height as f64 * s);
        // La reducción más pequeña que todavía sea mayor que el destino.
        let mip = img.mips.iter().rev().find(|m| m.width as f64 >= dw - 0.5).unwrap_or(&img.mips[0]);
        let (kx, ky) = (dw / mip.width as f64, dh / mip.height as f64);

        let (vl, vt, vr, vb) = (dl.max(0.0), dt.max(0.0), (dl + dw).min(cw), (dt + dh).min(ch));
        if vr <= vl || vb <= vt {
            return;
        }
        let sx0 = (((vl - dl) / kx).floor() as i32).clamp(0, mip.width as i32);
        let sy0 = (((vt - dt) / ky).floor() as i32).clamp(0, mip.height as i32);
        let sx1 = (((vr - dl) / kx).ceil() as i32).clamp(0, mip.width as i32);
        let sy1 = (((vb - dt) / ky).ceil() as i32).clamp(0, mip.height as i32);
        let dx0 = (dl + sx0 as f64 * kx).round() as i32;
        let dy0 = (dt + sy0 as f64 * ky).round() as i32;
        let dx1 = (dl + sx1 as f64 * kx).round() as i32;
        let dy1 = (dt + sy1 as f64 * ky).round() as i32;

        let src = CreateCompatibleDC(screen);
        let old = SelectObject(src, mip.hbmp);
        SetStretchBltMode(mem, if kx < 0.999 { HALFTONE } else { COLORONCOLOR });
        SetBrushOrgEx(mem, 0, 0, null_mut());
        StretchBlt(mem, dx0, dy0, dx1 - dx0, dy1 - dy0, src, sx0, sy0, sx1 - sx0, sy1 - sy0, SRCCOPY);
        SelectObject(src, old);
        DeleteDC(src);
    }

    unsafe fn draw_centered(&self, hdc: HDC, rc: &RECT, text: &str, font: HFONT, color: u32) {
        let old = SelectObject(hdc, font);
        SetTextColor(hdc, color);
        let w: Vec<u16> = text.encode_utf16().collect();
        let mut measure = RECT { left: 0, top: 0, right: rc.right - 40, bottom: 0 };
        DrawTextW(hdc, w.as_ptr(), w.len() as i32, &mut measure, DT_CENTER | DT_WORDBREAK | DT_CALCRECT);
        let top = (rc.bottom - measure.bottom) / 2;
        let mut target = RECT { left: 20, top, right: rc.right - 20, bottom: top + measure.bottom };
        DrawTextW(hdc, w.as_ptr(), w.len() as i32, &mut target, DT_CENTER | DT_WORDBREAK);
        SelectObject(hdc, old);
    }

    unsafe fn draw_pill(&self, hdc: HDC, rc: &RECT, text: &str) {
        let old = SelectObject(hdc, self.font);
        let w: Vec<u16> = text.encode_utf16().collect();
        let mut m = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        DrawTextW(hdc, w.as_ptr(), w.len() as i32, &mut m, DT_SINGLELINE | DT_CALCRECT);
        let (pw, ph) = (m.right + m.bottom * 2, m.bottom * 2);
        let (left, top) = ((rc.right - pw) / 2, rc.bottom - ph - ph / 2);
        let mut pill = RECT { left, top, right: left + pw, bottom: top + ph };
        let old_brush = SelectObject(hdc, self.pill);
        let old_pen = SelectObject(hdc, GetStockObject(NULL_PEN));
        RoundRect(hdc, pill.left, pill.top, pill.right, pill.bottom, ph, ph);
        SelectObject(hdc, old_pen);
        SelectObject(hdc, old_brush);
        SetTextColor(hdc, TEXT);
        DrawTextW(hdc, w.as_ptr(), w.len() as i32, &mut pill, DT_SINGLELINE | DT_CENTER | DT_VCENTER);
        SelectObject(hdc, old);
    }

    /// Copia la foto al portapapeles como DIB de 24 bits (lo que pegan Word, WhatsApp, etc.).
    fn copy_to_clipboard(&self) -> Result<(), String> {
        let Some(img) = self.image() else { return Ok(()) };
        let mip = &img.mips[0];
        let (w, h) = (mip.width as usize, mip.height as usize);
        let stride = (w * 3 + 3) & !3;
        let header = win::bitmap_header(w as i32, h as i32, 24);
        let header_len = std::mem::size_of_val(&header);
        unsafe {
            let hmem = GlobalAlloc(GMEM_MOVEABLE, header_len + stride * h);
            if hmem.is_null() {
                return Err("No hay memoria suficiente para copiar la imagen.".into());
            }
            let base = GlobalLock(hmem) as *mut u8;
            std::ptr::copy_nonoverlapping((&header as *const BITMAPINFOHEADER).cast::<u8>(), base, header_len);
            let dst = std::slice::from_raw_parts_mut(base.add(header_len), stride * h);
            let src = mip.pixels();
            for y in 0..h {
                // Las DIB del portapapeles van de abajo hacia arriba.
                let s = &src[(h - 1 - y) * w * 4..][..w * 4];
                let d = &mut dst[y * stride..][..w * 3];
                for (d, s) in d.chunks_exact_mut(3).zip(s.chunks_exact(4)) {
                    d.copy_from_slice(&s[..3]);
                }
            }
            GlobalUnlock(hmem);
            if OpenClipboard(self.hwnd) == 0 {
                GlobalFree(hmem);
                return Err("El portapapeles está ocupado por otra aplicación.".into());
            }
            EmptyClipboard();
            if SetClipboardData(CF_DIB as u32, hmem).is_null() {
                GlobalFree(hmem);
            }
            CloseClipboard();
        }
        Ok(())
    }

    fn folder_summary(&self) -> Option<(PathBuf, usize, bool)> {
        let dir = self.current()?.parent()?.to_path_buf();
        Some((dir, self.files.len(), self.converting.is_some()))
    }

    fn start_convert(&mut self) {
        let Some(dir) = self.current().and_then(|p| p.parent()).map(|d| d.join("JPG")) else { return };
        let files = self.files.clone();
        let (tx, rx) = channel();
        let hwnd = self.hwnd as isize;
        self.convert_rx = Some(rx);
        self.converting = Some((0, files.len()));
        self.update_title();
        std::thread::spawn(move || {
            use rayon::prelude::*;
            let total = files.len();
            let (done, skipped, errors) = (AtomicUsize::new(0), AtomicUsize::new(0), Mutex::new(Vec::new()));
            let result = std::fs::create_dir_all(&dir).map_err(|e| format!("No se pudo crear {}: {e}", dir.display()));
            if let Err(e) = result {
                errors.lock().unwrap().push(e);
            } else {
                // Pocas fotos a la vez: cada una ocupa ~100 MB mientras se convierte.
                let pool = rayon::ThreadPoolBuilder::new().num_threads(3).build().unwrap();
                pool.install(|| {
                    files.par_iter().for_each(|f| {
                        let out = dir.join(f.with_extension("jpg").file_name().unwrap_or_default());
                        if out.exists() {
                            skipped.fetch_add(1, AtomicOrdering::Relaxed);
                        } else if let Err(e) = heic_core::decode_file(f).and_then(|p| heic_core::save_jpeg(&p, &out, 92)) {
                            let name = f.file_name().unwrap_or_default().to_string_lossy().into_owned();
                            errors.lock().unwrap().push(format!("{name}: {e}"));
                        }
                        let n = done.fetch_add(1, AtomicOrdering::Relaxed) + 1;
                        unsafe { PostMessageW(hwnd as HWND, WM_CONVERT_PROGRESS, n, total as isize) };
                    });
                });
            }
            let errors = errors.into_inner().unwrap();
            let skipped = skipped.into_inner();
            let converted = total - skipped - errors.len().min(total - skipped);
            let _ = tx.send(ConvertReport { dir, converted, skipped, errors });
            unsafe { PostMessageW(hwnd as HWND, WM_CONVERT_DONE, 0, 0) };
        });
    }

    fn finish_convert(&mut self) -> Option<ConvertReport> {
        let report = self.convert_rx.take()?.try_recv().ok();
        self.converting = None;
        self.update_title();
        report
    }
}

impl Drop for Viewer {
    fn drop(&mut self) {
        unsafe {
            DeleteObject(self.font);
            DeleteObject(self.font_big);
            DeleteObject(self.background);
            DeleteObject(self.pill);
        }
    }
}
