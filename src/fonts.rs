// SPDX-License-Identifier: GPL-3.0-or-later
//! Registro de fuentes para Lettering: las tres incrustadas más las tipografías
//! del sistema (TTF/OTF). Los nombres se leen de la tabla `name` del archivo; el
//! contenido se carga solo cuando se usa la fuente y queda en caché.

use crate::i18n::{t, tf};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

/// Fuentes incluidas en el ejecutable (licencia OFL).
const EMBEDDED: [(&str, &[u8]); 3] = [
    (
        "Noto Sans",
        include_bytes!("../assets/fonts/NotoSans-Regular.ttf"),
    ),
    (
        "Noto Sans Negrita",
        include_bytes!("../assets/fonts/NotoSans-Bold.ttf"),
    ),
    (
        "Noto Serif",
        include_bytes!("../assets/fonts/NotoSerif-Regular.ttf"),
    ),
];

enum Source {
    Embedded(&'static [u8]),
    System(PathBuf),
}

struct Entry {
    name: String,
    source: Source,
}

static REGISTRY: OnceLock<Vec<Entry>> = OnceLock::new();
static CACHE: OnceLock<Mutex<HashMap<usize, Arc<Vec<u8>>>>> = OnceLock::new();
/// Fuentes convertidas por el usuario en esta sesión, al final del registro.
static EXTRA: OnceLock<Mutex<Vec<(&'static str, PathBuf)>>> = OnceLock::new();

fn extras() -> &'static Mutex<Vec<(&'static str, PathBuf)>> {
    EXTRA.get_or_init(|| Mutex::new(Vec::new()))
}

/// Devuelve el registro, escaneando las carpetas de fuentes la primera vez.
fn registry() -> &'static Vec<Entry> {
    REGISTRY.get_or_init(|| {
        let mut entries: Vec<Entry> = EMBEDDED
            .iter()
            .map(|(name, data)| Entry {
                name: (*name).to_string(),
                source: Source::Embedded(data),
            })
            .collect();
        let mut seen: HashSet<String> = entries
            .iter()
            .map(|e| e.name.to_lowercase())
            .collect();
        let mut system: Vec<Entry> = Vec::new();
        for dir in system_font_dirs() {
            collect_dir(&dir, 0, &mut system);
        }
        system.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        for e in system {
            if seen.insert(e.name.to_lowercase()) {
                entries.push(e);
            }
        }
        entries
    })
}

/// Número total de fuentes disponibles (incrustadas + sistema + usuario).
pub fn count() -> usize {
    registry().len() + extras().lock().map(|v| v.len()).unwrap_or(0)
}

/// Nombre legible de la fuente `idx`. Fuera de rango devuelve la primera.
pub fn name(idx: usize) -> &'static str {
    let base = registry().len();
    if idx < base {
        return registry()[idx].name.as_str();
    }
    extras()
        .lock()
        .ok()
        .and_then(|v| v.get(idx - base).map(|(n, _)| *n))
        .unwrap_or(registry()[0].name.as_str())
}

/// Bytes de la fuente `idx`, cargados y cacheados bajo demanda.
pub fn bytes(idx: usize) -> Option<Arc<Vec<u8>>> {
    let load = |key: usize, path: &Path| -> Option<Arc<Vec<u8>>> {
        let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
        if let Some(found) = cache.lock().ok()?.get(&key) {
            return Some(found.clone());
        }
        let data = std::fs::read(path).ok()?;
        if data.len() < 12 {
            return None;
        }
        let arc = Arc::new(data);
        if let Ok(mut map) = cache.lock() {
            map.insert(key, arc.clone());
        }
        Some(arc)
    };
    let base = registry().len();
    if idx < base {
        match &registry()[idx].source {
            Source::Embedded(data) => return Some(Arc::new(data.to_vec())),
            Source::System(path) => return load(idx, path),
        }
    }
    let path = extras().lock().ok()?.get(idx - base)?.1.clone();
    load(idx, &path)
}

/// Copia una tipografía del usuario a la carpeta de fuentes y la registra.
/// Devuelve el índice para usarla en Lettering.
pub fn add_file(path: &Path) -> Result<usize, String> {
    let dir = custom_font_dir().ok_or(t("No hay carpeta de usuario para fuentes"))?;
    std::fs::create_dir_all(&dir)
        .map_err(|e| tf("No se pudo crear {}: {}", &[&format!("{:}", dir.display()), &format!("{e:}")]))?;
    let file_name = path
        .file_name()
        .ok_or(t("La ruta de la fuente no tiene nombre"))?;
    let dest = dir.join(file_name);
    if path != dest {
        std::fs::copy(path, &dest)
            .map_err(|e| tf("No se pudo copiar la fuente: {}", &[&format!("{e:}")]))?;
    }
    let (family, style) =
        read_font_names(&dest).ok_or(t("El archivo no parece una tipografía TTF/OTF"))?;
    let name = if style.is_empty() || style.eq_ignore_ascii_case("regular") {
        family
    } else {
        format!("{family} {style}")
    };
    Ok(register_extra(name, dest))
}

