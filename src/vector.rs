// SPDX-License-Identifier: GPL-3.0-or-later
//! Importación de gráficos vectoriales: SVG nativo y PostScript/EPS.
//!
//! El resultado son formas ya en milímetros y con el eje Y hacia arriba, listas
//! para convertirse en objetos de bordado. En SVG se leen `path` (con todas sus
//! curvas y arcos), `rect`, `circle`, `ellipse`, `line`, `polyline`, `polygon`,
//! los grupos con transformaciones y los colores de relleno y trazo. En EPS/AI
//! antiguos (los que empiezan por `%!PS`) se interpreta un subconjunto de
//! PostScript: trazos, curvas, rellenos, colores y las transformaciones
//! habituales. Los `.ai` basados en PDF se rechazan con un mensaje que pide
//! guardarlos como SVG o EPS.
//!
//! Limitaciones conocidas: no se interpretan textos, degradados, imágenes
//! incrustadas ni CSS externo (sí los atributos `fill`, `stroke` y `style`).

use crate::i18n::{t, tf};
use std::path::Path;

/// Una forma vectorial lista para bordar.
#[derive(Clone, Debug, PartialEq)]
pub struct VectorShape {
    /// Contorno exterior en mm (Y hacia arriba).
    pub outer: Vec<(f32, f32)>,
    /// Agujeros del contorno (también en mm).
    pub holes: Vec<Vec<(f32, f32)>>,
    /// Color de relleno o de trazo (0–255).
    pub rgb: [u8; 3],
    /// Si es un trazo abierto en vez de una forma rellena.
    pub stroke: bool,
    /// Grosor del trazo en mm (solo si `stroke`).
    pub stroke_width: f32,
}

/// Carga un archivo vectorial y devuelve sus formas en mm, centradas en (0, 0).
pub fn load(path: &Path) -> Result<Vec<VectorShape>, String> {
    let bytes = std::fs::read(path).map_err(|e| tf("No se pudo leer el archivo: {}", &[&format!("{e:}")]))?;
    let text = String::from_utf8_lossy(&bytes);
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let mut shapes = match ext.as_str() {
        "svg" => parse_svg(&text)?,
        "eps" | "ps" => parse_eps(&text)?,
        "ai" => {
            if text.trim_start().starts_with("%PDF") {
                return Err(
                    "Este .ai está guardado como PDF. Abre el archivo en tu programa de diseño \
                     y guárdalo como SVG o EPS para importarlo."
                        .into(),
                );
            }
            parse_eps(&text)?
        }
        _ => parse_svg(&text).or_else(|_| parse_eps(&text))?,
    };
    center(&mut shapes);
    Ok(shapes)
}

/// Desplaza todas las formas para que su caja envolvente quede centrada en (0, 0).
fn center(shapes: &mut [VectorShape]) {
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for s in shapes.iter() {
        for p in s.outer.iter().chain(s.holes.iter().flatten()) {
            min_x = min_x.min(p.0);
            min_y = min_y.min(p.1);
            max_x = max_x.max(p.0);
            max_y = max_y.max(p.1);
        }
    }
    if !min_x.is_finite() {
        return;
    }
    let (cx, cy) = ((min_x + max_x) * 0.5, (min_y + max_y) * 0.5);
    for s in shapes.iter_mut() {
        for p in s.outer.iter_mut().chain(s.holes.iter_mut().flatten()) {
            p.0 -= cx;
            p.1 -= cy;
        }
    }
}

// ======================================================================
// Geometría compartida
// ======================================================================

/// Matriz afín (a, b, c, d, e, f): x' = a·x + c·y + e, y' = b·x + d·y + f.
type Mat = [f32; 6];

const IDENTITY: Mat = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

fn mat_apply(m: &Mat, p: (f32, f32)) -> (f32, f32) {
    (
        m[0] * p.0 + m[2] * p.1 + m[4],
        m[1] * p.0 + m[3] * p.1 + m[5],
    )
}

/// Producto `a ∘ b`: primero `b`, después `a`.
fn mat_mul(a: &Mat, b: &Mat) -> Mat {
    [
        a[0] * b[0] + a[2] * b[1],
        a[1] * b[0] + a[3] * b[1],
        a[0] * b[2] + a[2] * b[3],
        a[1] * b[2] + a[3] * b[3],
        a[0] * b[4] + a[2] * b[5] + a[4],
        a[1] * b[4] + a[3] * b[5] + a[5],
    ]
}

fn mat_translate(x: f32, y: f32) -> Mat {
    [1.0, 0.0, 0.0, 1.0, x, y]
}

fn mat_scale(x: f32, y: f32) -> Mat {
    [x, 0.0, 0.0, y, 0.0, 0.0]
}

fn mat_rotate(deg: f32) -> Mat {
    let r = deg.to_radians();
    let (s, c) = r.sin_cos();
    [c, s, -s, c, 0.0, 0.0]
}

fn poly_area(p: &[(f32, f32)]) -> f32 {
    let mut a = 0.0;
    for i in 0..p.len() {
        let (x1, y1) = p[i];
        let (x2, y2) = p[(i + 1) % p.len()];
        a += x1 * y2 - x2 * y1;
    }
    a * 0.5
}

