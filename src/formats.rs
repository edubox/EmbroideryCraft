// SPDX-License-Identifier: GPL-3.0-or-later
//! Formatos de archivo de bordado: DST, EXP, PES (v1+PEC), JEF, VP3, XXX, HUS,
//! SEW, PCS/PCQ/PCD, U01, SHV y lectura JPX (Janome).
//!
//! Lectura y escritura. Todas las coordenadas se convierten a mm absolutos
//! con Y hacia arriba (modelo de `design.rs`). Ver `docs/formatos-notas.md`.

use crate::i18n::{t, tf};
use crate::design::{Design, Stitch, DEFAULT_PALETTE};

// ---------------------------------------------------------------- builder

/// Estado compartido por los readers: posición absoluta + diseño en construcción.
struct Builder {
    design: Design,
    x: f32,
    y: f32,
}

impl Builder {
    fn new() -> Self {
        let mut d = Design::default();
        d.color_indices.push(0);
        Builder { design: d, x: 0.0, y: 0.0 }
    }

    fn color_change(&mut self) {
        self.design.stats.color_changes += 1;
        let next = self
            .design
            .color_indices
            .len()
            .min(DEFAULT_PALETTE.len() - 1);
        self.design.color_indices.push(next);
    }

    /// Cambio de color hacia un índice de paleta concreto (VP3).
    fn color_change_to(&mut self, idx: usize) {
        self.design.stats.color_changes += 1;
        self.design
            .color_indices
            .push(idx.min(DEFAULT_PALETTE.len() - 1));
    }

    /// Aplica un delta (0.1 mm) y registra la puntada o salto.
    fn delta(&mut self, dx: i32, dy: i32, jump: bool) {
        self.x += dx as f32 / 10.0;
        self.y += dy as f32 / 10.0;
        self.push(jump);
    }

    /// Registra una puntada en coordenadas absolutas (mm) sin acumular error.
    fn abs(&mut self, x: f32, y: f32, jump: bool) {
        self.x = x;
        self.y = y;
        self.push(jump);
    }

    fn push(&mut self, jump: bool) {
        let color = self.design.color_indices.len() - 1;
        self.design.stitches.push(Stitch {
            x: self.x,
            y: self.y,
            color,
            jump,
        });
        if jump {
            self.design.stats.jump_count += 1;
        } else {
            self.design.stats.stitch_count += 1;
            let s = &mut self.design.stats;
            s.min_x = s.min_x.min(self.x);
            s.max_x = s.max_x.max(self.x);
            s.min_y = s.min_y.min(self.y);
            s.max_y = s.max_y.max(self.y);
        }
    }

    fn finish(mut self, name: Option<String>) -> Design {
        if let Some(n) = name {
            self.design.name = n;
        }
        self.design
    }
}

#[inline]
fn signed8(b: u8) -> i32 {
    b as i8 as i32
}

// ---------------------------------------------------------------- helpers comunes

#[inline]
fn be16(d: &[u8], o: usize) -> Option<u16> {
    d.get(o..o + 2).map(|c| u16::from_be_bytes([c[0], c[1]]))
}

#[inline]
fn be24(d: &[u8], o: usize) -> Option<u32> {
    d.get(o..o + 3)
        .map(|c| ((c[0] as u32) << 16) | ((c[1] as u32) << 8) | c[2] as u32)
}

#[inline]
fn be32(d: &[u8], o: usize) -> Option<u32> {
    d.get(o..o + 4).map(|c| u32::from_be_bytes([c[0], c[1], c[2], c[3]]))
}

#[inline]
fn le16(d: &[u8], o: usize) -> Option<u16> {
    d.get(o..o + 2).map(|c| u16::from_le_bytes([c[0], c[1]]))
}

#[inline]
fn le32(d: &[u8], o: usize) -> Option<u32> {
    d.get(o..o + 4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
}

/// Índice del color más cercano de la paleta (distancia euclídea RGB).
fn nearest_palette_index(rgb: [u8; 3]) -> usize {
    let mut best = 0usize;
    let mut best_d = i64::MAX;
    for (i, p) in DEFAULT_PALETTE.iter().enumerate() {
        let d = (p[0] as i64 - rgb[0] as i64).pow(2)
            + (p[1] as i64 - rgb[1] as i64).pow(2)
            + (p[2] as i64 - rgb[2] as i64).pow(2);
        if d < best_d {
            best_d = d;
            best = i;
        }
    }
    best
}

/// Sustituye los índices secuenciales por los colores reales del archivo,
/// mapeados a la paleta propia. Solo si el nº de hilos coincide.
fn aplicar_hilos(b: &mut Builder, threads: &[[u8; 3]]) {
    if !threads.is_empty() && threads.len() == b.design.color_indices.len() {
        b.design.color_indices = threads.iter().map(|t| nearest_palette_index(*t)).collect();
    }
}

/// Entero con signo de 12 bits (PEC largo).
#[inline]
fn signed12(code: u16) -> i32 {
    let b = code & 0xFFF;
    if b > 0x7FF {
        -0x1000 + b as i32
    } else {
        b as i32
    }
}

/// Entero con signo de 7 bits (PEC corto).
#[inline]
fn signed7(b: u8) -> i32 {
    if b > 63 {
        -128 + b as i32
    } else {
        b as i32
    }
}

// ---------------------------------------------------------------- EXP

fn read_exp(data: &[u8]) -> Result<Design, String> {
    let mut b = Builder::new();
    let mut i = 0usize;
    while i + 1 < data.len() {
        let b0 = data[i];
        let b1 = data[i + 1];
        i += 2;
        if b0 != 0x80 {
            // El byte Y del EXP ya está en el mismo sentido que nuestro modelo
            // (Y hacia arriba); no se niega.
            b.delta(signed8(b0), signed8(b1), false);
            continue;
        }
        if i + 1 >= data.len() {
            break;
        }
        let ctrl = b1;
        let dx = signed8(data[i]);
        let dy = signed8(data[i + 1]);
        i += 2;
        match ctrl {
            0x04 => b.delta(dx, dy, true),            // salto
            0x01 => b.color_change(),                 // cambio de color
            0x80 => {}                                // trim: lo ignoramos
            0x02 => b.delta(dx, dy, false),           // puntada forzada
            _ => break,                               // fin u otro control
        }
    }
    if b.design.stitches.is_empty() {
        return Err(t("El archivo no contiene puntadas").into());
    }
    Ok(b.finish(None))
}

fn write_exp(design: &Design) -> Vec<u8> {
    use crate::design::StitchFunction;
    let mut out = Vec::new();
    let mut cur_color = design.stitches.first().map(|s| s.color).unwrap_or(0);
    let mut pos_x = 0i32;
    let mut pos_y = 0i32;
    let mut marks = design.functions.clone();
    marks.sort_by_key(|f| f.index);
    let mut next = 0usize;
    // EXP: `80 01` es parada/cambio de color y `80 80 07 00` es recorte.
    let mut emit = |out: &mut Vec<u8>, stop_color: Option<usize>, cur_color: &mut usize| {
        while next < marks.len() && marks[next].index <= stop_color.unwrap_or(usize::MAX) {
            match marks[next].kind {
                StitchFunction::Stop => {
                    out.extend_from_slice(&[0x80, 0x01, 0x00, 0x00]);
                    if let Some(c) = stop_color {
                        *cur_color = c;
                    }
                }
                StitchFunction::Trim => out.extend_from_slice(&[0x80, 0x80, 0x07, 0x00]),
            }
            next += 1;
        }
    };
    for (i, s) in design.stitches.iter().enumerate() {
        emit(&mut out, Some(i), &mut cur_color);
        let mut dx = (s.x * 10.0).round() as i32 - pos_x;
        let mut dy = (s.y * 10.0).round() as i32 - pos_y;
        loop {
            let cdx = dx.clamp(-120, 120);
            let cdy = dy.clamp(-120, 120);
            dx -= cdx;
            dy -= cdy;
            let last = dx == 0 && dy == 0;
            if last && s.color != cur_color {
                out.extend_from_slice(&[0x80, 0x01, 0x00, 0x00]);
                cur_color = s.color;
            }
            // Trozos intermedios: como salto (delta > ±127 no cabe en un registro)
            if s.jump || !last {
                out.extend_from_slice(&[0x80, 0x04]);
                out.push((cdx & 0xFF) as u8);
                out.push((cdy & 0xFF) as u8);
            } else {
                out.push((cdx & 0xFF) as u8);
                out.push((cdy & 0xFF) as u8);
            }
            pos_x += cdx;
            pos_y += cdy;
            if last {
                break;
            }
        }
    }
    emit(&mut out, None, &mut cur_color);
    // La referencia (ExpWriter) termina en EOF, sin registro de fin: un
    // control desconocido podría confundir a la máquina.
    out
}

// ---------------------------------------------------------------- JEF

fn read_jef(data: &[u8]) -> Result<Design, String> {
    if data.len() < 116 {
        return Err(t("JEF demasiado corto").into());
    }
    let le = |o: usize| -> i32 {
        data.get(o..o + 4)
            .map(|c| i32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .unwrap_or(0)
    };
    let stitch_offset = le(0) as usize;
    let count_colors = le(24).max(0) as usize;
    let mut b = Builder::new();
    // Los colores de la cabecera no se pre-crean: los cambios de color vienen
    // en el propio flujo de puntadas (así lo hace el lector de referencia).
    let _ = count_colors;
    let mut i = stitch_offset;
    while i + 1 < data.len() {
        let b0 = data[i];
        let b1 = data[i + 1];
        i += 2;
        if b0 != 0x80 {
            // JEF guarda Y hacia arriba, como nuestro modelo (pyembroidery
            // niega porque su Y interna va hacia abajo).
            b.delta(signed8(b0), signed8(b1), false);
            continue;
        }
        if i + 1 >= data.len() {
            break;
        }
        let ctrl = b1;
        let dx = signed8(data[i]);
        let dy = signed8(data[i + 1]);
        i += 2;
        match ctrl {
            0x02 => b.delta(dx, dy, true),   // salto
            0x01 => b.color_change(),        // cambio de color
            0x10 => break,                   // fin
            _ => break,
        }
    }
    if b.design.stitches.is_empty() {
        return Err(t("El archivo no contiene puntadas").into());
    }
    Ok(b.finish(None))
}

fn write_jef(design: &Design) -> Vec<u8> {
    let colors = design.color_indices.len();
    let stitch_offset = 116 + 4 * colors;
    let mut out = Vec::new();
    out.extend_from_slice(&(stitch_offset as i32).to_le_bytes());
    out.extend_from_slice(&[0u8; 20]);
    out.extend_from_slice(&(colors as i32).to_le_bytes());
    out.extend_from_slice(&[0u8; 88]);
    for i in 0..colors {
        out.extend_from_slice(&((i % 65 + 1) as i32).to_le_bytes());
    }

    let mut cur_color = design.stitches.first().map(|s| s.color).unwrap_or(0);
    let mut pos_x = 0i32;
    let mut pos_y = 0i32;
    for s in &design.stitches {
        let mut dx = (s.x * 10.0).round() as i32 - pos_x;
        let mut dy = (s.y * 10.0).round() as i32 - pos_y;
        // Partir saltos/puntadas largas en trozos <= 120; los intermedios
        // van como salto para no alterar el nº de puntadas reales.
        loop {
            let cdx = dx.clamp(-120, 120);
            let cdy = dy.clamp(-120, 120);
            dx -= cdx;
            dy -= cdy;
            let last = dx == 0 && dy == 0;
            if last && s.color != cur_color {
                out.extend_from_slice(&[0x80, 0x01, 0x00, 0x00]);
                cur_color = s.color;
            }
            if s.jump || !last {
                out.extend_from_slice(&[0x80, 0x02]);
            }
            out.push((cdx & 0xFF) as u8);
            out.push((cdy & 0xFF) as u8); // Y hacia arriba, como el modelo
            pos_x += cdx;
            pos_y += cdy;
            if last {
                break;
            }
        }
    }
    out.extend_from_slice(&[0x80, 0x10, 0x00, 0x00]); // fin
    out
}

// ---------------------------------------------------------------- PES / PEC

fn read_pes(data: &[u8]) -> Result<Design, String> {
    if data.len() < 12 {
        return Err(t("PES demasiado corto").into());
    }
    let magic = &data[..8];
    if !magic.starts_with(b"#PES") && !magic.starts_with(b"#PEC") {
        return Err(t("No es un archivo PES").into());
    }
    let pec_offset = i32::from_le_bytes([data[8], data[9], data[10], data[11]]) as usize;
    if pec_offset >= data.len() {
        return Err(t("Offset PEC fuera de rango").into());
    }
    read_pec(&data[pec_offset..])
}

fn read_pec(data: &[u8]) -> Result<Design, String> {
    let mut b = Builder::new();
    // "LA:" + etiqueta de 16 bytes
    if data.len() < 512 {
        return Err(t("Bloque PEC demasiado corto").into());
    }
    let label = String::from_utf8_lossy(&data[3..19]).trim().to_string();
    let color_changes = data[48] as usize; // tras 20 + 15 + 2 + 12 = 49
    let count_colors = color_changes + 1; // los bytes de color empiezan en 49
    // Los colores de la cabecera no se pre-crean: los cambios llegan en el
    // flujo de puntadas (FE B0). Solo se usan para la aritmética de abajo.
    // El lector de referencia aterriza en 514 tras los colores y lee ahí el int24
    let mut pos = 49 + count_colors + (0x1D0 - color_changes);
    // int24le (longitud) — la usamos solo como límite blando
    if pos + 3 >= data.len() {
        return Err(t("PEC sin bloque de puntadas").into());
    }
    let len = ((data[pos] as u32) | ((data[pos + 1] as u32) << 8) | ((data[pos + 2] as u32) << 16))
        as usize;
    let block_end = pos - 2 + len; // len − 5 desde el fin del int24, como la referencia
    pos += 3 + 0x0B; // int24 + 0x31 FF F0 + width + height + 2 shorts

    while pos + 1 < data.len() && pos < block_end {
        let v1 = data[pos];
        let mut v2 = data[pos + 1];
        pos += 2;
        if v1 == 0xFF && v2 == 0x00 {
            break;
        }
        if v1 == 0xFE && v2 == 0xB0 {
            pos += 1; // byte alternante 0x02/0x01
            b.color_change();
            continue;
        }
        let mut jump = false;
        let mut trim = false;
        let x;
        if v1 & 0x80 != 0 {
            if v1 & 0x20 != 0 {
                trim = true;
            }
            if v1 & 0x10 != 0 {
                jump = true;
            }
            let code = ((v1 as u16) << 8) | v2 as u16;
            x = signed12(code);
            if pos >= data.len() {
                break;
            }
            v2 = data[pos];
            pos += 1;
        } else {
            x = signed7(v1);
        }
        let y;
        if v2 & 0x80 != 0 {
            if v2 & 0x20 != 0 {
                trim = true;
            }
            if v2 & 0x10 != 0 {
                jump = true;
            }
            if pos >= data.len() {
                break;
            }
            let v3 = data[pos];
            pos += 1;
            let code = ((v2 as u16) << 8) | v3 as u16;
            y = signed12(code);
        } else {
            y = signed7(v2);
        }
        if !jump && x == 0 && y == 0 {
            continue; // punto de aterrizaje tras salto: no es puntada real
        }
        // El PEC guarda Y con el sentido de la referencia (Y interna hacia
        // abajo); nuestro modelo es Y hacia arriba.
        b.delta(x, -y, jump);
        let _ = trim; // los trims se representan como saltos
    }
    if b.design.stitches.is_empty() {
        return Err(t("El archivo no contiene puntadas").into());
    }
    Ok(b.finish(Some(label)))
}

fn write_pes(design: &Design) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"#PES0001");
    out.extend_from_slice(&22i32.to_le_bytes()); // posición del bloque PEC
    out.extend_from_slice(&[0u8; 10]); // total 22
    out.extend_from_slice(&write_pec_block(design));
    out
}

