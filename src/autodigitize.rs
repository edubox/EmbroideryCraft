// SPDX-License-Identifier: GPL-3.0-or-later
//! Digitalización automática de imágenes (PNG, JPG/JPEG y WebP).
//!
//! El motor convierte una imagen de mapa de bits en contornos vectoriales
//! cerrados listos para el compilador de rellenos:
//!
//! 1. Reduce la imagen a un tamaño manejable (~420 px de lado mayor).
//! 2. Marca como tinta los píxeles opacos que no son casi blancos.
//! 3. Etiqueta los componentes conexos (4 vecinos).
//! 4. Sigue las fronteras de cada componente por los bordes de píxel,
//!    incluyendo los agujeros interiores.
//! 5. Simplifica las polilíneas (colineales + Ramer-Douglas-Peucker) y las
//!    convierte a milímetros centrados en el origen.
//!
//! El color de cada forma es la media de sus píxeles; el llamador lo asigna
//! al hilo más cercano de la paleta.

use crate::i18n::tf;
use std::collections::{HashMap, HashSet};
use std::path::Path;

use image::RgbaImage;

/// Lado máximo de muestreo de la imagen de entrada.
const MAX_SIDE: usize = 420;

/// Ajustes del trazado de una imagen a contornos.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TraceOptions {
    /// Ancho al que se escala la imagen completa (mm).
    pub target_w_mm: f32,
    /// Ignorar formas con menos área que esto (mm²).
    pub min_area_mm2: f32,
    /// Tolerancia de simplificación de contornos (mm).
    pub simplify_mm: f32,
    /// Un píxel más claro que esto en los tres canales es fondo.
    pub white_cutoff: u8,
    /// Un píxel más transparente que esto es fondo.
    pub alpha_cutoff: u8,
    /// Conservar los agujeros interiores de las formas.
    pub keep_holes: bool,
}

impl Default for TraceOptions {
    fn default() -> Self {
        Self {
            target_w_mm: 70.0,
            min_area_mm2: 0.5,
            simplify_mm: 0.15,
            white_cutoff: 242,
            alpha_cutoff: 128,
            keep_holes: true,
        }
    }
}

/// Contorno vectorial obtenido de una imagen.
#[derive(Clone, Debug, PartialEq)]
pub struct TracedShape {
    /// Contorno exterior en mm (Y hacia arriba).
    pub outer: Vec<(f32, f32)>,
    /// Contornos de agujeros en mm.
    pub holes: Vec<Vec<(f32, f32)>>,
    /// Color medio de los píxeles de la forma (0-255).
    pub rgb: [u8; 3],
}

/// Carga una imagen y devuelve sus formas vectorizadas. `target_w_mm` es el ancho
/// al que se escala la imagen completa (el alto mantiene la proporción).
#[allow(dead_code)] // API de conveniencia; las pruebas usan la variante con opciones.
pub fn trace_png(path: &Path, target_w_mm: f32) -> Result<Vec<TracedShape>, String> {
    let mut opts = TraceOptions::default();
    opts.target_w_mm = target_w_mm;
    trace_png_with(path, &opts)
}

/// Carga una imagen y la vectoriza con todos los ajustes de trazado.
pub fn trace_png_with(path: &Path, opts: &TraceOptions) -> Result<Vec<TracedShape>, String> {
    let img = image::open(path).map_err(|e| tf("No se pudo leer la imagen: {}", &[&format!("{e}")]))?;
    Ok(trace_rgba_with(&img.to_rgba8(), opts))
}

/// Vectoriza una imagen RGBA ya cargada.
#[allow(dead_code)] // API de conveniencia usada por las pruebas.
pub fn trace_rgba(img: &RgbaImage, target_w_mm: f32) -> Vec<TracedShape> {
    let mut opts = TraceOptions::default();
    opts.target_w_mm = target_w_mm;
    trace_rgba_with(img, &opts)
}

/// Vectoriza una imagen RGBA con todos los ajustes de trazado.
pub fn trace_rgba_with(img: &RgbaImage, opts: &TraceOptions) -> Vec<TracedShape> {
    let (w, h, ink, rgb) = sample_mask(img, opts);
    trace_sampled(w, h, &ink, &rgb, opts)
}