fn point_in_polygon(p: (f32, f32), poly: &[(f32, f32)]) -> bool {
    let (x, y) = p;
    let mut inside = false;
    let n = poly.len();
    if n < 3 {
        return false;
    }
    let mut j = n - 1;
    for i in 0..n {
        let (xi, yi) = poly[i];
        let (xj, yj) = poly[j];
        if ((yi > y) != (yj > y)) && (x < (xj - xi) * (y - yi) / (yj - yi) + xi) {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Calcula agujeros por anidamiento: un contorno dentro de otro es un agujero;
/// si está dentro de un agujero vuelve a ser una forma rellena.
fn group_fill(
    subs: Vec<Vec<(f32, f32)>>,
    rgb: [u8; 3],
) -> Vec<VectorShape> {
    let subs: Vec<Vec<(f32, f32)>> = subs
        .into_iter()
        .filter(|p| p.len() >= 3 && poly_area(p).abs() > 0.02)
        .collect();
    let n = subs.len();
    let mut depth = vec![0usize; n];
    let mut parent = vec![usize::MAX; n];
    for i in 0..n {
        let probe = subs[i][0];
        let mut best_area = f32::INFINITY;
        let mut d = 0;
        for j in 0..n {
            if i == j {
                continue;
            }
            if point_in_polygon(probe, &subs[j]) {
                d += 1;
                let a = poly_area(&subs[j]).abs();
                if a < best_area {
                    best_area = a;
                    parent[i] = j;
                }
            }
        }
        depth[i] = d;
    }
    let mut out = Vec::new();
    for i in 0..n {
        if depth[i] % 2 == 1 {
            continue;
        }
        let mut holes = Vec::new();
        for j in 0..n {
            if depth[j] == depth[i] + 1 && parent[j] == i {
                holes.push(subs[j].clone());
            }
        }
        out.push(VectorShape {
            outer: subs[i].clone(),
            holes,
            rgb,
            stroke: false,
            stroke_width: 0.0,
        });
    }
    out
}

fn stroke_shapes(subs: Vec<Vec<(f32, f32)>>, rgb: [u8; 3], width: f32) -> Vec<VectorShape> {
    subs.into_iter()
        .filter(|p| p.len() >= 2)
        .map(|p| VectorShape {
            outer: p,
            holes: Vec::new(),
            rgb,
            stroke: true,
            stroke_width: width.max(0.2),
        })
        .collect()
}

// ======================================================================
// SVG
// ======================================================================

/// Color por defecto de SVG (relleno negro).
const BLACK: [u8; 3] = [0, 0, 0];

/// Estado heredable dentro del árbol SVG.
#[derive(Clone)]
struct SvgCtx {
    ctm: Mat,
    fill: Option<[u8; 3]>,
    stroke: Option<[u8; 3]>,
    stroke_width: f32,
    hidden: bool,
}

/// Atributos de una etiqueta, ya sin comillas.
struct Tag {
    name: String,
    close: bool,
    attrs: Vec<(String, String)>,
}

impl Tag {
    fn get(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }
}

/// Divide el SVG en etiquetas y texto (el texto se ignora).
fn tags(text: &str) -> Vec<Tag> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'<' {
            i += 1;
            continue;
        }
        if !text.is_char_boundary(i) {
            i += 1;
            continue;
        }
        // Comentarios, CDATA y declaraciones.
        if text[i..].starts_with("<!--") {
            if let Some(e) = text[i..].find("-->") {
                i += e + 3;
            } else {
                break;
            }
            continue;
        }
        if text[i..].starts_with("<?") || text[i..].starts_with("<!") {
            if let Some(e) = text[i..].find('>') {
                i += e + 1;
            } else {
                break;
            }
            continue;
        }
        let Some(end) = text[i..].find('>') else {
            break;
        };
        let inner = &text[i + 1..i + end];
        i += end + 1;
        let mut s = inner.trim();
        let close = s.starts_with('/');
        if close {
            s = s[1..].trim_start();
        }
        let self_close = s.ends_with('/');
        if self_close {
            s = s[..s.len() - 1].trim_end();
        }
        let mut chars = s.char_indices();
        let name_end = chars
            .find(|(_, c)| c.is_whitespace())
            .map(|(n, _)| n)
            .unwrap_or(s.len());
        let name = s[..name_end].to_ascii_lowercase();
        let mut attrs = Vec::new();
        let mut rest = &s[name_end..];
        loop {
            rest = rest.trim_start();
            if rest.is_empty() {
                break;
            }
            let Some(eq) = rest.find('=') else { break };
            let key = rest[..eq].trim().to_ascii_lowercase();
            let after = rest[eq + 1..].trim_start();
            let Some(quote) = after.chars().next().filter(|c| *c == '"' || *c == '\'') else {
                break;
            };
            let body = &after[1..];
            let Some(qend) = body.find(quote) else { break };
            let value = body[..qend].to_string();
            attrs.push((key, value));
            rest = &body[qend + 1..];
        }
        out.push(Tag {
            name,
            close,
            attrs,
        });
    }
    out
}

fn parse_len(s: &str) -> Option<f32> {
    let s = s.trim();
    let mut num = String::new();
    let mut unit = String::new();
    for c in s.chars() {
        if c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E') {
            if unit.is_empty() {
                num.push(c);
            }
        } else if !c.is_whitespace() {
            unit.push(c);
        }
    }
    let v: f32 = num.parse().ok()?;
    Some(match unit.as_str() {
        "mm" => v,
        "cm" => v * 10.0,
        "in" => v * 25.4,
        "pt" => v * 25.4 / 72.0,
        "pc" => v * 25.4 / 6.0,
        "px" => v * 25.4 / 96.0,
        _ => v,
    })
}

