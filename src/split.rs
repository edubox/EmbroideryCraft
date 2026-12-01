// SPDX-License-Identifier: GPL-3.0-or-later
//! División de un diseño en varios bastidores.
//!
//! Calcula una rejilla de bastidores que cubre el diseño (con solape entre
//! ellos) y recorta los objetos o las puntadas de cada pieza. Se usa en la
//! ventana «Dividir en varios bastidores» y en la conversión por lotes.

use crate::design::{self, Design, EmbObject, ObjKind};
use crate::i18n::t;

/// Una pieza del diseño, con su rejilla de origen.
#[derive(Clone, Debug, Default)]
pub struct Piece {
    pub row: usize,
    pub col: usize,
    /// Esquina inferior izquierda del bastidor en coordenadas del diseño.
    pub origin: (f32, f32),
    pub hoop: (f32, f32),
    pub objects: Vec<EmbObject>,
    /// Avisos (por ejemplo, texto que no se puede partir).
    pub notes: Vec<String>,
}

impl Piece {
    pub fn label(&self) -> String {
        format!("Fila {} · Columna {}", self.row + 1, self.col + 1)
    }

    /// Objetos desplazados al centro del bastidor (coordenadas locales).
    pub fn centered_objects(&self) -> Vec<EmbObject> {
        let dx = -(self.origin.0 + self.hoop.0 * 0.5);
        let dy = -(self.origin.1 + self.hoop.1 * 0.5);
        let mut v = self.objects.clone();
        for o in &mut v {
            o.translate(dx, dy);
        }
        v
    }

    /// Diseño compilado y centrado, listo para exportar o abrir en una pestaña.
    pub fn to_design(&self, name: &str) -> Design {
        design::compile_objects(&self.centered_objects(), name)
    }
}

/// Rejilla de bastidores que cubre `bounds` (min_x, min_y, max_x, max_y).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cells {
    pub cols: usize,
    pub rows: usize,
    pub step: (f32, f32),
    pub start: (f32, f32),
}

pub fn plan(
    bounds: (f32, f32, f32, f32),
    hoop: (f32, f32),
    overlap: f32,
) -> Cells {
    let (min_x, min_y, max_x, max_y) = bounds;
    let hoop_w = hoop.0.max(10.0);
    let hoop_h = hoop.1.max(10.0);
    let width = (max_x - min_x).max(0.0);
    let height = (max_y - min_y).max(0.0);
    let ov = overlap.clamp(0.0, hoop_w.min(hoop_h) * 0.5);
    let step_x = (hoop_w - ov).max(5.0);
    let step_y = (hoop_h - ov).max(5.0);
    let cols = if width <= hoop_w {
        1
    } else {
        (((width - hoop_w) / step_x).ceil() as usize + 1).max(1)
    };
    let rows = if height <= hoop_h {
        1
    } else {
        (((height - hoop_h) / step_y).ceil() as usize + 1).max(1)
    };
    let total_w = cols as f32 * hoop_w - ov * (cols.saturating_sub(1)) as f32;
    let total_h = rows as f32 * hoop_h - ov * (rows.saturating_sub(1)) as f32;
    let start = (
        min_x - (total_w - width) * 0.5,
        min_y - (total_h - height) * 0.5,
    );
    Cells {
        cols,
        rows,
        step: (step_x, step_y),
        start,
    }
}

fn bbox_objects(objects: &[EmbObject]) -> Option<(f32, f32, f32, f32)> {
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    let mut any = false;
    for o in objects {
        for p in o.points.iter().chain(o.holes.iter().flatten()) {
            min_x = min_x.min(p.0);
            min_y = min_y.min(p.1);
            max_x = max_x.max(p.0);
            max_y = max_y.max(p.1);
            any = true;
        }
    }
    any.then_some((min_x, min_y, max_x, max_y))
}

