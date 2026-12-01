// SPDX-License-Identifier: GPL-3.0-or-later
//! Biblioteca de artes vectoriales integrada.
//!
//! Cada figura se genera proceduralmente en milímetros, centrada en (0, 0)
//! y con un tamaño aproximado de 40 mm, de modo que al insertarla cae en el
//! centro del bastidor. No se necesitan archivos externos ni licencias de
//! terceros: son formas geométricas propias.
use crate::i18n::t;

/// Figura de la biblioteca.
pub struct Clip {
    pub name: &'static str,
    /// Contorno cerrado en mm (el último punto no repite el primero).
    pub outline: Vec<(f32, f32)>,
}

/// Devuelve el catálogo completo de artes integrados.
pub fn catalog() -> Vec<Clip> {
    vec![
        Clip {
            name: t("Corazón"),
            outline: heart(),
        },
        Clip {
            name: t("Estrella 5"),
            outline: star(5, 22.0, 9.0),
        },
        Clip {
            name: t("Estrella 6"),
            outline: star(6, 22.0, 11.0),
        },
        Clip {
            name: t("Hoja"),
            outline: leaf(),
        },
        Clip {
            name: t("Lágrima"),
            outline: teardrop(),
        },
        Clip {
            name: t("Flor"),
            outline: flower(8),
        },
        Clip {
            name: t("Nube"),
            outline: cloud(),
        },
        Clip {
            name: t("Escudo"),
            outline: shield(),
        },
        Clip {
            name: t("Rombo"),
            outline: polygon(&[(0.0, 22.0), (16.0, 0.0), (0.0, -22.0), (-16.0, 0.0)]),
        },
        Clip {
            name: t("Hexágono"),
            outline: regular(6, 20.0),
        },
        Clip {
            name: t("Óvalo"),
            outline: ellipse(24.0, 16.0),
        },
        Clip {
            name: t("Anillo"),
            outline: wavy_ring(20.0, 4.0, 12),
        },
    ]
}

fn polygon(pts: &[(f32, f32)]) -> Vec<(f32, f32)> {
    pts.to_vec()
}

fn regular(n: usize, r: f32) -> Vec<(f32, f32)> {
    (0..n)
        .map(|k| {
            let a = std::f32::consts::TAU * k as f32 / n as f32 + std::f32::consts::FRAC_PI_2;
            (a.cos() * r, a.sin() * r)
        })
        .collect()
}

fn ellipse(rx: f32, ry: f32) -> Vec<(f32, f32)> {
    (0..72)
        .map(|k| {
            let a = std::f32::consts::TAU * k as f32 / 72.0;
            (a.cos() * rx, a.sin() * ry)
        })
        .collect()
}

fn star(points: usize, outer: f32, inner: f32) -> Vec<(f32, f32)> {
    (0..points * 2)
        .map(|k| {
            let a = std::f32::consts::TAU * k as f32 / (points * 2) as f32
                + std::f32::consts::FRAC_PI_2;
            let r = if k % 2 == 0 { outer } else { inner };
            (a.cos() * r, a.sin() * r)
        })
        .collect()
}

fn heart() -> Vec<(f32, f32)> {
    // Curva clásica del corazón, escalada a ~40 mm de alto.
    (0..96)
        .map(|k| {
            let t = std::f32::consts::TAU * k as f32 / 96.0;
            let x = 16.0 * t.sin().powi(3);
            let y = 13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos()
                - (4.0 * t).cos();
            (x * 1.25, y * 1.25)
        })
        .collect()
}

fn leaf() -> Vec<(f32, f32)> {
    // Dos arcos simétricos que se unen en punta arriba y abajo.
    let mut pts = Vec::with_capacity(72);
    for k in 0..=36 {
        let t = k as f32 / 36.0;
        let y = -22.0 + 44.0 * t;
        let w = 13.0 * (std::f32::consts::PI * t).sin();
        pts.push((w, y));
    }
    for k in (1..36).rev() {
        let t = k as f32 / 36.0;
        let y = -22.0 + 44.0 * t;
        let w = 13.0 * (std::f32::consts::PI * t).sin();
        pts.push((-w, y));
    }
    pts
}