fn write_pec_block(design: &Design) -> Vec<u8> {
    let mut out = Vec::new();
    // Cabecera PEC de 512 bytes
    // `chars().take` en lugar de `truncate`: cortar por bytes puede partir un
    // carácter multibyte (acentos, CJK) y entrar en pánico.
    let label: String = design.name.chars().take(8).collect();
    out.extend_from_slice(format!("LA:{:<16}\r", label).as_bytes());
    out.extend_from_slice(b"            "); // 12 espacios
    out.extend_from_slice(&[0xFF, 0x00]);
    out.push(6); // stride del icono (48/8)
    out.push(38); // altura del icono
    out.extend_from_slice(b"            "); // 12 espacios (offset 36)
    let colors = design.color_indices.len().max(1);
    out.push((colors - 1) as u8);
    for i in 0..colors {
        out.push((i % 65) as u8);
    }
    while out.len() < 512 {
        out.push(0x20);
    }

    // Bloque de puntadas
    let start = out.len();
    out.extend_from_slice(&[0x00, 0x00]);
    out.extend_from_slice(&[0, 0, 0]); // placeholder int24 longitud
    out.extend_from_slice(&[0x31, 0xFF, 0xF0]);
    let w = ((design.stats.max_x - design.stats.min_x) * 10.0).round() as i16;
    let h = ((design.stats.max_y - design.stats.min_y) * 10.0).round() as i16;
    out.extend_from_slice(&w.to_le_bytes());
    out.extend_from_slice(&h.to_le_bytes());
    out.extend_from_slice(&0x1E0u16.to_le_bytes());
    out.extend_from_slice(&0x1B0u16.to_le_bytes());

    // Codificador de puntadas (pec_encode)
    let mut xx = 0i32;
    let mut yy = 0i32;
    let mut cur_color = design.stitches.first().map(|s| s.color).unwrap_or(0);
    let mut jumping = false;
    let mut init = true;
    let mut color_two = true;
    for s in &design.stitches {
        let dx = (s.x * 10.0).round() as i32 - xx;
        // El bloque PEC usa Y hacia abajo (igual que la referencia); nuestro
        // modelo es Y hacia arriba y hay que negarlo.
        let dy = -(s.y * 10.0).round() as i32 - yy;
        xx += dx;
        yy += dy;
        if s.color != cur_color {
            if jumping {
                pec_stitch(&mut out, 0, 0);
                jumping = false;
            }
            out.extend_from_slice(&[0xFE, 0xB0]);
            out.push(if color_two { 0x02 } else { 0x01 });
            color_two = !color_two;
            cur_color = s.color;
        }
        if s.jump {
            jumping = true;
            if init {
                pec_jump(&mut out, dx, dy);
            } else {
                pec_trimjump(&mut out, dx, dy);
            }
        } else {
            if jumping {
                pec_stitch(&mut out, 0, 0); // aterrizaje: el lector lo descarta
                jumping = false;
            }
            pec_stitch(&mut out, dx, dy);
        }
        init = false;
    }
    out.push(0xFF);

    // Parchear longitud del bloque
    let block_len = out.len() - start;
    out[start + 2] = block_len as u8;
    out[start + 3] = (block_len >> 8) as u8;
    out[start + 4] = (block_len >> 16) as u8;

    // Iconos en blanco: 1 general + 1 por color
    for _ in 0..=colors {
        out.extend_from_slice(&[0u8; 228]);
    }
    out
}

fn pec_write_value(out: &mut Vec<u8>, value: i32, force_long: bool, flag: u16) {
    if !force_long && -64 <= value && value <= 63 {
        out.push((value as u16 & 0x7F) as u8);
    } else {
        let mut v = (value as u16) & 0x0FFF;
        v |= 0x8000;
        v |= flag << 8;
        out.push(((v >> 8) & 0xFF) as u8);
        out.push((v & 0xFF) as u8);
    }
}

fn pec_stitch(out: &mut Vec<u8>, dx: i32, dy: i32) {
    pec_write_value(out, dx, false, 0);
    pec_write_value(out, dy, false, 0);
}

fn pec_jump(out: &mut Vec<u8>, dx: i32, dy: i32) {
    pec_write_value(out, dx, true, 0x10);
    pec_write_value(out, dy, true, 0x10);
}

fn pec_trimjump(out: &mut Vec<u8>, dx: i32, dy: i32) {
    pec_write_value(out, dx, true, 0x20 | 0x10);
    pec_write_value(out, dy, true, 0x20 | 0x10);
}

// ---------------------------------------------------------------- DST (escritura)

/// Codifica un registro ternario DST (inverso exacto de decode_dx/decode_dy).
fn dst_record(dx: i32, dy: i32, jump: bool, color: bool, end: bool) -> [u8; 3] {
    let mut b0 = 0u8;
    let mut b1 = 0u8;
    let mut b2 = 0u8;
    if end {
        b2 |= 0xF3;
        return [0, 0, b2];
    }
    if color {
        b2 |= 0xC3;
        return [0, 0, b2];
    }
    if jump {
        b2 |= 0x83;
    } else {
        b2 |= 0x03;
    }
    let (mut x, mut y) = (dx, dy);
    // X: 81, 27, 9, 3, 1 — bits espejo de decode_dx
    if x > 40 { b2 |= 0x04; x -= 81; }
    if x < -40 { b2 |= 0x08; x += 81; }
    if x > 13 { b1 |= 0x04; x -= 27; }
    if x < -13 { b1 |= 0x08; x += 27; }
    if x > 4 { b0 |= 0x04; x -= 9; }
    if x < -4 { b0 |= 0x08; x += 9; }
    if x > 1 { b1 |= 0x01; x -= 3; }
    if x < -1 { b1 |= 0x02; x += 3; }
    if x > 0 { b0 |= 0x01; x -= 1; }
    if x < 0 { b0 |= 0x02; }
    // Y: bits espejo de decode_dy (sin flip: Y interna hacia arriba)
    if y > 40 { b2 |= 0x20; y -= 81; }
    if y < -40 { b2 |= 0x10; y += 81; }
    if y > 13 { b1 |= 0x20; y -= 27; }
    if y < -13 { b1 |= 0x10; y += 27; }
    if y > 4 { b0 |= 0x20; y -= 9; }
    if y < -4 { b0 |= 0x10; y += 9; }
    if y > 1 { b1 |= 0x80; y -= 3; }
    if y < -1 { b1 |= 0x40; y += 3; }
    if y > 0 { b0 |= 0x80; y -= 1; }
    if y < 0 { b0 |= 0x40; }
    [b0, b1, b2]
}

