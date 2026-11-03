//! Instalación por usuario (sin administrador): copia el programa a
//! %LOCALAPPDATA%\Programs\Visor HEIC y registra todo bajo HKEY_CURRENT_USER.

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{ERROR_SUCCESS, HWND};
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
use windows_sys::Win32::UI::WindowsAndMessaging::{IDNO, IDYES, MB_ICONQUESTION, MB_YESNOCANCEL};

use crate::win::{self, wide};
use crate::APP_NAME;

const EXE_NAME: &str = "visor-heic.exe";
const DLL_NAME: &str = "heic-thumb.dll";
const PROGID: &str = "VisorHEIC.Image";
const CAPABILITIES: &str = r"Software\VisorHEIC\Capabilities";
const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\VisorHEIC";
/// Debe coincidir con `CLSID_PROVIDER` en el crate heic-thumb.
const THUMB_CLSID: &str = "{CDE9C3A0-D01D-4F04-8D91-77E2BA0487E9}";
/// IThumbnailProvider: la subclave ShellEx que el Explorador consulta para miniaturas.
const THUMB_SHELLEX: &str = "ShellEx\\{e357fccd-a995-4576-b01f-234630154e96}";

/// El proveedor de miniaturas, incrustado por build.rs (vacío si no se compiló).
static THUMB_DLL: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/heic-thumb.dll"));

pub fn install_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("Programs").join(APP_NAME)
}

fn start_menu_shortcut() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    Some(PathBuf::from(appdata).join(r"Microsoft\Windows\Start Menu\Programs").join(format!("{APP_NAME}.lnk")))
}

fn same_path(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
}

pub fn running_from_install_dir() -> bool {
    let exe = std::env::current_exe().ok();
    exe.as_deref().and_then(Path::parent).is_some_and(|d| same_path(d, &install_dir()))
}

/// Al abrir el .exe descargado con doble clic.
pub fn run_setup_prompt() {
    let installed = install_dir().join(EXE_NAME).exists();
    if installed {
        let text = "Visor HEIC ya está instalado en este equipo.\n\n\
                    Sí: reinstalar o actualizar\nNo: abrir el visor";
        match win::message_box(None, text, MB_YESNOCANCEL | MB_ICONQUESTION) {
            IDYES => run_install(false),
            IDNO => crate::viewer::run(None),
            _ => {}
        }
        return;
    }
    let text = "¿Instalar Visor HEIC en este equipo?\n\n\
                • Abre las fotos HEIC/HEIF del iPhone sin la extensión HEVC de pago.\n\
                • Agrega «Ver con Visor HEIC» y «Convertir a JPG» al clic derecho.\n\
                • Muestra las miniaturas de las fotos HEIC en el Explorador.\n\n\
                Se instala solo para tu usuario; no necesita permisos de administrador.";
    if win::message_box(None, text, win::MB_ASK) == IDYES {
        run_install(false);
    }
}

pub fn run_install(silent: bool) {
    if let Err(e) = install() {
        win::message_box(None, &format!("No se pudo completar la instalación:\n\n{e}"), win::MB_ERROR);
        return;
    }
    if silent {
        return;
    }
    let text = format!(
        "Visor HEIC quedó instalado.\n\n\
         • Clic derecho en una foto HEIC → «Ver con Visor HEIC» o «Convertir a JPG».\n\
         • Las miniaturas de las fotos HEIC ya se ven en el Explorador.\n\
         • También está en el menú Inicio.\n\n{DEFAULT_STEPS}"
    );
    win::message_box(None, &text, win::MB_INFO);
}

const DEFAULT_STEPS: &str = "Para que el doble clic abra Visor HEIC (solo una vez):\n\
    clic derecho en una foto HEIC → «Abrir con» → «Elegir otra aplicación» → «Visor HEIC» → «Siempre».";

/// Windows no deja que un programa se nombre predeterminado a sí mismo (lo
/// impide a propósito): la elección la hace el usuario en «Abrir con».
pub fn choose_default(owner: HWND, file: Option<&Path>) {
    let Some(file) = file else {
        win::message_box(Some(owner).filter(|h| !h.is_null()), DEFAULT_STEPS, win::MB_INFO);
        return;
    };
    let text = format!("{DEFAULT_STEPS}\n\n¿Abrir ahora esa ventana para esta foto?");
    if win::message_box(Some(owner), &text, win::MB_ASK) == IDYES {
        // OpenAs_RunDLL toma el resto de la línea como ruta, sin comillas.
        let _ = std::process::Command::new("rundll32.exe")
            .raw_arg(format!("shell32.dll,OpenAs_RunDLL {}", file.display()))
            .spawn();
    }
}