/// Quita el fondo de una imagen: estima su color con la mediana de los bordes y
/// rellena por proximidad desde el marco. Solo desaparece el fondo conectado
/// con el exterior, así que los blancos interiores de un logo se conservan.
/// `tolerance` es la diferencia máxima por canal (0–255).
pub fn remove_background(img: &RgbaImage, tolerance: u8) -> RgbaImage {
    let (w, h) = img.dimensions();
    if w < 2 || h < 2 {
        return img.clone();
    }
    // Color de fondo: mediana de los píxeles opacos del borde.
    let stride = (((w + h) / 4000).max(1)) as usize;
    let mut rs: Vec<u8> = Vec::new();
    let mut gs: Vec<u8> = Vec::new();
    let mut bs: Vec<u8> = Vec::new();
    let take = |x: u32, y: u32, rs: &mut Vec<u8>, gs: &mut Vec<u8>, bs: &mut Vec<u8>| {
        let p = img.get_pixel(x, y).0;
        if p[3] >= 16 {
            rs.push(p[0]);
            gs.push(p[1]);
            bs.push(p[2]);
        }
    };
    for x in (0..w).step_by(stride) {
        take(x, 0, &mut rs, &mut gs, &mut bs);
        take(x, h - 1, &mut rs, &mut gs, &mut bs);
    }
    for y in (0..h).step_by(stride) {
        take(0, y, &mut rs, &mut gs, &mut bs);
        take(w - 1, y, &mut rs, &mut gs, &mut bs);
    }
    if rs.is_empty() {
        return img.clone();
    }
    let mid = |v: &mut Vec<u8>| {
        v.sort_unstable();
        v[v.len() / 2]
    };
    let bg = (mid(&mut rs), mid(&mut gs), mid(&mut bs));
    let tol = tolerance as i16;
    let similar = |p: image::Rgba<u8>| {
        // Lo que ya era transparente también es fondo y deja pasar el relleno.
        if p[3] < 16 {
            return true;
        }
        (p[0] as i16 - bg.0 as i16).abs() <= tol
            && (p[1] as i16 - bg.1 as i16).abs() <= tol
            && (p[2] as i16 - bg.2 as i16).abs() <= tol
    };
    fn visit(x: u32, y: u32, w: u32, seen: &mut [bool], stack: &mut Vec<(u32, u32)>) {
        let i = (y * w + x) as usize;
        if !seen[i] {
            seen[i] = true;
            stack.push((x, y));
        }
    }
    let mut out = img.clone();
    let mut seen = vec![false; (w * h) as usize];
    let mut stack: Vec<(u32, u32)> = Vec::new();
    for x in 0..w {
        for y in [0, h - 1] {
            if similar(*img.get_pixel(x, y)) {
                visit(x, y, w, &mut seen, &mut stack);
            }
        }
    }
    for y in 0..h {
        for x in [0, w - 1] {
            if similar(*img.get_pixel(x, y)) {
                visit(x, y, w, &mut seen, &mut stack);
            }
        }
    }
    while let Some((x, y)) = stack.pop() {
        let p = *img.get_pixel(x, y);
        if !similar(p) {
            continue;
        }
        out.put_pixel(x, y, image::Rgba([p[0], p[1], p[2], 0]));
        let mut spread = |nx: u32, ny: u32| {
            if similar(*img.get_pixel(nx, ny)) {
                visit(nx, ny, w, &mut seen, &mut stack);
            }
        };
        if x > 0 {
            spread(x - 1, y);
        }
        if x + 1 < w {
            spread(x + 1, y);
        }
        if y > 0 {
            spread(x, y - 1);
        }
        if y + 1 < h {
            spread(x, y + 1);
        }
    }
    out
}