fn write_dst(design: &Design) -> Vec<u8> {
    use crate::design::StitchFunction;
    // Cortar por caracteres y no por bytes: los nombres con acentos o CJK
    // ocupan varios bytes y `truncate` podría partir uno.
    let name: String = design.name.chars().take(16).collect();
    let trims = design
        .functions
        .iter()
        .filter(|f| f.kind == StitchFunction::Trim)
        .count();
    let stops = design
        .functions
        .iter()
        .filter(|f| f.kind == StitchFunction::Stop)
        .count();
    let mut head = Vec::new();
    head.extend_from_slice(format!("LA:{:<16}\r", name).as_bytes());
    head.extend_from_slice(
        format!("ST:{:7}\r", design.stitches.len() + trims * 3).as_bytes(),
    );
    head.extend_from_slice(
        format!("CO:{:3}\r", design.stats.color_changes + stops).as_bytes(),
    );
    head.extend_from_slice(format!("+X:{:5}\r", (design.stats.max_x * 10.0) as i32).as_bytes());
    head.extend_from_slice(format!("-X:{:5}\r", (design.stats.min_x.abs() * 10.0) as i32).as_bytes());
    head.extend_from_slice(format!("+Y:{:5}\r", (design.stats.max_y * 10.0) as i32).as_bytes());
    head.extend_from_slice(format!("-Y:{:5}\r", (design.stats.min_y.abs() * 10.0) as i32).as_bytes());
    head.push(0x1A);
    head.resize(512, b' ');

    let mut out = head;
    let mut cur_color = design.stitches.first().map(|s| s.color).unwrap_or(0);
    let mut pos_x = 0i32;
    let mut pos_y = 0i32;
    let mut marks = design.functions.clone();
    marks.sort_by_key(|f| f.index);
    let mut next_mark = 0usize;
    // Escribe las funciones que tocan antes del índice `i`.
    let mut emit_functions = |out: &mut Vec<u8>, i: usize| {
        while next_mark < marks.len() && marks[next_mark].index <= i {
            match marks[next_mark].kind {
                // Una parada se codifica como cambio de color (la máquina se
                // detiene sin cambiar de hilo si el color es el mismo).
                StitchFunction::Stop => {
                    out.extend_from_slice(&dst_record(0, 0, false, true, false));
                }
                // Recorte: zigzag de tres saltos que suma cero (referencia
                // DstWriter: 2, 2 / −4, −4 / 2, 2).
                StitchFunction::Trim => {
                    for (dx, dy) in [(2, 2), (-4, -4), (2, 2)] {
                        out.extend_from_slice(&dst_record(dx, dy, true, false, false));
                    }
                }
            }
            next_mark += 1;
        }
    };
    for (i, s) in design.stitches.iter().enumerate() {
        emit_functions(&mut out, i);
        let mut dx = (s.x * 10.0).round() as i32 - pos_x;
        let mut dy = (s.y * 10.0).round() as i32 - pos_y;
        loop {
            let cdx = dx.clamp(-121, 121);
            let cdy = dy.clamp(-121, 121);
            dx -= cdx;
            dy -= cdy;
            let last = dx == 0 && dy == 0;
            if last && s.color != cur_color {
                out.extend_from_slice(&dst_record(0, 0, false, true, false));
                cur_color = s.color;
            }
            // Los trozos intermedios van como salto para no añadir puntadas
            let as_jump = s.jump || !last;
            out.extend_from_slice(&dst_record(cdx, cdy, as_jump, false, false));
            pos_x += cdx;
            pos_y += cdy;
            if last {
                break;
            }
        }
    }
    let n = design.stitches.len();
    emit_functions(&mut out, n);
    out.extend_from_slice(&dst_record(0, 0, false, false, true));
    out.push(0x1A);
    out
}

// ---------------------------------------------------------------- VP3 (Pfaff)

/// Cadena VP3 de cabecera: u16be longitud en bytes + UTF-16BE.
fn vp3_string16(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&((s.chars().count() * 2) as u16).to_be_bytes());
    for c in s.chars() {
        out.extend_from_slice(&(c as u16).to_be_bytes());
    }
}

/// Cadena VP3 de cuerpo: u16be longitud + UTF-8.
fn vp3_string8(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u16).to_be_bytes());
    out.extend_from_slice(s.as_bytes());
}

/// Bloque de hilo VP3: nº de colores, color 24 bit, tipo/grosor y 3 cadenas.
fn vp3_thread_block(out: &mut Vec<u8>, rgb: [u8; 3], desc: &str) {
    out.extend_from_slice(&[0x01, 0x00]); // 1 color, sin transición
    out.extend_from_slice(&rgb);
    out.extend_from_slice(&[0x00, 0x00, 0x00, 0x05, 0x28]); // sin partes; Rayon 40
    vp3_string8(out, ""); // nº de catálogo
    vp3_string8(out, desc);
    vp3_string8(out, ""); // marca
}

/// Niega la Y de todas las puntadas. Se usa en los formatos cuya referencia
/// trabaja con Y hacia abajo (VP3, vía pyembroidery).
fn negate_y(design: &mut Design) {
    for s in &mut design.stitches {
        s.y = -s.y;
    }
    crate::design::recompute_stats(design);
}

fn write_vp3(design: &Design) -> Vec<u8> {
    // VP3 se codifica con la convención interna de pyembroidery (Y hacia
    // abajo); volteamos una copia para que el archivo final sea correcto.
    let mut flipped = design.clone();
    negate_y(&mut flipped);
    let design = &flipped;

    // Límites completos (incluye saltos), en mm
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    for s in &design.stitches {
        min_x = min_x.min(s.x);
        max_x = max_x.max(s.x);
        min_y = min_y.min(s.y);
        max_y = max_y.max(s.y);
    }
    let cx = (min_x + max_x) / 2.0;
    let cy = (min_y + max_y) / 2.0;

    // Bloques de color: cada cambio de color abre bloque nuevo
    let mut blocks: Vec<Vec<Stitch>> = Vec::new();
    let mut cur = usize::MAX;
    for s in &design.stitches {
        if s.color != cur {
            blocks.push(Vec::new());
            cur = s.color;
        }
        blocks.last_mut().unwrap().push(*s);
    }
    let n_blocks = blocks.len().max(1);

    let mut out = Vec::new();
    out.extend_from_slice(b"%vsm%\0");
    vp3_string16(&mut out, "Produced by     Software Ltd");

    // Bloque de archivo (0x020)
    out.extend_from_slice(&[0x00, 0x02, 0x00]);
    let ph020 = out.len();
    out.extend_from_slice(&[0u8; 4]);
    vp3_string16(&mut out, ""); // notas globales
    // Límites en 0.01 mm: derecha, -arriba, izquierda, -abajo
    out.extend_from_slice(&((max_x * 100.0) as i32).to_be_bytes());
    out.extend_from_slice(&((-min_y * 100.0) as i32).to_be_bytes());
    out.extend_from_slice(&((min_x * 100.0) as i32).to_be_bytes());
    out.extend_from_slice(&((-max_y * 100.0) as i32).to_be_bytes());
    out.extend_from_slice(&(design.stitches.len() as i32).to_be_bytes());
    out.push(0);
    out.push(n_blocks as u8);
    out.push(12);
    out.push(0);
    out.push(1); // nº de diseños

    // Bloque de diseño (0x030)
    out.extend_from_slice(&[0x00, 0x03, 0x00]);
    let ph030 = out.len();
    out.extend_from_slice(&[0u8; 4]);
    out.extend_from_slice(&((cx * 100.0) as i32).to_be_bytes());
    out.extend_from_slice(&((-cy * 100.0) as i32).to_be_bytes());
    out.extend_from_slice(&[0, 0, 0]);
    let hw = (max_x - min_x) / 2.0;
    let hh = (max_y - min_y) / 2.0;
    for v in [-hw, hw, -hh, hh] {
        out.extend_from_slice(&((v * 100.0) as i32).to_be_bytes());
    }
    out.extend_from_slice(&(((max_x - min_x) * 100.0) as i32).to_be_bytes());
    out.extend_from_slice(&(((max_y - min_y) * 100.0) as i32).to_be_bytes());
    vp3_string16(&mut out, "");
    out.extend_from_slice(&[0x64, 0x64]);
    out.extend_from_slice(&4096i32.to_be_bytes());
    out.extend_from_slice(&0i32.to_be_bytes());
    out.extend_from_slice(&0i32.to_be_bytes());
    out.extend_from_slice(&4096i32.to_be_bytes());
    out.extend_from_slice(b"xxPP\x01\x00");
    vp3_string16(&mut out, "Produced by     Software Ltd");
    out.extend_from_slice(&(n_blocks as u16).to_be_bytes());

    let mut first = true;
    for (i, block) in blocks.iter().enumerate() {
        vp3_colorblock(&mut out, first, cx, cy, block, design, i);
        first = false;
    }

    // Parches de distancia (valor = bytes desde placeholder+4 hasta el final)
    let end = out.len();
    for ph in [ph020, ph030] {
        let v = ((end - ph - 4) as i32).to_be_bytes();
        out[ph..ph + 4].copy_from_slice(&v);
    }
    out
}

fn vp3_colorblock(
    out: &mut Vec<u8>,
    first: bool,
    cx: f32,
    cy: f32,
    block: &[Stitch],
    design: &Design,
    bi: usize,
) {
    out.extend_from_slice(&[0x00, 0x05, 0x00]);
    let ph = out.len();
    out.extend_from_slice(&[0u8; 4]);
    let (fx, fy) = if first {
        (0.0, 0.0)
    } else {
        block.first().map(|s| (s.x, s.y)).unwrap_or((0.0, 0.0))
    };
    out.extend_from_slice(&(((fx - cx) * 100.0) as i32).to_be_bytes());
    out.extend_from_slice(&(((cy - fy) * 100.0) as i32).to_be_bytes());

    let idx = design
        .color_indices
        .get(bi)
        .copied()
        .unwrap_or(bi)
        .min(DEFAULT_PALETTE.len() - 1);
    let rgb = DEFAULT_PALETTE[idx];
    vp3_thread_block(out, rgb, &format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]));

    // Desplazamiento del bloque (última posición, en 0.01 mm, Y invertida)
    let lx = block.last().map(|s| s.x).unwrap_or(fx);
    let ly = block.last().map(|s| s.y).unwrap_or(fy);
    out.extend_from_slice(&(((lx - fx) * 100.0) as i32).to_be_bytes());
    out.extend_from_slice(&(((fy - ly) * 100.0) as i32).to_be_bytes());

    // Bloque de puntadas (0x010)
    out.extend_from_slice(&[0x00, 0x01, 0x00]);
    let ph010 = out.len();
    out.extend_from_slice(&[0u8; 4]);
    out.extend_from_slice(&[0x0A, 0xF6, 0x00]);
    let (mut lx10, mut ly10) = ((fx * 10.0).round() as i32, (fy * 10.0).round() as i32);
    for s in block {
        if s.jump {
            // VP3 no codifica saltos dentro del bloque: el siguiente registro
            // cruza la distancia del salto (igual que la referencia).
            continue;
        }
        let dx = (s.x * 10.0).round() as i32 - lx10;
        let dy = (s.y * 10.0).round() as i32 - ly10;
        lx10 += dx;
        ly10 += dy;
        if (-127..=127).contains(&dx) && (-127..=127).contains(&dy) {
            out.push((dx as i8) as u8);
            out.push((dy as i8) as u8);
        } else {
            // VP3 no tiene saltos: los movimientos largos van como registro grande
            out.extend_from_slice(&[0x80, 0x01]);
            out.extend_from_slice(&(dx as i16).to_be_bytes());
            out.extend_from_slice(&(dy as i16).to_be_bytes());
            out.extend_from_slice(&[0x80, 0x02]);
        }
    }
    out.extend_from_slice(&[0x80, 0x03]); // recorte final
    out.push(0);

    let end = out.len();
    for ph in [ph, ph010] {
        let v = ((end - ph - 4) as i32).to_be_bytes();
        out[ph..ph + 4].copy_from_slice(&v);
    }
}

/// Lee el bloque de hilo VP3 en `pos`; devuelve su color RGB.
fn vp3_read_thread(data: &[u8], pos: &mut usize) -> Result<[u8; 3], String> {
    let n = *data.get(*pos).ok_or(t("VP3 truncado"))? as usize;
    *pos += 2; // nº de colores + transición
    let mut rgb = [0u8; 3];
    for m in 0..n {
        let c = be24(data, *pos).ok_or(t("VP3 truncado"))?;
        *pos += 3;
        let parts = *data.get(*pos).ok_or(t("VP3 truncado"))? as usize;
        *pos += 1;
        let l = be16(data, *pos).ok_or(t("VP3 truncado"))? as usize;
        *pos += 2 + l;
        let _ = parts;
        if m == 0 {
            rgb = [((c >> 16) & 0xFF) as u8, ((c >> 8) & 0xFF) as u8, (c & 0xFF) as u8];
        }
    }
    *pos += 2; // tipo de hilo + grosor
    for _ in 0..3 {
        // nº de catálogo, descripción, marca
        let l = be16(data, *pos).ok_or(t("VP3 truncado"))? as usize;
        *pos += 2 + l;
    }
    Ok(rgb)
}