/// Recorta un polígono cerrado a un rectángulo (Sutherland–Hodgman).
fn clip_polygon(poly: &[(f32, f32)], rect: (f32, f32, f32, f32)) -> Vec<(f32, f32)> {
    let (min_x, min_y, max_x, max_y) = rect;
    let mut out = poly.to_vec();
    let edges: [(u8, f32); 4] = [(0, min_x), (1, max_x), (2, min_y), (3, max_y)];
    for (edge, limit) in edges {
        let inside = |p: (f32, f32)| match edge {
            0 => p.0 >= limit,
            1 => p.0 <= limit,
            2 => p.1 >= limit,
            _ => p.1 <= limit,
        };
        let intersect = |a: (f32, f32), b: (f32, f32)| -> (f32, f32) {
            match edge {
                0 | 1 => {
                    let t = (limit - a.0) / (b.0 - a.0);
                    (limit, a.1 + (b.1 - a.1) * t)
                }
                _ => {
                    let t = (limit - a.1) / (b.1 - a.1);
                    (a.0 + (b.0 - a.0) * t, limit)
                }
            }
        };
        let input = std::mem::take(&mut out);
        if input.is_empty() {
            return out;
        }
        for i in 0..input.len() {
            let cur = input[i];
            let prev = input[(i + input.len() - 1) % input.len()];
            if inside(cur) {
                if !inside(prev) {
                    out.push(intersect(prev, cur));
                }
                out.push(cur);
            } else if inside(prev) {
                out.push(intersect(prev, cur));
            }
        }
    }
    out
}

fn poly_area(p: &[(f32, f32)]) -> f32 {
    let mut a = 0.0;
    for i in 0..p.len() {
        let (x1, y1) = p[i];
        let (x2, y2) = p[(i + 1) % p.len()];
        a += x1 * y2 - x2 * y1;
    }
    (a * 0.5).abs()
}

/// Convierte el contorno recortado en una polilínea de esquinas duras: los
/// tiradores Bézier y la envolvente del objeto original ya no valen.
fn hard_corners(o: &mut EmbObject) {
    o.handles = o.points.iter().map(|p| (*p, *p)).collect();
    o.envelope.clear();
    o.env_nodes.clear();
}

/// Recorta una polilínea abierta y devuelve los tramos dentro del rectángulo.
fn clip_polyline(poly: &[(f32, f32)], rect: (f32, f32, f32, f32)) -> Vec<Vec<(f32, f32)>> {
    let (min_x, min_y, max_x, max_y) = rect;
    let mut runs: Vec<Vec<(f32, f32)>> = Vec::new();
    let mut run: Vec<(f32, f32)> = Vec::new();
    let mut prev_inside = false;
    for w in poly.windows(2) {
        let (a, b) = (w[0], w[1]);
        let inside = |p: (f32, f32)| {
            p.0 >= min_x && p.0 <= max_x && p.1 >= min_y && p.1 <= max_y
        };
        match (inside(a), inside(b)) {
            (true, true) => {
                if !prev_inside {
                    run.push(a);
                }
                run.push(b);
                prev_inside = true;
            }
            (true, false) => {
                if !prev_inside {
                    run.push(a);
                }
                if let Some(p) = segment_exit(a, b, rect) {
                    run.push(p);
                }
                if run.len() >= 2 {
                    runs.push(std::mem::take(&mut run));
                }
                prev_inside = false;
            }
            (false, true) => {
                if let Some(p) = segment_exit(b, a, rect) {
                    run.clear();
                    run.push(p);
                    run.push(b);
                }
                prev_inside = true;
            }
            (false, false) => {
                if run.len() >= 2 {
                    runs.push(std::mem::take(&mut run));
                }
                prev_inside = false;
            }
        }
    }
    if run.len() >= 2 {
        runs.push(run);
    }
    runs
}

