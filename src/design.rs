// SPDX-License-Identifier: GPL-3.0-or-later
//! Modelo de diseño de bordado y parser Tajima DST.
//!
//! Formato DST: cabecera ASCII de 512 bytes + registros de 3 bytes.
//! Codificación ternaria por eje con pesos ±1, ±3, ±9, ±27, ±81 (unidades de 0.1 mm).
//! Códigos de control (byte 3): 0x03 puntada, 0x83 salto, 0xC3 cambio de color,
//! 0xF3 fin. Algunos archivos terminan con 0x1A adicional.

use ab_glyph::{Font, FontRef, GlyphId, OutlineCurve, Point};

use crate::fonts;
use crate::i18n::{t, tf};

/// Número de fuentes disponibles: las tres incrustadas (Noto Sans / Noto Serif,
/// licencia OFL) más las tipografías TTF/OTF del sistema.
pub fn font_count() -> usize {
    fonts::count()
}

/// Nombre legible de una fuente (índice fuera de rango → la primera).
pub fn font_name(idx: usize) -> &'static str {
    fonts::name(idx)
}

fn font_bytes(idx: usize) -> Option<std::sync::Arc<Vec<u8>>> {
    fonts::bytes(idx)
}

/// Paleta de hilos por defecto del sector (16 colores).
pub const DEFAULT_PALETTE: &[[u8; 3]] = &[
    [0x00, 0xA6, 0x51], // 1 verde
    [0x00, 0x66, 0xB3], // 2 azul
    [0xED, 0x1C, 0x24], // 3 rojo
    [0xFF, 0xF2, 0x00], // 4 amarillo
    [0x00, 0xAE, 0xEF], // 5 cian
    [0x39, 0xB5, 0x49], // 6 verde claro
    [0x1A, 0x1A, 0x1A], // 7 negro
    [0xFF, 0xFF, 0xFF], // 8 blanco
    [0x1C, 0x45, 0x87], // 9 azul marino
    [0x92, 0x2B, 0x21], // 10 rojo oscuro
    [0xF7, 0x94, 0x1D], // 11 naranja
    [0x75, 0x4C, 0x24], // 12 marrón
    [0xF5, 0xA9, 0xC4], // 13 rosa
    [0x9E, 0x1B, 0x32], // 14 granate
    [0x7F, 0x7F, 0x7F], // 15 gris
    [0xBF, 0x8F, 0x30], // 16 dorado
];

/// Nombres de los motivos de relleno (índice 0-11).
pub const FILL_PATTERN_NAMES: [&str; 12] = [
    "Paralelo",
    "Cruzado",
    "Diagonal 45°",
    "Líneas dobles",
    "Zigzag",
    "Ondas",
    "Puntos",
    "Tramos",
    "Escalera",
    "Doble onda",
    "Triple diagonal",
    "Espiga",
];

/// Nombres de los motivos de contorno (índice 0-11).
pub const OUTLINE_PATTERN_NAMES: [&str; 12] = [
    "Corrida",
    "Triple",
    "Ida-vuelta (bean 2x)",
    "Zigzag",
    "Satén",
    "Bean 3x",
    "Punteado",
    "Cadena",
    "Líneas dobles",
    "Onda",
    "Bean 4x",
    "Trenza",
];

/// Marcos disponibles para los monogramas.
pub const MONOGRAM_FRAME_NAMES: [&str; 5] = [
    "Círculo",
    "Óvalo",
    "Escudo",
    "Rombo",
    "Rectángulo",
];

/// Puntada absoluta en milímetros (Y hacia arriba, como el bastidor).
#[derive(Clone, Copy, Debug)]
pub struct Stitch {
    pub x: f32,
    pub y: f32,
    pub color: usize,
    pub jump: bool,
}

/// Estadísticas del diseño cargado.
#[derive(Clone, Copy, Debug, Default)]
pub struct DesignStats {
    pub stitch_count: usize,
    pub jump_count: usize,
    pub color_changes: usize,
    pub min_x: f32,
    pub max_x: f32,
    pub min_y: f32,
    pub max_y: f32,
}

impl DesignStats {
    pub fn width_mm(&self) -> f32 {
        (self.max_x - self.min_x).abs()
    }
    pub fn height_mm(&self) -> f32 {
        (self.max_y - self.min_y).abs()
    }
}

/// Recalcula las estadísticas tras modificar las puntadas (limpieza, etc.).
pub fn recompute_stats(design: &mut Design) {
    let mut s = DesignStats::default();
    for st in &design.stitches {
        if st.jump {
            s.jump_count += 1;
        } else {
            s.stitch_count += 1;
            s.min_x = s.min_x.min(st.x);
            s.max_x = s.max_x.max(st.x);
            s.min_y = s.min_y.min(st.y);
            s.max_y = s.max_y.max(st.y);
        }
    }
    if s.stitch_count > 0 {
        let changes = design
            .stitches
            .iter()
            .filter(|st| !st.jump)
            .map(|st| st.color)
            .fold((None, 0usize), |(prev, n), c| {
                if prev.is_some() && prev != Some(c) {
                    (Some(c), n + 1)
                } else {
                    (Some(c), n)
                }
            })
            .1;
        s.color_changes = changes;
    }
    design.stats = s;
}

/// Función de máquina insertada en la secuencia (no es una puntada).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StitchFunction {
    /// Parada de máquina (cambio de hilo o pausa para girar la prenda).
    Stop,
    /// Recorte de hilo.
    Trim,
}

impl StitchFunction {
    pub fn label(self) -> &'static str {
        match self {
            StitchFunction::Stop => t("Parada"),
            StitchFunction::Trim => t("Recorte"),
        }
    }
}

/// Marca de función: se ejecuta justo antes de la puntada `index`
/// (`stitches.len()` = al final de la secuencia).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct FunctionMark {
    pub index: usize,
    pub kind: StitchFunction,
}

/// Un diseño completo.
#[derive(Clone, Debug, Default)]
pub struct Design {
    pub name: String,
    /// Hilos usados: índices sobre `DEFAULT_PALETTE` (o asignados en orden).
    pub color_indices: Vec<usize>,
    pub stitches: Vec<Stitch>,
    pub stats: DesignStats,
    /// Paradas y recortes insertados por el usuario, en orden de costura.
    pub functions: Vec<FunctionMark>,
}

impl Design {
    /// Marca una parada o un recorte al final de la secuencia.
    pub fn push_function(&mut self, kind: StitchFunction) -> FunctionMark {
        let mark = FunctionMark {
            index: self.stitches.len(),
            kind,
        };
        self.functions.push(mark);
        mark
    }

    /// Quita la última función insertada. Devuelve qué se quitó.
    pub fn pop_function(&mut self) -> Option<FunctionMark> {
        self.functions.pop()
    }

    /// Inserta una función en el índice pedido y deja la lista ordenada.
    pub fn insert_function(&mut self, mark: FunctionMark) {
        self.functions.push(mark);
        self.functions.sort_by_key(|f| f.index);
    }

    /// Sustituye la última función; si no hay ninguna, la inserta.
    pub fn replace_last_function(&mut self, mark: FunctionMark) -> bool {
        match self.functions.last_mut() {
            Some(last) => {
                *last = mark;
                self.functions.sort_by_key(|f| f.index);
                true
            }
            None => {
                self.insert_function(mark);
                false
            }
        }
    }

    /// Recorta los índices tras regenerar puntadas para que sigan siendo válidos.
    pub fn clamp_functions(&mut self) {
        let n = self.stitches.len();
        self.functions.retain(|f| f.index <= n);
    }
}

/// Decodifica el desplazamiento X de un registro (unidades de 0.1 mm).
#[inline]
fn decode_dx(b0: u8, b1: u8, b2: u8) -> i16 {
    let mut x: i16 = 0;
    if b0 & 0x01 != 0 { x += 1; }
    if b0 & 0x02 != 0 { x -= 1; }
    if b0 & 0x04 != 0 { x += 9; }
    if b0 & 0x08 != 0 { x -= 9; }
    if b1 & 0x01 != 0 { x += 3; }
    if b1 & 0x02 != 0 { x -= 3; }
    if b1 & 0x04 != 0 { x += 27; }
    if b1 & 0x08 != 0 { x -= 27; }
    if b2 & 0x04 != 0 { x += 81; }
    if b2 & 0x08 != 0 { x -= 81; }
    x
}

/// Decodifica el desplazamiento Y de un registro (unidades de 0.1 mm, eje invertido).
#[inline]
fn decode_dy(b0: u8, b1: u8, b2: u8) -> i16 {
    let mut y: i16 = 0;
    if b0 & 0x80 != 0 { y += 1; }
    if b0 & 0x40 != 0 { y -= 1; }
    if b0 & 0x20 != 0 { y += 9; }
    if b0 & 0x10 != 0 { y -= 9; }
    if b1 & 0x80 != 0 { y += 3; }
    if b1 & 0x40 != 0 { y -= 3; }
    if b1 & 0x20 != 0 { y += 27; }
    if b1 & 0x10 != 0 { y -= 27; }
    if b2 & 0x20 != 0 { y += 81; }
    if b2 & 0x10 != 0 { y -= 81; }
    y
}

/// Extrae la etiqueta `LA:` de la cabecera si existe.
fn header_label(data: &[u8]) -> Option<String> {
    let head = data.get(..512)?;
    let text = std::str::from_utf8(head).ok()?;
    for line in text.split('\r') {
        if let Some(rest) = line.strip_prefix("LA:") {
            return Some(rest.trim_end().trim().to_string());
        }
    }
    None
}

/// Parsea un archivo DST completo.
pub fn parse_dst(data: &[u8]) -> Result<Design, String> {
    if data.len() < 512 + 3 {
        return Err(t("Archivo demasiado corto para ser DST").into());
    }
    let name = header_label(data).unwrap_or_else(|| t("Diseño").to_string());

    let mut design = Design {
        name,
        ..Default::default()
    };
    design.color_indices.push(0); // primer color

    let mut x = 0.0f32;
    let mut y = 0.0f32;

    let body = &data[512..];
    let mut i = 0usize;
    while i + 2 < body.len() {
        let b0 = body[i];
        let b1 = body[i + 1];
        let b2 = body[i + 2];
        i += 3;

        // Fin del diseño: 00 00 F3
        if b2 & 0xF3 == 0xF3 {
            break;
        }

        let dx = decode_dx(b0, b1, b2) as f32 / 10.0;
        let dy = decode_dy(b0, b1, b2) as f32 / 10.0;

        // Cambio de color (bits 7 y 6) antes que salto (bit 7): 0xC3 & 0xC3
        if b2 & 0xC3 == 0xC3 {
            design.stats.color_changes += 1;
            let next = design.color_indices.len().min(DEFAULT_PALETTE.len() - 1);
            design.color_indices.push(next);
            continue;
        }

        let jump = b2 & 0x83 == 0x83;

        x += dx;
        y += dy;

        let color = design.color_indices.len() - 1;
        design.stitches.push(Stitch { x, y, color, jump });
        if jump {
            design.stats.jump_count += 1;
        } else {
            design.stats.stitch_count += 1;
            design.stats.min_x = design.stats.min_x.min(x);
            design.stats.max_x = design.stats.max_x.max(x);
            design.stats.min_y = design.stats.min_y.min(y);
            design.stats.max_y = design.stats.max_y.max(y);
        }
    }

    if design.stitches.is_empty() {
        return Err(t("El archivo no contiene puntadas").into());
    }
    Ok(design)
}

/// Genera un diseño de ejemplo (flor punteada) para probar el visor sin archivos.
pub fn sample_design() -> Design {
    let mut design = Design {
        name: t("Ejemplo (generado)").into(),
        ..Default::default()
    };
    design.color_indices.push(0);
    design.color_indices.push(2);
    design.color_indices.push(1);

    let push = |design: &mut Design, x: f32, y: f32, color: usize, jump: bool| {
        design.stitches.push(Stitch { x, y, color, jump });
        if jump {
            design.stats.jump_count += 1;
        } else {
            design.stats.stitch_count += 1;
            design.stats.min_x = design.stats.min_x.min(x);
            design.stats.max_x = design.stats.max_x.max(x);
            design.stats.min_y = design.stats.min_y.min(y);
            design.stats.max_y = design.stats.max_y.max(y);
        }
    };

    // Pétalos (satén recto radial, color 0)
    for petal in 0..8 {
        let ang = petal as f32 * std::f32::consts::TAU / 8.0;
        for t in 0..120 {
            let r = 5.0 + (t % 30) as f32 * 0.25;
            let px = ang.cos() * r;
            let py = ang.sin() * r;
            push(&mut design, px, py, 0, false);
        }
        push(&mut design, 0.0, 0.0, 0, true);
    }
    // Centro (espiral, color 1)
    let mut r = 1.0f32;
    for t in 0..400 {
        let ang = t as f32 * 0.35;
        r += 0.012;
        push(
            &mut design,
            ang.cos() * r,
            ang.sin() * r,
            1,
            false,
        );
    }
    // Contorno (color 2)
    for t in 0..360 {
        let ang = t as f32 * std::f32::consts::TAU / 360.0;
        push(&mut design, ang.cos() * 35.0, ang.sin() * 35.0, 2, false);
    }

    design
}

// ======================================================================
// Modelo de objetos editable (digitalización con herramientas)
// ======================================================================

/// Clase de objeto de bordado creado con las herramientas de la paleta.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ObjKind {
    Run,       // puntada corrida (trazo abierto)
    TripleRun, // puntada triple (3 pasadas sobre el mismo trazo)
    Bean,      // bean 3x: cada tramo se cose ida-vuelta-ida
    Satin,     // línea satén: eje + ancho fijo (zigzag perpendicular)
    InputA,    // columna satén de dos bordes (puntos alternos A/B)
    InputB,    // columna con bordes suavizados (Catmull-Rom)
    InputC,    // columna curva + subcapa central de corrida
    Fill,      // forma cerrada: contorno corrido + relleno en líneas
    Lettering, // texto con fuente de puntadas
    Fringe,    // flecos (faux chenille): satén anclado por un borde
}

impl ObjKind {
    /// Nombre corto del tipo de puntada (para selectores).
    pub fn label(self) -> &'static str {
        match self {
            ObjKind::Run => t("Puntada corrida"),
            ObjKind::TripleRun => t("Puntada triple"),
            ObjKind::Bean => t("Puntada bean (3x)"),
            ObjKind::Satin => t("Línea satén"),
            ObjKind::InputA => t("Entrada A (columna satén)"),
            ObjKind::InputB => t("Entrada B (columna curva)"),
            ObjKind::InputC => t("Entrada C (curva + subcapa)"),
            ObjKind::Fill => t("Relleno"),
            ObjKind::Lettering => t("Lettering"),
            ObjKind::Fringe => t("Flecos (fringe)"),
        }
    }
}

/// Tratamiento de las esquinas al unir dos tramos de una corrida.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Join {
    /// Arco redondeado en la esquina.
    Round,
    /// Esquina viva (se conserva el vértice).
    Miter,
    /// Chaflán recto entre los dos tramos.
    Bevel,
}

impl Join {
    pub fn label(self) -> &'static str {
        match self {
            Join::Round => t("Redondeada"),
            Join::Miter => t("Viva"),
            Join::Bevel => t("Chaflán"),
        }
    }
}

/// Efecto decorativo del menú Efectos. Cambia cómo se cose el objeto sin
/// tocar su geometría editable: bordes, rellenos y columnas se siguen
/// editando igual y el efecto solo actúa al compilar.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Effect {
    /// Sin efecto: puntada normal.
    #[default]
    None,
    /// Borde en peine: pasadas alternas largas y cortas sobre el contorno.
    EStitch,
    /// Relleno de espina de pez con tramos largos y cortos escalonados.
    Florentine,
    /// Borde irregular: el contorno ondula con ruido determinista.
    Irregular,
    /// Satén líquido: el ancho de la columna respira a lo largo del trazo.
    Liquid,
    /// División flexible: las pasadas se cortan en bloques escalonados.
    FlexDivision,
    /// Aplique: línea de colocación, hilván en zigzag y borde satén para coser
    /// una pieza de tela sobre otra.
    Applique,
    /// Punto de cruz: rejilla de aspas (X) dentro de la forma.
    CrossStitch,
    /// Encaje de hilo libre (FSL): borde satén denso y celosía de barras que se
    /// cose sobre estabilizador hidrosoluble.
    Fsl,
}

impl Effect {
    /// Todos los efectos, en el orden del menú.
    pub const ALL: [Effect; 9] = [
        Effect::None,
        Effect::EStitch,
        Effect::Florentine,
        Effect::Irregular,
        Effect::Liquid,
        Effect::FlexDivision,
        Effect::Applique,
        Effect::CrossStitch,
        Effect::Fsl,
    ];

    /// Nombre corto para menús y propiedades.
    pub fn label(self) -> &'static str {
        match self {
            Effect::None => t("Ninguno"),
            Effect::EStitch => t("E-stitch"),
            Effect::Florentine => t("Florentine"),
            Effect::Irregular => t("Borde irregular"),
            Effect::Liquid => t("Liquid"),
            Effect::FlexDivision => t("División flexible"),
            Effect::Applique => t("Aplique"),
            Effect::CrossStitch => t("Punto de cruz"),
            Effect::Fsl => t("Encaje FSL"),
        }
    }

    /// Explicación de una línea para la interfaz.
    pub fn hint(self) -> &'static str {
        match self {
            Effect::None => t("Puntada normal, sin efectos."),
            Effect::EStitch => t("Borde en peine con pasadas largas y cortas alternas."),
            Effect::Florentine => t("Relleno de espina de pez con tramos escalonados."),
            Effect::Irregular => t("El contorno ondula como un borde hecho a mano."),
            Effect::Liquid => t("El satén cambia de ancho a lo largo del trazo."),
            Effect::FlexDivision => t("Corta las pasadas en bloques para coser rellenos anchos."),
            Effect::Applique => {
                t("Coloca una pieza de tela: línea de guía, hilván en zigzag y borde satén.")
            }
            Effect::CrossStitch => t("Rellena con aspas (X) en rejilla, como el punto de cruz."),
            Effect::Fsl => {
                t("Encaje de hilo libre: borde satén denso y celosía para estabilizador hidrosoluble.")
            }
        }
    }

    /// Intensidad por defecto al activar el efecto.
    /// Factor 0–1 en E-stitch, Florentine y Liquid; mm en Irregular,
    /// División flexible, Aplique, Punto de cruz y Encaje.
    pub fn default_amount(self) -> f32 {
        match self {
            Effect::None => 0.0,
            Effect::EStitch => 0.45,
            Effect::Florentine => 0.30,
            Effect::Irregular => 0.8,
            Effect::Liquid => 0.45,
            Effect::FlexDivision => 12.0,
            Effect::Applique => 3.5,
            Effect::CrossStitch => 2.5,
            Effect::Fsl => 4.0,
        }
    }

    /// Rango válido de la intensidad.
    pub fn amount_range(self) -> std::ops::RangeInclusive<f32> {
        match self {
            Effect::None => 0.0..=1.0,
            Effect::Irregular => 0.1..=3.0,
            Effect::FlexDivision => 3.0..=40.0,
            Effect::Applique => 1.0..=8.0,
            Effect::CrossStitch => 1.2..=6.0,
            Effect::Fsl => 1.5..=10.0,
            _ => 0.05..=0.9,
        }
    }

    /// Sufijo de la intensidad en la interfaz.
    pub fn amount_suffix(self) -> &'static str {
        match self {
            Effect::None => "",
            Effect::Irregular
            | Effect::FlexDivision
            | Effect::Applique
            | Effect::CrossStitch
            | Effect::Fsl => " mm",
            _ => "",
        }
    }

    /// Efectos que convierten el relleno en otra construcción (no se les aplica
    /// el tatami normal).
    pub fn overrides_fill(self) -> bool {
        matches!(
            self,
            Effect::Applique | Effect::CrossStitch | Effect::Fsl
        )
    }
}

/// Lado hacia el que salen los flecos respecto a la dirección de la línea de
/// anclaje (izquierda o derecha del recorrido).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum FringeSide {
    Left,
    #[default]
    Right,
}

impl FringeSide {
    pub fn label(self) -> &'static str {
        match self {
            FringeSide::Left => t("Izquierda"),
            FringeSide::Right => t("Derecha"),
        }
    }

    pub fn flipped(self) -> Self {
        match self {
            FringeSide::Left => FringeSide::Right,
            FringeSide::Right => FringeSide::Left,
        }
    }
}

/// Acabado de los flecos. No cambia las puntadas: solo la previsualización y
/// las instrucciones de producción.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum FringeStyle {
    /// Puntas abiertas: se corta la bobina y se ahueca el hilo superior.
    #[default]
    Cut,
    /// Bucles: no se corta; el hilo superior forma lazadas.
    Loop,
}

impl FringeStyle {
    pub fn label(self) -> &'static str {
        match self {
            FringeStyle::Cut => t("Cortado (puntas abiertas)"),
            FringeStyle::Loop => t("Bucle (lazadas)"),
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            FringeStyle::Cut => {
                t("Cortar la bobina por detrás en cada fila y ahuecar el hilo superior.")
            }
            FringeStyle::Loop => {
                t("Sin cortar: el hilo superior queda en bucles (faux chenille en lazadas).")
            }
        }
    }
}

/// Parámetros del objeto Flecos (faux chenille). La geometría editable es la
/// línea de anclaje; el satén se genera hacia `side` con `length` de ancho y
/// se fija con una corrida sobre el borde anclado.
#[derive(Clone, PartialEq, Debug)]
pub struct FringeParams {
    /// Largo del fleco = ancho del satén (mm).
    pub length: f32,
    /// Separación entre puntadas del satén (mm).
    pub density: f32,
    /// Filas paralelas de flecos (1–6).
    pub rows: usize,
    /// Desplazamiento de cada fila nueva hacia el lado del fleco (mm).
    pub row_spacing: f32,
    /// Largo de la puntada corrida de anclaje (mm).
    pub anchor_stitch: f32,
    /// Pasadas de anclaje (1–3). Dos = ida y vuelta.
    pub anchor_passes: usize,
    /// Acabado: cortado o bucle.
    pub style: FringeStyle,
    /// Variación aleatoria del largo de cada puntada (0–30 %).
    pub random_length: f32,
    /// Lado hacia el que sale el fleco.
    pub side: FringeSide,
}

impl Default for FringeParams {
    fn default() -> Self {
        FringeParams {
            length: 8.0,
            density: 0.4,
            rows: 1,
            row_spacing: 1.75,
            anchor_stitch: 1.5,
            anchor_passes: 2,
            style: FringeStyle::Cut,
            random_length: 0.0,
            side: FringeSide::Right,
        }
    }
}

impl FringeParams {
    /// Largo efectivo: recortado al máximo de puntada de la máquina.
    pub fn effective_length(&self) -> f32 {
        self.length.clamp(3.0, crate::machine::MAX_STITCH_MM)
    }

    /// ¿El parámetro pedido supera el máximo de la máquina?
    pub fn length_over_limit(&self) -> bool {
        self.length > crate::machine::MAX_STITCH_MM + 1e-4
    }

    /// Normaliza los valores a rangos seguros (se llama al compilar y al
    /// convertir un satén ancho en flecos).
    pub fn clamp(&mut self) {
        self.length = self.effective_length();
        self.density = self.density.clamp(0.15, 1.2);
        self.rows = self.rows.clamp(1, 6);
        self.row_spacing = self.row_spacing.clamp(1.5, 2.0);
        self.anchor_stitch = self.anchor_stitch.clamp(0.5, 4.0);
        self.anchor_passes = self.anchor_passes.clamp(1, 3);
        self.random_length = self.random_length.clamp(0.0, 30.0);
    }

    /// Texto de instrucciones de producción para este objeto.
    pub fn production_note(&self, color: usize, object: usize) -> String {
        let acabado = match self.style {
            FringeStyle::Cut => {
                t("cortar por detrás el hilo de bobina en ambos extremos de cada fila de satén (sin cortar el anclaje), retirarlo y ahuecar")
            }
            FringeStyle::Loop => {
                t("no cortar: dejar los bucles y rematar el hilo superior por detrás")
            }
        };
        tf("Objeto {} (color {}) es FLECO: tras bordar, {}. \
             Recomendable usar hilo soluble en agua en la bobina para esta capa.", &[&format!("{:}", object + 1), &format!("{:}", color + 1), &format!("{acabado:}")])
    }
}

/// Nodo editable de la línea base de un texto curvado. Los tiradores son
/// absolutos, igual que en los objetos Bézier normales: `h_in` es el tirador
/// de entrada y `h_out` el de salida.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct WarpNode {
    pub p: (f32, f32),
    pub h_in: (f32, f32),
    pub h_out: (f32, f32),
}

impl WarpNode {
    /// Nodo suave: los tiradores salen en la dirección `tangent`, a `len` mm.
    pub fn smooth(p: (f32, f32), tangent: (f32, f32), len: f32) -> Self {
        let n = tangent.0.hypot(tangent.1);
        let (tx, ty) = if n > 1e-5 {
            (tangent.0 / n, tangent.1 / n)
        } else {
            (1.0, 0.0)
        };
        let d = len.max(0.1);
        WarpNode {
            p,
            h_in: (p.0 - tx * d, p.1 - ty * d),
            h_out: (p.0 + tx * d, p.1 + ty * d),
        }
    }
}

/// Objeto de bordado editable sobre el lienzo.
#[derive(Clone, PartialEq, Debug)]
pub struct EmbObject {
    pub kind: ObjKind,
    /// Puntos de control en mm (Y hacia arriba). Su interpretación depende
    /// del tipo: trazo, eje, vértices de polígono, dos bordes alternados…
    pub points: Vec<(f32, f32)>,
    /// Tiradores Bézier por nodo en mm absolutos: `(entrada, salida)`. Van
    /// paralelos a `points`; un tirador sobre el propio nodo deja el tramo
    /// recto. Usar `insert_point`/`remove_point`/`reverse_points` para no
    /// desalinearlos.
    pub handles: Vec<((f32, f32), (f32, f32))>,
    /// Envolvente de lettering: polilínea de la línea base en mm. Vacía = texto
    /// recto normal. El compilador coloca cada glifo a lo largo de esta ruta.
    pub envelope: Vec<(f32, f32)>,
    /// Nodos Bézier editables de la línea base. Si hay dos o más, mandan sobre
    /// `envelope`, que queda como caché de la curva muestreada.
    pub env_nodes: Vec<WarpNode>,
    /// Amplitud de la onda de la línea base en mm (0 = sin onda).
    pub text_wave: f32,
    /// Longitud de onda en mm.
    pub text_wave_period: f32,
    /// Altura del arco de la línea base en mm (positivo = sube el centro).
    pub text_arch: f32,
    /// Índice del hilo en `DEFAULT_PALETTE`.
    pub color: usize,
    /// Ancho de satén en mm (solo Saten/InputA).
    pub width: f32,
    /// Unión de esquinas de la corrida (solo Run/TripleRun/Bean).
    pub join: Join,
    /// Margen interior del relleno en mm (solo Fill).
    pub margin: f32,
    /// Contornos interiores del relleno (agujeros). Cada uno es un polígono
    /// cerrado en mm; el relleno los deja vacíos y el contorno/underlay los
    /// recorre como contornos propios.
    pub holes: Vec<Vec<(f32, f32)>>,
    /// Subcapa central de corrida en columnas curvas (solo InputC).
    pub sublayer: bool,
    /// Underlay automático: corrida de anclaje bajo relleno/columna.
    pub underlay: bool,
    /// Puntada de base (laydown): rejilla ligera cruzada bajo el relleno,
    /// pensada para telas con pelo o para fijar la tela antes de coser.
    pub laydown: bool,
    /// Omitir la última puntada del objeto al compilar (columnas y rellenos).
    /// Las herramientas «Conservar» y «Omitir» de la paleta lo alternan.
    pub omit_last: bool,
    /// Este relleno es un ojal: ribete satén alrededor de una ranura interior.
    pub buttonhole: bool,
    /// Relleno con lentejuelas simuladas (rejilla de discos con anillo).
    pub sequin: bool,
    /// Diámetro de cada lentejuela (mm).
    pub sequin_diameter: f32,
    /// Separación entre lentejuelas (mm).
    pub sequin_spacing: f32,
    /// Fijación central de cada lentejuela (cruz de puntadas).
    pub sequin_tack: bool,
    /// Alterna la orientación de las lentejuelas (efecto «voltear»).
    pub sequin_flip: bool,
    /// Remate automático al inicio y al final del objeto.
    pub auto_lock: bool,
    /// Longitud de las puntadas de remate (mm).
    pub lock_len: f32,
    /// Lettering con trazo satén en el contorno en vez de relleno.
    pub letter_satin: bool,
    /// Ancho del contorno en mm (independiente del ancho de satén).
    pub outline_width: f32,
    /// Texto (solo Lettering).
    pub text: String,
    /// Altura de letra en mm (solo Lettering).
    pub size: f32,
    /// Espaciado entre puntadas / líneas de relleno en mm.
    pub density: f32,
    /// Ángulo del relleno en grados (0 = horizontal, antihorario).
    pub angle: f32,
    /// Formas: llevar relleno.
    pub fill_on: bool,
    /// Formas: llevar contorno.
    pub outline_on: bool,
    /// Motivo de contorno de la paleta (0-11; 0 = el del tipo de objeto).
    pub outline_pattern: usize,
    /// Motivo de relleno de la paleta (0-11; 0 = líneas paralelas).
    pub fill_pattern: usize,
    /// Efecto decorativo del menú Efectos (borde o textura).
    pub effect: Effect,
    /// Intensidad del efecto: factor 0–1 o mm según `Effect`.
    pub effect_amount: f32,
    /// Parámetros de flecos (solo objetos `Fringe`).
    pub fringe: FringeParams,
    /// Fuente de Lettering (índice en `FONT_NAMES`).
    pub font: usize,
    /// Espaciado extra entre letras en mm (puede ser negativo).
    pub letter_spacing: f32,
    /// Kerning manual por pares de letras: `(primera, segunda, mm extra)`.
    /// Se suma al kerning de la fuente; negativo acerca las letras.
    pub kerning: Vec<(char, char, f32)>,
    /// Desplazamiento de la línea base en mm (positivo = subir el texto).
    pub baseline: f32,
    /// Objeto bloqueado: no se puede seleccionar, mover ni borrar.
    pub locked: bool,
    /// Identificador de grupo (0 = sin grupo). Los objetos con el mismo
    /// número se seleccionan y transforman juntos.
    pub group: u32,
}