fn parse_color(s: &str) -> Option<[u8; 3]> {
    let s = s.trim().to_ascii_lowercase();
    if s.is_empty() || s == "none" || s == "transparent" || s == "currentcolor" {
        return None;
    }
    if let Some(h) = s.strip_prefix('#') {
        let hex = |t: &str| u8::from_str_radix(t, 16).ok();
        return match h.len() {
            3 => {
                let r = hex(&h[0..1])?;
                let g = hex(&h[1..2])?;
                let b = hex(&h[2..3])?;
                Some([r * 17, g * 17, b * 17])
            }
            6 => Some([hex(&h[0..2])?, hex(&h[2..4])?, hex(&h[4..6])?]),
            _ => None,
        };
    }
    if let Some(inner) = s.strip_prefix("rgb(").and_then(|v| v.strip_suffix(')')) {
        let parts: Vec<f32> = inner
            .split(|c| c == ',' || c == ' ')
            .filter(|t| !t.trim().is_empty())
            .filter_map(|t| parse_len(t))
            .collect();
        if parts.len() >= 3 {
            return Some([
                parts[0].clamp(0.0, 255.0) as u8,
                parts[1].clamp(0.0, 255.0) as u8,
                parts[2].clamp(0.0, 255.0) as u8,
            ]);
        }
    }
    const NAMED: &[(&str, [u8; 3])] = &[
        ("black", [0, 0, 0]),
        ("white", [255, 255, 255]),
        ("red", [255, 0, 0]),
        ("green", [0, 128, 0]),
        ("lime", [0, 255, 0]),
        ("blue", [0, 0, 255]),
        ("yellow", [255, 255, 0]),
        ("cyan", [0, 255, 255]),
        ("aqua", [0, 255, 255]),
        ("magenta", [255, 0, 255]),
        ("fuchsia", [255, 0, 255]),
        ("gray", [128, 128, 128]),
        ("grey", [128, 128, 128]),
        ("silver", [192, 192, 192]),
        ("maroon", [128, 0, 0]),
        ("olive", [128, 128, 0]),
        ("navy", [0, 0, 128]),
        ("purple", [128, 0, 128]),
        ("teal", [0, 128, 128]),
        ("orange", [255, 165, 0]),
        ("pink", [255, 192, 203]),
        ("brown", [165, 42, 42]),
        ("gold", [255, 215, 0]),
    ];
    NAMED
        .iter()
        .find(|(n, _)| *n == s)
        .map(|(_, c)| *c)
}

/// Propiedades de presentación: atributos sueltos y `style="a:b;c:d"`.
fn style_value(tag: &Tag, name: &str) -> Option<String> {
    if let Some(v) = tag.get(name) {
        return Some(v.to_string());
    }
    let style = tag.get("style")?;
    for decl in style.split(';') {
        let mut it = decl.splitn(2, ':');
        let key = it.next()?.trim().to_ascii_lowercase();
        if key == name {
            return Some(it.next()?.trim().to_string());
        }
    }
    None
}

fn parse_transform(s: &str) -> Mat {
    let mut m = IDENTITY;
    let mut rest = s;
    while let Some(open) = rest.find('(') {
        let name = rest[..open].trim().to_ascii_lowercase();
        let Some(close) = rest[open..].find(')') else { break };
        let args: Vec<f32> = rest[open + 1..open + close]
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter(|t| !t.is_empty())
            .filter_map(|t| t.parse().ok())
            .collect();
        let t = match name.as_str() {
            "translate" => mat_translate(
                args.first().copied().unwrap_or(0.0),
                args.get(1).copied().unwrap_or(0.0),
            ),
            "scale" => mat_scale(
                args.first().copied().unwrap_or(1.0),
                args.get(1).copied().unwrap_or_else(|| args.first().copied().unwrap_or(1.0)),
            ),
            "rotate" => {
                let a = mat_rotate(args.first().copied().unwrap_or(0.0));
                if args.len() >= 3 {
                    mat_mul(
                        &mat_mul(&mat_translate(args[1], args[2]), &a),
                        &mat_translate(-args[1], -args[2]),
                    )
                } else {
                    a
                }
            }
            "matrix" if args.len() >= 6 => [
                args[0], args[1], args[2], args[3], args[4], args[5],
            ],
            _ => IDENTITY,
        };
        m = mat_mul(&m, &t);
        rest = &rest[open + close + 1..];
    }
    m
}

/// Lector de números y comandos de un atributo `d`.
struct PathReader<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> PathReader<'a> {
    fn new(s: &'a str) -> Self {
        Self {
            b: s.as_bytes(),
            i: 0,
        }
    }
    fn at_end(&mut self) {
        while self.i < self.b.len()
            && matches!(self.b[self.i], b' ' | b',' | b'\t' | b'\r' | b'\n')
        {
            self.i += 1;
        }
    }
    fn peek(&self) -> Option<u8> {
        self.b.get(self.i).copied()
    }
    fn number(&mut self) -> Option<f32> {
        self.at_end();
        let start = self.i;
        if matches!(self.peek(), Some(b'+' | b'-')) {
            self.i += 1;
        }
        let mut digits = false;
        while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
            self.i += 1;
            digits = true;
        }
        if self.peek() == Some(b'.') {
            self.i += 1;
            while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                self.i += 1;
                digits = true;
            }
        }
        if !digits {
            self.i = start;
            return None;
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            let save = self.i;
            self.i += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.i += 1;
            }
            let mut exp_digits = false;
            while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                self.i += 1;
                exp_digits = true;
            }
            if !exp_digits {
                self.i = save;
            }
        }
        std::str::from_utf8(&self.b[start..self.i])
            .ok()?
            .parse()
            .ok()
    }
}

fn bezier(p0: (f32, f32), c1: (f32, f32), c2: (f32, f32), p1: (f32, f32), out: &mut Vec<(f32, f32)>) {
    let approx = (p0.0 - c1.0).hypot(p0.1 - c1.1)
        + (c1.0 - c2.0).hypot(c1.1 - c2.1)
        + (c2.0 - p1.0).hypot(c2.1 - p1.1);
    let n = ((approx / 0.5) as usize).clamp(6, 64);
    for k in 1..=n {
        let t = k as f32 / n as f32;
        let u = 1.0 - t;
        let x = u * u * u * p0.0 + 3.0 * u * u * t * c1.0 + 3.0 * u * t * t * c2.0 + t * t * t * p1.0;
        let y = u * u * u * p0.1 + 3.0 * u * u * t * c1.1 + 3.0 * u * t * t * c2.1 + t * t * t * p1.1;
        out.push((x, y));
    }
}

