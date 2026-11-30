// SPDX-License-Identifier: GPL-3.0-or-later
//! Incrusta el icono y los metadatos de versión en los ejecutables de Windows.
//!
//! Usa `windres` (MinGW) si está disponible y, si no, `rc.exe` (SDK de
//! Windows, cadena MSVC); si no hay ninguno, compila sin recursos para no
//! romper el build. La versión se toma de `CARGO_PKG_VERSION`, así que no hay
//! que tocar el `.rc`.
//!
//! Cada binario recibe su propio nombre de archivo original y descripción:
//! el programa, el instalador y el desinstalador comparten icono, pero no
//! deben aparecer como el mismo ejecutable en el Explorador ni en el
//! Administrador de tareas.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

struct Recurso<'a> {
    bin: &'a str,
    original: &'a str,
    interno: &'a str,
    descripcion: &'a str,
}

const RECURSOS: &[Recurso<'static>] = &[
    Recurso {
        bin: "embroiderycraft",
        original: "EmbroideryCraft.exe",
        interno: "embroiderycraft",
        descripcion: "EmbroideryCraft",
    },
    Recurso {
        bin: "instalador",
        original: "Instalar EmbroideryCraft.exe",
        interno: "instalador",
        descripcion: "Instalador de EmbroideryCraft",
    },
    Recurso {
        bin: "desinstalador",
        original: "Desinstalar EmbroideryCraft.exe",
        interno: "desinstalador",
        descripcion: "Desinstalador de EmbroideryCraft",
    },
    Recurso {
        bin: "minimal",
        original: "EmbroideryCraft.exe",
        interno: "embroiderycraft",
        descripcion: "EmbroideryCraft (diagnostico)",
    },
];

fn main() {
    println!("cargo:rerun-if-changed=assets/brand/embroiderycraft.ico");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let icon = manifest.join("assets/brand/embroiderycraft.ico");
    if !icon.is_file() {
        return;
    }
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let version = env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".into());
    let mut parts = version.split('.').map(|p| p.parse::<u16>().unwrap_or(0));
    let (major, minor) = (parts.next().unwrap_or(0), parts.next().unwrap_or(1));
    let patch = parts.next().unwrap_or(0);
    // windres acepta rutas con "/" aunque la ruta sea absoluta de Windows.
    let icon = icon.display().to_string().replace('\\', "/");

    for recurso in RECURSOS {
        if let Some(objeto) = compilar_recurso(
            &out_dir,
            &icon,
            &version,
            (major, minor, patch),
            recurso,
        ) {
            println!(
                "cargo:rustc-link-arg-bin={}={}",
                recurso.bin,
                objeto.display()
            );
        }
    }
}

fn compilar_recurso(
    out_dir: &Path,
    icon: &str,
    version: &str,
    (major, minor, patch): (u16, u16, u16),
    recurso: &Recurso<'_>,
) -> Option<PathBuf> {
    let rc = format!(
        r#"1 ICON "{icon}"
1 VERSIONINFO
 FILEVERSION {major},{minor},{patch},0
 PRODUCTVERSION {major},{minor},{patch},0
 FILEFLAGSMASK 0x3fL
 FILEFLAGS 0x0L
 FILEOS 0x40004L
 FILETYPE 0x1L
 FILESUBTYPE 0x0L
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904b0"
        BEGIN
            VALUE "CompanyName", "edubox"
            VALUE "FileDescription", "{}"
            VALUE "FileVersion", "{version}"
            VALUE "InternalName", "{}"
            VALUE "OriginalFilename", "{}"
            VALUE "ProductName", "EmbroideryCraft"
            VALUE "ProductVersion", "{version}"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x409, 1200
    END
END
"#,
        recurso.descripcion, recurso.interno, recurso.original
    );
    let rc_path = out_dir.join(format!("app-{}.rc", recurso.bin));
    fs::write(&rc_path, rc).ok()?;

    // MinGW: windres produce un objeto COFF que se enlaza directamente.
    let object = out_dir.join(format!("app-{}.o", recurso.bin));
    let windres = env::var("WINDRES").unwrap_or_else(|_| "windres".into());
    let built = Command::new(windres)
        .arg("-O")
        .arg("coff")
        .arg("-o")
        .arg(&object)
        .arg(&rc_path)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if built {
        return Some(object);
    }

    // MSVC: rc.exe genera un `.res` que link.exe enlaza directamente.
    let res = out_dir.join(format!("app-{}.res", recurso.bin));
    let rc_exe = env::var("RC").unwrap_or_else(|_| "rc".into());
    let built = Command::new(rc_exe)
        .arg("/nologo")
        .arg("/fo")
        .arg(&res)
        .arg(&rc_path)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if built {
        return Some(res);
    }

    None
}