impl EmbObject {
    pub fn open(kind: ObjKind, points: Vec<(f32, f32)>, color: usize) -> Self {
        EmbObject {
            kind,
            handles: points.iter().map(|p| (*p, *p)).collect(),
            points,
            envelope: Vec::new(),
            env_nodes: Vec::new(),
            text_wave: 0.0,
            text_wave_period: 30.0,
            text_arch: 0.0,
            color,
            width: 3.0,
            join: Join::Round,
            margin: 0.0,
            holes: Vec::new(),
            sublayer: true,
            underlay: false,
            laydown: false,
            omit_last: false,
            buttonhole: false,
            sequin: false,
            sequin_diameter: 4.0,
            sequin_spacing: 0.6,
            sequin_tack: true,
            sequin_flip: false,
            auto_lock: false,
            lock_len: 0.6,
            letter_satin: false,
            outline_width: 1.2,
            text: String::new(),
            size: 0.0,
            density: 2.5,
            angle: 45.0,
            fill_on: true,
            outline_on: true,
            outline_pattern: 0,
            fill_pattern: 0,
            effect: Effect::None,
            effect_amount: 0.0,
            fringe: FringeParams::default(),
            font: 0,
            letter_spacing: 0.0,
            kerning: Vec::new(),
            baseline: 0.0,
            locked: false,
            group: 0,
        }
    }
    pub fn label(&self) -> &'static str {
        if self.buttonhole {
            return t("Ojal");
        }
        match self.kind {
            ObjKind::Run => t("Puntada corrida"),
            ObjKind::TripleRun => t("Puntada triple"),
            ObjKind::Bean => t("Puntada bean (3x)"),
            ObjKind::Satin => t("Línea satén"),
            ObjKind::InputA => t("Entrada A (columna satén)"),
            ObjKind::InputB => t("Entrada B (columna curva)"),
            ObjKind::InputC => t("Entrada C (curva + subcapa)"),
            ObjKind::Fill => t("Relleno"),
            ObjKind::Lettering => t("Lettering"),
            ObjKind::Fringe => t("Flecos (fringe)"),
        }
    }

    /// Kerning manual sumado para el par `a`, `b` (mm; negativo acerca).
    /// Los pares se aplican en orden de texto, también sobre envolventes.
    pub fn pair_kern(&self, a: char, b: char) -> f32 {
        self.kerning
            .iter()
            .filter(|(x, y, _)| *x == a && *y == b)
            .map(|(_, _, v)| *v)
            .sum()
    }

    /// Desplaza el contorno y todos sus agujeros. Usar siempre esto en vez de
    /// tocar `points` a mano: si no, los agujeros se quedan atrás al mover.
    pub fn translate(&mut self, dx: f32, dy: f32) {
        for p in &mut self.points {
            p.0 += dx;
            p.1 += dy;
        }
        for h in &mut self.handles {
            h.0 .0 += dx;
            h.0 .1 += dy;
            h.1 .0 += dx;
            h.1 .1 += dy;
        }
        for hole in &mut self.holes {
            for p in hole.iter_mut() {
                p.0 += dx;
                p.1 += dy;
            }
        }
        for p in &mut self.envelope {
            p.0 += dx;
            p.1 += dy;
        }
        for n in &mut self.env_nodes {
            n.p.0 += dx;
            n.p.1 += dy;
            n.h_in.0 += dx;
            n.h_in.1 += dy;
            n.h_out.0 += dx;
            n.h_out.1 += dy;
        }
    }

    /// Aplica una transformación punto a punto al contorno y a los agujeros.
    pub fn map_points(&mut self, f: impl Fn((f32, f32)) -> (f32, f32)) {
        for p in &mut self.points {
            *p = f(*p);
        }
        for h in &mut self.handles {
            h.0 = f(h.0);
            h.1 = f(h.1);
        }
        for hole in &mut self.holes {
            for p in hole.iter_mut() {
                *p = f(*p);
            }
        }
        for p in &mut self.envelope {
            *p = f(*p);
        }
        for n in &mut self.env_nodes {
            n.p = f(n.p);
            n.h_in = f(n.h_in);
            n.h_out = f(n.h_out);
        }
    }

    /// Cambia el tipo de puntada conservando la geometría y ajustando las
    /// banderas que cada tipo no usa (relleno/contorno). Los tiradores Bézier
    /// se mantienen, así que un contorno se puede reconvertir sin perder curvas.
    pub fn set_kind(&mut self, kind: ObjKind) {
        if self.kind == kind {
            return;
        }
        self.kind = kind;
        if kind != ObjKind::Fill {
            self.buttonhole = false;
        }
        match kind {
            ObjKind::Run | ObjKind::TripleRun | ObjKind::Bean => {
                self.fill_on = false;
                self.outline_on = false;
            }
            ObjKind::Satin | ObjKind::InputA | ObjKind::InputB | ObjKind::InputC => {
                self.fill_on = false;
                self.outline_on = false;
                if self.width < 1.0 {
                    self.width = 3.0;
                }
            }
            ObjKind::Fill => {
                self.fill_on = true;
                self.outline_on = true;
            }
            ObjKind::Lettering => {}
            ObjKind::Fringe => {
                self.fill_on = false;
                self.outline_on = false;
                self.fringe.clamp();
                self.density = self.fringe.density;
                self.width = self.fringe.length;
            }
        }
        self.sync_handles();
    }

    /// Escala el contorno, tiradores, agujeros y envolvente alrededor de un
    /// punto fijo. No cambia el ancho de satén ni la densidad: solo la forma.
    pub fn scale_geometry(&mut self, sx: f32, sy: f32, origin: (f32, f32)) {
        if !sx.is_finite() || !sy.is_finite() {
            return;
        }
        let sx = if sx.abs() < 1e-4 { 1.0 } else { sx };
        let sy = if sy.abs() < 1e-4 { 1.0 } else { sy };
        self.map_points(|p| {
            (
                origin.0 + (p.0 - origin.0) * sx,
                origin.1 + (p.1 - origin.1) * sy,
            )
        });
    }

    /// Ajusta `handles` a la longitud de `points`. Los nodos nuevos son
    /// esquinas (tiradores sobre el nodo).
    pub fn sync_handles(&mut self) {
        let n = self.points.len();
        if self.handles.len() > n {
            self.handles.truncate(n);
        }
        while self.handles.len() < n {
            let p = self.points[self.handles.len()];
            self.handles.push((p, p));
        }
    }

    /// Inserta un nodo (esquina) en `idx` manteniendo los tiradores alineados.
    pub fn insert_point(&mut self, idx: usize, p: (f32, f32)) {
        self.sync_handles();
        let idx = idx.min(self.points.len());
        self.points.insert(idx, p);
        self.handles.insert(idx, (p, p));
    }

    /// Quita el nodo `idx` y su par de tiradores.
    pub fn remove_point(&mut self, idx: usize) {
        self.sync_handles();
        if idx >= self.points.len() {
            return;
        }
        self.points.remove(idx);
        self.handles.remove(idx);
    }

    /// Invierte la dirección de costura: puntos al revés y tiradores
    /// intercambiados (la entrada pasa a ser salida).
    pub fn reverse_points(&mut self) {
        self.points.reverse();
        if self.handles.len() == self.points.len() {
            self.handles.reverse();
            for h in &mut self.handles {
                std::mem::swap(&mut h.0, &mut h.1);
            }
        } else {
            self.handles.clear();
            self.sync_handles();
        }
    }

    /// ¿Algún nodo tiene tiradores Bézier activos?
    pub fn has_bezier(&self) -> bool {
        self.handles.len() == self.points.len()
            && self
                .handles
                .iter()
                .zip(self.points.iter())
                .any(|(h, p)| {
                    (h.0 .0 - p.0).hypot(h.0 .1 - p.1) > 0.01
                        || (h.1 .0 - p.0).hypot(h.1 .1 - p.1) > 0.01
                })
    }

    /// ¿El nodo `i` ya está suavizado (tiene tiradores)?
    pub fn node_is_smooth(&self, i: usize) -> bool {
        match (self.points.get(i), self.handles.get(i)) {
            (Some(p), Some(h)) => {
                (h.0 .0 - p.0).hypot(h.0 .1 - p.1) > 0.01
                    || (h.1 .0 - p.0).hypot(h.1 .1 - p.1) > 0.01
            }
            _ => false,
        }
    }

    /// Convierte el nodo `i` en esquina (sin tiradores).
    pub fn corner_node(&mut self, i: usize) {
        self.sync_handles();
        if let (Some(p), Some(h)) = (self.points.get(i).copied(), self.handles.get_mut(i)) {
            *h = (p, p);
        }
    }

    /// Suaviza el nodo `i`: tiradores alineados con la dirección entre sus
    /// vecinos. En curvas cerradas se usan los nodos de los extremos.
    pub fn smooth_node(&mut self, i: usize) {
        self.sync_handles();
        let n = self.points.len();
        if i >= n {
            return;
        }
        let p = self.points[i];
        let closed = self.closed_for_sampling();
        let prev = if i > 0 {
            Some(self.points[i - 1])
        } else if closed {
            Some(self.points[n - 1])
        } else {
            None
        };
        let next = if i + 1 < n {
            Some(self.points[i + 1])
        } else if closed {
            Some(self.points[0])
        } else {
            None
        };
        let (dx, dy) = match (prev, next) {
            (Some(a), Some(b)) => (b.0 - a.0, b.1 - a.1),
            (Some(a), None) => (p.0 - a.0, p.1 - a.1),
            (None, Some(b)) => (b.0 - p.0, b.1 - p.1),
            (None, None) => return,
        };
        let len = (dx * dx + dy * dy).sqrt();
        if len < 1e-4 {
            return;
        }
        let (ux, uy) = (dx / len, dy / len);
        let lin = prev
            .map(|a| (p.0 - a.0).hypot(p.1 - a.1))
            .unwrap_or(len)
            / 3.0;
        let lout = next
            .map(|b| (b.0 - p.0).hypot(b.1 - p.1))
            .unwrap_or(len)
            / 3.0;
        self.handles[i] = (
            (p.0 - ux * lin, p.1 - uy * lin),
            (p.0 + ux * lout, p.1 + uy * lout),
        );
    }

    /// ¿La ruta se cierra sola? Los rellenos con el primer punto repetido al
    /// final ya vienen cerrados y no necesitan un tramo extra.
    fn closed_for_sampling(&self) -> bool {
        let n = self.points.len();
        let duplicated = n > 2
            && (self.points[0].0 - self.points[n - 1].0)
                .hypot(self.points[0].1 - self.points[n - 1].1)
                < 0.01;
        self.kind == ObjKind::Fill && !duplicated
    }

    /// Ruta efectiva para compilar y dibujar: la polilínea recta si no hay
    /// tiradores o la curva Bézier muestreada si los hay. El lettering con
    /// envolvente devuelve la línea base curvada.
    pub fn sampled_points(&self) -> Vec<(f32, f32)> {
        if self.kind == ObjKind::Lettering {
            if let Some(path) = self.text_path() {
                return path;
            }
        }
        if !self.has_bezier() {
            return self.points.clone();
        }
        sample_bezier(&self.points, &self.handles, self.closed_for_sampling())
    }

    /// Borde libre de un fleco: la línea paralela al anclaje donde acaban las
    /// puntadas, a `fringe.length` (más las filas) hacia el lado del fleco.
    /// Se calcula con el mismo marco que la compilación para que coincida con
    /// lo que se ve en el lienzo. Vacío si el objeto no es un fleco.
    pub fn fringe_tip_path(&self) -> Vec<(f32, f32)> {
        if self.kind != ObjKind::Fringe {
            return Vec::new();
        }
        let path = self.sampled_points();
        if path.len() < 2 {
            return Vec::new();
        }
        let mut fp = self.fringe.clone();
        fp.clamp();
        // Última fila + largo máximo (incluida la variación aleatoria).
        let reach = (fp.rows.saturating_sub(1) as f32) * fp.row_spacing
            + fp.effective_length() * (1.0 + fp.random_length / 100.0);
        let total = polyline_len(&path);
        let n = ((total / 1.0).ceil() as usize).clamp(2, 600);
        let mut tips = Vec::with_capacity(n + 1);
        for i in 0..=n {
            let (p, ang) = envelope_frame(&path, i as f32 / n as f32);
            let (nx, ny) = fringe_normal(ang, fp.side);
            tips.push((p.0 + nx * reach, p.1 + ny * reach));
        }
        tips
    }

    /// Contorno cerrado del área visible de un fleco (anclaje + puntas). Sirve
    /// para la caja del objeto y para el marco de selección.
    pub fn fringe_region(&self) -> Vec<(f32, f32)> {
        let tips = self.fringe_tip_path();
        if tips.is_empty() {
            return Vec::new();
        }
        let mut region = resample(&self.sampled_points(), 1.0);
        region.extend(tips.into_iter().rev());
        region
    }

    /// ¿El punto cae sobre las puntadas de un fleco? Se comprueba la banda
    /// entre el anclaje y las puntas, ampliada en `tol`; así se selecciona
    /// pulsando cualquier hilo y no solo la línea de anclaje exacta.
    pub fn fringe_hit(&self, p: (f32, f32), tol: f32) -> bool {
        if self.kind != ObjKind::Fringe {
            return false;
        }
        let path = self.sampled_points();
        if path.len() < 2 {
            return false;
        }
        let mut fp = self.fringe.clone();
        fp.clamp();
        let reach = (fp.rows.saturating_sub(1) as f32) * fp.row_spacing
            + fp.effective_length() * (1.0 + fp.random_length / 100.0);
        let tol = tol.max(0.0);
        let total = polyline_len(&path);
        // Tramos de ~0.8 mm: suficiente para que un clic entre dos hilos caiga
        // dentro de algún cuadrilátero de la banda.
        let n = ((total / 0.8).ceil() as usize).clamp(2, 800);
        let mut prev: Option<((f32, f32), (f32, f32))> = None;
        for i in 0..=n {
            let (q, ang) = envelope_frame(&path, i as f32 / n as f32);
            let (nx, ny) = fringe_normal(ang, fp.side);
            let anchor = (q.0 - nx * tol, q.1 - ny * tol);
            let tip = (q.0 + nx * (reach + tol), q.1 + ny * (reach + tol));
            if let Some((pa, pt)) = prev {
                let quad = [pa, pt, tip, anchor];
                if point_in_polygon(p, &quad) {
                    return true;
                }
            }
            prev = Some((anchor, tip));
        }
        false
    }

    /// Línea base explícita del texto: curva editable si la hay y, si no, la
    /// envolvente guardada. `None` = texto recto sin deformar.
    pub fn text_base_path(&self) -> Option<Vec<(f32, f32)>> {
        if self.env_nodes.len() >= 2 {
            return Some(sample_warp_nodes(&self.env_nodes));
        }
        if self.envelope.len() >= 2 {
            return Some(self.envelope.clone());
        }
        None
    }

    /// ¿Hay onda o arco activos?
    pub fn text_warp_active(&self) -> bool {
        self.text_wave.abs() > 0.001 || self.text_arch.abs() > 0.001
    }

    /// Línea base recta a partir del punto de inserción y de la métrica real
    /// del texto. Se usa para crear una curva o para aplicar onda/arco.
    pub fn straight_text_baseline(&self) -> Option<Vec<(f32, f32)>> {
        let (x0, y_click) = *self.points.first()?;
        let size = self.size.max(1.0);
        let w = measure_text_with(
            &self.text,
            size,
            self.font,
            self.letter_spacing,
            &self.kerning,
        )
        .max(1.0);
        let y = y_click - size + self.baseline;
        Some(vec![(x0, y), (x0 + w, y)])
    }

    /// Línea base final que usa el compilador y el lienzo: curva/envolvente
    /// con la onda y el arco aplicados. `None` = texto recto normal.
    pub fn text_path(&self) -> Option<Vec<(f32, f32)>> {
        let base = self.text_base_path();
        if base.is_none() && !self.text_warp_active() {
            return None;
        }
        let mut path = match base {
            Some(p) => p,
            None => self.straight_text_baseline()?,
        };
        if self.text_warp_active() {
            // Hacen falta puntos intermedios para que la onda se vea.
            path = resample(&path, 1.0);
            warp_path(
                &mut path,
                self.text_arch,
                self.text_wave,
                self.text_wave_period,
            );
        }
        Some(path)
    }

    /// Convierte la línea base actual en tres nodos Bézier editables. La onda
    /// y el arco se integran en la curva para no aplicarse dos veces.
    pub fn make_text_curve(&mut self) -> bool {
        if self.kind != ObjKind::Lettering {
            return false;
        }
        let base = match self.text_path().or_else(|| self.straight_text_baseline()) {
            Some(p) => p,
            None => return false,
        };
        let path = resample(&base, 1.0);
        let n = path.len();
        if n < 2 {
            return false;
        }
        let total = polyline_len(&path);
        if total < 1.0 {
            return false;
        }
        let (mid, ang_mid) = envelope_frame(&path, 0.5);
        let t0 = norm2(sub2(path[1], path[0]));
        let t2 = norm2(sub2(path[n - 1], path[n - 2]));
        let tmid = (ang_mid.cos(), ang_mid.sin());
        let d = (total * 0.22).max(0.5);
        self.env_nodes = vec![
            WarpNode::smooth(path[0], t0, d),
            WarpNode::smooth(mid, tmid, d),
            WarpNode::smooth(path[n - 1], t2, d),
        ];
        self.text_wave = 0.0;
        self.text_arch = 0.0;
        self.refresh_envelope();
        true
    }

    /// Vuelve al texto recto: quita curva, envolvente, onda y arco.
    pub fn straighten_text(&mut self) {
        self.env_nodes.clear();
        self.envelope.clear();
        self.text_wave = 0.0;
        self.text_arch = 0.0;
    }

    /// Recalcula la envolvente guardada a partir de los nodos editables.
    pub fn refresh_envelope(&mut self) {
        if self.env_nodes.len() >= 2 {
            self.envelope = sample_warp_nodes(&self.env_nodes);
        }
    }

    /// Divide el tramo `seg` por la mitad e inserta un nodo sin cambiar la
    /// forma de la curva (de Casteljau).
    pub fn insert_warp_node(&mut self, seg: usize) -> bool {
        if seg + 1 >= self.env_nodes.len() {
            return false;
        }
        let a = self.env_nodes[seg];
        let b = self.env_nodes[seg + 1];
        let q0 = lerp2(a.p, a.h_out, 0.5);
        let q1 = lerp2(a.h_out, b.h_in, 0.5);
        let q2 = lerp2(b.h_in, b.p, 0.5);
        let r0 = lerp2(q0, q1, 0.5);
        let r1 = lerp2(q1, q2, 0.5);
        let s = lerp2(r0, r1, 0.5);
        self.env_nodes[seg].h_out = q0;
        self.env_nodes[seg + 1].h_in = q2;
        self.env_nodes
            .insert(seg + 1, WarpNode { p: s, h_in: r0, h_out: r1 });
        self.refresh_envelope();
        true
    }

    /// Borra un nodo conservando al menos dos. Los vecinos se recolocan con
    /// tiradores suaves para que la curva no se rompa.
    pub fn remove_warp_node(&mut self, idx: usize) -> bool {
        if self.env_nodes.len() <= 2 || idx >= self.env_nodes.len() {
            return false;
        }
        self.env_nodes.remove(idx);
        if idx > 0 && idx < self.env_nodes.len() {
            let a = self.env_nodes[idx - 1].p;
            let b = self.env_nodes[idx].p;
            let d = sub2(b, a);
            self.env_nodes[idx - 1].h_out = (a.0 + d.0 / 3.0, a.1 + d.1 / 3.0);
            self.env_nodes[idx].h_in = (b.0 - d.0 / 3.0, b.1 - d.1 / 3.0);
        }
        self.refresh_envelope();
        true
    }

    /// Añade un agujero cerrado; devuelve false si el polígono es degenerado.
    pub fn add_hole(&mut self, poly: Vec<(f32, f32)>) -> bool {
        if poly.len() < 3 {
            return false;
        }
        self.holes.push(poly);
        true
    }
}

/// Siguiente identificador de grupo libre (máximo actual + 1).
pub fn next_group_id(objects: &[EmbObject]) -> u32 {
    objects
        .iter()
        .map(|o| o.group)
        .max()
        .unwrap_or(0)
        .saturating_add(1)
        .max(1)
}

/// Ancho del texto en mm con la misma métrica que usa el compilador.
/// Devuelve el ancho de la línea más larga (sin el espaciado final).
pub fn measure_text(text: &str, size: f32, font_idx: usize, spacing: f32) -> f32 {
    measure_text_with(text, size, font_idx, spacing, &[])
}

/// Igual que [`measure_text`] pero aplicando los pares de kerning manuales del
/// objeto (mm extra entre cada par).
pub fn measure_text_with(
    text: &str,
    size: f32,
    font_idx: usize,
    spacing: f32,
    kerning: &[(char, char, f32)],
) -> f32 {
    let pair = |a: char, b: char| -> f32 {
        kerning
            .iter()
            .filter(|(x, y, _)| *x == a && *y == b)
            .map(|(_, _, v)| *v)
            .sum()
    };
    let size = size.max(1.0);
    let data = font_bytes(font_idx);
    let font = data
        .as_ref()
        .and_then(|b| FontRef::try_from_slice(b.as_slice()).ok());
    let Some(font) = font else {
        let n = text.chars().count() as f32;
        return (n * size * 0.62 + (n - 1.0).max(0.0) * spacing).max(0.0);
    };
    let cap_units = match font.outline(font.glyph_id('H')) {
        Some(o) => (o.bounds.min.y - o.bounds.max.y).abs().max(1.0),
        None => font.ascent_unscaled().max(1.0),
    };
    let scale = size / cap_units;
    let mut pen = 0.0f32;
    let mut widest = 0.0f32;
    let mut prev: Option<(char, GlyphId)> = None;
    for ch in text.chars() {
        if ch == '\n' {
            widest = widest.max((pen - spacing).max(0.0));
            pen = 0.0;
            prev = None;
            continue;
        }
        let gid = font.glyph_id(ch);
        if let Some((pc, pg)) = prev {
            pen += font.kern_unscaled(pg, gid) * scale + pair(pc, ch);
        }
        prev = Some((ch, gid));
        pen += font.h_advance_unscaled(gid) * scale + spacing;
    }
    widest.max((pen - spacing).max(0.0))
}

fn shifted(pts: &[(f32, f32)], at: (f32, f32)) -> Vec<(f32, f32)> {
    pts.iter().map(|p| (p.0 + at.0, p.1 + at.1)).collect()
}

fn rotated(pts: &[(f32, f32)], deg: f32) -> Vec<(f32, f32)> {
    let (s, c) = deg.to_radians().sin_cos();
    pts.iter()
        .map(|p| (p.0 * c - p.1 * s, p.0 * s + p.1 * c))
        .collect()
}

/// Elipse centrada en el origen (Y hacia arriba), en sentido antihorario.
pub fn ellipse_points(rx: f32, ry: f32, segments: usize) -> Vec<(f32, f32)> {
    let n = segments.clamp(8, 128);
    (0..=n)
        .map(|k| {
            let a = k as f32 * std::f32::consts::TAU / n as f32;
            (a.cos() * rx, a.sin() * ry)
        })
        .collect()
}

/// Rectángulo redondeado centrado en el origen, en sentido antihorario.
pub fn rounded_rect_points(w: f32, h: f32, r: f32, segments: usize) -> Vec<(f32, f32)> {
    let hw = w * 0.5;
    let hh = h * 0.5;
    let r = r.clamp(0.001, hw.min(hh));
    let n = segments.clamp(1, 24);
    let centers = [
        (hw - r, hh - r, 0.0f32),
        (-(hw - r), hh - r, std::f32::consts::FRAC_PI_2),
        (-(hw - r), -(hh - r), std::f32::consts::PI),
        (hw - r, -(hh - r), 3.0 * std::f32::consts::FRAC_PI_2),
    ];
    let mut out = Vec::with_capacity(4 * (n + 1));
    for (cx, cy, a0) in centers {
        for k in 0..=n {
            let a = a0 + std::f32::consts::FRAC_PI_2 * k as f32 / n as f32;
            out.push((cx + a.cos() * r, cy + a.sin() * r));
        }
    }
    out
}

/// Cápsula (rectángulo con extremos semicirculares) centrada en el origen.
/// `len` es la longitud total y `width` el diámetro de los extremos.
pub fn capsule_points(len: f32, width: f32, segments: usize) -> Vec<(f32, f32)> {
    let width = width.max(0.6);
    let len = len.max(width + 0.1);
    let r = width * 0.5;
    let hl = (len * 0.5 - r).max(0.0);
    let n = segments.clamp(4, 64);
    let mut out = Vec::with_capacity(2 * (n + 1));
    for k in 0..=n {
        let a = -std::f32::consts::FRAC_PI_2
            + std::f32::consts::PI * k as f32 / n as f32;
        out.push((hl + a.cos() * r, a.sin() * r));
    }
    for k in 0..=n {
        let a = std::f32::consts::FRAC_PI_2
            + std::f32::consts::PI * k as f32 / n as f32;
        out.push((-hl + a.cos() * r, a.sin() * r));
    }
    out
}

/// Crea un ojal en `at`: relleno cerrado con una ranura interior (agujero) y
/// ribete satén alrededor de ambos bordes. `len` y `width` son la ranura
/// exterior; `border` el ancho del ribete; `angle` la inclinación en grados.
pub fn buttonhole_object(
    at: (f32, f32),
    len: f32,
    width: f32,
    border: f32,
    color: usize,
    angle: f32,
) -> EmbObject {
    let width = width.max(2.0);
    let len = len.max(width + 1.0);
    let border = border.clamp(0.5, width * 0.4);
    let outer = rotated(&capsule_points(len, width, 16), angle);
    let inner = rotated(
        &capsule_points(
            (len - border * 2.0).max(width * 0.5),
            (width - border * 2.0).max(1.0),
            16,
        ),
        angle,
    );
    let mut o = EmbObject::open(ObjKind::Fill, shifted(&outer, at), color);
    o.buttonhole = true;
    o.fill_on = false;
    o.outline_on = true;
    o.outline_pattern = 4; // satén
    o.outline_width = border;
    o.density = 1.0;
    o.add_hole(shifted(&inner, at));
    o
}

/// Monograma: marco satén (`frame` 0-4) y letras centradas. Devuelve primero
/// el marco y después el objeto de lettering (para que el texto quede encima).
pub fn monogram_objects(
    at: (f32, f32),
    text: &str,
    size: f32,
    font: usize,
    frame: usize,
    border: f32,
    color: usize,
) -> Vec<EmbObject> {
    let size = size.max(3.0);
    let border = border.clamp(0.4, 8.0);
    let text = if text.trim().is_empty() {
        "A"
    } else {
        text.trim()
    };
    let tw = measure_text(text, size, font, 0.0).max(size * 0.5);
    let r = (tw * 0.5).max(size * 0.5) + (size * 0.28).max(border * 1.4);
    let frame_pts = match frame % 5 {
        0 => ellipse_points(r, r, 56),
        1 => ellipse_points(r * 1.2, r * 0.86, 56),
        2 => {
            let (rx, ry) = (r * 0.94, r * 1.02);
            vec![
                (-rx, ry * 0.72),
                (rx, ry * 0.72),
                (rx * 0.98, -ry * 0.12),
                (0.0, -ry),
                (-rx * 0.98, -ry * 0.12),
            ]
        }
        3 => vec![(0.0, r), (r * 0.9, 0.0), (0.0, -r), (-r * 0.9, 0.0)],
        _ => rounded_rect_points(r * 2.0, r * 2.3, r * 0.3, 10),
    };
    let mut marco = EmbObject::open(ObjKind::Fill, shifted(&frame_pts, at), color);
    marco.fill_on = false;
    marco.outline_on = true;
    marco.outline_pattern = 4; // satén
    marco.outline_width = border;
    marco.density = 1.0;

    let tx = at.0 - measure_text(text, size, font, 0.0) * 0.5;
    let ty = at.1 + size * 0.5;
    let mut letras = EmbObject::open(ObjKind::Lettering, vec![(tx, ty)], color);
    letras.text = text.to_string();
    letras.size = size;
    letras.font = font;
    letras.density = 0.4;
    letras.fill_on = true;
    letras.outline_on = false;
    vec![marco, letras]
}

/// Nombres de equipo: una objeto de lettering por línea, en cuadrícula
/// centrada en `at`. `names` admite líneas vacías (se ignoran).
pub fn team_name_objects(
    at: (f32, f32),
    names: &str,
    cols: usize,
    size: f32,
    font: usize,
    row_gap: f32,
    col_gap: f32,
    color: usize,
) -> Vec<EmbObject> {
    let list: Vec<&str> = names
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    if list.is_empty() {
        return Vec::new();
    }
    let cols = cols.clamp(1, 8).min(list.len());
    let size = size.max(3.0);
    let row_gap = row_gap.max(0.0);
    let col_gap = col_gap.max(0.0);
    let widths: Vec<f32> = list
        .iter()
        .map(|n| measure_text(n, size, font, 0.0))
        .collect();
    let max_w = widths.iter().copied().fold(0.0f32, f32::max);
    let col_w = max_w + col_gap;
    let rows = list.len().div_ceil(cols);
    let total_w = col_w * cols as f32 - col_gap;
    let total_h = (size + row_gap) * rows as f32 - row_gap;
    let mut out = Vec::with_capacity(list.len());
    for (i, name) in list.iter().enumerate() {
        let row = i / cols;
        let col = i % cols;
        let x = at.0 - total_w * 0.5 + col as f32 * col_w + (max_w - widths[i]) * 0.5;
        let y = at.1 + total_h * 0.5 - row as f32 * (size + row_gap);
        let mut o = EmbObject::open(ObjKind::Lettering, vec![(x, y)], color);
        o.text = name.to_string();
        o.size = size;
        o.font = font;
        o.density = 0.4;
        out.push(o);
    }
    out
}

