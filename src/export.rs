// SPDX-License-Identifier: GPL-3.0-or-later
//! Exportación e impresión: PNG, SVG y pintado de la vista previa.
//!
//! Todo trabaja en mm y usa el colorway activo para resolver los hilos.

use crate::i18n::{t, tf};
use std::path::Path;

use eframe::egui::{self, Color32, Painter, Pos2, Rect, Stroke};

use crate::design::{Design, DEFAULT_PALETTE};

/// Caja del diseño en mm: (min_x, min_y, max_x, max_y).
pub fn design_bbox(design: &Design) -> Option<(f32, f32, f32, f32)> {
    let mut it = design.stitches.iter();
    let first = it.next()?;
    let (mut x0, mut y0, mut x1, mut y1) = (first.x, first.y, first.x, first.y);
    for s in it {
        x0 = x0.min(s.x);
        x1 = x1.max(s.x);
        y0 = y0.min(s.y);
        y1 = y1.max(s.y);
    }
    Some((x0, y0, x1, y1))
}

fn slot_color(design: &Design, colorway: Option<&[usize]>, slot: usize) -> [u8; 3] {
    let def = design.color_indices.get(slot).copied().unwrap_or(0);
    let idx = colorway
        .and_then(|cw| cw.get(slot).copied())
        .unwrap_or(def);
    DEFAULT_PALETTE.get(idx).copied().unwrap_or([0, 0, 0])
}

/// Renderiza el diseño a un PNG. Devuelve los bytes codificados.
pub fn png_bytes(
    design: &Design,
    colorway: Option<&[usize]>,
    px_per_mm: f32,
) -> Result<Vec<u8>, String> {
    let (x0, y0, x1, y1) = design_bbox(design).ok_or(t("El diseño no tiene puntadas"))?;
    let margin = 4.0_f32;
    let w_mm = (x1 - x0).abs() + margin * 2.0;
    let h_mm = (y1 - y0).abs() + margin * 2.0;
    let ppm = px_per_mm.clamp(0.5, 40.0);
    let w = ((w_mm * ppm).ceil() as u32).clamp(1, 12_000);
    let h = ((h_mm * ppm).ceil() as u32).clamp(1, 12_000);

    let mut img = image::RgbaImage::from_pixel(w, h, image::Rgba([255, 255, 255, 255]));
    let to_px = |x: f32, y: f32| -> (f32, f32) {
        (
            (x - x0 + margin) * ppm,
            // Y del diseño hacia arriba → Y de imagen hacia abajo.
            (y1 - y + margin) * ppm,
        )
    };
    let thickness = (ppm * 0.38).clamp(1.0, 6.0);

    let mut prev: Option<(usize, f32, f32)> = None;
    for st in &design.stitches {
        if st.jump {
            prev = None;
            continue;
        }
        if let Some((pc, px, py)) = prev {
            if pc == st.color {
                let (ax, ay) = to_px(px, py);
                let (bx, by) = to_px(st.x, st.y);
                let c = slot_color(design, colorway, st.color);
                image_line(&mut img, ax, ay, bx, by, c, thickness);
            }
        }
        prev = Some((st.color, st.x, st.y));
    }

    let mut out = std::io::Cursor::new(Vec::new());
    let enc = image::DynamicImage::ImageRgba8(img)
        .write_to(&mut out, image::ImageFormat::Png)
        .map_err(|e| tf("No se pudo codificar el PNG: {}", &[&format!("{e:}")]))?;
    let _ = enc;
    Ok(out.into_inner())
}

/// Guarda el diseño como PNG en `path`.
pub fn write_png(
    design: &Design,
    colorway: Option<&[usize]>,
    path: &Path,
    px_per_mm: f32,
) -> Result<(), String> {
    let bytes = png_bytes(design, colorway, px_per_mm)?;
    std::fs::write(path, bytes).map_err(|e| tf("No se pudo escribir el PNG: {}", &[&format!("{e:}")]))
}

/// Guarda el diseño como SVG (polilíneas por color, en mm).
pub fn write_svg(
    design: &Design,
    colorway: Option<&[usize]>,
    path: &Path,
) -> Result<(), String> {
    let svg = svg_string(design, colorway)?;
    std::fs::write(path, svg).map_err(|e| tf("No se pudo escribir el SVG: {}", &[&format!("{e:}")]))
}

pub fn svg_string(design: &Design, colorway: Option<&[usize]>) -> Result<String, String> {
    let (x0, y0, x1, y1) = design_bbox(design).ok_or(t("El diseño no tiene puntadas"))?;
    let margin = 4.0_f32;
    let w = (x1 - x0).abs() + margin * 2.0;
    let h = (y1 - y0).abs() + margin * 2.0;

    let mut out = String::new();
    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    out.push_str(&tf("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}mm\" height=\"{}mm\" viewBox=\"0 0 {} {}\">\n", &[&format!("{w:.2}"), &format!("{h:.2}"), &format!("{w:.2}"), &format!("{h:.2}")]));
    out.push_str("<rect width=\"100%\" height=\"100%\" fill=\"#ffffff\"/>\n");
    // Grupo con Y invertida: el diseño usa Y hacia arriba.
    out.push_str(&tf("<g transform=\"translate({},{}) scale(1,-1)\" fill=\"none\" stroke-linecap=\"round\" stroke-linejoin=\"round\" stroke-width=\"0.35\">\n", &[&format!("{:.3}", margin - x0), &format!("{:.3}", margin + y1)]));

    let mut current: Option<(usize, Vec<(f32, f32)>)> = None;
    let flush = |out: &mut String, cur: &mut Option<(usize, Vec<(f32, f32)>)>| {
        if let Some((slot, pts)) = cur.take() {
            if pts.len() >= 2 {
                let c = slot_color(design, colorway, slot);
                out.push_str(&tf("<path stroke=\"#{}{}{}\" d=\"", &[&format!("{:02X}", c[0]), &format!("{:02X}", c[1]), &format!("{:02X}", c[2])]));
                for (i, (x, y)) in pts.iter().enumerate() {
                    out.push_str(&format!(
                        "{}{:.3},{:.3} ",
                        if i == 0 { "M" } else { "L" },
                        x,
                        y
                    ));
                }
                out.push_str("\"/>\n");
            }
        }
    };

    for st in &design.stitches {
        if st.jump {
            flush(&mut out, &mut current);
            continue;
        }
        match &mut current {
            Some((slot, pts)) if *slot == st.color => pts.push((st.x, st.y)),
            Some(_) => {
                flush(&mut out, &mut current);
                current = Some((st.color, vec![(st.x, st.y)]));
            }
            None => current = Some((st.color, vec![(st.x, st.y)])),
        }
    }
    flush(&mut out, &mut current);

    out.push_str("</g>\n</svg>\n");
    Ok(out)
}

