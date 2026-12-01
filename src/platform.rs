// SPDX-License-Identifier: GPL-3.0-or-later
//! Utilidades del sistema operativo: abrir archivos o URL con la aplicación
//! predeterminada y enviar una imagen a la impresora.

use crate::i18n::tf;
use std::path::Path;
use std::process::Command;

/// Abre una ruta o URL con la aplicación predeterminada del sistema.
pub fn open_external(target: &str) -> Result<(), String> {
    #[cfg(windows)]
    let mut cmd = {
        let mut c = Command::new("cmd");
        c.args(["/C", "start", ""]).arg(target);
        c
    };
    #[cfg(target_os = "macos")]
    let mut cmd = {
        let mut c = Command::new("open");
        c.arg(target);
        c
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut cmd = {
        let mut c = Command::new("xdg-open");
        c.arg(target);
        c
    };
    cmd.spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// Envía un PNG a la impresora predeterminada.
///
/// En Windows usa la impresión de Paint; en Linux y macOS usa `lp` (CUPS).
/// Si no se puede lanzar la impresión, abre la imagen para hacerlo a mano.
pub fn print_png(path: &Path) -> String {
    #[cfg(windows)]
    let spawned = Command::new("mspaint").arg("/pt").arg(path).spawn();
    #[cfg(not(windows))]
    let spawned = Command::new("lp").arg(path).spawn();

    match spawned {
        Ok(_) => {
            #[cfg(windows)]
            let msg = tf("Enviado a la impresora predeterminada ({})", &[&format!("{:}", path.display())]);
            #[cfg(not(windows))]
            let msg = tf("Enviado a la cola de impresión ({})", &[&format!("{:}", path.display())]);
            msg
        }
        Err(e) => {
            let shown = path.to_string_lossy();
            let _ = open_external(&shown);
            tf("No se pudo imprimir directamente ({}); se abrió la imagen.", &[&format!("{e:}")])
        }
    }
}
