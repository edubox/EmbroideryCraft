// SPDX-License-Identifier: GPL-3.0-or-later
//! Vista 3D del diseño sobre una prenda o una tela.
//!
//! Es una previsualización ligera y sin dependencias: proyecta las puntadas
//! del diseño compilado sobre un plano inclinado y las dibuja con grosor y
//! sombreado, delante de una camiseta, una tela plana o una toalla. Sirve para
//! hacerse una idea del resultado (posición, volumen y colores), no para
//! sustituir una muestra real.

use crate::design::{self, Design};
use crate::i18n::{t, tf};
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Shape, Stroke};

/// Superficie sobre la que se muestra el bordado.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fabric {
    Flat,
    Tee,
    Towel,
}

impl Fabric {
    pub const ALL: [Fabric; 3] = [Fabric::Flat, Fabric::Tee, Fabric::Towel];

    pub fn label(self) -> &'static str {
        match self {
            Fabric::Flat => t("Tela plana"),
            Fabric::Tee => t("Camiseta"),
            Fabric::Towel => t("Toalla"),
        }
    }
}

/// Estado de cámara y presentación de la vista 3D.
#[derive(Clone, Debug)]
pub struct View3D {
    /// Giro horizontal en radianes.
    pub yaw: f32,
    /// Inclinación en radianes (0 = de frente, 1,2 = casi cenital).
    pub pitch: f32,
    /// Zoom relativo.
    pub zoom: f32,
    pub fabric: Fabric,
    pub show_fabric: bool,
    /// Volumen de las puntadas (0 = plano, 1 = normal, 2 = exagerado).
    pub relief: f32,
    /// Giro automático mientras la ventana está abierta.
    pub spin: bool,
}

impl Default for View3D {
    fn default() -> Self {
        Self {
            yaw: -0.35,
            pitch: 0.22,
            zoom: 1.0,
            fabric: Fabric::Tee,
            show_fabric: true,
            relief: 1.0,
            spin: false,
        }
    }
}

impl View3D {
    pub fn reset(&mut self) {
        *self = Self {
            fabric: self.fabric,
            ..Self::default()
        };
    }
}

fn shade(c: [u8; 3], f: f32) -> Color32 {
    let m = |v: u8| (v as f32 * f).clamp(0.0, 255.0) as u8;
    Color32::from_rgb(m(c[0]), m(c[1]), m(c[2]))
}