/// Pinta una vista previa del diseño dentro de `rect` (sin interacción).
pub fn paint_preview(
    painter: &Painter,
    rect: Rect,
    design: &Design,
    colorway: Option<&[usize]>,
) {
    painter.rect_filled(rect, 2.0, Color32::WHITE);
    painter.rect_stroke(rect, 2.0, Stroke::new(1.0_f32, Color32::from_gray(0x8A)));

    let Some((x0, y0, x1, y1)) = design_bbox(design) else {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            t("Diseño vacío"),
            egui::FontId::proportional(13.0),
            Color32::from_gray(0x66),
        );
        return;
    };
    let w = (x1 - x0).abs().max(1e-3);
    let h = (y1 - y0).abs().max(1e-3);
    let s = ((rect.width() / w) * 0.9).min((rect.height() / h) * 0.9);
    let cx = (x0 + x1) / 2.0;
    let cy = (y0 + y1) / 2.0;
    let map = |x: f32, y: f32| -> Pos2 {
        Pos2::new(
            rect.center().x + (x - cx) * s,
            rect.center().y - (y - cy) * s,
        )
    };

    let width = (s * 0.5).clamp(1.2, 4.0);
    let mut prev: Option<(usize, f32, f32)> = None;
    for st in &design.stitches {
        if st.jump {
            prev = None;
            continue;
        }
        if let Some((pc, px, py)) = prev {
            if pc == st.color {
                let c = slot_color(design, colorway, st.color);
                painter.line_segment(
                    [map(px, py), map(st.x, st.y)],
                    Stroke::new(width, Color32::from_rgb(c[0], c[1], c[2])),
                );
            }
        }
        prev = Some((st.color, st.x, st.y));
    }
}

/// Línea con grosor sobre una imagen RGBA (Bresenham + pincel cuadrado).
fn image_line(
    img: &mut image::RgbaImage,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    color: [u8; 3],
    thickness: f32,
) {
    let (mut x0, mut y0) = (x0.round() as i32, y0.round() as i32);
    let (x1, y1) = (x1.round() as i32, y1.round() as i32);
    let dx = (x1 - x0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let dy = -(y1 - y0).abs();
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    let r = (thickness / 2.0).max(0.5) as i32;
    let px = image::Rgba([color[0], color[1], color[2], 255]);

    loop {
        for oy in -r..=r {
            for ox in -r..=r {
                let x = x0 + ox;
                let y = y0 + oy;
                if x >= 0 && y >= 0 && (x as u32) < img.width() && (y as u32) < img.height() {
                    img.put_pixel(x as u32, y as u32, px);
                }
            }
        }
        if x0 == x1 && y0 == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x0 += sx;
        }
        if e2 <= dx {
            err += dx;
            y0 += sy;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::design::{sample_design, Stitch};

    #[test]
    fn bbox_de_diseno_vacio_es_none() {
        let d = Design::default();
        assert!(design_bbox(&d).is_none());
    }

    #[test]
    fn svg_contiene_los_colores_y_puntos() {
        let d = sample_design();
        let svg = svg_string(&d, None).expect("svg");
        assert!(svg.contains("<svg"));
        assert!(svg.contains("stroke=\"#"));
        assert!(svg.contains("scale(1,-1)"));
    }

    #[test]
    fn png_tiene_firma_y_tamano() {
        let mut d = Design::default();
        d.color_indices.push(0);
        d.stitches.push(Stitch { x: 0.0, y: 0.0, color: 0, jump: false });
        d.stitches.push(Stitch { x: 10.0, y: 0.0, color: 0, jump: false });
        let bytes = png_bytes(&d, None, 4.0).expect("png");
        assert!(bytes.starts_with(&[0x89, b'P', b'N', b'G']));
        assert!(bytes.len() > 60);
    }

    #[test]
    fn colorway_remeapea_el_hilo_del_slot() {
        let mut d = Design::default();
        d.color_indices.push(0);
        let base = slot_color(&d, None, 0);
        assert_eq!(base, DEFAULT_PALETTE[0]);

        // El colorway activo manda sobre la asignación base del diseño.
        assert_eq!(slot_color(&d, Some(&[3]), 0), DEFAULT_PALETTE[3]);

        // Si el colorway no cubre el slot, se usa la asignación base.
        assert_eq!(slot_color(&d, Some(&[]), 0), base);
    }
}