pub fn run_uninstall(silent: bool) {
    let text = "¿Desinstalar Visor HEIC?\n\nTus fotos y los JPG que hayas creado no se tocan.";
    if !silent && win::message_box(None, text, win::MB_ASK) != IDYES {
        return;
    }
    unregister();
    if let Some(lnk) = start_menu_shortcut() {
        let _ = std::fs::remove_file(lnk);
    }
    schedule_folder_removal(&install_dir());
    if !silent {
        win::message_box(None, "Visor HEIC se desinstaló.", win::MB_INFO);
    }
}

fn install() -> Result<(), String> {
    let dir = install_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("No se pudo crear {}: {e}", dir.display()))?;
    remove_leftovers(&dir);
    // Una desinstalación previa pudo dejar programado borrar esta carpeta.
    if let Ok(k) = Key::create(r"Software\Microsoft\Windows\CurrentVersion\RunOnce") {
        k.delete_value(Some("VisorHEIC.Limpieza"));
    }

    let exe = dir.join(EXE_NAME);
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    if !same_path(&me, &exe) {
        let bytes = std::fs::read(&me).map_err(|e| format!("No se pudo leer el instalador: {e}"))?;
        write_replacing(&exe, &bytes)?;
    }
    let dll = dir.join(DLL_NAME);
    let dll = if THUMB_DLL.is_empty() {
        None
    } else {
        write_replacing(&dll, THUMB_DLL)?;
        Some(dll)
    };

    register(&exe, dll.as_deref())?;
    if let Some(lnk) = start_menu_shortcut() {
        // Sin acceso directo el programa funciona igual; no vale la pena fallar.
        let _ = crate::shortcut::create(&lnk, &exe, "Visor y conversor de fotos HEIC del iPhone");
    }
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, null(), null()) };
    Ok(())
}

/// Escribe un archivo aunque la versión anterior esté en uso (el visor abierto,
/// o la DLL de miniaturas cargada por el Explorador): Windows deja renombrar un
/// archivo en uso, así que se aparta y se borra en la próxima instalación.
fn write_replacing(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if std::fs::write(path, bytes).is_ok() {
        return Ok(());
    }
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let aside = path.with_extension(format!("old{stamp}"));
    std::fs::rename(path, &aside).map_err(|e| format!("{} está en uso: {e}", path.display()))?;
    std::fs::write(path, bytes).map_err(|e| format!("No se pudo escribir {}: {e}", path.display()))
}