/// Borra el manchón de color conectado con el punto pulsado.
///
/// Sirve para rematar el recorte de fondo cuando quedan huecos: se pulsa sobre
/// el resto de fondo que ha quedado y desaparece toda esa zona con la misma
/// tolerancia por canal que el recorte automático (0–255). No toca el color si
/// está separado del punto pulsado, así que los blancos interiores del dibujo
/// se conservan.
pub fn remove_region_at(img: &mut RgbaImage, x: u32, y: u32, tolerance: u8) {
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 || x >= w || y >= h {
        return;
    }
    let seed = *img.get_pixel(x, y);
    if seed[3] < 16 {
        return;
    }
    let tol = tolerance as i16;
    let similar = |p: image::Rgba<u8>| {
        p[3] >= 16
            && (p[0] as i16 - seed[0] as i16).abs() <= tol
            && (p[1] as i16 - seed[1] as i16).abs() <= tol
            && (p[2] as i16 - seed[2] as i16).abs() <= tol
    };
    let mut seen = vec![false; (w * h) as usize];
    let mut stack = vec![(x, y)];
    while let Some((cx, cy)) = stack.pop() {
        let i = (cy * w + cx) as usize;
        if seen[i] {
            continue;
        }
        seen[i] = true;
        if !similar(*img.get_pixel(cx, cy)) {
            continue;
        }
        img.put_pixel(cx, cy, image::Rgba([0, 0, 0, 0]));
        if cx > 0 {
            stack.push((cx - 1, cy));
        }
        if cx + 1 < w {
            stack.push((cx + 1, cy));
        }
        if cy > 0 {
            stack.push((cx, cy - 1));
        }
        if cy + 1 < h {
            stack.push((cx, cy + 1));
        }
    }
}

/// Vectoriza una máscara binaria (para pruebas y usos internos).
pub fn trace_mask(
    w: usize,
    h: usize,
    ink: &[bool],
    target_w_mm: f32,
) -> Vec<TracedShape> {
    if ink.len() != w * h {
        return Vec::new();
    }
    let rgb = vec![[0u8, 0, 0]; w * h];
    let mut opts = TraceOptions::default();
    opts.target_w_mm = target_w_mm;
    trace_sampled(w, h, ink, &rgb, &opts)
}

/// Reduce la imagen si hace falta y devuelve la máscara de tinta y el color
/// de cada píxel muestreado.
fn sample_mask(
    img: &RgbaImage,
    opts: &TraceOptions,
) -> (usize, usize, Vec<bool>, Vec<[u8; 3]>) {
    let (sw, sh) = (img.width().max(1) as usize, img.height().max(1) as usize);
    let step = ((sw.max(sh) + MAX_SIDE - 1) / MAX_SIDE).max(1);
    let (w, h) = ((sw + step - 1) / step, (sh + step - 1) / step);
    let mut ink = vec![false; w * h];
    let mut rgb = vec![[0u8, 0, 0]; w * h];
    let white = opts.white_cutoff.min(254);
    let alpha_floor = opts.alpha_cutoff.min(254);
    for y in 0..h {
        let sy = (y * step + step / 2).min(sh - 1);
        for x in 0..w {
            let sx = (x * step + step / 2).min(sw - 1);
            let p = img.get_pixel(sx as u32, sy as u32).0;
            let (r, g, b, a) = (p[0], p[1], p[2], p[3]);
            // Fondo: transparente o casi blanco. La tinta puede ser oscura o
            // de color; el blanco puro no se borda.
            let clear = a < alpha_floor || (r > white && g > white && b > white);
            let i = y * w + x;
            ink[i] = !clear;
            rgb[i] = [r, g, b];
        }
    }
    (w, h, ink, rgb)
}

