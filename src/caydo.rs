// SPDX-License-Identifier: GPL-3.0-or-later
//! Perfil de la máquina Caydo CE01 (y compatibles).
//!
//! La CE01 lee PES, DST y EXP desde una memoria USB. Para que el navegador de
//! la máquina vea los archivos conviene:
//!
//! - USB formateado en FAT32 y el archivo en la raíz (o una carpeta como mucho).
//! - Nombre corto en ASCII: letras, dígitos, guion o guion bajo, sin acentos.
//! - Extensión en mayúsculas.
//!
//! Este módulo genera el juego de los tres formatos con nombres seguros para
//! que el usuario no tenga que renombrar nada a mano.

use crate::i18n::{t, tf};
use crate::design::Design;
use crate::formats;

/// Formatos que anuncia la Caydo, en el orden en que se generan.
pub const FORMATS: [&str; 3] = ["pes", "dst", "exp"];

/// Campo de bordado de la CE01, en milímetros (4×4" y 4×9.25").
#[derive(Clone, Copy, Debug)]
pub struct Hoop {
    pub name: &'static str,
    pub width_mm: f32,
    pub height_mm: f32,
}

pub const HOOPS: [Hoop; 2] = [
    Hoop {
        name: "4×4 pulgadas",
        width_mm: 100.0,
        height_mm: 100.0,
    },
    Hoop {
        name: "4×9.25 pulgadas",
        width_mm: 100.0,
        height_mm: 235.0,
    },
];

/// Convierte un nombre de diseño en una base válida para FAT 8.3: ASCII en
/// mayúsculas, sin espacios ni acentos y con 8 caracteres como máximo.
pub fn safe_stem(design: &str) -> String {
    let mut out = String::new();
    for ch in design.chars() {
        let ch = ascii_letter(ch);
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_uppercase());
            if out.len() == 8 {
                break;
            }
        } else if (ch == '-' || ch == '_') && !out.is_empty() && !out.ends_with(['-', '_']) {
            out.push(ch);
        }
        // Espacios, puntos y signos se descartan: sobran en un nombre 8.3.
    }
    let out = out.trim_end_matches(['-', '_']).to_string();
    if out.is_empty() {
        "DISENO".into()
    } else {
        out
    }
}

/// Nombre de archivo para la máquina: `BASE.EXT` en mayúsculas.
pub fn file_name(design: &str, ext: &str) -> String {
    format!(
        "{}.{}",
        safe_stem(design),
        ext.trim_start_matches('.').to_ascii_uppercase()
    )
}

/// Genera PES, DST y EXP con nombres seguros para el USB.
///
/// Se escriben los tres porque la CE01 acepta cualquiera de ellos y así el
/// usuario puede probar el que mejor conserve los colores en su equipo.
pub fn files(design: &Design) -> Result<Vec<(String, Vec<u8>)>, String> {
    if design.stitches.is_empty() {
        return Err(t("El diseño no tiene puntadas").into());
    }
    if design.color_indices.is_empty() {
        return Err(t("El diseño no tiene hilos asignados").into());
    }
    let mut out = Vec::with_capacity(FORMATS.len());
    for ext in FORMATS {
        let bytes = formats::write_any(design, ext)
            .map_err(|e| tf("No se pudo generar {}: {}", &[&format!("{:}", ext.to_uppercase()), &format!("{e:}")]))?;
        out.push((file_name(&design.name, ext), bytes));
    }
    Ok(out)
}

/// ¿El diseño cabe en el campo sin girarlo?
pub fn fits(design: &Design, hoop: Hoop) -> bool {
    fits_size(
        design.stats.width_mm(),
        design.stats.height_mm(),
        hoop.width_mm,
        hoop.height_mm,
    )
}

/// ¿Cabe en el campo tal cual o girado 90°? La máquina puede rotar el diseño.
pub fn fits_rotated(design: &Design, hoop: Hoop) -> bool {
    fits(design, hoop)
        || fits_size(
            design.stats.width_mm(),
            design.stats.height_mm(),
            hoop.height_mm,
            hoop.width_mm,
        )
}