/// Muestrea una ruta con tiradores Bézier. En cada tramo i→j, `handles[i].1`
/// es el control de salida y `handles[j].0` el de entrada; si ambos caen sobre
/// sus nodos el tramo se deja recto (un solo segmento). Los tramos curvos se
/// subdividen a ~0.6 mm para que el relleno y el satén sigan la curva.
pub fn sample_bezier(
    points: &[(f32, f32)],
    handles: &[((f32, f32), (f32, f32))],
    closed: bool,
) -> Vec<(f32, f32)> {
    if points.len() < 2 {
        return points.to_vec();
    }
    let usable = handles.len() == points.len();
    let n = points.len();
    let mut out = Vec::with_capacity(n * 4);
    out.push(points[0]);
    let segs = if closed { n } else { n - 1 };
    for i in 0..segs {
        let j = (i + 1) % n;
        let a = points[i];
        let b = points[j];
        let c1 = if usable { handles[i].1 } else { a };
        let c2 = if usable { handles[j].0 } else { b };
        let curved = (c1.0 - a.0).hypot(c1.1 - a.1) > 0.01
            || (c2.0 - b.0).hypot(c2.1 - b.1) > 0.01;
        if !curved {
            out.push(b);
            continue;
        }
        let flat = (c1.0 - a.0).hypot(c1.1 - a.1)
            + (c2.0 - c1.0).hypot(c2.1 - c1.1)
            + (b.0 - c2.0).hypot(b.1 - c2.1);
        let steps = ((flat / 0.6).ceil() as usize).clamp(6, 64);
        for k in 1..=steps {
            let t = k as f32 / steps as f32;
            let u = 1.0 - t;
            let x = u * u * u * a.0
                + 3.0 * u * u * t * c1.0
                + 3.0 * u * t * t * c2.0
                + t * t * t * b.0;
            let y = u * u * u * a.1
                + 3.0 * u * u * t * c1.1
                + 3.0 * u * t * t * c2.1
                + t * t * t * b.1;
            out.push((x, y));
        }
    }
    out
}

/// Curva Bézier muestreada a partir de los nodos editables de una línea base.
pub fn sample_warp_nodes(nodes: &[WarpNode]) -> Vec<(f32, f32)> {
    let points: Vec<(f32, f32)> = nodes.iter().map(|n| n.p).collect();
    let handles: Vec<((f32, f32), (f32, f32))> =
        nodes.iter().map(|n| (n.h_in, n.h_out)).collect();
    sample_bezier(&points, &handles, false)
}

/// Desplaza la línea base con un arco parabólico y/o una onda senoidal. El
/// desplazamiento va por la normal (positivo = hacia arriba en un texto de
/// izquierda a derecha).
fn warp_path(path: &mut [(f32, f32)], arch: f32, amp: f32, period: f32) {
    let n = path.len();
    if n < 2 {
        return;
    }
    // Los desplazamientos se calculan sobre la ruta original: si se mutara
    // sobre la marcha, las tangentes se torcerían y el arco se rompería.
    let src = path.to_vec();
    let total = polyline_len(&src);
    if total < 1e-4 {
        return;
    }
    let period = period.max(2.0);
    let mut acc = 0.0f32;
    let mut offsets = Vec::with_capacity(n);
    for i in 0..n {
        if i > 0 {
            acc += (src[i].0 - src[i - 1].0).hypot(src[i].1 - src[i - 1].1);
        }
        let t = (acc / total).clamp(0.0, 1.0);
        let tangent = if i == 0 {
            sub2(src[1], src[0])
        } else if i + 1 == n {
            sub2(src[n - 1], src[n - 2])
        } else {
            sub2(src[i + 1], src[i - 1])
        };
        let len = tangent.0.hypot(tangent.1);
        if len < 1e-6 {
            offsets.push((0.0, 0.0));
            continue;
        }
        let (nx, ny) = (-tangent.1 / len, tangent.0 / len);
        let bow = arch * 4.0 * t * (1.0 - t);
        let wave = amp * (std::f32::consts::TAU * acc / period).sin();
        let off = bow + wave;
        offsets.push((nx * off, ny * off));
    }
    for (p, (dx, dy)) in path.iter_mut().zip(offsets) {
        p.0 += dx;
        p.1 += dy;
    }
}

fn polyline_len(path: &[(f32, f32)]) -> f32 {
    path.windows(2)
        .map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1))
        .sum()
}

fn sub2(a: (f32, f32), b: (f32, f32)) -> (f32, f32) {
    (a.0 - b.0, a.1 - b.1)
}

fn norm2(v: (f32, f32)) -> (f32, f32) {
    let n = v.0.hypot(v.1);
    if n > 1e-5 {
        (v.0 / n, v.1 / n)
    } else {
        (1.0, 0.0)
    }
}

fn lerp2(a: (f32, f32), b: (f32, f32), t: f32) -> (f32, f32) {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

/// Remuestrea una polilínea a pasos casi equidistantes (arco-longitud).
fn resample(points: &[(f32, f32)], spacing: f32) -> Vec<(f32, f32)> {
    let mut out = Vec::new();
    if points.len() < 2 {
        return points.to_vec();
    }
    let mut acc = 0.0f32;
    out.push(points[0]);
    for w in points.windows(2) {
        let (ax, ay) = w[0];
        let (bx, by) = w[1];
        let seg = ((bx - ax).powi(2) + (by - ay).powi(2)).sqrt();
        if seg < 1e-6 {
            continue;
        }
        let (dx, dy) = ((bx - ax) / seg, (by - ay) / seg);
        let mut t = spacing - acc;
        while t <= seg {
            out.push((ax + dx * t, ay + dy * t));
            t += spacing;
        }
        acc = (seg - (t - spacing)).max(0.0).min(spacing);
    }
    let last = *points.last().unwrap();
    if *out.last().unwrap() != last {
        out.push(last);
    }
    out
}

/// Intersecciones de un polígono con la recta horizontal y (scanline).
fn scanline_chords(poly: &[(f32, f32)], y: f32) -> Vec<f32> {
    let mut xs = Vec::new();
    // Recorre todas las aristas INCLUIDA la de cierre (última → primera);
    // si no, polígonos de 3-4 vértices pierden cuerdas enteras.
    for i in 0..poly.len() {
        let (x1, y1) = poly[i];
        let (x2, y2) = poly[(i + 1) % poly.len()];
        if (y1 <= y && y2 > y) || (y2 <= y && y1 > y) {
            let t = (y - y1) / (y2 - y1);
            xs.push(x1 + t * (x2 - x1));
        }
    }
    xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    xs
}

/// Distancia de un punto al segmento ab.
fn dist_seg(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (px, py) = p;
    let (ax, ay) = a;
    let (bx, by) = b;
    let dx = bx - ax;
    let dy = by - ay;
    let l2 = dx * dx + dy * dy;
    if l2 < 1e-9 {
        return ((px - ax).powi(2) + (py - ay).powi(2)).sqrt();
    }
    let t = (((px - ax) * dx + (py - ay) * dy) / l2).clamp(0.0, 1.0);
    ((px - ax - t * dx).powi(2) + (py - ay - t * dy).powi(2)).sqrt()
}

/// Distancia mínima de un punto a una polilínea (abierta o cerrada).
pub fn dist_to_polyline(p: (f32, f32), pts: &[(f32, f32)], closed: bool) -> f32 {
    let mut best = f32::MAX;
    for w in pts.windows(2) {
        best = best.min(dist_seg(p, w[0], w[1]));
    }
    if closed && pts.len() > 2 {
        best = best.min(dist_seg(p, *pts.last().unwrap(), pts[0]));
    }
    best
}

/// Punto dentro de polígono (ray casting).
pub fn point_in_polygon(p: (f32, f32), poly: &[(f32, f32)]) -> bool {
    let (x, y) = p;
    let mut inside = false;
    let n = poly.len();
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

/// Fuente de puntadas 5×7 para Lettering (bit 4 = columna izquierda de cada fila).
fn glyph_rows(c: char) -> Option<[u8; 7]> {
    Some(match c.to_ascii_uppercase() {
        'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
        'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        'D' => [0x1E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x1E],
        'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
        'F' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10],
        'G' => [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0E],
        'H' => [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'I' => [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
        'J' => [0x07, 0x02, 0x02, 0x02, 0x02, 0x12, 0x0C],
        'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
        'M' => [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11],
        'N' => [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11],
        'O' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        'Q' => [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D],
        'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        'S' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
        'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x1B, 0x11],
        'X' => [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11],
        'Y' => [0x11, 0x11, 0x11, 0x0A, 0x04, 0x04, 0x04],
        'Z' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F],
        '0' => [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E],
        '1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        '2' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F],
        '3' => [0x1F, 0x02, 0x04, 0x02, 0x01, 0x11, 0x0E],
        '4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        '5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        '6' => [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E],
        '7' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        '9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C],
        ' ' => [0; 7],
        _ => return None,
    })
}

/// Compila objetos editables a un diseño de puntadas.
/// Zigzag perpendicular al eje de la polilínea, remuestreado a `step` mm.
/// `amp` es la semiamplitud (mitad del ancho de columna).
fn emit_zigzag(c: &mut Compiler, pts: &[(f32, f32)], step: f32, amp: f32) {
    let spine = resample(pts, step.max(0.3));
    let n = spine.len();
    if n < 2 {
        return;
    }
    let mut side = 1.0f32;
    for i in 0..n {
        let (tx, ty) = if i + 1 < n {
            (spine[i + 1].0 - spine[i].0, spine[i + 1].1 - spine[i].1)
        } else {
            (spine[i].0 - spine[i - 1].0, spine[i].1 - spine[i - 1].1)
        };
        let len = (tx * tx + ty * ty).sqrt().max(1e-6);
        let (nx, ny) = (-ty / len, tx / len);
        c.stitch(spine[i].0 + nx * side * amp, spine[i].1 + ny * side * amp);
        side = -side;
    }
}

/// Normal unitaria del lado del fleco para el ángulo de la tangente.
pub(crate) fn fringe_normal(angle: f32, side: FringeSide) -> (f32, f32) {
    // El eje Y crece hacia abajo (pantalla), así que la derecha del recorrido
    // es el giro horario: (-ty, tx).
    let (tx, ty) = (angle.cos(), angle.sin());
    match side {
        FringeSide::Left => (ty, -tx),
        FringeSide::Right => (-ty, tx),
    }
}

/// Copia una polilínea desplazada hacia uno de sus lados. Se usa al convertir
/// una línea satén en flecos (el borde elegido pasa a ser la línea de anclaje).
fn offset_side(pts: &[(f32, f32)], side: FringeSide, dist: f32) -> Vec<(f32, f32)> {
    let n = pts.len();
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let (tx, ty) = if i + 1 < n {
            (pts[i + 1].0 - pts[i].0, pts[i + 1].1 - pts[i].1)
        } else {
            (pts[i].0 - pts[i - 1].0, pts[i].1 - pts[i - 1].1)
        };
        let (nx, ny) = fringe_normal(ty.atan2(tx), side);
        out.push((pts[i].0 + nx * dist, pts[i].1 + ny * dist));
    }
    out
}

/// Genera un objeto Flecos a partir de una columna satén (Entradas A/B/C) o
/// de una línea satén. `anchor_b` elige el borde anclado: en columnas, el
/// borde B (si no, el A); en líneas satén, el borde derecho (si no, el
/// izquierdo). Devuelve `None` si el objeto no tiene dos bordes utilizables.
pub fn fringe_from_satin(obj: &EmbObject, anchor_b: bool) -> Option<EmbObject> {
    let (anchor, other, length) = match obj.kind {
        ObjKind::InputA | ObjKind::InputB | ObjKind::InputC => {
            let a: Vec<_> = obj
                .points
                .iter()
                .enumerate()
                .filter(|(i, _)| i % 2 == 0)
                .map(|(_, p)| *p)
                .collect();
            let b: Vec<_> = obj
                .points
                .iter()
                .enumerate()
                .filter(|(i, _)| i % 2 == 1)
                .map(|(_, p)| *p)
                .collect();
            if a.len() < 2 || b.len() < 2 {
                return None;
            }
            let (anchor, other) = if anchor_b { (&b, &a) } else { (&a, &b) };
            let m = a.len().min(b.len());
            let width = (0..m)
                .map(|i| (a[i].0 - b[i].0).hypot(a[i].1 - b[i].1))
                .sum::<f32>()
                / m as f32;
            (anchor.clone(), other.clone(), width.max(1.0))
        }
        ObjKind::Satin => {
            // El borde anclado es el opuesto al lado hacia el que salen los
            // flecos: si se ancla el izquierdo, el fleco mira a la derecha.
            let side = if anchor_b {
                FringeSide::Left
            } else {
                FringeSide::Right
            };
            let spine = obj.sampled_points();
            if spine.len() < 2 {
                return None;
            }
            let anchor = offset_side(&spine, side.flipped(), obj.width.max(1.0) * 0.5);
            (anchor, spine, obj.width.max(1.0))
        }
        _ => return None,
    };
    // Lado real: del anclaje hacia el borde opuesto (puede no coincidir con la
    // normal si la columna está retorcida).
    let mid_a = lerp_polyline(&anchor, 0.5);
    let mid_o = lerp_polyline(&other, 0.5);
    let (_, ang) = envelope_frame(&anchor, 0.5);
    let (nx, ny) = fringe_normal(ang, FringeSide::Left);
    let dot = (mid_o.0 - mid_a.0) * nx + (mid_o.1 - mid_a.1) * ny;
    let side = if dot >= 0.0 {
        FringeSide::Left
    } else {
        FringeSide::Right
    };
    let mut o = EmbObject::open(ObjKind::Fringe, anchor, obj.color);
    o.group = obj.group;
    o.locked = obj.locked;
    o.auto_lock = true;
    o.lock_len = obj.lock_len.max(0.4);
    o.fringe = FringeParams {
        length,
        side,
        ..FringeParams::default()
    };
    o.width = length;
    o.density = o.fringe.density;
    Some(o)
}

/// Flecos (faux chenille): satén de ancho `fringe.length` anclado por uno de
/// sus bordes. La geometría `points` es la línea de anclaje y el satén se
/// genera hacia `fringe.side`, de modo que el borde contrario queda suelto
/// para cortar la bobina y ahuecar el hilo.
fn emit_fringe(c: &mut Compiler, obj: &EmbObject, path: &[(f32, f32)]) {
    let mut fp = obj.fringe.clone();
    fp.clamp();
    if path.len() < 2 {
        return;
    }
    // Curvas suaves para que el borde libre no salga poligonal.
    let base = if path.len() >= 3 {
        catmull_rom(path, 8)
    } else {
        path.to_vec()
    };
    let total: f32 = base
        .windows(2)
        .map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1))
        .sum();
    if total < 0.5 {
        return;
    }
    let step = fp.density.max(0.15);
    let n = ((total / step).ceil() as usize).max(2);
    let seed = effect_seed(obj) ^ 0x4652_494e; // «FRIN»
    for row in 0..fp.rows {
        let row_off = row as f32 * fp.row_spacing;
        let mut anchors = Vec::with_capacity(n + 1);
        let mut tips = Vec::with_capacity(n + 1);
        for i in 0..=n {
            let t = i as f32 / n as f32;
            let (p, ang) = envelope_frame(&base, t);
            let (nx, ny) = fringe_normal(ang, fp.side);
            let anchor = (p.0 + nx * row_off, p.1 + ny * row_off);
            // Variación determinista del largo: mover el objeto no la cambia.
            let mut len = fp.length;
            if fp.random_length > 0.0 {
                let h = hash01(
                    seed ^ (row as u32).wrapping_mul(0x9e37_79b9)
                        ^ (i as u32).wrapping_mul(0x85eb_ca6b),
                );
                len *= 1.0 + (h * 2.0 - 1.0) * (fp.random_length / 100.0);
            }
            let len = len.clamp(0.5, crate::machine::MAX_STITCH_MM);
            anchors.push(anchor);
            tips.push((anchor.0 + nx * len, anchor.1 + ny * len));
        }
        // Satén en zigzag perpendicular a la línea: anclaje, punta, anclaje…
        if (c.x - anchors[0].0).abs() > 0.05 || (c.y - anchors[0].1).abs() > 0.05 {
            c.jump(anchors[0].0, anchors[0].1);
        }
        for i in 0..=n {
            if i % 2 == 0 {
                c.stitch(anchors[i].0, anchors[i].1);
            } else {
                c.stitch(tips[i].0, tips[i].1);
            }
        }
        // Corrida de anclaje justo sobre el borde, pisando los extremos del
        // satén. Las pasadas alternan el sentido (ida y vuelta).
        let run = resample(&anchors, fp.anchor_stitch.max(0.3));
        for pass in 0..fp.anchor_passes {
            let pts: Vec<(f32, f32)> = if pass % 2 == 0 {
                run.clone()
            } else {
                run.iter().rev().copied().collect()
            };
            if let Some(p0) = pts.first() {
                // Las pasadas alternas empiezan donde terminó la anterior:
                // solo hay salto si de verdad hay desplazamiento.
                if (c.x - p0.0).abs() > 0.05 || (c.y - p0.1).abs() > 0.05 {
                    c.jump(p0.0, p0.1);
                }
            }
            for p in pts.iter().skip(1) {
                c.stitch(p.0, p.1);
            }
        }
    }
}

/// Ruido determinista en 0-1. Sin estado global: el mismo objeto produce
/// siempre el mismo borde irregular entre recompilaciones.
fn hash01(mut x: u32) -> f32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    (x & 0x00ff_ffff) as f32 / 16_777_215.0
}

/// Semilla estable del objeto para los efectos con ruido. No usa la posición:
/// mover el objeto no cambia el dibujo del borde.
fn effect_seed(obj: &EmbObject) -> u32 {
    let mut h = 0x9e37_79b9u32 ^ (obj.kind as u32).wrapping_mul(0x85eb_ca6b);
    h ^= (obj.color as u32).wrapping_mul(0xc2b2_ae35);
    h ^= obj.group.wrapping_mul(0x27d4_eb2f);
    h ^= (obj.points.len() as u32).wrapping_mul(0x1656_67b1);
    for b in obj.text.bytes() {
        h = (h ^ b as u32).wrapping_mul(0x0100_0193);
    }
    for (a, b, v) in &obj.kerning {
        h = (h ^ *a as u32).wrapping_mul(0x0100_0193);
        h = (h ^ *b as u32).wrapping_mul(0x0100_0193);
        h ^= v.to_bits();
    }
    h
}

/// Ondula una polilínea con ruido suave (dos pasadas de media móvil) en la
/// dirección normal. Conserva el cierre: si el primer y el último punto
/// coinciden, el resultado también.
fn roughen(pts: &[(f32, f32)], amp: f32, seed: u32) -> Vec<(f32, f32)> {
    let n = pts.len();
    if n < 3 || amp <= 0.0 {
        return pts.to_vec();
    }
    let closed = (pts[0].0 - pts[n - 1].0).abs() < 1e-3
        && (pts[0].1 - pts[n - 1].1).abs() < 1e-3;
    let m = if closed { n - 1 } else { n };
    if m < 3 {
        return pts.to_vec();
    }
    let mut raw = Vec::with_capacity(m);
    for i in 0..m {
        raw.push(hash01(seed ^ (i as u32).wrapping_mul(0x85eb_ca6b)) * 2.0 - 1.0);
    }
    // Suavizado: si el ruido salta en cada punto el borde parece una sierra.
    let mut prev = raw.clone();
    {
        let mut next = Vec::with_capacity(m);
        for i in 0..m {
            let (a, c) = if closed {
                (prev[(i + m - 1) % m], prev[(i + 1) % m])
            } else {
                (prev[i.saturating_sub(1)], prev[(i + 1).min(m - 1)])
            };
            next.push((a + 2.0 * prev[i] + c) * 0.25);
        }
        prev = next;
    }
    // El suavizado recorta la amplitud; se normaliza para que la intensidad
    // pedida por el usuario se note de verdad.
    let peak = prev.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    if peak > 0.05 {
        for v in &mut prev {
            *v /= peak;
        }
    }
    let mut out = Vec::with_capacity(n);
    for i in 0..m {
        let p = pts[i];
        let (pa, pb) = if closed {
            (pts[(i + m - 1) % m], pts[(i + 1) % m])
        } else {
            (pts[i.saturating_sub(1)], pts[(i + 1).min(m - 1)])
        };
        let (tx, ty) = (pb.0 - pa.0, pb.1 - pa.1);
        let len = (tx * tx + ty * ty).sqrt().max(1e-6);
        let d = prev[i] * amp;
        out.push((p.0 - ty / len * d, p.1 + tx / len * d));
    }
    if closed {
        out.push(out[0]);
    }
    out
}

/// Borde «E-stitch»: zigzag con pares de pasadas largas y cortas alternas,
/// como los dientes de una «E» repetida.
fn emit_e_stitch(c: &mut Compiler, pts: &[(f32, f32)], step: f32, amp: f32, short: f32) {
    let spine = resample(pts, step.max(0.3));
    let n = spine.len();
    if n < 2 {
        return;
    }
    // Saltar al inicio: el primer diente no debe coserse desde el objeto
    // anterior.
    c.jump(spine[0].0, spine[0].1);
    let short = short.clamp(0.1, 0.95);
    let mut side = 1.0f32;
    for i in 0..n {
        let (tx, ty) = if i + 1 < n {
            (spine[i + 1].0 - spine[i].0, spine[i + 1].1 - spine[i].1)
        } else {
            (spine[i].0 - spine[i - 1].0, spine[i].1 - spine[i - 1].1)
        };
        let len = (tx * tx + ty * ty).sqrt().max(1e-6);
        let (nx, ny) = (-ty / len, tx / len);
        // Dos pasadas largas y dos cortas: peine simétrico a ambos lados.
        let a = if (i / 2) % 2 == 0 { amp } else { amp * short };
        c.stitch(spine[i].0 + nx * side * a, spine[i].1 + ny * side * a);
        side = -side;
    }
}

/// Satén «líquido»: la amplitud respira con una onda suave a lo largo del
/// recorrido, de modo que la columna se estrecha y ensancha.
fn emit_zigzag_liquid(c: &mut Compiler, pts: &[(f32, f32)], step: f32, amp: f32, depth: f32) {
    let spine = resample(pts, step.max(0.3));
    let n = spine.len();
    if n < 2 {
        return;
    }
    let depth = depth.clamp(0.05, 0.9);
    let lambda = 9.0f32; // mm por ciclo completo
    let mut run = 0.0f32;
    let mut side = 1.0f32;
    for i in 0..n {
        let (tx, ty) = if i + 1 < n {
            (spine[i + 1].0 - spine[i].0, spine[i + 1].1 - spine[i].1)
        } else {
            (spine[i].0 - spine[i - 1].0, spine[i].1 - spine[i - 1].1)
        };
        let len = (tx * tx + ty * ty).sqrt().max(1e-6);
        if i > 0 {
            run += len;
        }
        let (nx, ny) = (-ty / len, tx / len);
        let wave = 0.5 - 0.5 * (run * std::f32::consts::TAU / lambda).cos();
        let a = amp * (1.0 - depth * wave);
        c.stitch(spine[i].0 + nx * side * a, spine[i].1 + ny * side * a);
        side = -side;
    }
}

/// Emite el borde de un objeto aplicando el efecto activo. Los efectos de
/// borde actúan sobre la polilínea de entrada, nunca sobre `obj.points`, así
/// que la geometría editable queda intacta.
fn emit_border(
    c: &mut Compiler,
    obj: &EmbObject,
    pts: &[(f32, f32)],
    pattern: usize,
    den: f32,
    width: f32,
) {
    if obj.effect == Effect::Irregular {
        let rough = roughen(pts, obj.effect_amount.clamp(0.0, 3.0), effect_seed(obj));
        emit_border_shaped(c, Effect::None, 0.0, &rough, pattern, den, width);
    } else {
        emit_border_shaped(c, obj.effect, obj.effect_amount, pts, pattern, den, width);
    }
}

/// Igual que `emit_border` pero sin aplicar el ruido del borde irregular: se
/// usa cuando el contorno ya viene ondulado (lettering, que comparte la misma
/// silueta para trazo, relleno y contorno).
fn emit_border_shaped(
    c: &mut Compiler,
    effect: Effect,
    amount: f32,
    pts: &[(f32, f32)],
    pattern: usize,
    den: f32,
    width: f32,
) {
    if effect == Effect::EStitch {
        let amp = (width / 2.0).max(0.5);
        emit_e_stitch(c, pts, den.max(0.5), amp, amount);
    } else {
        emit_outline_motif(c, pts, pattern, den, width);
    }
}

/// Simula lentejuelas dentro de un relleno: rejilla hexagonal de discos, cada
/// uno con un anillo satén y (opcionalmente) una fijación en cruz. Los formatos
/// domésticos no llevan comandos de lentejuela, así que el resultado se cose
/// como puntadas normales.
fn compile_sequins(c: &mut Compiler, obj: &EmbObject, path: &[(f32, f32)]) {
    let d = obj.sequin_diameter.clamp(1.0, 12.0);
    let spacing = obj.sequin_spacing.clamp(0.0, 6.0);
    // Mínimo 2 mm de paso para no generar decenas de miles de discos.
    let step = (d + spacing).max(2.0);
    let rr = (d * 0.42).max(0.4);
    // El centro de cada disco se mantiene dentro del contorno y fuera de los
    // agujeros (que crecen con el radio de la lentejuela).
    let inset = inset_points(path, rr * 0.5);
    let area: Vec<(f32, f32)> = if inset.len() >= 3 { inset } else { path.to_vec() };
    let holes: Vec<Vec<(f32, f32)>> = obj
        .holes
        .iter()
        .filter(|h| h.len() >= 3)
        .map(|h| inset_points(h, -rr * 0.5))
        .filter(|h| h.len() >= 3)
        .collect();
    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for p in &area {
        min_x = min_x.min(p.0);
        max_x = max_x.max(p.0);
        min_y = min_y.min(p.1);
        max_y = max_y.max(p.1);
    }
    if !min_x.is_finite() || area.len() < 3 {
        return;
    }
    let row_h = (step * 0.87).max(0.9);
    let mut row = 0usize;
    let mut y = min_y + rr;
    while y <= max_y - rr + 0.001 {
        let offset = if row % 2 == 1 { step * 0.5 } else { 0.0 };
        let mut x = min_x + rr + offset;
        let mut col = 0usize;
        while x <= max_x - rr + 0.001 {
            let p = (x, y);
            let libre = point_in_polygon(p, &area)
                && !holes.iter().any(|h| point_in_polygon(p, h));
            if libre {
                let girado = obj.sequin_flip && (row + col) % 2 == 1;
                let ang0 = if girado {
                    std::f32::consts::FRAC_PI_6
                } else {
                    0.0
                };
                let ring: Vec<(f32, f32)> = (0..=20)
                    .map(|k| {
                        let a = ang0 + k as f32 * std::f32::consts::TAU / 20.0;
                        (x + a.cos() * rr, y + a.sin() * rr)
                    })
                    .collect();
                c.jump(x + rr * ang0.cos(), y + rr * ang0.sin());
                emit_zigzag(c, &ring, 0.5, (d * 0.13).clamp(0.25, 0.9));
                if obj.sequin_tack {
                    let t = (d * 0.3).max(0.35);
                    let (ax, ay) = if girado {
                        (
                            std::f32::consts::FRAC_PI_4.cos(),
                            std::f32::consts::FRAC_PI_4.sin(),
                        )
                    } else {
                        (1.0, 0.0)
                    };
                    c.stitch(x - ax * t, y - ay * t);
                    c.stitch(x + ax * t, y + ay * t);
                    c.stitch(x - ay * t, y + ax * t);
                    c.stitch(x + ay * t, y - ax * t);
                }
            }
            x += step;
            col += 1;
        }
        y += row_h;
        row += 1;
    }
}

/// Rellenos especiales que no usan tatami: aplique, punto de cruz y encaje.
fn compile_special_fill(c: &mut Compiler, obj: &EmbObject, path: &[(f32, f32)]) {
    match obj.effect {
        Effect::Applique => compile_applique(c, obj, path),
        Effect::CrossStitch => compile_cross_stitch(c, obj, path),
        Effect::Fsl => compile_fsl(c, obj, path),
        _ => {}
    }
}

/// Aplique: guía de colocación, hilván en zigzag y borde satén alrededor de la
/// pieza. El relleno interior (si está activo) se cose más abierto para que la
/// tela de la pieza se vea.
fn compile_applique(c: &mut Compiler, obj: &EmbObject, path: &[(f32, f32)]) {
    let border = obj.effect_amount.clamp(1.0, 8.0);
    // 1. Línea de colocación 2 mm por fuera del contorno (corrida fina).
    let place = inset_points(path, -2.0);
    if place.len() >= 3 {
        let mut ring = place.clone();
        ring.push(place[0]);
        emit_outline_motif(c, &ring, 0, 4.0, 0.4);
    }
    // 2. Hilván en zigzag sobre el borde: fija la tela antes del satén.
    let mut ring = path.to_vec();
    ring.push(path[0]);
    emit_zigzag(c, &ring, 0.9, 0.7);
    // 3. Borde satén (dos pasadas, una por cada lado del contorno).
    emit_outline_motif(c, &ring, 4, 0.35, border);
    for hole in obj.holes.iter().filter(|h| h.len() >= 3) {
        let mut ring = hole.clone();
        ring.push(hole[0]);
        emit_outline_motif(c, &ring, 4, 0.35, border);
    }
    // 4. Relleno opcional de la pieza, más separado de lo normal.
    if obj.fill_on {
        let inner = inset_points(path, border * 0.5 + 0.3);
        if inner.len() >= 3 {
            fill_layer(
                c,
                &inner,
                obj.angle.to_radians(),
                (obj.density * 1.6).max(0.9),
                0,
                None,
                0.0,
            );
        }
    }
}

/// Punto de cruz: rejilla de aspas del tamaño de `effect_amount` (mm).
fn compile_cross_stitch(c: &mut Compiler, obj: &EmbObject, path: &[(f32, f32)]) {
    let cell = obj.effect_amount.clamp(1.2, 6.0);
    let inset = (cell * 0.12).min(0.5);
    let area = inset_points(path, inset);
    let area = if area.len() >= 3 { area } else { path.to_vec() };
    let holes: Vec<Vec<(f32, f32)>> = obj
        .holes
        .iter()
        .filter(|h| h.len() >= 3)
        .map(|h| inset_points(h, -inset))
        .filter(|h| h.len() >= 3)
        .collect();
    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for p in &area {
        min_x = min_x.min(p.0);
        max_x = max_x.max(p.0);
        min_y = min_y.min(p.1);
        max_y = max_y.max(p.1);
    }
    if !min_x.is_finite() || area.len() < 3 {
        return;
    }
    let half = cell * 0.42;
    let mut y = min_y + cell * 0.5;
    while y <= max_y - cell * 0.5 + 0.001 {
        let mut x = min_x + cell * 0.5;
        while x <= max_x - cell * 0.5 + 0.001 {
            let p = (x, y);
            if point_in_polygon(p, &area) && !holes.iter().any(|h| point_in_polygon(p, h)) {
                c.jump(x - half, y - half);
                for (ax, ay, bx, by) in [
                    (x - half, y - half, x + half, y + half),
                    (x - half, y + half, x + half, y - half),
                ] {
                    // Dos pasadas paralelas por brazo: cubre el hilo y el aspa
                    // se lee como una X de punto de cruz.
                    let dx = bx - ax;
                    let dy = by - ay;
                    let len = (dx * dx + dy * dy).sqrt().max(1e-3);
                    let nx = -dy / len * 0.28;
                    let ny = dx / len * 0.28;
                    for s in [-1.0_f32, 1.0] {
                        c.stitch(ax + nx * s, ay + ny * s);
                        c.stitch(bx + nx * s, by + ny * s);
                    }
                }
            }
            x += cell;
        }
        y += cell;
    }
}

