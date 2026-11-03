//! Proveedor de miniaturas (IThumbnailProvider) para que el Explorador muestre
//! la vista previa de las fotos HEIC sin el códec HEVC de Windows.
//!
//! Registrado por usuario, Windows lo carga dentro del Explorador
//! (DisableProcessIsolation), le pasa el archivo como IStream y pide un mapa
//! de bits cuyo lado mayor sea `cx`.

#![allow(non_snake_case)]

use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use windows::core::{implement, Error, Interface, Ref, Result, BOOL, GUID, HRESULT};
use windows::Win32::Foundation::{CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, E_FAIL, E_OUTOFMEMORY, E_POINTER, E_UNEXPECTED, S_FALSE, S_OK};
use windows::Win32::Graphics::Gdi::{CreateDIBSection, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP};
use windows::Win32::System::Com::{IClassFactory, IClassFactory_Impl, IStream};
use windows::Win32::UI::Shell::PropertiesSystem::{IInitializeWithStream, IInitializeWithStream_Impl};
use windows::Win32::UI::Shell::{IThumbnailProvider, IThumbnailProvider_Impl, WTSAT_RGB, WTS_ALPHATYPE};

/// Debe coincidir con `THUMB_CLSID` del instalador.
const CLSID_PROVIDER: GUID = GUID::from_u128(0xCDE9C3A0_D01D_4F04_8D91_77E2BA0487E9);
const MAX_FILE: usize = 512 << 20;
/// 100 MP: holgado para los 48 MP de los iPhone Pro.
const MAX_PIXELS: u64 = 100_000_000;

static LIVE_OBJECTS: AtomicUsize = AtomicUsize::new(0);

#[implement(IThumbnailProvider, IInitializeWithStream)]
struct Provider {
    data: Mutex<Option<Vec<u8>>>,
}

impl Provider {
    fn new() -> Provider {
        LIVE_OBJECTS.fetch_add(1, Ordering::SeqCst);
        Provider { data: Mutex::new(None) }
    }
}

impl Drop for Provider {
    fn drop(&mut self) {
        LIVE_OBJECTS.fetch_sub(1, Ordering::SeqCst);
    }
}

impl IInitializeWithStream_Impl for Provider_Impl {
    fn Initialize(&self, stream: Ref<'_, IStream>, _mode: u32) -> Result<()> {
        let bytes = read_all(stream.ok()?)?;
        *self.data.lock().map_err(|_| Error::from(E_UNEXPECTED))? = Some(bytes);
        Ok(())
    }
}

impl IThumbnailProvider_Impl for Provider_Impl {
    fn GetThumbnail(&self, cx: u32, phbmp: *mut HBITMAP, alpha: *mut WTS_ALPHATYPE) -> Result<()> {
        if phbmp.is_null() || alpha.is_null() {
            return Err(E_POINTER.into());
        }
        let data = self.data.lock().map_err(|_| Error::from(E_UNEXPECTED))?.take().ok_or(Error::from(E_UNEXPECTED))?;
        // Corre dentro del Explorador: una foto desmesurada no debe agotar su memoria.
        if heic_core::dimensions(&data).is_some_and(|(w, h)| w as u64 * h as u64 > MAX_PIXELS) {
            return Err(E_OUTOFMEMORY.into());
        }
        let photo = heic_core::decode_bytes(&data).map_err(|_| Error::from(E_FAIL))?;
        drop(data);
        let bgra = heic_core::resize::rgb_to_bgra(&photo.rgb);
        let (pixels, w, h) = heic_core::resize::fit_bgra(bgra, photo.width, photo.height, cx.max(1));
        drop(photo);
        unsafe {
            *phbmp = make_bitmap(&pixels, w, h)?;
            *alpha = WTSAT_RGB;
        }
        Ok(())
    }
}

fn read_all(stream: &IStream) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut chunk = vec![0u8; 1 << 20];
    loop {
        let mut read = 0u32;
        unsafe { stream.Read(chunk.as_mut_ptr().cast(), chunk.len() as u32, Some(&mut read)) }.ok()?;
        if read == 0 {
            return Ok(out);
        }
        out.extend_from_slice(&chunk[..read as usize]);
        if out.len() > MAX_FILE {
            return Err(E_OUTOFMEMORY.into());
        }
    }
}

unsafe fn make_bitmap(pixels: &[u8], w: u32, h: u32) -> Result<HBITMAP> {
    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w as i32,
            biHeight: -(h as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits: *mut c_void = std::ptr::null_mut();
    let hbmp = CreateDIBSection(None, &bmi, DIB_RGB_COLORS, &mut bits, None, 0)?;
    if bits.is_null() {
        return Err(E_OUTOFMEMORY.into());
    }
    std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits.cast(), (w * h * 4) as usize);
    Ok(hbmp)
}

#[implement(IClassFactory)]
struct Factory;

impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(&self, outer: Ref<'_, windows::core::IUnknown>, riid: *const GUID, ppv: *mut *mut c_void) -> Result<()> {
        if ppv.is_null() {
            return Err(E_POINTER.into());
        }
        unsafe { *ppv = std::ptr::null_mut() };
        if !outer.is_null() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        let provider: IThumbnailProvider = Provider::new().into();
        unsafe { provider.query(riid, ppv) }.ok()
    }

    fn LockServer(&self, lock: BOOL) -> Result<()> {
        if lock.as_bool() {
            LIVE_OBJECTS.fetch_add(1, Ordering::SeqCst);
        } else {
            LIVE_OBJECTS.fetch_sub(1, Ordering::SeqCst);
        }
        Ok(())
    }
}

#[no_mangle]
unsafe extern "system" fn DllGetClassObject(clsid: *const GUID, riid: *const GUID, ppv: *mut *mut c_void) -> HRESULT {
    if ppv.is_null() || clsid.is_null() {
        return E_POINTER;
    }
    *ppv = std::ptr::null_mut();
    if *clsid != CLSID_PROVIDER {
        return CLASS_E_CLASSNOTAVAILABLE;
    }
    let factory: IClassFactory = Factory.into();
    factory.query(riid, ppv)
}

#[no_mangle]
extern "system" fn DllCanUnloadNow() -> HRESULT {
    if LIVE_OBJECTS.load(Ordering::SeqCst) == 0 { S_OK } else { S_FALSE }
}