fn remove_leftovers(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let ext = e.path().extension().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
        if ext.starts_with("old") {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

fn register(exe: &Path, dll: Option<&Path>) -> Result<(), String> {
    let exe_q = format!("\"{}\"", exe.display());
    let open = format!("{exe_q} \"%1\"");
    let convert = format!("{exe_q} --convert \"%1\"");
    let icon = format!("{exe_q},0");

    let progid = format!(r"Software\Classes\{PROGID}");
    Key::create(&progid)?.set(None, "Foto HEIC")?.set(Some("FriendlyTypeName"), "Foto HEIC")?;
    Key::create(&format!(r"{progid}\DefaultIcon"))?.set(None, &icon)?;
    Key::create(&format!(r"{progid}\shell\open\command"))?.set(None, &open)?;

    let app = r"Software\Classes\Applications\visor-heic.exe";
    Key::create(app)?.set(Some("FriendlyAppName"), APP_NAME)?;
    Key::create(&format!(r"{app}\shell\open\command"))?.set(None, &open)?;
    Key::create(&format!(r"{app}\DefaultIcon"))?.set(None, &icon)?;

    Key::create(CAPABILITIES)?
        .set(Some("ApplicationName"), APP_NAME)?
        .set(Some("ApplicationDescription"), "Abre fotos HEIC/HEIF del iPhone sin la extensión HEVC.")?;
    Key::create(r"Software\RegisteredApplications")?.set(Some(APP_NAME), CAPABILITIES)?;

    for ext in heic_core::EXTENSIONS {
        let ext = format!(".{ext}");
        let class = format!(r"Software\Classes\{ext}");
        let class_key = Key::create(&class)?;
        // Predeterminado solo si nadie más lo reclamó para este usuario;
        // la elección del usuario en Configuración siempre manda.
        if class_key.get(None).is_none_or(|v| v.is_empty()) {
            class_key.set(None, PROGID)?;
        }
        Key::create(&format!(r"{class}\OpenWithProgids"))?.set_empty(PROGID)?;
        Key::create(&format!(r"{app}\SupportedTypes"))?.set(Some(&ext), "")?;
        Key::create(&format!(r"{CAPABILITIES}\FileAssociations"))?.set(Some(&ext), PROGID)?;

        // Menú contextual, sea cual sea la aplicación predeterminada.
        let sfa = format!(r"Software\Classes\SystemFileAssociations\{ext}\shell");
        Key::create(&format!(r"{sfa}\VisorHEIC.Ver"))?.set(None, "Ver con Visor HEIC")?.set(Some("Icon"), &icon)?;
        Key::create(&format!(r"{sfa}\VisorHEIC.Ver\command"))?.set(None, &open)?;
        Key::create(&format!(r"{sfa}\VisorHEIC.Convertir"))?.set(None, "Convertir a JPG")?.set(Some("Icon"), &icon)?;
        Key::create(&format!(r"{sfa}\VisorHEIC.Convertir\command"))?.set(None, &convert)?;

        if dll.is_some() {
            Key::create(&format!(r"{class}\{THUMB_SHELLEX}"))?.set(None, THUMB_CLSID)?;
            Key::create(&format!(r"Software\Classes\SystemFileAssociations\{ext}\{THUMB_SHELLEX}"))?.set(None, THUMB_CLSID)?;
        }
    }

    if let Some(dll) = dll {
        let clsid = format!(r"Software\Classes\CLSID\{THUMB_CLSID}");
        Key::create(&clsid)?.set(None, "Visor HEIC - miniaturas")?;
        // El aislamiento en dllhost solo acepta clases registradas en HKLM (con
        // administrador); registrada por usuario, la miniatura se genera dentro
        // del Explorador.
        Key::create(&clsid)?.set_dword("DisableProcessIsolation", 1)?;
        Key::create(&format!(r"{clsid}\InprocServer32"))?
            .set(None, &dll.display().to_string())?
            .set(Some("ThreadingModel"), "Apartment")?;
    }

    let size_kb = std::fs::metadata(exe).map_or(0, |m| m.len() / 1024) as u32 + THUMB_DLL.len() as u32 / 1024;
    Key::create(UNINSTALL)?
        .set(Some("DisplayName"), APP_NAME)?
        .set(Some("DisplayVersion"), env!("CARGO_PKG_VERSION"))?
        .set(Some("Publisher"), APP_NAME)?
        .set(Some("DisplayIcon"), &icon)?
        .set(Some("InstallLocation"), &install_dir().display().to_string())?
        .set(Some("UninstallString"), &format!("{exe_q} --uninstall"))?
        .set_dword("NoModify", 1)?
        .set_dword("NoRepair", 1)?
        .set_dword("EstimatedSize", size_kb)?;
    Ok(())
}

fn unregister() {
    for ext in heic_core::EXTENSIONS {
        let class = format!(r"Software\Classes\.{ext}");
        if let Ok(k) = Key::create(&class) {
            if k.get(None).as_deref() == Some(PROGID) {
                k.delete_value(None);
            }
        }
        if let Ok(k) = Key::create(&format!(r"{class}\OpenWithProgids")) {
            k.delete_value(Some(PROGID));
        }
        for shellex in [format!(r"{class}\{THUMB_SHELLEX}"), format!(r"Software\Classes\SystemFileAssociations\.{ext}\{THUMB_SHELLEX}")] {
            if Key::create(&shellex).ok().and_then(|k| k.get(None)).as_deref() == Some(THUMB_CLSID) {
                delete_tree(&shellex);
            }
        }
        let sfa = format!(r"Software\Classes\SystemFileAssociations\.{ext}\shell");
        delete_tree(&format!(r"{sfa}\VisorHEIC.Ver"));
        delete_tree(&format!(r"{sfa}\VisorHEIC.Convertir"));
    }
    if let Ok(k) = Key::create(r"Software\RegisteredApplications") {
        k.delete_value(Some(APP_NAME));
    }
    for path in [
        format!(r"Software\Classes\{PROGID}"),
        r"Software\Classes\Applications\visor-heic.exe".to_string(),
        format!(r"Software\Classes\CLSID\{THUMB_CLSID}"),
        r"Software\VisorHEIC".to_string(),
        UNINSTALL.to_string(),
    ] {
        delete_tree(&path);
    }
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, null(), null()) };
}