/// Encaje de hilo libre: borde satén denso y celosía de barras finas, pensada
/// para coserse sobre estabilizador hidrosoluble y quedar como encaje.
fn compile_fsl(c: &mut Compiler, obj: &EmbObject, path: &[(f32, f32)]) {
    let gap = obj.effect_amount.clamp(1.5, 10.0);
    let mut ring = path.to_vec();
    ring.push(path[0]);
    // Borde: satén denso + corrida de refuerzo.
    emit_outline_motif(c, &ring, 4, 0.3, 1.6);
    emit_outline_motif(c, &ring, 0, 1.0, 0.4);
    for hole in obj.holes.iter().filter(|h| h.len() >= 3) {
        let mut ring = hole.clone();
        ring.push(hole[0]);
        emit_outline_motif(c, &ring, 4, 0.3, 1.6);
    }
    // Zona de celosía: interior separado 1.8 mm del borde.
    let area = inset_points(path, 1.8);
    let area = if area.len() >= 3 { area } else { path.to_vec() };
    if area.len() < 3 {
        return;
    }
    let holes: Vec<Vec<(f32, f32)>> = obj
        .holes
        .iter()
        .filter(|h| h.len() >= 3)
        .map(|h| inset_points(h, -1.8))
        .filter(|h| h.len() >= 3)
        .collect();
    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for p in &area {
        min_x = min_x.min(p.0);
        max_x = max_x.max(p.0);
        min_y = min_y.min(p.1);
        max_y = max_y.max(p.1);
    }
    if !min_x.is_finite() {
        return;
    }
    let cx = (min_x + max_x) * 0.5;
    let cy = (min_y + max_y) * 0.5;
    let radius = ((max_x - min_x).hypot(max_y - min_y)) * 0.5 + gap;
    // Tres familias de barras a 60°, como una celosía de encaje.
    for k in 0..3 {
        let ang = obj.angle.to_radians() + k as f32 * std::f32::consts::PI / 3.0;
        let (ux, uy) = (ang.cos(), ang.sin());
        let (nx, ny) = (-uy, ux);
        let mut d = -radius;
        while d <= radius {
            let (ox, oy) = (cx + nx * d, cy + ny * d);
            let mut run: Vec<(f32, f32)> = Vec::new();
            let steps = (radius * 2.0 / 0.8).ceil() as usize;
            for i in 0..=steps {
                let t = -radius + i as f32 * 0.8;
                let p = (ox + ux * t, oy + uy * t);
                let inside = point_in_polygon(p, &area)
                    && !holes.iter().any(|h| point_in_polygon(p, h));
                if inside {
                    run.push(p);
                } else if run.len() >= 2 {
                    emit_zigzag(c, &run, 0.7, 0.4);
                    run.clear();
                } else {
                    run.clear();
                }
            }
            if run.len() >= 2 {
                emit_zigzag(c, &run, 0.7, 0.4);
            }
            d += gap;
        }
    }
}

/// Emite sobre una polilínea el motivo de contorno de la paleta.
/// Índices (coinciden con `draw_stitch_sample`, fila Contornos):
/// 0 corrida · 1 triple · 2 ida-vuelta (bean 2x) · 3 zigzag ·
/// 4 satén (zigzag apretado) · 5 bean 3x (ida-vuelta-ida) ·
/// 6 punteado · 7 cadena · 8 líneas dobles · 9 onda · 10 bean 4x ·
/// 11 trenza.
fn emit_outline_motif(c: &mut Compiler, pts: &[(f32, f32)], pattern: usize, density: f32, width: f32) {
    let amp = (width / 2.0).max(0.5);
    // Saltar al inicio del contorno: sin esto, el primer tramo se cose desde
    // el final del contorno anterior (huecos de letras, pasadas paralelas…).
    if let Some(p0) = pts.first() {
        c.jump(p0.0, p0.1);
    }
    match pattern % 12 {
        1 => {
            // Triple: 3 pasadas completas.
            for _ in 0..3 {
                for p in resample(pts, density.max(0.5)) {
                    c.stitch(p.0, p.1);
                }
                if let Some(first) = pts.first() {
                    c.jump(first.0, first.1);
                }
            }
        }
        2 => {
            // Bean 2x: cada tramo ida-vuelta.
            let p = resample(pts, density.max(0.5));
            for w in p.windows(2) {
                c.stitch(w[1].0, w[1].1);
                c.stitch(w[0].0, w[0].1);
            }
        }
        3 => emit_zigzag(c, pts, density, amp),
        4 => emit_zigzag(c, pts, 1.2, amp), // satén: paso apretado fijo
        5 => {
            // Bean 3x: ida-vuelta-ida por tramo.
            let p = resample(pts, density.max(0.5));
            for w in p.windows(2) {
                c.stitch(w[1].0, w[1].1);
                c.stitch(w[0].0, w[0].1);
                c.stitch(w[1].0, w[1].1);
            }
        }
        6 => {
            // Punteado: puntada corta, salto, puntada…
            let p = resample(pts, (density * 1.5).max(1.0));
            for (k, q) in p.iter().enumerate() {
                if k % 2 == 0 {
                    c.stitch(q.0, q.1);
                } else {
                    c.jump(q.0, q.1);
                }
            }
        }
        7 => {
            // Cadena: lazos pequeños encadenados cada 2·density.
            let rad = (amp * 0.45).max(0.4).min(density * 0.9);
            let p = resample(pts, (density * 2.0).max(1.5));
            for (k, q) in p.iter().enumerate() {
                if k == 0 {
                    c.jump(q.0, q.1);
                }
                let n = 8;
                for s in 0..=n {
                    let a = s as f32 * std::f32::consts::TAU / n as f32;
                    c.stitch(q.0 + rad * a.cos(), q.1 + rad * a.sin());
                }
            }
        }
        8 => {
            // Líneas dobles: dos pasadas paralelas (±den/6).
            for off in [-density / 6.0, density / 6.0] {
                let op = offset_path(pts, off);
                for q in resample(&op, density.max(0.5)) {
                    c.stitch(q.0, q.1);
                }
                if let Some(first) = pts.first() {
                    c.jump(first.0, first.1 + off);
                }
            }
        }
        9 => {
            // Onda: sinusoidal a lo largo del trazó (longitud 2·density).
            let spine = resample(pts, (density / 2.0).max(0.4));
            let n = spine.len();
            for (k, q) in spine.iter().enumerate() {
                let (tx, ty) = if k + 1 < n {
                    (spine[k + 1].0 - q.0, spine[k + 1].1 - q.1)
                } else if k > 0 {
                    (q.0 - spine[k - 1].0, q.1 - spine[k - 1].1)
                } else {
                    (1.0, 0.0)
                };
                let len = (tx * tx + ty * ty).sqrt().max(1e-6);
                let (nx, ny) = (-ty / len, tx / len);
                let ph = k as f32 * std::f32::consts::PI / 2.0;
                let off = ph.sin() * amp * 0.6;
                c.stitch(q.0 + nx * off, q.1 + ny * off);
            }
        }
        10 => {
            // Bean 4x: ida-vuelta-ida-vuelta por tramo.
            let p = resample(pts, density.max(0.5));
            for w in p.windows(2) {
                c.stitch(w[1].0, w[1].1);
                c.stitch(w[0].0, w[0].1);
                c.stitch(w[1].0, w[1].1);
                c.stitch(w[0].0, w[0].1);
            }
        }
        11 => {
            // Trenza: tres pasadas paralelas separadas ±2·amp/3.
            for off in [-amp * 2.0 / 3.0, 0.0, amp * 2.0 / 3.0] {
                let op = offset_path(pts, off);
                for q in resample(&op, density.max(0.5)) {
                    c.stitch(q.0, q.1);
                }
                if let Some(first) = pts.first() {
                    c.jump(first.0, first.1 + off);
                }
            }
        }
        _ => {
            // Corrida simple.
            for p in resample(pts, density.max(0.5)) {
                c.stitch(p.0, p.1);
            }
        }
    }
}

/// Desplaza una polilínea `off` mm perpendicular a su tangente local.
fn offset_path(pts: &[(f32, f32)], off: f32) -> Vec<(f32, f32)> {
    let n = pts.len();
    if n < 2 || off == 0.0 {
        return pts.to_vec();
    }
    pts.iter()
        .enumerate()
        .map(|(i, p)| {
            let (tx, ty) = if i + 1 < n {
                (pts[i + 1].0 - p.0, pts[i + 1].1 - p.1)
            } else {
                (p.0 - pts[i - 1].0, p.1 - pts[i - 1].1)
            };
            let len = (tx * tx + ty * ty).sqrt().max(1e-6);
            (p.0 - ty / len * off, p.1 + tx / len * off)
        })
        .collect()
}

/// Emite una cuerda de relleno (en espacio rotado, y fijo) según el motivo.
/// 0 paralelo · 3 líneas dobles · 4 zigzag · 5 ondas · 6 puntos ·
/// 7 tramos · 8 escalera · 9 doble onda · 10 paralelo (con ángulos
/// 0/45/90 desde el caller) · 11 espiga. Los motivos «cruzado» y
/// «diagonal» se logran llamando a `fill_layer` con ángulos extra.
fn emit_fill_chord(
    c: &mut Compiler,
    x1: f32,
    x2: f32,
    y: f32,
    fwd: bool,
    ca: f32,
    sa: f32,
    den: f32,
    motif: usize,
    step: Option<f32>,
    flex: f32,
) {
    // Contra-rotación +α al emitir (Y hacia arriba).
    let rot = |x: f32, y: f32| (x * ca - y * sa, x * sa + y * ca);
    let (a, b) = if fwd { (x1, x2) } else { (x2, x1) };
    match motif % 13 {
        3 => {
            // Líneas dobles: dos pasadas paralelas (±den/6).
            let off = den / 6.0;
            let (j1, s1) = rot(a, y - off);
            c.jump(j1, s1);
            let (j2, s2) = rot(b, y - off);
            c.stitch(j2, s2);
            let (j3, s3) = rot(b, y + off);
            c.jump(j3, s3);
            let (j4, s4) = rot(a, y + off);
            c.stitch(j4, s4);
        }
        4 => {
            // Zigzag a lo largo de la cuerda.
            let (sx, sy) = rot(a, y);
            c.jump(sx, sy);
            let n = ((b - a).abs() / den).ceil().max(1.0) as usize;
            let mut side = 1.0f32;
            for k in 1..=n {
                let t = a + (b - a) * k as f32 / n as f32;
                let (px, py) = rot(t, y + side * den * 0.35);
                c.stitch(px, py);
                side = -side;
            }
        }
        5 => {
            // Onda sinusoidal a lo largo de la cuerda (longitud de onda 2·den).
            let (sx, sy) = rot(a, y);
            c.jump(sx, sy);
            let n = ((b - a).abs() / (den / 2.0)).ceil().max(2.0) as usize;
            for k in 1..=n {
                let t = a + (b - a) * k as f32 / n as f32;
                let ph = (t - a) * std::f32::consts::PI / den.max(0.5);
                let (px, py) = rot(t, y + ph.sin() * den * 0.35);
                c.stitch(px, py);
            }
        }
        6 => {
            // Puntos: rombitos diminutos cada 2·den a lo largo de la cuerda.
            let (sx, sy) = rot(a, y);
            c.jump(sx, sy);
            let n = ((b - a).abs() / (den * 2.0)).ceil().max(1.0) as usize;
            let d = 0.35;
            for k in 0..n {
                let t = a + (b - a) * (k as f32 + 0.5) / n as f32;
                let w = [(0.0, 0.0), (d, d), (2.0 * d, 0.0), (d, -d)];
                for (dx, dy) in w {
                    let (px, py) = rot(t + dx - d, y + dy);
                    c.stitch(px, py);
                }
            }
        }
        7 => {
            // Tramos: puntada den·1.5, salto den·0.5, repetir.
            let (sx, sy) = rot(a, y);
            c.jump(sx, sy);
            let total = (b - a).abs();
            let period = den * 2.0;
            let n = (total / period).ceil().max(1.0) as usize;
            for k in 0..n {
                let t0 = a + (b - a) * (k as f32 / n as f32);
                let t1 = a + (b - a) * (((k as f32 + 0.75) / n as f32).min(1.0));
                let (sx2, sy2) = rot(t0, y);
                c.jump(sx2, sy2);
                let (px, py) = rot(t1, y);
                c.stitch(px, py);
            }
        }
        8 => {
            // Escalera: ticks perpendiculares alternando a cada lado.
            let (sx, sy) = rot(a, y);
            c.jump(sx, sy);
            let n = ((b - a).abs() / den).ceil().max(1.0) as usize;
            let mut side = 1.0f32;
            for k in 0..=n {
                let t = a + (b - a) * k as f32 / n as f32;
                let (px, py) = rot(t, y + side * den * 0.3);
                c.stitch(px, py);
                let (bx, by) = rot(t, y);
                c.stitch(bx, by);
                side = -side;
            }
        }
        9 => {
            // Doble onda: dos senos en contrafase (efecto trenzado).
            for phase in [0.0, std::f32::consts::PI] {
                let (sx, sy) = rot(a, y);
                c.jump(sx, sy);
                let n = ((b - a).abs() / (den / 2.0)).ceil().max(2.0) as usize;
                for k in 1..=n {
                    let t = a + (b - a) * k as f32 / n as f32;
                    let ph = (t - a) * std::f32::consts::PI / den.max(0.5) + phase;
                    let (px, py) = rot(t, y + ph.sin() * den * 0.35);
                    c.stitch(px, py);
                }
            }
        }
        11 => {
            // Espiga: chevrones agudos (semionda den·0.5, amplitud den·0.5).
            let (sx, sy) = rot(a, y);
            c.jump(sx, sy);
            let n = ((b - a).abs() / (den * 0.5)).ceil().max(2.0) as usize;
            for k in 1..=n {
                let t = a + (b - a) * k as f32 / n as f32;
                let ph = (t - a) * std::f32::consts::PI / (den * 0.5).max(0.3);
                let (px, py) = rot(t, y + ph.abs().sin() * den * 0.5);
                c.stitch(px, py);
            }
        }
        12 => {
            // Florentine: espina de pez. Tramos largos y cortos alternos con
            // media vuelta sobre la cuerda; el lado alterna en cada pasada.
            let (jx, jy) = rot(a, y);
            c.jump(jx, jy);
            let seg = (den * 2.0).max(1.0);
            let n = ((b - a).abs() / seg).ceil().max(1.0) as usize;
            let mut side = if fwd { 1.0 } else { -1.0 };
            let mut t0 = a;
            for k in 0..n {
                let t1 = a + (b - a) * (k as f32 + 1.0) / n as f32;
                let tm = (t0 + t1) * 0.5;
                let (px, py) = rot(t1, y + side * den * 0.32);
                c.stitch(px, py);
                let (mx, my) = rot(tm, y - side * den * 0.32);
                c.stitch(mx, my);
                t0 = t1;
                side = -side;
            }
        }
        _ => {
            // Paralelo simple. Con `step`, la cuerda se cose por tramos cortos
            // (puntada de base) en vez de una sola puntada larga.
            let (jx, jy) = rot(a, y);
            c.jump(jx, jy);
            // División flexible: corta la pasada en bloques con un desfase que
            // depende de la fila; así las uniones no forman una línea recta y
            // el relleno no cose travesías largas de lado a lado.
            if flex > 0.5 && (b - a).abs() > flex * 1.2 {
                let lo = a.min(b);
                let hi = a.max(b);
                let len = hi - lo;
                let n = (len / flex).ceil().max(1.0) as usize;
                let mut cuts = Vec::with_capacity(n + 1);
                cuts.push(lo);
                for k in 1..n {
                    let base = lo + len * k as f32 / n as f32;
                    let stagger = (y * 0.37 + k as f32 * 1.9).sin() * flex * 0.35;
                    let last = *cuts.last().unwrap_or(&lo);
                    cuts.push((base + stagger).clamp(last + 0.4, hi - 0.4));
                }
                cuts.push(hi);
                for w in cuts.windows(2) {
                    if w[1] - w[0] <= 0.05 {
                        continue;
                    }
                    let (s, e) = if fwd { (w[0], w[1]) } else { (w[1], w[0]) };
                    let (sx, sy) = rot(s, y);
                    c.jump(sx, sy);
                    if let Some(st) = step {
                        let st = st.max(0.5);
                        let m = ((e - s).abs() / st).ceil().max(1.0) as usize;
                        for q in 1..=m {
                            let t = s + (e - s) * q as f32 / m as f32;
                            let (px, py) = rot(t, y);
                            c.stitch(px, py);
                        }
                    } else {
                        let (px, py) = rot(e, y);
                        c.stitch(px, py);
                    }
                }
                return;
            }
            if let Some(s) = step {
                let s = s.max(0.5);
                let n = ((b - a).abs() / s).ceil().max(1.0) as usize;
                for k in 1..=n {
                    let t = a + (b - a) * k as f32 / n as f32;
                    let (px, py) = rot(t, y);
                    c.stitch(px, py);
                }
            } else {
                let (sx, sy) = rot(b, y);
                c.stitch(sx, sy);
            }
        }
    }
}

/// Una capa de relleno por líneas paralelas (scanline) al ángulo `alpha`.
/// Reproduce exactamente el barrido clásico; la textura la pone `motif`.
fn fill_layer(
    c: &mut Compiler,
    poly: &[(f32, f32)],
    alpha: f32,
    den: f32,
    motif: usize,
    step: Option<f32>,
    flex: f32,
) {
    let (ca, sa) = (alpha.cos(), alpha.sin());
    let rp: Vec<(f32, f32)> = poly
        .iter()
        .map(|(x, y)| (x * ca + y * sa, -x * sa + y * ca))
        .collect();
    let ymin = rp.iter().map(|p| p.1).fold(f32::MAX, f32::min);
    let ymax = rp.iter().map(|p| p.1).fold(f32::MIN, f32::max);
    let mut flip = false;
    let mut y = ymin + den * 0.5;
    while y < ymax {
        let xs = scanline_chords(&rp, y);
        let pairs = xs.chunks(2).filter(|c| c.len() == 2);
        let ordered: Vec<Vec<f32>> = if flip {
            pairs.rev().map(|c| c.to_vec()).collect()
        } else {
            pairs.map(|c| c.to_vec()).collect()
        };
        for pair in ordered {
            emit_fill_chord(c, pair[0], pair[1], y, !flip, ca, sa, den, motif, step, flex);
            flip = !flip;
        }
        y += den;
    }
}

/// Relleno par-impar de una forma con varios contornos (glifos con huecos).
/// Las cuerdas se obtienen de todos los contornos a la vez y se emparejan
/// por orden de X, de modo que los huecos de «O», «A», «ñ»… quedan vacíos.
fn fill_layer_contours(
    c: &mut Compiler,
    contours: &[Vec<(f32, f32)>],
    alpha: f32,
    den: f32,
    motif: usize,
    step: Option<f32>,
    flex: f32,
) {
    if contours.is_empty() {
        return;
    }
    let (ca, sa) = (alpha.cos(), alpha.sin());
    let rps: Vec<Vec<(f32, f32)>> = contours
        .iter()
        .map(|p| p.iter().map(|&(x, y)| (x * ca + y * sa, -x * sa + y * ca)).collect())
        .collect();
    let ymin = rps.iter().flatten().map(|p| p.1).fold(f32::MAX, f32::min);
    let ymax = rps.iter().flatten().map(|p| p.1).fold(f32::MIN, f32::max);
    if !ymin.is_finite() || !ymax.is_finite() {
        return;
    }
    let mut flip = false;
    let mut y = ymin + den * 0.5;
    while y < ymax {
        let mut xs: Vec<f32> = Vec::new();
        for rp in &rps {
            xs.extend(scanline_chords(rp, y));
        }
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let pairs: Vec<(f32, f32)> = xs
            .chunks_exact(2)
            .map(|p| (p[0], p[1]))
            .filter(|(a, b)| b - a > 0.03)
            .collect();
        let ordered: Vec<(f32, f32)> = if flip {
            pairs.into_iter().rev().collect()
        } else {
            pairs
        };
        for (x1, x2) in ordered {
            emit_fill_chord(c, x1, x2, y, !flip, ca, sa, den, motif, step, flex);
            flip = !flip;
        }
        y += den;
    }
}

/// Rellena los contornos de un glifo agrupándolos por anidamiento: cada
/// contorno exterior con sus huecos (contadores) se rellena por separado.
/// Sin esto, un barrido a 45° puede emparejar el acento con la letra y dejar
/// una línea de puntada entre ambos.
fn fill_glyph_contours(
    c: &mut Compiler,
    contours: &[Vec<(f32, f32)>],
    alpha: f32,
    den: f32,
    motif: usize,
    step: Option<f32>,
    flex: f32,
) {
    let n = contours.len();
    if n == 0 {
        return;
    }
    let mut depth = vec![0usize; n];
    for (i, ct) in contours.iter().enumerate() {
        let p = ct[0];
        for (j, other) in contours.iter().enumerate() {
            if i != j && point_in_polygon(p, other) {
                depth[i] += 1;
            }
        }
    }
    let mut assigned = vec![false; n];
    for i in 0..n {
        if assigned[i] || depth[i] % 2 != 0 {
            continue;
        }
        let mut group = vec![contours[i].clone()];
        assigned[i] = true;
        for j in 0..n {
            if assigned[j] || depth[j] != depth[i] + 1 {
                continue;
            }
            if point_in_polygon(contours[j][0], &contours[i]) {
                group.push(contours[j].clone());
                assigned[j] = true;
            }
        }
        fill_layer_contours(c, &group, alpha, den, motif, step, flex);
    }
    for i in 0..n {
        if !assigned[i] {
            fill_layer_contours(c, &contours[i..=i], alpha, den, motif, step, flex);
        }
    }
}

// ── Lettering con fuentes TTF incrustadas ──────────────────────────────

fn flatten_quad(a: Point, c: Point, b: Point, n: usize) -> Vec<Point> {
    (1..=n)
        .map(|k| {
            let t = k as f32 / n as f32;
            let u = 1.0 - t;
            Point {
                x: u * u * a.x + 2.0 * u * t * c.x + t * t * b.x,
                y: u * u * a.y + 2.0 * u * t * c.y + t * t * b.y,
            }
        })
        .collect()
}

fn flatten_cubic(a: Point, c1: Point, c2: Point, b: Point, n: usize) -> Vec<Point> {
    (1..=n)
        .map(|k| {
            let t = k as f32 / n as f32;
            let u = 1.0 - t;
            Point {
                x: u * u * u * a.x + 3.0 * u * u * t * c1.x + 3.0 * u * t * t * c2.x + t * t * t * b.x,
                y: u * u * u * a.y + 3.0 * u * u * t * c1.y + 3.0 * u * t * t * c2.y + t * t * t * b.y,
            }
        })
        .collect()
}

/// Convierte el contorno de un glifo a polilíneas en mm (Y hacia arriba).
fn glyph_contours(
    font: &FontRef,
    gid: GlyphId,
    ox: f32,
    baseline: f32,
    scale: f32,
) -> Vec<Vec<(f32, f32)>> {
    let outline = match font.outline(gid) {
        Some(o) => o,
        None => return Vec::new(),
    };
    let map = |p: Point| (ox + p.x * scale, baseline + p.y * scale);
    let mut contours: Vec<Vec<(f32, f32)>> = Vec::new();
    let mut cur: Vec<(f32, f32)> = Vec::new();
    let mut last: Option<Point> = None;
    for curve in &outline.curves {
        let (start, pts): (Point, Vec<Point>) = match *curve {
            OutlineCurve::Line(a, b) => (a, vec![b]),
            OutlineCurve::Quad(a, c, b) => (a, flatten_quad(a, c, b, 10)),
            OutlineCurve::Cubic(a, c1, c2, b) => (a, flatten_cubic(a, c1, c2, b, 14)),
        };
        if let Some(prev) = last {
            let jump = (prev.x - start.x).abs() > 1e-3 || (prev.y - start.y).abs() > 1e-3;
            if jump {
                if cur.len() >= 3 {
                    contours.push(std::mem::take(&mut cur));
                } else {
                    cur.clear();
                }
            }
        }
        if cur.is_empty() {
            cur.push(map(start));
        }
        for p in pts {
            cur.push(map(p));
            last = Some(p);
        }
    }
    if cur.len() >= 3 {
        if let (Some(&f), Some(&l)) = (cur.first(), cur.last()) {
            if (f.0 - l.0).abs() > 1e-3 || (f.1 - l.1).abs() > 1e-3 {
                cur.push(f);
            }
        }
        contours.push(cur);
    }
    contours
}

/// Lettering real: glifos TTF → relleno par-impar + contorno de puntada.
fn compile_lettering(c: &mut Compiler, obj: &EmbObject) {
    let data = font_bytes(obj.font);
    let font = data
        .as_ref()
        .and_then(|b| FontRef::try_from_slice(b.as_slice()).ok());
    let font = match font {
        Some(f) => f,
        None => {
            compile_lettering_bitmap(c, obj);
            return;
        }
    };
    // Altura de mayúscula de la fuente (coordenadas TTF: Y hacia arriba;
    // la línea base está en y=0 y los descendentes en y negativo).
    let cap_units = match font.outline(font.glyph_id('H')) {
        Some(o) => (o.bounds.min.y - o.bounds.max.y).abs().max(1.0),
        None => font.ascent_unscaled().max(1.0),
    };
    let size = obj.size.max(1.0);
    let scale = size / cap_units;
    let den = obj.density.clamp(0.2, 1.5);
    // Cualquier línea base (curva editable, envolvente, onda o arco) se
    // resuelve aquí; el texto recto sigue por el trazado de siempre.
    if let Some(path) = obj.text_path() {
        compile_lettering_path(c, obj, &font, scale, den, &path);
        return;
    }
    let (x_start, y_top) = obj.points.first().copied().unwrap_or((0.0, 0.0));
    let mut pen_x = x_start;
    let mut baseline = y_top - size + obj.baseline;
    let mut prev: Option<(char, GlyphId)> = None;
    for ch in obj.text.chars() {
        if ch == '\n' {
            pen_x = x_start;
            baseline -= size * 1.45;
            prev = None;
            continue;
        }
        let gid = font.glyph_id(ch);
        if let Some((pc, pg)) = prev {
            pen_x += font.kern_unscaled(pg, gid) * scale + obj.pair_kern(pc, ch);
        }
        prev = Some((ch, gid));
        let contours = glyph_contours(&font, gid, pen_x, baseline, scale);
        emit_lettering_contours(c, obj, &contours, den);
        pen_x += font.h_advance_unscaled(gid) * scale + obj.letter_spacing;
    }
}

/// Coloca los glifos a lo largo de la envolvente del objeto. La ruta es la
/// línea base: cada punto del glifo se mapea por longitud de arco y se gira
/// con la tangente, de modo que el texto sigue curvas reales.
fn compile_lettering_path(
    c: &mut Compiler,
    obj: &EmbObject,
    font: &FontRef,
    scale: f32,
    den: f32,
    path: &[(f32, f32)],
) {
    let size = obj.size.max(1.0);
    for (line_idx, line) in obj.text.split('\n').enumerate() {
        let width = measure_text_with(line, size, obj.font, obj.letter_spacing, &obj.kerning);
        if width <= 1e-4 {
            continue;
        }
        let normal_shift = -(line_idx as f32) * size * 1.45;
        let mut pen = 0.0f32;
        let mut prev: Option<(char, GlyphId)> = None;
        for ch in line.chars() {
            let gid = font.glyph_id(ch);
            if let Some((pc, pg)) = prev {
                pen += font.kern_unscaled(pg, gid) * scale + obj.pair_kern(pc, ch);
            }
            prev = Some((ch, gid));
            let base = glyph_contours(font, gid, 0.0, 0.0, scale);
            let placed: Vec<Vec<(f32, f32)>> = base
                .iter()
                .map(|ct| {
                    ct.iter()
                        .map(|p| {
                            let t = ((pen + p.0) / width).clamp(0.0, 1.0);
                            let (bp, ang) = envelope_frame(path, t);
                            let (s, co) = ang.sin_cos();
                            let off = p.1 + obj.baseline + normal_shift;
                            (bp.0 - s * off, bp.1 + co * off)
                        })
                        .collect()
                })
                .collect();
            emit_lettering_contours(c, obj, &placed, den);
            pen += font.h_advance_unscaled(gid) * scale + obj.letter_spacing;
        }
    }
}

/// Ajustes para rellenar un contorno con líneas de texto.
#[derive(Clone, Debug, PartialEq)]
pub struct TextFillOptions {
    /// Texto base; se repite en cada línea si `repeat` está activo.
    pub text: String,
    /// Índice de fuente en `FONT_NAMES`.
    pub font: usize,
    /// Altura de letra en mm.
    pub size: f32,
    /// Paso vertical como múltiplo de la altura (1.2–2.5).
    pub line_step: f32,
    /// Densidad de puntada.
    pub density: f32,
    /// Índice de hilo.
    pub color: usize,
    /// Repetir el texto hasta llenar el ancho del contorno.
    pub repeat: bool,
}

impl Default for TextFillOptions {
    fn default() -> Self {
        TextFillOptions {
            text: t("TEXTO").into(),
            font: 0,
            size: 7.0,
            line_step: 1.35,
            density: 1.0,
            color: 0,
            repeat: true,
        }
    }
}

