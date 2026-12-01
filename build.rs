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
    generar_idiomas();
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

// ---------------------------------------------------------------------------
// Idiomas
// ---------------------------------------------------------------------------

/// Lee `locales/*.lang` y escribe `OUT_DIR/locales_gen.rs` con los catálogos
/// incrustados y la lista de claves usadas con `t()`, `tf()` y `tn()`.
///
/// Formato de un `.lang` (UTF-8):
///
/// ```text
/// [meta]
/// name = English
/// code = en
/// authors = edubox
///
/// [menú Archivo]
/// Abrir… = Open…
/// ```
///
/// Las secciones solo agrupan; la clave es el texto en español y el valor su
/// traducción. `#` inicia un comentario.
fn generar_idiomas() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let dir = manifest.join("locales");
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    println!("cargo:rerun-if-changed=locales");
    println!("cargo:rerun-if-changed=src");

    let mut idiomas: Vec<Idioma> = Vec::new();
    if let Ok(entradas) = fs::read_dir(&dir) {
        for entrada in entradas.flatten() {
            let ruta = entrada.path();
            if ruta.extension().and_then(|e| e.to_str()) != Some("lang") {
                continue;
            }
            match leer_idioma(&ruta) {
                Ok(idioma) => idiomas.push(idioma),
                Err(e) => panic!("{}: {e}", ruta.display()),
            }
        }
    }
    if idiomas.is_empty() {
        panic!("No hay ningún idioma en locales/");
    }
    // Español primero (es la fuente); el resto por código.
    idiomas.sort_by(|a, b| {
        let pa = if a.code == "es" { 0 } else { 1 };
        let pb = if b.code == "es" { 0 } else { 1 };
        pa.cmp(&pb).then_with(|| a.code.cmp(&b.code))
    });

    let mut codigo = String::new();
    codigo.push_str("// Generado por build.rs a partir de locales/*.lang.\n\n");
    codigo.push_str("pub static LANGS: &[LangInfo] = &[\n");
    for idioma in &idiomas {
        codigo.push_str(&format!(
            "    LangInfo {{ code: {:?}, name: {:?}, authors: {:?} }},\n",
            idioma.code, idioma.name, idioma.authors
        ));
    }
    codigo.push_str("];\n\n");
    codigo.push_str("static CATALOGS: &[&[(&str, &str)]] = &[\n");
    for (i, _idioma) in idiomas.iter().enumerate() {
        codigo.push_str(&format!("    CATALOGO_{i},\n"));
    }
    codigo.push_str("];\n\n");
    for (i, idioma) in idiomas.iter().enumerate() {
        codigo.push_str(&format!(
            "static CATALOGO_{i}: &[(&str, &str)] = &[\n"
        ));
        for (clave, valor) in &idioma.entradas {
            codigo.push_str(&format!("    ({clave:?}, {valor:?}),\n"));
        }
        codigo.push_str("];\n\n");
    }

    let mut claves = claves_fuente(&manifest.join("src"));
    claves.sort();
    claves.dedup();
    claves.retain(|k| k.chars().any(|c| c.is_alphabetic()));
    codigo.push_str("#[allow(dead_code)]\npub static SOURCE_KEYS: &[&str] = &[\n");
    for clave in &claves {
        codigo.push_str(&format!("    {clave:?},\n"));
    }
    codigo.push_str("];\n\n");

    codigo.push_str(
        r#"pub fn catalog(code: &str) -> Option<&'static [(&'static str, &'static str)]> {
    LANGS
        .iter()
        .position(|l| l.code == code)
        .map(|i| CATALOGS[i])
}

pub fn lookup(code: &str, key: &str) -> Option<&'static str> {
    let catalogo = catalog(code)?;
    catalogo
        .binary_search_by(|(k, _)| (*k).cmp(key))
        .ok()
        .map(|i| catalogo[i].1)
}
"#,
    );

    fs::write(out_dir.join("locales_gen.rs"), codigo).expect("escribir locales_gen.rs");
}

struct Idioma {
    code: String,
    name: String,
    authors: String,
    entradas: Vec<(String, String)>,
}