fn teardrop() -> Vec<(f32, f32)> {
    // Radio polar: círculo abajo que se afila hacia la punta superior.
    (0..72)
        .map(|k| {
            let a = std::f32::consts::TAU * k as f32 / 72.0;
            let taper = 0.55 + 0.45 * (1.0 - (a.sin() + 1.0) * 0.5).sqrt();
            (a.cos() * 15.0 * taper, a.sin() * 20.0)
        })
        .collect()
}

fn flower(petals: usize) -> Vec<(f32, f32)> {
    (0..120)
        .map(|k| {
            let a = std::f32::consts::TAU * k as f32 / 120.0;
            let r = 13.0 + 8.0 * (petals as f32 * a).cos();
            (a.cos() * r, a.sin() * r)
        })
        .collect()
}

fn cloud() -> Vec<(f32, f32)> {
    // Radio máximo de tres lóbulos y base plana.
    (0..96)
        .map(|k| {
            let a = std::f32::consts::TAU * k as f32 / 96.0;
            let lobes = [
                (0.0, 0.0, 13.0),
                (-11.0, 2.0, 9.0),
                (11.0, 2.0, 10.0),
            ];
            let (dx0, dy0) = (a.cos(), a.sin());
            let mut best = (0.0f32, 0.0f32, f32::NEG_INFINITY);
            for (cx, cy, r) in lobes {
                let dx = dx0 - cx;
                let dy = dy0 - cy;
                let d = (dx * dx + dy * dy).sqrt().max(1e-4);
                let (px, py) = (cx + dx / d * r, cy + dy / d * r);
                let dist = px * px + py * py;
                if dist > best.2 {
                    best = (px, py, dist);
                }
            }
            let (x, mut y) = (best.0, best.1);
            // Base plana.
            if y < -7.0 {
                y = -7.0;
            }
            (x, y)
        })
        .collect()
}

fn shield() -> Vec<(f32, f32)> {
    let mut pts = vec![(-18.0, 20.0), (18.0, 20.0), (18.0, -2.0)];
    for k in 1..=16 {
        let t = k as f32 / 16.0;
        let a = std::f32::consts::PI * t;
        pts.push((a.cos() * 18.0, -2.0 - a.sin() * 20.0));
    }
    pts.push((-18.0, -2.0));
    pts
}

fn wavy_ring(radius: f32, amp: f32, waves: usize) -> Vec<(f32, f32)> {
    (0..120)
        .map(|k| {
            let a = std::f32::consts::TAU * k as f32 / 120.0;
            let r = radius + amp * (waves as f32 * a).sin();
            (a.cos() * r, a.sin() * r)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogo_con_figuras_validas() {
        let cat = catalog();
        assert!(cat.len() >= 10, "la biblioteca debe tener varias artes");
        for clip in cat {
            assert!(clip.outline.len() >= 3, "{} sin contorno", clip.name);
            let (mut x0, mut y0, mut x1, mut y1) = (
                f32::INFINITY,
                f32::INFINITY,
                f32::NEG_INFINITY,
                f32::NEG_INFINITY,
            );
            for &(x, y) in &clip.outline {
                assert!(x.is_finite() && y.is_finite(), "{} con NaN", clip.name);
                x0 = x0.min(x);
                x1 = x1.max(x);
                y0 = y0.min(y);
                y1 = y1.max(y);
            }
            let (w, h) = (x1 - x0, y1 - y0);
            assert!(w > 8.0 && h > 8.0, "{} demasiado pequeña", clip.name);
            assert!(w < 70.0 && h < 70.0, "{} demasiado grande", clip.name);
            // Centrada: el centro de la caja debe caer cerca del origen.
            assert!(
                (x0 + x1).abs() < 12.0 && (y0 + y1).abs() < 12.0,
                "{} descentrada",
                clip.name
            );
        }
    }
}