fn vp3_colorblock_read(
    data: &[u8],
    mut pos: usize,
    cx: f32,
    cy: f32,
    b: &mut Builder,
    first: bool,
) -> Result<usize, String> {
    pos += 3; // 00 05 00
    let dist = be32(data, pos).ok_or(t("VP3 truncado"))? as usize;
    pos += 4;
    let block_end = (pos + dist).min(data.len());
    let sx = be32(data, pos).ok_or(t("VP3 truncado"))? as i32 as f32 / 100.0;
    pos += 4;
    let sy = -(be32(data, pos).ok_or(t("VP3 truncado"))? as i32 as f32) / 100.0;
    pos += 4;
    // Salto a la posición inicial absoluta del bloque
    let dx = ((sx + cx - b.x) * 10.0).round() as i32;
    let dy = ((sy + cy - b.y) * 10.0).round() as i32;
    if dx != 0 || dy != 0 {
        b.delta(dx, dy, true);
    }
    let rgb = vp3_read_thread(data, &mut pos)?;
    let idx = nearest_palette_index(rgb);
    if first {
        b.design.color_indices[0] = idx;
    } else {
        b.color_change_to(idx);
    }
    pos += 15;
    pos += 3; // 0A F6 00
    while pos + 1 < block_end {
        let x = data[pos] as i8 as i32;
        let y = data[pos + 1] as i8 as i32;
        pos += 2;
        if x as u8 != 0x80 {
            b.delta(x, y, false);
            continue;
        }
        match y as u8 {
            0x01 => {
                if pos + 4 > block_end {
                    break;
                }
                let dx = i16::from_be_bytes([data[pos], data[pos + 1]]) as i32;
                let dy = i16::from_be_bytes([data[pos + 2], data[pos + 3]]) as i32;
                pos += 6; // dx dy + 80 02 final
                b.delta(dx, dy, false);
            }
            0x02 => {} // separador tras registro grande
            0x03 => {} // recorte
            _ => {}
        }
    }
    Ok(block_end)
}

fn read_vp3(data: &[u8]) -> Result<Design, String> {
    if data.len() < 64 || &data[..5] != b"%vsm%" {
        return Err(t("No es un archivo VP3").into());
    }
    let mut pos = 6usize;
    let skip16 = |pos: &mut usize| -> Result<(), String> {
        let l = be16(data, *pos).ok_or(t("VP3 truncado"))? as usize;
        *pos += 2 + l;
        Ok(())
    };
    skip16(&mut pos)?; // "Produced by     Software Ltd"
    pos += 7;
    skip16(&mut pos)?; // notas
    pos += 32;
    let cx = be32(data, pos).ok_or(t("VP3 truncado"))? as i32 as f32 / 100.0;
    pos += 4;
    let cy = -(be32(data, pos).ok_or(t("VP3 truncado"))? as i32 as f32) / 100.0;
    pos += 4;
    pos += 27;
    skip16(&mut pos)?;
    pos += 24;
    skip16(&mut pos)?;
    let n_colors = be16(data, pos).ok_or(t("VP3 truncado"))? as usize;
    pos += 2;
    let mut b = Builder::new();
    for i in 0..n_colors {
        pos = vp3_colorblock_read(data, pos, cx, cy, &mut b, i == 0)?;
    }
    if b.design.stitches.is_empty() {
        return Err(t("El archivo no contiene puntadas").into());
    }
    // El lector produce coordenadas en la convención de pyembroidery (Y hacia
    // abajo); el modelo de la app es Y hacia arriba.
    let mut d = b.finish(None);
    negate_y(&mut d);
    Ok(d)
}

// ---------------------------------------------------------------- XXX (Singer)

fn read_xxx(data: &[u8]) -> Result<Design, String> {
    if data.len() < 0x102 {
        return Err(t("XXX demasiado corto").into());
    }
    let n_colors = le16(data, 0x27).ok_or(t("XXX truncado"))? as usize;
    let mut b = Builder::new();
    let mut pos = 0x100usize;
    loop {
        let b1 = *data.get(pos).ok_or(t("XXX truncado"))?;
        pos += 1;
        if b1 == 0x7D || b1 == 0x7E {
            // salto grande: dos i16le
            if pos + 4 > data.len() {
                break;
            }
            let x = i16::from_le_bytes([data[pos], data[pos + 1]]) as i32;
            let y = i16::from_le_bytes([data[pos + 2], data[pos + 3]]) as i32;
            pos += 4;
            b.delta(x, y, true);
            continue;
        }
        let b2 = *data.get(pos).ok_or(t("XXX truncado"))?;
        pos += 1;
        if b1 != 0x7F {
            // XXX guarda Y hacia arriba, como nuestro modelo.
            b.delta(signed8(b1), signed8(b2), false);
            continue;
        }
        if pos + 2 > data.len() {
            break;
        }
        let b3 = signed8(data[pos]);
        let b4 = signed8(data[pos + 1]);
        pos += 2;
        match b2 {
            0x01 => b.delta(b3, b4, true), // salto
            0x03 => {
                // recorte seguido de movimiento
                if b3 != 0 || b4 != 0 {
                    b.delta(b3, b4, true);
                }
            }
            0x08 | 0x0A..=0x17 => b.color_change(),
            0x7F | 0x18 => break, // fin
            _ => {}
        }
    }
    // Hilos al final: 2 bytes y u32be por color (0x00RRGGBB)
    let mut threads = Vec::new();
    let mut p = pos + 2;
    for _ in 0..n_colors {
        if let Some(v) = be32(data, p) {
            threads.push([((v >> 16) & 0xFF) as u8, ((v >> 8) & 0xFF) as u8, (v & 0xFF) as u8]);
        }
        p += 4;
    }
    aplicar_hilos(&mut b, &threads);
    if b.design.stitches.is_empty() {
        return Err(t("El archivo no contiene puntadas").into());
    }
    Ok(b.finish(None))
}

fn write_xxx(design: &Design) -> Vec<u8> {
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    for s in &design.stitches {
        min_x = min_x.min(s.x);
        max_x = max_x.max(s.x);
        min_y = min_y.min(s.y);
        max_y = max_y.max(s.y);
    }
    let last = design.stitches.last();

    let mut out = Vec::new();
    // Cabecera B
    out.extend_from_slice(&[0u8; 0x17]);
    out.extend_from_slice(&(design.stitches.len() as i32).to_le_bytes());
    out.extend_from_slice(&[0u8; 0x0C]);
    out.extend_from_slice(&(design.color_indices.len() as i32).to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    let u = |v: f32| -> u16 { (v.max(i16::MIN as f32).min(i16::MAX as f32)) as i32 as u16 };
    out.extend_from_slice(&u((max_x - min_x) * 10.0).to_le_bytes()); // ancho
    out.extend_from_slice(&u((max_y - min_y) * 10.0).to_le_bytes()); // alto
    out.extend_from_slice(&u(last.map(|s| s.x * 10.0).unwrap_or(0.0)).to_le_bytes());
    // Referencia: último Y y extremo Y en la misma convención Y-arriba que el
    // modelo (la escritura de pyembroidery niega solo porque su Y va abajo).
    out.extend_from_slice(&u(last.map(|s| s.y * 10.0).unwrap_or(0.0)).to_le_bytes());
    out.extend_from_slice(&u(-min_x * 10.0).to_le_bytes());
    out.extend_from_slice(&u(-min_y * 10.0).to_le_bytes());
    out.extend_from_slice(&[0u8; 0x42]);
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&[0u8; 0x73]);
    out.extend_from_slice(&0x20u16.to_le_bytes());
    out.extend_from_slice(&[0u8; 8]);

    // Puntadas
    let ph = out.len();
    out.extend_from_slice(&[0u8; 4]);
    let mut cur = design.stitches.first().map(|s| s.color).unwrap_or(0);
    let (mut xx, mut yy) = (0i32, 0i32);
    for s in &design.stitches {
        let mut dx = (s.x * 10.0).round() as i32 - xx;
        let mut dy = (s.y * 10.0).round() as i32 - yy;
        loop {
            let cdx = dx.clamp(-120, 120);
            let cdy = dy.clamp(-120, 120);
            dx -= cdx;
            dy -= cdy;
            let last = dx == 0 && dy == 0;
            if last && s.color != cur {
                out.extend_from_slice(&[0x7F, 0x08, 0x00, 0x00]);
                cur = s.color;
            }
            if s.jump || !last {
                out.extend_from_slice(&[0x7F, 0x01]); // salto
                out.push((cdx as i8) as u8);
                out.push((cdy as i8) as u8);
            } else {
                out.push((cdx as i8) as u8);
                out.push((cdy as i8) as u8);
            }
            xx += cdx;
            yy += cdy;
            if last {
                break;
            }
        }
    }
    // Parchear offset del final de puntadas
    let end_of_stitches = out.len() as i32;
    out[ph..ph + 4].copy_from_slice(&end_of_stitches.to_le_bytes());
    out.extend_from_slice(&[0x7F, 0x7F, 0x02, 0x14]); // fin

    // Colores
    out.extend_from_slice(&[0u8; 2]);
    for i in 0..design.color_indices.len() {
        let rgb = DEFAULT_PALETTE[design.color_indices[i].min(DEFAULT_PALETTE.len() - 1)];
        out.extend_from_slice(&[0x00, rgb[0], rgb[1], rgb[2]]);
    }
    for _ in design.color_indices.len()..21 {
        out.extend_from_slice(&[0u8; 4]);
    }
    out.extend_from_slice(&0xFFFFFF00u32.to_le_bytes());
    out.extend_from_slice(&[0x00, 0x01]);
    out
}

// ---------------------------------------------------------------- HUS (Husqvarna, solo lectura)

/// Paleta de hilos HUS (EmbThreadHus.py), RGB.
const HUS_THREADS: &[[u8; 3]] = &[
    [0x00, 0x00, 0x00], [0x00, 0x00, 0xE7], [0x00, 0xC6, 0x00], [0xFF, 0x00, 0x00],
    [0x84, 0x00, 0x84], [0xFF, 0xFF, 0x00], [0x84, 0x84, 0x84], [0x84, 0x84, 0xE7],
    [0x00, 0xFF, 0x84], [0xFF, 0x7B, 0x31], [0xFF, 0x8C, 0xA5], [0x84, 0x52, 0x00],
    [0xFF, 0xFF, 0xFF], [0x00, 0x00, 0x84], [0x00, 0x84, 0x00], [0x7B, 0x00, 0x00],
    [0xFF, 0x63, 0x84], [0x52, 0x29, 0x52], [0xFF, 0x00, 0xFF], [0xFF, 0xDE, 0x00],
    [0xFF, 0xFF, 0x9C], [0x52, 0x52, 0x52], [0xD6, 0xD6, 0xD6], [0xFF, 0x52, 0x08],
    [0xFF, 0x9C, 0x5A], [0xFF, 0x52, 0xB5], [0xFF, 0xC6, 0xDE], [0x52, 0x31, 0x00],
    [0xB5, 0xA5, 0x84],
];

/// Tabla Huffman indexada (port de EmbCompress.Huffman).
struct HusHuffman {
    lengths: Vec<u8>,
    table: Vec<u16>,
    table_width: u32,
    default_value: u16,
}

impl HusHuffman {
    fn with_default(value: u16) -> Self {
        HusHuffman { lengths: Vec::new(), table: Vec::new(), table_width: 0, default_value: value }
    }
    fn build_table(&mut self) {
        self.table_width = self.lengths.iter().copied().max().unwrap_or(0) as u32;
        self.table.clear();
        let mut size = 1usize << self.table_width;
        for bit_length in 1..=self.table_width {
            size /= 2;
            for (i, &l) in self.lengths.iter().enumerate() {
                if l as u32 == bit_length {
                    self.table.extend(std::iter::repeat(i as u16).take(size));
                }
            }
        }
    }
    /// Devuelve (valor, longitud del código).
    fn lookup(&self, bits: u16) -> (u16, u32) {
        if self.table.is_empty() || self.table_width == 0 {
            return (self.default_value, 0);
        }
        let idx = (bits >> (16 - self.table_width)) as usize;
        match self.table.get(idx) {
            Some(&v) => (v, self.lengths[v as usize] as u32),
            None => (self.default_value, 0),
        }
    }
}

/// Descompresor HUS (port fiel de EmbCompress.EmbCompress).
struct HusDecomp<'a> {
    data: &'a [u8],
    bit_pos: usize,
    block_elements: i64,
    character: HusHuffman,
    distance: HusHuffman,
}

