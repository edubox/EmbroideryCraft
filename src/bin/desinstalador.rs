// SPDX-License-Identifier: GPL-3.0-or-later
//! Desinstalador de EmbroideryCraft para Windows.
//!
//! Lo copia el instalador dentro de la carpeta de instalación y se registra en
//! «Aplicaciones instaladas». Solo actúa si la entrada del registro apunta a
//! esa misma carpeta, así que ejecutarlo desde una copia portable no borra
//! nada.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[path = "../i18n.rs"]
#[allow(dead_code)]
mod i18n;

use i18n::{t, tf};

#[cfg(windows)]
#[allow(dead_code)]
#[path = "comun/mod.rs"]
mod comun;

#[cfg(windows)]
fn main() {
    i18n::init();

    use std::path::{Path, PathBuf};

    let directory = std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."));

    let info = match comun::uninstall_info(&directory) {
        Ok(info) => info,
        Err(error) => {
            comun::message::error(&error, t("Desinstalar EmbroideryCraft"));
            return;
        }
    };

    let version = info
        .version
        .as_ref()
        .map(|version| format!(" {version}"))
        .unwrap_or_default();
    let question = tf(
        "¿Desinstalar EmbroideryCraft{}?\n\nSe eliminarán los archivos de:\n{}\n\nTus diseños, preferencias y lista de recientes no se tocarán.",
        &[&version, &info.directory.display().to_string()],
    );
    if !comun::message::confirm(&question, t("Desinstalar EmbroideryCraft")) {
        return;
    }

    match comun::remove_installation(&info) {
        Ok(warnings) => {
            let mut text = tf(
                "EmbroideryCraft{} se ha desinstalado.\n\nLa carpeta se eliminará en unos segundos.",
                &[&version],
            );
            if !warnings.is_empty() {
                text.push_str(&format!("\n\n{}", t("Avisos:")));
                for warning in warnings {
                    text.push_str("\n- ");
                    text.push_str(&warning);
                }
            }
            comun::message::info(&text, t("Desinstalar EmbroideryCraft"));

            if let Err(error) = comun::schedule_delete(&info.directory) {
                comun::message::error(
                    &tf(
                        "No se pudo programar el borrado de la carpeta:\n{}\n\nPuedes borrarla manualmente:\n{}",
                        &[&format!("{error}"), &info.directory.display().to_string()],
                    ),
                    t("Desinstalar EmbroideryCraft"),
                );
            }
        }
        Err(error) => {
            comun::message::error(
                &tf("No se pudo desinstalar EmbroideryCraft:\n{}", &[&format!("{error}")]),
                t("Desinstalar EmbroideryCraft"),
            );
        }
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("{}", t("El desinstalador solo está disponible en Windows."));
}
