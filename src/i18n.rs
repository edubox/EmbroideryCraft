// SPDX-License-Identifier: GPL-3.0-or-later
//! Traducciones de la interfaz.
//!
//! Cada idioma vive en `locales/<código>.lang`, con una línea por texto:
//!
//! ```text
//! [meta]
//! name = English
//! code = en
//! authors = edubox
//!
//! [menú Archivo]
//! Abrir… = Open…
//! ```
//!
//! La clave es el propio texto en español (estilo *gettext*): así una
//! traducción se lee y se revisa sin consultar el código. `build.rs` descubre
//! los ficheros, los incrusta en el binario y genera los catálogos.
//!
//! Para añadir un idioma basta con crear `locales/xx.lang` y traducir los
//! valores; aparece solo en `Ventana → Idioma`. Si falta una traducción se usa
//! el inglés y, en último término, el texto español.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

include!(concat!(env!("OUT_DIR"), "/locales_gen.rs"));

/// Metadatos de un idioma disponible.
#[derive(Clone, Copy)]
pub struct LangInfo {
    /// Código corto (`es`, `en`, …).
    pub code: &'static str,
    /// Nombre nativo que se muestra en el selector.
    pub name: &'static str,
    /// Autores de la traducción (texto libre).
    pub authors: &'static str,
}

static ACTIVE: AtomicUsize = AtomicUsize::new(0);

/// Idiomas incrustados, con el español primero.
pub fn languages() -> &'static [LangInfo] {
    LANGS
}

/// Idioma activo.
pub fn current() -> LangInfo {
    let i = ACTIVE
        .load(Ordering::Relaxed)
        .min(LANGS.len().saturating_sub(1));
    LANGS.get(i).copied().unwrap_or(LangInfo {
        code: "es",
        name: "Español",
        authors: "",
    })
}

/// Cambia el idioma activo y lo recuerda para la próxima vez.
pub fn set(code: &str) {
    if let Some(i) = LANGS.iter().position(|l| l.code == code) {
        ACTIVE.store(i, Ordering::Relaxed);
        save(code);
    }
}

/// Idioma guardado por el usuario, o el del sistema, o español.
pub fn init() {
    let code = saved().or_else(system_language).unwrap_or("es");
    if let Some(i) = LANGS.iter().position(|l| l.code == code) {
        ACTIVE.store(i, Ordering::Relaxed);
    }
}

/// Traduce una clave (el texto en español). Devuelve la clave si no hay
/// traducción en el idioma activo ni en inglés.
pub fn t(key: &'static str) -> &'static str {
    let code = current().code;
    // El español es el idioma fuente: la clave ya es el texto correcto.
    if code == "es" {
        return key;
    }
    lookup(code, key)
        .or_else(|| lookup("en", key))
        .unwrap_or(key)
}

/// Traduce y sustituye `{}` por los argumentos, en orden.
pub fn tf(key: &'static str, args: &[&str]) -> String {
    let texto = t(key);
    let mut out = String::with_capacity(texto.len() + 16);
    let mut resto = texto;
    let mut args = args.iter();
    while let Some(pos) = resto.find("{}") {
        out.push_str(&resto[..pos]);
        match args.next() {
            Some(valor) => out.push_str(valor),
            None => out.push_str("{}"),
        }
        resto = &resto[pos + 2..];
    }
    out.push_str(resto);
    out
}

/// Elige singular o plural según el número (es/en: 1 frente al resto).
#[allow(dead_code)]
pub fn tn(one: &'static str, other: &'static str, n: i64) -> String {
    if n == 1 {
        t(one).to_string()
    } else {
        tf(other, &[&n.to_string()])
    }
}

/// Código del idioma del sistema, si es uno de los que hay incrustados.
fn system_language() -> Option<&'static str> {
    #[cfg(windows)]
    {
        use windows::Win32::Globalization::GetUserDefaultUILanguage;
        let primario = unsafe { GetUserDefaultUILanguage() } & 0x3ff;
        let code = match primario {
            0x0a => "es",
            0x09 => "en",
            _ => "en",
        };
        if LANGS.iter().any(|l| l.code == code) {
            return Some(code);
        }
    }
    #[cfg(not(windows))]
    {
        for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
            if let Ok(valor) = std::env::var(var) {
                for code in ["es", "en"] {
                    if valor.starts_with(code) && LANGS.iter().any(|l| l.code == code) {
                        return Some(code);
                    }
                }
            }
        }
    }
    None
}

/// Ruta del fichero donde se guarda el idioma elegido.
fn config_path() -> Option<PathBuf> {
    #[cfg(windows)]
    let base = std::env::var_os("APPDATA").map(PathBuf::from);
    #[cfg(not(windows))]
    let base = std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("share"));
    base.map(|p| p.join("EmbroideryCraft").join("idioma.txt"))
}

fn saved() -> Option<&'static str> {
    let path = config_path()?;
    let text = std::fs::read_to_string(path).ok()?;
    let code = text.trim();
    LANGS.iter().find(|l| l.code == code).map(|l| l.code)
}

fn save(code: &str) {
    let Some(path) = config_path() else { return };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(path, code);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_catalogo_ingles_cubre_todas_las_claves_usadas() {
        let faltan: Vec<&str> = SOURCE_KEYS
            .iter()
            .copied()
            .filter(|k| lookup("en", k).is_none())
            .collect();
        assert!(
            faltan.is_empty(),
            "Faltan {} claves en locales/en.lang:\n{}",
            faltan.len(),
            faltan.join("\n")
        );
    }

    #[test]
    fn los_marcadores_coinciden_con_el_original() {
        for clave in SOURCE_KEYS {
            let Some(trad) = lookup("en", clave) else {
                continue;
            };
            assert_eq!(
                posicionales(clave),
                posicionales(trad),
                "Número de {{}} distinto en: {clave} -> {trad}"
            );
            assert_eq!(
                marcadores(clave),
                marcadores(trad),
                "Marcadores distintos en: {clave} -> {trad}"
            );
        }
    }

    #[test]
    fn ningun_idioma_tiene_valores_vacios() {
        for idioma in LANGS {
            let catalogo = catalog(idioma.code).unwrap_or(&[]);
            for (clave, valor) in catalogo {
                assert!(!valor.trim().is_empty(), "{}: valor vacío en {clave}", idioma.code);
            }
        }
    }

    fn normaliza(nombre: &str) -> &str {
        match nombre {
            "nombre" => "name",
            "fila" => "row",
            "formato" => "format",
            "fecha" => "date",
            otro => otro,
        }
    }

    fn posicionales(texto: &str) -> usize {
        texto.matches("{}").count()
    }

    fn marcadores(texto: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut resto = texto;
        while let Some(ini) = resto.find('{') {
            let Some(fin) = resto[ini..].find('}') else {
                break;
            };
            let nombre = &resto[ini + 1..ini + fin];
            if !nombre.is_empty()
                && nombre
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_')
            {
                out.push(normaliza(nombre).to_string());
            }
            resto = &resto[ini + fin + 1..];
        }
        out.sort();
        out.dedup();
        out
    }
}