/// Rellena un contorno (con agujeros) con líneas de lettering. Cada línea se
/// estira o comprime horizontalmente para encajar en el hueco disponible a esa
/// altura, de modo que el bloque de texto toma la silueta de la figura. No se
/// añade ninguna imagen: el contorno solo sirve de plantilla.
pub fn text_fill_objects(
    outer: &[(f32, f32)],
    holes: &[Vec<(f32, f32)>],
    opts: &TextFillOptions,
) -> Vec<EmbObject> {
    let base = opts.text.lines().next().unwrap_or("").trim();
    if outer.len() < 3 || base.is_empty() {
        return Vec::new();
    }
    // Centrar la figura en el origen para que el bloque quede en el lienzo.
    let mut outer = outer.to_vec();
    let mut holes: Vec<Vec<(f32, f32)>> = holes
        .iter()
        .filter(|h| h.len() >= 3)
        .cloned()
        .collect();
    let (mut min_x, mut min_y, mut max_x, mut max_y) =
        (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for p in &outer {
        min_x = min_x.min(p.0);
        min_y = min_y.min(p.1);
        max_x = max_x.max(p.0);
        max_y = max_y.max(p.1);
    }
    let (cx, cy) = ((min_x + max_x) * 0.5, (min_y + max_y) * 0.5);
    for p in outer.iter_mut().chain(holes.iter_mut().flatten()) {
        p.0 -= cx;
        p.1 -= cy;
    }
    let top = max_y - cy;
    let bottom = min_y - cy;
    let size = opts.size.clamp(2.0, 40.0);
    let step = (size * opts.line_step.clamp(1.05, 2.5)).max(size + 1.0);
    let mut out = Vec::new();
    let mut baseline = top - size;
    let mut guard = 0usize;
    while baseline >= bottom - 0.01 && guard < 400 {
        guard += 1;
        let y_mid = baseline + size * 0.5;
        let mut polys: Vec<&[(f32, f32)]> = vec![outer.as_slice()];
        polys.extend(holes.iter().map(|h| h.as_slice()));
        for (a, b) in horizontal_intervals(&polys, y_mid) {
            let span = b - a;
            if span < size * 0.6 {
                continue;
            }
            let inset = (size * 0.12).min(span * 0.08);
            let (x0, x1) = (a + inset, b - inset);
            if x1 - x0 < size * 0.5 {
                continue;
            }
            let text = fill_line_text(base, size, opts.font, x1 - x0, opts.repeat);
            let mut o = EmbObject::open(ObjKind::Lettering, vec![(x0, baseline + size)], opts.color);
            o.text = text;
            o.font = opts.font;
            o.size = size;
            o.density = opts.density.clamp(0.2, 2.5);
            // La envolvente de dos puntos reparte las letras por el hueco:
            // el texto se comprime o se estira horizontalmente.
            o.envelope = vec![(x0, baseline), (x1, baseline)];
            out.push(o);
        }
        baseline -= step;
    }
    out
}

/// Texto de una línea, repetido con espacios hasta cubrir el ancho disponible.
fn fill_line_text(text: &str, size: f32, font: usize, width: f32, repeat: bool) -> String {
    let base = text.trim();
    if !repeat {
        return base.to_string();
    }
    let mut line = base.to_string();
    let mut n = 1usize;
    while measure_text(&line, size, font, 0.0) < width * 0.95 && n < 32 {
        line.push(' ');
        line.push_str(base);
        n += 1;
    }
    line
}

/// Cortes horizontales de un conjunto de polígonos a la altura `y`, usando la
/// regla par-impar (el contorno exterior y los agujeros se pasan juntos).
fn horizontal_intervals(polys: &[&[(f32, f32)]], y: f32) -> Vec<(f32, f32)> {
    let mut xs: Vec<f32> = Vec::new();
    for poly in polys {
        if poly.len() < 3 {
            continue;
        }
        for i in 0..poly.len() {
            let a = poly[i];
            let b = poly[(i + 1) % poly.len()];
            if (a.1 <= y) != (b.1 <= y) {
                let t = (y - a.1) / (b.1 - a.1);
                xs.push(a.0 + t * (b.0 - a.0));
            }
        }
    }
    xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mut out = Vec::new();
    let mut i = 0;
    while i + 1 < xs.len() {
        if xs[i + 1] - xs[i] > 0.01 {
            out.push((xs[i], xs[i + 1]));
        }
        i += 2;
    }
    out
}

/// Emite un glifo ya colocado: trazo satén, relleno y/o contorno.
fn emit_lettering_contours(
    c: &mut Compiler,
    obj: &EmbObject,
    contours: &[Vec<(f32, f32)>],
    den: f32,
) {
    if contours.is_empty() {
        return;
    }
    // Borde irregular: se ondula una sola vez y la misma silueta se usa para
    // trazo, relleno y contorno; si cada capa ondulara por su cuenta, el
    // contorno se saldría del relleno.
    let rough: Vec<Vec<(f32, f32)>> = if obj.effect == Effect::Irregular {
        let amp = obj.effect_amount.clamp(0.0, 3.0);
        let seed = effect_seed(obj);
        contours.iter().map(|ct| roughen(ct, amp, seed)).collect()
    } else {
        Vec::new()
    };
    let contours: &[Vec<(f32, f32)>] = if rough.is_empty() { contours } else { &rough };
    if obj.letter_satin {
        // Trazo satén sobre cada contorno del glifo: letras con aspecto de
        // columna en lugar de relleno plano.
        let amp = (obj.width / 2.0).max(0.5);
        for ct in contours {
            let mut ring = ct.clone();
            if let (Some(&f), Some(&l)) = (ring.first(), ring.last()) {
                if (f.0 - l.0).abs() > 1e-3 || (f.1 - l.1).abs() > 1e-3 {
                    ring.push(f);
                }
            }
            let step = den.clamp(0.3, 1.0);
            match obj.effect {
                Effect::Liquid => {
                    emit_zigzag_liquid(c, &ring, step, amp, obj.effect_amount)
                }
                Effect::EStitch => emit_e_stitch(c, &ring, step, amp, obj.effect_amount),
                _ => emit_zigzag(c, &ring, step, amp),
            }
        }
        return;
    }
    if obj.fill_on {
        let motif = if obj.effect == Effect::Florentine {
            12
        } else {
            obj.fill_pattern % 12
        };
        let flex = if obj.effect == Effect::FlexDivision {
            obj.effect_amount
        } else {
            0.0
        };
        fill_glyph_contours(
            c,
            contours,
            obj.angle.to_radians(),
            den,
            motif,
            None,
            flex,
        );
    }
    if obj.outline_on {
        let effect = if obj.effect == Effect::Irregular {
            Effect::None
        } else {
            obj.effect
        };
        for ct in contours {
            emit_border_shaped(
                c,
                effect,
                obj.effect_amount,
                ct,
                obj.outline_pattern,
                0.8,
                0.8,
            );
        }
    }
}

/// Respaldo con la fuente de bloques 5×7 si la TTF no se puede cargar.
fn compile_lettering_bitmap(c: &mut Compiler, obj: &EmbObject) {
    let p_size = (obj.size / 7.0).max(0.4);
    let mut x0 = obj.points.first().map(|p| p.0).unwrap_or(0.0);
    let y_top = obj.points.first().map(|p| p.1).unwrap_or(0.0);
    for ch in obj.text.chars() {
        if let Some(rows) = glyph_rows(ch) {
            for (r, bits) in rows.iter().enumerate() {
                for col in 0..5usize {
                    if bits & (0x10 >> col) != 0 {
                        let px = x0 + col as f32 * p_size;
                        let py = y_top - (r as f32 + 1.0) * p_size + obj.baseline;
                        c.jump(px, py);
                        c.stitch(px + p_size, py);
                        c.stitch(px + p_size, py + p_size);
                        c.stitch(px, py + p_size);
                        c.stitch(px, py);
                    }
                }
            }
        }
        x0 += 7.0 * p_size + obj.letter_spacing;
    }
}

/// Aplica el tipo de unión a los vértices interiores de una polilínea.
/// - `Miter`: conserva el vértice (esquina viva).
/// - `Bevel`: corta la esquina con un tramo recto a `radius` del vértice.
/// - `Round`: sustituye la esquina por un arco de radio `radius`.
fn apply_join(pts: &[(f32, f32)], join: Join, radius: f32) -> Vec<(f32, f32)> {
    if pts.len() < 3 || join == Join::Miter {
        return pts.to_vec();
    }
    let mut out = Vec::with_capacity(pts.len() * 2);
    out.push(pts[0]);
    for i in 1..pts.len() - 1 {
        let p = pts[i];
        let (p0, p2) = (pts[i - 1], pts[i + 1]);
        let (ax, ay) = (p0.0 - p.0, p0.1 - p.1);
        let (bx, by) = (p2.0 - p.0, p2.1 - p.1);
        let la = (ax * ax + ay * ay).sqrt();
        let lb = (bx * bx + by * by).sqrt();
        if la < 1e-4 || lb < 1e-4 {
            out.push(p);
            continue;
        }
        let d = radius.min(la * 0.45).min(lb * 0.45);
        let q0 = (p.0 + ax / la * d, p.1 + ay / la * d);
        let q1 = (p.0 + bx / lb * d, p.1 + by / lb * d);
        if join == Join::Bevel {
            out.push(q0);
            out.push(q1);
            continue;
        }
        // Arco de q0 a q1 alrededor de p, en el sentido más corto.
        let a0 = (q0.1 - p.1).atan2(q0.0 - p.0);
        let a1 = (q1.1 - p.1).atan2(q1.0 - p.0);
        let mut da = a1 - a0;
        while da > std::f32::consts::PI {
            da -= std::f32::consts::TAU;
        }
        while da < -std::f32::consts::PI {
            da += std::f32::consts::TAU;
        }
        let steps = ((da.abs() / 0.35).ceil() as usize).clamp(2, 12);
        for k in 0..=steps {
            let a = a0 + da * (k as f32 / steps as f32);
            out.push((p.0 + a.cos() * d, p.1 + a.sin() * d));
        }
    }
    out.push(pts[pts.len() - 1]);
    out
}

/// Encoge (margen > 0) o expande (margen < 0) un polígono hacia/desde su caja
/// para dejar un margen interior o compensar la tracción (mm).
/// Aproximación por escalado respecto a la caja: exacta para formas
/// regulares y suficiente para el margen de relleno.
fn inset_points(pts: &[(f32, f32)], margin: f32) -> Vec<(f32, f32)> {
    if margin.abs() <= 0.01 || pts.len() < 3 {
        return pts.to_vec();
    }
    let (mut x0, mut y0, mut x1, mut y1) = (
        f32::INFINITY,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NEG_INFINITY,
    );
    for &(x, y) in pts {
        x0 = x0.min(x);
        x1 = x1.max(x);
        y0 = y0.min(y);
        y1 = y1.max(y);
    }
    let (w, h) = (x1 - x0, y1 - y0);
    if w <= 2.0 * margin || h <= 2.0 * margin {
        return pts.to_vec();
    }
    let (cx, cy) = ((x0 + x1) * 0.5, (y0 + y1) * 0.5);
    let (sx, sy) = ((w - 2.0 * margin) / w, (h - 2.0 * margin) / h);
    pts.iter()
        .map(|&(x, y)| (cx + (x - cx) * sx, cy + (y - cy) * sy))
        .collect()
}

/// Añade un agujero circular inscrito en la caja del objeto.
///
/// `frac` es el diámetro del taladro como fracción del lado menor de la caja.
/// Devuelve `false` si el objeto no tiene un contorno cerrado válido.
pub fn add_round_hole(o: &mut EmbObject, frac: f32, segments: usize) -> bool {
    if o.points.len() < 3 || segments < 8 {
        return false;
    }
    let (mut lo, mut hi) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
    for &(x, y) in &o.points {
        lo.0 = lo.0.min(x);
        lo.1 = lo.1.min(y);
        hi.0 = hi.0.max(x);
        hi.1 = hi.1.max(y);
    }
    let (w, h) = (hi.0 - lo.0, hi.1 - lo.1);
    if w <= 0.0 || h <= 0.0 {
        return false;
    }
    let r = (w.min(h) * 0.5 * frac.clamp(0.05, 0.9)).max(0.2);
    let (cx, cy) = ((lo.0 + hi.0) * 0.5, (lo.1 + hi.1) * 0.5);
    let ring: Vec<(f32, f32)> = (0..segments)
        .map(|i| {
            let a = i as f32 / segments as f32 * std::f32::consts::TAU;
            (cx + r * a.cos(), cy + r * a.sin())
        })
        .collect();
    o.holes.push(ring);
    true
}

/// ¿El trazado del objeto es un contorno cerrado? Los rellenos siempre lo
/// son; las corridas solo si repiten el primer punto al final.
pub fn is_closed_contour(obj: &EmbObject) -> bool {
    if obj.kind == ObjKind::Fill {
        return true;
    }
    let n = obj.points.len();
    n > 2 && (obj.points[0].0 - obj.points[n - 1].0).hypot(obj.points[0].1 - obj.points[n - 1].1) < 0.01
}

/// Área con signo del polígono (Y hacia arriba): positiva si va en sentido
/// antihorario.
pub fn signed_area(pts: &[(f32, f32)]) -> f32 {
    let n = pts.len();
    if n < 3 {
        return 0.0;
    }
    let mut a = 0.0;
    for i in 0..n {
        let (x0, y0) = pts[i];
        let (x1, y1) = pts[(i + 1) % n];
        a += x0 * y1 - x1 * y0;
    }
    a * 0.5
}

/// Desfase de un polígono cerrado con esquinas en inglete. `dist > 0` expande
/// hacia fuera y `dist < 0` encoge. En ángulos muy agudos el inglete se
/// limita para no generar picos desproporcionados.
pub fn offset_polygon(pts: &[(f32, f32)], dist: f32) -> Vec<(f32, f32)> {
    let n = pts.len();
    if n < 3 || dist.abs() < 1e-4 {
        return pts.to_vec();
    }
    // Normal exterior de cada arista: a la derecha del avance si el polígono
    // es antihorario (Y↑) y a la izquierda si es horario.
    let s = if signed_area(pts) > 0.0 { 1.0 } else { -1.0 };
    let mut normals = Vec::with_capacity(n);
    for i in 0..n {
        let (x0, y0) = pts[i];
        let (x1, y1) = pts[(i + 1) % n];
        let (dx, dy) = (x1 - x0, y1 - y0);
        let len = (dx * dx + dy * dy).sqrt().max(1e-6);
        normals.push((s * dy / len, -s * dx / len));
    }
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let prev = (i + n - 1) % n;
        let (ax, ay) = pts[prev];
        let (bx, by) = pts[i];
        let (cx, cy) = pts[(i + 1) % n];
        let (n0x, n0y) = normals[prev];
        let (n1x, n1y) = normals[i];
        // Intersección de las dos aristas desplazadas.
        let (p0x, p0y) = (ax + n0x * dist, ay + n0y * dist);
        let (p1x, p1y) = (bx + n0x * dist, by + n0y * dist);
        let (q0x, q0y) = (bx + n1x * dist, by + n1y * dist);
        let (q1x, q1y) = (cx + n1x * dist, cy + n1y * dist);
        let (d1x, d1y) = (p1x - p0x, p1y - p0y);
        let (d2x, d2y) = (q1x - q0x, q1y - q0y);
        let den = d1x * d2y - d1y * d2x;
        let limit = dist.abs() * 8.0 + 0.5;
        let mut v = None;
        if den.abs() > 1e-5 {
            let t = ((q0x - p0x) * d2y - (q0y - p0y) * d2x) / den;
            let (ix, iy) = (p0x + d1x * t, p0y + d1y * t);
            if (ix - bx).hypot(iy - by) <= limit {
                v = Some((ix, iy));
            }
        }
        // Ángulos casi rectos o picos: media de las normales.
        out.push(v.unwrap_or_else(|| {
            let (mx, my) = (n0x + n1x, n0y + n1y);
            let ml = (mx * mx + my * my).sqrt().max(1e-6);
            (bx + mx / ml * dist, by + my / ml * dist)
        }));
    }
    out
}

/// Desfase de una polilínea abierta. `dist > 0` la desplaza a la izquierda
/// del sentido de avance (Y↑) y `dist < 0` a la derecha.
pub fn offset_open_path(pts: &[(f32, f32)], dist: f32) -> Vec<(f32, f32)> {
    let n = pts.len();
    if n < 2 || dist.abs() < 1e-4 {
        return pts.to_vec();
    }
    let mut seg = Vec::with_capacity(n - 1);
    for w in pts.windows(2) {
        let (dx, dy) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
        let len = (dx * dx + dy * dy).sqrt().max(1e-6);
        seg.push((-dy / len, dx / len));
    }
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let (nx, ny) = if i == 0 {
            seg[0]
        } else if i == n - 1 {
            seg[n - 2]
        } else {
            let (ax, ay) = seg[i - 1];
            let (bx, by) = seg[i];
            let (sx, sy) = (ax + bx, ay + by);
            let l = (sx * sx + sy * sy).sqrt().max(1e-6);
            (sx / l, sy / l)
        };
        out.push((pts[i].0 + nx * dist, pts[i].1 + ny * dist));
    }
    out
}

/// Remuestrea un contorno cerrado a `n` puntos casi equidistantes por
/// arco-longitud (el último no repite el primero).
pub fn resample_closed(pts: &[(f32, f32)], n: usize) -> Vec<(f32, f32)> {
    let n = n.max(8);
    if pts.len() < 3 {
        return pts.to_vec();
    }
    let mut ring = pts.to_vec();
    if ring[0] != ring[ring.len() - 1] {
        ring.push(ring[0]);
    }
    let mut cum = Vec::with_capacity(ring.len());
    let mut total = 0.0;
    cum.push(0.0);
    for w in ring.windows(2) {
        total += (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1);
        cum.push(total);
    }
    if total < 1e-4 {
        return pts.to_vec();
    }
    let mut out = Vec::with_capacity(n);
    let mut j = 0;
    for i in 0..n {
        let t = total * i as f32 / n as f32;
        while j + 1 < cum.len() - 1 && cum[j + 1] < t {
            j += 1;
        }
        let seg = (cum[j + 1] - cum[j]).max(1e-6);
        let u = ((t - cum[j]) / seg).clamp(0.0, 1.0);
        let (a, b) = (ring[j], ring[j + 1]);
        out.push((a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u));
    }
    out
}

/// Corrida cerrada a partir de una lista de puntos (cierra el contorno).
fn closed_run(ring: Vec<(f32, f32)>, closed: bool, color: usize, width: f32) -> Option<EmbObject> {
    if ring.len() < 2 {
        return None;
    }
    let mut pts = ring;
    if closed && pts.first() != pts.last() {
        let first = pts[0];
        pts.push(first);
    }
    let mut o = EmbObject::open(ObjKind::Run, pts, color);
    o.width = width;
    o.outline_on = false;
    o.fill_on = false;
    Some(o)
}

/// Crea contornos de desfase alrededor (o dentro) de un objeto. `count` es el
/// número de anillos, separados `dist` mm; `both_sides` genera también el
/// desfase simétrico (útil para contornos abiertos).
pub fn offset_objects(
    src: &EmbObject,
    dist: f32,
    count: usize,
    inside: bool,
    both_sides: bool,
) -> Vec<EmbObject> {
    if src.points.len() < 2 || src.kind == ObjKind::Lettering {
        return Vec::new();
    }
    let d = dist.abs().clamp(0.2, 30.0);
    let rings = count.clamp(1, 8);
    let closed = is_closed_contour(src);
    let mut sides = vec![if inside { -1.0 } else { 1.0 }];
    if both_sides {
        sides.push(-sides[0]);
    }
    let mut out = Vec::new();
    for k in 1..=rings {
        let v = d * k as f32;
        for &s in &sides {
            let ring = if closed {
                offset_polygon(&src.points, v * s)
            } else {
                offset_open_path(&src.points, v * s)
            };
            if let Some(o) = closed_run(ring, closed, src.color, 0.6) {
                out.push(o);
            }
        }
    }
    out
}

/// Borde satén de ancho `width` apoyado por fuera del contorno del objeto.
pub fn border_object(src: &EmbObject, width: f32) -> Option<EmbObject> {
    if src.points.len() < 2 || src.kind == ObjKind::Lettering {
        return None;
    }
    let w = width.abs().clamp(0.6, 20.0);
    let closed = is_closed_contour(src);
    let pts = if closed {
        let mut axis = offset_polygon(&src.points, w * 0.5);
        if let Some(first) = axis.first().copied() {
            axis.push(first);
        }
        axis
    } else {
        src.points.clone()
    };
    if pts.len() < 2 {
        return None;
    }
    let mut o = EmbObject::open(ObjKind::Satin, pts, src.color);
    o.width = w;
    o.density = 0.45;
    o.outline_on = false;
    o.fill_on = false;
    Some(o)
}

/// Color intermedio entre dos índices de `DEFAULT_PALETTE`.
pub fn blend_color(a: usize, b: usize, t: f32) -> usize {
    let pa = DEFAULT_PALETTE.get(a).copied().unwrap_or([0, 0, 0]);
    let pb = DEFAULT_PALETTE.get(b).copied().unwrap_or([0, 0, 0]);
    let mix: [i32; 3] = [0, 1, 2].map(|i| {
        (pa[i] as f32 * (1.0 - t.clamp(0.0, 1.0)) + pb[i] as f32 * t.clamp(0.0, 1.0)) as i32
    });
    DEFAULT_PALETTE
        .iter()
        .enumerate()
        .min_by_key(|(_, c)| {
            c.iter()
                .zip(mix.iter())
                .map(|(v, m)| (*v as i32 - *m).pow(2))
                .sum::<i32>()
        })
        .map(|(i, _)| i)
        .unwrap_or(a)
}

/// Mezcla geométrica entre dos contornos cerrados: devuelve `steps` copias
/// intermedias con el estilo del primero y el color interpolado.
pub fn blend_objects(a: &EmbObject, b: &EmbObject, steps: usize) -> Vec<EmbObject> {
    let steps = steps.clamp(1, 10);
    if a.points.len() < 3
        || b.points.len() < 3
        || !is_closed_contour(a)
        || !is_closed_contour(b)
        || a.kind == ObjKind::Lettering
        || b.kind == ObjKind::Lettering
    {
        return Vec::new();
    }
    let n = 96;
    let ca = resample_closed(&a.points, n);
    let mut cb = resample_closed(&b.points, n);
    if signed_area(&a.points).signum() != signed_area(&b.points).signum() {
        cb.reverse();
    }
    // Gira el segundo contorno para que empiece cerca del primero y no se
    // retuerza la mezcla.
    let k = (0..n)
        .min_by(|&i, &j| {
            let di = (cb[i].0 - ca[0].0).hypot(cb[i].1 - ca[0].1);
            let dj = (cb[j].0 - ca[0].0).hypot(cb[j].1 - ca[0].1);
            di.partial_cmp(&dj).unwrap_or(std::cmp::Ordering::Equal)
        })
        .unwrap_or(0);
    cb.rotate_left(k);
    let mut out = Vec::new();
    for i in 1..=steps {
        let t = i as f32 / (steps + 1) as f32;
        let pts: Vec<(f32, f32)> = ca
            .iter()
            .zip(cb.iter())
            .map(|(p, q)| (p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t))
            .collect();
        let mut o = a.clone();
        o.points = pts;
        o.holes.clear();
        o.color = blend_color(a.color, b.color, t);
        o.locked = false;
        o.group = 0;
        out.push(o);
    }
    out
}

/// Eje de simetría de la fusión por espejo.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MirrorAxis {
    /// Espejo sobre una línea vertical `x = at`.
    Vertical,
    /// Espejo sobre una línea horizontal `y = at`.
    Horizontal,
}

impl MirrorAxis {
    pub fn label(self) -> &'static str {
        match self {
            MirrorAxis::Vertical => t("vertical"),
            MirrorAxis::Horizontal => t("horizontal"),
        }
    }
}

/// Resultado de una operación de fusión por espejo.
#[derive(Clone, Debug, Default)]
pub struct MirrorResult {
    /// Copias especulares creadas.
    pub created: usize,
    /// Objetos abiertos unidos con su reflejo en uno solo.
    pub merged: usize,
    /// Objetos omitidos (bloqueados o lettering).
    pub skipped: usize,
    /// Índices que deben quedar seleccionados.
    pub selected: Vec<usize>,
}

/// Conformado por empuje: desplaza suavemente los puntos cercanos a `center`
/// con una caída suave hasta `radius`. Afecta contorno, tiradores, agujeros y
/// envolvente para que el objeto siga siendo coherente.
pub fn shape_drag(
    obj: &mut EmbObject,
    center: (f32, f32),
    delta: (f32, f32),
    radius: f32,
) {
    let r = radius.max(0.5);
    obj.map_points(|p| {
        let d = (p.0 - center.0).hypot(p.1 - center.1);
        if d >= r {
            return p;
        }
        let t = (1.0 - d / r).clamp(0.0, 1.0);
        let w = t * t * (3.0 - 2.0 * t);
        (p.0 + delta.0 * w, p.1 + delta.1 * w)
    });
}

/// Refleja `objects[indices]` sobre el eje indicado y fusiona los trazos
/// abiertos que tocan el eje en un único objeto simétrico. El resto se
/// duplica como copia especular y se agrupa con su original.
pub fn mirror_merge(
    objects: &mut Vec<EmbObject>,
    indices: &[usize],
    axis: MirrorAxis,
    at: f32,
    tol: f32,
) -> MirrorResult {
    let mut res = MirrorResult::default();
    let mut seen = std::collections::HashSet::new();
    let mut next_group = next_group_id(objects);
    let tol = tol.max(0.05);
    let mirror = |p: (f32, f32)| -> (f32, f32) {
        match axis {
            MirrorAxis::Vertical => (2.0 * at - p.0, p.1),
            MirrorAxis::Horizontal => (p.0, 2.0 * at - p.1),
        }
    };
    let axis_dist = |p: (f32, f32)| -> f32 {
        match axis {
            MirrorAxis::Vertical => (p.0 - at).abs(),
            MirrorAxis::Horizontal => (p.1 - at).abs(),
        }
    };
    for &i in indices {
        if !seen.insert(i) || i >= objects.len() {
            continue;
        }
        let src = objects[i].clone();
        if src.locked || src.kind == ObjKind::Lettering {
            res.skipped += 1;
            continue;
        }
        let open = matches!(src.kind, ObjKind::Run | ObjKind::TripleRun | ObjKind::Bean);
        let first_near = src.points.first().map(|p| axis_dist(*p) <= tol).unwrap_or(false);
        let last_near = src.points.last().map(|p| axis_dist(*p) <= tol).unwrap_or(false);
        if open && src.points.len() >= 2 && (first_near || last_near) {
            let mut merged = src.clone();
            merged.sync_handles();
            let mut pts = src.points.clone();
            let mut hs = merged.handles.clone();
            let mut mir_pts: Vec<(f32, f32)> =
                src.points.iter().rev().map(|p| mirror(*p)).collect();
            let mut mir_hs: Vec<((f32, f32), (f32, f32))> = merged
                .handles
                .iter()
                .rev()
                .map(|(i, o)| (mirror(*o), mirror(*i)))
                .collect();
            if last_near {
                mir_pts.remove(0);
                if !mir_hs.is_empty() {
                    mir_hs.remove(0);
                }
            }
            pts.extend(mir_pts);
            hs.extend(mir_hs);
            merged.points = pts;
            merged.handles = hs;
            merged.sync_handles();
            objects[i] = merged;
            res.merged += 1;
            res.selected.push(i);
        } else {
            let mut copy = src.clone();
            copy.map_points(mirror);
            copy.locked = false;
            let g = if objects[i].group != 0 {
                objects[i].group
            } else {
                let g = next_group;
                next_group += 1;
                objects[i].group = g;
                g
            };
            copy.group = g;
            objects.push(copy);
            res.created += 1;
            res.selected.push(i);
            res.selected.push(objects.len() - 1);
        }
    }
    res
}