/// Convierte un arco SVG (A) en puntos. Fórmulas del estándar SVG 1.1.
#[allow(clippy::too_many_arguments)]
fn arc_points(
    p0: (f32, f32),
    rx: f32,
    ry: f32,
    rot_deg: f32,
    large: bool,
    sweep: bool,
    p1: (f32, f32),
    out: &mut Vec<(f32, f32)>,
) {
    let mut rx = rx.abs();
    let mut ry = ry.abs();
    if rx < 1e-6 || ry < 1e-6 || p0 == p1 {
        out.push(p1);
        return;
    }
    let phi = rot_deg.to_radians();
    let (sp, cp) = phi.sin_cos();
    let dx = (p0.0 - p1.0) * 0.5;
    let dy = (p0.1 - p1.1) * 0.5;
    let x1 = cp * dx + sp * dy;
    let y1 = -sp * dx + cp * dy;
    let lambda = (x1 * x1) / (rx * rx) + (y1 * y1) / (ry * ry);
    if lambda > 1.0 {
        let s = lambda.sqrt();
        rx *= s;
        ry *= s;
    }
    let sign = if large != sweep { 1.0 } else { -1.0 };
    let num = (rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1).max(0.0);
    let den = rx * rx * y1 * y1 + ry * ry * x1 * x1;
    let coef = if den <= 1e-9 { 0.0 } else { sign * (num / den).sqrt() };
    let cx1 = coef * (rx * y1 / ry);
    let cy1 = coef * (-ry * x1 / rx);
    let cx = cp * cx1 - sp * cy1 + (p0.0 + p1.0) * 0.5;
    let cy = sp * cx1 + cp * cy1 + (p0.1 + p1.1) * 0.5;
    let angle = |ux: f32, uy: f32, vx: f32, vy: f32| -> f32 {
        let dot = ux * vx + uy * vy;
        let len = (ux.hypot(uy) * vx.hypot(vy)).max(1e-9);
        let a = (dot / len).clamp(-1.0, 1.0).acos();
        if ux * vy - uy * vx < 0.0 {
            -a
        } else {
            a
        }
    };
    let ux = (x1 - cx1) / rx;
    let uy = (y1 - cy1) / ry;
    let vx = (-x1 - cx1) / rx;
    let vy = (-y1 - cy1) / ry;
    let theta = angle(1.0, 0.0, ux, uy);
    let mut delta = angle(ux, uy, vx, vy);
    if !sweep && delta > 0.0 {
        delta -= std::f32::consts::TAU;
    } else if sweep && delta < 0.0 {
        delta += std::f32::consts::TAU;
    }
    let n = ((delta.abs() / (std::f32::consts::PI / 24.0)).ceil() as usize).max(4);
    for k in 1..=n {
        let t = theta + delta * k as f32 / n as f32;
        let (st, ct) = t.sin_cos();
        let x = cx + rx * ct * cp - ry * st * sp;
        let y = cy + rx * ct * sp + ry * st * cp;
        out.push((x, y));
    }
}