fn trace_sampled(
    w: usize,
    h: usize,
    ink: &[bool],
    rgb: &[[u8; 3]],
    opts: &TraceOptions,
) -> Vec<TracedShape> {
    if w == 0 || h == 0 {
        return Vec::new();
    }
    let target_w_mm = opts.target_w_mm.clamp(10.0, 300.0);
    let scale = target_w_mm / w as f32;
    let min_area = ((opts.min_area_mm2.max(0.0) / (scale * scale)).round() as usize)
        .clamp(2, 5000);
    let simplify_px = (opts.simplify_mm.max(0.0) / scale).clamp(0.1, 8.0);
    let mut visited = vec![false; w * h];
    let mut out = Vec::new();

    for sy in 0..h {
        for sx in 0..w {
            let start = sy * w + sx;
            if visited[start] || !ink[start] {
                continue;
            }
            // Componente conexo de 4 vecinos.
            let mut coords = Vec::new();
            let mut stack = vec![start];
            visited[start] = true;
            while let Some(i) = stack.pop() {
                coords.push(i);
                let x = i % w;
                let y = i / w;
                if x > 0 {
                    let n = i - 1;
                    if !visited[n] && ink[n] {
                        visited[n] = true;
                        stack.push(n);
                    }
                }
                if x + 1 < w {
                    let n = i + 1;
                    if !visited[n] && ink[n] {
                        visited[n] = true;
                        stack.push(n);
                    }
                }
                if y > 0 {
                    let n = i - w;
                    if !visited[n] && ink[n] {
                        visited[n] = true;
                        stack.push(n);
                    }
                }
                if y + 1 < h {
                    let n = i + w;
                    if !visited[n] && ink[n] {
                        visited[n] = true;
                        stack.push(n);
                    }
                }
            }
            if coords.len() < min_area {
                continue;
            }
            let color = average_color(&coords, rgb, min_area);
            let loops = component_loops(w, h, &coords, simplify_px);
            if loops.is_empty() {
                continue;
            }
            // El bucle de mayor área es el exterior; el resto son agujeros.
            let mut loops = loops;
            loops.sort_by(|a, b| {
                area(a).abs()
                    .partial_cmp(&area(b).abs())
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .reverse()
            });
            let mut iter = loops.into_iter();
            let Some(outer_px) = iter.next() else { continue };
            let outer = to_mm(&outer_px, w, h, scale);
            let holes: Vec<Vec<(f32, f32)>> = if opts.keep_holes {
                iter.filter(|l| area(l).abs() >= 3.0)
                    .map(|l| to_mm(&l, w, h, scale))
                    .filter(|h| h.len() >= 3)
                    .collect()
            } else {
                Vec::new()
            };
            if outer.len() >= 3 {
                out.push(TracedShape { outer, holes, rgb: color });
            }
        }
    }
    out
}

fn average_color(coords: &[usize], rgb: &[[u8; 3]], fallback: usize) -> [u8; 3] {
    if coords.is_empty() {
        return [0, 0, 0];
    }
    let mut sum = [0u64; 3];
    for &i in coords {
        let p = rgb.get(i).copied().unwrap_or([0, 0, 0]);
        sum[0] += p[0] as u64;
        sum[1] += p[1] as u64;
        sum[2] += p[2] as u64;
    }
    let n = coords.len().max(fallback).max(1) as u64;
    [
        (sum[0] / n).min(255) as u8,
        (sum[1] / n).min(255) as u8,
        (sum[2] / n).min(255) as u8,
    ]
}

/// Sigue todas las fronteras (exterior y agujeros) de un componente.
fn component_loops(
    w: usize,
    _h: usize,
    coords: &[usize],
    simplify_px: f32,
) -> Vec<Vec<(f32, f32)>> {
    let cells: HashSet<(i32, i32)> = coords
        .iter()
        .map(|&i| ((i % w) as i32, (i / w) as i32))
        .collect();
    // Aristas dirigidas con la región a la derecha (coordenadas Y abajo).
    struct Edge {
        from: (i32, i32),
        to: (i32, i32),
        heading: u8, // 0 E, 1 S, 2 O, 3 N
    }
    let mut edges: Vec<Edge> = Vec::new();
    for &(x, y) in &cells {
        if !cells.contains(&(x, y - 1)) {
            edges.push(Edge { from: (x, y), to: (x + 1, y), heading: 0 });
        }
        if !cells.contains(&(x + 1, y)) {
            edges.push(Edge { from: (x + 1, y), to: (x + 1, y + 1), heading: 1 });
        }
        if !cells.contains(&(x, y + 1)) {
            edges.push(Edge { from: (x + 1, y + 1), to: (x, y + 1), heading: 2 });
        }
        if !cells.contains(&(x - 1, y)) {
            edges.push(Edge { from: (x, y + 1), to: (x, y), heading: 3 });
        }
    }
    let mut outgoing: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for (i, e) in edges.iter().enumerate() {
        outgoing.entry(e.from).or_default().push(i);
    }
    let mut used = vec![false; edges.len()];
    let mut loops = Vec::new();
    for start in 0..edges.len() {
        if used[start] {
            continue;
        }
        let first = edges[start].from;
        let mut pts: Vec<(f32, f32)> = vec![(first.0 as f32, first.1 as f32)];
        let mut cur = start;
        let mut guard = 0usize;
        loop {
            guard += 1;
            if guard > edges.len() + 4 {
                break;
            }
            used[cur] = true;
            let e = &edges[cur];
            let end = e.to;
            pts.push((end.0 as f32, end.1 as f32));
            if end == first {
                pts.pop();
                break;
            }
            let Some(cands) = outgoing.get(&end) else { break };
            let mut best: Option<(u8, usize)> = None;
            for &ci in cands {
                if used[ci] {
                    continue;
                }
                let rank = turn_rank(e.heading, edges[ci].heading);
                if best.map(|(r, _)| rank < r).unwrap_or(true) {
                    best = Some((rank, ci));
                }
            }
            let Some((_, next)) = best else { break };
            cur = next;
        }
        if pts.len() < 4 {
            continue;
        }
        let mut pts = remove_collinear(&pts);
        simplify_closed(&mut pts, simplify_px);
        if pts.len() >= 3 && area(&pts).abs() >= 2.0 {
            loops.push(pts);
        }
    }
    loops
}