impl<'a> HusDecomp<'a> {
    fn get_bits(&self, start: usize, len: u32) -> u32 {
        if len == 0 {
            return 0;
        }
        let end = start + len as usize - 1;
        let mut value = 0u32;
        for i in start / 8..=end / 8 {
            value = value << 8 | *self.data.get(i).unwrap_or(&0) as u32;
        }
        let unused = (8 - (end + 1) % 8) % 8;
        (value >> unused) & ((1 << len) - 1)
    }
    fn peek(&self, n: u32) -> u32 {
        self.get_bits(self.bit_pos, n)
    }
    fn pop(&mut self, n: u32) -> u32 {
        let v = self.peek(n);
        self.bit_pos += n as usize;
        v
    }
    fn read_variable_length(&mut self) -> u8 {
        let mut m = self.pop(3) as u8;
        if m != 7 {
            return m;
        }
        for _ in 0..13 {
            if self.pop(1) == 1 {
                m += 1;
            } else {
                break;
            }
        }
        m
    }
    fn load_character_length_huffman(&mut self) -> HusHuffman {
        let count = self.pop(5);
        if count == 0 {
            HusHuffman::with_default(self.pop(5) as u16)
        } else {
            let mut lengths = vec![0u8; count as usize];
            let mut index = 0usize;
            while index < count as usize {
                if index == 3 {
                    index += self.pop(2) as usize;
                }
                if index >= count as usize {
                    break;
                }
                lengths[index] = self.read_variable_length();
                index += 1;
            }
            let mut h = HusHuffman { lengths, table: Vec::new(), table_width: 0, default_value: 8 };
            h.build_table();
            h
        }
    }
    fn load_character_huffman(&mut self, length_huffman: &HusHuffman) -> HusHuffman {
        let count = self.pop(9);
        if count == 0 {
            HusHuffman::with_default(self.pop(9) as u16)
        } else {
            let mut lengths = vec![0u8; count as usize];
            let mut index = 0usize;
            while index < count as usize {
                let (c, l) = length_huffman.lookup(self.peek(16) as u16);
                self.bit_pos += l as usize;
                match c {
                    0 => index += 1,
                    1 => index += 3 + self.pop(4) as usize,
                    2 => index += 20 + self.pop(9) as usize,
                    v => {
                        lengths[index] = (v - 2) as u8;
                        index += 1;
                    }
                }
                if index > count as usize + 300 {
                    break; // protección contra datos corruptos
                }
            }
            let mut h = HusHuffman { lengths, table: Vec::new(), table_width: 0, default_value: 0 };
            h.build_table();
            h
        }
    }
    fn load_distance_huffman(&mut self) -> HusHuffman {
        let count = self.pop(5);
        if count == 0 {
            HusHuffman::with_default(self.pop(5) as u16)
        } else {
            let mut lengths = vec![0u8; count as usize];
            for i in 0..count as usize {
                if i < lengths.len() {
                    lengths[i] = self.read_variable_length();
                }
            }
            let mut h = HusHuffman { lengths, table: Vec::new(), table_width: 0, default_value: 0 };
            h.build_table();
            h
        }
    }
    fn load_block(&mut self) {
        self.block_elements = self.pop(16) as i64;
        let char_len = self.load_character_length_huffman();
        self.character = self.load_character_huffman(&char_len);
        self.distance = self.load_distance_huffman();
    }
    fn get_token(&mut self) -> u16 {
        if self.block_elements <= 0 {
            self.load_block();
        }
        self.block_elements -= 1;
        let (v, l) = self.character.lookup(self.peek(16) as u16);
        self.bit_pos += l as usize;
        v
    }
    fn get_position(&mut self) -> u32 {
        let (h, l) = self.distance.lookup(self.peek(16) as u16);
        self.bit_pos += l as usize;
        if h == 0 {
            return 0;
        }
        let v = (h - 1) as u32;
        v.wrapping_shl(1) | self.pop(v)
    }
}

/// Descomprime un flujo HUS (port de EmbCompress.expand).
fn hus_expand(data: &[u8], uncompressed_size: Option<usize>) -> Vec<u8> {
    let mut d = HusDecomp {
        data,
        bit_pos: 0,
        block_elements: -1,
        character: HusHuffman::with_default(0),
        distance: HusHuffman::with_default(0),
    };
    let mut out: Vec<u8> = Vec::new();
    let bits_total = data.len() * 8;
    let limit = uncompressed_size.map(|s| s as i64).unwrap_or(i64::MAX);
    while bits_total > d.bit_pos && out.len() as i64 <= limit {
        let character = d.get_token();
        if character <= 255 {
            out.push(character as u8);
        } else if character == 510 {
            break;
        } else {
            let length = (character - 253) as usize;
            let back = d.get_position() as usize + 1;
            let position = out.len() as i64 - back as i64;
            if position < 0 {
                break;
            }
            let position = position as usize;
            if back > length {
                let end = (position + length).min(out.len());
                let chunk = out[position..end].to_vec();
                out.extend_from_slice(&chunk);
            } else {
                for i in 0..length {
                    let b = out[position + i];
                    out.push(b);
                }
            }
        }
    }
    out
}

fn read_hus(data: &[u8]) -> Result<Design, String> {
    if data.len() < 44 {
        return Err(t("HUS demasiado corto").into());
    }
    let n_stitches = le32(data, 4).ok_or(t("HUS truncado"))? as usize;
    let n_colors = le32(data, 8).ok_or(t("HUS truncado"))? as usize;
    let command_offset = le32(data, 20).ok_or(t("HUS truncado"))? as usize;
    let x_offset = le32(data, 24).ok_or(t("HUS truncado"))? as usize;
    let y_offset = le32(data, 28).ok_or(t("HUS truncado"))? as usize;
    // Hilos: índice u16le a la paleta HUS, desde el byte 42
    let mut threads = Vec::new();
    for i in 0..n_colors {
        let idx = le16(data, 42 + i * 2).ok_or(t("HUS truncado"))? as usize;
        threads.push(HUS_THREADS.get(idx).copied().unwrap_or([0x1A, 0x1A, 0x1A]));
    }
    if command_offset >= x_offset || x_offset > y_offset || y_offset > data.len() {
        return Err(t("HUS: offsets inválidos").into());
    }
    let commands = hus_expand(&data[command_offset..x_offset], Some(n_stitches));
    let xs = hus_expand(&data[x_offset..y_offset], Some(n_stitches));
    let ys = hus_expand(&data[y_offset..], Some(n_stitches));
    let n = commands.len().min(xs.len()).min(ys.len()).min(n_stitches);
    let mut b = Builder::new();
    for i in 0..n {
        let cmd = commands[i];
        let x = signed8(xs[i]);
        // HUS guarda Y hacia arriba, como nuestro modelo.
        let y = signed8(ys[i]);
        match cmd {
            0x80 => b.delta(x, y, false), // puntada
            0x81 => b.delta(x, y, true),  // salto
            0x84 => {
                if x != 0 || y != 0 {
                    b.delta(x, y, true);
                }
                b.color_change();
            }
            0x88 => {
                // recorte
                if x != 0 || y != 0 {
                    b.delta(x, y, true);
                }
            }
            0x90 => break, // fin
            _ => break,
        }
    }
    aplicar_hilos(&mut b, &threads);
    if b.design.stitches.is_empty() {
        return Err(t("El archivo no contiene puntadas").into());
    }
    Ok(b.finish(None))
}

// ---------------------------------------------------------------- SEW (Janome)

/// Paleta de hilos SEW (orden de `EmbThreadSew`): índice de color del archivo.
const SEW_PALETTE: [[u8; 3]; 79] = [
    [0, 0, 0], [0, 0, 0], [255, 255, 255], [255, 255, 23],
    [250, 160, 96], [92, 118, 73], [64, 192, 48], [101, 194, 200],
    [172, 128, 190], [245, 188, 203], [255, 0, 0], [192, 128, 0],
    [0, 0, 240], [228, 195, 93], [165, 42, 42], [213, 176, 212],
    [252, 242, 148], [240, 208, 192], [255, 192, 0], [201, 164, 128],
    [155, 61, 75], [160, 184, 204], [127, 194, 28], [185, 185, 185],
    [160, 160, 160], [152, 214, 189], [184, 240, 240], [54, 139, 160],
    [79, 131, 171], [56, 106, 145], [0, 32, 107], [229, 197, 202],
    [249, 103, 107], [227, 49, 31], [226, 161, 136], [181, 148, 116],
    [228, 207, 153], [225, 203, 0], [225, 173, 212], [195, 0, 126],
    [128, 0, 75], [160, 96, 176], [192, 64, 32], [202, 224, 192],
    [137, 152, 86], [0, 170, 0], [33, 138, 33], [93, 174, 148],
    [76, 191, 143], [0, 119, 114], [112, 112, 112], [242, 255, 255],
    [177, 88, 24], [203, 138, 7], [247, 146, 123], [152, 105, 45],
    [162, 113, 72], [123, 85, 74], [79, 57, 70], [82, 58, 151],
    [0, 0, 160], [0, 150, 222], [178, 221, 83], [250, 143, 187],
    [222, 100, 158], [181, 80, 102], [94, 87, 71], [76, 136, 31],
    [228, 220, 121], [203, 138, 26], [198, 170, 66], [236, 176, 44],
    [248, 128, 64], [255, 229, 5], [250, 122, 122], [107, 224, 0],
    [56, 108, 174], [208, 186, 176], [227, 190, 129],
];

/// Cabecera SEW: tabla de hilos en u16le y relleno hasta este desplazamiento.
const SEW_DATA_OFFSET: usize = 0x1D78;

fn read_sew(data: &[u8]) -> Result<Design, String> {
    if data.len() <= SEW_DATA_OFFSET {
        return Err(t("Archivo SEW demasiado corto").into());
    }
    let colors = le16(data, 0).unwrap_or(0) as usize;
    let mut threads = Vec::new();
    for i in 0..colors {
        let idx = le16(data, 2 + i * 2).unwrap_or(0) as usize;
        threads.push(SEW_PALETTE[idx % SEW_PALETTE.len()]);
    }
    let mut b = Builder::new();
    aplicar_hilos(&mut b, &threads);

    let mut pos = SEW_DATA_OFFSET;
    while pos + 2 <= data.len() {
        let (b0, b1) = (data[pos], data[pos + 1]);
        pos += 2;
        if b0 != 0x80 {
            // SEW guarda Y hacia arriba, como nuestro modelo.
            b.delta(signed8(b0), signed8(b1), false);
            continue;
        }
        if pos + 2 > data.len() {
            break;
        }
        let (d0, d1) = (data[pos], data[pos + 1]);
        pos += 2;
        if b1 & 1 != 0 {
            b.color_change();
        } else if b1 == 0x04 || b1 == 0x02 {
            b.delta(signed8(d0), signed8(d1), true);
        } else if b1 == 0x10 {
            b.delta(signed8(d0), signed8(d1), false);
        } else {
            break;
        }
    }
    Ok(b.finish(None))
}

/// Índice de la paleta SEW más cercano a un color.
fn nearest_sew_index(rgb: [u8; 3]) -> usize {
    let mut best = 0usize;
    let mut best_d = i64::MAX;
    for (i, p) in SEW_PALETTE.iter().enumerate() {
        let d = (p[0] as i64 - rgb[0] as i64).pow(2)
            + (p[1] as i64 - rgb[1] as i64).pow(2)
            + (p[2] as i64 - rgb[2] as i64).pow(2);
        if d < best_d {
            best_d = d;
            best = i;
        }
    }
    best
}

/// Registro SEW relativo (1 byte por eje, ±12,7 mm). Los tramos largos se
/// parten en saltos intermedios para no inventar puntadas.
fn sew_record(out: &mut Vec<u8>, dx: i32, dy: i32, jump: bool) {
    let (mut rx, mut ry) = (dx, dy);
    loop {
        let sx = rx.clamp(-127, 127);
        let sy = ry.clamp(-127, 127);
        rx -= sx;
        ry -= sy;
        let last = rx == 0 && ry == 0;
        if jump || !last {
            out.extend_from_slice(&[0x80, 0x04, sx as i8 as u8, sy as i8 as u8]);
        } else {
            out.extend_from_slice(&[sx as i8 as u8, sy as i8 as u8]);
        }
        if last {
            break;
        }
    }
}