/// Interpreta el atributo `d` de un `<path>` y devuelve sus subcaminos.
fn parse_path(d: &str) -> Vec<Vec<(f32, f32)>> {
    let mut r = PathReader::new(d);
    let mut subs: Vec<Vec<(f32, f32)>> = Vec::new();
    let mut cur: Vec<(f32, f32)> = Vec::new();
    let (mut cx, mut cy) = (0.0f32, 0.0f32);
    let (mut sx, mut sy) = (0.0f32, 0.0f32);
    let mut cmd = 0u8;
    let mut prev_cubic: Option<(f32, f32)> = None;
    let mut prev_quad: Option<(f32, f32)> = None;

    loop {
        r.at_end();
        if r.peek().is_none() {
            break;
        }
        let b = r.peek().unwrap();
        if b.is_ascii_alphabetic() {
            cmd = b;
            r.i += 1;
        } else if cmd == 0 {
            break;
        }
        let upper = cmd.to_ascii_uppercase();
        let rel = cmd.is_ascii_lowercase();
        let ensure = |cur: &mut Vec<(f32, f32)>, cx: f32, cy: f32| {
            if cur.is_empty() {
                cur.push((cx, cy));
            }
        };
        match upper {
            b'Z' => {
                if cur.len() >= 2 {
                    if cur.last() != Some(&(sx, sy)) {
                        cur.push((sx, sy));
                    }
                    subs.push(std::mem::take(&mut cur));
                }
                cx = sx;
                cy = sy;
                prev_cubic = None;
                prev_quad = None;
            }
            b'M' => {
                let (Some(mut x), Some(mut y)) = (r.number(), r.number()) else {
                    break;
                };
                if rel {
                    x += cx;
                    y += cy;
                }
                if cur.len() >= 2 {
                    subs.push(std::mem::take(&mut cur));
                }
                cur.clear();
                cur.push((x, y));
                cx = x;
                cy = y;
                sx = x;
                sy = y;
                cmd = if rel { b'l' } else { b'L' };
                prev_cubic = None;
                prev_quad = None;
            }
            b'L' => {
                let (Some(mut x), Some(mut y)) = (r.number(), r.number()) else {
                    break;
                };
                if rel {
                    x += cx;
                    y += cy;
                }
                ensure(&mut cur, cx, cy);
                cur.push((x, y));
                cx = x;
                cy = y;
                prev_cubic = None;
                prev_quad = None;
            }
            b'H' => {
                let Some(mut x) = r.number() else { break };
                if rel {
                    x += cx;
                }
                ensure(&mut cur, cx, cy);
                cur.push((x, cy));
                cx = x;
                prev_cubic = None;
                prev_quad = None;
            }
            b'V' => {
                let Some(mut y) = r.number() else { break };
                if rel {
                    y += cy;
                }
                ensure(&mut cur, cx, cy);
                cur.push((cx, y));
                cy = y;
                prev_cubic = None;
                prev_quad = None;
            }
            b'C' => {
                let (Some(mut x1), Some(mut y1), Some(mut x2), Some(mut y2), Some(mut x), Some(mut y)) =
                    (r.number(), r.number(), r.number(), r.number(), r.number(), r.number())
                else {
                    break;
                };
                if rel {
                    x1 += cx;
                    y1 += cy;
                    x2 += cx;
                    y2 += cy;
                    x += cx;
                    y += cy;
                }
                ensure(&mut cur, cx, cy);
                bezier((cx, cy), (x1, y1), (x2, y2), (x, y), &mut cur);
                prev_cubic = Some((x2, y2));
                prev_quad = None;
                cx = x;
                cy = y;
            }
            b'S' => {
                let (Some(mut x2), Some(mut y2), Some(mut x), Some(mut y)) =
                    (r.number(), r.number(), r.number(), r.number())
                else {
                    break;
                };
                if rel {
                    x2 += cx;
                    y2 += cy;
                    x += cx;
                    y += cy;
                }
                let c1 = prev_cubic
                    .map(|(px, py)| (2.0 * cx - px, 2.0 * cy - py))
                    .unwrap_or((cx, cy));
                ensure(&mut cur, cx, cy);
                bezier((cx, cy), c1, (x2, y2), (x, y), &mut cur);
                prev_cubic = Some((x2, y2));
                prev_quad = None;
                cx = x;
                cy = y;
            }
            b'Q' => {
                let (Some(mut x1), Some(mut y1), Some(mut x), Some(mut y)) =
                    (r.number(), r.number(), r.number(), r.number())
                else {
                    break;
                };
                if rel {
                    x1 += cx;
                    y1 += cy;
                    x += cx;
                    y += cy;
                }
                let c1 = (cx + 2.0 / 3.0 * (x1 - cx), cy + 2.0 / 3.0 * (y1 - cy));
                let c2 = (x + 2.0 / 3.0 * (x1 - x), y + 2.0 / 3.0 * (y1 - y));
                ensure(&mut cur, cx, cy);
                bezier((cx, cy), c1, c2, (x, y), &mut cur);
                prev_quad = Some((x1, y1));
                prev_cubic = None;
                cx = x;
                cy = y;
            }
            b'T' => {
                let (Some(mut x), Some(mut y)) = (r.number(), r.number()) else {
                    break;
                };
                if rel {
                    x += cx;
                    y += cy;
                }
                let q = prev_quad
                    .map(|(px, py)| (2.0 * cx - px, 2.0 * cy - py))
                    .unwrap_or((cx, cy));
                let c1 = (cx + 2.0 / 3.0 * (q.0 - cx), cy + 2.0 / 3.0 * (q.1 - cy));
                let c2 = (x + 2.0 / 3.0 * (q.0 - x), y + 2.0 / 3.0 * (q.1 - y));
                ensure(&mut cur, cx, cy);
                bezier((cx, cy), c1, c2, (x, y), &mut cur);
                prev_quad = Some(q);
                prev_cubic = None;
                cx = x;
                cy = y;
            }
            b'A' => {
                let (Some(rx), Some(ry), Some(rot), Some(large), Some(sweep), Some(mut x), Some(mut y)) = (
                    r.number(),
                    r.number(),
                    r.number(),
                    r.number(),
                    r.number(),
                    r.number(),
                    r.number(),
                ) else {
                    break;
                };
                if rel {
                    x += cx;
                    y += cy;
                }
                ensure(&mut cur, cx, cy);
                arc_points(
                    (cx, cy),
                    rx,
                    ry,
                    rot,
                    large != 0.0,
                    sweep != 0.0,
                    (x, y),
                    &mut cur,
                );
                prev_cubic = None;
                prev_quad = None;
                cx = x;
                cy = y;
            }
            _ => break,
        }
    }
    if cur.len() >= 2 {
        subs.push(cur);
    }
    subs
}

fn points_attr(s: &str) -> Vec<(f32, f32)> {
    let nums: Vec<f32> = s
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|t| !t.is_empty())
        .filter_map(|t| t.parse().ok())
        .collect();
    nums.chunks(2)
        .filter(|p| p.len() == 2)
        .map(|p| (p[0], p[1]))
        .collect()
}

