// SPDX-License-Identifier: GPL-3.0-or-later
//! Foto-bordado: convierte una fotografía en unos pocos rellenos de color con
//! densidad variable. Las zonas oscuras se cosen más juntas y las claras más
//! separadas, de modo que el retrato se lee por tono además de por color.
//!
//! 1. La imagen se reduce (máx. 420 px) y se cuantiza a una paleta pequeña
//!    (median cut) o a niveles de gris.
//! 2. La luminancia se divide en bandas; cada banda recibe un espaciado de
//!    relleno distinto (oscuro = denso).
//! 3. Cada combinación color × banda se traza con el motor de `autodigitize`
//!    (contornos con agujeros) y se devuelve como una forma lista para crear
//!    un objeto de relleno.

use image::RgbaImage;

use crate::autodigitize::{self, TraceOptions};

/// Ajustes del foto-bordado.
#[derive(Clone, Debug, PartialEq)]
pub struct PhotoOptions {
    /// Ancho final del bordado en mm.
    pub target_w_mm: f32,
    /// Número de colores (2–8). `0` = escala de grises.
    pub colors: usize,
    /// Bandas de luminancia por color (1–4); cada una cambia la densidad.
    pub bands: usize,
    /// Separación de las líneas de relleno en las zonas oscuras (mm).
    pub dark_spacing: f32,
    /// Separación en las zonas claras (mm).
    pub light_spacing: f32,
    /// Ángulo de las pasadas de relleno (grados).
    pub angle: f32,
    /// Área mínima de cada mancha (mm²).
    pub min_area_mm2: f32,
    /// Simplificación de contornos (mm).
    pub simplify_mm: f32,
    /// Conservar agujeros interiores (ojos, huecos del fondo…).
    pub keep_holes: bool,
    /// Tope de objetos para no bloquear la edición.
    pub max_objects: usize,
}

impl Default for PhotoOptions {
    fn default() -> Self {
        Self {
            target_w_mm: 90.0,
            colors: 4,
            bands: 2,
            dark_spacing: 0.5,
            light_spacing: 1.2,
            angle: 45.0,
            min_area_mm2: 0.6,
            simplify_mm: 0.2,
            keep_holes: true,
            max_objects: 220,
        }
    }
}

/// Forma trazada de una foto, con su color y densidad de relleno.
#[derive(Clone, Debug, PartialEq)]
pub struct PhotoShape {
    pub outer: Vec<(f32, f32)>,
    pub holes: Vec<Vec<(f32, f32)>>,
    pub rgb: [u8; 3],
    /// Separación de líneas de relleno (mm): menor = más denso.
    pub density: f32,
    /// Tono 0 (oscuro) … 1 (claro); se usa para ordenar las capas.
    pub tone: f32,
}