fn write_sew(design: &Design) -> Vec<u8> {
    let mut out = vec![0u8; SEW_DATA_OFFSET];
    let colors = design.color_indices.len().max(1);
    out[0..2].copy_from_slice(&(colors as u16).to_le_bytes());
    for i in 0..colors {
        let slot = design.color_indices.get(i).copied().unwrap_or(0);
        let rgb = DEFAULT_PALETTE.get(slot).copied().unwrap_or([0, 0, 0]);
        let idx = nearest_sew_index(rgb) as u16;
        let pos = 2 + i * 2;
        if pos + 2 <= SEW_DATA_OFFSET {
            out[pos..pos + 2].copy_from_slice(&idx.to_le_bytes());
        }
    }

    let (mut px, mut py) = (0i32, 0i32);
    let mut color = 0usize;
    for s in &design.stitches {
        while color < s.color {
            out.extend_from_slice(&[0x80, 0x01, 0x00, 0x00]);
            color += 1;
        }
        let tx = (s.x * 10.0).round() as i32;
        let ty = (s.y * 10.0).round() as i32;
        sew_record(&mut out, tx - px, ty - py, s.jump);
        px = tx;
        py = ty;
    }
    out.extend_from_slice(&[0x80, 0x00, 0x00, 0x00]);
    out
}

// ---------------------------------------------------------------- PCS / PCQ / PCD (Pfaff)

/// Unidad PCS: 1/6 mm (24 bits con signo, x e y).
const PCS_SCALE: f32 = 6.0;

#[inline]
fn le24(d: &[u8], o: usize) -> Option<u32> {
    if o + 3 > d.len() {
        return None;
    }
    Some(d[o] as u32 | (d[o + 1] as u32) << 8 | (d[o + 2] as u32) << 16)
}

#[inline]
fn signed24(v: u32) -> i32 {
    let v = v & 0xFF_FFFF;
    if v & 0x80_0000 != 0 {
        (v | 0xFF00_0000) as i32
    } else {
        v as i32
    }
}

fn write_le24(out: &mut Vec<u8>, v: i32) {
    let u = v as u32 & 0xFF_FFFF;
    out.extend_from_slice(&[u as u8, (u >> 8) as u8, (u >> 16) as u8]);
}

fn read_pcs(data: &[u8]) -> Result<Design, String> {
    if data.len() < 5 {
        return Err(t("Archivo PCS demasiado corto").into());
    }
    let colors = le16(data, 2).unwrap_or(0) as usize;
    let mut pos = 4usize;
    let mut threads = Vec::new();
    for _ in 0..colors {
        let Some(rgb) = be24(data, pos) else {
            return Err(t("Tabla de hilos PCS truncada").into());
        };
        threads.push([(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8]);
        pos += 4; // RGB (3) + byte reservado
    }
    let mut b = Builder::new();
    aplicar_hilos(&mut b, &threads);
    pos += 2; // nº de puntadas, los lectores lo ignoran

    while pos + 9 <= data.len() {
        let x = signed24(le24(data, pos + 1).unwrap_or(0));
        // PCS guarda Y hacia arriba, como nuestro modelo.
        let y = signed24(le24(data, pos + 5).unwrap_or(0));
        let ctrl = data[pos + 8];
        let x_mm = x as f32 / PCS_SCALE;
        let y_mm = y as f32 / PCS_SCALE;
        if ctrl == 0x00 {
            b.abs(x_mm, y_mm, false);
        } else if ctrl & 1 != 0 {
            b.color_change();
        } else if ctrl & 0x04 != 0 {
            b.abs(x_mm, y_mm, true);
        } else {
            break;
        }
        pos += 9;
    }
    Ok(b.finish(None))
}

fn write_pcs(design: &Design) -> Vec<u8> {
    let colors = design.color_indices.len().max(1);
    let mut out = Vec::new();
    out.push(0x01); // versión
    out.push(0x02); // bastidor PCS pequeño (80×80)
    out.extend_from_slice(&(colors as u16).to_le_bytes());
    for i in 0..colors {
        let slot = design.color_indices.get(i).copied().unwrap_or(0);
        let rgb = DEFAULT_PALETTE.get(slot).copied().unwrap_or([0, 0, 0]);
        out.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 0x00]);
    }

    let mut records = Vec::new();
    let mut count = 0u16;
    let mut color = 0usize;
    for s in &design.stitches {
        let x = (s.x * PCS_SCALE).round() as i32;
        let y = (s.y * PCS_SCALE).round() as i32;
        while color < s.color {
            // Cambio de color sin desplazamiento.
            records.push(0x00);
            write_le24(&mut records, x);
            records.push(0x00);
            write_le24(&mut records, y);
            records.push(0x01);
            count += 1;
            color += 1;
        }
        records.push(0x00);
        write_le24(&mut records, x);
        records.push(0x00);
        write_le24(&mut records, y);
        records.push(if s.jump { 0x04 } else { 0x00 });
        count = count.saturating_add(1);
    }
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&records);
    out
}

// ---------------------------------------------------------------- U01 (Barudan)

/// Registro U01: control + 1 byte por eje con bits de signo, ±12,7 mm.
fn u01_record(out: &mut Vec<u8>, dx: i32, dy: i32, jump: bool) {
    let (mut rx, mut ry) = (dx, dy);
    loop {
        let sx = rx.clamp(-127, 127);
        let sy = ry.clamp(-127, 127);
        rx -= sx;
        ry -= sy;
        let last = rx == 0 && ry == 0;
        let mut cmd = 0x80u8;
        // U01 guarda Y hacia abajo (como pyembroidery): el bit 0x40 significa
        // Y negativa en nuestro modelo Y hacia arriba.
        if sy <= 0 {
            cmd |= 0x40;
        }
        if sx <= 0 {
            cmd |= 0x20;
        }
        if jump || !last {
            cmd |= 0x01;
        }
        out.extend_from_slice(&[cmd, sy.abs() as u8, sx.abs() as u8]);
        if last {
            break;
        }
    }
}

fn read_u01(data: &[u8]) -> Result<Design, String> {
    if data.len() <= 0x100 {
        return Err(t("Archivo U01 demasiado corto").into());
    }
    let mut b = Builder::new();
    let mut pos = 0x100;
    while pos + 3 <= data.len() {
        let ctrl = data[pos];
        // U01 guarda Y hacia abajo; el bit 0x40 invierte el signo del byte.
        let mut dy = data[pos + 1] as i32;
        let mut dx = data[pos + 2] as i32;
        if ctrl & 0x20 != 0 {
            dx = -dx;
        }
        if ctrl & 0x40 != 0 {
            dy = -dy;
        }
        pos += 3;
        let command = ctrl & 0b1_1111;
        match command {
            0x00 => b.delta(dx, dy, false),
            0x01 => b.delta(dx, dy, true),
            // Puntada con velocidad especial: el desplazamiento sigue cosiendo.
            0x02 | 0x04 => b.delta(dx, dy, false),
            // Puntada rápida en salto.
            0x03 | 0x05 => b.delta(dx, dy, true),
            // Recorte o parada: el desplazamiento es un salto si lo hay.
            0x06 | 0x07 | 0x08 => {
                if dx != 0 || dy != 0 {
                    b.delta(dx, dy, true);
                }
            }
            // C01…C14: cambio de aguja = cambio de color.
            0x09..=0x17 => {
                b.color_change();
                if dx != 0 || dy != 0 {
                    b.delta(dx, dy, true);
                }
            }
            0x18 => break,
            _ => break,
        }
    }
    Ok(b.finish(None))
}

fn write_u01(design: &Design) -> Vec<u8> {
    let mut out = vec![0u8; 0x80];
    let stitches = &design.stitches;
    let (mut min_x, mut min_y) = (f32::MAX, f32::MAX);
    let (mut max_x, mut max_y) = (f32::MIN, f32::MIN);
    for s in stitches {
        min_x = min_x.min(s.x);
        max_x = max_x.max(s.x);
        min_y = min_y.min(s.y);
        max_y = max_y.max(s.y);
    }
    if stitches.is_empty() {
        min_x = 0.0;
        max_x = 0.0;
        min_y = 0.0;
        max_y = 0.0;
    }
    let i16le = |v: i32| -> [u8; 2] { (v.clamp(-32768, 32767) as i16).to_le_bytes() };
    out.extend_from_slice(&i16le((min_x * 10.0).round() as i32));
    out.extend_from_slice(&i16le((min_y * 10.0).round() as i32));
    out.extend_from_slice(&i16le((max_x * 10.0).round() as i32));
    out.extend_from_slice(&i16le((max_y * 10.0).round() as i32));
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&((stitches.len() as u32).saturating_add(1)).to_le_bytes());
    if let Some(last) = stitches.last() {
        out.extend_from_slice(&i16le((last.x * 10.0).round() as i32));
        out.extend_from_slice(&i16le((last.y * 10.0).round() as i32));
    } else {
        out.extend_from_slice(&[0, 0, 0, 0]);
    }
    out.resize(0x100, 0);

    let (mut px, mut py) = (0i32, 0i32);
    let mut color = 0usize;
    for s in stitches {
        while color < s.color {
            // C01…C15 sin desplazamiento.
            let needle = (color % 15) as u8 + 1;
            out.extend_from_slice(&[0xE8 | needle, 0x00, 0x00]);
            color += 1;
        }
        let tx = (s.x * 10.0).round() as i32;
        let ty = (s.y * 10.0).round() as i32;
        u01_record(&mut out, tx - px, ty - py, s.jump);
        px = tx;
        py = ty;
    }
    out.extend_from_slice(&[0xF8, 0x00, 0x00]);
    out
}

// ---------------------------------------------------------------- SHV (Husqvarna Viking)

/// Paleta de hilos SHV (índice de color del archivo).
const SHV_PALETTE: [[u8; 3]; 43] = [
    [0, 0, 0], [0, 0, 255], [51, 204, 102], [255, 0, 0],
    [255, 0, 255], [255, 255, 0], [127, 127, 127], [51, 154, 255],
    [0, 255, 0], [255, 127, 0], [255, 160, 180], [153, 75, 0],
    [255, 255, 255], [0, 0, 0], [0, 0, 0], [0, 0, 0],
    [0, 0, 0], [0, 0, 0], [0, 0, 0], [255, 127, 127],
    [255, 127, 255], [255, 255, 153], [192, 192, 192], [0, 0, 0],
    [0, 0, 0], [255, 165, 65], [255, 204, 204], [175, 90, 10],
    [0, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0],
    [0, 0, 0], [0, 0, 127], [0, 127, 0], [127, 0, 0],
    [127, 0, 127], [200, 200, 0], [60, 60, 60], [0, 0, 0],
    [0, 0, 0], [232, 63, 0], [255, 102, 122],
];

