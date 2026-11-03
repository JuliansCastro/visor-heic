//! Decodificación en segundo plano, con precarga de las fotos vecinas.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Condvar, Mutex};

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

use crate::win::Dib;

pub const WM_LOADED: u32 = WM_APP + 1;

/// Una foto lista para pintar: la imagen completa y reducciones sucesivas a la
/// mitad, para escalar siempre desde una fuente cercana al tamaño final.
pub struct Prepared {
    pub width: u32,
    pub height: u32,
    pub mips: Vec<Dib>,
}

pub type Loaded = (PathBuf, Result<Prepared, String>);

#[derive(Default)]
struct Queue {
    jobs: Vec<PathBuf>,
    busy: Option<PathBuf>,
}

pub struct Loader {
    queue: Arc<(Mutex<Queue>, Condvar)>,
    results: Receiver<Loaded>,
}

impl Loader {
    pub fn new(hwnd: HWND) -> Loader {
        let queue = Arc::new((Mutex::new(Queue::default()), Condvar::new()));
        let (tx, results) = channel();
        let (q, hwnd) = (queue.clone(), hwnd as isize);
        std::thread::spawn(move || loop {
            let path = {
                let (lock, cv) = &*q;
                let mut g = cv.wait_while(lock.lock().unwrap(), |g| g.jobs.is_empty()).unwrap();
                let p = g.jobs.remove(0);
                g.busy = Some(p.clone());
                p
            };
            let result = prepare(&path);
            q.0.lock().unwrap().busy = None;
            if tx.send((path, result)).is_err() {
                return;
            }
            unsafe { PostMessageW(hwnd as HWND, WM_LOADED, 0, 0) };
        });
        Loader { queue, results }
    }

    /// Reemplaza la cola: lo que ya no interesa se descarta.
    pub fn request(&self, paths: Vec<PathBuf>) {
        let (lock, cv) = &*self.queue;
        let mut g = lock.lock().unwrap();
        g.jobs = paths.into_iter().filter(|p| g.busy.as_ref() != Some(p)).collect();
        cv.notify_one();
    }

    pub fn drain(&self) -> Vec<Loaded> {
        self.results.try_iter().collect()
    }
}

fn prepare(path: &Path) -> Result<Prepared, String> {
    let photo = heic_core::decode_file(path)?;
    let (width, height) = (photo.width, photo.height);
    let bgra = heic_core::resize::rgb_to_bgra(&photo.rgb);
    drop(photo);

    let no_memory = || "No hay memoria suficiente para mostrar la foto".to_string();
    let mut mips = vec![Dib::from_bgra(&bgra, width, height).ok_or_else(no_memory)?];
    drop(bgra);
    while let Some(last) = mips.last().filter(|m| m.width.max(m.height) > 256) {
        let (buf, w, h) = heic_core::resize::half_bgra(last.pixels(), last.width, last.height);
        mips.push(Dib::from_bgra(&buf, w, h).ok_or_else(no_memory)?);
    }
    Ok(Prepared { width, height, mips })
}
