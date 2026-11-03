#![windows_subsystem = "windows"]

//! Visor HEIC: abre fotos de iPhone (HEIC/HEIF) en Windows sin la extensión
//! HEVC de pago, y las convierte a JPG.
//!
//! El mismo ejecutable hace de instalador:
//!   visor-heic.exe                     instala (si no corre desde la carpeta instalada) o abre el visor
//!   visor-heic.exe <foto.heic>         abre la foto
//!   visor-heic.exe --convert <foto>…   convierte a JPG junto al original
//!   visor-heic.exe --install | --uninstall   (con -silent al final: sin cuadros de diálogo)
//!   visor-heic.exe --set-default             elegir Visor HEIC en «Abrir con»

mod install;
mod loader;
mod shortcut;
mod viewer;
mod win;

use std::path::PathBuf;

pub const APP_NAME: &str = "Visor HEIC";

fn main() {
    win::init_process();
    let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let flag = args.first().and_then(|a| a.to_str()).map(str::to_ascii_lowercase);

    match flag.as_deref() {
        Some("--install") => install::run_install(false),
        Some("--install-silent") => install::run_install(true),
        Some("--uninstall") => install::run_uninstall(false),
        Some("--uninstall-silent") => install::run_uninstall(true),
        Some("--set-default") => install::choose_default(std::ptr::null_mut(), None),
        Some("--convert") => convert(&args[1..]),
        _ if args.is_empty() && !install::running_from_install_dir() => install::run_setup_prompt(),
        _ => viewer::run(args.into_iter().next()),
    }
}

/// Verbo «Convertir a JPG» del menú contextual del Explorador.
fn convert(files: &[PathBuf]) {
    let mut errors = Vec::new();
    for f in files {
        let out = f.with_extension("jpg");
        if let Err(e) = heic_core::decode_file(f).and_then(|p| heic_core::save_jpeg(&p, &out, 92)) {
            errors.push(format!("{}: {e}", f.display()));
        }
    }
    if !errors.is_empty() {
        win::message_box(None, &errors.join("\n"), win::MB_ERROR);
    }
}