/// El ejecutable no puede borrarse a sí mismo mientras corre: un cmd oculto
/// espera unos segundos a que termine y elimina la carpeta. Si el Explorador
/// aún tiene cargada la DLL de miniaturas, RunOnce la borra al próximo inicio
/// de sesión, cuando ya nadie la carga.
fn schedule_folder_removal(dir: &Path) {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let rmdir = format!("rmdir /s /q \"{}\"", dir.display());
    let _ = std::process::Command::new("cmd.exe")
        .raw_arg("/c")
        .raw_arg(format!("ping -n 4 127.0.0.1 >nul & {rmdir}"))
        .current_dir(std::env::temp_dir())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
    if let Ok(k) = Key::create(r"Software\Microsoft\Windows\CurrentVersion\RunOnce") {
        let _ = k.set(Some("VisorHEIC.Limpieza"), &format!("cmd.exe /c {rmdir}"));
    }
}

struct Key(HKEY);

impl Key {
    fn create(path: &str) -> Result<Key, String> {
        let p = wide(path);
        let mut key = null_mut();
        let rc = unsafe {
            RegCreateKeyExW(HKEY_CURRENT_USER, p.as_ptr(), 0, null(), REG_OPTION_NON_VOLATILE, KEY_READ | KEY_WRITE, null(), &mut key, null_mut())
        };
        if rc != ERROR_SUCCESS {
            return Err(format!("No se pudo escribir en el registro (HKCU\\{path}), código {rc}"));
        }
        Ok(Key(key))
    }

    fn set(&self, name: Option<&str>, value: &str) -> Result<&Key, String> {
        let data = wide(value);
        self.set_raw(name, REG_SZ, unsafe { std::slice::from_raw_parts(data.as_ptr().cast(), data.len() * 2) })
    }

    fn set_dword(&self, name: &str, value: u32) -> Result<&Key, String> {
        self.set_raw(Some(name), REG_DWORD, &value.to_le_bytes())
    }

    /// Valor REG_NONE vacío, como los que espera OpenWithProgids.
    fn set_empty(&self, name: &str) -> Result<&Key, String> {
        self.set_raw(Some(name), REG_NONE, &[])
    }

    fn set_raw(&self, name: Option<&str>, kind: REG_VALUE_TYPE, data: &[u8]) -> Result<&Key, String> {
        let n = name.map(wide);
        let rc = unsafe {
            RegSetValueExW(self.0, n.as_ref().map_or(null(), |n| n.as_ptr()), 0, kind, data.as_ptr(), data.len() as u32)
        };
        if rc != ERROR_SUCCESS {
            return Err(format!("No se pudo escribir el valor {} en el registro, código {rc}", name.unwrap_or("(predeterminado)")));
        }
        Ok(self)
    }

    fn get(&self, name: Option<&str>) -> Option<String> {
        let n = name.map(wide);
        let mut buf = vec![0u16; 1024];
        let mut size = (buf.len() * 2) as u32;
        let rc = unsafe {
            RegGetValueW(self.0, null(), n.as_ref().map_or(null(), |n| n.as_ptr()), RRF_RT_REG_SZ, null_mut(), buf.as_mut_ptr().cast(), &mut size)
        };
        if rc != ERROR_SUCCESS {
            return None;
        }
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Some(String::from_utf16_lossy(&buf[..len]))
    }

    fn delete_value(&self, name: Option<&str>) {
        let n = name.map(wide);
        unsafe { RegDeleteValueW(self.0, n.as_ref().map_or(null(), |n| n.as_ptr())) };
    }
}

impl Drop for Key {
    fn drop(&mut self) {
        unsafe { RegCloseKey(self.0) };
    }
}

fn delete_tree(path: &str) {
    let p = wide(path);
    unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, p.as_ptr()) };
}