/// Punto donde el segmento `inside → outside` corta el rectángulo.
fn segment_exit(inside: (f32, f32), outside: (f32, f32), rect: (f32, f32, f32, f32)) -> Option<(f32, f32)> {
    let (min_x, min_y, max_x, max_y) = rect;
    let dx = outside.0 - inside.0;
    let dy = outside.1 - inside.1;
    let mut t = 1.0f32;
    if dx.abs() > 1e-9 {
        for limit in [min_x, max_x] {
            let ti = (limit - inside.0) / dx;
            if ti > 0.0 && ti < t {
                t = ti;
            }
        }
    }
    if dy.abs() > 1e-9 {
        for limit in [min_y, max_y] {
            let ti = (limit - inside.1) / dy;
            if ti > 0.0 && ti < t {
                t = ti;
            }
        }
    }
    (t < 1.0).then(|| (inside.0 + dx * t, inside.1 + dy * t))
}

/// Divide objetos editables en piezas de bastidor.
pub fn split_objects(objects: &[EmbObject], hoop: (f32, f32), overlap: f32) -> Option<(Cells, Vec<Piece>)> {
    let bounds = bbox_objects(objects)?;
    let cells = plan(bounds, hoop, overlap);
    let mut pieces = Vec::new();
    for row in 0..cells.rows {
        for col in 0..cells.cols {
            let x = cells.start.0 + col as f32 * cells.step.0;
            let y = cells.start.1 + row as f32 * cells.step.1;
            let rect = (x, y, x + hoop.0, y + hoop.1);
            let mut piece = Piece {
                row,
                col,
                origin: (x, y),
                hoop,
                objects: Vec::new(),
                notes: Vec::new(),
            };
            for o in objects {
                if o.kind == ObjKind::Lettering {
                    if let Some(p) = o.points.first() {
                        if p.0 >= rect.0 && p.0 <= rect.2 && p.1 >= rect.1 && p.1 <= rect.3 {
                            piece.objects.push(o.clone());
                        } else {
                            piece
                                .notes
                                .push(t("El lettering no se parte: queda en el bastidor que contiene su origen.").into());
                        }
                    }
                    continue;
                }
                let closed = design::is_closed_contour(o);
                if closed {
                    let outer = clip_polygon(&o.points, rect);
                    if outer.len() >= 3 && poly_area(&outer) > 0.15 {
                        let mut c = o.clone();
                        c.points = outer;
                        c.holes = o
                            .holes
                            .iter()
                            .map(|h| clip_polygon(h, rect))
                            .filter(|h| h.len() >= 3 && poly_area(h) > 0.1)
                            .collect();
                        hard_corners(&mut c);
                        piece.objects.push(c);
                    }
                } else {
                    for run in clip_polyline(&o.points, rect) {
                        if run.len() >= 2 {
                            let mut c = o.clone();
                            c.points = run;
                            c.holes.clear();
                            hard_corners(&mut c);
                            piece.objects.push(c);
                        }
                    }
                }
            }
            if !piece.objects.is_empty() {
                pieces.push(piece);
            }
        }
    }
    Some((cells, pieces))
}

