// SPDX-License-Identifier: GPL-3.0-or-later
//! Conexiones a máquinas de bordar (base de F5).
//!
//! Métodos de conexión:
//! - **Stitch Manager**: serie COM directa (Tajima/Barudan, "Standard Serial").
//! - **Connection Manager**: carpeta vigilada (Barudan LEM, Janome MB-4…).
//! - **EmbroideryHub / LAN**: TCP hacia un dispositivo de red.
//! - **Simulador**: para probar el flujo sin hardware.
//!
//! Ajustes serie habituales: 9600 o 38400 baudios, 8 bits de datos,
//! 1 de parada, sin paridad, control de flujo por hardware.

use std::io::Write;
use std::time::Duration;
use crate::i18n::{t, tf};

/// Formatos en los que la app puede escribir (los mismos de `formats::write_any`).
/// Los tres primeros son los que lee la Caydo CE01.
pub const FORMATS: [&str; 9] = [
    "pes", "dst", "exp", "jef", "vp3", "xxx", "sew", "pcs", "u01",
];

/// Longitud máxima de puntada que aceptan los formatos domésticos: un registro
/// DST codifica como mucho 121 unidades de 0,1 mm (12,1 mm). Los objetos
/// Flecos limitan su ancho a este valor para que la máquina no se salte
/// puntadas; con perfiles por máquina en el futuro será el valor del perfil
/// activo.
pub const MAX_STITCH_MM: f32 = 12.1;

/// Tipo de enlace con la máquina.
#[derive(Clone, PartialEq, Debug)]
pub enum LinkKind {
    /// Puerto serie COM directo (Stitch Manager).
    Serial { port: String, baud: u32 },
    /// TCP/IP (estilo EmbroideryHub / máquinas de red).
    Tcp { host: String, port: u16 },
    /// Carpeta vigilada (estilo Connection Manager).
    Folder { path: String },
    /// Simulador: no toca hardware, solo cuenta bytes.
    Simulator,
}

impl LinkKind {
    pub fn label(&self) -> &'static str {
        match self {
            LinkKind::Serial { .. } => t("Serie (COM)"),
            LinkKind::Tcp { .. } => t("TCP / LAN"),
            LinkKind::Folder { .. } => t("Carpeta vigilada"),
            LinkKind::Simulator => t("Simulador"),
        }
    }

    /// Resumen corto de la configuración ("COM3 @ 38400", "192.168.1.10:9000"…).
    pub fn detail(&self) -> String {
        match self {
            LinkKind::Serial { port, baud } => format!("{} @ {}", port, baud),
            LinkKind::Tcp { host, port } => format!("{}:{}", host, port),
            LinkKind::Folder { path } => path.clone(),
            LinkKind::Simulator => t("sin hardware").into(),
        }
    }
}

/// Conexión configurada (equivale a una entrada de Hardware Setup).
#[derive(Clone, PartialEq, Debug)]
pub struct MachineConnection {
    pub name: String,
    pub kind: LinkKind,
    /// Formato de archivo que espera la máquina ("dst", "pes", "exp"…).
    pub format: String,
    /// Enviar sin confirmar (casilla "Auto Download" del original).
    pub auto_download: bool,
}

impl MachineConnection {
    pub fn new_simulator() -> Self {
        MachineConnection {
            name: t("Simulador de máquina").into(),
            kind: LinkKind::Simulator,
            format: "dst".into(),
            auto_download: true,
        }
    }

    /// Conexión preparada para la Caydo CE01: memoria USB (carpeta) y PES.
    ///
    /// La CE01 lee PES, DST y EXP; PES es el que conserva los colores, así que
    /// es el formato por defecto. El usuario puede cambiarlo en la conexión.
    pub fn new_caydo(folder: String) -> Self {
        MachineConnection {
            name: t("Caydo (USB)").into(),
            kind: LinkKind::Folder { path: folder },
            format: "pes".into(),
            auto_download: true,
        }
    }
}

/// Ajustes serie fijos del original (8N1 + handshake hardware).
fn open_serial(port: &str, baud: u32) -> Result<Box<dyn serialport::SerialPort>, String> {
    serialport::new(port, baud)
        .data_bits(serialport::DataBits::Eight)
        .stop_bits(serialport::StopBits::One)
        .parity(serialport::Parity::None)
        .flow_control(serialport::FlowControl::Hardware)
        .timeout(Duration::from_secs(10))
        .open()
        .map_err(|e| tf("No se pudo abrir {}: {}", &[&format!("{:}", port), &format!("{:}", e)]))
}

