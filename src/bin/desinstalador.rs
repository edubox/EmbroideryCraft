// SPDX-License-Identifier: GPL-3.0-or-later
//! Desinstalador de EmbroideryCraft para Windows.
//!
//! Lo copia el instalador dentro de la carpeta de instalación y se registra en
//! «Aplicaciones instaladas». Solo actúa si la entrada del registro apunta a
//! esa misma carpeta, así que ejecutarlo desde una copia portable no borra
//! nada.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(windows)]
#[allow(dead_code)]
#[path = "comun/mod.rs"]
mod comun;

#[cfg(windows)]
fn main() {
    use std::path::{Path, PathBuf};

    let directory = std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."));

    let info = match comun::uninstall_info(&directory) {
        Ok(info) => info,
        Err(error) => {
            comun::message::error(&error, "Desinstalar EmbroideryCraft");
            return;
        }
    };

    let version = info
        .version
        .as_ref()
        .map(|version| format!(" {version}"))
        .unwrap_or_default();
    let question = format!(
        "¿Desinstalar EmbroideryCraft{version}?\n\nSe eliminarán los archivos de:\n{}\n\nTus diseños, preferencias y lista de recientes no se tocarán.",
        info.directory.display()
    );
    if !comun::message::confirm(&question, "Desinstalar EmbroideryCraft") {
        return;
    }

    match comun::remove_installation(&info) {
        Ok(warnings) => {
            let mut text = format!(
                "EmbroideryCraft{version} se ha desinstalado.\n\nLa carpeta se eliminará en unos segundos."
            );
            if !warnings.is_empty() {
                text.push_str("\n\nAvisos:");
                for warning in warnings {
                    text.push_str("\n- ");
                    text.push_str(&warning);
                }
            }
            comun::message::info(&text, "Desinstalar EmbroideryCraft");

            if let Err(error) = comun::schedule_delete(&info.directory) {
                comun::message::error(
                    &format!(
                        "No se pudo programar el borrado de la carpeta:\n{error}\n\nPuedes borrarla manualmente:\n{}",
                        info.directory.display()
                    ),
                    "Desinstalar EmbroideryCraft",
                );
            }
        }
        Err(error) => {
            comun::message::error(
                &format!("No se pudo desinstalar EmbroideryCraft:\n{error}"),
                "Desinstalar EmbroideryCraft",
            );
        }
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("El desinstalador solo está disponible en Windows.");
}
