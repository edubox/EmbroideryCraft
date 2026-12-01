// SPDX-License-Identifier: GPL-3.0-or-later
//! Conversión por lotes y nombres automáticos.
//!
//! Recorre una lista de archivos, los abre con `formats::read_any`, los puede
//! dividir por bastidor y los guarda en el formato elegido aplicando un patrón
//! de nombres. El trabajo se ejecuta en un hilo y manda el progreso por canal
//! para que la ventana siga respondiendo.

use crate::i18n::tf;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use crate::formats;
use crate::split;

/// Mensajes que la conversión manda a la interfaz.
#[derive(Clone, Debug)]
pub enum BatchMsg {
    Progress {
        done: usize,
        total: usize,
        line: String,
    },
    Finished {
        ok: usize,
        errors: Vec<String>,
        outputs: Vec<PathBuf>,
    },
}

/// Trabajo de conversión.
#[derive(Clone, Debug)]
pub struct BatchJob {
    pub inputs: Vec<PathBuf>,
    pub output_dir: PathBuf,
    pub format: String,
    pub pattern: String,
    /// (ancho, alto, solape) del bastidor, si se divide.
    pub split: Option<(f32, f32, f32)>,
}

/// Formatos de escritura admitidos.
pub const OUTPUT_FORMATS: &[&str] = &[
    "dst", "exp", "pes", "jef", "vp3", "xxx", "sew", "pcs", "u01",
];

/// Sustituye las variables del patrón de nombres.
///
/// Variables: `{nombre}` (sin extensión), `{n}` (número de archivo),
/// `{nn}` (con dos cifras), `{fila}`, `{col}`, `{formato}`, `{fecha}`.
/// Se aceptan también los alias ingleses `{name}`, `{row}`, `{format}` y
/// `{date}`, que son los que muestran los textos en inglés.
pub fn expand_name(pattern: &str, name: &str, n: usize, row: usize, col: usize, format: &str) -> String {
    let date = fecha_hoy();
    let mut out = pattern.to_string();
    let pairs = [
        ("{nombre}", name.to_string()),
        ("{name}", name.to_string()),
        ("{nn}", format!("{:02}", n)),
        ("{n}", n.to_string()),
        ("{fila}", (row + 1).to_string()),
        ("{row}", (row + 1).to_string()),
        ("{col}", (col + 1).to_string()),
        ("{formato}", format.to_string()),
        ("{format}", format.to_string()),
        ("{fecha}", date.clone()),
        ("{date}", date),
    ];
    for (k, v) in pairs {
        out = out.replace(k, &v);
    }
    // Caracteres no válidos en Windows.
    out = out
        .chars()
        .map(|c| match c {
            '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            _ => c,
        })
        .collect();
    let trimmed = out.trim();
    if trimmed.is_empty() {
        format!("{name}_{n:02}")
    } else {
        trimmed.to_string()
    }
}

fn fecha_hoy() -> String {
    // Sin dependencias de fecha: segundos desde la época → AAAA-MM-DD.
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = secs / 86_400;
    // Algoritmo civil_from_days (Howard Hinnant).
    let z = days as i64 + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}")
}

/// Lee un archivo de bordado por su extensión.
fn read_input(path: &Path) -> Result<crate::design::Design, String> {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    formats::read_any(&ext, &bytes).map_err(|e| format!("{}: {e}", path.display()))
}