/// Escribe en trozos de 256 bytes e informa del progreso (0.0–1.0). El
/// callback devuelve `false` para abortar el envío.
fn write_chunked<F>(
    bytes: &[u8],
    mut write: F,
    progress: &mut dyn FnMut(f32) -> bool,
) -> Result<(), String>
where
    F: FnMut(&[u8]) -> Result<(), String>,
{
    let total = bytes.len().max(1) as f32;
    let mut done = 0usize;
    for chunk in bytes.chunks(256) {
        write(chunk)?;
        done += chunk.len();
        if !progress(done as f32 / total) {
            return Err(t("Envío cancelado").into());
        }
    }
    Ok(())
}

/// Igual que `send`, pero permite mostrar progreso y cancelar el envío.
/// `name` es el nombre del diseño: en carpetas/USB se convierte en un nombre
/// corto compatible con las máquinas (8.3, ASCII y extensión en mayúsculas).
pub fn send_with(
    conn: &MachineConnection,
    bytes: &[u8],
    name: &str,
    progress: &mut dyn FnMut(f32) -> bool,
) -> Result<String, String> {
    if !progress(0.0) {
        return Err(t("Envío cancelado").into());
    }
    match &conn.kind {
        LinkKind::Serial { port, baud } => {
            let mut sp = open_serial(port, *baud)?;
            write_chunked(
                bytes,
                |chunk| {
                    sp.write_all(chunk)
                        .map_err(|e| tf("Error de escritura en {}: {}", &[&format!("{:}", port), &format!("{:}", e)]))
                },
                progress,
            )?;
            sp.flush().map_err(|e| e.to_string())?;
            Ok(tf("{} bytes enviados por {} a {} baudios", &[&format!("{:}", bytes.len()), &format!("{:}", port), &format!("{:}", baud)]))
        }
        LinkKind::Tcp { host, port } => {
            let mut s = std::net::TcpStream::connect((host.as_str(), *port))
                .map_err(|e| tf("No se pudo conectar a {}: {}", &[&format!("{:}", host), &format!("{:}", e)]))?;
            write_chunked(
                bytes,
                |chunk| s.write_all(chunk).map_err(|e| tf("Error de envío: {}", &[&format!("{:}", e)])),
                progress,
            )?;
            s.flush().map_err(|e| e.to_string())?;
            Ok(tf("{} bytes enviados a {}:{}", &[&format!("{:}", bytes.len()), &format!("{:}", host), &format!("{:}", port)]))
        }
        LinkKind::Folder { path } => {
            std::fs::create_dir_all(path).map_err(|e| tf("Carpeta: {}", &[&format!("{:}", e)]))?;
            if !progress(0.2) {
                return Err(t("Envío cancelado").into());
            }
            // Nombre 8.3: el navegador de la máquina no ve nombres largos,
            // con acentos o con la extensión en minúsculas.
            let file = std::path::Path::new(path).join(crate::caydo::file_name(name, &conn.format));
            std::fs::write(&file, bytes).map_err(|e| tf("Escritura: {}", &[&format!("{:}", e)]))?;
            progress(1.0);
            Ok(tf("Guardado en carpeta vigilada: {}", &[&format!("{:}", file.display())]))
        }
        LinkKind::Simulator => {
            // Simula el handshake para que la barra de progreso sea visible.
            for step in 1..=12 {
                std::thread::sleep(Duration::from_millis(25));
                if !progress(step as f32 / 12.0) {
                    return Err(t("Envío cancelado").into());
                }
            }
            Ok(tf("Simulador: {} bytes recibidos y verificados ({} caracteres de registro DST)", &[&format!("{:}", bytes.len()), &format!("{:}", bytes.len() / 3)]))
        }
    }
}

/// Lista los puertos serie disponibles (COM…).
pub fn list_serial_ports() -> Vec<String> {
    serialport::available_ports()
        .map(|v| v.into_iter().map(|p| p.port_name).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn envio_a_carpeta_escribe_un_nombre_para_la_maquina() {
        let dir = std::env::temp_dir().join(format!("ec-envio-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let conn = MachineConnection::new_caydo(dir.display().to_string());
        let msg = send_with(&conn, b"abc", "Diseño niño 1", &mut |_| true)
            .expect("envío a carpeta");
        assert!(msg.contains("carpeta vigilada"), "{msg}");
        let name = std::fs::read_dir(&dir)
            .expect("carpeta")
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .next()
            .expect("un archivo");
        assert_eq!(name, "DISENONI.PES", "nombre 8.3 y extensión en mayúsculas");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cancelar_aborta_antes_de_escribir() {
        let mut llamadas = 0;
        let res = send_with(
            &MachineConnection::new_simulator(),
            b"x",
            "prueba",
            &mut |_| {
                llamadas += 1;
                false
            },
        );
        assert!(res.is_err());
        assert_eq!(llamadas, 1);
    }
}