/// Registra una fuente ya disponible en disco en esta sesión.
pub fn register_extra(name: String, path: PathBuf) -> usize {
    let leaked: &'static str = Box::leak(name.into_boxed_str());
    let mut v = extras().lock().unwrap_or_else(|e| e.into_inner());
    v.push((leaked, path));
    registry().len() + v.len() - 1
}

/// Carpeta donde «Convertir fuente TrueType» copia las tipografías del usuario.
fn custom_font_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    let dir = std::env::var_os("APPDATA")
        .map(|p| PathBuf::from(p).join("EmbroideryCraft").join("fuentes"));
    #[cfg(not(target_os = "windows"))]
    let dir = std::env::var_os("HOME").map(|p| {
        PathBuf::from(p)
            .join(".local")
            .join("share")
            .join("EmbroideryCraft")
            .join("fuentes")
    });
    dir
}

/// Carpetas donde buscar tipografías instaladas, por plataforma.
fn system_font_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    #[cfg(target_os = "windows")]
    {
        if let Ok(win) = std::env::var("WINDIR") {
            dirs.push(PathBuf::from(win).join("Fonts"));
        }
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            dirs.push(
                PathBuf::from(local).join("Microsoft").join("Windows").join("Fonts"),
            );
        }
    }
    #[cfg(target_os = "macos")]
    {
        dirs.push(PathBuf::from("/System/Library/Fonts"));
        dirs.push(PathBuf::from("/Library/Fonts"));
        if let Ok(home) = std::env::var("HOME") {
            dirs.push(PathBuf::from(home).join("Library").join("Fonts"));
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        dirs.push(PathBuf::from("/usr/share/fonts"));
        dirs.push(PathBuf::from("/usr/local/share/fonts"));
        if let Ok(home) = std::env::var("HOME") {
            dirs.push(PathBuf::from(&home).join(".local").join("share").join("fonts"));
            dirs.push(PathBuf::from(&home).join(".fonts"));
        }
    }
    if let Some(custom) = custom_font_dir() {
        dirs.push(custom);
    }
    dirs
}

fn collect_dir(dir: &Path, depth: usize, out: &mut Vec<Entry>) {
    if depth > 3 || out.len() > 500 {
        return;
    }
    let Ok(read) = std::fs::read_dir(dir) else {
        return;
    };
    for item in read.flatten() {
        let path = item.path();
        if path.is_dir() {
            collect_dir(&path, depth + 1, out);
            continue;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase());
        if !matches!(ext.as_deref(), Some("ttf") | Some("otf")) {
            continue;
        }
        if let Some((family, style)) = read_font_names(&path) {
            let name = if style.is_empty()
                || style.eq_ignore_ascii_case("regular")
                || style.eq_ignore_ascii_case("normal")
            {
                family
            } else {
                format!("{family} {style}")
            };
            out.push(Entry {
                name,
                source: Source::System(path),
            });
            if out.len() > 500 {
                return;
            }
        }
    }
}

/// Lee de la tabla `name` la familia y el estilo. Solo cabecera + tabla de
/// directorio + tabla `name`, para no cargar cada archivo completo.
fn read_font_names(path: &Path) -> Option<(String, String)> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = std::fs::File::open(path).ok()?;
    let mut head = [0u8; 12];
    file.read_exact(&mut head).ok()?;
    let num_tables = u16::from_be_bytes([head[4], head[5]]) as usize;
    if num_tables == 0 || num_tables > 512 {
        return None;
    }
    let mut dir = vec![0u8; num_tables * 16];
    file.read_exact(&mut dir).ok()?;
    let mut name_pos = None;
    for k in 0..num_tables {
        let o = k * 16;
        if &dir[o..o + 4] == b"name" {
            let offset = be32(&dir[o + 8..o + 12]) as u64;
            let length = be32(&dir[o + 12..o + 16]) as usize;
            name_pos = Some((offset, length.min(131_072)));
            break;
        }
    }
    let (offset, length) = name_pos?;
    file.seek(SeekFrom::Start(offset)).ok()?;
    let mut table = vec![0u8; length];
    file.read_exact(&mut table).ok()?;
    parse_name_table(&table)
}