/// Divide un diseño ya compilado (para la conversión por lotes).
pub fn split_design(design: &Design, hoop: (f32, f32), overlap: f32) -> Vec<Design> {
    if design.stitches.is_empty() {
        return vec![design.clone()];
    }
    let bounds = (
        design.stats.min_x,
        design.stats.min_y,
        design.stats.max_x,
        design.stats.max_y,
    );
    let cells = plan(bounds, hoop, overlap);
    let mut out = Vec::new();
    for row in 0..cells.rows {
        for col in 0..cells.cols {
            let x = cells.start.0 + col as f32 * cells.step.0;
            let y = cells.start.1 + row as f32 * cells.step.1;
            let rect = (x, y, x + hoop.0, y + hoop.1);
            let mid_x = x + hoop.0 * 0.5;
            let mid_y = y + hoop.1 * 0.5;
            let mut d = Design {
                name: format!("{} F{}C{}", design.name, row + 1, col + 1),
                color_indices: design.color_indices.clone(),
                ..Default::default()
            };
            let mut prev: Option<(f32, f32)> = None;
            for st in &design.stitches {
                if st.jump {
                    prev = None;
                    continue;
                }
                let inside = st.x >= rect.0
                    && st.x <= rect.2
                    && st.y >= rect.1
                    && st.y <= rect.3;
                if let Some((px, py)) = prev {
                    // Cada tramo se asigna al bastidor de su punto medio; al
                    // ser puntadas de pocos milímetros, el corte es imperceptible.
                    let mx = (px + st.x) * 0.5;
                    let my = (py + st.y) * 0.5;
                    let in_cell = mx >= rect.0
                        && mx <= rect.2
                        && my >= rect.1
                        && my <= rect.3;
                    if in_cell {
                        if d.stitches.last().map(|s| s.jump).unwrap_or(true) {
                            d.stitches.push(design::Stitch {
                                x: mx - mid_x,
                                y: my - mid_y,
                                color: st.color,
                                jump: true,
                            });
                        }
                        d.stitches.push(design::Stitch {
                            x: st.x - mid_x,
                            y: st.y - mid_y,
                            color: st.color,
                            jump: false,
                        });
                    }
                } else if inside {
                    d.stitches.push(design::Stitch {
                        x: st.x - mid_x,
                        y: st.y - mid_y,
                        color: st.color,
                        jump: true,
                    });
                }
                prev = Some((st.x, st.y));
            }
            if !d.stitches.is_empty() {
                design::recompute_stats(&mut d);
                out.push(d);
            }
        }
    }
    if out.is_empty() {
        out.push(design.clone());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f32, y: f32, w: f32, h: f32) -> Vec<(f32, f32)> {
        vec![(x, y), (x + w, y), (x + w, y + h), (x, y + h)]
    }

    #[test]
    fn una_pieza_que_cabe_no_se_divide() {
        let cells = plan((0.0, 0.0, 80.0, 60.0), (100.0, 100.0), 5.0);
        assert_eq!((cells.cols, cells.rows), (1, 1));
    }

    #[test]
    fn rejilla_cubre_el_diseno_con_solape() {
        let cells = plan((0.0, 0.0, 250.0, 130.0), (100.0, 100.0), 10.0);
        assert_eq!(cells.cols, 3);
        assert_eq!(cells.rows, 2);
        assert!((cells.step.0 - 90.0).abs() < 0.01);
    }

    #[test]
    fn split_objects_reparte_el_rectangulo_grande() {
        let o = EmbObject::open(ObjKind::Fill, rect(0.0, 0.0, 200.0, 100.0), 0);
        let (cells, pieces) = split_objects(&[o], (100.0, 100.0), 10.0).unwrap();
        assert_eq!(cells.cols, 3);
        assert_eq!(cells.rows, 1);
        assert_eq!(pieces.len(), 3);
        assert!(pieces.iter().all(|p| !p.objects.is_empty()));
        // Las piezas centradas caben dentro del bastidor.
        for p in &pieces {
            let d = p.to_design("pieza");
            assert!(d.stats.width_mm() <= 100.5, "ancho {}", d.stats.width_mm());
        }
    }

    #[test]
    fn split_design_conserva_las_puntadas() {
        let mut d = Design {
            name: "prueba".into(),
            color_indices: vec![0],
            ..Default::default()
        };
        for k in 0..200 {
            d.stitches.push(design::Stitch {
                x: k as f32 * 1.0,
                y: 10.0,
                color: 0,
                jump: k == 0,
            });
        }
        design::recompute_stats(&mut d);
        let parts = split_design(&d, (100.0, 100.0), 10.0);
        assert!(parts.len() >= 2);
        let total: usize = parts.iter().map(|p| p.stitches.len()).sum();
        assert!(total >= d.stitches.len() - parts.len() * 2, "puntadas {total}");
        assert!(parts.iter().all(|p| p.stats.width_mm() <= 100.5));
    }
}
