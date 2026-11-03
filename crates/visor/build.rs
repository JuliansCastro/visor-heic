//! Incrusta el proveedor de miniaturas (heic-thumb.dll) en el ejecutable para
//! que el instalador sea un único archivo. build.ps1 compila primero la DLL y
//! pasa su ruta en HEIC_THUMB_DLL; sin ella el instalador omite las miniaturas.

use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-env-changed=HEIC_THUMB_DLL");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("heic-thumb.dll");
    match std::env::var_os("HEIC_THUMB_DLL") {
        Some(dll) => {
            println!("cargo:rerun-if-changed={}", dll.to_string_lossy());
            std::fs::copy(&dll, &out).expect("HEIC_THUMB_DLL no apunta a una DLL válida");
        }
        None => std::fs::write(&out, b"").unwrap(),
    }
}