/// Dibuja la escena dentro del rectángulo disponible y devuelve la respuesta
/// (para poder arrastrar y girar).
pub fn draw(ui: &mut egui::Ui, design: Option<&Design>, state: &mut View3D) -> egui::Response {
    let size = egui::vec2(
        ui.available_width().max(320.0),
        ui.available_height().clamp(320.0, 640.0),
    );
    let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    if response.dragged() {
        let d = response.drag_delta();
        state.yaw += d.x * 0.010;
        state.pitch = (state.pitch + d.y * 0.006).clamp(-0.9, 1.25);
    }
    if response.hovered() {
        let scroll = ui.ctx().input(|i| i.raw_scroll_delta.y);
        if scroll.abs() > 0.1 {
            state.zoom = (state.zoom * (1.0 + scroll * 0.0015)).clamp(0.3, 4.0);
        }
    }

    let painter = ui.painter_at(rect);
    // Fondo con un degradado suave de estudio.
    painter.rect_filled(rect, 10.0, Color32::from_rgb(0x12, 0x16, 0x1B));
    let glow = Rect::from_center_size(rect.center(), rect.size() * 0.9);
    painter.rect_filled(glow, 18.0, Color32::from_rgb(0x1B, 0x22, 0x2A));

    let Some(design) = design else {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            t("No hay diseño que previsualizar"),
            egui::FontId::proportional(18.0),
            Color32::from_gray(0x9A),
        );
        return response;
    };

    let w = design.stats.width_mm().max(20.0);
    let h = design.stats.height_mm().max(20.0);
    let span = w.max(h).max(40.0);
    let base = rect.width().min(rect.height()) * 0.62 / span * state.zoom;

    let (sy, cy) = state.yaw.sin_cos();
    let (sp, cp) = state.pitch.sin_cos();
    // Cámara: rota, inclina y proyecta con perspectiva suave.
    let cam = 1200.0f32;
    let focal = 1400.0f32;
    let proj = |x: f32, y: f32, z: f32| -> (Pos2, f32) {
        let xr = x * cy + z * sy;
        let zr = -x * sy + z * cy;
        let yr = y * cp - zr * sp;
        let zz = y * sp + zr * cp + cam;
        let s = focal / zz.max(240.0);
        (
            Pos2::new(
                rect.center().x + xr * s * base,
                rect.center().y - yr * s * base,
            ),
            s * base,
        )
    };

    let cx = design.stats.min_x + w * 0.5;
    let cy0 = design.stats.min_y + h * 0.5;
    let fp = |x: f32, y: f32, z: f32| proj(x - cx, y - cy0, z);

    if state.show_fabric {
        draw_fabric(&painter, state.fabric, w, h, &fp);
    }

    // Sombra suave del bordado sobre la tela.
    let mut prev: Option<(f32, f32, usize)> = None;
    for st in &design.stitches {
        if st.jump {
            prev = None;
            continue;
        }
        if let Some((px, py, pc)) = prev {
            let (a, _) = fp(px, py, 0.05);
            let (b, _) = fp(st.x, st.y, 0.05);
            let col = design
                .color_indices
                .get(pc)
                .copied()
                .unwrap_or(pc)
                .min(design::DEFAULT_PALETTE.len() - 1);
            let rgb = design::DEFAULT_PALETTE[col];
            let c = Color32::from_rgba_unmultiplied(rgb[0] / 3, rgb[1] / 3, rgb[2] / 3, 110);
            painter.line_segment([a + egui::vec2(1.5, 2.0), b + egui::vec2(1.5, 2.0)], Stroke::new(2.0_f32, c));
        }
        prev = Some((st.x, st.y, st.color));
    }

    // Puntadas con grosor y sombreado según la dirección.
    let light = egui::vec2(-0.45, -0.9);
    let mut prev: Option<(f32, f32)> = None;
    for st in &design.stitches {
        if st.jump {
            prev = None;
            continue;
        }
        let col = design
            .color_indices
            .get(st.color)
            .copied()
            .unwrap_or(st.color)
            .min(design::DEFAULT_PALETTE.len() - 1);
        let rgb = design::DEFAULT_PALETTE[col];
        if let Some((px, py)) = prev {
            let rise = 0.45 * state.relief;
            let (a, sa) = fp(px, py, rise);
            let (b, sb) = fp(st.x, st.y, rise);
            let dx = b.x - a.x;
            let dy = b.y - a.y;
            let len = (dx * dx + dy * dy).sqrt().max(1e-3);
            let nx = -dy / len;
            let ny = dx / len;
            let mut lum = 0.82 + 0.30 * (nx * light.x + ny * light.y);
            // Las pasadas perpendiculares al observador se ven más oscuras.
            lum *= 0.85 + 0.15 * (dy.abs() / len);
            let width = (0.42 * sa).clamp(1.1, 7.0);
            let c = shade(rgb, lum.clamp(0.45, 1.35));
            painter.add(Shape::line_segment([a, b], Stroke::new(width, c)));
            let _ = sb;
        }
        prev = Some((st.x, st.y));
    }

    // Texto de ayuda y estado.
    painter.text(
        rect.left_bottom() + egui::vec2(12.0, -12.0),
        egui::Align2::LEFT_BOTTOM,
        t("Arrastra para girar · rueda para acercar"),
        egui::FontId::proportional(12.0),
        Color32::from_gray(0x8C),
    );
    let label = tf("{} · {} puntadas", &[&format!("{:}", state.fabric.label()), &format!("{:}", design.stats.stitch_count)]);
    painter.text(
        rect.right_bottom() + egui::vec2(-12.0, -12.0),
        egui::Align2::RIGHT_BOTTOM,
        label,
        egui::FontId::proportional(12.0),
        Color32::from_gray(0x8C),
    );

    if state.spin {
        state.yaw += 0.006;
        ui.ctx().request_repaint();
    }
    response
}