/// Prioridad de giro para seguir la frontera sin cruzar en los pellizcos:
/// derecha, recto, izquierda y, por último, vuelta atrás.
fn turn_rank(from: u8, to: u8) -> u8 {
    match (to + 4 - from) % 4 {
        1 => 0,
        0 => 1,
        3 => 2,
        _ => 3,
    }
}

fn remove_collinear(pts: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let mut out: Vec<(f32, f32)> = Vec::with_capacity(pts.len());
    for &p in pts {
        while out.len() >= 2 {
            let a = out[out.len() - 2];
            let b = out[out.len() - 1];
            let cross = (b.0 - a.0) * (p.1 - b.1) - (b.1 - a.1) * (p.0 - b.0);
            if cross.abs() < 1e-4 {
                out.pop();
            } else {
                break;
            }
        }
        out.push(p);
    }
    out
}

/// Simplifica un contorno cerrado con Ramer-Douglas-Peucker. Se parte en dos
/// mitades para no anclar un punto arbitrario del cierre.
fn simplify_closed(pts: &mut Vec<(f32, f32)>, eps: f32) {
    let n = pts.len();
    if n <= 4 {
        return;
    }
    let mid = n / 2;
    let a = rdp(&pts[..=mid], eps);
    let b = rdp(&pts[mid..], eps);
    let mut out = a;
    out.extend(b.into_iter().skip(1));
    if out.len() >= 3 {
        *pts = out;
    }
}

fn rdp(pts: &[(f32, f32)], eps: f32) -> Vec<(f32, f32)> {
    if pts.len() <= 2 {
        return pts.to_vec();
    }
    let a = pts[0];
    let b = pts[pts.len() - 1];
    let mut max_d = 0.0f32;
    let mut max_i = 0usize;
    for (i, &p) in pts.iter().enumerate().take(pts.len() - 1).skip(1) {
        let d = dist_to_seg(p, a, b);
        if d > max_d {
            max_d = d;
            max_i = i;
        }
    }
    if max_d > eps {
        let mut left = rdp(&pts[..=max_i], eps);
        let right = rdp(&pts[max_i..], eps);
        left.pop();
        left.extend(right);
        left
    } else {
        vec![a, b]
    }
}

fn dist_to_seg(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len2 = dx * dx + dy * dy;
    if len2 < 1e-9 {
        return (p.0 - a.0).hypot(p.1 - a.1);
    }
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len2).clamp(0.0, 1.0);
    let q = (a.0 + t * dx, a.1 + t * dy);
    (p.0 - q.0).hypot(p.1 - q.1)
}

fn area(pts: &[(f32, f32)]) -> f32 {
    if pts.len() < 3 {
        return 0.0;
    }
    let mut s = 0.0f32;
    for i in 0..pts.len() {
        let a = pts[i];
        let b = pts[(i + 1) % pts.len()];
        s += a.0 * b.1 - b.0 * a.1;
    }
    s * 0.5
}

