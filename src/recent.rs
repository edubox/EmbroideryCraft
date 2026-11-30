// SPDX-License-Identifier: GPL-3.0-or-later
//! Lista de diseños abiertos recientemente y caché de miniaturas.
//!
//! La lista se guarda como rutas (una por línea) en `%APPDATA%/EmbroideryCraft`
//! y cada miniatura se cachea como PNG en `thumbs/<hash>.png`. Si la caché no
//! existe, la entrada se muestra sin imagen hasta que se vuelva a abrir.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

/// Entrada de la lista de recientes.
pub struct Entry {
    pub path: PathBuf,
    /// Nombre visible (nombre de archivo sin extensión).
    pub name: String,
    /// PNG de miniatura cacheado, si existe.
    pub thumb_png: Option<Vec<u8>>,
    /// Puntadas y tamaño en mm, si el archivo se pudo releer.
    pub stats: Option<(usize, f32, f32)>,
    /// Fecha de modificación del archivo.
    pub modified: Option<std::time::SystemTime>,
    /// Tamaño en bytes del archivo.
    pub size: u64,
}

fn config_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
        .or_else(|| std::env::var_os("HOME"))
        .map(|p| PathBuf::from(p).join("EmbroideryCraft"))
}

fn list_path() -> Option<PathBuf> {
    config_dir().map(|d| d.join("recent.txt"))
}

/// Ruta de la miniatura cacheada para un diseño.
pub fn thumb_path(path: &Path) -> Option<PathBuf> {
    let mut h = DefaultHasher::new();
    path.to_string_lossy().to_lowercase().hash(&mut h);
    config_dir().map(|d| d.join("thumbs").join(format!("{:016x}.png", h.finish())))
}

/// Carga la lista, descartando rutas que ya no existen.
pub fn load() -> Vec<Entry> {
    let Some(list) = list_path() else {
        return Vec::new();
    };
    let Ok(text) = std::fs::read_to_string(&list) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for line in text.lines() {
        let p = PathBuf::from(line.trim());
        if p.as_os_str().is_empty() || !p.exists() {
            continue;
        }
        let name = p
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| p.display().to_string());
        if out.iter().any(|e: &Entry| e.path == p) {
            continue;
        }
        let thumb_png = thumb_path(&p).and_then(|t| std::fs::read(t).ok());
        let (stats, size) = match std::fs::read(&p) {
            Ok(bytes) => {
                let ext = p
                    .extension()
                    .map(|e| e.to_string_lossy().to_ascii_lowercase())
                    .unwrap_or_default();
                let stats = crate::formats::read_any(&ext, &bytes)
                    .ok()
                    .map(|d| {
                        (
                            d.stats.stitch_count,
                            d.stats.width_mm(),
                            d.stats.height_mm(),
                        )
                    });
                (stats, bytes.len() as u64)
            }
            Err(_) => (None, 0),
        };
        let modified = p.metadata().and_then(|m| m.modified()).ok();
        out.push(Entry {
            path: p,
            name,
            thumb_png,
            stats,
            modified,
            size,
        });
    }
    out.truncate(8);
    out
}

/// Guarda la lista de rutas y actualiza la caché de miniatura.
pub fn remember(path: &Path, thumb_png: Option<&[u8]>) {
    if let Some(t) = thumb_path(path) {
        if let Some(bytes) = thumb_png {
            if let Some(dir) = t.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = std::fs::write(&t, bytes);
        }
    }
    let mut paths = load()
        .into_iter()
        .map(|e| e.path)
        .filter(|p| p != path)
        .collect::<Vec<_>>();
    paths.insert(0, path.to_path_buf());
    paths.truncate(8);
    let Some(list) = list_path() else {
        return;
    };
    if let Some(dir) = list.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let text = paths
        .iter()
        .map(|p| p.display().to_string())
        .collect::<Vec<_>>()
        .join("\n");
    let _ = std::fs::write(list, text);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_miniatura_depende_de_la_ruta() {
        let a = thumb_path(Path::new("C:/Disenos/uno.dst"));
        let b = thumb_path(Path::new("C:/Disenos/uno.dst"));
        let c = thumb_path(Path::new("C:/Disenos/dos.dst"));
        if let (Some(a), Some(b), Some(c)) = (a, b, c) {
            assert_eq!(a, b);
            assert_ne!(a, c);
        }
    }
}
