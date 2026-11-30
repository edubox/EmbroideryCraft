// SPDX-License-Identifier: GPL-3.0-or-later
//! Cartas de hilos reales.
//!
//! Los datos proceden de Thread Color Match (CC BY 4.0), que a su vez recopila
//! las cartas de Ink/Stitch (GPL-3.0) y de MakeBead. Se incluyen cuatro cartas
//! de máquina: Isacord, Madeira Rayon, Madeira Polyneon y Sulky Rayon.
//! Los colores en pantalla son aproximados: para trabajo crítico hay que
//! comprobar la carta física.

/// Un hilo de una carta.
#[derive(Clone, Debug, PartialEq)]
pub struct Thread {
    /// Código del fabricante (p. ej. «0015»).
    pub code: String,
    /// Nombre comercial (p. ej. «White»).
    pub name: String,
    /// Color RGB aproximado.
    pub rgb: [u8; 3],
}

/// Carta de hilos de un fabricante/línea.
#[derive(Clone, Debug, PartialEq)]
pub struct Chart {
    pub name: String,
    pub threads: Vec<Thread>,
}

/// CSV empaquetados en el binario: (nombre de la carta, contenido).
const RAW: &[(&str, &str)] = &[
    (
        "Isacord",
        include_str!("../assets/threads/isacord.csv"),
    ),
    (
        "Madeira Rayon",
        include_str!("../assets/threads/madeira-rayon.csv"),
    ),
    (
        "Madeira Polyneon",
        include_str!("../assets/threads/madeira-polyneon.csv"),
    ),
    (
        "Sulky Rayon",
        include_str!("../assets/threads/sulky-rayon.csv"),
    ),
];

/// Devuelve las cartas integradas ya parseadas.
pub fn charts() -> Vec<Chart> {
    RAW.iter()
        .map(|(name, raw)| Chart {
            name: (*name).to_string(),
            threads: parse(raw),
        })
        .collect()
}

/// Parsea un CSV con cabecera `brand,line,code,name,hex,r,g,b,...`.
fn parse(raw: &str) -> Vec<Thread> {
    let mut out = Vec::new();
    for line in raw.lines().skip(1) {
        let f: Vec<&str> = line.split(',').collect();
        if f.len() < 8 {
            continue;
        }
        let code = f[2].trim();
        let name = f[3].trim();
        if code.is_empty() || name.is_empty() {
            continue;
        }
        let rgb = [
            f[5].trim().parse().unwrap_or(0),
            f[6].trim().parse().unwrap_or(0),
            f[7].trim().parse().unwrap_or(0),
        ];
        out.push(Thread {
            code: code.to_string(),
            name: name.to_string(),
            rgb,
        });
    }
    out
}

/// Distancia perceptual simplificada (el ojo pesa más el verde).
fn dist(a: [u8; 3], b: [u8; 3]) -> u32 {
    let d = |x: u8, y: u8| {
        let v = x as i32 - y as i32;
        (v * v) as u32
    };
    2 * d(a[0], b[0]) + 4 * d(a[1], b[1]) + 3 * d(a[2], b[2])
}

/// Índice del hilo de la carta más parecido al color dado.
pub fn nearest(threads: &[Thread], rgb: [u8; 3]) -> Option<usize> {
    threads
        .iter()
        .enumerate()
        .min_by_key(|(_, t)| dist(t.rgb, rgb))
        .map(|(i, _)| i)
}

/// Índice de la muestra de una paleta plana más parecida al color dado.
pub fn nearest_index(colors: &[[u8; 3]], rgb: [u8; 3]) -> Option<usize> {
    colors
        .iter()
        .enumerate()
        .min_by_key(|(_, c)| dist(**c, rgb))
        .map(|(i, _)| i)
}

/// Busca por código o nombre (sin distinguir mayúsculas).
pub fn matches(thread: &Thread, query: &str) -> bool {
    let q = query.trim().to_lowercase();
    q.is_empty()
        || thread.code.contains(&q)
        || thread.name.to_lowercase().contains(&q)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cartas_reales_cargadas() {
        let cs = charts();
        assert_eq!(cs.len(), 4);
        for c in &cs {
            assert!(c.threads.len() > 200, "{} tiene pocos hilos", c.name);
            for t in &c.threads {
                assert!(!t.code.is_empty() && !t.name.is_empty());
            }
        }
        let isa = &cs[0];
        assert_eq!(isa.name, "Isacord");
        assert!(
            isa.threads
                .iter()
                .any(|t| t.code == "0015" && t.name == "White"),
            "falta el blanco 0015 de Isacord"
        );
    }

    #[test]
    fn el_mas_cercano_es_coherente() {
        let cs = charts();
        let isa = &cs[0];
        let i = nearest(&isa.threads, [255, 255, 255]).unwrap();
        assert_eq!(isa.threads[i].code, "0015");
        let j = nearest(&isa.threads, [0, 0, 0]).unwrap();
        assert!(isa.threads[j].rgb.iter().all(|&v| v < 40));
        assert!(matches(&isa.threads[i], "white"));
        assert!(matches(&isa.threads[i], "0015"));
        assert!(!matches(&isa.threads[i], "zzz"));
    }
}