/// Convierte la imagen en formas. El llamador decide si antes quita el fondo.
pub fn digitize(img: &RgbaImage, opts: &PhotoOptions) -> Vec<PhotoShape> {
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return Vec::new();
    }
    // Igual que el trazador: lado máximo 420 px para que el proceso sea rápido.
    let scale = (420.0 / w.max(h) as f32).min(1.0);
    let (w, h) = (
        ((w as f32 * scale).round() as u32).max(1),
        ((h as f32 * scale).round() as u32).max(1),
    );
    let work = if (w, h) != img.dimensions() {
        image::imageops::resize(img, w, h, image::imageops::FilterType::Triangle)
    } else {
        img.clone()
    };
    let (w, h) = (work.width() as usize, work.height() as usize);
    let pixels = work.as_raw();
    let ink: Vec<bool> = (0..w * h)
        .map(|i| pixels[i * 4 + 3] >= 128)
        .collect();
    let luma: Vec<f32> = (0..w * h)
        .map(|i| {
            let p = &pixels[i * 4..i * 4 + 3];
            0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32
        })
        .collect();
    let total = ink.iter().filter(|v| **v).count();
    if total == 0 {
        return Vec::new();
    }

    let bands = opts.bands.clamp(1, 4);
    let thresholds = luma_thresholds(&luma, &ink, bands);

    // Paleta: colores cuantizados o un único grupo en grises.
    let gray = opts.colors < 2;
    let palette = if gray {
        vec![[0u8, 0, 0]]
    } else {
        let mut sample: Vec<[u8; 3]> = Vec::new();
        let step = (total / 20_000).max(1);
        let mut n = 0usize;
        for i in 0..w * h {
            if !ink[i] {
                continue;
            }
            if n % step == 0 {
                sample.push([pixels[i * 4], pixels[i * 4 + 1], pixels[i * 4 + 2]]);
            }
            n += 1;
        }
        median_cut(&sample, opts.colors.clamp(2, 8))
    };
    let colors = palette.len();

    // Asigna cada píxel a (color, banda).
    let mut groups: Vec<Vec<u32>> = vec![Vec::new(); colors * bands];
    for i in 0..w * h {
        if !ink[i] {
            continue;
        }
        let band = thresholds
            .iter()
            .filter(|t| luma[i] >= **t)
            .count()
            .min(bands - 1);
        let ci = if gray {
            0
        } else {
            let rgb = [pixels[i * 4], pixels[i * 4 + 1], pixels[i * 4 + 2]];
            nearest(&palette, rgb)
        };
        groups[ci * bands + band].push(i as u32);
    }

    let mut trace_opts = TraceOptions {
        target_w_mm: opts.target_w_mm.clamp(10.0, 300.0),
        min_area_mm2: opts.min_area_mm2.max(0.05),
        simplify_mm: opts.simplify_mm.max(0.02),
        // El blanco puro también puede ser tinta (se marca como 254 al pintar
        // la máscara), así que el umbral se deja al máximo.
        white_cutoff: 254,
        alpha_cutoff: 128,
        keep_holes: opts.keep_holes,
    };
    let _ = &mut trace_opts;

    let mut out: Vec<PhotoShape> = Vec::new();
    for ci in 0..colors {
        for band in 0..bands {
            let group = &groups[ci * bands + band];
            if group.is_empty() {
                continue;
            }
            // Color medio real del grupo (en grises, el tono medio).
            let mut sum = [0u64; 3];
            for &idx in group {
                let i = idx as usize * 4;
                sum[0] += pixels[i] as u64;
                sum[1] += pixels[i + 1] as u64;
                sum[2] += pixels[i + 2] as u64;
            }
            let n = group.len() as u64;
            let mut rgb = [
                (sum[0] / n) as u8,
                (sum[1] / n) as u8,
                (sum[2] / n) as u8,
            ];
            if gray {
                let g = ((0.299 * rgb[0] as f32
                    + 0.587 * rgb[1] as f32
                    + 0.114 * rgb[2] as f32)
                    .round() as u8)
                    .min(254);
                rgb = [g, g, g];
            }
            // Máscara RGBA: tinta opaca (nunca 255 en los tres canales) y
            // resto transparente, para que `trace_rgba_with` no descarte el
            // blanco.
            let mut mask = RgbaImage::new(w as u32, h as u32);
            for &idx in group {
                let i = idx as usize;
                mask.put_pixel(
                    (i % w) as u32,
                    (i / w) as u32,
                    image::Rgba([
                        rgb[0].min(254),
                        rgb[1].min(254),
                        rgb[2].min(254),
                        255,
                    ]),
                );
            }
            let shapes = autodigitize::trace_rgba_with(&mask, &trace_opts);
            let t = (band as f32 + 0.5) / bands as f32;
            let spacing = opts.dark_spacing
                + (opts.light_spacing - opts.dark_spacing) * t;
            let density = spacing.clamp(0.25, 1.6);
            for s in shapes {
                out.push(PhotoShape {
                    outer: s.outer,
                    holes: s.holes,
                    rgb,
                    density,
                    tone: t,
                });
            }
        }
    }

    // Capas claras primero y detalles oscuros encima (como en un retrato).
    out.sort_by(|a, b| {
        b.tone
            .partial_cmp(&a.tone)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    if out.len() > opts.max_objects.max(8) {
        // Conserva las manchas más grandes y vuelve a ordenar por tono.
        out.sort_by(|a, b| area(b).partial_cmp(&area(a)).unwrap_or(std::cmp::Ordering::Equal));
        out.truncate(opts.max_objects.max(8));
        out.sort_by(|a, b| {
            b.tone
                .partial_cmp(&a.tone)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
    }
    out
}

fn area(s: &PhotoShape) -> f32 {
    polygon_area(&s.outer).abs()
}

fn polygon_area(poly: &[(f32, f32)]) -> f32 {
    if poly.len() < 3 {
        return 0.0;
    }
    let mut a = 0.0;
    for i in 0..poly.len() {
        let p = poly[i];
        let q = poly[(i + 1) % poly.len()];
        a += p.0 * q.1 - q.0 * p.1;
    }
    a * 0.5
}

/// Umbrales de luminancia por cuantiles; longitud `bands - 1`.
fn luma_thresholds(luma: &[f32], ink: &[bool], bands: usize) -> Vec<f32> {
    if bands <= 1 {
        return Vec::new();
    }
    let mut vals: Vec<f32> = luma
        .iter()
        .zip(ink)
        .filter(|(_, ink)| **ink)
        .map(|(l, _)| *l)
        .collect();
    if vals.is_empty() {
        return vec![128.0; bands - 1];
    }
    vals.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    (1..bands)
        .map(|b| {
            let pos = (vals.len() * b / bands).min(vals.len() - 1);
            vals[pos]
        })
        .collect()
}

fn nearest(palette: &[[u8; 3]], rgb: [u8; 3]) -> usize {
    let mut best = 0;
    let mut best_d = i32::MAX;
    for (i, p) in palette.iter().enumerate() {
        let dr = p[0] as i32 - rgb[0] as i32;
        let dg = p[1] as i32 - rgb[1] as i32;
        let db = p[2] as i32 - rgb[2] as i32;
        let d = dr * dr + dg * dg + db * db;
        if d < best_d {
            best_d = d;
            best = i;
        }
    }
    best
}

/// Cuantización por división de cajas (median cut).
fn median_cut(pixels: &[[u8; 3]], k: usize) -> Vec<[u8; 3]> {
    if pixels.is_empty() {
        return vec![[0, 0, 0]];
    }
    let k = k.max(2);
    let mut boxes: Vec<Vec<[u8; 3]>> = vec![pixels.to_vec()];
    while boxes.len() < k {
        let mut pick: Option<(usize, u64)> = None;
        for (i, b) in boxes.iter().enumerate() {
            if b.len() < 2 {
                continue;
            }
            let (range, _) = box_range(b);
            let score = range as u64 * b.len() as u64;
            if pick.map(|(_, s)| score > s).unwrap_or(true) {
                pick = Some((i, score));
            }
        }
        let Some((idx, _)) = pick else {
            break;
        };
        let mut b = boxes.remove(idx);
        let (_, channel) = box_range(&b);
        b.sort_unstable_by_key(|p| p[channel]);
        let mid = b.len() / 2;
        let right = b.split_off(mid);
        boxes.push(b);
        boxes.push(right);
    }
    boxes
        .into_iter()
        .filter(|b| !b.is_empty())
        .map(|b| {
            let mut sum = [0u64; 3];
            for p in &b {
                sum[0] += p[0] as u64;
                sum[1] += p[1] as u64;
                sum[2] += p[2] as u64;
            }
            let n = b.len() as u64;
            [
                (sum[0] / n) as u8,
                (sum[1] / n) as u8,
                (sum[2] / n) as u8,
            ]
        })
        .collect()
}

/// Rango máximo por canal y el canal con ese rango.
fn box_range(b: &[[u8; 3]]) -> (u8, usize) {
    let mut lo = [255u8; 3];
    let mut hi = [0u8; 3];
    for p in b {
        for c in 0..3 {
            lo[c] = lo[c].min(p[c]);
            hi[c] = hi[c].max(p[c]);
        }
    }
    let mut best = 0;
    let mut best_r = 0;
    for c in 0..3 {
        let r = hi[c] - lo[c];
        if r > best_r {
            best_r = r;
            best = c;
        }
    }
    (best_r, best)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gradient() -> RgbaImage {
        RgbaImage::from_fn(40, 20, |x, _| {
            let v = (x * 255 / 39) as u8;
            image::Rgba([v, v, v, 255])
        })
    }

    #[test]
    fn grises_generan_densidad_variable() {
        let opts = PhotoOptions {
            colors: 0,
            bands: 3,
            dark_spacing: 0.4,
            light_spacing: 1.4,
            min_area_mm2: 0.05,
            ..PhotoOptions::default()
        };
        let shapes = digitize(&gradient(), &opts);
        assert!(!shapes.is_empty(), "debe trazar al menos una banda");
        let min = shapes
            .iter()
            .map(|s| s.density)
            .fold(f32::MAX, f32::min);
        let max = shapes
            .iter()
            .map(|s| s.density)
            .fold(f32::MIN, f32::max);
        assert!(
            max - min > 0.2,
            "las bandas deben tener densidades distintas ({min} .. {max})"
        );
    }

    #[test]
    fn pocos_colores_limita_la_paleta() {
        let img = RgbaImage::from_fn(40, 40, |x, y| {
            let rgb = if x < 20 && y < 20 {
                [220, 30, 30]
            } else if x >= 20 && y < 20 {
                [30, 200, 40]
            } else if x < 20 {
                [30, 40, 220]
            } else {
                [240, 240, 30]
            };
            image::Rgba([rgb[0], rgb[1], rgb[2], 255])
        });
        let opts = PhotoOptions {
            colors: 2,
            bands: 1,
            min_area_mm2: 0.05,
            ..PhotoOptions::default()
        };
        let shapes = digitize(&img, &opts);
        let mut colors: Vec<[u8; 3]> = shapes.iter().map(|s| s.rgb).collect();
        colors.sort_unstable();
        colors.dedup();
        assert!(colors.len() <= 2, "no debe superar los 2 colores");
        assert!(shapes.len() >= 2, "cada color debe ser una forma");
    }

    #[test]
    fn el_blanco_no_se_descarta() {
        let img = RgbaImage::from_pixel(30, 30, image::Rgba([255, 255, 255, 255]));
        let opts = PhotoOptions {
            colors: 0,
            bands: 1,
            min_area_mm2: 0.05,
            ..PhotoOptions::default()
        };
        let shapes = digitize(&img, &opts);
        assert_eq!(shapes.len(), 1, "un fondo blanco opaco sigue siendo tinta");
        assert_eq!(shapes[0].rgb, [254, 254, 254]);
    }

    #[test]
    fn imagen_transparente_no_genera_nada() {
        let img = RgbaImage::new(20, 20);
        assert!(digitize(&img, &PhotoOptions::default()).is_empty());
    }
}