fn read_shv(data: &[u8]) -> Result<Design, String> {
    let mut pos = 0x56usize;
    let Some(&name_len) = data.get(pos) else {
        return Err(t("Archivo SHV demasiado corto").into());
    };
    pos += 1;
    let name_len = name_len as usize;
    if pos + name_len + 2 > data.len() {
        return Err(t("Cabecera SHV truncada").into());
    }
    let name = String::from_utf8_lossy(&data[pos..pos + name_len]).to_string();
    pos += name_len;
    let width = data[pos] as usize;
    let height = data[pos + 1] as usize;
    pos += 2;
    // Imagen de vista previa: 1 bit por puntada, 4 bytes de cabecera.
    let skip = ((height as f32) / 2.0).ceil() as usize * width;
    pos += 4 + skip;
    let Some(&color_count) = data.get(pos) else {
        return Err(t("Tabla de colores SHV truncada").into());
    };
    let color_count = color_count as usize;
    pos += 1 + 18;

    let mut b = Builder::new();
    let mut threads = Vec::new();
    let mut per_color: Vec<usize> = Vec::new();
    for _ in 0..color_count {
        let Some(count) = be32(data, pos) else {
            return Err(t("Tabla de hilos SHV truncada").into());
        };
        let Some(&code) = data.get(pos + 4) else {
            return Err(t("Tabla de hilos SHV truncada").into());
        };
        threads.push(SHV_PALETTE[code as usize % SHV_PALETTE.len()]);
        per_color.push(count as usize);
        pos += 14;
    }
    if color_count > 0 {
        pos = pos.saturating_sub(2);
    }
    aplicar_hilos(&mut b, &threads);

    let mut in_jump = false;
    let mut stitches_since_stop = 0usize;
    let mut current = 0usize;
    let mut max_stitches = per_color.first().copied().unwrap_or(0);
    while pos + 2 <= data.len() {
        if color_count > 0 && stitches_since_stop >= max_stitches {
            b.color_change();
            stitches_since_stop = 0;
            current += 1;
            max_stitches = per_color.get(current).copied().unwrap_or(usize::MAX);
        }
        let (b0, b1) = (data[pos], data[pos + 1]);
        pos += 2;
        if b0 == 0x80 {
            stitches_since_stop += 1;
            match b1 {
                0x03 => continue,
                0x02 => {
                    in_jump = false;
                    continue;
                }
                0x01 => {
                    stitches_since_stop += 2;
                    if pos + 4 > data.len() {
                        break;
                    }
                    let sx = i16::from_be_bytes([data[pos], data[pos + 1]]) as i32;
                    let sy = i16::from_be_bytes([data[pos + 2], data[pos + 3]]) as i32;
                    pos += 4;
                    in_jump = true;
                    // SHV guarda Y hacia abajo (como pyembroidery):
                    // nuestro modelo es Y hacia arriba.
                    b.delta(sx, -sy, true);
                    continue;
                }
                _ => {}
            }
        }
        stitches_since_stop += 1;
        b.delta(signed8(b0), -signed8(b1), in_jump);
    }
    Ok(b.finish(Some(name)))
}

/// JPX (Janome): la cabecera guarda el desplazamiento al bloque de puntadas
/// y la tabla de colores; el cuerpo son pares de deltas de 1/10 mm con Y hacia
/// abajo (se niega). Referencia: `JpxReader.py` de pyembroidery.
/// Solo lectura: el escritor de JPX no está documentado por la referencia.
fn read_jpx(data: &[u8]) -> Result<Design, String> {
    let start = le32(data, 0).ok_or(t("Archivo JPX demasiado corto"))? as usize;
    if start < 0x20 || start >= data.len() {
        return Err(t("JPX: inicio de puntadas fuera de rango").into());
    }
    let colors = le32(data, 0x20).unwrap_or(0) as usize;
    let mut threads = Vec::new();
    for i in 0..colors.min(256) {
        let idx = le32(data, 0x3C + i * 4).unwrap_or(0) as usize;
        threads.push(DEFAULT_PALETTE[idx % DEFAULT_PALETTE.len()]);
    }

    let mut b = Builder::new();
    let mut color_no = 0usize;
    let mut pos = start;
    while pos + 2 <= data.len() {
        let (b0, b1) = (data[pos], data[pos + 1]);
        pos += 2;
        if b0 != 0x80 {
            // JPX guarda Y hacia abajo: se niega para el modelo.
            b.delta(signed8(b0), -signed8(b1), false);
            continue;
        }
        if pos + 2 > data.len() {
            break;
        }
        let (d0, d1) = (data[pos], data[pos + 1]);
        pos += 2;
        let (dx, dy) = (signed8(d0), -signed8(d1));
        match b1 {
            0x01 => {
                // Cambio de color; a veces trae un desplazamiento anexo.
                color_no += 1;
                let idx = threads
                    .get(color_no)
                    .map(|t| nearest_palette_index(*t))
                    .unwrap_or(color_no % DEFAULT_PALETTE.len());
                b.color_change_to(idx);
                if dx != 0 && dy != 0 {
                    b.delta(dx, dy, true);
                }
            }
            0x02 => b.delta(dx, dy, true),
            0x10 => break,
            _ => break,
        }
    }
    Ok(b.finish(None))
}

// ---------------------------------------------------------------- API pública

/// Lee un diseño desde bytes según la extensión (sin punto, minúsculas).
pub fn read_any(ext: &str, data: &[u8]) -> Result<Design, String> {
    match ext.to_ascii_lowercase().as_str() {
        "dst" => crate::design::parse_dst(data),
        "exp" => read_exp(data),
        "pes" | "pec" => read_pes(data),
        "jef" => read_jef(data),
        "vp3" => read_vp3(data),
        "xxx" => read_xxx(data),
        "hus" => read_hus(data),
        "sew" => read_sew(data),
        "pcs" | "pcq" | "pcd" => read_pcs(data),
        "u01" => read_u01(data),
        "shv" => read_shv(data),
        "jpx" => read_jpx(data),
        other => Err(tf("Formato .{} no soportado todavía", &[&format!("{:}", other)])),
    }
}

/// Escribe un diseño a bytes según la extensión (sin punto, minúsculas).
pub fn write_any(design: &Design, ext: &str) -> Result<Vec<u8>, String> {
    match ext.to_ascii_lowercase().as_str() {
        "dst" => Ok(write_dst(design)),
        "exp" => Ok(write_exp(design)),
        "pes" => Ok(write_pes(design)),
        "jef" => Ok(write_jef(design)),
        "vp3" => Ok(write_vp3(design)),
        "xxx" => Ok(write_xxx(design)),
        "sew" => Ok(write_sew(design)),
        "pcs" | "pcq" | "pcd" => Ok(write_pcs(design)),
        "u01" => Ok(write_u01(design)),
        other => Err(tf("Guardar en .{} no soportado todavía", &[&format!("{:}", other)])),
    }
}