fn to_mm(pts: &[(f32, f32)], w: usize, h: usize, scale: f32) -> Vec<(f32, f32)> {
    let ox = -(w as f32) * scale * 0.5;
    let oy = (h as f32) * scale * 0.5;
    pts.iter()
        .map(|p| (ox + p.0 * scale, oy - p.1 * scale))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ring_mask() -> (usize, usize, Vec<bool>) {
        let (w, h) = (40usize, 40usize);
        let mut ink = vec![false; w * h];
        for y in 10..30 {
            for x in 10..30 {
                if !(x >= 15 && x < 25 && y >= 15 && y < 25) {
                    ink[y * w + x] = true;
                }
            }
        }
        (w, h, ink)
    }

    #[test]
    fn anillo_produce_exterior_y_agujero() {
        let (w, h, ink) = ring_mask();
        let shapes = trace_mask(w, h, &ink, 40.0);
        assert_eq!(shapes.len(), 1);
        let s = &shapes[0];
        assert!(s.outer.len() >= 4);
        assert_eq!(s.holes.len(), 1, "el anillo debe conservar su agujero");
        let outer_area = area(&s.outer).abs();
        let hole_area = area(&s.holes[0]).abs();
        assert!(outer_area > hole_area * 2.0);
        // Escala: 40 px -> 40 mm, centrado en el origen.
        let min_x = s.outer.iter().map(|p| p.0).fold(f32::MAX, f32::min);
        let max_x = s.outer.iter().map(|p| p.0).fold(f32::MIN, f32::max);
        assert!((min_x + 10.0).abs() < 1.5, "min_x={min_x}");
        assert!((max_x - 10.0).abs() < 1.5, "max_x={max_x}");
        assert!(s.outer.iter().all(|p| p.1.is_finite()));
    }

    #[test]
    fn dos_formas_separadas_se_vectorizan_por_separado() {
        let (w, h) = (30usize, 20usize);
        let mut ink = vec![false; w * h];
        for y in 5..15 {
            for x in 3..10 {
                ink[y * w + x] = true;
            }
            for x in 20..27 {
                ink[y * w + x] = true;
            }
        }
        let shapes = trace_mask(w, h, &ink, 30.0);
        assert_eq!(shapes.len(), 2);
        assert!(shapes.iter().all(|s| s.holes.is_empty()));
        assert!(shapes.iter().all(|s| s.outer.len() >= 4));
    }

    #[test]
    fn png_con_fondo_blanco_y_color_medio() {
        let mut img = RgbaImage::from_pixel(24, 24, image::Rgba([255, 255, 255, 255]));
        for y in 6..18 {
            for x in 6..18 {
                img.put_pixel(x, y, image::Rgba([220, 20, 40, 255]));
            }
        }
        let shapes = trace_rgba(&img, 24.0);
        assert_eq!(shapes.len(), 1);
        let [r, g, b] = shapes[0].rgb;
        assert!(r > 180 && g < 80 && b < 100, "color {r},{g},{b}");
    }

    #[test]
    fn fondo_transparente_usa_el_alfa() {
        let mut img = RgbaImage::from_pixel(20, 20, image::Rgba([0, 0, 0, 0]));
        for y in 4..16 {
            for x in 4..16 {
                img.put_pixel(x, y, image::Rgba([20, 80, 200, 255]));
            }
        }
        let shapes = trace_rgba(&img, 20.0);
        assert_eq!(shapes.len(), 1);
        assert!(shapes[0].holes.is_empty());
    }

    #[test]
    fn opciones_de_trazado_quitan_agujeros_y_filtran_por_area() {
        let (w, h, ink) = ring_mask();
        let mut img = RgbaImage::from_pixel(w as u32, h as u32, image::Rgba([255, 255, 255, 255]));
        for (i, &on) in ink.iter().enumerate() {
            if on {
                img.put_pixel((i % w) as u32, (i / w) as u32, image::Rgba([0, 0, 0, 255]));
            }
        }
        let mut opts = TraceOptions::default();
        opts.target_w_mm = 40.0;
        opts.keep_holes = false;
        let shapes = trace_rgba_with(&img, &opts);
        assert_eq!(shapes.len(), 1);
        assert!(shapes[0].holes.is_empty(), "keep_holes=false debe rellenar el centro");
        // Un área mínima enorme descarta la forma por completo.
        opts.min_area_mm2 = 10_000.0;
        assert!(trace_rgba_with(&img, &opts).is_empty());
    }

    /// Las funciones de `image` se compilan con PNG, JPEG y WebP: una imagen
    /// en cualquiera de esos formatos se puede vectorizar.
    #[test]
    fn decodifica_jpeg_y_webp() {
        use image::ImageEncoder;
        use std::io::Cursor;

        let img = RgbaImage::from_pixel(6, 4, image::Rgba([200, 30, 40, 255]));

        let mut jpg = Cursor::new(Vec::new());
        image::codecs::jpeg::JpegEncoder::new(&mut jpg)
            .encode_image(&img)
            .expect("codificar JPEG de prueba");
        let back = image::load_from_memory(jpg.get_ref()).expect("leer JPEG");
        assert_eq!((back.width(), back.height()), (6, 4));

        let mut webp = Cursor::new(Vec::new());
        image::codecs::webp::WebPEncoder::new_lossless(&mut webp)
            .write_image(img.as_raw(), 6, 4, image::ExtendedColorType::Rgba8)
            .expect("codificar WebP de prueba");
        let back = image::load_from_memory(webp.get_ref()).expect("leer WebP");
        assert_eq!((back.width(), back.height()), (6, 4));
    }

    #[test]
    fn clic_borra_solo_la_zona_conectada_del_mismo_color() {
        // Fondo blanco con dos manchas rojas separadas.
        let mut img = RgbaImage::from_pixel(7, 3, image::Rgba([255, 255, 255, 255]));
        for x in 0..2 {
            img.put_pixel(x, 1, image::Rgba([200, 0, 0, 255]));
        }
        for x in 4..7 {
            img.put_pixel(x, 1, image::Rgba([200, 0, 0, 255]));
        }
        remove_region_at(&mut img, 0, 1, 10);
        // La mancha pulsada desaparece.
        assert_eq!(img.get_pixel(0, 1)[3], 0);
        assert_eq!(img.get_pixel(1, 1)[3], 0);
        // La otra mancha y el fondo blanco no se tocan.
        assert_eq!(img.get_pixel(4, 1)[3], 255);
        assert_eq!(img.get_pixel(3, 0)[3], 255);
        // Un clic sobre fondo blanco quita el blanco conectado, no las manchas.
        remove_region_at(&mut img, 3, 0, 10);
        assert_eq!(img.get_pixel(3, 0)[3], 0);
        assert_eq!(img.get_pixel(4, 1)[3], 255);
    }

    #[test]
    fn quitar_fondo_respeta_los_blancos_interiores() {
        // Fondo azul con un aro blanco y un centro azul (como una «O»).
        let mut img = RgbaImage::from_pixel(40, 40, image::Rgba([20, 60, 200, 255]));
        for y in 10..30 {
            for x in 10..30 {
                img.put_pixel(x, y, image::Rgba([255, 255, 255, 255]));
            }
        }
        for y in 15..25 {
            for x in 15..25 {
                img.put_pixel(x, y, image::Rgba([20, 60, 200, 255]));
            }
        }
        let out = remove_background(&img, 24);
        // El fondo conectado al borde desaparece…
        assert_eq!(out.get_pixel(0, 0)[3], 0);
        // …el aro blanco se conserva…
        assert_eq!(out.get_pixel(10, 20)[3], 255);
        // …y el azul interior, aunque coincide con el fondo, también.
        assert_eq!(out.get_pixel(20, 20)[3], 255);
        // Una tolerancia menor no toca un fondo distinto.
        let out = remove_background(&img, 0);
        assert_eq!(out.get_pixel(0, 0)[3], 0);
        assert_eq!(out.get_pixel(20, 20)[3], 255);
    }

    #[test]
    fn quitar_fondo_deja_trazar_solo_la_figura() {
        let mut img = RgbaImage::from_pixel(30, 30, image::Rgba([240, 240, 240, 255]));
        for y in 8..22 {
            for x in 8..22 {
                img.put_pixel(x, y, image::Rgba([180, 30, 40, 255]));
            }
        }
        let limpio = remove_background(&img, 20);
        let mut opts = TraceOptions::default();
        opts.target_w_mm = 30.0;
        let shapes = trace_rgba_with(&limpio, &opts);
        assert_eq!(shapes.len(), 1);
        assert!(shapes[0].outer.len() >= 4);
    }
}