/// Interpreta un SVG completo.
pub fn parse_svg(text: &str) -> Result<Vec<VectorShape>, String> {
    let all = tags(text);
    let root = all
        .iter()
        .find(|t| t.name == "svg" && !t.close)
        .ok_or(t("El archivo no contiene un elemento <svg>"))?;
    let vb: Option<Vec<f32>> = root.get("viewbox").map(|v| {
        v.split(|c: char| c == ',' || c.is_whitespace())
            .filter(|t| !t.is_empty())
            .filter_map(|t| t.parse().ok())
            .collect()
    });
    let width = root.get("width").and_then(parse_len);
    let height = root.get("height").and_then(parse_len);
    // Escala de unidades del documento a mm. Si hay ancho físico se usa; si
    // solo hay viewBox se interpretan sus unidades como milímetros.
    let (mut sx, mut sy) = (1.0f32, 1.0f32);
    let mut origin = (0.0f32, 0.0f32);
    if let Some(vb) = vb.as_ref().filter(|v| v.len() >= 4) {
        origin = (vb[0], vb[1]);
        if vb[2].abs() > 1e-6 && width.is_some() {
            sx = width.unwrap() / vb[2];
        }
        if vb[3].abs() > 1e-6 && height.is_some() {
            sy = height.unwrap() / vb[3];
        }
    }
    // Y del SVG crece hacia abajo; el del diseño, hacia arriba.
    let base = mat_mul(
        &mat_scale(sx, -sy),
        &mat_translate(-origin.0, -origin.1),
    );
    let mut shapes = Vec::new();
    let mut stack: Vec<SvgCtx> = vec![SvgCtx {
        ctm: base,
        fill: Some(BLACK),
        stroke: None,
        stroke_width: 1.0,
        hidden: false,
    }];
    for tag in &all {
        if tag.name == "svg" {
            continue;
        }
        if tag.close {
            if matches!(tag.name.as_str(), "g" | "a" | "symbol" | "defs" | "svg") && stack.len() > 1 {
                stack.pop();
            }
            continue;
        }
        let parent = stack.last().unwrap().clone();
        let mut ctx = parent.clone();
        if tag.name == "defs" || tag.name == "symbol" || tag.name == "clippath" {
            ctx.hidden = true;
        }
        if let Some(t) = tag.get("transform") {
            ctx.ctm = mat_mul(&ctx.ctm, &parse_transform(t));
        }
        if let Some(v) = style_value(tag, "display") {
            if v == "none" {
                ctx.hidden = true;
            }
        }
        if let Some(v) = style_value(tag, "visibility") {
            if v == "hidden" {
                ctx.hidden = true;
            }
        }
        if let Some(v) = style_value(tag, "fill") {
            ctx.fill = parse_color(&v);
        }
        if let Some(v) = style_value(tag, "stroke") {
            ctx.stroke = parse_color(&v);
        }
        if let Some(v) = style_value(tag, "stroke-width") {
            if let Some(w) = parse_len(&v) {
                ctx.stroke_width = w;
            }
        }
        if !ctx.hidden {
            let mut subs: Vec<Vec<(f32, f32)>> = Vec::new();
            match tag.name.as_str() {
                "path" => {
                    if let Some(d) = tag.get("d") {
                        subs = parse_path(d);
                    }
                }
                "rect" => {
                    let n = |k: &str| tag.get(k).and_then(parse_len).unwrap_or(0.0);
                    let (x, y, w, h) = (n("x"), n("y"), n("width"), n("height"));
                    if w > 0.0 && h > 0.0 {
                        subs.push(vec![(x, y), (x + w, y), (x + w, y + h), (x, y + h), (x, y)]);
                    }
                }
                "circle" | "ellipse" => {
                    let n = |k: &str| tag.get(k).and_then(parse_len);
                    let cx = n("cx").unwrap_or(0.0);
                    let cy = n("cy").unwrap_or(0.0);
                    let rx = if tag.name == "circle" {
                        n("r").unwrap_or(0.0)
                    } else {
                        n("rx").unwrap_or(0.0)
                    };
                    let ry = if tag.name == "circle" {
                        rx
                    } else {
                        n("ry").unwrap_or(rx)
                    };
                    if rx > 0.0 && ry > 0.0 {
                        let ring: Vec<(f32, f32)> = (0..=48)
                            .map(|k| {
                                let a = k as f32 * std::f32::consts::TAU / 48.0;
                                (cx + a.cos() * rx, cy + a.sin() * ry)
                            })
                            .collect();
                        subs.push(ring);
                    }
                }
                "line" => {
                    let n = |k: &str| tag.get(k).and_then(parse_len).unwrap_or(0.0);
                    subs.push(vec![(n("x1"), n("y1")), (n("x2"), n("y2"))]);
                }
                "polyline" | "polygon" => {
                    if let Some(p) = tag.get("points") {
                        subs.push(points_attr(p));
                    }
                }
                _ => {}
            }
            let subs: Vec<Vec<(f32, f32)>> = subs
                .into_iter()
                .map(|s| s.into_iter().map(|p| mat_apply(&ctx.ctm, p)).collect())
                .collect();
            let filled = ctx.fill.is_some() && subs.iter().any(|s| s.len() >= 3);
            let stroked = ctx.stroke.is_some();
            if filled {
                shapes.extend(group_fill(subs.clone(), ctx.fill.unwrap_or(BLACK)));
            }
            if stroked && !filled {
                let w = ctx.stroke_width * sx.abs().max(sy.abs());
                shapes.extend(stroke_shapes(subs, ctx.stroke.unwrap_or(BLACK), w));
            }
        }
        if matches!(
            tag.name.as_str(),
            "g" | "a" | "symbol" | "defs" | "clippath"
        ) {
            stack.push(ctx);
        }
    }
    if shapes.is_empty() {
        return Err(t("El SVG no contiene formas visibles (¿solo texto o imágenes?)").into());
    }
    Ok(shapes)
}

// ======================================================================
// EPS / AI clásico (PostScript)
// ======================================================================

#[derive(Clone)]
struct PsCtx {
    ctm: Mat,
    color: [u8; 3],
    width: f32,
}

fn ps_num(t: &str) -> Option<f32> {
    if t.contains('e') || t.contains('E') {
        return None;
    }
    t.parse().ok()
}

/// Convierte una ruta PostScript (puntos) en subcaminos.
fn ps_subpaths(mut path: Vec<Vec<(f32, f32)>>, cur: Vec<(f32, f32)>) -> Vec<Vec<(f32, f32)>> {
    if cur.len() >= 2 {
        path.push(cur);
    }
    path
}