/// Dibuja la prenda o tela de fondo, ya proyectada.
fn draw_fabric<F>(painter: &egui::Painter, fabric: Fabric, w: f32, h: f32, fp: &F)
where
    F: Fn(f32, f32, f32) -> (Pos2, f32),
{
    let w = w.max(60.0);
    let h = h.max(60.0);
    let quad = |pts: [(f32, f32); 4], fill: Color32, stroke: Color32| {
        let p: Vec<Pos2> = pts.iter().map(|&(x, y)| fp(x, y, -1.2).0).collect();
        painter.add(Shape::convex_polygon(p.clone(), fill, Stroke::new(1.5_f32, stroke)));
        p
    };
    match fabric {
        Fabric::Flat => {
            let bw = w * 1.55;
            let bh = h * 1.55;
            quad(
                [
                    (-bw, -bh),
                    (bw, -bh),
                    (bw, bh),
                    (-bw, bh),
                ],
                Color32::from_rgb(0xC9, 0xC4, 0xB8),
                Color32::from_rgb(0x8F, 0x8A, 0x80),
            );
            // Trama: líneas horizontales finas.
            for k in 1..12 {
                let y = -bh + (2.0 * bh) * k as f32 / 12.0;
                let a = fp(-bw, y, -1.19).0;
                let b = fp(bw, y, -1.19).0;
                painter.line_segment(
                    [a, b],
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(90, 86, 78, 26)),
                );
            }
        }
        Fabric::Tee => {
            let bw = w * 1.25;
            let bh = h * 1.45;
            let sleeve = w * 0.55;
            let body = Color32::from_rgb(0xD8, 0xD4, 0xCB);
            let edge = Color32::from_rgb(0x8E, 0x8A, 0x82);
            quad(
                [(-bw, -bh), (bw, -bh), (bw, bh), (-bw, bh)],
                body,
                edge,
            );
            quad(
                [(-bw, bh * 0.55), (-bw - sleeve, bh * 0.9), (-bw - sleeve * 0.8, bh * 0.35), (-bw, bh * 0.2)],
                body,
                edge,
            );
            quad(
                [(bw, bh * 0.55), (bw + sleeve, bh * 0.9), (bw + sleeve * 0.8, bh * 0.35), (bw, bh * 0.2)],
                body,
                edge,
            );
            // Cuello.
            let collar: Vec<Pos2> = (0..=24)
                .map(|k| {
                    let a = std::f32::consts::PI + k as f32 * std::f32::consts::PI / 24.0;
                    fp(a.cos() * bw * 0.36, bh + a.sin() * bh * 0.10, -1.19).0
                })
                .collect();
            painter.add(Shape::line(collar, Stroke::new(2.0_f32, edge)));
        }
        Fabric::Towel => {
            let bw = w * 1.5;
            let bh = h * 1.5;
            let body = Color32::from_rgb(0xB9, 0xC9, 0xC2);
            let edge = Color32::from_rgb(0x77, 0x8B, 0x84);
            quad(
                [(-bw, -bh), (bw, -bh), (bw, bh), (-bw, bh)],
                body,
                edge,
            );
            // Rizo de la toalla: franjas verticales.
            for k in 0..16 {
                let x = -bw + (2.0 * bw) * (k as f32 + 0.5) / 16.0;
                let a = fp(x, -bh, -1.19).0;
                let b = fp(x, bh, -1.19).0;
                let c = if k % 2 == 0 {
                    Color32::from_rgba_unmultiplied(0, 0, 0, 18)
                } else {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 20)
                };
                painter.line_segment([a, b], Stroke::new(3.0_f32, c));
            }
            // Dobladillo superior.
            let a = fp(-bw, bh - 6.0, -1.18).0;
            let b = fp(bw, bh - 6.0, -1.18).0;
            painter.line_segment([a, b], Stroke::new(2.0_f32, edge));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_vista_3d_tiene_estado_por_defecto_sensato() {
        let v = View3D::default();
        assert!(v.zoom > 0.0);
        assert!(v.pitch.abs() < 1.3);
        assert_eq!(v.fabric, Fabric::Tee);
        assert!(v.show_fabric);
    }

    #[test]
    fn reiniciar_conserva_la_prenda() {
        let mut v = View3D {
            fabric: Fabric::Towel,
            yaw: 2.0,
            zoom: 3.0,
            ..Default::default()
        };
        v.reset();
        assert_eq!(v.fabric, Fabric::Towel);
        assert!((v.zoom - 1.0).abs() < 0.001);
    }

    #[test]
    fn sombreado_no_se_sale_de_rango() {
        let c = shade([200, 100, 50], 1.4);
        assert_eq!(c, Color32::from_rgb(255, 140, 70));
        let d = shade([10, 10, 10], 0.0);
        assert_eq!(d, Color32::BLACK);
    }
}