fn fits_size(w: f32, h: f32, hoop_w: f32, hoop_h: f32) -> bool {
    // Medio milímetro de margen para el redondeo de las puntadas.
    w <= hoop_w + 0.5 && h <= hoop_h + 0.5
}

fn ascii_letter(ch: char) -> char {
    match ch {
        'á' | 'à' | 'ä' | 'â' | 'ã' | 'Á' | 'À' | 'Ä' | 'Â' | 'Ã' => 'A',
        'é' | 'è' | 'ë' | 'ê' | 'É' | 'È' | 'Ë' | 'Ê' => 'E',
        'í' | 'ì' | 'ï' | 'î' | 'Í' | 'Ì' | 'Ï' | 'Î' => 'I',
        'ó' | 'ò' | 'ö' | 'ô' | 'õ' | 'Ó' | 'Ò' | 'Ö' | 'Ô' | 'Õ' => 'O',
        'ú' | 'ù' | 'ü' | 'û' | 'Ú' | 'Ù' | 'Ü' | 'Û' => 'U',
        'ñ' | 'Ñ' => 'N',
        'ç' | 'Ç' => 'C',
        _ => ch,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::design;

    #[test]
    fn nombres_seguros_para_fat() {
        assert_eq!(safe_stem("Bordado 1"), "BORDADO1");
        assert_eq!(safe_stem("Diseño niño"), "DISENONI");
        assert_eq!(safe_stem("  --  "), "DISENO");
        assert_eq!(safe_stem("mi-diseño_2"), "MI-DISEN");
        assert_eq!(safe_stem("Ñandú"), "NANDU");
        assert_eq!(file_name("Bordado 1", "pes"), "BORDADO1.PES");
        assert_eq!(file_name("Bordado 1", ".DST"), "BORDADO1.DST");
    }

    #[test]
    fn la_base_nunca_pasa_de_ocho_caracteres() {
        for name in ["Diseño larguísimo", "1234567890123", "a b c d e f g h"] {
            let stem = safe_stem(name);
            assert!(!stem.is_empty());
            assert!(stem.len() <= 8, "{stem} de {name}");
            assert!(stem.is_ascii(), "{stem} debe ser ASCII");
            assert!(
                stem.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'),
                "{stem} tiene caracteres no válidos"
            );
        }
    }

    #[test]
    fn genera_los_tres_formatos_y_se_releen() {
        let mut d = design::sample_design();
        d.name = "Caydo prueba".into();
        let files = files(&d).expect("tres formatos");
        assert_eq!(files.len(), 3);
        assert_eq!(files[0].0, "CAYDOPRU.PES");
        assert_eq!(files[1].0, "CAYDOPRU.DST");
        assert_eq!(files[2].0, "CAYDOPRU.EXP");
        for (name, bytes) in files {
            let ext = name.rsplit_once('.').unwrap().1.to_ascii_lowercase();
            let re = formats::read_any(&ext, &bytes)
                .unwrap_or_else(|e| panic!("{name} no se relee: {e}"));
            assert!(!re.stitches.is_empty(), "{name} sin puntadas");
        }
    }

    #[test]
    fn comprueba_los_campos_de_la_ce01() {
        let mut d = design::Design::default();
        d.stats.min_x = 0.0;
        d.stats.max_x = 90.0;
        d.stats.min_y = 0.0;
        d.stats.max_y = 90.0;
        assert!(fits(&d, HOOPS[0]), "90×90 cabe en 4×4");
        d.stats.max_y = 120.0; // 90×120
        assert!(!fits(&d, HOOPS[0]), "120 mm no cabe en 4×4");
        assert!(!fits_rotated(&d, HOOPS[0]), "120 mm tampoco cabe girado en 4×4");
        assert!(fits(&d, HOOPS[1]), "120 mm cabe en el campo grande");
        d.stats.max_x = 120.0; // 120×90
        d.stats.max_y = 90.0;
        assert!(!fits(&d, HOOPS[1]), "120 de ancho no cabe sin girar");
        assert!(fits_rotated(&d, HOOPS[1]), "120×90 cabe girado en 100×235");
        d.stats.max_x = 240.0;
        d.stats.max_y = 120.0;
        assert!(!fits_rotated(&d, HOOPS[1]), "240 mm supera el campo grande");
    }
}