pub fn compile_objects(objects: &[EmbObject], name: &str) -> Design {
    let mut d = Design {
        name: name.to_string(),
        ..Default::default()
    };

    let slot_of = |d: &Design, c: usize| -> usize {
        // Posición del color en color_indices, creándolo si hace falta.
        if let Some(i) = d.color_indices.iter().position(|&x| x == c) {
            i
        } else {
            d.color_indices.len()
        }
    };

    let mut omitted = false;
    for obj in objects {
        let slot = slot_of(&d, obj.color);
        if slot == d.color_indices.len() {
            d.color_indices.push(obj.color);
        }
        let first_stitch = d.stitches.len();
        let mut c = Compiler {
            d: &mut d,
            x: 0.0,
            y: 0.0,
            slot,
        };
        if obj.auto_lock {
            if let Some(p0) = obj.points.first().copied() {
                c.jump(p0.0, p0.1);
                lock_stitches(&mut c, p0.0, p0.1, obj.lock_len);
            }
        }
        // Ruta efectiva: polilínea recta o curva Bézier muestreada.
        let path = if obj.kind == ObjKind::Lettering {
            Vec::new()
        } else {
            obj.sampled_points()
        };
        // Puntada de base: rejilla cruzada y espaciada bajo el relleno. Se cose
        // antes del contorno y del tatami para fijar la tela y el pelo.
        if obj.laydown && path.len() >= 3 {
            let den = (obj.density * 2.5).clamp(3.0, 10.0);
            let step = (den * 0.6).clamp(1.5, 3.0);
            let mut contours: Vec<Vec<(f32, f32)>> = vec![path.clone()];
            contours.extend(
                obj.holes
                    .iter()
                    .filter(|h| h.len() >= 3)
                    .cloned(),
            );
            for extra in [45.0_f32, 135.0] {
                let alpha = (obj.angle + extra).to_radians();
                if contours.len() > 1 {
                    fill_glyph_contours(&mut c, &contours, alpha, den, 0, Some(step), 0.0);
                } else {
                    fill_layer(&mut c, &path, alpha, den, 0, Some(step), 0.0);
                }
            }
        }
        match obj.kind {
            ObjKind::Run | ObjKind::TripleRun | ObjKind::Bean => {
                // El motivo de la paleta Contornos manda; si está a 0, cada
                // tipo usa su motivo propio (corrida, triple, bean 3x).
                let def = match obj.kind {
                    ObjKind::TripleRun => 1,
                    ObjKind::Bean => 5,
                    _ => 0,
                };
                let pat = if obj.outline_pattern != 0 {
                    obj.outline_pattern
                } else {
                    def
                };
                // La unión redondea/chaflana las esquinas del trazo según el
                // ancho del objeto; con "viva" se conserva la polilínea tal cual.
                let radius = (obj.width * 0.5).clamp(0.3, 4.0);
                let spine = apply_join(&path, obj.join, radius);
                emit_border(&mut c, obj, &spine, pat, obj.density, obj.width);
            }
            ObjKind::Fringe => {
                emit_fringe(&mut c, obj, &path);
            }
            ObjKind::Satin => {
                // Underlay: corrida central de anclaje antes del zigzag.
                if obj.underlay {
                    if let Some(p0) = path.first() {
                        c.jump(p0.0, p0.1);
                    }
                    for p in resample(&path, 1.5) {
                        c.stitch(p.0, p.1);
                    }
                }
                // La densidad del objeto controla la separación entre pasadas;
                // se limita para que un valor de relleno no abra el satén.
                let step = obj.density.clamp(0.2, 1.2);
                let amp = (obj.width / 2.0).max(0.5);
                let spine = if obj.effect == Effect::Irregular {
                    roughen(&path, obj.effect_amount.clamp(0.0, 3.0), effect_seed(obj))
                } else {
                    path.clone()
                };
                match obj.effect {
                    Effect::Liquid => {
                        emit_zigzag_liquid(&mut c, &spine, step, amp, obj.effect_amount)
                    }
                    Effect::EStitch => {
                        emit_e_stitch(&mut c, &spine, step, amp, obj.effect_amount)
                    }
                    _ => emit_zigzag(&mut c, &spine, step, amp),
                }
            }
            ObjKind::InputA | ObjKind::InputB | ObjKind::InputC => {
                let a: Vec<_> = obj.points.iter().enumerate().filter(|(i, _)| i % 2 == 0).map(|(_, p)| *p).collect();
                let b: Vec<_> = obj.points.iter().enumerate().filter(|(i, _)| i % 2 == 1).map(|(_, p)| *p).collect();
                if a.len() >= 2 && b.len() >= 2 {
                    // Underlay: corrida central de anclaje (independiente de la
                    // subcapa propia de InputC; no se duplica con ella).
                    if obj.underlay && !(obj.kind == ObjKind::InputC && obj.sublayer) {
                        let steps = 32;
                        let mid: Vec<(f32, f32)> = (0..=steps)
                            .map(|k| {
                                let t = k as f32 / steps as f32;
                                let pa = lerp_polyline(&a, t);
                                let pb = lerp_polyline(&b, t);
                                ((pa.0 + pb.0) / 2.0, (pa.1 + pb.1) / 2.0)
                            })
                            .collect();
                        if let Some(p0) = mid.first() {
                            c.jump(p0.0, p0.1);
                        }
                        for p in resample(&mid, 1.5) {
                            c.stitch(p.0, p.1);
                        }
                    }
                    // B y C suavizan los bordes con Catmull-Rom (columnas curvas).
                    let smooth = obj.kind != ObjKind::InputA;
                    let a = if smooth { catmull_rom(&a, 8) } else { a };
                    let b = if smooth { catmull_rom(&b, 8) } else { b };
                    if obj.kind == ObjKind::InputC && obj.sublayer {
                        // Subcapa: corrida por el eje central antes del zigzag.
                        let steps = 32;
                        let mid: Vec<(f32, f32)> = (0..=steps)
                            .map(|k| {
                                let t = k as f32 / steps as f32;
                                let pa = lerp_polyline(&a, t);
                                let pb = lerp_polyline(&b, t);
                                ((pa.0 + pb.0) / 2.0, (pa.1 + pb.1) / 2.0)
                            })
                            .collect();
                        for p in resample(&mid, obj.density.max(0.5)) {
                            c.stitch(p.0, p.1);
                        }
                    }
                    let n = if smooth { 80 } else { ((a.len() + b.len()) * 6).max(12) };
                    let liquid = obj.effect == Effect::Liquid;
                    let e_stitch = obj.effect == Effect::EStitch;
                    let depth = obj.effect_amount.clamp(0.05, 0.9);
                    let short = obj.effect_amount.clamp(0.1, 0.95);
                    let mut side = 1.0f32;
                    for k in 0..n {
                        let t = k as f32 / (n - 1) as f32;
                        let pa = lerp_polyline(&a, t);
                        let pb = lerp_polyline(&b, t);
                        // Liquid: el ancho respira a lo largo de la columna.
                        // E-stitch: pares de pasadas largas y cortas.
                        let mut f = 1.0;
                        if liquid {
                            let wave = 0.5 - 0.5 * (t * std::f32::consts::TAU * 2.0).cos();
                            f = 1.0 - depth * wave;
                        } else if e_stitch {
                            f = if (k / 2) % 2 == 0 { 1.0 } else { short };
                        }
                        if f >= 0.999 {
                            if side > 0.0 {
                                c.stitch(pa.0, pa.1);
                            } else {
                                c.stitch(pb.0, pb.1);
                            }
                        } else {
                            let q = 0.5 + side * 0.5 * f;
                            c.stitch(
                                pa.0 + (pb.0 - pa.0) * q,
                                pa.1 + (pb.1 - pa.1) * q,
                            );
                        }
                        side = -side;
                    }
                }
            }
            ObjKind::Fill => {
                if !obj.sequin && path.len() >= 3 && obj.effect.overrides_fill() {
                    compile_special_fill(&mut c, obj, &path);
                } else if obj.sequin && path.len() >= 3 {
                    compile_sequins(&mut c, obj, &path);
                    if obj.outline_on {
                        let mut ring = path.clone();
                        ring.push(path[0]);
                        emit_border(
                            &mut c,
                            obj,
                            &ring,
                            obj.outline_pattern,
                            obj.density.max(0.5),
                            obj.outline_width.max(0.2),
                        );
                    }
                } else if path.len() >= 3 {
                    let den = obj.density.max(0.5);
                    let fill_pts = inset_points(&path, obj.margin);
                    // Los agujeros crecen con el margen: así queda la misma
                    // separación entre el relleno y el borde del agujero.
                    let hole_pts: Vec<Vec<(f32, f32)>> = obj
                        .holes
                        .iter()
                        .filter(|h| h.len() >= 3)
                        .map(|h| inset_points(h, -obj.margin))
                        .filter(|h| h.len() >= 3)
                        .collect();
                    // Underlay: corrida de anclaje por el perímetro interior,
                    // también alrededor de cada agujero.
                    if obj.underlay && fill_pts.len() >= 3 {
                        let mut ring = fill_pts.clone();
                        ring.push(fill_pts[0]);
                        emit_outline_motif(&mut c, &ring, 0, 2.0, 1.0);
                        for hole in &hole_pts {
                            let mut ring = hole.clone();
                            ring.push(hole[0]);
                            emit_outline_motif(&mut c, &ring, 0, 2.0, 1.0);
                        }
                    }
                    // Contorno cerrado (opcional), con el motivo de la paleta.
                    // Usa su propio ancho para no depender del ancho de satén.
                    if obj.outline_on {
                        let mut ring = path.clone();
                        ring.push(path[0]);
                        emit_border(
                            &mut c,
                            obj,
                            &ring,
                            obj.outline_pattern,
                            den,
                            obj.outline_width.max(0.2),
                        );
                        for hole in &obj.holes {
                            if hole.len() < 3 {
                                continue;
                            }
                            let mut ring = hole.clone();
                            ring.push(hole[0]);
                            emit_border(
                                &mut c,
                                obj,
                                &ring,
                                obj.outline_pattern,
                                den,
                                obj.outline_width.max(0.2),
                            );
                        }
                    }
                    // Relleno según el motivo de la paleta Rellenos:
                    // 1 cruzado (ángulo y ángulo+90°) · 2 diagonal (+45°) ·
                    // el resto textura por cuerda dentro de fill_layer.
                    if obj.fill_on {
                        let motif = if obj.effect == Effect::Florentine {
                            12
                        } else {
                            obj.fill_pattern % 12
                        };
                        let flex = if obj.effect == Effect::FlexDivision {
                            obj.effect_amount
                        } else {
                            0.0
                        };
                        let angles: &[f32] = match motif {
                            1 => &[0.0, 90.0],
                            2 => &[45.0],
                            10 => &[0.0, 45.0, 90.0],
                            _ => &[0.0],
                        };
                        let mut contours: Vec<Vec<(f32, f32)>> = vec![fill_pts.clone()];
                        contours.extend(hole_pts.iter().cloned());
                        for &e in angles {
                            let alpha = (obj.angle + e).to_radians();
                            if contours.len() > 1 {
                                // Even-odd: el exterior con sus agujeros deja
                                // las zonas interiores sin puntadas.
                                fill_glyph_contours(
                                    &mut c,
                                    &contours,
                                    alpha,
                                    den,
                                    motif,
                                    None,
                                    flex,
                                );
                            } else {
                                fill_layer(&mut c, &fill_pts, alpha, den, motif, None, flex);
                            }
                        }
                    }
                }
            }
            ObjKind::Lettering => {
                compile_lettering(&mut c, obj);
            }
        }
        // «Omitir última puntada»: quita la última puntada real del objeto
        // (nunca un salto) antes del remate final. Las estadísticas se
        // recalculan al terminar para reflejar el cambio.
        let mut stats_dirty = false;
        if obj.omit_last && c.drop_last_stitch(first_stitch) {
            stats_dirty = true;
        }
        if obj.auto_lock {
            let (x, y) = (c.x, c.y);
            lock_stitches(&mut c, x, y, obj.lock_len);
        }
        drop(c);
        omitted |= stats_dirty;
    }
    if omitted {
        recompute_stats(&mut d);
    }
    d
}

/// Puntadas de remate en cruz alrededor de un punto (ancla el hilo).
fn lock_stitches(c: &mut Compiler, x: f32, y: f32, len: f32) {
    let d = len.clamp(0.2, 2.0);
    for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0), (0.0, 0.0)] {
        c.stitch(x + dx * d, y + dy * d);
    }
}

/// Suaviza una polilínea con spline Catmull-Rom (bordes curvos de Entradas B/C).
pub(crate) fn catmull_rom(pts: &[(f32, f32)], samples_per_seg: usize) -> Vec<(f32, f32)> {
    if pts.len() < 3 {
        return pts.to_vec();
    }
    let n = pts.len();
    let mut out = Vec::with_capacity(n * samples_per_seg + 1);
    for i in 0..n - 1 {
        let p0 = pts[i.saturating_sub(1)];
        let p1 = pts[i];
        let p2 = pts[i + 1];
        let p3 = pts[(i + 2).min(n - 1)];
        for s in 0..samples_per_seg {
            let t = s as f32 / samples_per_seg as f32;
            let t2 = t * t;
            let t3 = t2 * t;
            let x = 0.5
                * ((2.0 * p1.0)
                    + (-p0.0 + p2.0) * t
                    + (2.0 * p0.0 - 5.0 * p1.0 + 4.0 * p2.0 - p3.0) * t2
                    + (-p0.0 + 3.0 * p1.0 - 3.0 * p2.0 + p3.0) * t3);
            let y = 0.5
                * ((2.0 * p1.1)
                    + (-p0.1 + p2.1) * t
                    + (2.0 * p0.1 - 5.0 * p1.1 + 4.0 * p2.1 - p3.1) * t2
                    + (-p0.1 + 3.0 * p1.1 - 3.0 * p2.1 + p3.1) * t3);
            out.push((x, y));
        }
    }
    out.push(*pts.last().unwrap());
    out
}

fn lerp_polyline(poly: &[(f32, f32)], t: f32) -> (f32, f32) {
    let total: f32 = poly.windows(2).map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1)).sum();
    let target = t * total;
    let mut acc = 0.0;
    for w in poly.windows(2) {
        let seg = (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1);
        if acc + seg >= target {
            let f = if seg < 1e-6 { 0.0 } else { (target - acc) / seg };
            return (w[0].0 + f * (w[1].0 - w[0].0), w[0].1 + f * (w[1].1 - w[0].1));
        }
        acc += seg;
    }
    *poly.last().unwrap_or(&(0.0, 0.0))
}

/// Posición y ángulo de la tangente en la fracción `t` de una polilínea.
/// Se usa para colocar los glifos sobre una envolvente de lettering.
pub fn envelope_frame(path: &[(f32, f32)], t: f32) -> ((f32, f32), f32) {
    if path.is_empty() {
        return ((0.0, 0.0), 0.0);
    }
    if path.len() == 1 {
        return (path[0], 0.0);
    }
    let total: f32 = path
        .windows(2)
        .map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1))
        .sum();
    if total < 1e-6 {
        return (path[0], 0.0);
    }
    let target = t.clamp(0.0, 1.0) * total;
    let mut acc = 0.0;
    for i in 0..path.len() - 1 {
        let a = path[i];
        let b = path[i + 1];
        let seg = (b.0 - a.0).hypot(b.1 - a.1);
        if seg < 1e-9 {
            continue;
        }
        if acc + seg >= target || i + 1 == path.len() - 1 {
            let f = ((target - acc) / seg).clamp(0.0, 1.0);
            let p = (a.0 + f * (b.0 - a.0), a.1 + f * (b.1 - a.1));
            let ang = (b.1 - a.1).atan2(b.0 - a.0);
            return (p, ang);
        }
        acc += seg;
    }
    (*path.last().unwrap(), 0.0)
}

struct Compiler<'a> {
    d: &'a mut Design,
    x: f32,
    y: f32,
    slot: usize,
}

impl<'a> Compiler<'a> {
    /// Quita la última puntada real del objeto (desde `first`) y deja la
    /// aguja en su posición. Devuelve `true` si quitó algo.
    fn drop_last_stitch(&mut self, first: usize) -> bool {
        if let Some(pos) = self.d.stitches[first..].iter().rposition(|s| !s.jump) {
            let pos = first + pos;
            let st = self.d.stitches.remove(pos);
            self.x = st.x;
            self.y = st.y;
            true
        } else {
            false
        }
    }