fn parse_name_table(t: &[u8]) -> Option<(String, String)> {
    if t.len() < 6 {
        return None;
    }
    let count = be16(&t[2..4]) as usize;
    let string_off = be16(&t[4..6]) as usize;
    let mut family: Option<(u8, String)> = None;
    let mut style: Option<(u8, String)> = None;
    for k in 0..count {
        let r = 6 + k * 12;
        if r + 12 > t.len() {
            break;
        }
        let platform = be16(&t[r..r + 2]);
        let encoding = be16(&t[r + 2..r + 4]);
        let language = be16(&t[r + 4..r + 6]);
        let id = be16(&t[r + 6..r + 8]);
        let len = be16(&t[r + 8..r + 10]) as usize;
        let off = be16(&t[r + 10..r + 12]) as usize;
        if !matches!(id, 1 | 2 | 16 | 17) {
            continue;
        }
        let start = string_off + off;
        if start + len > t.len() {
            continue;
        }
        let raw = &t[start..start + len];
        let text = if platform == 3 || platform == 0 {
            decode_utf16be(raw)
        } else if platform == 1 && encoding == 0 {
            raw.iter()
                .take_while(|b| **b != 0)
                .map(|b| *b as char)
                .collect()
        } else {
            continue;
        };
        let text = text.trim().to_string();
        if text.is_empty() {
            continue;
        }
        // Prioridad: Windows español/inglés > Unicode > otros idiomas.
        let prio = if platform == 3 && (language == 0x409 || language == 0) {
            0
        } else if platform == 3 {
            1
        } else {
            2
        };
        match id {
            16 => {
                if family.as_ref().map(|(p, _)| prio < *p).unwrap_or(true) {
                    family = Some((prio, text));
                }
            }
            1 => {
                if family.as_ref().map(|(p, _)| prio <= *p).unwrap_or(true) {
                    family = Some((prio, text));
                }
            }
            17 => {
                if style.as_ref().map(|(p, _)| prio < *p).unwrap_or(true) {
                    style = Some((prio, text));
                }
            }
            _ => {
                if style.as_ref().map(|(p, _)| prio <= *p).unwrap_or(true) {
                    style = Some((prio, text));
                }
            }
        }
    }
    let family = family?.1;
    let style = style.map(|(_, s)| s).unwrap_or_default();
    Some((family, style))
}

fn decode_utf16be(raw: &[u8]) -> String {
    let units: Vec<u16> = raw
        .chunks_exact(2)
        .map(|c| u16::from_be_bytes([c[0], c[1]]))
        .collect();
    String::from_utf16_lossy(&units)
}

fn be16(b: &[u8]) -> u16 {
    u16::from_be_bytes([b[0], b[1]])
}

fn be32(b: &[u8]) -> u32 {
    u32::from_be_bytes([b[0], b[1], b[2], b[3]])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn las_tres_incrustadas_estan_primero_y_tienen_bytes() {
        let n = count();
        assert!(n >= 3, "debe haber al menos las tres fuentes incrustadas");
        assert_eq!(name(0), "Noto Sans");
        assert_eq!(name(1), "Noto Sans Negrita");
        assert_eq!(name(2), "Noto Serif");
        for i in 0..3 {
            let data = bytes(i).expect("fuente incrustada disponible");
            assert!(data.len() > 1000, "la fuente {i} no debería estar vacía");
        }
        for i in 0..n {
            assert!(!name(i).trim().is_empty(), "nombre vacío en la fuente {i}");
        }
    }

    #[test]
    fn un_indice_fuera_de_rango_cae_a_la_primera() {
        assert_eq!(name(count() + 10), "Noto Sans");
        assert!(bytes(count() + 10).is_none());
    }

    #[test]
    fn lee_la_tabla_name_de_un_ttf() {
        let data = bytes(0).unwrap();
        let dir = std::env::temp_dir().join("ec-font-name-test.ttf");
        std::fs::write(&dir, data.as_slice()).unwrap();
        let (family, _style) = read_font_names(&dir).expect("tabla name legible");
        assert_eq!(family, "Noto Sans");
        let _ = std::fs::remove_file(&dir);
    }

    #[test]
    fn registra_una_fuente_extra_al_final() {
        let before = count();
        let data = bytes(0).unwrap();
        let path = std::env::temp_dir().join("ec-extra-font.ttf");
        std::fs::write(&path, data.as_slice()).unwrap();
        let idx = register_extra("Prueba Extra".into(), path);
        assert!(idx >= before, "la fuente extra va al final del registro");
        assert_eq!(name(idx), "Prueba Extra");
        assert!(bytes(idx).expect("bytes de la fuente extra").len() > 1000);
        assert_eq!(count(), idx + 1);
    }
}