// ---------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;
    use crate::design::sample_design;

    fn roundtrip(ext: &str) {
        let original = sample_design();
        let bytes = write_any(&original, ext).expect("escritura");
        let re = read_any(ext, &bytes).expect("relectura");
        // Comparación: puntadas reales (no saltos) y extremos
        let o: Vec<_> = original.stitches.iter().filter(|s| !s.jump).collect();
        let r: Vec<_> = re.stitches.iter().filter(|s| !s.jump).collect();
        assert_eq!(o.len(), r.len(), "nº de puntadas en {}", ext);
        for (a, b) in o.iter().zip(r.iter()) {
            assert!((a.x - b.x).abs() < 0.25 && (a.y - b.y).abs() < 0.25, "en {}", ext);
        }
        assert_eq!(original.color_indices.len(), re.color_indices.len(), "colores en {}", ext);
    }

    #[test]
    fn roundtrip_dst() {
        roundtrip("dst");
    }
    #[test]
    fn roundtrip_exp() {
        roundtrip("exp");
    }
    #[test]
    fn roundtrip_pes() {
        roundtrip("pes");
    }
    #[test]
    fn roundtrip_jef() {
        roundtrip("jef");
    }
    #[test]
    fn roundtrip_vp3() {
        roundtrip("vp3");
    }
    #[test]
    fn roundtrip_xxx() {
        roundtrip("xxx");
    }
    #[test]
    fn roundtrip_sew() {
        roundtrip("sew");
    }
    #[test]
    fn roundtrip_pcs() {
        roundtrip("pcs");
    }
    #[test]
    fn roundtrip_u01() {
        roundtrip("u01");
    }

    /// JPX guarda las Y hacia abajo y los colores en la cabecera. Se comprueba
    /// que la lectura las niega y que respeta los cambios de color.
    #[test]
    fn lee_jpx_con_y_invertida() {
        let mut data = vec![0u8; 0x60];
        data[0..4].copy_from_slice(&0x60u32.to_le_bytes());
        data[0x20..0x24].copy_from_slice(&2u32.to_le_bytes());
        data[0x3C..0x40].copy_from_slice(&1u32.to_le_bytes());
        data[0x40..0x44].copy_from_slice(&5u32.to_le_bytes());
        // Puntada a (1, 0) mm: dx = 10, dy = 0.
        data.extend_from_slice(&[10, 0]);
        // Cambio de color con salto a (+1, +1) mm (la Y va negada).
        data.extend_from_slice(&[0x80, 0x01, 10, 0xF6]);
        // Puntada a (2, 1) mm.
        data.extend_from_slice(&[10, 0]);
        data.extend_from_slice(&[0x80, 0x10, 0, 0]);

        let d = read_any("jpx", &data).expect("leer jpx");
        let st: Vec<_> = d.stitches.iter().filter(|s| !s.jump).collect();
        assert_eq!(st.len(), 2);
        assert!((st[0].x - 1.0).abs() < 0.01 && st[0].y.abs() < 0.01);
        assert!((st[1].x - 3.0).abs() < 0.01, "segunda puntada x");
        assert!(
            (st[1].y - 1.0).abs() < 0.01,
            "JPX guarda Y hacia abajo y debe negarse"
        );
        assert_eq!(d.color_indices.len(), 2, "dos colores en la cabecera");
        assert_ne!(st[1].color, 0, "la segunda puntada usa el color 2");
    }

    /// Las paradas y los recortes insertados deben llegar a DST y EXP con sus
    /// códigos de referencia, no quedarse solo en el editor.
    #[test]
    fn funciones_se_codifican_en_dst_y_exp() {
        use crate::design::StitchFunction;
        let mut d = Design::default();
        d.color_indices.push(0);
        d.stitches.push(Stitch {
            x: 0.0,
            y: 0.0,
            color: 0,
            jump: false,
        });
        d.push_function(StitchFunction::Stop);
        d.push_function(StitchFunction::Trim);
        crate::design::recompute_stats(&mut d);

        let exp = write_exp(&d);
        assert!(
            exp.windows(4).any(|w| w == [0x80, 0x01, 0x00, 0x00]),
            "parada EXP; bytes: {:02X?}",
            exp
        );
        assert!(
            exp.windows(4).any(|w| w == [0x80, 0x80, 0x07, 0x00]),
            "recorte EXP; bytes: {:02X?}",
            exp
        );

        let dst = write_dst(&d);
        assert!(
            dst[512..].chunks_exact(3).any(|r| r[2] == 0xC3),
            "la parada DST se codifica como cambio de color"
        );
        let trims = dst[512..]
            .chunks_exact(3)
            .filter(|r| r[2] & 0x83 == 0x83 && r[2] != 0xF3)
            .count();
        assert!(trims >= 3, "el recorte DST usa tres saltos en zigzag");
    }

    /// Los bytes deben coincidir con la referencia de pyembroidery: DST y EXP
    /// guardan Y hacia arriba; PEC/PES hacia abajo. Así la Caydo no cose
    /// espejado y los tres formatos representan el mismo dibujo.
    #[test]
    fn caydo_usa_la_orientacion_de_la_referencia() {
        let mut d = Design::default();
        d.name = "ori".into();
        d.color_indices.push(0);
        d.stitches.push(Stitch {
            x: 0.0,
            y: 0.0,
            color: 0,
            jump: false,
        });
        d.stitches.push(Stitch {
            x: 0.0,
            y: 10.0,
            color: 0,
            jump: false,
        });
        crate::design::recompute_stats(&mut d);

        let exp = write_exp(&d);
        // (0,0) y luego dy = +100: el EXP guarda Y hacia arriba, como el modelo.
        assert_eq!(
            &exp[..4],
            &[0x00, 0x00, 0x00, 0x64],
            "EXP: 10 mm hacia arriba deben ser +100; bytes: {:02X?}",
            exp
        );
        assert!(
            exp.len() == 4,
            "EXP debe terminar en EOF, sin registro de fin"
        );

        let pes = write_pes(&d);
        // 22 (cabecera PES) + 512 (PEC) + 16 (bloque) = 550.
        assert_eq!(
            &pes[550..555],
            &[0x00, 0x00, 0x00, 0x8F, 0x9C],
            "PES: 10 mm hacia arriba deben ser -100"
        );

        let dst = write_dst(&d);
        // Cabecera de 512 B; (0,0) y luego dy = +100 en ternario.
        assert_eq!(
            &dst[512 + 3..512 + 6],
            &[0x90, 0x20, 0x23],
            "DST: 10 mm hacia arriba deben ser +100; bytes: {:02X?}",
            dst
        );
    }

    /// El resto de formatos escribibles debe guardar el mismo dibujo con Y
    /// hacia arriba. Se comprueban los bytes del segundo punto (10 mm arriba),
    /// no solo la ida y vuelta, que sería consistente incluso espejada.
    #[test]
    fn orientacion_formatos_restantes() {
        let mut d = Design::default();
        d.name = "ori".into();
        d.color_indices.push(0);
        for y in [0.0, 10.0] {
            d.stitches.push(Stitch {
                x: 0.0,
                y,
                color: 0,
                jump: false,
            });
        }
        crate::design::recompute_stats(&mut d);

        // JEF: cabecera 116 + 4 por color; (0,0) y luego dy = +100.
        let jef = write_any(&d, "jef").expect("jef");
        assert_eq!(&jef[120..124], &[0x00, 0x00, 0x00, 0x64], "JEF");
        // XXX: cuerpo tras la cabecera de 252 B + 4 B de longitud.
        let xxx = write_any(&d, "xxx").expect("xxx");
        assert_eq!(&xxx[256..260], &[0x00, 0x00, 0x00, 0x64], "XXX");
        assert_eq!(
            u16::from_le_bytes([xxx[51], xxx[52]]),
            100,
            "XXX: último Y en la cabecera"
        );
        // SEW: datos desde 0x1D78.
        let sew = write_any(&d, "sew").expect("sew");
        assert_eq!(
            &sew[0x1D78..0x1D7C],
            &[0x00, 0x00, 0x00, 0x64],
            "SEW"
        );
        // PCS: cabecera 10 B (1+1+2+4+2) y registros de 9 B a 1/6 mm.
        let pcs = write_any(&d, "pcs").expect("pcs");
        assert_eq!(
            &pcs[19..28],
            &[0x00, 0x00, 0x00, 0x00, 0x00, 0x3C, 0x00, 0x00, 0x00],
            "PCS"
        );
        // U01: cuerpo desde 0x100; el bit 0x40 marca Y negativa.
        let u01 = write_any(&d, "u01").expect("u01");
        assert_eq!(
            &u01[0x100..0x106],
            &[0xE0, 0x00, 0x00, 0xA0, 0x64, 0x00],
            "U01"
        );
        // VP3: centro Y del bloque de diseño, en 0.01 mm y con signo.
        let vp3 = write_any(&d, "vp3").expect("vp3");
        let name_len = "Produced by     Software Ltd".chars().count();
        let center_y_at = 6 + 2 + name_len * 2 + 34 + 3 + 4 + 4;
        assert_eq!(
            be32(&vp3, center_y_at).map(|v| v as i32),
            Some(500),
            "VP3: centro Y"
        );

        // Y los lectores devuelven +10 mm, no -10 mm.
        for ext in ["jef", "xxx", "sew", "pcs", "u01", "vp3"] {
            let bytes = write_any(&d, ext).expect("escritura");
            let re = read_any(ext, &bytes).expect("relectura");
            assert!(
                (re.stats.min_y - 0.0).abs() < 0.2 && (re.stats.max_y - 10.0).abs() < 0.2,
                "{ext}: Y [{}, {}] no coincide con [0, 10]",
                re.stats.min_y,
                re.stats.max_y
            );
        }
    }

    /// SHV solo se lee; el archivo guarda Y hacia abajo, así que un dy de -100
    /// debe llegar al modelo como +10 mm.
    #[test]
    fn shv_invierte_la_y_del_archivo() {
        let mut data = vec![0u8; 0x60];
        data[0x56] = 1; // longitud del nombre
        data[0x57] = b'X';
        data[0x58] = 2; // ancho
        data[0x59] = 2; // alto
        let mut pos = 0x5A;
        // Vista previa: 4 B de cabecera + ceil(alto/2)*ancho.
        pos += 4 + 1 * 2;
        data.resize(pos + 1 + 18 + 4, 0);
        data[pos] = 0; // sin colores
        pos += 1 + 18;
        data[pos..pos + 4].copy_from_slice(&[0x00, 0x00, 0x00, 0x9C]); // dy = -100
        let re = read_shv(&data).expect("SHV mínimo");
        assert!(
            (re.stats.max_y - 10.0).abs() < 0.2,
            "SHV: max_y = {}",
            re.stats.max_y
        );
    }

    /// Ida y vuelta de los tres formatos de la Caydo: un diseño que sube en Y
    /// no puede salir espejado al guardarlo y volver a abrirlo.
    #[test]
    fn orientacion_caydo_ida_y_vuelta() {
        let mut d = Design::default();
        d.name = "orientacion".into();
        d.color_indices.push(0);
        for (x, y) in [(0.0, 0.0), (10.0, 0.0), (10.0, 20.0)] {
            d.stitches.push(Stitch {
                x,
                y,
                color: 0,
                jump: false,
            });
        }
        crate::design::recompute_stats(&mut d);
        for ext in ["dst", "exp", "pes"] {
            let bytes = write_any(&d, ext).expect("escritura");
            let re = read_any(ext, &bytes).expect("relectura");
            assert!(
                (re.stats.min_y - 0.0).abs() < 0.2 && (re.stats.max_y - 20.0).abs() < 0.2,
                "{ext}: Y [{}, {}] no coincide con [0, 20]",
                re.stats.min_y,
                re.stats.max_y
            );
        }
    }

    #[test]
    fn sew_salta_tramos_largos_sin_perder_puntadas() {
        let mut d = Design::default();
        d.color_indices.push(0);
        d.stitches.push(Stitch { x: 0.0, y: 0.0, color: 0, jump: false });
        d.stitches.push(Stitch { x: 50.0, y: 0.0, color: 0, jump: true });
        d.stitches.push(Stitch { x: 50.0, y: 40.0, color: 0, jump: false });
        let bytes = write_sew(&d);
        let re = read_sew(&bytes).expect("sew");
        let o: Vec<_> = d.stitches.iter().filter(|s| !s.jump).collect();
        let r: Vec<_> = re.stitches.iter().filter(|s| !s.jump).collect();
        assert_eq!(o.len(), r.len());
        assert!((r[1].x - 50.0).abs() < 0.2 && (r[1].y - 40.0).abs() < 0.2);
    }

    // ---- test de HUS: se construye a mano un archivo con flujos comprimidos

    /// Empaqueta una lista de bits (MSB primero) en bytes.
    fn pack_bits(bits: &[u32]) -> Vec<u8> {
        let mut out = Vec::new();
        for chunk in bits.chunks(8) {
            let mut b = 0u8;
            for (i, v) in chunk.iter().enumerate() {
                b |= (v << (7 - i)) as u8;
            }
            out.push(b);
        }
        out
    }

    /// Flujo comprimido con 2 símbolos de longitud 1 (tokens: bit=0 → literal
    /// 0x80, bit=1 → literal 0x81) y `tokens.len()` elementos.
    fn hus_command_stream(tokens: &[u32]) -> Vec<u8> {
        let mut bits: Vec<u32> = Vec::new();
        let push = |bits: &mut Vec<u32>, v: u32, n: u32| {
            for i in (0..n).rev() {
                bits.push((v >> i) & 1);
            }
        };
        push(&mut bits, tokens.len() as u32, 16); // elementos del bloque
        // huffman de longitudes: count=4; longitudes 4, 4, 1, salto(0), 1
        push(&mut bits, 4, 5);
        push(&mut bits, 7, 3); push(&mut bits, 1, 1); push(&mut bits, 0, 1); // 4 = escape
        push(&mut bits, 7, 3); push(&mut bits, 1, 1); push(&mut bits, 0, 1);
        push(&mut bits, 1, 3); // 1
        push(&mut bits, 0, 2); // en índice 3: pop(2)=0
        push(&mut bits, 1, 3);
        // huffman de caracteres: count=130
        push(&mut bits, 130, 9);
        // saltar 128 símbolos: código '0' → skip 20 + pop(9)=108
        push(&mut bits, 0, 1);
        push(&mut bits, 108, 9);
        push(&mut bits, 1, 1); // símbolo 128: longitud 1
        push(&mut bits, 1, 1); // símbolo 129: longitud 1
        // huffman de distancias: count=0, default=0
        push(&mut bits, 0, 5);
        push(&mut bits, 0, 5);
        // tokens: 1 bit cada uno
        for t in tokens {
            push(&mut bits, *t, 1);
        }
        pack_bits(&bits)
    }

    /// Flujo de valores constantes (delta 0): cabecera con huffman por defecto.
    fn hus_zero_stream(n: usize) -> Vec<u8> {
        let mut bits: Vec<u32> = Vec::new();
        let push = |bits: &mut Vec<u32>, v: u32, n: u32| {
            for i in (0..n).rev() {
                bits.push((v >> i) & 1);
            }
        };
        push(&mut bits, n as u32, 16); // elementos del bloque
        push(&mut bits, 0, 5); // count=0 → default
        push(&mut bits, 0, 9); // carácter por defecto 0
        push(&mut bits, 0, 5); // distancia: count=0
        push(&mut bits, 0, 5); // distancia: default=0
        // Los tokens no consumen bits: el bucle solo sigue mientras queden
        // bytes, así que hace falta relleno para las n+1 iteraciones.
        for _ in 0..8 {
            push(&mut bits, 0, 8);
        }
        pack_bits(&bits)
    }

    #[test]
    fn hus_expand_flujos() {
        // El descompresor decodifica el flujo de comandos construido a mano
        // y produce exactamente 12 + 1 bytes (el último por el límite).
        let commands = hus_command_stream(&[0u32; 12]);
        let out = hus_expand(&commands, Some(12));
        assert_eq!(out[..12], [0x80u8; 12]);
        let xs = hus_zero_stream(12);
        assert!(hus_expand(&xs, Some(12)).iter().all(|&b| b == 0));
    }

    #[test]
    fn generar_archivos_disco() {
        // Genera archivos de ejemplo reales para probarlos en la app.
        let dir = std::env::temp_dir().join("opencode");
        let _ = std::fs::create_dir_all(&dir);
        let original = sample_design();
        for ext in ["vp3", "xxx"] {
            let bytes = write_any(&original, ext).expect("escritura");
            std::fs::write(dir.join(format!("ejemplo.{}", ext)), &bytes).expect("disco");
        }
    }

    #[test]
    fn read_hus_minimo() {
        const N: usize = 12;
        let commands = hus_command_stream(&[0u32; N]); // 0x80 = puntada
        let xs = hus_zero_stream(N);
        let ys = hus_zero_stream(N);
        let cmd_off = 44u32; // cabecera (42) + 1 hilo (2 bytes)
        let x_off = cmd_off + commands.len() as u32;
        let y_off = x_off + xs.len() as u32;
        let mut f = Vec::new();
        f.extend_from_slice(&0u32.to_le_bytes()); // magic (sin comprobar)
        f.extend_from_slice(&(N as u32).to_le_bytes());
        f.extend_from_slice(&1u32.to_le_bytes()); // 1 color
        f.extend_from_slice(&[0u8; 8]); // límites
        f.extend_from_slice(&cmd_off.to_le_bytes());
        f.extend_from_slice(&x_off.to_le_bytes());
        f.extend_from_slice(&y_off.to_le_bytes());
        f.extend_from_slice(b"PRUEBA00"); // etiqueta
        f.extend_from_slice(&0u16.to_le_bytes());
        f.extend_from_slice(&0u16.to_le_bytes()); // hilo 0 (negro) de la paleta HUS
        f.extend_from_slice(&commands);
        f.extend_from_slice(&xs);
        f.extend_from_slice(&ys);

        let d = read_any("hus", &f).expect("lectura HUS");
        assert_eq!(d.stitches.iter().filter(|s| !s.jump).count(), N);
        assert_eq!(d.color_indices, vec![6]); // negro HUS → negro de nuestra paleta
    }
}