    fn jump(&mut self, x: f32, y: f32) {
        self.x = x;
        self.y = y;
        self.d.stitches.push(Stitch { x, y, color: self.slot, jump: true });
        self.d.stats.jump_count += 1;
    }
    fn stitch(&mut self, x: f32, y: f32) {
        self.x = x;
        self.y = y;
        self.d.stitches.push(Stitch { x, y, color: self.slot, jump: false });
        self.d.stats.stitch_count += 1;
        self.d.stats.min_x = self.d.stats.min_x.min(x);
        self.d.stats.max_x = self.d.stats.max_x.max(x);
        self.d.stats.min_y = self.d.stats.min_y.min(y);
        self.d.stats.max_y = self.d.stats.max_y.max(y);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_densidad_controla_n_lineas() {
        let sq = vec![(0.0, 0.0), (40.0, 0.0), (40.0, 40.0), (0.0, 40.0)];
        let mut g = EmbObject::open(ObjKind::Fill, sq.clone(), 0);
        g.outline_on = false;
        g.density = 8.0;
        let d1 = compile_objects(&[g.clone()], "t");
        g.density = 2.0;
        let d2 = compile_objects(&[g], "t");
        assert!(d2.stats.stitch_count > d1.stats.stitch_count * 2);
    }

    #[test]
    fn fill_angulo_mantiene_puntos_dentro() {
        let sq = vec![(0.0, 0.0), (30.0, 0.0), (30.0, 30.0), (0.0, 30.0)];
        let mut g = EmbObject::open(ObjKind::Fill, sq, 0);
        g.outline_on = false;
        g.angle = 45.0;
        let d = compile_objects(&[g], "t");
        assert!(d.stats.stitch_count > 0);
        for s in &d.stitches {
            assert!(
                s.x > -1.0 && s.x < 31.0 && s.y > -1.0 && s.y < 31.0,
                "puntada fuera del área: ({}, {})",
                s.x,
                s.y
            );
        }
    }

    #[test]
    fn run_densidad_controla_puntadas() {
        let line = vec![(0.0, 0.0), (50.0, 0.0)];
        let mut r = EmbObject::open(ObjKind::Run, line, 0);
        r.density = 5.0;
        let d1 = compile_objects(std::slice::from_ref(&r), "t");
        r.density = 1.0;
        let d2 = compile_objects(std::slice::from_ref(&r), "t");
        assert!(d2.stats.stitch_count > d1.stats.stitch_count * 2);
    }

    #[test]
    fn motivo_contorno_triple_triplica_pasadas() {
        let line = vec![(0.0, 0.0), (50.0, 0.0)];
        let mut r = EmbObject::open(ObjKind::Run, line, 0);
        r.density = 2.5;
        r.outline_pattern = 1; // triple
        let d = compile_objects(std::slice::from_ref(&r), "t");
        r.outline_pattern = 0; // corrida
        let d0 = compile_objects(std::slice::from_ref(&r), "t");
        assert!(
            d.stats.stitch_count > d0.stats.stitch_count * 2,
            "triple debe cosechar ~3x: {} vs {}",
            d.stats.stitch_count,
            d0.stats.stitch_count
        );
    }

    #[test]
    fn motivo_relleno_cruzado_duplica_capas() {
        let sq = vec![(0.0, 0.0), (30.0, 0.0), (30.0, 30.0), (0.0, 30.0)];
        let mut g = EmbObject::open(ObjKind::Fill, sq, 0);
        g.outline_on = false;
        g.density = 6.0;
        g.fill_pattern = 1; // cruzado
        let d = compile_objects(std::slice::from_ref(&g), "t");
        g.fill_pattern = 0;
        let d0 = compile_objects(std::slice::from_ref(&g), "t");
        assert!(
            d.stats.stitch_count > d0.stats.stitch_count + d0.stats.stitch_count / 2,
            "cruzado debe añadir la capa perpendicular: {} vs {}",
            d.stats.stitch_count,
            d0.stats.stitch_count
        );
    }

    #[test]
    fn motivo_zigzag_respeta_el_area() {
        let line = vec![(0.0, 0.0), (40.0, 0.0)];
        let mut r = EmbObject::open(ObjKind::Run, line, 0);
        r.outline_pattern = 3; // zigzag
        r.width = 4.0;
        let d = compile_objects(std::slice::from_ref(&r), "t");
        assert!(d.stats.stitch_count > 0);
        for s in &d.stitches {
            assert!(
                s.x > -1.0 && s.x < 41.0 && s.y > -3.0 && s.y < 3.0,
                "zigzag fuera del área: ({}, {})",
                s.x,
                s.y
            );
        }
    }

    #[test]
    fn motivo_bean4x_casi_cuadruplica() {
        let line = vec![(0.0, 0.0), (50.0, 0.0)];
        let mut r = EmbObject::open(ObjKind::Run, line, 0);
        r.density = 2.5;
        r.outline_pattern = 10; // bean 4x
        let d = compile_objects(std::slice::from_ref(&r), "t");
        r.outline_pattern = 0; // corrida
        let d0 = compile_objects(std::slice::from_ref(&r), "t");
        assert!(
            d.stats.stitch_count > d0.stats.stitch_count * 3,
            "bean 4x debe cosechar ~4x: {} vs {}",
            d.stats.stitch_count,
            d0.stats.stitch_count
        );
    }

    #[test]
    fn motivo_punteado_alterna_salto_y_puntada() {
        let line = vec![(0.0, 0.0), (60.0, 0.0)];
        let mut r = EmbObject::open(ObjKind::Run, line, 0);
        r.density = 2.5;
        r.outline_pattern = 6; // punteado
        let d = compile_objects(std::slice::from_ref(&r), "t");
        r.outline_pattern = 0; // corrida
        let d0 = compile_objects(std::slice::from_ref(&r), "t");
        assert!(
            d.stats.jump_count > 0 && d.stats.stitch_count < d0.stats.stitch_count,
            "punteado debe saltear tramos: {} vs {}",
            d.stats.stitch_count,
            d0.stats.stitch_count
        );
    }

    #[test]
    fn motivo_triple_diagonal_suma_mas_capas_que_cruzado() {
        let sq = vec![(0.0, 0.0), (30.0, 0.0), (30.0, 30.0), (0.0, 30.0)];
        let mut g = EmbObject::open(ObjKind::Fill, sq, 0);
        g.outline_on = false;
        g.density = 6.0;
        g.fill_pattern = 10; // triple diagonal (0/45/90)
        let d = compile_objects(std::slice::from_ref(&g), "t");
        g.fill_pattern = 1; // cruzado (0/90)
        let d0 = compile_objects(std::slice::from_ref(&g), "t");
        assert!(
            d.stats.stitch_count > d0.stats.stitch_count,
            "triple diagonal debe superar al cruzado: {} vs {}",
            d.stats.stitch_count,
            d0.stats.stitch_count
        );
    }

    #[test]
    fn lettering_ttf_genera_puntadas_y_respeta_altura() {
        let mut t = EmbObject::open(ObjKind::Lettering, vec![(0.0, 10.0)], 0);
        t.text = "AÑO".to_string();
        t.size = 10.0;
        t.density = 0.4;
        let d = compile_objects(std::slice::from_ref(&t), "t");
        assert!(
            d.stats.stitch_count > 200,
            "el lettering TTF debe producir relleno: {} puntadas",
            d.stats.stitch_count
        );
        let alto = d.stats.max_y - d.stats.min_y;
        assert!(alto < 14.0, "altura excesiva: {alto} mm");
        assert!(
            d.stats.min_y > -1.0 && d.stats.min_y < 0.5,
            "la letra debe apoyar en y=0: min_y={}",
            d.stats.min_y
        );
    }

    #[test]
    fn lettering_o_conserva_el_hueco() {
        let mut t = EmbObject::open(ObjKind::Lettering, vec![(0.0, 20.0)], 0);
        t.text = "O".to_string();
        t.size = 20.0;
        t.density = 0.5;
        t.outline_on = false;
        let d = compile_objects(&[t], "t");
        let cx = (d.stats.min_x + d.stats.max_x) / 2.0;
        let cy = (d.stats.min_y + d.stats.max_y) / 2.0;
        for s in &d.stitches {
            assert!(
                !((s.x - cx).abs() < 1.5 && (s.y - cy).abs() < 3.0),
                "puntada dentro del hueco de la O: ({}, {})",
                s.x,
                s.y
            );
        }
    }

    #[test]
    fn efecto_e_stitch_alterna_amplitud() {
        let line = vec![(0.0, 0.0), (50.0, 0.0)];
        let mut r = EmbObject::open(ObjKind::Run, line, 0);
        r.width = 4.0;
        r.density = 1.0;
        r.effect = Effect::EStitch;
        r.effect_amount = 0.4;
        let d = compile_objects(&[r], "t");
        let max_abs = d
            .stitches
            .iter()
            .filter(|s| !s.jump)
            .map(|s| s.y.abs())
            .fold(0.0f32, f32::max);
        let min_abs = d
            .stitches
            .iter()
            .filter(|s| !s.jump)
            .map(|s| s.y.abs())
            .fold(f32::MAX, f32::min);
        assert!((max_abs - 2.0).abs() < 0.2, "pasada larga: {max_abs}");
        assert!(min_abs < 1.2, "pasada corta: {min_abs}");
    }

    #[test]
    fn efecto_irregular_es_determinista() {
        let sq = vec![(0.0, 0.0), (30.0, 0.0), (30.0, 30.0), (0.0, 30.0)];
        let mut g = EmbObject::open(ObjKind::Fill, sq, 0);
        g.fill_on = false;
        g.outline_width = 2.0;
        g.effect = Effect::Irregular;
        g.effect_amount = 1.2;
        let a = compile_objects(std::slice::from_ref(&g), "t");
        let b = compile_objects(std::slice::from_ref(&g), "t");
        assert!(a.stats.stitch_count > 0);
        let pa: Vec<_> = a.stitches.iter().map(|s| (s.x, s.y, s.jump)).collect();
        let pb: Vec<_> = b.stitches.iter().map(|s| (s.x, s.y, s.jump)).collect();
        assert_eq!(pa, pb, "el ruido debe ser determinista");
        // El borde ondulado debe separarse de la arista recta del cuadrado.
        let dev = |s: &Stitch| {
            let dx = s.x.abs().min((s.x - 30.0).abs());
            let dy = s.y.abs().min((s.y - 30.0).abs());
            dx.min(dy)
        };
        let maxdev = a
            .stitches
            .iter()
            .filter(|s| !s.jump)
            .map(dev)
            .fold(0.0f32, f32::max);
        assert!(
            maxdev > 0.15,
            "el borde irregular no se separa de la arista: {maxdev}"
        );
    }

    #[test]
    fn efecto_liquid_varia_el_ancho() {
        let line = vec![(0.0, 0.0), (40.0, 0.0)];
        let mut s = EmbObject::open(ObjKind::Satin, line, 0);
        s.width = 6.0;
        s.density = 0.6;
        s.effect = Effect::Liquid;
        s.effect_amount = 0.6;
        let d = compile_objects(&[s], "t");
        let ys: Vec<f32> = d
            .stitches
            .iter()
            .filter(|s| !s.jump)
            .map(|s| s.y.abs())
            .collect();
        let mx = ys.iter().cloned().fold(0.0f32, f32::max);
        let mn = ys.iter().cloned().fold(f32::MAX, f32::min);
        assert!(mx > 2.5, "debe llegar al ancho completo: {mx}");
        assert!(mn < 2.0, "debe estrecharse: {mn}");
    }

    #[test]
    fn efecto_florentine_cambia_la_textura() {
        let sq = vec![(0.0, 0.0), (40.0, 0.0), (40.0, 40.0), (0.0, 40.0)];
        let mut g = EmbObject::open(ObjKind::Fill, sq, 0);
        g.outline_on = false;
        g.density = 3.0;
        let base = compile_objects(std::slice::from_ref(&g), "t");
        g.effect = Effect::Florentine;
        let fx = compile_objects(&[g], "t");
        assert!(fx.stats.stitch_count > 0);
        let same = base.stitches.len() == fx.stitches.len()
            && base
                .stitches
                .iter()
                .zip(fx.stitches.iter())
                .all(|(a, b)| (a.x - b.x).abs() < 1e-4 && (a.y - b.y).abs() < 1e-4);
        assert!(!same, "Florentine debe cambiar la textura del relleno");
        for s in &fx.stitches {
            assert!(
                s.x > -1.0 && s.x < 41.0 && s.y > -1.5 && s.y < 41.5,
                "puntada fuera del área: ({}, {})",
                s.x,
                s.y
            );
        }
    }

    #[test]
    fn efecto_division_flexible_corta_las_pasadas() {
        let sq = vec![(0.0, 0.0), (60.0, 0.0), (60.0, 30.0), (0.0, 30.0)];
        let mut g = EmbObject::open(ObjKind::Fill, sq, 0);
        g.outline_on = false;
        g.density = 3.0;
        let base = compile_objects(std::slice::from_ref(&g), "t");
        g.effect = Effect::FlexDivision;
        g.effect_amount = 10.0;
        let fx = compile_objects(&[g], "t");
        let jumps = |d: &Design| d.stitches.iter().filter(|s| s.jump).count();
        let longest = |d: &Design| {
            d.stitches
                .windows(2)
                .filter(|w| !w[1].jump)
                .map(|w| {
                    ((w[1].x - w[0].x).powi(2) + (w[1].y - w[0].y).powi(2)).sqrt()
                })
                .fold(0.0f32, f32::max)
        };
        assert!(
            jumps(&fx) > jumps(&base) * 3,
            "debe haber saltos por bloque: {} vs {}",
            jumps(&fx),
            jumps(&base)
        );
        assert!(
            longest(&fx) < longest(&base),
            "las travesías deben acortarse: {} vs {}",
            longest(&fx),
            longest(&base)
        );
    }

    /// Genera `target/preview_lettering.png` para revisar el lettering a ojo.
    /// Se ejecuta a mano: `cargo test --release preview_lettering -- --ignored`.
    #[test]
    #[ignore]
    fn preview_lettering_png() {
        let mut t = EmbObject::open(ObjKind::Lettering, vec![(0.0, 15.0)], 2);
        t.text = "Ñandú 2026 · áéíóú".to_string();
        t.size = 15.0;
        t.density = 0.35;
        let d = compile_objects(&[t], "preview");
        let pad = 5.0f32;
        let s = 12.0f32;
        let w = (((d.stats.max_x - d.stats.min_x) + pad * 2.0) * s).ceil() as u32;
        let h = (((d.stats.max_y - d.stats.min_y) + pad * 2.0) * s).ceil() as u32;
        let mut img = image::RgbaImage::from_pixel(w, h, image::Rgba([255, 255, 255, 255]));
        let fg = image::Rgba([0x1A, 0x1A, 0x1A, 0xFF]);
        let to_px = |x: f32, y: f32| {
            (
                ((x - d.stats.min_x + pad) * s) as i32,
                ((d.stats.max_y + pad - y) * s) as i32,
            )
        };
        let mut prev: Option<(f32, f32)> = None;
        for st in &d.stitches {
            if !st.jump {
                if let Some(p) = prev {
                    let a = to_px(p.0, p.1);
                    let b = to_px(st.x, st.y);
                    let steps = (b.0 - a.0).abs().max((b.1 - a.1).abs()).max(1);
                    for i in 0..=steps {
                        let tt = i as f32 / steps as f32;
                        let x = a.0 + ((b.0 - a.0) as f32 * tt) as i32;
                        let y = a.1 + ((b.1 - a.1) as f32 * tt) as i32;
                        if x >= 0 && y >= 0 && (x as u32) < w && (y as u32) < h {
                            img.put_pixel(x as u32, y as u32, fg);
                        }
                    }
                }
            }
            prev = Some((st.x, st.y));
        }
        let path = std::env::current_dir()
            .unwrap()
            .join("target/preview_lettering.png");
        img.save(&path).unwrap();
        println!("preview: {} ({w}×{h})", path.display());
    }

    /// Vista rápida de los efectos, una celda por efecto:
    /// `cargo test --release preview_efectos -- --ignored`.
    #[test]
    #[ignore]
    fn preview_efectos_png() {
        let cell = |i: usize| (10.0 + (i % 3) as f32 * 70.0, 10.0 + (i / 3) as f32 * 60.0);
        let rect = |x: f32, y: f32, w: f32, h: f32| {
            vec![(x, y), (x + w, y), (x + w, y + h), (x, y + h)]
        };
        let mut objs: Vec<EmbObject> = Vec::new();

        let mut e = EmbObject::open(ObjKind::Run, rect(cell(0).0, cell(0).1, 50.0, 30.0), 0);
        e.width = 5.0;
        e.density = 1.2;
        e.effect = Effect::EStitch;
        e.effect_amount = 0.4;
        objs.push(e);

        let mut f = EmbObject::open(ObjKind::Fill, rect(cell(1).0, cell(1).1, 50.0, 30.0), 1);
        f.density = 1.6;
        f.effect = Effect::Florentine;
        f.effect_amount = 0.3;
        objs.push(f);

        let mut ir = EmbObject::open(ObjKind::Fill, rect(cell(2).0, cell(2).1, 50.0, 30.0), 2);
        ir.fill_on = false;
        ir.outline_width = 3.0;
        ir.effect = Effect::Irregular;
        ir.effect_amount = 1.5;
        objs.push(ir);

        let p = cell(3);
        let mut l = EmbObject::open(
            ObjKind::Satin,
            vec![
                (p.0, p.1 + 15.0),
                (p.0 + 25.0, p.1 + 25.0),
                (p.0 + 50.0, p.1 + 10.0),
            ],
            3,
        );
        l.width = 9.0;
        l.density = 0.5;
        l.effect = Effect::Liquid;
        l.effect_amount = 0.6;
        objs.push(l);

        let mut fx = EmbObject::open(ObjKind::Fill, rect(cell(4).0, cell(4).1, 50.0, 30.0), 4);
        fx.density = 2.2;
        fx.outline_on = false;
        fx.effect = Effect::FlexDivision;
        fx.effect_amount = 12.0;
        objs.push(fx);

        let mut t = EmbObject::open(ObjKind::Lettering, vec![(cell(5).0, cell(5).1)], 5);
        t.text = "EG".into();
        t.size = 26.0;
        t.density = 0.5;
        t.effect = Effect::Florentine;
        objs.push(t);

        // Los tres rellenos especiales.
        let mut ap = EmbObject::open(ObjKind::Fill, rect(cell(6).0, cell(6).1, 50.0, 30.0), 6);
        ap.effect = Effect::Applique;
        ap.effect_amount = 3.0;
        ap.fill_on = false;
        objs.push(ap);

        let mut cs = EmbObject::open(ObjKind::Fill, rect(cell(7).0, cell(7).1, 50.0, 30.0), 7);
        cs.effect = Effect::CrossStitch;
        cs.effect_amount = 4.0;
        objs.push(cs);

        let mut fs = EmbObject::open(ObjKind::Fill, rect(cell(8).0, cell(8).1, 50.0, 30.0), 8);
        fs.effect = Effect::Fsl;
        fs.effect_amount = 5.0;
        objs.push(fs);

        let d = compile_objects(&objs, "efectos");
        let pad = 5.0f32;
        let s = 4.0f32;
        let w = (((d.stats.max_x - d.stats.min_x) + pad * 2.0) * s).ceil() as u32;
        let h = (((d.stats.max_y - d.stats.min_y) + pad * 2.0) * s).ceil() as u32;
        let mut img = image::RgbaImage::from_pixel(w, h, image::Rgba([255, 255, 255, 255]));
        let fg = image::Rgba([0x1A, 0x1A, 0x1A, 0xFF]);
        let to_px = |x: f32, y: f32| {
            (
                ((x - d.stats.min_x + pad) * s) as i32,
                ((d.stats.max_y + pad - y) * s) as i32,
            )
        };
        let mut prev: Option<(f32, f32)> = None;
        for st in &d.stitches {
            if !st.jump {
                if let Some(p) = prev {
                    let a = to_px(p.0, p.1);
                    let b = to_px(st.x, st.y);
                    let steps = (b.0 - a.0).abs().max((b.1 - a.1).abs()).max(1);
                    for i in 0..=steps {
                        let tt = i as f32 / steps as f32;
                        let x = a.0 + ((b.0 - a.0) as f32 * tt) as i32;
                        let y = a.1 + ((b.1 - a.1) as f32 * tt) as i32;
                        if x >= 0 && y >= 0 && (x as u32) < w && (y as u32) < h {
                            img.put_pixel(x as u32, y as u32, fg);
                        }
                    }
                }
            }
            prev = Some((st.x, st.y));
        }
        let path = std::env::current_dir()
            .unwrap()
            .join("target/preview_efectos.png");
        img.save(&path).unwrap();
        println!("preview: {} ({w}×{h})", path.display());
    }

    #[test]
    fn aplique_anade_guia_hilvan_y_borde() {
        let mut o = EmbObject::open(
            ObjKind::Fill,
            vec![(0.0, 0.0), (40.0, 0.0), (40.0, 30.0), (0.0, 30.0)],
            0,
        );
        o.fill_on = false;
        let base = compile_objects(std::slice::from_ref(&o), "base")
            .stitches
            .len();
        o.effect = Effect::Applique;
        o.effect_amount = 3.0;
        let d = compile_objects(std::slice::from_ref(&o), "aplique");
        assert!(
            d.stitches.len() > base + 60,
            "el aplique debe añadir guía, hilván y borde ({base} -> {})",
            d.stitches.len()
        );
        // La línea de colocación queda 2 mm por fuera del contorno.
        assert!(
            d.stats.min_x < -1.0,
            "la guía de colocación debe salir del contorno: {}",
            d.stats.min_x
        );
    }

    #[test]
    fn punto_de_cruz_genera_aspas_cortas() {
        let mut o = EmbObject::open(
            ObjKind::Fill,
            vec![(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (0.0, 20.0)],
            0,
        );
        o.outline_on = false;
        o.effect = Effect::CrossStitch;
        o.effect_amount = 4.0;
        let d = compile_objects(std::slice::from_ref(&o), "cruz");
        assert!(
            d.stitches.len() > 40,
            "debe haber varias aspas: {}",
            d.stitches.len()
        );
        let longest = d
            .stitches
            .windows(2)
            .filter(|w| !w[0].jump && !w[1].jump)
            .map(|w| ((w[1].x - w[0].x).powi(2) + (w[1].y - w[0].y).powi(2)).sqrt())
            .fold(0.0f32, f32::max);
        assert!(longest < 6.0, "las aspas deben ser cortas: {longest}");
    }

    #[test]
    fn encaje_fsl_tiene_borde_y_celosia() {
        let mut o = EmbObject::open(
            ObjKind::Fill,
            vec![(0.0, 0.0), (40.0, 0.0), (40.0, 30.0), (0.0, 30.0)],
            0,
        );
        o.outline_on = false;
        o.fill_on = false;
        o.effect = Effect::Fsl;
        o.effect_amount = 5.0;
        let d = compile_objects(std::slice::from_ref(&o), "fsl");
        assert!(
            d.stitches.len() > 120,
            "el encaje debe tener borde y barras: {}",
            d.stitches.len()
        );
        // Todo queda dentro del contorno (el borde satén sobresale < 1 mm).
        assert!(d.stats.min_x > -1.5 && d.stats.max_x < 41.5);
        assert!(d.stats.min_y > -1.5 && d.stats.max_y < 31.5);
    }
}

#[cfg(test)]
mod tests_fill {
    use super::*;

    #[test]
    fn remate_automatico_anade_puntadas() {
        let mut o = EmbObject::open(ObjKind::Satin, vec![(0.0, 0.0), (30.0, 0.0)], 0);
        o.width = 6.0;
        o.density = 0.6;
        let base = compile_objects(std::slice::from_ref(&o), "a")
            .stitches
            .len();
        o.auto_lock = true;
        o.lock_len = 0.6;
        let with = compile_objects(std::slice::from_ref(&o), "b")
            .stitches
            .len();
        assert!(
            with >= base + 10,
            "el remate debe añadir 5 puntadas por extremo ({base} -> {with})"
        );
    }

    #[test]
    fn compensacion_negativa_expande_el_relleno() {
        let mut base = EmbObject::open(
            ObjKind::Fill,
            vec![(0.0, 0.0), (20.0, 0.0), (20.0, 15.0), (0.0, 15.0)],
            0,
        );
        base.outline_on = false;
        base.density = 1.0;
        let mut exp = base.clone();
        exp.margin = -1.0;
        let a = compile_objects(std::slice::from_ref(&base), "a");
        let b = compile_objects(std::slice::from_ref(&exp), "b");
        assert!(
            b.stats.width_mm() > a.stats.width_mm() + 1.0,
            "la compensación positiva debe expandir el relleno ({} -> {})",
            a.stats.width_mm(),
            b.stats.width_mm()
        );
    }

    #[test]
    fn underlay_anade_anclaje() {
        let mut fill = EmbObject::open(
            ObjKind::Fill,
            vec![(0.0, 0.0), (20.0, 0.0), (20.0, 15.0), (0.0, 15.0)],
            0,
        );
        fill.density = 1.0;
        let base = compile_objects(std::slice::from_ref(&fill), "a")
            .stitches
            .len();
        fill.underlay = true;
        let with = compile_objects(std::slice::from_ref(&fill), "b")
            .stitches
            .len();
        assert!(
            with > base,
            "el underlay del relleno debe añadir puntadas ({base} -> {with})"
        );

        let mut satin = EmbObject::open(ObjKind::Satin, vec![(0.0, 0.0), (30.0, 0.0)], 0);
        satin.width = 6.0;
        satin.density = 0.5;
        let base = compile_objects(std::slice::from_ref(&satin), "c")
            .stitches
            .len();
        satin.underlay = true;
        let with = compile_objects(std::slice::from_ref(&satin), "d")
            .stitches
            .len();
        assert!(
            with > base,
            "el underlay del satén debe añadir la corrida central ({base} -> {with})"
        );
    }

    #[test]
    fn lettering_saten_traza_el_contorno() {
        let mut relleno = EmbObject::open(ObjKind::Lettering, vec![(0.0, 25.0)], 0);
        relleno.text = "I".to_string();
        relleno.size = 15.0;
        relleno.density = 0.4;
        relleno.width = 3.0;
        let mut satin = relleno.clone();
        satin.letter_satin = true;
        let a = compile_objects(&[relleno], "a");
        let b = compile_objects(&[satin], "b");
        assert!(!b.stitches.is_empty(), "el lettering satén no generó puntadas");
        let wa = a.stats.max_x - a.stats.min_x;
        let wb = b.stats.max_x - b.stats.min_x;
        assert!(
            wb > wa + 1.0,
            "el satén debe ensanchar el trazo de la letra ({wa} -> {wb})"
        );
    }

    #[test]
    fn lettering_respeta_espaciado_y_linea_base() {
        let mut base = EmbObject::open(ObjKind::Lettering, vec![(0.0, 20.0)], 0);
        base.text = "II".to_string();
        base.size = 10.0;
        base.density = 0.5;
        let d0 = compile_objects(&[base.clone()], "a");
        let mut spaced = base.clone();
        spaced.letter_spacing = 4.0;
        let d1 = compile_objects(&[spaced], "b");
        let w0 = d0.stats.max_x - d0.stats.min_x;
        let w1 = d1.stats.max_x - d1.stats.min_x;
        assert!(
            w1 > w0 + 2.0,
            "el entreletra debe ensanchar el texto ({w0} -> {w1})"
        );
        let mut raised = base;
        raised.baseline = 5.0;
        let d2 = compile_objects(&[raised], "c");
        assert!(
            (d2.stats.max_y - d0.stats.max_y - 5.0).abs() < 0.2,
            "la línea base debe subir el texto 5 mm"
        );
    }

    #[test]
    fn kerning_manual_estrecha_el_texto() {
        let mut base = EmbObject::open(ObjKind::Lettering, vec![(0.0, 20.0)], 0);
        base.text = "AV".to_string();
        base.size = 12.0;
        base.density = 0.5;
        let d0 = compile_objects(&[base.clone()], "a");
        let mut kerned = base;
        kerned.kerning = vec![('A', 'V', -2.0)];
        let d1 = compile_objects(&[kerned.clone()], "b");
        let w0 = d0.stats.max_x - d0.stats.min_x;
        let w1 = d1.stats.max_x - d1.stats.min_x;
        assert!(
            w1 < w0 - 0.5,
            "el kerning manual debe acercar las letras ({w0} -> {w1})"
        );
        assert_eq!(kerned.pair_kern('A', 'V'), -2.0);
        assert_eq!(kerned.pair_kern('V', 'A'), 0.0);
        let con_pares = measure_text_with("AV", 12.0, 0, 0.0, &[('A', 'V', -2.0)]);
        let sin_pares = measure_text("AV", 12.0, 0, 0.0);
        assert!(
            (sin_pares - con_pares - 2.0).abs() < 0.01,
            "measure_text_with debe restar el par ({sin_pares} -> {con_pares})"
        );
    }

    #[test]
    fn lentejuelas_cosen_discos_dentro_del_contorno() {
        let mut o = EmbObject::open(ObjKind::Fill, ellipse_points(12.0, 10.0, 64), 0);
        o.density = 0.45;
        o.sequin = true;
        o.sequin_diameter = 3.0;
        o.sequin_spacing = 0.5;
        o.sequin_tack = true;
        let d = compile_objects(&[o.clone()], "lentejuelas");
        assert!(
            d.stitches.len() > 300,
            "la rejilla de lentejuelas generó pocas puntadas: {}",
            d.stitches.len()
        );
        for s in &d.stitches {
            // Los discos se mantienen dentro de la elipse (con su anillo).
            let r = (s.x / 12.0).powi(2) + (s.y / 10.0).powi(2);
            assert!(
                r <= 1.2,
                "puntada fuera del área de lentejuelas: ({}, {})",
                s.x,
                s.y
            );
        }
        let mut vacio = o;
        vacio.sequin = false;
        vacio.fill_on = false;
        vacio.outline_on = false;
        let sin = compile_objects(&[vacio], "sin-lentejuelas");
        assert!(
            sin.stitches.len() < 10,
            "un relleno vacío no debe coser: {}",
            sin.stitches.len()
        );
    }

    #[test]
    fn input_c_respeta_la_subcapa() {
        let pts = vec![(0.0, 0.0), (0.0, 10.0), (10.0, 0.0), (10.0, 10.0)];
        let mut con = EmbObject::open(ObjKind::InputC, pts.clone(), 0);
        con.width = 8.0;
        con.density = 1.0;
        con.sublayer = true;
        let mut sin = con.clone();
        sin.sublayer = false;
        let a = compile_objects(&[con], "a").stitches.len();
        let b = compile_objects(&[sin], "b").stitches.len();
        assert!(
            a > b,
            "la subcapa central debe añadir puntadas ({a} vs {b})"
        );
    }

    #[test]
    fn union_de_corrida_aplica_esquinas() {
        let pts = vec![(0.0, 0.0), (10.0, 10.0), (20.0, 0.0)];
        let m = apply_join(&pts, Join::Miter, 3.0);
        assert_eq!(m.len(), 3, "viva conserva el vértice");
        let b = apply_join(&pts, Join::Bevel, 3.0);
        assert_eq!(b.len(), 4, "chaflán añade dos puntos");
        let top_b = b.iter().map(|p| p.1).fold(f32::NEG_INFINITY, f32::max);
        assert!(top_b < 8.5, "el chaflán corta la esquina ({top_b})");
        let r = apply_join(&pts, Join::Round, 3.0);
        assert!(r.len() > b.len(), "el arco añade varios puntos");
        let top_r = r.iter().map(|p| p.1).fold(f32::NEG_INFINITY, f32::max);
        assert!(
            (top_r - (10.0 - 3.0 / 2.0f32.sqrt())).abs() < 0.1,
            "el arco pasa a radio 3 del vértice ({top_r})"
        );
        // El compilador usa la unión: viva conserva la esquina, redondeada no.
        let mut vivo = EmbObject::open(ObjKind::Run, pts.clone(), 0);
        vivo.join = Join::Miter;
        vivo.width = 6.0;
        let mut redondo = vivo.clone();
        redondo.join = Join::Round;
        let d0 = compile_objects(&[vivo], "a");
        let d1 = compile_objects(&[redondo], "b");
        let t0 = d0.stats.max_y;
        let t1 = d1.stats.max_y;
        assert!(t1 < t0 - 1.5, "la unión redondeada recorta la esquina");
    }

    #[test]
    fn fill_respeta_margen_y_ancho_de_contorno() {
        let pts = vec![(0.0, 0.0), (30.0, 0.0), (30.0, 20.0), (0.0, 20.0)];
        // La geometría del margen encoge la caja 2·margen por eje.
        let ins = inset_points(&pts, 5.0);
        let (mut ix0, mut ix1) = (f32::INFINITY, f32::NEG_INFINITY);
        for &(x, _) in &ins {
            ix0 = ix0.min(x);
            ix1 = ix1.max(x);
        }
        assert!(
            (ix1 - ix0 - 20.0).abs() < 0.01,
            "el margen de 5 mm debe dejar 20 mm de ancho ({ix0} -> {ix1})"
        );
        // Y el relleno compilado usa esa geometría (caja menor).
        let mut sin = EmbObject::open(ObjKind::Fill, pts.clone(), 0);
        sin.outline_on = false;
        sin.density = 1.0;
        let mut con = sin.clone();
        con.margin = 5.0;
        let a = compile_objects(&[sin], "a");
        let b = compile_objects(&[con], "b");
        let wa = a.stats.max_x - a.stats.min_x;
        let wb = b.stats.max_x - b.stats.min_x;
        assert!(
            wb < wa - 3.0,
            "el margen debe encoger el relleno ({wa} -> {wb})"
        );
        // El ancho de contorno es independiente del ancho de satén: un zigzag
        // más ancho desborda la forma original y crece la caja.
        let mut fino = EmbObject::open(ObjKind::Fill, pts.clone(), 0);
        fino.fill_on = false;
        fino.outline_pattern = 3; // zigzag
        fino.outline_width = 0.4;
        let mut ancho = fino.clone();
        ancho.outline_width = 8.0;
        let hf = {
            let d = compile_objects(&[fino], "c");
            d.stats.max_y - d.stats.min_y
        };
        let ha = {
            let d = compile_objects(&[ancho], "d");
            d.stats.max_y - d.stats.min_y
        };
        assert!(
            ha > hf + 4.0,
            "el ancho de contorno debe ensanchar el zigzag ({hf} -> {ha})"
        );
    }

    #[test]
    fn satin_usa_la_densidad_del_objeto() {
        let pts = vec![(0.0, 0.0), (20.0, 0.0)];
        let mut denso = EmbObject::open(ObjKind::Satin, pts.clone(), 0);
        denso.width = 6.0;
        denso.density = 0.4;
        let mut suelto = EmbObject::open(ObjKind::Satin, pts, 0);
        suelto.width = 6.0;
        suelto.density = 1.2;
        let a = compile_objects(&[denso], "a").stitches.len();
        let b = compile_objects(&[suelto], "b").stitches.len();
        assert!(
            a > b,
            "más densidad debe producir más puntadas ({a} vs {b})"
        );
    }

    #[test]
    fn fill_triangulo_con_relleno_y_saltos() {
        // Regresión: sin cerrar el polígono en scanline_chords, un triángulo
        // girado 45° perdía TODAS las cuerdas de relleno.
        let tri = vec![(-61.3, 25.3), (55.3, 25.3), (55.3, -41.3)];
        let mut g = EmbObject::open(ObjKind::Fill, tri, 1);
        g.density = 2.5;
        g.angle = 45.0;
        g.fill_on = true;
        g.outline_on = true;
        let d = compile_objects(&[g], "t");
        assert!(d.stats.jump_count > 0, "el relleno debe generar saltos");
    }

    #[test]
    fn agujero_reduce_puntadas_del_relleno() {
        let sq = vec![(0.0, 0.0), (40.0, 0.0), (40.0, 40.0), (0.0, 40.0)];
        let mut g = EmbObject::open(ObjKind::Fill, sq, 0);
        g.outline_on = false;
        g.density = 1.0;
        // Longitud real de hilo: los saltos no cosen y no cuentan.
        let hilo = |d: &Design| {
            let mut total = 0.0;
            let mut prev: Option<(f32, f32)> = None;
            for s in &d.stitches {
                if let Some(p) = prev {
                    if !s.jump {
                        total += (s.x - p.0).hypot(s.y - p.1);
                    }
                }
                prev = Some((s.x, s.y));
            }
            total
        };
        let base = hilo(&compile_objects(std::slice::from_ref(&g), "a"));
        g.add_hole(vec![(12.0, 12.0), (28.0, 12.0), (28.0, 28.0), (12.0, 28.0)]);
        let con_hueco = hilo(&compile_objects(std::slice::from_ref(&g), "b"));
        assert!(
            con_hueco < base,
            "el agujero debe quitar hilo ({base} -> {con_hueco})"
        );
        // Ninguna puntada de relleno debe caer dentro del hueco.
        let d = compile_objects(std::slice::from_ref(&g), "c");
        for s in &d.stitches {
            if s.jump {
                continue;
            }
            assert!(
                !(s.x > 13.0 && s.x < 27.0 && s.y > 13.0 && s.y < 27.0),
                "puntada dentro del agujero: ({}, {})",
                s.x,
                s.y
            );
        }
    }

    #[test]
    fn mover_relleno_arrastra_sus_agujeros() {
        let mut g = EmbObject::open(
            ObjKind::Fill,
            vec![(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (0.0, 20.0)],
            0,
        );
        g.add_hole(vec![(5.0, 5.0), (10.0, 5.0), (10.0, 10.0)]);
        g.translate(10.0, -3.0);
        assert_eq!(g.points[0], (10.0, -3.0));
        assert_eq!(g.holes[0][0], (15.0, 2.0));
    }
}

#[cfg(test)]
mod tests_offsets {
    use super::*;

    fn cuadrado(size: f32) -> Vec<(f32, f32)> {
        vec![(0.0, 0.0), (size, 0.0), (size, size), (0.0, size)]
    }

    fn caja(pts: &[(f32, f32)]) -> (f32, f32, f32, f32) {
        let mut b = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for &(x, y) in pts {
            b.0 = b.0.min(x);
            b.1 = b.1.min(y);
            b.2 = b.2.max(x);
            b.3 = b.3.max(y);
        }
        b
    }

    #[test]
    fn desfase_expande_y_encoge_el_poligono() {
        let sq = cuadrado(40.0);
        let (x0, y0, x1, y1) = caja(&offset_polygon(&sq, 5.0));
        assert!((x0 + 5.0).abs() < 0.01 && (y0 + 5.0).abs() < 0.01);
        assert!((x1 - 45.0).abs() < 0.01 && (y1 - 45.0).abs() < 0.01);
        let (x0, y0, x1, y1) = caja(&offset_polygon(&sq, -5.0));
        assert!((x0 - 5.0).abs() < 0.01 && (y0 - 5.0).abs() < 0.01);
        assert!((x1 - 35.0).abs() < 0.01 && (y1 - 35.0).abs() < 0.01);
    }

    #[test]
    fn desfase_abierto_mantiene_la_distancia() {
        let linea = vec![(0.0, 0.0), (20.0, 0.0), (20.0, 20.0)];
        let izq = offset_open_path(&linea, 3.0);
        // Y↑: a la izquierda de +X queda arriba; en la esquina el inglete
        // avanza 3/√2 en cada eje.
        let m = 3.0 / 2f32.sqrt();
        assert!((izq[0].1 - 3.0).abs() < 1e-4);
        assert!((izq[1].0 - (20.0 - m)).abs() < 1e-3);
        assert!((izq[1].1 - m).abs() < 1e-3);
        let der = offset_open_path(&linea, -3.0);
        assert!((der[0].1 + 3.0).abs() < 1e-4);
    }

    #[test]
    fn desfases_multiples_y_borde() {
        let mut g = EmbObject::open(ObjKind::Fill, cuadrado(40.0), 0);
        g.density = 1.0;
        let anillos = offset_objects(&g, 3.0, 3, false, false);
        assert_eq!(anillos.len(), 3);
        assert!(anillos.iter().all(|o| o.kind == ObjKind::Run));
        // Cada anillo es mayor que el anterior.
        let w: Vec<f32> = anillos
            .iter()
            .map(|o| caja(&o.points).2 - caja(&o.points).0)
            .collect();
        assert!(w[0] < w[1] && w[1] < w[2], "anillos crecientes: {w:?}");
        // El borde satén se apoya por fuera: su eje queda a media anchura del
        // contorno (2 mm) y el satén cubre de -4 a 0.
        let borde = border_object(&g, 4.0).expect("borde");
        assert_eq!(borde.kind, ObjKind::Satin);
        let (x0, _, x1, _) = caja(&borde.points);
        assert!((x0 + 2.0).abs() < 0.1 && (x1 - 42.0).abs() < 0.1, "eje: {x0}..{x1}");
        assert!(compile_objects(&[borde], "b").stitches.len() > 10);
    }

    #[test]
    fn mezcla_interpola_geometria_y_color() {
        let a = EmbObject::open(ObjKind::Fill, cuadrado(20.0), 0);
        let b = EmbObject::open(
            ObjKind::Fill,
            vec![
                (30.0, 10.0),
                (50.0, 10.0),
                (50.0, 30.0),
                (30.0, 30.0),
            ],
            3,
        );
        let pasos = blend_objects(&a, &b, 3);
        assert_eq!(pasos.len(), 3);
        // El paso central queda entre las dos cajas.
        let (x0, _, x1, _) = caja(&pasos[1].points);
        assert!(x0 > 2.0 && x1 < 48.0);
        assert_ne!(pasos[1].color, a.color);
        assert_ne!(pasos[1].color, b.color);
        // Sin dos contornos cerrados no hay mezcla.
        let abierto = EmbObject::open(
            ObjKind::Run,
            vec![(0.0, 0.0), (10.0, 0.0)],
            0,
        );
        assert!(blend_objects(&abierto, &b, 2).is_empty());
    }
}

#[cfg(test)]
mod tests_bezier {
    use super::*;

    #[test]
    fn curva_bezier_desvia_el_tramo() {
        let pts = vec![(0.0, 0.0), (20.0, 0.0)];
        let mut h = vec![
            ((0.0, 0.0), (0.0, 0.0)),
            ((20.0, 0.0), (20.0, 0.0)),
        ];
        h[0].1 = (7.0, 10.0);
        h[1].0 = (13.0, 10.0);
        let path = sample_bezier(&pts, &h, false);
        assert!(path.len() > 10, "la curva se subdivide");
        assert_eq!(*path.first().unwrap(), pts[0]);
        assert_eq!(*path.last().unwrap(), pts[1]);
        let maxy = path.iter().map(|p| p.1).fold(f32::MIN, f32::max);
        assert!(maxy > 6.0, "la curva sube: {maxy}");
        // Sin tiradores la ruta es la polilínea original, sin muestrear.
        let recta = sample_bezier(
            &pts,
            &[
                ((0.0, 0.0), (0.0, 0.0)),
                ((20.0, 0.0), (20.0, 0.0)),
            ],
            false,
        );
        assert_eq!(recta, pts);
    }

    #[test]
    fn relleno_cerrado_sigue_la_curva() {
        let mut g = EmbObject::open(
            ObjKind::Fill,
            vec![(-10.0, -10.0), (10.0, -10.0), (10.0, 10.0), (-10.0, 10.0)],
            0,
        );
        g.handles[2].1 = (10.0, 18.0);
        g.handles[3].0 = (-10.0, 18.0);
        assert!(g.has_bezier());
        let path = g.sampled_points();
        assert!(path.iter().any(|p| p.1 > 14.0), "la ruta se abomba");
        let d = compile_objects(&[g], "curva");
        assert!(
            d.stitches.iter().any(|s| s.y > 14.0),
            "el relleno sigue la curva"
        );
    }

    #[test]
    fn nodo_suave_y_esquina() {
        let mut g = EmbObject::open(
            ObjKind::Fill,
            vec![(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (0.0, 20.0)],
            0,
        );
        assert!(!g.has_bezier());
        g.smooth_node(0);
        assert!(g.has_bezier());
        assert!(g.node_is_smooth(0));
        // Tiradores simétricos y alineados con los vecinos (curva cerrada).
        let p = g.points[0];
        let h = g.handles[0];
        assert!(((h.1 .0 - p.0) - (p.0 - h.0 .0)).abs() < 1e-3);
        assert!(((h.1 .1 - p.1) - (p.1 - h.0 .1)).abs() < 1e-3);
        g.corner_node(0);
        assert!(!g.node_is_smooth(0));
        assert!(!g.has_bezier());
    }

    #[test]
    fn mover_insertar_y_borrar_conserva_los_tiradores() {
        let mut g = EmbObject::open(
            ObjKind::Fill,
            vec![(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (0.0, 20.0)],
            0,
        );
        g.smooth_node(1);
        let h0 = g.handles[1];
        g.translate(5.0, -2.0);
        assert!((g.handles[1].0 .0 - (h0.0 .0 + 5.0)).abs() < 1e-4);
        assert!((g.handles[1].1 .1 - (h0.1 .1 - 2.0)).abs() < 1e-4);
        g.insert_point(2, (20.0, 10.0));
        assert_eq!(g.points.len(), 5);
        assert_eq!(g.handles.len(), 5);
        assert!(!g.node_is_smooth(2), "el nodo insertado es esquina");
        g.remove_point(2);
        assert_eq!(g.points.len(), 4);
        assert_eq!(g.handles.len(), 4);
        g.reverse_points();
        assert_eq!(g.points[0], (5.0, 18.0));
        assert_eq!(g.handles.len(), 4);
    }
}

#[cfg(test)]
mod tests_p21 {
    use super::*;

    fn caja(pts: &[(f32, f32)]) -> (f32, f32, f32, f32) {
        let mut b = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for &(x, y) in pts {
            b.0 = b.0.min(x);
            b.1 = b.1.min(y);
            b.2 = b.2.max(x);
            b.3 = b.3.max(y);
        }
        b
    }

    #[test]
    fn laydown_anade_rejilla_bajo_el_relleno() {
        let pts = vec![(-20.0, -15.0), (20.0, -15.0), (20.0, 15.0), (-20.0, 15.0)];
        let mut sin = EmbObject::open(ObjKind::Fill, pts.clone(), 0);
        sin.density = 2.0;
        sin.fill_on = false;
        sin.outline_on = false;
        let mut con = sin.clone();
        con.laydown = true;
        let a = compile_objects(&[sin], "sin base");
        let b = compile_objects(&[con], "con base");
        assert!(
            b.stitches.len() > a.stitches.len() + 10,
            "la base añade puntadas: {} vs {}",
            b.stitches.len(),
            a.stitches.len()
        );
        // La rejilla va en dos diagonales: hay puntadas dentro del relleno.
        assert!(b
            .stitches
            .iter()
            .any(|s| s.x.abs() < 19.0 && s.y.abs() < 14.0));
    }

    #[test]
    fn ojal_tiene_ranura_y_ribete_saten() {
        let o = buttonhole_object((10.0, 0.0), 24.0, 6.0, 2.0, 3, 0.0);
        assert!(o.buttonhole);
        assert!(!o.fill_on);
        assert_eq!(o.outline_pattern, 4);
        assert_eq!(o.holes.len(), 1);
        let (x0, y0, x1, y1) = caja(&o.points);
        assert!((x1 - x0 - 24.0).abs() < 0.5, "largo exterior");
        assert!((y1 - y0 - 6.0).abs() < 0.5, "ancho exterior");
        let (hx0, hy0, hx1, hy1) = caja(&o.holes[0]);
        assert!(hx1 - hx0 < x1 - x0 && hy1 - hy0 < y1 - y0);
        let d = compile_objects(&[o], "ojal");
        assert!(!d.stitches.is_empty(), "el ribete satén produce puntadas");
        // A 90° el ojal queda vertical.
        let v = buttonhole_object((0.0, 0.0), 24.0, 6.0, 2.0, 3, 90.0);
        let (vx0, vy0, vx1, vy1) = caja(&v.points);
        assert!((vx1 - vx0) < (vy1 - vy0), "el ojal girado es vertical");
    }

    #[test]
    fn monograma_centra_letras_y_marco() {
        let objs = monogram_objects((5.0, -2.0), "AB", 18.0, 0, 0, 2.0, 3);
        assert_eq!(objs.len(), 2);
        assert_eq!(objs[0].kind, ObjKind::Fill);
        assert!(!objs[0].fill_on);
        assert_eq!(objs[0].outline_pattern, 4);
        let letras = &objs[1];
        assert_eq!(letras.kind, ObjKind::Lettering);
        assert_eq!(letras.text, "AB");
        let w = measure_text("AB", 18.0, 0, 0.0);
        assert!((letras.points[0].0 - (5.0 - w * 0.5)).abs() < 0.01);
        assert!((letras.points[0].1 - 7.0).abs() < 0.01);
        let d = compile_objects(&objs, "monograma");
        assert!(!d.stitches.is_empty(), "marco y letras se cosen");
        // Los cinco marcos generan un contorno cerrado.
        for frame in 0..MONOGRAM_FRAME_NAMES.len() {
            let m = monogram_objects((0.0, 0.0), "A", 12.0, 0, frame, 1.5, 0);
            assert!(m[0].points.len() >= 4, "marco {frame}");
        }
    }

    #[test]
    fn nombres_de_equipo_en_cuadricula() {
        let objs = team_name_objects((0.0, 0.0), "ANA\nLUIS\nMARTA", 2, 8.0, 0, 4.0, 10.0, 0);
        assert_eq!(objs.len(), 3);
        assert!(objs.iter().all(|o| o.kind == ObjKind::Lettering));
        // Dos filas: ANA/LUIS arriba y MARTA abajo; LUIS a la derecha de ANA.
        assert!(objs[0].points[0].1 > objs[2].points[0].1);
        assert!(objs[0].points[0].0 < objs[1].points[0].0);
        assert!(measure_text("MARTA", 8.0, 0, 0.0) > 0.0);
        assert!(team_name_objects((0.0, 0.0), "\n  \n", 3, 8.0, 0, 1.0, 1.0, 0).is_empty());
        assert_eq!(next_group_id(&objs), 1);
    }

    #[test]
    fn omitir_ultima_puntada_quita_una_puntada_real() {
        let sq = vec![(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (0.0, 20.0)];
        let mut o = EmbObject::open(ObjKind::Fill, sq, 0);
        o.density = 1.5;
        let base = compile_objects(std::slice::from_ref(&o), "t");
        o.omit_last = true;
        let omit = compile_objects(std::slice::from_ref(&o), "t");
        let reales = |d: &Design| d.stitches.iter().filter(|s| !s.jump).count();
        assert!(reales(&base) > 0, "el relleno debe generar puntadas");
        assert_eq!(reales(&omit) + 1, reales(&base));
        assert_eq!(omit.stats.stitch_count, reales(&omit));
        // El objeto original conserva la marca; otra compilación la respeta.
        assert!(o.omit_last);
    }
}

#[cfg(test)]
mod tests_p23 {
    use super::*;

    fn caja(pts: &[(f32, f32)]) -> (f32, f32, f32, f32) {
        pts.iter().fold(
            (f32::MAX, f32::MAX, f32::MIN, f32::MIN),
            |(x0, y0, x1, y1), p| (x0.min(p.0), y0.min(p.1), x1.max(p.0), y1.max(p.1)),
        )
    }

    #[test]
    fn envolvente_curva_el_lettering() {
        let mut plano = EmbObject::open(ObjKind::Lettering, vec![(0.0, 0.0)], 0);
        plano.text = "ABC".into();
        plano.size = 10.0;
        plano.density = 0.6;
        let recto = compile_objects(std::slice::from_ref(&plano), "recto");
        let mut curvo = plano.clone();
        curvo.envelope = vec![(0.0, 0.0), (10.0, 10.0), (20.0, 0.0)];
        let arco = compile_objects(std::slice::from_ref(&curvo), "arco");
        let reales = |d: &Design| d.stitches.iter().filter(|s| !s.jump).count();
        assert!(reales(&recto) > 0);
        assert!(reales(&arco) > 0);
        let (_, _, _, y1_recto) = caja(&recto.stitches.iter().map(|s| (s.x, s.y)).collect::<Vec<_>>());
        let (_, _, _, y1_arco) = caja(&arco.stitches.iter().map(|s| (s.x, s.y)).collect::<Vec<_>>());
        assert!(
            y1_arco > y1_recto + 2.0,
            "la envolvente debe subir el texto: recto={y1_recto}, arco={y1_arco}"
        );
        // La tangente de la ruta se usa para girar los glifos.
        let ((_, y), ang) = envelope_frame(&curvo.envelope, 0.5);
        assert!(y > 4.0, "el centro del arco sube: {y}");
        let ((_, y1), ang1) = envelope_frame(&curvo.envelope, 0.25);
        assert!(
            y1 > 3.0 && ang1 > 0.5,
            "subida con tangente positiva: {y1}, {ang1}"
        );
        let ((_, y2), ang2) = envelope_frame(&curvo.envelope, 0.75);
        assert!(
            y2 > 3.0 && ang2 < -0.5,
            "bajada con tangente negativa: {y2}, {ang2}"
        );
        let _ = ang;
    }

    #[test]
    fn conformado_desplaza_con_caida_suave() {
        let mut o = EmbObject::open(
            ObjKind::Fill,
            vec![(0.0, 0.0), (5.0, 0.0), (20.0, 0.0), (20.0, 20.0), (0.0, 20.0)],
            0,
        );
        o.smooth_node(0);
        let h0 = o.handles[0];
        shape_drag(&mut o, (0.0, 0.0), (4.0, 2.0), 10.0);
        assert!((o.points[0].0 - 4.0).abs() < 1e-4);
        assert!((o.points[0].1 - 2.0).abs() < 1e-4);
        let p1 = o.points[1];
        assert!(p1.0 > 5.0 && p1.0 < 9.0, "el punto cercano se mueve algo");
        assert_eq!(o.points[2], (20.0, 0.0), "fuera del radio no se mueve");
        assert_eq!(o.points[3], (20.0, 20.0));
        assert!(
            o.handles[0].0 .0 > h0.0 .0 + 1.0,
            "el tirador acompaña al nodo con la caída del pincel"
        );
    }

    #[test]
    fn fusion_por_espejo_duplica_y_agrupa() {
        let mut objs = vec![EmbObject::open(
            ObjKind::Fill,
            vec![(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)],
            0,
        )];
        let r = mirror_merge(&mut objs, &[0], MirrorAxis::Vertical, 10.0, 0.5);
        assert_eq!(r.created, 1);
        assert_eq!(r.merged, 0);
        assert_eq!(objs.len(), 2);
        assert!(objs[0].group > 0);
        assert_eq!(objs[0].group, objs[1].group);
        let (x0, _, x1, _) = caja(&objs[1].points);
        assert!((x0 - 10.0).abs() < 1e-3 && (x1 - 20.0).abs() < 1e-3);
        assert_eq!(r.selected.len(), 2);
    }

    #[test]
    fn fusion_por_espejo_une_corridas_que_tocan_el_eje() {
        let mut objs = vec![EmbObject::open(
            ObjKind::Run,
            vec![(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)],
            0,
        )];
        let r = mirror_merge(&mut objs, &[0], MirrorAxis::Vertical, 0.0, 0.5);
        assert_eq!(r.merged, 1);
        assert_eq!(objs.len(), 1);
        assert!(objs[0].points.len() >= 5);
        assert!(objs[0].points.iter().any(|p| p.0 < -5.0), "hay reflejo");
        // La ruta empieza y termina en el eje: queda cerrada.
        let first = *objs[0].points.first().unwrap();
        let last = *objs[0].points.last().unwrap();
        assert!((first.0 - last.0).abs() < 1e-3 && (first.1 - last.1).abs() < 1e-3);
        // El eje horizontal también se admite.
        let mut objs2 = vec![EmbObject::open(
            ObjKind::Run,
            vec![(0.0, 0.0), (5.0, 5.0)],
            0,
        )];
        let r2 = mirror_merge(&mut objs2, &[0], MirrorAxis::Horizontal, 0.0, 0.5);
        assert_eq!(r2.merged, 1);
        assert!(objs2[0].points.iter().any(|p| p.1 < -2.0));
    }

    #[test]
    fn cambiar_tipo_y_escalar_geometria() {
        let mut o = EmbObject::open(
            ObjKind::Fill,
            vec![(0.0, 0.0), (20.0, 0.0), (20.0, 10.0), (0.0, 10.0)],
            0,
        );
        o.holes = vec![vec![(5.0, 5.0), (8.0, 5.0), (8.0, 8.0)]];
        o.set_kind(ObjKind::Satin);
        assert_eq!(o.kind, ObjKind::Satin);
        assert!(!o.fill_on && !o.outline_on, "el satén no usa relleno");
        o.set_kind(ObjKind::Fill);
        assert!(o.fill_on && o.outline_on, "el relleno vuelve a activarse");
        // Escalar desde el centro de la caja (10, 5) por 2 en X y 3 en Y.
        o.scale_geometry(2.0, 3.0, (10.0, 5.0));
        let (x0, y0, x1, y1) = caja(&o.points);
        assert!((x0 + 10.0).abs() < 1e-3 && (x1 - 30.0).abs() < 1e-3);
        assert!((y0 + 10.0).abs() < 1e-3 && (y1 - 20.0).abs() < 1e-3);
        let (hx0, hy0, hx1, hy1) = caja(&o.holes[0]);
        assert!((hx0 - 0.0).abs() < 1e-3 && (hx1 - 6.0).abs() < 1e-3);
        assert!((hy0 - 5.0).abs() < 1e-3 && (hy1 - 14.0).abs() < 1e-3);
    }
}


#[cfg(test)]
mod tests_taladros {
    use super::*;

    #[test]
    fn taladro_redondo_queda_dentro_de_la_caja() {
        let mut o = EmbObject::open(
            ObjKind::Fill,
            vec![(0.0, 0.0), (20.0, 0.0), (20.0, 10.0), (0.0, 10.0)],
            0,
        );
        assert!(add_round_hole(&mut o, 0.4, 16));
        assert_eq!(o.holes.len(), 1);
        for &(x, y) in &o.holes[0] {
            assert!(x > 0.0 && x < 20.0 && y > 0.0 && y < 10.0);
        }
        let mut lo = f32::MAX;
        let mut hi = f32::MIN;
        for &(x, _) in &o.holes[0] {
            lo = lo.min(x);
            hi = hi.max(x);
        }
        assert!(((hi - lo) - 4.0).abs() < 0.05);
    }

    #[test]
    fn taladro_rechaza_contornos_invalidos() {
        let mut o = EmbObject::open(ObjKind::Fill, vec![(0.0, 0.0), (1.0, 1.0)], 0);
        assert!(!add_round_hole(&mut o, 0.3, 16));
        assert!(o.holes.is_empty());
    }
}

#[cfg(test)]
mod tests_fringe {
    use super::*;

    fn linea(side: FringeSide) -> EmbObject {
        let mut o = EmbObject::open(ObjKind::Fringe, vec![(0.0, 0.0), (20.0, 0.0)], 0);
        o.fringe.side = side;
        o.fringe.length = 8.0;
        o.fringe.density = 0.4;
        o.auto_lock = false;
        o
    }

    fn extension(d: &Design) -> ((f32, f32), (f32, f32)) {
        let mut lo = (f32::MAX, f32::MAX);
        let mut hi = (f32::MIN, f32::MIN);
        for s in d.stitches.iter().filter(|s| !s.jump) {
            lo = (lo.0.min(s.x), lo.1.min(s.y));
            hi = (hi.0.max(s.x), hi.1.max(s.y));
        }
        (lo, hi)
    }

    #[test]
    fn fringe_sale_solo_hacia_un_lado() {
        // Según el sentido de la línea (0,0)->(20,0): la derecha visual es +Y.
        let derecha = compile_objects(&[linea(FringeSide::Right)], "f");
        let (lo, hi) = extension(&derecha);
        assert!(lo.1 >= -0.2 && hi.1 < 8.3, "derecha: {lo:?} {hi:?}");
        let izquierda = compile_objects(&[linea(FringeSide::Left)], "g");
        let (lo, hi) = extension(&izquierda);
        assert!(lo.1 > -8.3 && hi.1 <= 0.2, "izquierda: {lo:?} {hi:?}");
        for d in [&derecha, &izquierda] {
            let (lo, hi) = extension(d);
            let alto = hi.1 - lo.1;
            assert!((alto - 8.0).abs() < 0.6, "alto del fleco: {alto}");
        }
    }

    #[test]
    fn fringe_pisa_el_borde_anclado() {
        let d = compile_objects(&[linea(FringeSide::Right)], "f");
        let anclaje = d
            .stitches
            .iter()
            .filter(|s| !s.jump && s.y.abs() < 0.25 && s.x >= -0.2 && s.x <= 20.2)
            .count();
        assert!(
            anclaje > 20,
            "la corrida de anclaje debe cubrir el borde ({anclaje})"
        );
    }

    #[test]
    fn fringe_respeta_el_maximo_de_puntada() {
        let mut o = linea(FringeSide::Right);
        o.fringe.length = 30.0;
        assert!(o.fringe.length_over_limit());
        let d = compile_objects(&[o], "f");
        let (lo, hi) = extension(&d);
        let alto = hi.1 - lo.1;
        assert!(
            (alto - crate::machine::MAX_STITCH_MM).abs() < 0.8,
            "el largo se recorta al máximo ({alto})"
        );
    }

    #[test]
    fn fringe_filas_anaden_puntadas_y_separacion() {
        let una = linea(FringeSide::Right);
        let mut tres = linea(FringeSide::Right);
        tres.fringe.rows = 3;
        tres.fringe.row_spacing = 1.75;
        let a = compile_objects(&[una], "a").stitches.len();
        let b = compile_objects(std::slice::from_ref(&tres), "b")
            .stitches
            .len();
        assert!(b > a, "más filas deben añadir puntadas ({a} vs {b})");
        let d = compile_objects(std::slice::from_ref(&tres), "c");
        let (lo, hi) = extension(&d);
        let alto = hi.1 - lo.1;
        assert!(alto > 9.0, "las filas deben ampliar la banda ({alto})");
    }

    #[test]
    fn fringe_aleatorio_es_determinista() {
        let mut o = linea(FringeSide::Right);
        o.fringe.random_length = 25.0;
        let a = compile_objects(std::slice::from_ref(&o), "a");
        let b = compile_objects(std::slice::from_ref(&o), "b");
        let ya: Vec<f32> = a.stitches.iter().map(|s| s.y).collect();
        let yb: Vec<f32> = b.stitches.iter().map(|s| s.y).collect();
        assert_eq!(ya, yb, "el ruido no debe depender del estado global");
        // Y debe variar el largo respecto a un fleco regular.
        let mut liso = linea(FringeSide::Right);
        liso.fringe.random_length = 0.0;
        let c = compile_objects(&[liso], "c");
        let yc: Vec<f32> = c.stitches.iter().map(|s| s.y).collect();
        assert!(!ya.is_empty(), "el fleco aleatorio debe generar puntadas");
        assert_ne!(ya, yc, "el aleatorio debe cambiar los largos");
    }

    #[test]
    fn fringe_densidad_y_anclaje() {
        let mut denso = linea(FringeSide::Right);
        denso.fringe.density = 0.3;
        let mut suelto = linea(FringeSide::Right);
        suelto.fringe.density = 0.9;
        let a = compile_objects(&[denso], "a").stitches.len();
        let b = compile_objects(&[suelto], "b").stitches.len();
        assert!(a > b, "más densidad, más puntadas ({a} vs {b})");

        let mut dos = linea(FringeSide::Right);
        dos.fringe.anchor_passes = 1;
        let mut tres = linea(FringeSide::Right);
        tres.fringe.anchor_passes = 3;
        let c = compile_objects(&[dos], "c").stitches.len();
        let d = compile_objects(&[tres], "d").stitches.len();
        assert!(d > c, "más pasadas de anclaje, más puntadas ({c} vs {d})");
    }

    #[test]
    fn fringe_remates_anaden_puntadas() {
        let mut sin = linea(FringeSide::Right);
        sin.auto_lock = false;
        let mut con = linea(FringeSide::Right);
        con.auto_lock = true;
        con.lock_len = 0.5;
        let a = compile_objects(&[sin], "a").stitches.len();
        let b = compile_objects(&[con], "b").stitches.len();
        assert!(b > a, "los remates deben añadir puntadas ({a} vs {b})");
    }

    #[test]
    fn fringe_desde_columna_elige_borde() {
        // Columna A/B: A en y=0, B en y=10 (abajo), alternadas.
        let mut col = EmbObject::open(
            ObjKind::InputA,
            vec![(0.0, 0.0), (0.0, 10.0), (20.0, 0.0), (20.0, 10.0)],
            0,
        );
        col.points = vec![(0.0, 0.0), (0.0, 10.0), (20.0, 0.0), (20.0, 10.0)];
        let f = fringe_from_satin(&col, false).expect("columna convertible");
        assert_eq!(f.kind, ObjKind::Fringe);
        assert!((f.fringe.length - 10.0).abs() < 0.01);
        assert!((f.points[0].1 - 0.0).abs() < 0.01, "ancla el borde A");
        // El borde B está abajo (+Y): el fleco sale hacia la derecha visual.
        assert_eq!(f.fringe.side, FringeSide::Right);
        let g = fringe_from_satin(&col, true).expect("borde B");
        assert!((g.points[0].1 - 10.0).abs() < 0.01, "ancla el borde B");
        assert_eq!(g.fringe.side, FringeSide::Left);
    }

    #[test]
    fn fringe_desde_linea_saten() {
        let mut satin = EmbObject::open(ObjKind::Satin, vec![(0.0, 0.0), (20.0, 0.0)], 0);
        satin.width = 6.0;
        let f = fringe_from_satin(&satin, false).expect("línea convertible");
        assert_eq!(f.kind, ObjKind::Fringe);
        assert!((f.fringe.length - 6.0).abs() < 0.01);
        // Borde izquierdo anclado (y=-3): los flecos salen hacia la derecha,
        // que en pantalla (y hacia abajo) es y negativo -> lado derecho.
        assert!((f.points[0].1 + 3.0).abs() < 0.01, "{:?}", f.points[0]);
        assert_eq!(f.fringe.side, FringeSide::Right);
        let g = fringe_from_satin(&satin, true).expect("borde derecho");
        assert!((g.points[0].1 - 3.0).abs() < 0.01, "{:?}", g.points[0]);
        assert_eq!(g.fringe.side, FringeSide::Left);
        assert!(fringe_from_satin(&linea(FringeSide::Right), false).is_none());
    }

    #[test]
    fn fringe_nota_de_produccion() {
        let mut p = FringeParams::default();
        let nota = p.production_note(2, 0);
        assert!(nota.contains("FLECO"));
        assert!(nota.contains("bobina"));
        p.style = FringeStyle::Loop;
        assert!(p.production_note(0, 0).contains("no cortar"));
    }

    #[test]
    fn fringe_clamp_normaliza_parametros() {
        let mut p = FringeParams {
            length: 40.0,
            density: 0.0,
            rows: 0,
            row_spacing: 99.0,
            anchor_stitch: 0.0,
            anchor_passes: 9,
            style: FringeStyle::Cut,
            random_length: 80.0,
            side: FringeSide::Right,
        };
        p.clamp();
        assert_eq!(p.length, crate::machine::MAX_STITCH_MM);
        assert_eq!(p.rows, 1);
        assert_eq!(p.anchor_passes, 3);
        assert!(p.density >= 0.15);
        assert!(p.random_length <= 30.0);
    }
}


#[cfg(test)]
mod tests_text_warp {
    use super::*;

    fn circle(radius: f32, steps: usize) -> Vec<(f32, f32)> {
        (0..=steps)
            .map(|k| {
                let a = std::f32::consts::TAU * k as f32 / steps as f32;
                (a.cos() * radius, a.sin() * radius)
            })
            .collect()
    }

    #[test]
    fn onda_y_arco_deforman_la_linea_base() {
        let mut o = EmbObject::open(ObjKind::Lettering, vec![(0.0, 20.0)], 0);
        o.text = "HOLA".into();
        o.size = 8.0;
        assert!(o.text_path().is_none(), "sin deformar no hay ruta");

        o.text_arch = 10.0;
        let arco = o.text_path().expect("arco");
        assert!(arco.len() > 4);
        let max_y = arco.iter().map(|p| p.1).fold(f32::MIN, f32::max);
        assert!(max_y > 20.0, "el arco debe subir el centro: {max_y}");

        o.text_arch = 0.0;
        o.text_wave = 4.0;
        o.text_wave_period = 20.0;
        let onda = o.text_path().expect("onda");
        let (min_y, max_y) = onda.iter().fold((f32::MAX, f32::MIN), |(a, b), p| {
            (a.min(p.1), b.max(p.1))
        });
        assert!(
            max_y - min_y > 3.0,
            "la onda debe separar la línea base: {min_y}..{max_y}"
        );

        o.straighten_text();
        assert!(o.text_path().is_none());
        assert!(o.env_nodes.is_empty() && o.envelope.is_empty());
    }

    #[test]
    fn curva_editable_conserva_extremos_y_admite_nodos() {
        let mut o = EmbObject::open(ObjKind::Lettering, vec![(0.0, 20.0)], 0);
        o.text = "CURVA".into();
        o.size = 10.0;
        assert!(o.make_text_curve());
        assert_eq!(o.env_nodes.len(), 3);
        let start = o.env_nodes[0].p;
        let end = o.env_nodes.last().unwrap().p;
        let recta = o.text_path().expect("curva");

        // Subir el nodo central curva la línea base.
        o.env_nodes[1].p.1 += 14.0;
        o.env_nodes[1].h_in.1 += 14.0;
        o.env_nodes[1].h_out.1 += 14.0;
        o.refresh_envelope();
        let curva = o.text_path().expect("curva movida");
        let y_medio = curva[curva.len() / 2].1;
        let y_medio_recta = recta[recta.len() / 2].1;
        assert!(y_medio > y_medio_recta + 5.0, "{y_medio_recta} -> {y_medio}");

        // Insertar un nodo no mueve los extremos y parte el tramo.
        assert!(o.insert_warp_node(0));
        assert_eq!(o.env_nodes.len(), 4);
        assert!((o.env_nodes[0].p.0 - start.0).abs() < 0.01);
        assert!((o.env_nodes.last().unwrap().p.0 - end.0).abs() < 0.01);
        assert!(o.remove_warp_node(1));
        assert_eq!(o.env_nodes.len(), 3);
        assert!(o.remove_warp_node(0));
        assert_eq!(o.env_nodes.len(), 2);

        // Mover el texto mueve también la curva.
        let before = o.env_nodes[0].p;
        o.translate(7.0, -3.0);
        assert!((o.env_nodes[0].p.0 - before.0 - 7.0).abs() < 0.01);
        assert!((o.env_nodes[0].p.1 - before.1 + 3.0).abs() < 0.01);
    }

    #[test]
    fn onda_compila_puntadas_mas_altas() {
        let mut o = EmbObject::open(ObjKind::Lettering, vec![(0.0, 10.0)], 0);
        o.text = "ONDA".into();
        o.size = 10.0;
        o.density = 0.6;
        o.text_wave = 4.0;
        o.text_wave_period = 20.0;
        let d = compile_objects(std::slice::from_ref(&o), "onda");
        let ys: Vec<f32> = d.stitches.iter().filter(|s| !s.jump).map(|s| s.y).collect();
        assert!(!ys.is_empty());
        let min = ys.iter().copied().fold(f32::MAX, f32::min);
        let max = ys.iter().copied().fold(f32::MIN, f32::max);
        assert!(max - min > 10.0, "puntadas de {min} a {max}");
    }

    #[test]
    fn intervalos_respetan_agujeros() {
        let outer = vec![(0.0, 0.0), (40.0, 0.0), (40.0, 40.0), (0.0, 40.0)];
        let hole = vec![(15.0, 15.0), (25.0, 15.0), (25.0, 25.0), (15.0, 25.0)];
        let polys: Vec<&[(f32, f32)]> = vec![outer.as_slice(), hole.as_slice()];
        let ivs = horizontal_intervals(&polys, 20.0);
        assert_eq!(ivs.len(), 2);
        assert!((ivs[0].0 - 0.0).abs() < 1e-3);
        assert!((ivs[0].1 - 15.0).abs() < 1e-3);
        assert!((ivs[1].0 - 25.0).abs() < 1e-3);
        assert!((ivs[1].1 - 40.0).abs() < 1e-3);
    }

    #[test]
    fn relleno_de_texto_toma_la_silueta_del_circulo() {
        let outer = circle(20.0, 80);
        let fill = TextFillOptions {
            text: "AB".into(),
            font: 0,
            size: 5.0,
            line_step: 1.35,
            density: 0.8,
            color: 1,
            repeat: true,
        };
        let objs = text_fill_objects(&outer, &[], &fill);
        assert!(objs.len() >= 4, "líneas creadas: {}", objs.len());
        for o in &objs {
            assert_eq!(o.kind, ObjKind::Lettering);
            assert_eq!(o.envelope.len(), 2);
            let (x0, y) = o.envelope[0];
            let (x1, _) = o.envelope[1];
            assert!(x0 < x1);
            // Los extremos deben quedar dentro del círculo a la altura del
            // centro de la línea (la base va `size/2` por debajo).
            let ym = y + 2.5;
            assert!(x0 * x0 + ym * ym <= 420.0, "inicio fuera: {x0},{ym}");
            assert!(x1 * x1 + ym * ym <= 420.0, "fin fuera: {x1},{ym}");
            assert!(o.text.starts_with("AB"));
        }
        // Las líneas de arriba son más estrechas que las del centro.
        let ancho = |o: &EmbObject| o.envelope[1].0 - o.envelope[0].0;
        let primera = ancho(&objs[0]);
        let central = ancho(&objs[objs.len() / 2]);
        assert!(primera < central, "{primera} < {central}");
    }

    #[test]
    fn relleno_de_texto_deja_el_agujero_vacio() {
        let outer = circle(20.0, 80);
        let hole = circle(7.0, 40);
        let fill = TextFillOptions {
            text: "X".into(),
            font: 0,
            size: 5.0,
            line_step: 1.35,
            density: 0.8,
            color: 0,
            repeat: false,
        };
        let objs = text_fill_objects(&outer, std::slice::from_ref(&hole), &fill);
        assert!(!objs.is_empty());
        let mut split_line = false;
        for a in &objs {
            for b in &objs {
                let ya = a.envelope[0].1;
                let yb = b.envelope[0].1;
                if (ya - yb).abs() < 0.01 && a.envelope[1].0 < 0.0 && b.envelope[0].0 > 0.0 {
                    split_line = true;
                }
            }
        }
        assert!(
            split_line,
            "alguna línea debe partirse en dos lados del agujero"
        );
    }
}

/// Vista rápida del texto deformado: onda, arco, curva Bézier y relleno de una
/// silueta con líneas de texto.
/// `cargo test --release preview_text_warp -- --ignored`.
#[cfg(test)]
mod tests_text_warp_preview {
    use super::*;

    #[test]
    #[ignore]
    fn preview_text_warp_png() {
        let mut onda = EmbObject::open(ObjKind::Lettering, vec![(-80.0, 40.0)], 1);
        onda.text = "ONDULADO ".repeat(2).trim_end().to_string();
        onda.size = 8.0;
        onda.density = 0.5;
        onda.text_wave = 3.5;
        onda.text_wave_period = 24.0;
        let mut arco = EmbObject::open(ObjKind::Lettering, vec![(-45.0, 12.0)], 3);
        arco.text = "ARCO DE TEXTO".into();
        arco.size = 9.0;
        arco.density = 0.5;
        arco.text_arch = 14.0;
        let mut curva = EmbObject::open(ObjKind::Lettering, vec![(-75.0, -18.0)], 2);
        curva.text = "CURVA EDITABLE".into();
        curva.size = 8.0;
        curva.density = 0.5;
        curva.env_nodes = vec![
            WarpNode::smooth((-75.0, -20.0), (1.0, 0.7), 8.0),
            WarpNode::smooth((-25.0, -8.0), (1.0, -0.4), 8.0),
            WarpNode::smooth((25.0, -24.0), (1.0, 0.6), 8.0),
        ];
        curva.refresh_envelope();
        let circle: Vec<(f32, f32)> = (0..=64)
            .map(|k| {
                let a = std::f32::consts::TAU * k as f32 / 64.0;
                (a.cos() * 24.0, a.sin() * 24.0)
            })
            .collect();
        let fill = TextFillOptions {
            text: "TEXTO".into(),
            font: 0,
            size: 5.0,
            line_step: 1.35,
            density: 0.5,
            color: 0,
            repeat: true,
        };
        let mut relleno = text_fill_objects(&circle, &[], &fill);
        for o in &mut relleno {
            o.translate(56.0, 0.0);
        }
        let mut objs = vec![onda, arco, curva];
        objs.extend(relleno);
        let d = compile_objects(&objs, "textwarp");
        let pad = 5.0f32;
        let s = 10.0f32;
        let w = (((d.stats.max_x - d.stats.min_x) + pad * 2.0) * s).ceil() as u32;
        let h = (((d.stats.max_y - d.stats.min_y) + pad * 2.0) * s).ceil() as u32;
        let colors = [
            image::Rgba([0x1A, 0x1A, 0x1A, 0xFF]),
            image::Rgba([0x1F, 0x4E, 0x79, 0xFF]),
            image::Rgba([0x8A, 0x2B, 0x2B, 0xFF]),
            image::Rgba([0x2E, 0x6B, 0x3A, 0xFF]),
        ];
        let mut img = image::RgbaImage::from_pixel(w, h, image::Rgba([255, 255, 255, 255]));
        let to_px = |x: f32, y: f32| {
            (
                ((x - d.stats.min_x + pad) * s) as i32,
                ((d.stats.max_y + pad - y) * s) as i32,
            )
        };
        let mut used: Vec<usize> = d.stitches.iter().map(|s| s.color).collect();
        used.sort_unstable();
        used.dedup();
        for (ci, &color_idx) in used.iter().enumerate() {
            let fg = colors[ci % colors.len()];
            let mut prev: Option<(f32, f32)> = None;
            for st in &d.stitches {
                if st.color == color_idx && !st.jump {
                    if let Some(p) = prev {
                        let a = to_px(p.0, p.1);
                        let b = to_px(st.x, st.y);
                        let steps = (b.0 - a.0).abs().max((b.1 - a.1).abs()).max(1);
                        for i in 0..=steps {
                            let tt = i as f32 / steps as f32;
                            let x = a.0 + ((b.0 - a.0) as f32 * tt) as i32;
                            let y = a.1 + ((b.1 - a.1) as f32 * tt) as i32;
                            if x >= 0 && y >= 0 && (x as u32) < w && (y as u32) < h {
                                img.put_pixel(x as u32, y as u32, fg);
                            }
                        }
                    }
                }
                prev = Some((st.x, st.y));
            }
        }
        let path = std::env::current_dir()
            .unwrap()
            .join("target/preview_text_warp.png");
        img.save(&path).unwrap();
        println!("preview: {} ({w}×{h})", path.display());
    }
}