/// Ejecuta el trabajo (bloqueante: llamar desde un hilo).
pub fn run(job: BatchJob, tx: Sender<BatchMsg>) {
    let total = job.inputs.len();
    let mut ok = 0usize;
    let mut errors = Vec::new();
    let mut outputs = Vec::new();
    if std::fs::create_dir_all(&job.output_dir).is_err() {
        let _ = tx.send(BatchMsg::Finished {
            ok: 0,
            errors: vec![tf("No se pudo crear la carpeta de salida: {}", &[&format!("{:}", job.output_dir.display())])],
            outputs,
        });
        return;
    }
    let format = job.format.trim_start_matches('.').to_ascii_lowercase();
    for (i, input) in job.inputs.iter().enumerate() {
        let name = input
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "diseno".into());
        let result = read_input(input).and_then(|design| {
            let parts = match job.split {
                Some((w, h, ov)) => split::split_design(&design, (w, h), ov),
                None => vec![design],
            };
            let mut written = 0usize;
            for part in parts {
                let out_name = if job.split.is_some() {
                    // Fila/columna salen del nombre que añade `split_design`.
                    let (row, col) = parse_fc(&part.name).unwrap_or((0, 0));
                    expand_name(&job.pattern, &name, i + 1, row, col, &format)
                } else {
                    expand_name(&job.pattern, &name, i + 1, 0, 0, &format)
                };
                let file = job.output_dir.join(format!("{out_name}.{format}"));
                let bytes = formats::write_any(&part, &format)?;
                std::fs::write(&file, bytes).map_err(|e| format!("{}: {e}", file.display()))?;
                outputs.push(file);
                written += 1;
            }
            Ok(written)
        });
        match result {
            Ok(n) => {
                ok += n.max(1);
                let _ = tx.send(BatchMsg::Progress {
                    done: i + 1,
                    total,
                    line: tf("OK  {}  →  {} archivo(s)", &[&format!("{name:}"), &format!("{n:}")]),
                });
            }
            Err(e) => {
                errors.push(e.clone());
                let _ = tx.send(BatchMsg::Progress {
                    done: i + 1,
                    total,
                    line: tf("ERROR  {}", &[&format!("{e:}")]),
                });
            }
        }
    }
    let _ = tx.send(BatchMsg::Finished {
        ok,
        errors,
        outputs,
    });
}

/// Extrae fila y columna de un nombre acabado en `F3C2`.
fn parse_fc(name: &str) -> Option<(usize, usize)> {
    let idx = name.rfind('F')?;
    let rest = &name[idx + 1..];
    let (fila, col) = rest.split_once('C')?;
    let fila: usize = fila.parse().ok()?;
    let col: usize = col.parse().ok()?;
    Some((fila.saturating_sub(1), col.saturating_sub(1)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patron_de_nombres_sustituye_variables() {
        let s = expand_name("{nombre}_F{fila}C{col}_{nn}", "rosa", 7, 0, 2, "dst");
        assert_eq!(s, "rosa_F1C3_07");
    }

    #[test]
    fn patron_vacio_usa_nombre_y_numero() {
        assert_eq!(expand_name("   ", "flor", 3, 0, 0, "pes"), "flor_03");
    }

    #[test]
    fn caracteres_invalidos_se_sustituyen() {
        let s = expand_name("a/b:c*", "x", 1, 0, 0, "dst");
        assert!(!s.contains('/') && !s.contains(':') && !s.contains('*'));
    }

    #[test]
    fn fecha_tiene_formato_iso() {
        let f = fecha_hoy();
        assert_eq!(f.len(), 10);
        assert_eq!(&f[4..5], "-");
    }

    #[test]
    fn parse_fc_lee_fila_y_columna() {
        assert_eq!(parse_fc("diseño F2C5"), Some((1, 4)));
        assert_eq!(parse_fc("sin datos"), None);
    }

    #[test]
    fn lote_convierte_y_nombra_archivos() {
        let dir = std::env::temp_dir().join("ec-batch-test");
        let out = dir.join("out");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let d = crate::design::sample_design();
        let bytes = formats::write_any(&d, "dst").unwrap();
        let input = dir.join("muestra.dst");
        std::fs::write(&input, bytes).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        run(
            BatchJob {
                inputs: vec![input],
                output_dir: out.clone(),
                format: "exp".into(),
                pattern: "{nombre}_{nn}".into(),
                split: None,
            },
            tx,
        );
        let files: Vec<PathBuf> = std::fs::read_dir(&out)
            .unwrap()
            .filter_map(|e| e.ok().map(|e| e.path()))
            .collect();
        assert_eq!(files.len(), 1, "archivos: {files:?}");
        assert!(files[0].to_string_lossy().ends_with("muestra_01.exp"));
        // Hay un mensaje de fin con un archivo convertido.
        let mut ok = 0;
        while let Ok(m) = rx.try_recv() {
            if let BatchMsg::Finished { ok: n, .. } = m {
                ok = n;
            }
        }
        assert_eq!(ok, 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