fn leer_idioma(ruta: &Path) -> Result<Idioma, String> {
    let texto = fs::read_to_string(ruta).map_err(|e| e.to_string())?;
    let mut code = String::new();
    let mut name = String::new();
    let mut authors = String::new();
    let mut entradas: Vec<(String, String)> = Vec::new();
    let mut seccion = String::from("meta");
    for (n, linea) in texto.lines().enumerate() {
        let linea = linea.trim();
        if linea.is_empty() || linea.starts_with('#') {
            continue;
        }
        if let Some(nombre) = linea.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            seccion = nombre.trim().to_string();
            continue;
        }
        let (clave, valor) = if let Some(p) = linea.find(" = ") {
            (&linea[..p], &linea[p + 3..])
        } else if let Some((c, v)) = linea.split_once('=') {
            (c, v)
        } else {
            return Err(format!("línea {}: falta '='", n + 1));
        };
        let clave = clave.trim();
        let clave = desescapar(clave);
        let valor = desescapar(valor.trim());
        if clave.is_empty() || valor.is_empty() {
            return Err(format!("línea {}: clave o valor vacío", n + 1));
        }
        if seccion == "meta" {
            match clave.as_str() {
                "code" => code = valor,
                "name" => name = valor,
                "authors" => authors = valor,
                otra => return Err(format!("línea {}: metadato desconocido '{otra}'", n + 1)),
            }
        } else {
            if entradas.iter().any(|(k, _)| k == &clave) {
                return Err(format!("línea {}: clave duplicada '{clave}'", n + 1));
            }
            entradas.push((clave.to_string(), valor));
        }
    }
    if code.is_empty() {
        return Err("falta 'code' en [meta]".into());
    }
    if name.is_empty() {
        name = code.clone();
    }
    entradas.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(Idioma {
        code,
        name,
        authors,
        entradas,
    })
}

/// Deshace los escapes habituales de una línea de `.lang`.
fn desescapar(texto: &str) -> String {
    let mut out = String::with_capacity(texto.len());
    let mut chars = texto.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('"') => out.push('"'),
            Some('\\') => out.push('\\'),
            Some('=') => out.push('='),
            Some(otro) => {
                out.push('\\');
                out.push(otro);
            }
            None => out.push('\\'),
        }
    }
    out
}

/// Claves literales pasadas a `t("…")`, `tf("…", …)` y `tn("…", "…", …)`.
fn claves_fuente(dir: &Path) -> Vec<String> {
    let mut claves = Vec::new();
    let mut pendientes = vec![dir.to_path_buf()];
    while let Some(carpeta) = pendientes.pop() {
        let Ok(entradas) = fs::read_dir(&carpeta) else {
            continue;
        };
        for entrada in entradas.flatten() {
            let ruta = entrada.path();
            if ruta.is_dir() {
                pendientes.push(ruta);
                continue;
            }
            if ruta.extension().and_then(|e| e.to_str()) != Some("rs") {
                continue;
            }
            let Ok(texto) = fs::read_to_string(&ruta) else {
                continue;
            };
            for nombre in ["t", "tf", "tn"] {
                let aguja = format!("{nombre}(");
                let mut desde = 0;
                while let Some(pos) = texto[desde..].find(&aguja) {
                    let inicio = desde + pos;
                    desde = inicio + aguja.len();
                    // Debe ser una llamada, no parte de un identificador.
                    if inicio > 0 {
                        let previo = texto[..inicio].chars().next_back().unwrap_or(' ');
                        if previo.is_alphanumeric() || previo == '_' {
                            continue;
                        }
                    }
                    if let Some((primera, resto)) = leer_literal(texto[desde..].trim_start()) {
                        claves.push(primera);
                        if nombre == "tn" {
                            let resto = resto.trim_start();
                            if let Some(resto) = resto.strip_prefix(',') {
                                if let Some((segunda, _)) = leer_literal(resto.trim_start()) {
                                    claves.push(segunda);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    claves
}

/// Lee un literal `"…"` al principio de `texto` y devuelve su contenido
/// desescapado junto con lo que queda detrás.
fn leer_literal(texto: &str) -> Option<(String, &str)> {
    let mut chars = texto.char_indices();
    let (_, primero) = chars.next()?;
    if primero != '"' {
        return None;
    }
    let mut out = String::new();
    while let Some((i, c)) = chars.next() {
        match c {
            '"' => return Some((out, &texto[i + 1..])),
            '\\' => {
                let (_, e) = chars.next()?;
                match e {
                    'n' => out.push('\n'),
                    't' => out.push('\t'),
                    'r' => out.push('\r'),
                    '"' => out.push('"'),
                    '\\' => out.push('\\'),
                    '0' => out.push('\0'),
                    // Continuación de línea de Rust: se omite el salto y la
                    // sangría siguiente.
                    '\n' | '\r' => {
                        while let Some((_, c)) = chars.clone().next() {
                            if c == '\n' || c == '\r' || c.is_whitespace() {
                                chars.next();
                            } else {
                                break;
                            }
                        }
                    }
                    otro => out.push(otro),
                }
            }
            c => out.push(c),
        }
    }
    None
}