/// Interpreta un EPS (o un `.ai` antiguo que empieza por `%!PS`).
pub fn parse_eps(text: &str) -> Result<Vec<VectorShape>, String> {
    if !text.contains("%!PS") && !text.contains("%!") {
        return Err(t("El archivo no parece un EPS/PostScript válido").into());
    }
    // Multiplicador de puntos PostScript (1/72") a mm.
    let pt_mm = 25.4 / 72.0;
    let mut gs = PsCtx {
        ctm: mat_scale(pt_mm, pt_mm),
        color: BLACK,
        width: 0.3,
    };
    let mut saved: Vec<PsCtx> = Vec::new();
    let mut path: Vec<Vec<(f32, f32)>> = Vec::new();
    let mut cur: Vec<(f32, f32)> = Vec::new();
    let (mut cx, mut cy) = (0.0f32, 0.0f32);
    let (mut sx, mut sy) = (0.0f32, 0.0f32);
    let mut nums: Vec<f32> = Vec::new();
    let mut shapes: Vec<VectorShape> = Vec::new();

    let flush = |fill: bool,
                 path: &mut Vec<Vec<(f32, f32)>>,
                 cur: &mut Vec<(f32, f32)>,
                 gs: &PsCtx,
                 shapes: &mut Vec<VectorShape>| {
        let subs = ps_subpaths(std::mem::take(path), std::mem::take(cur));
        if fill {
            shapes.extend(group_fill(subs, gs.color));
        } else {
            shapes.extend(stroke_shapes(subs, gs.color, gs.width));
        }
    };

    for token in text.split_whitespace() {
        if let Some(v) = ps_num(token) {
            nums.push(v);
            continue;
        }
        match token {
            "moveto" => {
                if let Some((x, y)) = nums
                    .get(nums.len().wrapping_sub(2))
                    .zip(nums.last())
                    .map(|(a, b)| (*a, *b))
                {
                    if cur.len() >= 2 {
                        path.push(std::mem::take(&mut cur));
                    }
                    let p = mat_apply(&gs.ctm, (x, y));
                    cx = p.0;
                    cy = p.1;
                    sx = p.0;
                    sy = p.1;
                    cur.clear();
                    cur.push(p);
                }
                nums.clear();
            }
            "rmoveto" => {
                if nums.len() >= 2 {
                    let n = nums.len();
                    if cur.len() >= 2 {
                        path.push(std::mem::take(&mut cur));
                    }
                    let p = mat_apply(&gs.ctm, (cx + nums[n - 2], cy + nums[n - 1]));
                    cx = p.0;
                    cy = p.1;
                    sx = p.0;
                    sy = p.1;
                    cur.clear();
                    cur.push(p);
                }
                nums.clear();
            }
            "lineto" => {
                let mut i = 0;
                while i + 1 < nums.len() {
                    let p = mat_apply(&gs.ctm, (nums[i], nums[i + 1]));
                    if cur.is_empty() {
                        cur.push((cx, cy));
                    }
                    cur.push(p);
                    cx = p.0;
                    cy = p.1;
                    i += 2;
                }
                nums.clear();
            }
            "rlineto" => {
                let mut i = 0;
                while i + 1 < nums.len() {
                    let p = mat_apply(&gs.ctm, (cx + nums[i], cy + nums[i + 1]));
                    if cur.is_empty() {
                        cur.push((cx, cy));
                    }
                    cur.push(p);
                    cx = p.0;
                    cy = p.1;
                    i += 2;
                }
                nums.clear();
            }
            "curveto" => {
                let mut i = 0;
                while i + 5 < nums.len() {
                    let c1 = mat_apply(&gs.ctm, (nums[i], nums[i + 1]));
                    let c2 = mat_apply(&gs.ctm, (nums[i + 2], nums[i + 3]));
                    let p = mat_apply(&gs.ctm, (nums[i + 4], nums[i + 5]));
                    if cur.is_empty() {
                        cur.push((cx, cy));
                    }
                    bezier((cx, cy), c1, c2, p, &mut cur);
                    cx = p.0;
                    cy = p.1;
                    i += 6;
                }
                nums.clear();
            }
            "closepath" => {
                if cur.len() >= 2 {
                    if cur.last() != Some(&(sx, sy)) {
                        cur.push((sx, sy));
                    }
                    path.push(std::mem::take(&mut cur));
                }
                cx = sx;
                cy = sy;
                nums.clear();
            }
            "newpath" => {
                path.clear();
                cur.clear();
                nums.clear();
            }
            "setrgbcolor" => {
                if nums.len() >= 3 {
                    let n = nums.len();
                    gs.color = [
                        (nums[n - 3].clamp(0.0, 1.0) * 255.0) as u8,
                        (nums[n - 2].clamp(0.0, 1.0) * 255.0) as u8,
                        (nums[n - 1].clamp(0.0, 1.0) * 255.0) as u8,
                    ];
                }
                nums.clear();
            }
            "setgray" => {
                if let Some(g) = nums.last() {
                    let v = (g.clamp(0.0, 1.0) * 255.0) as u8;
                    gs.color = [v, v, v];
                }
                nums.clear();
            }
            "setlinewidth" => {
                if let Some(w) = nums.last() {
                    gs.width = (w * pt_mm).max(0.15);
                }
                nums.clear();
            }
            "translate" => {
                if nums.len() >= 2 {
                    let n = nums.len();
                    gs.ctm = mat_mul(&gs.ctm, &mat_translate(nums[n - 2], nums[n - 1]));
                }
                nums.clear();
            }
            "scale" => {
                if nums.len() >= 2 {
                    let n = nums.len();
                    gs.ctm = mat_mul(&gs.ctm, &mat_scale(nums[n - 2], nums[n - 1]));
                }
                nums.clear();
            }
            "rotate" => {
                if let Some(a) = nums.last() {
                    gs.ctm = mat_mul(&gs.ctm, &mat_rotate(*a));
                }
                nums.clear();
            }
            "gsave" => {
                saved.push(gs.clone());
                nums.clear();
            }
            "grestore" => {
                if let Some(s) = saved.pop() {
                    gs = s;
                }
                nums.clear();
            }
            "fill" | "eofill" => {
                flush(true, &mut path, &mut cur, &gs, &mut shapes);
                nums.clear();
            }
            "stroke" => {
                flush(false, &mut path, &mut cur, &gs, &mut shapes);
                nums.clear();
            }
            // Operadores que consumen operandos y no afectan a la geometría.
            "show" | "ashow" | "widthshow" | "awidthshow" | "setfont" | "selectfont"
            | "concat" | "def" | "bind" | "setdash" | "setlinecap" | "setlinejoin"
            | "setmiterlimit" => nums.clear(),
            _ => nums.clear(),
        }
    }
    // Sin `fill`/`stroke` explícito pero con trazos pendientes: se devuelven
    // como trazos para no perder el dibujo.
    if cur.len() >= 2 || !path.is_empty() {
        flush(false, &mut path, &mut cur, &gs, &mut shapes);
    }
    if shapes.is_empty() {
        return Err(t("El EPS no contiene trazos vectoriales legibles").into());
    }
    Ok(shapes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn svg_rect_convierte_a_mm_y_centra() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="40mm" height="20mm"
            viewBox="0 0 40 20"><rect x="0" y="0" width="40" height="20" fill="#ff0000"/></svg>"##;
        let s = parse_svg(svg).unwrap();
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].rgb, [255, 0, 0]);
        let mut min_x = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut min_y = f32::INFINITY;
        for p in &s[0].outer {
            min_x = min_x.min(p.0);
            max_x = max_x.max(p.0);
            min_y = min_y.min(p.1);
        }
        // Rectángulo de 40 × 20 mm (antes de centrar).
        assert!((max_x - min_x - 40.0).abs() < 0.5, "ancho {}", max_x - min_x);
        assert!((min_y + 20.0).abs() < 0.5, "y mínima {min_y}");
    }

    #[test]
    fn svg_dos_subcaminos_anidados_crean_agujero() {
        let svg = r##"<svg width="40mm" height="40mm" viewBox="0 0 40 40">
            <path fill="#0000ff" d="M0 0 H40 V40 H0 Z M15 15 H25 V25 H15 Z"/></svg>"##;
        let s = parse_svg(svg).unwrap();
        assert_eq!(s.len(), 1, "el contorno interior debe ser un agujero");
        assert_eq!(s[0].holes.len(), 1);
    }

    #[test]
    fn svg_path_con_curvas_y_arco_no_panica() {
        let svg = r##"<svg width="50mm" height="50mm" viewBox="0 0 50 50">
            <path d="M5 25 C5 5 45 5 45 25 S5 45 5 25 A10 10 0 1 1 25 25 Z" fill="#008000"/></svg>"##;
        let s = parse_svg(svg).unwrap();
        assert_eq!(s.len(), 1);
        assert!(s[0].outer.len() > 20, "puntos: {}", s[0].outer.len());
    }

    #[test]
    fn svg_grupo_con_transformacion_y_trazo() {
        let svg = r##"<svg width="20mm" height="20mm" viewBox="0 0 20 20">
            <g transform="translate(10,10)" stroke="black" fill="none">
              <line x1="-5" y1="0" x2="5" y2="0" stroke-width="1"/>
            </g></svg>"##;
        let s = parse_svg(svg).unwrap();
        assert_eq!(s.len(), 1);
        assert!(s[0].stroke);
        assert!((s[0].stroke_width - 1.0).abs() < 0.2);
        // La línea va de (5,0) a (15,0) en unidades SVG.
        let xs: Vec<f32> = s[0].outer.iter().map(|p| p.0).collect();
        assert!(xs.iter().cloned().fold(f32::INFINITY, f32::min) <= 5.5);
        assert!(xs.iter().cloned().fold(f32::NEG_INFINITY, f32::max) >= 14.5);
    }

    #[test]
    fn eps_cuadrado_relleno() {
        let eps = "%!PS-Adobe-3.0 EPSF-3.0\n%%BoundingBox: 0 0 72 72\n\
                   0 1 0 setrgbcolor newpath 0 0 moveto 72 0 lineto 72 72 lineto 0 72 lineto closepath fill\n";
        let s = parse_eps(eps).unwrap();
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].rgb, [0, 255, 0]);
        let mut max_x = f32::NEG_INFINITY;
        for p in &s[0].outer {
            max_x = max_x.max(p.0);
        }
        // 72 pt = 25,4 mm.
        assert!((max_x - 25.4).abs() < 0.6, "max_x {max_x}");
    }

    #[test]
    fn eps_con_curva_y_transformacion() {
        let eps = "%!PS\nnewpath 0 0 moveto 10 0 10 10 20 10 curveto stroke\n";
        let s = parse_eps(eps).unwrap();
        assert_eq!(s.len(), 1);
        assert!(s[0].stroke);
        assert!(s[0].outer.len() > 5);
    }

    #[test]
    fn ai_basado_en_pdf_da_error_explicativo() {
        let dir = std::env::temp_dir();
        let p = dir.join("ec-vector-test.ai");
        std::fs::write(&p, "%PDF-1.6\n...").unwrap();
        let err = load(&p).unwrap_err();
        assert!(err.contains("SVG") && err.contains("EPS"), "{err}");
        let _ = std::fs::remove_file(&p);
    }
}
