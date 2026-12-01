// SPDX-License-Identifier: GPL-3.0-or-later
//! Lienzo del visor: cuadrícula, reglas, retícula de origen, puntadas,
//! herramientas de digitalización y zoom/pan.

use egui::{Color32, CursorIcon, FontId, Pos2, Rect, Stroke, Ui, Vec2};

use crate::design::{
    self, dist_to_polyline, point_in_polygon, Design, EmbObject, FringeParams, Join, ObjKind,
    DEFAULT_PALETTE,
};
use crate::i18n::{t, tf};

/// Escala inicial: 3 px por mm.
const INITIAL_SCALE: f32 = 3.0;

/// Herramientas de la paleta izquierda (orden y grupos como el original).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Select,
    Reforma,
    FreehandSelect,
    SelectCurrent,
    PolygonSelect,
    PolylineSelect,
    Zoom,
    Pan,
    Run,
    TripleRun,
    Bean,
    Satin,
    Fringe,
    InputA,
    InputB,
    InputC,
    Fill,
    FreehandOpen,
    FreehandClosed,
    StitchAngle,
    Polygon,
    Circle,
    Ellipse,
    Rect,
    RoundedRect,
    Diamond,
    Hexagon,
    Triangle,
    Star,
    Heart,
    Cross,
    Arc,
    Lettering,
    PickColor,
    Stub(StubTool),
}

/// Acción de edición de puntada que el lienzo pide aplicar al diseño.
/// El lienzo no muta las puntadas: main conserva el historial y recompila
/// las estadísticas después de cada operación.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum StitchAction {
    /// El usuario empezó a arrastrar la puntada `i` (guardar deshacer).
    BeginDrag(usize),
    /// Mover la puntada `i` a esas coordenadas en mm.
    Move(usize, f32, f32),
    /// Terminó el arrastre (recalcular estadísticas).
    EndDrag,
    /// Borrar una puntada concreta.
    Delete(usize),
    Undo,
    Redo,
}

/// Resultado de un frame del lienzo.
#[derive(Default)]
pub struct CanvasOutcome {
    /// Cambiaron los objetos editables: hay que recompilar.
    pub objects_changed: bool,
    /// Operaciones de edición de puntada pedidas en este frame (en orden).
    pub stitch_actions: Vec<StitchAction>,
    /// Aviso para la barra de estado (creado por herramientas del lienzo).
    pub notice: Option<String>,
}

/// Herramientas del catálogo completo que aún no tienen lógica propia.
/// Se muestran en la paleta para que la interfaz esté completa y el usuario
/// sepa qué queda por implementar.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StubTool {
    ShowNodes,
    ShowBezier,
    ShowStitchAngles,
    ShowEntryExit,
    StitchEdit,
    KeepLastStitch,
    OmitLastStitch,
    TeamNames,
    Monogram,
    Buttonhole,
    Laydown,
    SimpleOffsets,
    OutlinesOffsets,
    OpenOffsets,
    AddBorder,
    MultiBlend,
    AutoDigitizing,
    Envelope,
    TextCurve,
    Shaping,
    MirrorMerge,
    AddHole,
    RemoveHoles,
    FillHoles,
}

impl StubTool {
    pub fn hint(&self) -> &'static str {
        match self {
            StubTool::ShowNodes => t("Nodos: muestra los puntos de control de la selección"),
            StubTool::ShowBezier => {
                t("Bézier: tiradores en Reforma; doble clic en un nodo lo suaviza o lo hace esquina")
            }
            StubTool::ShowStitchAngles => t("Mostrar ángulos de puntada (en desarrollo)"),
            StubTool::ShowEntryExit => t("Mostrar entrada/salida de objetos (en desarrollo)"),
            StubTool::StitchEdit => t("Editar puntadas: clic = elegir una puntada · arrastra = moverla · Supr = borrarla · Ctrl+Z = deshacer"),
            StubTool::KeepLastStitch => t("Conservar la última puntada del objeto (clic sobre un objeto)"),
            StubTool::OmitLastStitch => t("Omitir la última puntada del objeto (clic sobre un objeto)"),
            StubTool::TeamNames => t("Equipos: clic en el lienzo y escribe los nombres (uno por línea)"),
            StubTool::Monogram => {
                t("Monograma: clic en el lienzo para colocar iniciales con marco y borde satén")
            }
            StubTool::Buttonhole => {
                t("Ojal: clic en el lienzo = ranura con ribete satén (tamaño en la cinta)")
            }
            StubTool::Laydown => {
                t("Puntada de base: clic en un relleno = rejilla cruzada bajo el tatami")
            }
            StubTool::SimpleOffsets => {
                t("Desfase simple: clic en un objeto = contorno paralelo a la distancia configurada")
            }
            StubTool::OutlinesOffsets => {
                t("Contornos múltiples: clic = varios contornos separados (ajusta anillos y distancia)")
            }
            StubTool::OpenOffsets => {
                t("Desfases abiertos: clic = contorno a ambos lados del trazado, en varios anillos")
            }
            StubTool::AddBorder => {
                t("Borde satén: clic en un contorno = ribete de satén del ancho configurado")
            }
            StubTool::MultiBlend => {
                t("Mezcla: con dos contornos cerrados seleccionados, crea las formas intermedias")
            }
            StubTool::AutoDigitizing => {
                t("Digitalización automática: elige un PNG y crea rellenos con sus contornos y colores")
            }
            StubTool::Envelope => {
                t("Envolvente: con lettering seleccionado, marca inicio, curvatura y fin de la línea base")
            }
            StubTool::TextCurve => {
                t("Curva de texto: arrastra nodos y tiradores · doble clic en un tramo = añadir nodo · clic derecho en un nodo = borrarlo")
            }
            StubTool::Shaping => {
                t("Conformado: arrastra sobre la selección para empujar sus puntos (radio en la cinta)")
            }
            StubTool::MirrorMerge => {
                t("Fusión por espejo: clic = eje vertical · Alt+clic = eje horizontal · fusiona los trazos que lo tocan")
            }
            StubTool::AddHole => t("Agujero: selecciona un relleno y dibuja el contorno del hueco · Enter/doble clic = aplicar"),
            StubTool::RemoveHoles => t("Quitar agujero: clic dentro de un agujero del relleno para abrirlo de nuevo"),
            StubTool::FillHoles => t("Rellenar agujeros: clic sobre un relleno (o con uno seleccionado) quita todos sus agujeros"),
        }
    }
}

impl Tool {
    /// Texto de ayuda contextual para la barra de estado (base de tutoriales).
    pub fn hint(&self) -> &'static str {
        match self {
            Tool::Select => t("Selección: clic = seleccionar · arrastrar en vacío = marco de selección · arrastrar objeto = mover · Supr = borrar"),
            Tool::Reforma => t("Reforma: selecciona un objeto y arrastra sus puntos · doble clic en un tramo = insertar punto · clic derecho en un punto = borrar"),
            Tool::FreehandSelect => t("Selección libre: arrastra un trazo cerrado alrededor de los objetos que quieras seleccionar"),
            Tool::SelectCurrent => t("Seleccionar actual: clic sobre un objeto para seleccionarlo"),
            Tool::PolygonSelect => t("Selección polígono: marca vértices alrededor de los objetos · Enter/cierre para seleccionar"),
            Tool::PolylineSelect => t("Selección polilínea: traza una línea que toque los objetos · Enter para seleccionar"),
            Tool::FreehandOpen => t("Forma abierta a mano alzada: arrastra para dibujar una corrida libre"),
            Tool::FreehandClosed => t("Forma cerrada a mano alzada: arrastra para dibujar un relleno libre"),
            Tool::StitchAngle => t("Ángulo de puntada: arrastra una línea sobre un relleno seleccionado para fijar su ángulo"),
            Tool::Stub(k) => k.hint(),
            Tool::Zoom => t("Zoom: clic = acercar · clic derecho = alejar · arrastra un rectángulo para ampliar esa zona"),
            Tool::Pan => t("Desplazar: arrastra el lienzo (o usa el botón central en cualquier herramienta)"),
            Tool::Run => t("Puntada corrida: clic = puntos · Enter/doble clic/clic derecho = finalizar · Backspace = borrar punto · Esc = cancelar"),
            Tool::TripleRun => t("Puntada triple: igual que la corrida, con 3 pasadas"),
            Tool::Bean => t("Puntada bean 3x: cada tramo se cose ida-vuelta-ida (refuerzo)"),
            Tool::Satin => t("Línea satén: marca el eje con clics · Enter = coser (ancho ajustable en Propiedades)"),
            Tool::Fringe => t("Flecos (fringe): marca la línea de anclaje con clics · Enter = crear · el satén sale hacia el lado elegido (8 mm por defecto)"),
            Tool::InputA => t("Entrada A: alterna puntos de ambos bordes (A-B-A-B…) · Enter = columna"),
            Tool::InputB => t("Entrada B: columnas de bordes curvos (suavizado automático) · Enter = coser"),
            Tool::InputC => t("Entrada C: bordes curvos con subcapa central de corrida · Enter = coser"),
            Tool::Fill => t("Relleno: traza el contorno cerrado con clics · Enter/clic derecho = rellenar"),
            Tool::Polygon => t("Polígono: clic = vértices · Enter = cerrar y rellenar"),
            Tool::Circle => t("Círculo: clic centro y clic radio (o arrastra)"),
            Tool::Ellipse => t("Elipse: arrastra el rectángulo que la contiene (o dos clics)"),
            Tool::Rect => t("Rectángulo: arrastra esquina opuesta (o dos clics)"),
            Tool::Diamond => t("Diamante: arrastra (o dos clics)"),
            Tool::Hexagon => t("Hexágono: arrastra (o dos clics)"),
            Tool::Triangle => t("Triángulo: arrastra el rectángulo que lo contiene (o dos clics)"),
            Tool::Star => t("Estrella de 5 puntas: arrastra (o dos clics)"),
            Tool::Heart => t("Corazón: arrastra (o dos clics)"),
            Tool::Cross => t("Cruz: arrastra (o dos clics)"),
            Tool::RoundedRect => t("Rectángulo redondeado: arrastra (o dos clics)"),
            Tool::Arc => t("Arco: clic inicio · clic final · clic de curvatura (3 clics)"),
            Tool::Lettering => t("Lettering: clic en el lienzo y escribe el texto (acentos, ñ, minúsculas)"),
            Tool::PickColor => t("Cuentagotas: clic sobre un objeto para tomar su color"),
        }
    }
}

/// Estado de edición sobre el lienzo (herramienta activa, objetos, etc.).
pub struct EditState {
    pub tool: Tool,
    pub objects: Vec<EmbObject>,
    pub pending: Vec<(f32, f32)>,
    /// Índices de objetos seleccionados (puede haber varios con el marco).
    pub selected: Vec<usize>,
    /// Color actual (índice en DEFAULT_PALETTE) para objetos nuevos.
    pub color: usize,
    /// Arrastrando los objetos seleccionados.
    pub moving: bool,
    /// Reforma: punto de control que se arrastra (índice de objeto, de punto).
    pub reforma_point: Option<(usize, usize)>,
    /// Reforma: tirador Bézier que se arrastra (objeto, nodo, ¿salida?).
    pub drag_handle: Option<(usize, usize, bool)>,
    /// Curva de texto: nodo que se arrastra (objeto, nodo).
    pub text_node: Option<(usize, usize)>,
    /// Curva de texto: tirador que se arrastra (objeto, nodo, ¿salida?).
    pub text_handle: Option<(usize, usize, bool)>,
    /// Ancla del arrastre/marco en mm (según herramienta).
    pub drag_start: Option<(f32, f32)>,
    /// Punto vivo del arrastre (marco de selección, zoom, forma).
    pub drag_cur: Option<(f32, f32)>,
    /// Trazo libre en curso (selección libre o formas a mano alzada).
    pub freehand: Vec<(f32, f32)>,
    /// Mostrar nodos de todos los objetos seleccionados.
    pub view_nodes: bool,
    /// Mostrar ángulos de puntada de los rellenos.
    pub view_stitch_angles: bool,
    /// Mostrar puntos de entrada/salida.
    pub view_entry_exit: bool,
    /// Mostrar el orden de costura y el sentido de cada objeto en el lienzo.
    pub view_stitch_order: bool,
    /// Mostrar manejadores Bézier (reservado).
    pub view_bezier: bool,
    /// Posición donde colocar el texto (diálogo Lettering).
    pub lettering_at: Option<(f32, f32)>,
    /// Posición donde colocar un monograma (diálogo Monograma).
    pub monogram_at: Option<(f32, f32)>,
    /// Posición donde colocar el equipo (diálogo Nombres de equipo).
    pub team_at: Option<(f32, f32)>,
    /// Edición de puntada: índice seleccionado en `Design::stitches`.
    pub stitch_sel: Option<usize>,
    /// Edición de puntada: índice que se está arrastrando.
    pub stitch_drag: Option<usize>,
    /// ¿Ya se guardó el estado previo del arrastre actual?
    pub stitch_drag_moved: bool,
    /// Historial de edición de puntada (se guarda por documento).
    pub stitch_undo: Vec<Vec<crate::design::Stitch>>,
    pub stitch_redo: Vec<Vec<crate::design::Stitch>>,
    /// Contador de revisiones de puntadas para marcar el documento sucio.
    pub stitch_rev: usize,
    /// Pila de deshacer: estados previos de la lista de objetos.
    pub undo: Vec<Vec<EmbObject>>,
    /// Pila de rehacer.
    pub redo: Vec<Vec<EmbObject>>,
    /// Portapapeles de objetos (copiar/pegar).
    pub clipboard: Vec<EmbObject>,
    /// Ancho de satén por defecto para objetos nuevos (mm).
    pub new_width: f32,
    /// Unión de esquinas por defecto para corridas.
    pub new_join: Join,
    /// Margen de relleno por defecto (mm).
    pub new_margin: f32,
    /// Ancho de contorno por defecto (mm).
    pub new_outline_width: f32,
    /// Espaciado por defecto para objetos nuevos (mm).
    pub new_density: f32,
    /// Ángulo de relleno por defecto (grados).
    pub new_angle: f32,
    /// Altura de lettering por defecto (mm).
    pub new_size: f32,
    /// Fuente de lettering por defecto (índice en `design::FONT_NAMES`).
    pub new_font: usize,
    /// Espaciado extra entre letras por defecto (mm).
    pub new_letter_spacing: f32,
    /// Pares de kerning manuales por defecto para textos nuevos.
    pub new_kerning: Vec<(char, char, f32)>,
    /// Desplazamiento de línea base por defecto (mm).
    pub new_baseline: f32,
    /// Lettering nuevo con trazo satén.
    pub new_letter_satin: bool,
    /// Underlay automático para objetos nuevos.
    pub new_underlay: bool,
    /// Puntada de base (laydown) para rellenos nuevos.
    pub new_laydown: bool,
    /// Ojal nuevo: longitud, ancho, ribete e inclinación.
    pub new_buttonhole_len: f32,
    pub new_buttonhole_width: f32,
    pub new_buttonhole_border: f32,
    pub new_buttonhole_angle: f32,
    /// Monograma nuevo: marco y borde.
    pub new_mono_frame: usize,
    pub new_mono_border: f32,
    /// Nombres de equipo: columnas y separaciones.
    pub new_team_cols: usize,
    pub new_team_row_gap: f32,
    pub new_team_col_gap: f32,
    /// Remate automático y su longitud para objetos nuevos.
    pub new_auto_lock: bool,
    pub new_lock_len: f32,
    /// Formas nuevas: ¿con relleno?
    pub new_fill_on: bool,
    /// Formas nuevas: relleno de lentejuelas y sus parámetros.
    pub new_sequin: bool,
    pub new_sequin_diameter: f32,
    pub new_sequin_spacing: f32,
    pub new_sequin_tack: bool,
    pub new_sequin_flip: bool,
    /// Formas nuevas: ¿con contorno?
    pub new_outline_on: bool,
    /// Motivo de contorno seleccionado (paleta Contornos).
    pub new_outline_pattern: usize,
    /// Motivo de relleno seleccionado (paleta Rellenos).
    pub new_fill_pattern: usize,
    /// Efecto del menú Efectos para objetos nuevos.
    pub new_effect: crate::design::Effect,
    /// Intensidad del efecto para objetos nuevos (factor 0–1 o mm).
    pub new_effect_amount: f32,
    /// Flecos nuevos: largo, densidad, filas, anclaje, estilo y lado.
    pub new_fringe_length: f32,
    pub new_fringe_density: f32,
    pub new_fringe_rows: usize,
    pub new_fringe_row_spacing: f32,
    pub new_fringe_anchor_len: f32,
    pub new_fringe_anchor_passes: usize,
    pub new_fringe_style: crate::design::FringeStyle,
    pub new_fringe_random: f32,
    pub new_fringe_side: crate::design::FringeSide,
    /// Desfases (herramientas Desfase/Contorno/Borde): distancia en mm,
    /// número de anillos y si se aplican hacia dentro.
    pub offset_dist: f32,
    pub offset_rings: usize,
    pub offset_inside: bool,
    /// Pasos intermedios de la mezcla entre dos contornos.
    pub blend_steps: usize,
    /// Radio del pincel de conformado (mm).
    pub shape_radius: f32,
    /// Origen del último paso del conformado (para aplicar deltas).
    pub shape_origin: Option<(f32, f32)>,
    /// Ajustes del trazado automático de PNG (ancho, área mínima, etc.).
    pub auto_opts: crate::autodigitize::TraceOptions,
    /// Al trazar una imagen, conservar los objetos que ya había.
    pub keep_graphic_objects: bool,
    /// Al trazar, asignar a cada forma el hilo más cercano de la imagen.
    pub auto_color_match: bool,
    /// Bloquear la proporción al escribir ancho/alto en Propiedades.
    pub size_lock: bool,
    /// Colorways: cada uno mapea slot de color → índice en DEFAULT_PALETTE.
    pub colorways: Vec<Vec<usize>>,
    /// Colorway activo (índice en `colorways`).
    pub active_colorway: usize,
    /// El usuario añadió/quité hilos a mano: `ensure_colorways` deja de
    /// re-sincronizar longitudes con el diseño.
    pub manual_threads: bool,
}

impl Default for EditState {
    fn default() -> Self {
        EditState {
            tool: Tool::Select,
            objects: Vec::new(),
            pending: Vec::new(),
            selected: Vec::new(),
            color: 0,
            moving: false,
            reforma_point: None,
            drag_handle: None,
            text_node: None,
            text_handle: None,
            drag_start: None,
            drag_cur: None,
            freehand: Vec::new(),
            view_nodes: false,
            view_stitch_angles: false,
            view_entry_exit: false,
            view_stitch_order: false,
            view_bezier: false,
            lettering_at: None,
            monogram_at: None,
            team_at: None,
            stitch_sel: None,
            stitch_drag: None,
            stitch_drag_moved: false,
            stitch_undo: Vec::new(),
            stitch_redo: Vec::new(),
            stitch_rev: 0,
            undo: Vec::new(),
            redo: Vec::new(),
            clipboard: Vec::new(),
            new_width: 3.0,
            new_join: Join::Round,
            new_margin: 0.0,
            new_outline_width: 1.2,
            new_density: 2.5,
            new_angle: 45.0,
            new_size: 8.0,
            new_font: 0,
            new_letter_spacing: 0.0,
            new_kerning: Vec::new(),
            new_baseline: 0.0,
            new_letter_satin: false,
            new_underlay: false,
            new_laydown: false,
            new_buttonhole_len: 24.0,
            new_buttonhole_width: 6.0,
            new_buttonhole_border: 2.0,
            new_buttonhole_angle: 0.0,
            new_mono_frame: 0,
            new_mono_border: 2.2,
            new_team_cols: 3,
            new_team_row_gap: 4.0,
            new_team_col_gap: 10.0,
            new_auto_lock: false,
            new_lock_len: 0.6,
            new_fill_on: true,
            new_sequin: false,
            new_sequin_diameter: 4.0,
            new_sequin_spacing: 0.6,
            new_sequin_tack: true,
            new_sequin_flip: false,
            new_outline_on: true,
            new_outline_pattern: 0,
            new_fill_pattern: 0,
            new_effect: crate::design::Effect::None,
            new_effect_amount: 0.0,
            new_fringe_length: 8.0,
            new_fringe_density: 0.4,
            new_fringe_rows: 1,
            new_fringe_row_spacing: 1.75,
            new_fringe_anchor_len: 1.5,
            new_fringe_anchor_passes: 2,
            new_fringe_style: crate::design::FringeStyle::Cut,
            new_fringe_random: 0.0,
            new_fringe_side: crate::design::FringeSide::Right,
            offset_dist: 3.0,
            offset_rings: 3,
            offset_inside: false,
            blend_steps: 3,
            shape_radius: 8.0,
            shape_origin: None,
            auto_opts: crate::autodigitize::TraceOptions::default(),
            keep_graphic_objects: true,
            auto_color_match: true,
            size_lock: true,
            colorways: Vec::new(),
            active_colorway: 0,
            manual_threads: false,
        }
    }
}

impl EditState {
    /// Guarda el estado actual en la pila de deshacer (antes de una mutación).
    pub fn snapshot(&mut self) {
        self.undo.push(self.objects.clone());
        if self.undo.len() > 100 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// Sincroniza los colorways con los slots del diseño (llamar tras
    /// compilar). Crea el primero copiando los colores por defecto y añade
    /// los slots nuevos a los colorways existentes con su color por defecto.
    /// Si el usuario ajustó los hilos a mano (`manual_threads`), no toca
    /// las longitudes.
    pub fn ensure_colorways(&mut self, d: &Design) {
        let n = d.color_indices.len();
        if self.colorways.is_empty() {
            self.colorways.push(d.color_indices.clone());
        }
        self.active_colorway = self.active_colorway.min(self.colorways.len() - 1);
        if !self.manual_threads {
            for cw in &mut self.colorways {
                let old = cw.len();
                if old < n {
                    cw.extend_from_slice(&d.color_indices[old..n]);
                }
            }
        }
    }

    /// Deshace la última operación. Devuelve `true` si hubo cambios.
    pub fn undo(&mut self) -> bool {
        match self.undo.pop() {
            Some(prev) => {
                self.redo.push(std::mem::replace(&mut self.objects, prev));
                self.selected.retain(|&i| i < self.objects.len());
                self.moving = false;
                self.reforma_point = None;
                self.drag_handle = None;
                self.text_node = None;
                self.text_handle = None;
                true
            }
            None => false,
        }
    }

    /// Rehace la última operación deshecha. Devuelve `true` si hubo cambios.
    pub fn redo(&mut self) -> bool {
        match self.redo.pop() {
            Some(next) => {
                self.undo.push(std::mem::replace(&mut self.objects, next));
                self.selected.retain(|&i| i < self.objects.len());
                self.reforma_point = None;
                self.text_node = None;
                self.text_handle = None;
                true
            }
            None => false,
        }
    }

    /// Copia los objetos seleccionados al portapapeles.
    pub fn copy_selection(&mut self) {
        self.clipboard = self
            .selected
            .iter()
            .filter_map(|&i| self.objects.get(i).cloned())
            .collect();
    }

    /// Pega el portapapeles con un offset de 10 mm y selecciona lo nuevo.
    pub fn paste(&mut self) -> bool {
        self.paste_with_offset(10.0, -10.0)
    }

    /// Pega en la misma posición original.
    pub fn paste_in_place(&mut self) -> bool {
        self.paste_with_offset(0.0, 0.0)
    }

    /// Pega centrando el portapapeles en el origen del diseño.
    pub fn paste_centered(&mut self) -> bool {
        let mut bb: Option<((f32, f32), (f32, f32))> = None;
        for obj in &self.clipboard {
            if let Some((min, max)) = object_bbox(obj) {
                bb = Some(match bb {
                    None => (min, max),
                    Some((a, b)) => (
                        (a.0.min(min.0), a.1.min(min.1)),
                        (b.0.max(max.0), b.1.max(max.1)),
                    ),
                });
            }
        }
        let Some((min, max)) = bb else { return false };
        let cx = (min.0 + max.0) * 0.5;
        let cy = (min.1 + max.1) * 0.5;
        self.paste_with_offset(-cx, -cy)
    }

    /// Pega justo después del último objeto seleccionado (orden de costura).
    pub fn paste_after_selected(&mut self) -> bool {
        if self.clipboard.is_empty() {
            return false;
        }
        self.snapshot();
        let at = self
            .selected
            .iter()
            .copied()
            .max()
            .map(|i| (i + 1).min(self.objects.len()))
            .unwrap_or(self.objects.len());
        let n = self.clipboard.len();
        for (k, obj) in self.clipboard.clone().into_iter().enumerate() {
            self.objects.insert(at + k, obj);
        }
        self.selected = (at..at + n).collect();
        true
    }

    /// Pega aplicando un desplazamiento libre en mm.
    pub fn paste_with_offset(&mut self, dx: f32, dy: f32) -> bool {
        if self.clipboard.is_empty() {
            return false;
        }
        self.snapshot();
        let base = self.objects.len();
        for obj in &self.clipboard {
            let mut o = obj.clone();
            o.locked = false;
            o.translate(dx, dy);
            self.objects.push(o);
        }
        self.selected = (base..self.objects.len()).collect();
        true
    }

    /// Selecciona un objeto; si pertenece a un grupo, selecciona el grupo.
    pub fn select_object(&mut self, i: usize) {
        let Some(obj) = self.objects.get(i) else { return };
        if obj.group != 0 {
            let g = obj.group;
            self.selected = (0..self.objects.len())
                .filter(|&j| self.objects[j].group == g && !self.objects[j].locked)
                .collect();
        } else {
            self.selected = vec![i];
        }
    }

    /// Selecciona todos los objetos no bloqueados.
    pub fn select_all(&mut self) {
        self.selected = (0..self.objects.len())
            .filter(|&i| !self.objects[i].locked)
            .collect();
    }

    /// Duplica la selección con un pequeño desplazamiento y selecciona lo nuevo.
    pub fn duplicate_selection(&mut self) -> bool {
        if self.selected.is_empty() {
            return false;
        }
        self.snapshot();
        let base = self.objects.len();
        let mut nuevos = Vec::new();
        for &i in &self.selected {
            if let Some(obj) = self.objects.get(i) {
                if obj.locked {
                    continue;
                }
                let mut o = obj.clone();
                o.translate(5.0, -5.0);
                nuevos.push(o);
            }
        }
        if nuevos.is_empty() {
            return false;
        }
        self.objects.extend(nuevos);
        self.selected = (base..self.objects.len()).collect();
        true
    }

    /// Borra los objetos seleccionados. Devuelve `true` si hubo cambios.
    pub fn delete_selection(&mut self) -> bool {
        let mut idxs: Vec<usize> = self
            .selected
            .iter()
            .copied()
            .filter(|&i| self.objects.get(i).map(|o| !o.locked).unwrap_or(false))
            .collect();
        if idxs.is_empty() {
            return false;
        }
        self.snapshot();
        idxs.sort_unstable();
        idxs.reverse();
        for i in idxs {
            if i < self.objects.len() {
                self.objects.remove(i);
            }
        }
        self.selected.clear();
        true
    }
}

/// Unidades de visualización. Internamente todo se guarda en mm.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Units {
    #[default]
    Metric,
    Imperial,
}

pub const MM_PER_INCH: f32 = 25.4;

impl Units {
    pub fn name(self) -> &'static str {
        match self {
            Units::Metric => t("Métrico (mm)"),
            Units::Imperial => t("Imperial (in)"),
        }
    }

    /// Milímetros que hay en una unidad de visualización.
    pub fn mm_per_unit(self) -> f32 {
        match self {
            Units::Metric => 1.0,
            Units::Imperial => MM_PER_INCH,
        }
    }

    pub fn from_mm(self, mm: f32) -> f32 {
        mm / self.mm_per_unit()
    }

    pub fn to_mm(self, value: f32) -> f32 {
        value * self.mm_per_unit()
    }

    /// Etiqueta compacta para reglas.
    pub fn ruler_label(self, value: f32) -> String {
        match self {
            Units::Metric => {
                if (value - value.round()).abs() < 0.01 {
                    format!("{value:.0}")
                } else {
                    format!("{value:.1}")
                }
            }
            Units::Imperial => {
                if (value - value.round()).abs() < 0.005 {
                    format!("{value:.0}")
                } else {
                    format!("{value:.2}")
                }
            }
        }
    }
}

/// Imagen de referencia importada, colocada en milímetros sobre el lienzo.
/// Se dibuja por debajo de las puntadas y sirve para calcar o comparar.
pub struct BitmapRef {
    /// Nombre del archivo, también usado como nombre de la textura.
    pub name: String,
    /// Ruta del PNG original, para volver a trazarlo sin pedir el archivo.
    pub path: Option<std::path::PathBuf>,
    /// Píxeles ya decodificados (se suben a la GPU la primera vez).
    pub image: std::sync::Arc<egui::ColorImage>,
    /// Centro de la imagen en mm.
    pub center: (f32, f32),
    /// Tamaño en mm (ancho, alto).
    pub size_mm: (f32, f32),
    /// Opacidad de 0 a 1.
    pub opacity: f32,
    /// Visible en el lienzo.
    pub visible: bool,
    /// Textura cargada; se crea de forma perezosa al dibujar.
    pub tex: Option<egui::TextureHandle>,
    /// Copia de la imagen y su colocación antes de recortar, para deshacer.
    pub backup: Option<BitmapBackup>,
}

/// Estado del bitmap antes de recortarlo: «Quitar recorte» lo restaura.
#[derive(Clone)]
pub struct BitmapBackup {
    pub image: std::sync::Arc<egui::ColorImage>,
    pub center: (f32, f32),
    pub size_mm: (f32, f32),
}

impl BitmapRef {
    /// Recorta los píxeles al rectángulo en mm indicado y reajusta la
    /// colocación para que la imagen siga en su sitio. Devuelve false si el
    /// rectángulo no cubre ningún píxel.
    pub fn crop_to(&mut self, min_x: f32, min_y: f32, max_x: f32, max_y: f32) -> bool {
        let (iw, ih) = (self.image.size[0], self.image.size[1]);
        if iw == 0 || ih == 0 || self.size_mm.0 <= 0.0 || self.size_mm.1 <= 0.0 {
            return false;
        }
        let (cx, cy) = self.center;
        let (w, h) = self.size_mm;
        let to_px_u = |x: f32| ((x - (cx - w * 0.5)) / w * iw as f32).round();
        let to_px_v = |y: f32| (((cy + h * 0.5) - y) / h * ih as f32).round();
        let x0 = to_px_u(min_x.min(max_x)).clamp(0.0, iw as f32) as usize;
        let x1 = to_px_u(min_x.max(max_x)).clamp(0.0, iw as f32) as usize;
        let y0 = to_px_v(max_y).clamp(0.0, ih as f32) as usize;
        let y1 = to_px_v(min_y).clamp(0.0, ih as f32) as usize;
        if x1 <= x0 || y1 <= y0 {
            return false;
        }
        let nw = x1 - x0;
        let nh = y1 - y0;
        let mut pixels = Vec::with_capacity(nw * nh);
        for row in y0..y1 {
            let start = row * iw + x0;
            pixels.extend_from_slice(&self.image.pixels[start..start + nw]);
        }
        // Nueva colocación en mm a partir del rectángulo real de píxeles.
        let u0 = x0 as f32 / iw as f32;
        let u1 = x1 as f32 / iw as f32;
        let v0 = y0 as f32 / ih as f32;
        let v1 = y1 as f32 / ih as f32;
        let left = cx - w * 0.5 + u0 * w;
        let right = cx - w * 0.5 + u1 * w;
        let top = cy + h * 0.5 - v0 * h;
        let bottom = cy + h * 0.5 - v1 * h;
        self.image = std::sync::Arc::new(egui::ColorImage {
            size: [nw, nh],
            pixels,
        });
        self.center = ((left + right) * 0.5, (top + bottom) * 0.5);
        self.size_mm = (right - left, top - bottom);
        self.tex = None;
        true
    }

    /// Restaura la imagen previa al recorte, si la hay.
    pub fn restore_crop(&mut self) -> bool {
        let Some(b) = self.backup.take() else {
            return false;
        };
        self.image = b.image;
        self.center = b.center;
        self.size_mm = b.size_mm;
        self.tex = None;
        true
    }
}

/// Reduce la imagen a los colores de `DEFAULT_PALETTE`, conservando el alfa.
/// La usa «Preparar colores de bitmap» para ver el gráfico como se cosería.
pub fn imagen_a_paleta(img: &egui::ColorImage) -> egui::ColorImage {
    let mut pixels = Vec::with_capacity(img.pixels.len());
    for p in &img.pixels {
        if p.a() == 0 {
            pixels.push(*p);
            continue;
        }
        let mut best = DEFAULT_PALETTE[0];
        let mut best_d = i64::MAX;
        for c in DEFAULT_PALETTE.iter() {
            let d = (c[0] as i64 - p.r() as i64).pow(2)
                + (c[1] as i64 - p.g() as i64).pow(2)
                + (c[2] as i64 - p.b() as i64).pow(2);
            if d < best_d {
                best_d = d;
                best = *c;
            }
        }
        pixels.push(Color32::from_rgba_unmultiplied(best[0], best[1], best[2], p.a()));
    }
    egui::ColorImage {
        size: img.size,
        pixels,
    }
}

#[cfg(test)]
mod tests_paleta_bitmap {
    use super::*;

    #[test]
    fn reducir_colores_usa_la_paleta_del_hilo() {
        let img = egui::ColorImage {
            size: [3, 1],
            pixels: vec![
                Color32::from_rgb(255, 0, 0),
                Color32::from_rgb(0, 0, 255),
                Color32::from_rgba_unmultiplied(10, 20, 30, 0),
            ],
        };
        let out = imagen_a_paleta(&img);
        assert_eq!(out.size, [3, 1]);
        for p in &out.pixels[..2] {
            assert!(
                DEFAULT_PALETTE
                    .iter()
                    .any(|c| c[0] == p.r() && c[1] == p.g() && c[2] == p.b()),
                "el píxel debe salir de la paleta: {:?}",
                p
            );
        }
        assert_eq!(out.pixels[2].a(), 0, "el alfa transparente se conserva");
    }
}

pub struct Viewer {
    /// Píxeles por milímetro.
    pub scale: f32,
    /// Desplazamiento del origen del diseño respecto al centro del lienzo.
    pub pan: Vec2,
    /// Vista anterior (escala y desplazamiento) para el comando «Vista anterior».
    pub prev_view: Option<(f32, Vec2)>,
    /// Mostrar la cuadrícula (menú Ver).
    pub show_grid: bool,
    /// Mostrar las reglas superior e izquierda.
    pub show_rulers: bool,
    /// Dibujar las puntadas del diseño (si no, solo el lienzo).
    pub show_stitches: bool,
    /// Unidades de las reglas y medidas.
    pub units: Units,
    /// Área del bastidor en mm (ancho, alto).
    pub hoop: (f32, f32),
    /// Dibujar el límite del bastidor en el lienzo (es una guía, no un objeto).
    pub show_hoop: bool,
    /// Fondo atenuado para resaltar el bordado.
    pub dim_background: bool,
    /// Mostrar los contornos vectoriales del último trazado.
    pub show_vectors: bool,
    /// Contornos del último trazado (mm), para la capa de vectores.
    pub vectors: Vec<Vec<(f32, f32)>>,
    /// Render grueso tipo hilo (TrueView básico).
    pub trueview: bool,
    /// Dibujar los saltos como línea de puntos.
    pub show_jumps: bool,
    /// Dibujar los puntos de aguja (cada puntada) al acercar.
    pub show_needle_points: bool,
    /// Marcar los cambios de color / funciones del diseño.
    pub show_functions: bool,
    /// Mostrar copias fantasma del diseño según la cuadrícula de repeticiones.
    pub show_repeats: bool,
    /// Filas y columnas de la cuadrícula de repeticiones.
    pub repeat_rows: u32,
    pub repeat_cols: u32,
    /// Paso de la cuadrícula de repeticiones en mm.
    pub repeat_dx: f32,
    pub repeat_dy: f32,
    /// Ajustar el cursor a la cuadrícula de 10 mm.
    pub snap_grid: bool,
    /// Ajustar el cursor a los puntos de los objetos.
    pub snap_objects: bool,
    /// Ajustar el cursor a los ejes y bordes del bastidor.
    pub snap_guides: bool,
    /// Posición del puntero sobre el lienzo en mm (ya ajustada), si la hay.
    pub cursor_mm: Option<(f32, f32)>,
    /// Reproductor de puntadas activo (limita el dibujo al avance).
    pub player_on: bool,
    /// Progreso del reproductor (0..1).
    pub player_pos: f32,
    /// Reproducción en curso.
    pub player_playing: bool,
    /// Dibujar los contornos de los objetos.
    pub show_outlines: bool,
    /// Color de fondo del lienzo.
    pub canvas_bg: Color32,
    /// Último rectángulo de pantalla del lienzo (para "Ajustar a la ventana").
    pub last_canvas: Option<Rect>,
    /// Imagen de referencia importada (Gráficos → Importar gráfico).
    pub bitmap: Option<BitmapRef>,
}

impl Default for Viewer {
    fn default() -> Self {
        Self {
            scale: INITIAL_SCALE,
            pan: Vec2::ZERO,
            prev_view: None,
            show_grid: true,
            show_rulers: true,
            show_stitches: true,
            units: Units::Metric,
            hoop: (100.0, 100.0),
            show_hoop: true,
            dim_background: false,
            show_vectors: false,
            vectors: Vec::new(),
            trueview: false,
            show_jumps: false,
            show_needle_points: false,
            show_functions: false,
            show_repeats: false,
            repeat_rows: 2,
            repeat_cols: 2,
            repeat_dx: 50.0,
            repeat_dy: -50.0,
            snap_grid: false,
            snap_objects: false,
            snap_guides: false,
            cursor_mm: None,
            player_on: false,
            player_pos: 1.0,
            player_playing: false,
            show_outlines: false,
            canvas_bg: Color32::from_rgb(0xE4, 0xE4, 0xE4),
            last_canvas: None,
            bitmap: None,
        }
    }
}

impl Viewer {
    /// Coloca una imagen de referencia centrada en el origen del diseño.
    pub fn set_bitmap(
        &mut self,
        name: String,
        path: Option<std::path::PathBuf>,
        image: egui::ColorImage,
        size_mm: (f32, f32),
        center: (f32, f32),
    ) {
        self.bitmap = Some(BitmapRef {
            name,
            path,
            image: std::sync::Arc::new(image),
            center,
            size_mm,
            opacity: 0.5,
            visible: true,
            tex: None,
            backup: None,
        });
    }

    /// Quita la imagen de referencia.
    pub fn clear_bitmap(&mut self) {
        self.bitmap = None;
    }

    pub fn zoom_in(&mut self) {
        self.scale = (self.scale * 1.25).min(60.0);
    }
    pub fn zoom_out(&mut self) {
        self.scale = (self.scale / 1.25).max(0.2);
    }
    pub fn reset(&mut self) {
        self.remember_view();
        self.scale = INITIAL_SCALE;
        self.pan = Vec2::ZERO;
    }

    /// Guarda la vista actual para poder restaurarla con «Vista anterior».
    pub fn remember_view(&mut self) {
        self.prev_view = Some((self.scale, self.pan));
    }

    /// Restaura la vista anterior; devuelve false si no había ninguna.
    pub fn previous_view(&mut self) -> bool {
        match self.prev_view {
            Some((scale, pan)) => {
                self.prev_view = Some((self.scale, self.pan));
                self.scale = scale;
                self.pan = pan;
                true
            }
            None => false,
        }
    }

    /// Encaja el bastidor configurado en el lienzo.
    pub fn fit_hoop(&mut self) {
        if let Some(rect) = self.last_canvas {
            let (w, h) = self.hoop;
            self.fit_to_mm(rect, (-w / 2.0, -h / 2.0, w / 2.0, h / 2.0));
        }
    }

    /// Zoom centrado en un punto de pantalla (mantiene fijo ese punto).
    pub fn zoom_at(&mut self, rect: Rect, pos: Pos2, factor: f32) {
        self.remember_view();
        let off = Vec2::new(pos.x - rect.center().x, pos.y - rect.center().y);
        let new_scale = (self.scale * factor).clamp(0.2, 60.0);
        let f = new_scale / self.scale;
        self.pan = off + (self.pan - off) * f;
        self.scale = new_scale;
    }

    /// Aplica la rueda al lienzo antes de dibujar barras y paneles: así el
    /// porcentaje de zoom y el propio lienzo cambian en el mismo frame. Ignora
    /// la rueda si una ventana flotante tapa el lienzo.
    pub fn wheel_zoom(&mut self, ctx: &egui::Context) {
        let Some(rect) = self.last_canvas else {
            return;
        };
        let (scroll, pos) = ctx.input(|i| (i.raw_scroll_delta.y, i.pointer.hover_pos()));
        let Some(pos) = pos else {
            return;
        };
        if scroll == 0.0 || !rect.contains(pos) {
            return;
        }
        match ctx.layer_id_at(pos) {
            Some(layer) if layer.order == egui::Order::Background => {}
            _ => return,
        }
        self.zoom_at(rect, pos, if scroll > 0.0 { 1.25 } else { 1.0 / 1.25 });
    }

    /// Encaja el rectángulo de pantalla dado (px) al contenido en mm.
    pub fn zoom_to_rect(&mut self, canvas: Rect, r: Rect) {
        let mm_a = self.to_mm(canvas, r.min);
        let mm_b = self.to_mm(canvas, r.max);
        let w = (mm_b.0 - mm_a.0).abs();
        let h = (mm_b.1 - mm_a.1).abs();
        if w < 1e-3 || h < 1e-3 {
            return;
        }
        let scale = ((r.width() / w).min(r.height() / h)).clamp(0.2, 60.0);
        let f = scale / self.scale;
        let center_screen = Pos2::new((r.min.x + r.max.x) / 2.0, (r.min.y + r.max.y) / 2.0);
        self.zoom_at(canvas, center_screen, f);
    }

    #[inline]
    pub fn to_screen(&self, rect: Rect, x: f32, y: f32) -> Pos2 {
        Pos2::new(
            rect.center().x + x * self.scale + self.pan.x,
            rect.center().y - y * self.scale + self.pan.y,
        )
    }

    /// Inversa de `to_screen`: posición de pantalla → mm del diseño.
    #[inline]
    pub fn to_mm(&self, rect: Rect, p: Pos2) -> (f32, f32) {
        (
            (p.x - rect.center().x - self.pan.x) / self.scale,
            (rect.center().y + self.pan.y - p.y) / self.scale,
        )
    }

    /// Delta de pantalla (px) a delta en mm (Y arriba).
    #[inline]
    pub fn screen_delta_to_mm(&self, d: Vec2) -> (f32, f32) {
        (d.x / self.scale, -d.y / self.scale)
    }

    /// Centra y escala para encajar el rectángulo en mm (x0..x1, y0..y1).
    pub fn fit_to_mm(&mut self, canvas: Rect, (x0, y0, x1, y1): (f32, f32, f32, f32)) {
        let w = (x1 - x0).abs();
        let h = (y1 - y0).abs();
        if w < 1e-3 || h < 1e-3 || canvas.width() < 1.0 || canvas.height() < 1.0 {
            return;
        }
        self.remember_view();
        // Margen del 8 % para que el diseño no toque los bordes
        let scale = ((canvas.width() / w) * 0.92)
            .min((canvas.height() / h) * 0.92)
            .clamp(0.2, 60.0);
        self.scale = scale;
        let cx = (x0 + x1) / 2.0;
        let cy = (y0 + y1) / 2.0;
        self.pan = Vec2::new(-cx * scale, cy * scale);
    }
}

/// Datos de un objeto Flecos para la previsualización realista (TrueView).
struct FringePreview {
    path: Vec<(f32, f32)>,
    params: FringeParams,
    color: usize,
}

/// Dibuja hilos sueltos (corte) o lazadas (bucle) en el borde libre del
/// fleco. Solo es una previsualización: no modifica las puntadas.
fn draw_fringe_preview(
    painter: &egui::Painter,
    rect: Rect,
    viewer: &Viewer,
    fp: &FringePreview,
    color: Color32,
) {
    if fp.path.len() < 2 {
        return;
    }
    let base = if fp.path.len() >= 3 {
        design::catmull_rom(&fp.path, 8)
    } else {
        fp.path.clone()
    };
    let total: f32 = base
        .windows(2)
        .map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1))
        .sum();
    if total < 0.5 {
        return;
    }
    let p = &fp.params;
    // Suficiente densidad para leer el pelo sin disparar el número de formas.
    let strands = ((total / 1.2).ceil() as usize).clamp(2, 400);
    let width = (viewer.scale * 0.22).clamp(0.7, 1.8);
    let hilo = Stroke::new(width, color);
    let brillo = Stroke::new(
        (width * 0.45).max(0.4),
        lighten(color, 0.45),
    );
    let bucle = p.style == design::FringeStyle::Loop;
    for row in 0..p.rows {
        let off = row as f32 * p.row_spacing;
        for i in 0..=strands {
            let t = i as f32 / strands as f32;
            let (q, ang) = design::envelope_frame(&base, t);
            let (nx, ny) = design::fringe_normal(ang, p.side);
            let a = (q.0 + nx * off, q.1 + ny * off);
            // Perpendicular a la normal: da la ondulación lateral.
            let (px, py) = (-ny, nx);
            let amp = (p.length * 0.10).clamp(0.3, 0.9);
            let segs = 10;
            let mut pts: Vec<Pos2> = Vec::with_capacity(segs + 1);
            for k in 0..=segs {
                let u = k as f32 / segs as f32;
                let (dx, dy) = if bucle {
                    // Lazada: sale, se abre en el extremo y vuelve al anclaje.
                    let out = (u * std::f32::consts::PI).sin() * p.length;
                    let wob = (u * std::f32::consts::TAU).sin() * p.length * 0.35;
                    (nx * out + px * wob, ny * out + py * wob)
                } else {
                    // Pelo abierto: hilo ondulado que se aleja del anclaje.
                    let wob = (u * std::f32::consts::TAU).sin() * amp * (1.0 - u * 0.25);
                    (nx * p.length * u + px * wob, ny * p.length * u + py * wob)
                };
                pts.push(viewer.to_screen(rect, a.0 + dx, a.1 + dy));
            }
            if bucle {
                painter.add(egui::Shape::line(pts, hilo));
            } else {
                // Sombra mínima para dar volumen al pelo en TrueView.
                let lift = Vec2::new(0.5, 0.8);
                let sombra: Vec<Pos2> = pts.iter().map(|q| *q + lift).collect();
                painter.add(egui::Shape::line(
                    sombra,
                    Stroke::new(width * 1.2, darken(color, 0.55)),
                ));
                painter.add(egui::Shape::line(pts.clone(), hilo));
                let hi: Vec<Pos2> = pts.iter().map(|q| *q + Vec2::new(-0.3, -0.4)).collect();
                painter.add(egui::Shape::line(hi, brillo));
            }
        }
    }
}

/// Dibuja el lienzo completo y gestiona la interacción.
/// Devuelve `true` si el estado de los objetos cambió (hay que recompilar).
pub fn show_canvas(
    ui: &mut Ui,
    rect: Rect,
    design: Option<&Design>,
    colorway: Option<&[usize]>,
    viewer: &mut Viewer,
    mut edit: Option<&mut EditState>,
) -> CanvasOutcome {
    let painter = ui.painter_at(rect);
    viewer.last_canvas = Some(rect);
    viewer.cursor_mm = None;

    // Previsualización realista de los flecos: se toma una copia para no
    // mantener prestado `edit` durante el dibujo y la interacción.
    let fringe_preview: Vec<FringePreview> = if viewer.trueview {
        edit.as_deref()
            .map(|e| {
                e.objects
                    .iter()
                    .filter(|o| o.kind == ObjKind::Fringe)
                    .map(|o| {
                        let mut params = o.fringe.clone();
                        params.clamp();
                        FringePreview {
                            path: o.sampled_points(),
                            params,
                            color: o.color,
                        }
                    })
                    .collect()
            })
            .unwrap_or_default()
    } else {
        Vec::new()
    };

    // Reproductor de puntadas: avanza el progreso y mantiene el repintado.
    if viewer.player_on && viewer.player_playing {
        let total = design.map(|d| d.stitches.len()).unwrap_or(0).max(1);
        let dt = ui.input(|i| i.stable_dt).min(0.1);
        viewer.player_pos += dt * 15.0 / total as f32;
        if viewer.player_pos >= 1.0 {
            viewer.player_pos = 1.0;
            viewer.player_playing = false;
        }
        ui.ctx().request_repaint();
    }

    // Fondo del lienzo (gris claro como el original)
    let mut bg = viewer.canvas_bg;
    if viewer.dim_background {
        bg = lighten(bg, 0.22);
    }
    painter.rect_filled(rect, 0.0, bg);

    // Transformación inversa para los bordes visibles
    let mm_tl = viewer.to_mm(rect, rect.min);
    let mm_br = viewer.to_mm(rect, rect.max);

    // Cuadrícula: menor 10 mm, mayor 50 mm
    if viewer.show_grid {
        let (minor, major) = if viewer.dim_background {
            (
                Color32::from_rgb(0xE8, 0xE8, 0xE8),
                Color32::from_rgb(0xD8, 0xD8, 0xD8),
            )
        } else {
            (
                Color32::from_rgb(0xD5, 0xD5, 0xD5),
                Color32::from_rgb(0xB8, 0xB8, 0xB8),
            )
        };
        let step = 10.0f32;
        let x0 = mm_tl.0.floor() as i32;
        let x1 = mm_br.0.ceil() as i32;
        for gx in (x0 - x0.rem_euclid(10))..=(x1 + 10) {
            let gxm = gx as f32 * step;
            if gxm < mm_tl.0 || gxm > mm_br.0 {
                continue;
            }
            let p1 = viewer.to_screen(rect, gxm, mm_tl.1);
            let p2 = viewer.to_screen(rect, gxm, mm_br.1);
            let big = (gx % 50) == 0;
            painter.line_segment([p1, p2], Stroke::new(1.0_f32, if big { major } else { minor }));
        }
        let y0 = mm_br.1.floor() as i32;
        let y1 = mm_tl.1.ceil() as i32;
        for gy in (y0 - y0.rem_euclid(10))..=(y1 + 10) {
            let gym = gy as f32 * step;
            if gym < mm_br.1 || gym > mm_tl.1 {
                continue;
            }
            let p1 = viewer.to_screen(rect, mm_tl.0, gym);
            let p2 = viewer.to_screen(rect, mm_br.0, gym);
            let big = (gy % 50) == 0;
            painter.line_segment([p1, p2], Stroke::new(1.0_f32, if big { major } else { minor }));
        }
    }

    // Retícula roja en el origen (como el original)
    let o = viewer.to_screen(rect, 0.0, 0.0);
    let arm = 14.0;
    let red = Color32::from_rgb(0xE8, 0x11, 0x23);
    painter.line_segment([Pos2::new(o.x - arm, o.y), Pos2::new(o.x + arm, o.y)], Stroke::new(1.2_f32, red));
    painter.line_segment([Pos2::new(o.x, o.y - arm), Pos2::new(o.x, o.y + arm)], Stroke::new(1.2_f32, red));

    // Límite del bastidor configurado (si tiene tamaño). Es una guía de la
    // máquina, no un objeto del diseño: se puede ocultar desde Ver.
    if viewer.show_hoop && viewer.hoop.0 > 0.5 && viewer.hoop.1 > 0.5 {
        let (hw, hh) = (viewer.hoop.0 * 0.5, viewer.hoop.1 * 0.5);
        let a = viewer.to_screen(rect, -hw, hh);
        let b = viewer.to_screen(rect, hw, -hh);
        let rr = Rect::from_two_pos(a, b);
        let hoop_color = Color32::from_rgb(0x6E, 0x93, 0xBE);
        let hoop_stroke = Stroke::new(1.2_f32, hoop_color);
        painter.rect_stroke(rr, 0.0, hoop_stroke);
        if rect.intersects(rr) {
            painter.text(
                rr.left_top() + Vec2::new(4.0, 4.0),
                egui::Align2::LEFT_TOP,
                format!(
                    "{} {:.0} × {:.0} mm",
                    t("Bastidor"),
                    viewer.hoop.0,
                    viewer.hoop.1
                ),
                FontId::proportional(10.0),
                hoop_color,
            );
        }
        let arm2 = 8.0;
        for c in [
            rr.left_top(),
            rr.right_top(),
            rr.left_bottom(),
            rr.right_bottom(),
        ] {
            painter.circle_filled(c, 2.0, hoop_color);
            painter.line_segment(
                [Pos2::new(c.x - arm2, c.y), Pos2::new(c.x + arm2, c.y)],
                Stroke::new(1.0_f32, hoop_color),
            );
            painter.line_segment(
                [Pos2::new(c.x, c.y - arm2), Pos2::new(c.x, c.y + arm2)],
                Stroke::new(1.0_f32, hoop_color),
            );
        }
    }

    // Repeticiones: copias fantasma del diseño según la cuadrícula configurada.
    if viewer.show_repeats {
        if let Some(design) = design {
            let rows = viewer.repeat_rows.clamp(1, 20);
            let cols = viewer.repeat_cols.clamp(1, 20);
            if rows * cols > 1 && !design.stitches.is_empty() {
                let stroke = Stroke::new(
                    1.0_f32,
                    Color32::from_rgba_unmultiplied(0x50, 0x70, 0x96, 70),
                );
                let mut copies = 0;
                'outer: for r in 0..rows {
                    for c in 0..cols {
                        if r == 0 && c == 0 {
                            continue;
                        }
                        copies += 1;
                        if copies > 24 {
                            break 'outer;
                        }
                        let ox = c as f32 * viewer.repeat_dx;
                        let oy = r as f32 * viewer.repeat_dy;
                        let mut prev: Option<Pos2> = None;
                        for st in &design.stitches {
                            if st.jump {
                                prev = None;
                                continue;
                            }
                            let cur = viewer.to_screen(rect, st.x + ox, st.y + oy);
                            if let Some(pp) = prev {
                                if rect.contains(pp) || rect.contains(cur) {
                                    painter.line_segment([pp, cur], stroke);
                                }
                            }
                            prev = Some(cur);
                        }
                    }
                }
            }
        }
    }

    // Imagen de referencia importada, debajo de las puntadas.
    if viewer.bitmap.as_ref().map(|b| b.visible).unwrap_or(false) {
        let (name, image, center, size) = {
            let b = viewer.bitmap.as_ref().unwrap();
            (
                b.name.clone(),
                b.image.clone(),
                b.center,
                b.size_mm,
            )
        };
        let (hw, hh) = (size.0 * 0.5, size.1 * 0.5);
        let a = viewer.to_screen(rect, center.0 - hw, center.1 + hh);
        let b = viewer.to_screen(rect, center.0 + hw, center.1 - hh);
        let r = Rect::from_two_pos(a, b);
        if rect.intersects(r) {
            let alpha = (viewer
                .bitmap
                .as_ref()
                .map(|b| b.opacity)
                .unwrap_or(0.5)
                .clamp(0.0, 1.0)
                * 255.0) as u8;
            let tex_id = {
                let bm = viewer.bitmap.as_mut().unwrap();
                let tex = bm.tex.get_or_insert_with(|| {
                    ui.ctx()
                        .load_texture(name, (*image).clone(), Default::default())
                });
                tex.id()
            };
            painter.image(
                tex_id,
                r,
                Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
                Color32::from_white_alpha(alpha),
            );
        }
    }

    // Contornos del último trazado (capa de vectores).
    if viewer.show_vectors && !viewer.vectors.is_empty() {
        let stroke = Stroke::new(1.2_f32, Color32::from_rgb(0x2B, 0xA5, 0x9A));
        for poly in &viewer.vectors {
            if poly.len() < 3 {
                continue;
            }
            let mut line: Vec<Pos2> = poly
                .iter()
                .map(|&(x, y)| viewer.to_screen(rect, x, y))
                .collect();
            line.push(line[0]);
            painter.add(egui::Shape::line(line, stroke));
        }
    }

    // Puntadas: trazo continuo entre puntadas consecutivas del mismo color
    if let Some(design) = design {
        let total = design.stitches.len();
        let stitch_limit = if viewer.player_on {
            ((viewer.player_pos.clamp(0.0, 1.0) * total as f32) as usize).min(total)
        } else {
            total
        };
        if viewer.show_stitches {
        let mut prev: Option<(Pos2, usize, bool)> = None;
        for st in design.stitches.iter().take(stitch_limit) {
            let cur = viewer.to_screen(rect, st.x, st.y);
            if st.jump {
                if viewer.show_jumps && rect.contains(cur) {
                    if let Some((pp, _, _)) = prev {
                        draw_dashed(
                            &painter,
                            pp,
                            cur,
                            4.0,
                            Stroke::new(1.0_f32, Color32::from_rgb(0x9A, 0x9A, 0x9A)),
                        );
                    }
                }
            } else if rect.contains(cur) {
                // El colorway activo remapea el slot; si no lo cubre, vale
                // el color por defecto del slot (índice en DEFAULT_PALETTE).
                let def = design.color_indices.get(st.color).copied().unwrap_or(0);
                let pal_idx = colorway
                    .and_then(|cw| cw.get(st.color).copied())
                    .unwrap_or(def);
                let c = DEFAULT_PALETTE
                    .get(pal_idx)
                    .copied()
                    .unwrap_or([0, 0, 0]);
                if let Some((pp, pc, _pj)) = prev {
                    // Se dibuja el segmento hacia cualquier puntada real;
                    // el salto previo solo marca el viaje (no se dibuja él mismo).
                    if pc == st.color {
                        let base = 1.6_f32.max(viewer.scale * 0.5);
                        let width = if viewer.trueview { base * 1.8 } else { base };
                        let color = Color32::from_rgb(c[0], c[1], c[2]);
                        if viewer.trueview {
                            // 2.5D: sombra desplazada, hilo y brillo en el
                            // borde superior izquierdo (luz fija).
                            let shadow = darken(color, 0.55);
                            let lift = Vec2::new(0.6, 1.0);
                            painter.line_segment(
                                [pp + lift, cur + lift],
                                Stroke::new(width, shadow),
                            );
                            painter.line_segment([pp, cur], Stroke::new(width, color));
                            let shine = Vec2::new(-0.35, -0.55);
                            let hi = (width * 0.32).max(0.6);
                            painter.line_segment(
                                [pp + shine, cur + shine],
                                Stroke::new(hi, lighten(color, 0.55)),
                            );
                        } else {
                            painter.line_segment([pp, cur], Stroke::new(width, color));
                        }
                    }
                }
            }
            prev = Some((cur, st.color, st.jump));
        }
        }

        // Flecos en vista realista: hilos abiertos o bucles sobre el borde
        // libre de cada objeto Flecos. Solo con las puntadas visibles.
        if viewer.trueview && viewer.show_stitches {
            for fp in &fringe_preview {
                let slot = design.color_indices.iter().position(|&c| c == fp.color);
                let pal_idx = slot
                    .and_then(|s| colorway.and_then(|cw| cw.get(s).copied()))
                    .unwrap_or(fp.color);
                let c = DEFAULT_PALETTE.get(pal_idx).copied().unwrap_or([0, 0, 0]);
                draw_fringe_preview(
                    &painter,
                    rect,
                    viewer,
                    fp,
                    Color32::from_rgb(c[0], c[1], c[2]),
                );
            }
        }

        // Puntos de aguja (solo al acercar, para no saturar).
        if viewer.show_needle_points && viewer.scale > 1.5 && total <= 60_000 {
            for st in design.stitches.iter().take(stitch_limit) {
                if st.jump {
                    continue;
                }
                let cur = viewer.to_screen(rect, st.x, st.y);
                if !rect.contains(cur) {
                    continue;
                }
                let def = design.color_indices.get(st.color).copied().unwrap_or(0);
                let pal_idx = colorway
                    .and_then(|cw| cw.get(st.color).copied())
                    .unwrap_or(def);
                let c = DEFAULT_PALETTE.get(pal_idx).copied().unwrap_or([0, 0, 0]);
                painter.circle_filled(cur, 1.1, Color32::from_rgb(c[0], c[1], c[2]));
            }
        }

        // Funciones: marcar los cambios de color y las paradas/recortes.
        if viewer.show_functions {
            let mut prev_color: Option<usize> = None;
            for st in design.stitches.iter().take(stitch_limit) {
                if st.jump {
                    continue;
                }
                if let Some(pc) = prev_color {
                    if pc != st.color {
                        let cur = viewer.to_screen(rect, st.x, st.y);
                        if rect.contains(cur) {
                            painter.circle_filled(
                                cur,
                                4.0,
                                Color32::from_rgb(0xF0, 0x8C, 0x00),
                            );
                            painter.circle_stroke(
                                cur,
                                4.0,
                                Stroke::new(1.0_f32, Color32::from_rgb(0x8A, 0x4A, 0x00)),
                            );
                        }
                    }
                }
                prev_color = Some(st.color);
            }
            for f in &design.functions {
                if f.index > stitch_limit {
                    continue;
                }
                let Some(st) = design
                    .stitches
                    .get(f.index)
                    .or_else(|| design.stitches.last())
                else {
                    continue;
                };
                let cur = viewer.to_screen(rect, st.x, st.y);
                if !rect.contains(cur) {
                    continue;
                }
                match f.kind {
                    crate::design::StitchFunction::Stop => {
                        painter.rect_filled(
                            Rect::from_center_size(cur, egui::vec2(7.0, 7.0)),
                            1.0,
                            Color32::from_rgb(0xD1, 0x20, 0x20),
                        );
                    }
                    crate::design::StitchFunction::Trim => {
                        let d = 4.0;
                        let c = Color32::from_rgb(0x18, 0x60, 0xC0);
                        painter.line_segment(
                            [cur + egui::vec2(-d, -d), cur + egui::vec2(d, d)],
                            Stroke::new(2.0_f32, c),
                        );
                        painter.line_segment(
                            [cur + egui::vec2(-d, d), cur + egui::vec2(d, -d)],
                            Stroke::new(2.0_f32, c),
                        );
                    }
                }
            }
        }

        // Aguja del reproductor en la puntada actual.
        if viewer.player_on && stitch_limit > 0 {
            if let Some(st) = design.stitches[..stitch_limit]
                .iter()
                .rev()
                .find(|s| !s.jump)
            {
                let cur = viewer.to_screen(rect, st.x, st.y);
                painter.circle_filled(cur, 4.5, Color32::from_rgb(0xE8, 0x11, 0x23));
                painter.circle_stroke(cur, 4.5, Stroke::new(1.0_f32, Color32::WHITE));
            }
        }
    }

    // Contornos de los objetos de edición (capa opcional).
    if viewer.show_outlines {
        if let Some(edit) = edit.as_deref() {
            for obj in &edit.objects {
                let path = obj.sampled_points();
                if path.len() < 2 {
                    continue;
                }
                let pts: Vec<Pos2> = path
                    .iter()
                    .map(|(x, y)| viewer.to_screen(rect, *x, *y))
                    .collect();
                let stroke = Stroke::new(1.0_f32, Color32::from_rgb(0x00, 0x66, 0xB3));
                painter.add(egui::Shape::line(pts.clone(), stroke));
                if is_closed_kind(obj.kind) {
                    if let (Some(first), Some(last)) = (pts.first(), pts.last()) {
                        painter.line_segment([*last, *first], stroke);
                    }
                }
                // Los agujeros se marcan con línea discontinua para distinguirlos
                // del contorno exterior.
                for hole in &obj.holes {
                    if hole.len() < 2 {
                        continue;
                    }
                    let mut hp: Vec<Pos2> = hole
                        .iter()
                        .map(|(x, y)| viewer.to_screen(rect, *x, *y))
                        .collect();
                    if let Some(first) = hp.first().copied() {
                        hp.push(first);
                    }
                    for w in hp.windows(2) {
                        draw_dashed(&painter, w[0], w[1], 4.0, stroke);
                    }
                }
            }
        }
    }

    // Interacción
    let resp = ui.interact(rect, ui.id().with("canvas"), egui::Sense::click_and_drag());
    let mut dirty = false;
    let mut stitch_actions: Vec<StitchAction> = Vec::new();

    // Rueda: el zoom se procesa antes de dibujar las barras (`wheel_zoom`)
    // para que el porcentaje y el lienzo cambien en el mismo frame.

    // Botón central: pan siempre disponible
    if resp.dragged_by(egui::PointerButton::Middle) {
        viewer.pan += resp.drag_delta();
    }

    let mut dirty_local = false;
    let mut notice_local: Option<String> = None;
    if let Some(edit) = edit.as_deref_mut() {
        let mut cursor_mm = resp
            .hover_pos()
            .map(|p| viewer.to_mm(rect, p))
            .unwrap_or((0.0, 0.0));
        if viewer.snap_grid {
            cursor_mm = (
                (cursor_mm.0 / 10.0).round() * 10.0,
                (cursor_mm.1 / 10.0).round() * 10.0,
            );
        }
        if viewer.snap_objects {
            let mut best: Option<((f32, f32), f32)> = None;
            for o in &edit.objects {
                if o.locked {
                    continue;
                }
                for &p in &o.points {
                    let d = (p.0 - cursor_mm.0).hypot(p.1 - cursor_mm.1);
                    if d < 3.0 && best.map(|(_, bd)| d < bd).unwrap_or(true) {
                        best = Some((p, d));
                    }
                }
            }
            if let Some((p, _)) = best {
                cursor_mm = p;
            }
        }
        if viewer.snap_guides {
            let tol = 2.0_f32;
            let (hw, hh) = (viewer.hoop.0 * 0.5, viewer.hoop.1 * 0.5);
            for gx in [-hw, 0.0, hw] {
                if (cursor_mm.0 - gx).abs() < tol {
                    cursor_mm.0 = gx;
                }
            }
            for gy in [-hh, 0.0, hh] {
                if (cursor_mm.1 - gy).abs() < tol {
                    cursor_mm.1 = gy;
                }
            }
        }
        // Ajuste manual mientras se crea: Ctrl = 10 mm, Shift = 1 mm.
        // En las formas la medida se ajusta respecto al punto de anclaje, para
        // que el ancho y el alto salgan en pasos exactos.
        if let Some(step) = ui.input(|i| snap_step(&i.modifiers)) {
            match edit.drag_start {
                Some(start) if is_shape_tool(edit.tool) => {
                    // Ancla y esquina en la rejilla, para que el tamaño salga
                    // en pasos exactos (Shift = 1 mm, Ctrl = 10 mm).
                    let s = snap_to(start, step);
                    edit.drag_start = Some(s);
                    cursor_mm = (
                        snap_len(s.0, cursor_mm.0, step),
                        snap_len(s.1, cursor_mm.1, step),
                    );
                }
                _ => cursor_mm = snap_to(cursor_mm, step),
            }
        }
        viewer.cursor_mm = if resp.hovered() { Some(cursor_mm) } else { None };

        // Cursor del ratón según herramienta activa
        if resp.hovered() {
            let c = match edit.tool {
                Tool::Zoom => CursorIcon::ZoomIn,
                Tool::Pan => {
                    if resp.dragged_by(egui::PointerButton::Primary) {
                        CursorIcon::Grabbing
                    } else {
                        CursorIcon::Grab
                    }
                }
                Tool::Lettering => CursorIcon::Text,
                Tool::Stub(StubTool::StitchEdit) => {
                    if stitch_under(design, cursor_mm, viewer.scale).is_some() {
                        CursorIcon::Grab
                    } else {
                        CursorIcon::Crosshair
                    }
                }
                Tool::Select => CursorIcon::Default,
                Tool::Reforma => {
                    if (edit.view_bezier
                        && handle_under_cursor(edit, cursor_mm, viewer.scale).is_some())
                        || point_under_cursor(edit, cursor_mm, viewer.scale).is_some()
                    {
                        CursorIcon::Grab
                    } else {
                        CursorIcon::Default
                    }
                }
                Tool::Stub(StubTool::TextCurve) => {
                    if text_node_under_cursor(edit, cursor_mm, viewer.scale).is_some()
                        || text_handle_under_cursor(edit, cursor_mm, viewer.scale).is_some()
                    {
                        CursorIcon::Grab
                    } else {
                        CursorIcon::Default
                    }
                }
                _ => CursorIcon::Crosshair,
            };
            ui.output_mut(|o| o.cursor_icon = c);
        }

        // Inicio de arrastre: Selección mueve objetos; Reforma arrastra puntos.
        if resp.drag_started() {
            match edit.tool {
                Tool::Select => {
                    if let Some(i) = hit_test(&edit.objects, cursor_mm, viewer.scale) {
                        // Snapshot antes de mover (deshacer el arrastre completo)
                        edit.snapshot();
                        edit.select_object(i);
                        edit.moving = true;
                    } else {
                        edit.selected.clear();
                        edit.moving = false;
                        edit.drag_start = Some(cursor_mm);
                        edit.drag_cur = None;
                    }
                }
                Tool::Reforma => {
                    // Igual que en la curva de texto: al detectarse el arrastre
                    // el cursor ya se ha movido, así que se busca el vértice en
                    // el punto donde se pulsó, no en la posición actual.
                    let origin = ui
                        .input(|i| i.pointer.press_origin())
                        .map(|pos| viewer.to_mm(rect, pos))
                        .unwrap_or(cursor_mm);
                    let handle = if edit.view_bezier {
                        handle_under_cursor(edit, origin, viewer.scale)
                    } else {
                        None
                    };
                    if let Some((oi, pi, out)) = handle {
                        edit.snapshot();
                        edit.selected = vec![oi];
                        edit.drag_handle = Some((oi, pi, out));
                        edit.reforma_point = None;
                    } else if let Some((oi, pi)) = point_under_cursor(edit, origin, viewer.scale) {
                        edit.snapshot();
                        edit.selected = vec![oi];
                        edit.reforma_point = Some((oi, pi));
                        edit.drag_handle = None;
                    } else if let Some(i) = hit_test(&edit.objects, cursor_mm, viewer.scale) {
                        edit.select_object(i);
                        edit.reforma_point = None;
                        edit.drag_handle = None;
                    } else {
                        edit.selected.clear();
                        edit.reforma_point = None;
                        edit.drag_handle = None;
                    }
                }
                Tool::Stub(StubTool::TextCurve) => {
                    // El arrastre empieza cuando el puntero ya se ha movido unos
                    // píxeles: se busca el nodo en el punto donde se pulsó, no
                    // en la posición actual.
                    let origin = ui
                        .input(|i| i.pointer.press_origin())
                        .map(|pos| viewer.to_mm(rect, pos))
                        .unwrap_or(cursor_mm);
                    if let Some((oi, ni, out)) =
                        text_handle_under_cursor(edit, origin, viewer.scale)
                    {
                        edit.snapshot();
                        edit.selected = vec![oi];
                        edit.text_handle = Some((oi, ni, out));
                        edit.text_node = None;
                    } else if let Some((oi, ni)) =
                        text_node_under_cursor(edit, origin, viewer.scale)
                    {
                        edit.snapshot();
                        edit.selected = vec![oi];
                        edit.text_node = Some((oi, ni));
                        edit.text_handle = None;
                    } else if let Some(i) = hit_test(&edit.objects, cursor_mm, viewer.scale) {
                        edit.select_object(i);
                        edit.text_node = None;
                        edit.text_handle = None;
                    } else {
                        edit.selected.clear();
                        edit.text_node = None;
                        edit.text_handle = None;
                    }
                }
                Tool::FreehandSelect | Tool::FreehandOpen | Tool::FreehandClosed => {
                    edit.freehand.clear();
                    edit.freehand.push(cursor_mm);
                }
                Tool::StitchAngle => {
                    edit.drag_start = Some(cursor_mm);
                }
                _ => {}
            }
        }

        // Clic izquierdo según herramienta
        if resp.clicked() {
            match edit.tool {
                Tool::Select => {
                    if let Some(i) = hit_test(&edit.objects, cursor_mm, viewer.scale) {
                        edit.select_object(i);
                        edit.moving = true;
                    } else {
                        edit.selected.clear();
                        edit.moving = false;
                        // Ancla del marco de selección
                        edit.drag_start = Some(cursor_mm);
                        edit.drag_cur = None;
                    }
                }
                Tool::Reforma => {
                    let on_handle = edit.view_bezier
                        && handle_under_cursor(edit, cursor_mm, viewer.scale).is_some();
                    if !on_handle {
                        if let Some(i) = hit_test(&edit.objects, cursor_mm, viewer.scale) {
                            edit.select_object(i);
                        } else {
                            edit.selected.clear();
                        }
                    }
                    edit.reforma_point = None;
                    edit.drag_handle = None;
                }
                Tool::Stub(StubTool::TextCurve) => {
                    let on_handle =
                        text_handle_under_cursor(edit, cursor_mm, viewer.scale).is_some();
                    if !on_handle {
                        if let Some(i) = hit_test(&edit.objects, cursor_mm, viewer.scale) {
                            edit.select_object(i);
                        } else {
                            edit.selected.clear();
                        }
                    }
                    edit.text_node = None;
                    edit.text_handle = None;
                }
                Tool::Zoom | Tool::Pan => {
                    // El zoom de clic se gestiona más abajo; Pan no hace nada al hacer clic
                    if edit.tool == Tool::Zoom && edit.drag_start.is_none() {
                        let pos = resp.hover_pos().unwrap_or(rect.center());
                        viewer.zoom_at(rect, pos, 1.25);
                    }
                }
                Tool::PickColor => {
                    if let Some(i) = hit_test(&edit.objects, cursor_mm, viewer.scale) {
                        edit.color = edit.objects[i].color;
                    }
                }
                Tool::Lettering => {
                    edit.lettering_at = Some(cursor_mm);
                }
                Tool::Stub(StubTool::Monogram) => {
                    edit.monogram_at = Some(cursor_mm);
                }
                Tool::Stub(StubTool::TeamNames) => {
                    edit.team_at = Some(cursor_mm);
                }
                Tool::Stub(StubTool::Buttonhole) => {
                    edit.snapshot();
                    let mut o = design::buttonhole_object(
                        cursor_mm,
                        edit.new_buttonhole_len,
                        edit.new_buttonhole_width,
                        edit.new_buttonhole_border,
                        edit.color,
                        edit.new_buttonhole_angle,
                    );
                    o.auto_lock = edit.new_auto_lock;
                    o.lock_len = edit.new_lock_len;
                    edit.objects.push(o);
                    edit.selected = vec![edit.objects.len() - 1];
                    dirty_local = true;
                }
                Tool::Stub(StubTool::Envelope) => {
                    edit.pending.push(cursor_mm);
                    if edit.pending.len() == 3 {
                        let start = edit.pending[0];
                        let end = edit.pending[1];
                        let path = quadratic(start, cursor_mm, end, 32);
                        let targets: Vec<usize> = edit
                            .selected
                            .iter()
                            .copied()
                            .filter(|&i| {
                                edit.objects
                                    .get(i)
                                    .map(|o| o.kind == ObjKind::Lettering && !o.locked)
                                    .unwrap_or(false)
                            })
                            .collect();
                        let fallback = hit_test(&edit.objects, start, viewer.scale).filter(|&i| {
                            edit.objects[i].kind == ObjKind::Lettering
                        });
                        let targets = if targets.is_empty() {
                            fallback.map(|i| vec![i]).unwrap_or_default()
                        } else {
                            targets
                        };
                        if targets.is_empty() {
                            notice_local = Some(
                                t("Envolvente: selecciona un objeto de lettering antes de dibujar la curva").into(),
                            );
                        } else {
                            edit.snapshot();
                            for i in targets {
                                edit.objects[i].envelope = path.clone();
                            }
                            edit.selected = vec![];
                            notice_local =
                                Some(t("Envolvente aplicada a la línea base del lettering").into());
                            dirty_local = true;
                        }
                        edit.pending.clear();
                    }
                }
                Tool::Stub(StubTool::Shaping) => {
                    if let Some(i) = hit_test(&edit.objects, cursor_mm, viewer.scale) {
                        edit.select_object(i);
                    } else {
                        edit.selected.clear();
                    }
                    edit.shape_origin = None;
                }
                Tool::Stub(StubTool::MirrorMerge) => {
                    if edit.selected.is_empty() {
                        if let Some(i) = hit_test(&edit.objects, cursor_mm, viewer.scale) {
                            edit.select_object(i);
                        }
                    }
                    if !edit.selected.is_empty() {
                        let horizontal = ui.input(|i| i.modifiers.alt);
                        let axis = if horizontal {
                            design::MirrorAxis::Horizontal
                        } else {
                            design::MirrorAxis::Vertical
                        };
                        let at = if horizontal { cursor_mm.1 } else { cursor_mm.0 };
                        let indices = edit.selected.clone();
                        edit.snapshot();
                        let res = design::mirror_merge(
                            &mut edit.objects,
                            &indices,
                            axis,
                            at,
                            0.75,
                        );
                        if res.created + res.merged > 0 {
                            edit.selected = res.selected;
                            dirty_local = true;
                            notice_local = Some(tf(
                                "Fusión por espejo ({}): {} copias, {} trazos unidos{}",
                                &[
                                    axis.label(),
                                    &format!("{}", res.created),
                                    &format!("{}", res.merged),
                                    &if res.skipped > 0 {
                                        tf(", {} omitidos", &[&format!("{}", res.skipped)])
                                    } else {
                                        String::new()
                                    },
                                ],
                            ));
                        } else {
                            edit.undo.pop();
                            notice_local =
                                Some(t("Fusión por espejo: nada que reflejar en la selección").into());
                        }
                    }
                }
                Tool::Stub(StubTool::KeepLastStitch) | Tool::Stub(StubTool::OmitLastStitch) => {
                    if let Some(i) = hit_test(&edit.objects, cursor_mm, viewer.scale) {
                        edit.selected = vec![i];
                        if !edit.objects[i].locked {
                            edit.snapshot();
                            let omit = matches!(edit.tool, Tool::Stub(StubTool::OmitLastStitch));
                            edit.objects[i].omit_last = omit;
                            dirty_local = true;
                        }
                    }
                }
                Tool::Stub(StubTool::Laydown) => {
                    if let Some(i) = hit_test(&edit.objects, cursor_mm, viewer.scale) {
                        edit.selected = vec![i];
                        if edit.objects[i].kind == ObjKind::Fill && !edit.objects[i].locked {
                            edit.snapshot();
                            let v = !edit.objects[i].laydown;
                            edit.objects[i].laydown = v;
                            dirty_local = true;
                        }
                    }
                }
                Tool::Run
                | Tool::TripleRun
                | Tool::Bean
                | Tool::Satin
                | Tool::Fringe
                | Tool::InputA
                | Tool::InputB
                | Tool::InputC
                | Tool::Fill
                | Tool::Polygon
                | Tool::Stub(StubTool::AddHole) => {
                    edit.pending.push(cursor_mm);
                }
                Tool::Stub(StubTool::RemoveHoles) => {
                    if let Some((oi, hi)) = hole_under(&edit.objects, cursor_mm) {
                        edit.snapshot();
                        if let Some(o) = edit.objects.get_mut(oi) {
                            o.holes.remove(hi);
                        }
                        edit.selected = vec![oi];
                        dirty_local = true;
                    } else if let Some(oi) = fill_under(&edit.objects, cursor_mm) {
                        edit.selected = vec![oi];
                    }
                }
                Tool::Stub(StubTool::FillHoles) => {
                    let target = fill_under(&edit.objects, cursor_mm).or_else(|| {
                        edit.selected.iter().copied().find(|&i| {
                            edit.objects
                                .get(i)
                                .map(|o| o.kind == ObjKind::Fill && !o.locked)
                                .unwrap_or(false)
                        })
                    });
                    if let Some(oi) = target {
                        if edit.objects[oi].holes.is_empty() {
                            edit.selected = vec![oi];
                        } else {
                            edit.snapshot();
                            edit.objects[oi].holes.clear();
                            edit.selected = vec![oi];
                            dirty_local = true;
                        }
                    }
                }
                Tool::Stub(k)
                    if matches!(
                        k,
                        StubTool::SimpleOffsets
                            | StubTool::OutlinesOffsets
                            | StubTool::OpenOffsets
                            | StubTool::AddBorder
                    ) =>
                {
                    if let Some(i) = hit_test(&edit.objects, cursor_mm, viewer.scale) {
                        if !make_offsets(edit, i, k).is_empty() {
                            dirty_local = true;
                        }
                    }
                }
                Tool::Stub(StubTool::StitchEdit) => {
                    if let Some(i) = stitch_under(design, cursor_mm, viewer.scale) {
                        edit.stitch_sel = Some(i);
                        edit.stitch_drag = Some(i);
                        edit.stitch_drag_moved = false;
                        edit.selected.clear();
                    } else {
                        edit.stitch_sel = None;
                        edit.stitch_drag = None;
                    }
                }
                Tool::Arc => {
                    edit.pending.push(cursor_mm);
                    if edit.pending.len() == 3 {
                        // fin: muestrear bézier cuadrática (inicio, curvatura, final)
                        let s = edit.pending[0];
                        let c = cursor_mm;
                        let e = edit.pending[1];
                        let pts = quadratic(s, c, e, 24);
                        edit.snapshot();
                        edit.objects.push(new_obj(edit, ObjKind::Run, pts));
                        edit.selected = vec![edit.objects.len() - 1];
                        edit.pending.clear();
                        dirty_local = true;
                    }
                }
                t if is_shape_tool(t) => {
                    // Dos clics: ancla + esquina opuesta
                    if let Some(start) = edit.drag_start.take() {
                        edit.snapshot();
                        edit.objects.push(shape_object(edit, start, cursor_mm));
                        edit.selected = vec![edit.objects.len() - 1];
                        edit.drag_cur = None;
                        dirty_local = true;
                    } else {
                        edit.drag_start = Some(cursor_mm);
                    }
                }
                Tool::SelectCurrent => {
                    if let Some(i) = hit_test(&edit.objects, cursor_mm, viewer.scale) {
                        edit.select_object(i);
                    } else {
                        edit.selected.clear();
                    }
                }
                Tool::PolygonSelect | Tool::PolylineSelect => {
                    edit.pending.push(cursor_mm);
                }
                Tool::StitchAngle => {
                    edit.drag_start = Some(cursor_mm);
                }
                _ => {}
            }
        }

        // Doble clic: finalizar digitalización poligonal
        if resp.double_clicked()
            && matches!(
                edit.tool,
                Tool::Run
                    | Tool::TripleRun
                    | Tool::Satin
                    | Tool::Fringe
                    | Tool::InputA
                    | Tool::Fill
                    | Tool::Polygon
                    | Tool::Stub(StubTool::AddHole)
                    | Tool::PolygonSelect
                    | Tool::PolylineSelect
            )
        {
            if finish_pending(edit) {
                dirty_local = true;
            }
        }

        // Reforma: doble clic sobre un tramo inserta un punto de control; en
        // modo Bézier, doble clic sobre un nodo lo suaviza o lo hace esquina.
        if resp.double_clicked() && edit.tool == Tool::Reforma {
            if let Some((oi, pi)) = point_under_cursor(edit, cursor_mm, viewer.scale) {
                if edit.view_bezier {
                    edit.snapshot();
                    let smooth = !edit.objects[oi].node_is_smooth(pi);
                    if smooth {
                        edit.objects[oi].smooth_node(pi);
                    } else {
                        edit.objects[oi].corner_node(pi);
                    }
                    edit.selected = vec![oi];
                    dirty_local = true;
                }
            } else if let Some((oi, idx, proj)) = segment_under_cursor(edit, cursor_mm, viewer.scale)
            {
                edit.snapshot();
                edit.objects[oi].insert_point(idx, proj);
                edit.selected = vec![oi];
                dirty_local = true;
            }
        }

        // Curva de texto: doble clic sobre un tramo añade un nodo.
        if resp.double_clicked() && edit.tool == Tool::Stub(StubTool::TextCurve) {
            if let Some((oi, seg)) = text_segment_under_cursor(edit, cursor_mm, viewer.scale) {
                edit.snapshot();
                if edit.objects[oi].insert_warp_node(seg) {
                    edit.selected = vec![oi];
                    dirty_local = true;
                }
            }
        }

        // Arrastre según herramienta
        if resp.dragged() {
            match edit.tool {
                Tool::Pan => viewer.pan += resp.drag_delta(),
                t if t == Tool::Zoom || is_shape_tool(t) => {
                    if edit.drag_start.is_none() {
                        edit.drag_start = Some(cursor_mm);
                    }
                    edit.drag_cur = Some(cursor_mm);
                }
                Tool::Select => {
                    if edit.moving {
                        let (dx, dy) = viewer.screen_delta_to_mm(resp.drag_delta());
                        for i in edit.selected.clone() {
                            if let Some(obj) = edit.objects.get_mut(i) {
                                obj.translate(dx, dy);
                            }
                        }
                        dirty_local = true;
                    } else if edit.drag_start.is_some() {
                        // Marco de selección en curso
                        edit.drag_cur = Some(cursor_mm);
                    }
                }
                Tool::Reforma => {
                    if let Some((oi, pi, out)) = edit.drag_handle {
                        let alt = ui.input(|i| i.modifiers.alt);
                        if let Some(obj) = edit.objects.get_mut(oi) {
                            if let (Some(p), Some(h)) =
                                (obj.points.get(pi).copied(), obj.handles.get_mut(pi))
                            {
                                let (node, other) = if out {
                                    (&mut h.1, &mut h.0)
                                } else {
                                    (&mut h.0, &mut h.1)
                                };
                                *node = cursor_mm;
                                // Tirador simétrico (curva suave); con Alt se
                                // mueve solo el lado elegido (pico).
                                if !alt {
                                    *other =
                                        (2.0 * p.0 - cursor_mm.0, 2.0 * p.1 - cursor_mm.1);
                                }
                                dirty_local = true;
                            }
                        }
                    } else if let Some((oi, pi)) = edit.reforma_point {
                        if let Some(obj) = edit.objects.get_mut(oi) {
                            if let Some(p) = obj.points.get(pi).copied() {
                                let (dx, dy) = (cursor_mm.0 - p.0, cursor_mm.1 - p.1);
                                obj.points[pi] = cursor_mm;
                                if let Some(h) = obj.handles.get_mut(pi) {
                                    h.0 = (h.0 .0 + dx, h.0 .1 + dy);
                                    h.1 = (h.1 .0 + dx, h.1 .1 + dy);
                                }
                                dirty_local = true;
                            }
                        }
                    }
                }
                Tool::Stub(StubTool::TextCurve) => {
                    if let Some((oi, ni, out)) = edit.text_handle {
                        let alt = ui.input(|i| i.modifiers.alt);
                        if let Some(obj) = edit.objects.get_mut(oi) {
                            if let Some(n) = obj.env_nodes.get_mut(ni) {
                                if out {
                                    n.h_out = cursor_mm;
                                    if !alt {
                                        n.h_in = (2.0 * n.p.0 - cursor_mm.0, 2.0 * n.p.1 - cursor_mm.1);
                                    }
                                } else {
                                    n.h_in = cursor_mm;
                                    if !alt {
                                        n.h_out = (2.0 * n.p.0 - cursor_mm.0, 2.0 * n.p.1 - cursor_mm.1);
                                    }
                                }
                                obj.refresh_envelope();
                                dirty_local = true;
                            }
                        }
                    } else if let Some((oi, ni)) = edit.text_node {
                        if let Some(obj) = edit.objects.get_mut(oi) {
                            if let Some(n) = obj.env_nodes.get_mut(ni) {
                                let (dx, dy) = (cursor_mm.0 - n.p.0, cursor_mm.1 - n.p.1);
                                n.p = cursor_mm;
                                n.h_in = (n.h_in.0 + dx, n.h_in.1 + dy);
                                n.h_out = (n.h_out.0 + dx, n.h_out.1 + dy);
                                obj.refresh_envelope();
                                dirty_local = true;
                            }
                        }
                    }
                }
                Tool::FreehandSelect | Tool::FreehandOpen | Tool::FreehandClosed => {
                    if let Some(&last) = edit.freehand.last() {
                        if (cursor_mm.0 - last.0).hypot(cursor_mm.1 - last.1) > 0.35 {
                            edit.freehand.push(cursor_mm);
                        }
                    } else {
                        edit.freehand.push(cursor_mm);
                    }
                }
                Tool::Stub(StubTool::Shaping) => {
                    if !edit.selected.is_empty() {
                        let prev = edit.shape_origin.unwrap_or(cursor_mm);
                        let (dx, dy) = (cursor_mm.0 - prev.0, cursor_mm.1 - prev.1);
                        if dx.hypot(dy) > 0.01 {
                            if edit.shape_origin.is_none() {
                                edit.snapshot();
                            }
                            for i in edit.selected.clone() {
                                if let Some(o) = edit.objects.get_mut(i) {
                                    if !o.locked {
                                        design::shape_drag(
                                            o,
                                            cursor_mm,
                                            (dx, dy),
                                            edit.shape_radius,
                                        );
                                    }
                                }
                            }
                            edit.shape_origin = Some(cursor_mm);
                            dirty_local = true;
                        }
                    }
                }
                Tool::Stub(StubTool::StitchEdit) => {
                    if let Some(i) = edit.stitch_drag {
                        if !edit.stitch_drag_moved {
                            // Primera vez que se mueve: guardar el estado previo.
                            edit.stitch_drag_moved = true;
                            stitch_actions.push(StitchAction::BeginDrag(i));
                        }
                        stitch_actions.push(StitchAction::Move(i, cursor_mm.0, cursor_mm.1));
                    }
                }
                Tool::StitchAngle => {
                    edit.drag_cur = Some(cursor_mm);
                }
                _ => {}
            }
        }
        if resp.drag_stopped() {
            match edit.tool {
                Tool::Zoom => {
                    if let Some(start) = edit.drag_start.take() {
                        let a = viewer.to_screen(rect, start.0, start.1);
                        let b = viewer.to_screen(rect, cursor_mm.0, cursor_mm.1);
                        let rr = Rect::from_two_pos(a.min(b), a.max(b));
                        if rr.width() > 8.0 && rr.height() > 8.0 {
                            viewer.zoom_to_rect(rect, rr);
                        }
                    }
                    edit.drag_cur = None;
                }
                t if is_shape_tool(t) => {
                    if let Some(start) = edit.drag_start.take() {
                        // Solo crea si hubo arrastre real; si no, es el ancla del modo 2 clics
                        if edit.drag_cur.is_some() {
                            edit.objects.push(shape_object(edit, start, cursor_mm));
                            edit.selected = vec![edit.objects.len() - 1];
                            dirty_local = true;
                        } else {
                            edit.drag_start = Some(start);
                        }
                    }
                    edit.drag_cur = None;
                }
                Tool::Select => {
                    if !edit.moving {
                        // Fin del marco: seleccionar todos los objetos que tocan
                        if let (Some(a), Some(b)) = (edit.drag_start.take(), edit.drag_cur.take()) {
                            let m = (a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1));
                            edit.selected = (0..edit.objects.len())
                                .filter(|&i| {
                                    object_bbox(&edit.objects[i])
                                        .map(|bb| bbox_intersects(m, bb))
                                        .unwrap_or(false)
                                })
                                .collect();
                        }
                    }
                    edit.moving = false;
                    edit.drag_start = None;
                    edit.drag_cur = None;
                }
                Tool::Reforma => {
                    edit.reforma_point = None;
                    edit.drag_handle = None;
                }
                Tool::Stub(StubTool::TextCurve) => {
                    edit.text_node = None;
                    edit.text_handle = None;
                }
                Tool::FreehandSelect => {
                    if edit.freehand.len() >= 3 {
                        let mut poly = edit.freehand.clone();
                        poly.push(poly[0]);
                        select_inside_polygon(edit, &poly);
                    }
                    edit.freehand.clear();
                }
                Tool::FreehandOpen => {
                    if edit.freehand.len() >= 2 {
                        let pts = edit.freehand.clone();
                        edit.snapshot();
                        edit.objects.push(new_obj(edit, ObjKind::Run, pts));
                        edit.selected = vec![edit.objects.len() - 1];
                        dirty_local = true;
                    }
                    edit.freehand.clear();
                }
                Tool::FreehandClosed => {
                    if edit.freehand.len() >= 3 {
                        let mut pts = edit.freehand.clone();
                        pts.push(pts[0]);
                        edit.snapshot();
                        edit.objects.push(new_obj(edit, ObjKind::Fill, pts));
                        edit.selected = vec![edit.objects.len() - 1];
                        dirty_local = true;
                    }
                    edit.freehand.clear();
                }
                Tool::Stub(StubTool::Shaping) => {
                    edit.shape_origin = None;
                }
                Tool::Stub(StubTool::StitchEdit) => {
                    if edit.stitch_drag.take().is_some() {
                        edit.stitch_drag_moved = false;
                        stitch_actions.push(StitchAction::EndDrag);
                    }
                }
                Tool::StitchAngle => {
                    if let (Some(a), Some(b)) = (edit.drag_start.take(), edit.drag_cur.take()) {
                        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                        if dx.hypot(dy) > 0.5 {
                            let ang = dy.atan2(dx).to_degrees().rem_euclid(360.0);
                            edit.snapshot();
                            for i in edit.selected.clone() {
                                if let Some(o) = edit.objects.get_mut(i) {
                                    o.angle = ang;
                                }
                            }
                            dirty_local = true;
                        }
                    }
                }
                _ => {
                    edit.moving = false;
                }
            }
        }

        // Teclado
        ui.input(|i| {
            if i.key_pressed(egui::Key::Enter) && finish_pending(edit) {
                dirty_local = true;
            }
            if i.key_pressed(egui::Key::Escape) {
                edit.pending.clear();
                edit.selected.clear();
                edit.drag_start = None;
                edit.drag_cur = None;
                edit.reforma_point = None;
                edit.drag_handle = None;
                edit.freehand.clear();
                edit.stitch_sel = None;
                edit.stitch_drag = None;
                edit.stitch_drag_moved = false;
            }
            if i.key_pressed(egui::Key::Backspace) && !edit.pending.is_empty() {
                edit.pending.pop();
            }
            if i.key_pressed(egui::Key::Delete) {
                if matches!(edit.tool, Tool::Stub(StubTool::StitchEdit)) {
                    if let Some(idx) = edit.stitch_sel {
                        stitch_actions.push(StitchAction::Delete(idx));
                        edit.stitch_sel = None;
                        edit.stitch_drag = None;
                        edit.stitch_drag_moved = false;
                    }
                } else if !edit.selected.is_empty() && edit.delete_selection() {
                    dirty_local = true;
                }
            }
            // Atajos de Editar: deshacer, rehacer, copiar, pegar, seleccionar todo
            if i.modifiers.ctrl {
                let stitch_mode = matches!(edit.tool, Tool::Stub(StubTool::StitchEdit));
                if i.key_pressed(egui::Key::Z) {
                    if stitch_mode {
                        if !edit.stitch_undo.is_empty() {
                            stitch_actions.push(StitchAction::Undo);
                        }
                    } else if edit.undo() {
                        dirty_local = true;
                    }
                }
                if i.key_pressed(egui::Key::Y) {
                    if stitch_mode {
                        if !edit.stitch_redo.is_empty() {
                            stitch_actions.push(StitchAction::Redo);
                        }
                    } else if edit.redo() {
                        dirty_local = true;
                    }
                }
                if i.key_pressed(egui::Key::C) {
                    edit.copy_selection();
                }
                if i.key_pressed(egui::Key::V) && edit.paste() {
                    dirty_local = true;
                }
                if i.key_pressed(egui::Key::A) {
                    edit.select_all();
                }
            }
        });

        // ── Previsualizaciones de edición ───────────────────────────
        // Objetos seleccionados: caja violeta
        for i in &edit.selected {
            if let Some(obj) = edit.objects.get(*i) {
                if let Some(bb) = object_bbox(obj) {
                    let a = viewer.to_screen(rect, bb.0.0, bb.0.1);
                    let b = viewer.to_screen(rect, bb.1.0, bb.1.1);
                    let rr = Rect::from_two_pos(a.min(b), a.max(b)).expand(4.0);
                    painter.rect_stroke(rr, 0.0, Stroke::new(1.2_f32, Color32::from_rgb(0xB0, 0x00, 0xB0)));
                }
            }
        }
        // Edición de puntada: puntos de aguja y puntada seleccionada.
        if edit.tool == Tool::Stub(StubTool::StitchEdit) {
            if let Some(d) = design {
                let max_points = 30_000usize;
                for (i, st) in d.stitches.iter().enumerate().take(max_points) {
                    if st.jump {
                        continue;
                    }
                    let cur = viewer.to_screen(rect, st.x, st.y);
                    if !rect.contains(cur) {
                        continue;
                    }
                    if edit.stitch_sel == Some(i) {
                        painter.circle_filled(cur, 5.0, Color32::from_rgb(0xFF, 0xC1, 0x07));
                        painter.circle_stroke(cur, 5.0, Stroke::new(1.5_f32, Color32::BLACK));
                    } else {
                        painter.circle_filled(
                            cur,
                            2.0,
                            Color32::from_rgba_unmultiplied(0x20, 0x20, 0x20, 190),
                        );
                    }
                }
                if let Some(i) = edit.stitch_sel {
                    if let Some(st) = d.stitches.get(i) {
                        let cur = viewer.to_screen(rect, st.x, st.y);
                        painter.text(
                            cur + Vec2::new(7.0, -7.0),
                            egui::Align2::LEFT_BOTTOM,
                            format!(
                                "#{}  {:.1}, {:.1} mm{}",
                                i + 1,
                                st.x,
                                st.y,
                                if st.jump { format!("  {}", t("(salto)")) } else { String::new() }
                            ),
                            FontId::proportional(10.0),
                            Color32::from_rgb(0x20, 0x20, 0x20),
                        );
                    }
                }
            }
        }
        // Reforma: puntos de control de los objetos seleccionados
        if edit.tool == Tool::Reforma {
            let tol = 7.0 / viewer.scale.max(0.2);
            for &oi in &edit.selected {
                if let Some(obj) = edit.objects.get(oi) {
                    for (pi, q) in obj.points.iter().enumerate() {
                        let sp = viewer.to_screen(rect, q.0, q.1);
                        let hot = (cursor_mm.0 - q.0).powi(2) + (cursor_mm.1 - q.1).powi(2)
                            <= tol * tol;
                        let active = edit.reforma_point == Some((oi, pi));
                        let size = if hot || active { 7.0 } else { 5.0 };
                        let r = Rect::from_center_size(sp, Vec2::splat(size));
                        let blue = Color32::from_rgb(0x00, 0x66, 0xB3);
                        painter.rect_filled(
                            r,
                            1.0,
                            if hot || active { blue } else { Color32::WHITE },
                        );
                        painter.rect_stroke(r, 1.0, Stroke::new(1.0_f32, blue));
                    }
                }
            }
        }
        // Curva de texto: ruta, nodos y tiradores de la selección.
        if edit.tool == Tool::Stub(StubTool::TextCurve) {
            let tol = 7.0 / viewer.scale.max(0.2);
            let node_color = Color32::from_rgb(0x00, 0x66, 0xB3);
            let handle_color = Color32::from_rgb(0xB0, 0x80, 0x20);
            for &oi in &edit.selected {
                let Some(obj) = edit.objects.get(oi) else {
                    continue;
                };
                if obj.kind != ObjKind::Lettering {
                    continue;
                }
                if let Some(path) = obj.text_path() {
                    let pts: Vec<Pos2> = path
                        .iter()
                        .map(|(x, y)| viewer.to_screen(rect, *x, *y))
                        .collect();
                    if pts.len() >= 2 {
                        painter.add(egui::Shape::line(
                            pts,
                            Stroke::new(1.4_f32, Color32::from_rgb(0xE0, 0x8A, 0x00)),
                        ));
                    }
                }
                for (ni, n) in obj.env_nodes.iter().enumerate() {
                    let sn = viewer.to_screen(rect, n.p.0, n.p.1);
                    for (out, q) in [(false, n.h_in), (true, n.h_out)] {
                        if (q.0 - n.p.0).hypot(q.1 - n.p.1) <= 0.01 {
                            continue;
                        }
                        let sq = viewer.to_screen(rect, q.0, q.1);
                        let hot = (cursor_mm.0 - q.0).powi(2) + (cursor_mm.1 - q.1).powi(2)
                            <= tol * tol;
                        let active = edit.text_handle == Some((oi, ni, out));
                        painter.line_segment(
                            [sn, sq],
                            Stroke::new(1.0_f32, handle_color),
                        );
                        let rad = if hot || active { 5.0 } else { 3.5 };
                        painter.circle_filled(
                            sq,
                            rad,
                            if hot || active {
                                node_color
                            } else {
                                Color32::WHITE
                            },
                        );
                        painter.circle_stroke(sq, rad, Stroke::new(1.0_f32, node_color));
                    }
                    let hot = (cursor_mm.0 - n.p.0).powi(2) + (cursor_mm.1 - n.p.1).powi(2)
                        <= tol * tol;
                    let active = edit.text_node == Some((oi, ni));
                    let side = if hot || active { 8.0 } else { 6.0 };
                    let nr = Rect::from_center_size(sn, Vec2::splat(side));
                    painter.rect_filled(
                        nr,
                        1.0,
                        if hot || active {
                            node_color
                        } else {
                            Color32::WHITE
                        },
                    );
                    painter.rect_stroke(nr, 1.0, Stroke::new(1.0_f32, node_color));
                }
            }
        }
        // Trazo libre en curso (selección libre o forma a mano alzada)
        if !edit.freehand.is_empty() {
            let pts: Vec<Pos2> = edit
                .freehand
                .iter()
                .map(|p| viewer.to_screen(rect, p.0, p.1))
                .collect();
            let col = if edit.tool == Tool::FreehandSelect {
                Color32::from_rgb(0x00, 0x66, 0xB3)
            } else {
                red
            };
            for w in pts.windows(2) {
                painter.line_segment([w[0], w[1]], Stroke::new(2.0_f32, col));
            }
            if edit.tool == Tool::FreehandSelect {
                if let (Some(last), Some(hover)) = (pts.last(), resp.hover_pos()) {
                    draw_dashed(&painter, *last, hover, 6.0, Stroke::new(1.2_f32, col));
                }
            }
        }
        // Nodos / ángulos / entrada-salida de los objetos seleccionados
        if edit.view_nodes || edit.view_bezier {
            for &oi in &edit.selected {
                if let Some(obj) = edit.objects.get(oi) {
                    for p in &obj.points {
                        let sp = viewer.to_screen(rect, p.0, p.1);
                        let r = Rect::from_center_size(sp, Vec2::splat(4.0));
                        painter.rect_filled(r, 1.0, Color32::WHITE);
                        painter.rect_stroke(r, 1.0, Stroke::new(1.0_f32, Color32::from_rgb(0x00, 0x66, 0xB3)));
                    }
                    for hole in &obj.holes {
                        for p in hole {
                            let sp = viewer.to_screen(rect, p.0, p.1);
                            let r = Rect::from_center_size(sp, Vec2::splat(4.0));
                            painter.rect_filled(r, 1.0, Color32::from_rgb(0xCC, 0xE0, 0xF5));
                            painter.rect_stroke(r, 1.0, Stroke::new(1.0_f32, Color32::from_rgb(0x00, 0x66, 0xB3)));
                        }
                    }
                    // Tiradores Bézier: línea desde el nodo y bolita en la punta.
                    if edit.view_bezier && obj.handles.len() == obj.points.len() {
                        let accent = Color32::from_rgb(0x00, 0x99, 0xCC);
                        for (pi, h) in obj.handles.iter().enumerate() {
                            let node = obj.points[pi];
                            for q in [h.0, h.1] {
                                if (q.0 - node.0).hypot(q.1 - node.1) <= 0.01 {
                                    continue;
                                }
                                let a = viewer.to_screen(rect, node.0, node.1);
                                let b = viewer.to_screen(rect, q.0, q.1);
                                painter.line_segment([a, b], Stroke::new(1.0_f32, accent));
                                painter.circle_filled(b, 3.5, Color32::WHITE);
                                painter.circle_stroke(b, 3.5, Stroke::new(1.5_f32, accent));
                            }
                        }
                    }
                }
            }
        }
        if edit.view_stitch_angles {
            for &oi in &edit.selected {
                if let Some(obj) = edit.objects.get(oi) {
                    if obj.kind == ObjKind::Fill {
                        if let Some(bb) = object_bbox(obj) {
                            let c = (
                                (bb.0 .0 + bb.1 .0) * 0.5,
                                (bb.0 .1 + bb.1 .1) * 0.5,
                            );
                            let len = ((bb.1 .0 - bb.0 .0).abs().min((bb.1 .1 - bb.0 .1).abs())
                                * 0.4)
                                .max(3.0);
                            let a = obj.angle.to_radians();
                            let p1 = viewer.to_screen(
                                rect,
                                c.0 - a.cos() * len,
                                c.1 - a.sin() * len,
                            );
                            let p2 = viewer.to_screen(
                                rect,
                                c.0 + a.cos() * len,
                                c.1 + a.sin() * len,
                            );
                            painter.line_segment(
                                [p1, p2],
                                Stroke::new(1.5_f32, Color32::from_rgb(0x00, 0x99, 0x33)),
                            );
                        }
                    }
                }
            }
        }
        if edit.view_entry_exit {
            for &oi in &edit.selected {
                if let Some(obj) = edit.objects.get(oi) {
                    if let Some((x, y)) = obj.points.first() {
                        let p = viewer.to_screen(rect, *x, *y);
                        painter.circle_filled(p, 4.0, Color32::from_rgb(0x00, 0x99, 0x33));
                    }
                    if let Some((x, y)) = obj.points.last() {
                        let p = viewer.to_screen(rect, *x, *y);
                        painter.line_segment(
                            [Pos2::new(p.x - 4.0, p.y - 4.0), Pos2::new(p.x + 4.0, p.y + 4.0)],
                            Stroke::new(1.5_f32, red),
                        );
                        painter.line_segment(
                            [Pos2::new(p.x - 4.0, p.y + 4.0), Pos2::new(p.x + 4.0, p.y - 4.0)],
                            Stroke::new(1.5_f32, red),
                        );
                    }
                }
            }
        }
        // Orden de costura: número en la entrada, flecha con el sentido y
        // conector discontinuo desde el final del objeto anterior.
        if edit.view_stitch_order {
            let order_col = Color32::from_rgb(0x00, 0x66, 0xB3);
            let sel_col = Color32::from_rgb(0xE8, 0xA2, 0x3B);
            let jump_col = Color32::from_rgb(0xE8, 0x62, 0x5B);
            let mut prev_end: Option<(f32, f32)> = None;
            for (oi, obj) in edit.objects.iter().enumerate() {
                let (start, end) = object_endpoints(obj);
                let sp = viewer.to_screen(rect, start.0, start.1);
                let ep = viewer.to_screen(rect, end.0, end.1);
                if let Some(pe) = prev_end {
                    let pp = viewer.to_screen(rect, pe.0, pe.1);
                    if (pp - sp).length() > 3.0 {
                        draw_dashed(&painter, pp, sp, 5.0, Stroke::new(1.2_f32, jump_col));
                        let d = (pe.0 - start.0).hypot(pe.1 - start.1);
                        if d >= 12.0 {
                            painter.text(
                                pp.lerp(sp, 0.5),
                                egui::Align2::CENTER_CENTER,
                                format!("{d:.0} mm"),
                                egui::FontId::proportional(9.0),
                                jump_col,
                            );
                        }
                    }
                }
                // Dirección: hacia el punto más alejado del inicio.
                let mut target = start;
                let mut best = 0.0_f32;
                for p in &obj.points {
                    let d = (p.0 - start.0).hypot(p.1 - start.1);
                    if d > best {
                        best = d;
                        target = *p;
                    }
                }
                let tp = viewer.to_screen(rect, target.0, target.1);
                let dir = (tp - sp).normalized();
                if dir.is_finite() && best > 0.05 {
                    let a = sp + dir * 9.0;
                    let b = sp + dir * 27.0;
                    painter.line_segment([a, b], Stroke::new(1.8_f32, order_col));
                    let left = dir.rot90() * 5.0;
                    painter.line_segment(
                        [b, b - dir * 7.0 + left],
                        Stroke::new(1.8_f32, order_col),
                    );
                    painter.line_segment(
                        [b, b - dir * 7.0 - left],
                        Stroke::new(1.8_f32, order_col),
                    );
                }
                let selected = edit.selected.contains(&oi);
                let badge = sp;
                painter.circle_filled(
                    badge,
                    8.5,
                    if selected { sel_col } else { order_col },
                );
                painter.circle_stroke(badge, 8.5, Stroke::new(1.0_f32, Color32::WHITE));
                painter.text(
                    badge,
                    egui::Align2::CENTER_CENTER,
                    format!("{}", oi + 1),
                    egui::FontId::monospace(10.0),
                    if selected {
                        Color32::from_rgb(0x23, 0x2E, 0x57)
                    } else {
                        Color32::WHITE
                    },
                );
                painter.circle_stroke(ep, 4.0, Stroke::new(1.2_f32, order_col));
                prev_end = Some(end);
            }
        }
        // Puntos pendientes + línea elástica
        if !edit.pending.is_empty() {
            let pts: Vec<Pos2> = edit
                .pending
                .iter()
                .map(|p| viewer.to_screen(rect, p.0, p.1))
                .collect();
            for w in pts.windows(2) {
                painter.line_segment([w[0], w[1]], Stroke::new(2.0_f32, red));
            }
            if let Some(cursor) = resp.hover_pos() {
                if let Some(last) = pts.last() {
                    draw_dashed(&painter, *last, cursor, 8.0, Stroke::new(1.5_f32, red));
                }
            }
            for p in &pts {
                painter.circle_filled(*p, 3.0, Color32::WHITE);
                painter.circle_filled(*p, 2.0, red);
            }
        }
        // Previsualización de arco y de envolvente (2 puntos marcados,
        // curvatura al cursor)
        if matches!(edit.tool, Tool::Arc | Tool::Stub(StubTool::Envelope))
            && edit.pending.len() == 2
        {
            let s = edit.pending[0];
            let e = edit.pending[1];
            let pts = quadratic(s, cursor_mm, e, 24);
            for w in pts.windows(2) {
                let a = viewer.to_screen(rect, w[0].0, w[0].1);
                let b = viewer.to_screen(rect, w[1].0, w[1].1);
                painter.line_segment([a, b], Stroke::new(2.0_f32, Color32::from_rgb(0x00, 0x66, 0xB3)));
            }
        }
        // Conformado: círculo del pincel bajo el cursor.
        if edit.tool == Tool::Stub(StubTool::Shaping) {
            if let Some(cursor) = resp.hover_pos() {
                let r = (edit.shape_radius * viewer.scale).max(4.0);
                painter.circle_stroke(
                    cursor,
                    r,
                    Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(0x00, 0x66, 0xB3, 190)),
                );
                painter.circle_stroke(
                    cursor,
                    r * 0.5,
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(0x00, 0x66, 0xB3, 110)),
                );
            }
        }
        // Fusión por espejo: eje vertical (o horizontal con Alt) bajo el cursor.
        if edit.tool == Tool::Stub(StubTool::MirrorMerge) {
            if let Some(cursor) = resp.hover_pos() {
                let horizontal = ui.input(|i| i.modifiers.alt);
                let stroke = Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(0xB3, 0x33, 0x00, 190));
                if horizontal {
                    draw_dashed(
                        &painter,
                        Pos2::new(rect.min.x, cursor.y),
                        Pos2::new(rect.max.x, cursor.y),
                        9.0,
                        stroke,
                    );
                } else {
                    draw_dashed(
                        &painter,
                        Pos2::new(cursor.x, rect.min.y),
                        Pos2::new(cursor.x, rect.max.y),
                        9.0,
                        stroke,
                    );
                }
            }
        }
        // Marco de selección (marquee)
        if edit.tool == Tool::Select {
            if let (Some(a), Some(b)) = (edit.drag_start, edit.drag_cur) {
                let sa = viewer.to_screen(rect, a.0, a.1);
                let sb = viewer.to_screen(rect, b.0, b.1);
                let rr = Rect::from_two_pos(sa.min(sb), sa.max(sb));
                painter.rect_filled(rr, 0.0, Color32::from_rgba_unmultiplied(0x00, 0x66, 0xB3, 30));
                draw_dashed(
                    &painter,
                    rr.min,
                    Pos2::new(rr.max.x, rr.min.y),
                    6.0,
                    Stroke::new(1.0_f32, Color32::from_rgb(0x00, 0x66, 0xB3)),
                );
                draw_dashed(
                    &painter,
                    Pos2::new(rr.max.x, rr.min.y),
                    rr.max,
                    6.0,
                    Stroke::new(1.0_f32, Color32::from_rgb(0x00, 0x66, 0xB3)),
                );
                draw_dashed(
                    &painter,
                    rr.max,
                    Pos2::new(rr.min.x, rr.max.y),
                    6.0,
                    Stroke::new(1.0_f32, Color32::from_rgb(0x00, 0x66, 0xB3)),
                );
                draw_dashed(
                    &painter,
                    Pos2::new(rr.min.x, rr.max.y),
                    rr.min,
                    6.0,
                    Stroke::new(1.0_f32, Color32::from_rgb(0x00, 0x66, 0xB3)),
                );
            }
        }
        // Previsualización de zoom (rectángulo azul translúcido)
        if edit.tool == Tool::Zoom {
            if let (Some(a), Some(b)) = (edit.drag_start, edit.drag_cur) {
                let sa = viewer.to_screen(rect, a.0, a.1);
                let sb = viewer.to_screen(rect, b.0, b.1);
                let rr = Rect::from_two_pos(sa.min(sb), sa.max(sb));
                painter.rect_filled(rr, 0.0, Color32::from_rgba_unmultiplied(0x00, 0x66, 0xB3, 40));
                painter.rect_stroke(rr, 0.0, Stroke::new(1.0_f32, Color32::from_rgb(0x00, 0x66, 0xB3)));
            }
        }
        // Previsualización de forma (silueta real, cerrada) con su tamaño.
        if is_shape_tool(edit.tool) {
            if let Some(start) = edit.drag_start {
                let shape_pts = shape_preview_points(edit, start, cursor_mm);
                let pts: Vec<Pos2> = shape_pts
                    .iter()
                    .map(|p| viewer.to_screen(rect, p.0, p.1))
                    .collect();
                for w in pts.windows(2) {
                    painter.line_segment(
                        [w[0], w[1]],
                        Stroke::new(1.5_f32, Color32::from_rgb(0x00, 0x66, 0xB3)),
                    );
                }
                if let Some(first) = shape_pts.first() {
                    let (mut lo, mut hi) = (*first, *first);
                    for p in &shape_pts {
                        lo.0 = lo.0.min(p.0);
                        lo.1 = lo.1.min(p.1);
                        hi.0 = hi.0.max(p.0);
                        hi.1 = hi.1.max(p.1);
                    }
                    let a = viewer.to_screen(rect, lo.0, hi.1);
                    let b = viewer.to_screen(rect, hi.0, lo.1);
                    let sb = Rect::from_two_pos(a, b);
                    draw_dimension_badge(
                        &painter,
                        rect,
                        Pos2::new(sb.right(), sb.top()),
                        &format!("{:.1} × {:.1} mm", hi.0 - lo.0, hi.1 - lo.1),
                    );
                }
            }
        }
    }
    dirty |= dirty_local;

    // Reglas superior e izquierda (paso adaptativo según zoom y unidades)
    if viewer.show_rulers {
    let ruler_bg = Color32::from_rgb(0xEF, 0xEF, 0xEF);
    let tick = Color32::from_rgb(0x60, 0x60, 0x60);
    let top = Rect::from_min_size(rect.min, Vec2::new(rect.width(), 18.0));
    painter.rect_filled(top, 0.0, ruler_bg);
    let left = Rect::from_min_size(rect.min, Vec2::new(30.0, rect.height()));
    painter.rect_filled(left, 0.0, ruler_bg);

    let units = viewer.units;
    let px_per_unit = viewer.scale * units.mm_per_unit();
    // Paso mínimo para que las etiquetas no se solapen (~60 px).
    let step = [0.5f32, 1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0, 500.0]
        .into_iter()
        .find(|s| s * px_per_unit >= 60.0)
        .unwrap_or(500.0);

    // Regla superior
    let ux0 = units.from_mm(mm_tl.0);
    let ux1 = units.from_mm(mm_br.0);
    for n in (ux0 / step).floor() as i32..=(ux1 / step).ceil() as i32 {
        let uv = n as f32 * step;
        let mm = units.to_mm(uv);
        let p = viewer.to_screen(rect, mm, 0.0);
        if p.x < top.left() + 30.0 || p.x > top.right() {
            continue;
        }
        painter.line_segment(
            [Pos2::new(p.x, top.bottom() - 6.0), Pos2::new(p.x, top.bottom())],
            Stroke::new(1.0_f32, tick),
        );
        painter.text(
            Pos2::new(p.x + 2.0, top.center().y),
            egui::Align2::LEFT_TOP,
            units.ruler_label(uv),
            FontId::proportional(9.0),
            tick,
        );
        // Marcas menores intermedias.
        for k in 1..5 {
            let mm2 = units.to_mm(uv + k as f32 * step / 5.0);
            let p2 = viewer.to_screen(rect, mm2, 0.0);
            if p2.x > top.left() + 30.0 && p2.x < top.right() {
                painter.line_segment(
                    [Pos2::new(p2.x, top.bottom() - 3.0), Pos2::new(p2.x, top.bottom())],
                    Stroke::new(1.0_f32, Color32::from_rgb(0xA0, 0xA0, 0xA0)),
                );
            }
        }
    }

    // Regla izquierda
    let uy0 = units.from_mm(mm_br.1);
    let uy1 = units.from_mm(mm_tl.1);
    for n in (uy0 / step).floor() as i32..=(uy1 / step).ceil() as i32 {
        let uv = n as f32 * step;
        let mm = units.to_mm(uv);
        let p = viewer.to_screen(rect, 0.0, mm);
        if p.y < left.top() + 18.0 || p.y > left.bottom() {
            continue;
        }
        painter.line_segment(
            [Pos2::new(left.right() - 6.0, p.y), Pos2::new(left.right(), p.y)],
            Stroke::new(1.0_f32, tick),
        );
        painter.text(
            Pos2::new(left.left() + 2.0, p.y - 10.0),
            egui::Align2::LEFT_CENTER,
            units.ruler_label(uv),
            FontId::proportional(9.0),
            tick,
        );
        for k in 1..5 {
            let mm2 = units.to_mm(uv + k as f32 * step / 5.0);
            let p2 = viewer.to_screen(rect, 0.0, mm2);
            if p2.y > left.top() + 18.0 && p2.y < left.bottom() {
                painter.line_segment(
                    [Pos2::new(left.right() - 3.0, p2.y), Pos2::new(left.right(), p2.y)],
                    Stroke::new(1.0_f32, Color32::from_rgb(0xA0, 0xA0, 0xA0)),
                );
            }
        }
    }
    }

    // Clic derecho: finalizar digitalización, alejar con la lupa o recentrar
    if resp.secondary_clicked() {
        let mut consumed = false;
        if let Some(edit) = edit.as_deref_mut() {
            // Reforma: clic derecho sobre un punto de control lo borra.
            if edit.tool == Tool::Reforma {
                if let Some(pos) = resp.interact_pointer_pos() {
                    let pm = viewer.to_mm(rect, pos);
                    if let Some((oi, pi)) = point_under_cursor(edit, pm, viewer.scale) {
                        let min = if is_closed_kind(edit.objects[oi].kind) {
                            3
                        } else {
                            2
                        };
                        if edit.objects[oi].points.len() > min {
                            edit.snapshot();
                            edit.objects[oi].remove_point(pi);
                            edit.selected = vec![oi];
                            edit.reforma_point = None;
                            edit.drag_handle = None;
                            dirty = true;
                            consumed = true;
                        }
                    }
                }
            }
            // Curva de texto: clic derecho sobre un nodo lo borra.
            if edit.tool == Tool::Stub(StubTool::TextCurve) {
                if let Some(pos) = resp.interact_pointer_pos() {
                    let pm = viewer.to_mm(rect, pos);
                    if let Some((oi, ni)) = text_node_under_cursor(edit, pm, viewer.scale) {
                        if edit.objects[oi].env_nodes.len() > 2 {
                            edit.snapshot();
                            edit.objects[oi].remove_warp_node(ni);
                            edit.selected = vec![oi];
                            edit.text_node = None;
                            edit.text_handle = None;
                            dirty = true;
                            consumed = true;
                        }
                    }
                }
            }
            if edit.tool == Tool::Stub(StubTool::StitchEdit) {
                edit.stitch_sel = None;
                edit.stitch_drag = None;
                consumed = true;
            }
            if !consumed {
                if !edit.pending.is_empty() {
                    if finish_pending(edit) {
                        dirty = true;
                    }
                    consumed = true;
                } else if edit.tool == Tool::Zoom {
                    let pos = resp.hover_pos().unwrap_or(rect.center());
                    viewer.zoom_at(rect, pos, 1.0 / 1.25);
                    consumed = true;
                }
            }
        }
        if !consumed {
            viewer.reset();
        }
    }

    CanvasOutcome {
        objects_changed: dirty,
        stitch_actions,
        notice: notice_local,
    }
}

/// Bézier cuadrática muestreada.
fn quadratic(s: (f32, f32), c: (f32, f32), e: (f32, f32), n: usize) -> Vec<(f32, f32)> {
    (0..=n)
        .map(|k| {
            let t = k as f32 / n as f32;
            let inv = 1.0 - t;
            (
                inv * inv * s.0 + 2.0 * inv * t * c.0 + t * t * e.0,
                inv * inv * s.1 + 2.0 * inv * t * c.1 + t * t * e.1,
            )
        })
        .collect()
}

/// Finaliza la digitalización pendiente según la herramienta activa.
fn finish_pending(edit: &mut EditState) -> bool {
    let mut pts = edit.pending.clone();
    // Elimina un último punto duplicado (típico al terminar con doble clic)
    if pts.len() >= 2 {
        let l = pts.len();
        if (pts[l - 1].0 - pts[l - 2].0).hypot(pts[l - 1].1 - pts[l - 2].1) < 0.05 {
            pts.pop();
        }
    }
    // ¿Se va a crear un objeto? Snapshot para deshacer antes de mutar
    let will_create = match edit.tool {
        Tool::Run | Tool::TripleRun | Tool::Bean | Tool::Satin | Tool::Fringe => pts.len() >= 2,
        Tool::InputA | Tool::InputB | Tool::InputC => pts.len() >= 4,
        Tool::Fill | Tool::Polygon => pts.len() >= 3,
        Tool::Stub(StubTool::AddHole) => pts.len() >= 3 && hole_target(edit, &pts).is_some(),
        _ => false,
    };
    if will_create {
        edit.snapshot();
    }
    let before = edit.objects.len();
    match edit.tool {
        Tool::Run if pts.len() >= 2 => {
            edit.objects.push(new_obj(edit, ObjKind::Run, pts));
        }
        Tool::TripleRun if pts.len() >= 2 => {
            edit.objects.push(new_obj(edit, ObjKind::TripleRun, pts));
        }
        Tool::Bean if pts.len() >= 2 => {
            edit.objects.push(new_obj(edit, ObjKind::Bean, pts));
        }
        Tool::Satin if pts.len() >= 2 => {
            edit.objects.push(new_obj(edit, ObjKind::Satin, pts));
        }
        Tool::Fringe if pts.len() >= 2 => {
            // Los flecos se cosen antes que el resto para que ningún objeto
            // posterior los pise. El reordenado de Organizar sigue disponible.
            let o = new_obj(edit, ObjKind::Fringe, pts);
            edit.objects.insert(0, o);
            for s in &mut edit.selected {
                *s += 1;
            }
        }
        Tool::InputA if pts.len() >= 4 => {
            edit.objects.push(new_obj(edit, ObjKind::InputA, pts));
        }
        Tool::InputB if pts.len() >= 4 => {
            edit.objects.push(new_obj(edit, ObjKind::InputB, pts));
        }
        Tool::InputC if pts.len() >= 4 => {
            edit.objects.push(new_obj(edit, ObjKind::InputC, pts));
        }
        Tool::Fill | Tool::Polygon if pts.len() >= 3 => {
            edit.objects.push(new_obj(edit, ObjKind::Fill, pts));
        }
        Tool::Stub(StubTool::AddHole) if pts.len() >= 3 => {
            if let Some(oi) = hole_target(edit, &pts) {
                if let Some(o) = edit.objects.get_mut(oi) {
                    o.add_hole(pts);
                }
                edit.selected = vec![oi];
            } else {
                return false;
            }
        }
        Tool::PolygonSelect if pts.len() >= 3 => {
            select_inside_polygon(edit, &pts);
        }
        Tool::PolylineSelect if pts.len() >= 2 => {
            select_touching_polyline(edit, &pts);
        }
        _ => return false,
    }
    if edit.objects.len() > before {
        // El objeto recién creado pasa a ser la selección.
        edit.selected = if matches!(edit.tool, Tool::Fringe) {
            vec![0]
        } else {
            vec![edit.objects.len() - 1]
        };
    }
    edit.pending.clear();
    true
}

/// Crea un objeto nuevo aplicando los valores por defecto de la cinta contextual.
pub(crate) fn new_obj(edit: &EditState, kind: ObjKind, pts: Vec<(f32, f32)>) -> EmbObject {
    let mut o = EmbObject::open(kind, pts, edit.color);
    o.width = edit.new_width;
    o.join = edit.new_join;
    o.margin = edit.new_margin;
    o.outline_width = edit.new_outline_width;
    o.density = edit.new_density;
    o.angle = edit.new_angle;
    o.fill_on = edit.new_fill_on;
    o.outline_on = edit.new_outline_on;
    o.outline_pattern = edit.new_outline_pattern;
    o.fill_pattern = edit.new_fill_pattern;
    o.effect = edit.new_effect;
    o.effect_amount = edit.new_effect_amount;
    o.sequin = edit.new_sequin;
    o.sequin_diameter = edit.new_sequin_diameter;
    o.sequin_spacing = edit.new_sequin_spacing;
    o.sequin_tack = edit.new_sequin_tack;
    o.sequin_flip = edit.new_sequin_flip;
    o.font = edit.new_font;
    o.letter_spacing = edit.new_letter_spacing;
    o.kerning = edit.new_kerning.clone();
    o.baseline = edit.new_baseline;
    o.letter_satin = edit.new_letter_satin;
    o.underlay = edit.new_underlay;
    o.laydown = edit.new_laydown;
    o.auto_lock = edit.new_auto_lock;
    o.lock_len = edit.new_lock_len;
    if kind == ObjKind::Fringe {
        o.fringe = crate::design::FringeParams {
            length: edit.new_fringe_length,
            density: edit.new_fringe_density,
            rows: edit.new_fringe_rows,
            row_spacing: edit.new_fringe_row_spacing,
            anchor_stitch: edit.new_fringe_anchor_len,
            anchor_passes: edit.new_fringe_anchor_passes,
            style: edit.new_fringe_style,
            random_length: edit.new_fringe_random,
            side: edit.new_fringe_side,
        };
        o.fringe.clamp();
        o.width = o.fringe.length;
        o.density = o.fringe.density;
        // El anclaje es crítico: los flecos llevan remate aunque el ajuste
        // general de objetos nuevos esté desactivado.
        o.auto_lock = true;
    }
    o
}

/// Crea un objeto de forma a partir de un arrastre inicio→fin.
pub(crate) fn shape_object(edit: &EditState, start: (f32, f32), end: (f32, f32)) -> EmbObject {
    let pts: Vec<(f32, f32)> = match edit.tool {
        Tool::Circle => {
            let (cx, cy) = start;
            let r = ((end.0 - cx).powi(2) + (end.1 - cy).powi(2)).sqrt();
            (0..=64)
                .map(|k| {
                    let a = k as f32 * std::f32::consts::TAU / 64.0;
                    (cx + a.cos() * r, cy + a.sin() * r)
                })
                .collect()
        }
        Tool::Ellipse => {
            let (cx, cy) = ((start.0 + end.0) / 2.0, (start.1 + end.1) / 2.0);
            let (rx, ry) = ((end.0 - start.0).abs() / 2.0, (end.1 - start.1).abs() / 2.0);
            (0..=64)
                .map(|k| {
                    let a = k as f32 * std::f32::consts::TAU / 64.0;
                    (cx + a.cos() * rx, cy + a.sin() * ry)
                })
                .collect()
        }
        Tool::Rect => vec![start, (end.0, start.1), end, (start.0, end.1)],
        Tool::RoundedRect => {
            let (x0, x1) = (start.0.min(end.0), start.0.max(end.0));
            let (y0, y1) = (start.1.min(end.1), start.1.max(end.1));
            let r = ((x1 - x0).min(y1 - y0) * 0.2).clamp(0.2, 12.0);
            let steps = 6;
            let mut pts = Vec::with_capacity(4 * (steps + 1));
            let mut arc = |cx: f32, cy: f32, a0: f32| {
                for k in 0..=steps {
                    let a = a0 + k as f32 * std::f32::consts::FRAC_PI_2 / steps as f32;
                    pts.push((cx + a.cos() * r, cy + a.sin() * r));
                }
            };
            arc(x1 - r, y0 + r, -std::f32::consts::FRAC_PI_2);
            arc(x1 - r, y1 - r, 0.0);
            arc(x0 + r, y1 - r, std::f32::consts::FRAC_PI_2);
            arc(x0 + r, y0 + r, std::f32::consts::PI);
            pts
        }
        Tool::Triangle => {
            let (cx, x0, x1) = ((start.0 + end.0) / 2.0, start.0.min(end.0), start.0.max(end.0));
            let (y0, y1) = (start.1.min(end.1), start.1.max(end.1));
            vec![(cx, y1), (x1, y0), (x0, y0)]
        }
        Tool::Star => {
            let (cx, cy) = ((start.0 + end.0) / 2.0, (start.1 + end.1) / 2.0);
            let r = ((end.0 - start.0).abs().min((end.1 - start.1).abs())) / 2.0;
            (0..10)
                .map(|k| {
                    let a = -std::f32::consts::FRAC_PI_2
                        + k as f32 * std::f32::consts::PI / 5.0;
                    let rr = if k % 2 == 0 { r } else { r * 0.42 };
                    (cx + a.cos() * rr, cy + a.sin() * rr)
                })
                .collect()
        }
        Tool::Heart => {
            let (cx, cy) = ((start.0 + end.0) / 2.0, (start.1 + end.1) / 2.0);
            let (w, h) = ((end.0 - start.0).abs(), (end.1 - start.1).abs());
            (0..=72)
                .map(|k| {
                    let t = k as f32 * std::f32::consts::TAU / 72.0;
                    let x = 16.0 * t.sin().powi(3);
                    let y = 13.0 * t.cos()
                        - 5.0 * (2.0 * t).cos()
                        - 2.0 * (3.0 * t).cos()
                        - (4.0 * t).cos();
                    (cx + x * w / 34.0, cy + (y + 2.5) * h / 32.0)
                })
                .collect()
        }
        Tool::Cross => {
            let (x0, x1) = (start.0.min(end.0), start.0.max(end.0));
            let (y0, y1) = (start.1.min(end.1), start.1.max(end.1));
            let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
            let arm = ((x1 - x0).min(y1 - y0) * 0.34).max(0.2);
            vec![
                (cx - arm, y0),
                (cx + arm, y0),
                (cx + arm, cy - arm),
                (x1, cy - arm),
                (x1, cy + arm),
                (cx + arm, cy + arm),
                (cx + arm, y1),
                (cx - arm, y1),
                (cx - arm, cy + arm),
                (x0, cy + arm),
                (x0, cy - arm),
                (cx - arm, cy - arm),
            ]
        }
        Tool::Diamond => {
            let (cx, cy) = ((start.0 + end.0) / 2.0, (start.1 + end.1) / 2.0);
            vec![
                (cx, end.1.max(start.1)),
                (end.0.max(start.0), cy),
                (cx, end.1.min(start.1)),
                (end.0.min(start.0), cy),
            ]
        }
        Tool::Hexagon => {
            let (cx, cy) = ((start.0 + end.0) / 2.0, (start.1 + end.1) / 2.0);
            let r = ((end.0 - start.0).powi(2) + (end.1 - start.1).powi(2)).sqrt() / 2.0;
            (0..6)
                .map(|k| {
                    let a = k as f32 * std::f32::consts::TAU / 6.0;
                    (cx + a.cos() * r, cy + a.sin() * r)
                })
                .collect()
        }
        _ => vec![start, end],
    };
    new_obj(edit, ObjKind::Fill, pts)
}

/// ¿La herramienta crea una forma cerrada con un arrastre (o dos clics)?
///
/// Esta lista la comparten la creación, el arrastre y la previsualización, para
/// que una herramienta nueva no se quede sin silueta mientras se dibuja.
fn is_shape_tool(tool: Tool) -> bool {
    matches!(
        tool,
        Tool::Circle
            | Tool::Ellipse
            | Tool::Rect
            | Tool::RoundedRect
            | Tool::Diamond
            | Tool::Hexagon
            | Tool::Triangle
            | Tool::Star
            | Tool::Heart
            | Tool::Cross
    )
}

/// Puntos de la silueta de previsualización, cerrada para dibujar el contorno
/// completo aunque la forma no repita el primer punto al final.
fn shape_preview_points(
    edit: &EditState,
    start: (f32, f32),
    end: (f32, f32),
) -> Vec<(f32, f32)> {
    let mut pts = shape_object(edit, start, end).points;
    if pts.len() >= 2 && pts.first() != pts.last() {
        pts.push(pts[0]);
    }
    pts
}

/// ¿El tipo de objeto se interpreta como contorno cerrado?
fn is_closed_kind(kind: ObjKind) -> bool {
    matches!(kind, ObjKind::Fill)
}

/// Punto de control bajo el cursor entre los objetos seleccionados (Reforma).
fn point_under_cursor(
    edit: &EditState,
    p: (f32, f32),
    scale: f32,
) -> Option<(usize, usize)> {
    let r = 7.0 / scale.max(0.2);
    for &oi in &edit.selected {
        if let Some(obj) = edit.objects.get(oi) {
            for (pi, q) in obj.points.iter().enumerate() {
                if (q.0 - p.0).powi(2) + (q.1 - p.1).powi(2) <= r * r {
                    return Some((oi, pi));
                }
            }
        }
    }
    None
}

/// Nodo de la curva de texto bajo el cursor (solo lettering seleccionado).
fn text_node_under_cursor(
    edit: &EditState,
    p: (f32, f32),
    scale: f32,
) -> Option<(usize, usize)> {
    let r = 7.0 / scale.max(0.2);
    for &oi in &edit.selected {
        let Some(obj) = edit.objects.get(oi) else {
            continue;
        };
        if obj.kind != ObjKind::Lettering {
            continue;
        }
        for (ni, n) in obj.env_nodes.iter().enumerate() {
            if (n.p.0 - p.0).powi(2) + (n.p.1 - p.1).powi(2) <= r * r {
                return Some((oi, ni));
            }
        }
    }
    None
}

/// Tirador de la curva de texto bajo el cursor.
fn text_handle_under_cursor(
    edit: &EditState,
    p: (f32, f32),
    scale: f32,
) -> Option<(usize, usize, bool)> {
    let r = 7.0 / scale.max(0.2);
    for &oi in &edit.selected {
        let Some(obj) = edit.objects.get(oi) else {
            continue;
        };
        if obj.kind != ObjKind::Lettering {
            continue;
        }
        for (ni, n) in obj.env_nodes.iter().enumerate() {
            for (out, q) in [(false, n.h_in), (true, n.h_out)] {
                if (q.0 - n.p.0).hypot(q.1 - n.p.1) <= 0.01 {
                    continue;
                }
                if (q.0 - p.0).powi(2) + (q.1 - p.1).powi(2) <= r * r {
                    return Some((oi, ni, out));
                }
            }
        }
    }
    None
}

/// Tramo de la curva de texto bajo el cursor (objeto, índice de tramo).
fn text_segment_under_cursor(
    edit: &EditState,
    p: (f32, f32),
    scale: f32,
) -> Option<(usize, usize)> {
    let tol = 6.0 / scale.max(0.2);
    let mut best: Option<((usize, usize), f32)> = None;
    for &oi in &edit.selected {
        let Some(obj) = edit.objects.get(oi) else {
            continue;
        };
        if obj.kind != ObjKind::Lettering || obj.env_nodes.len() < 2 {
            continue;
        }
        for seg in 0..obj.env_nodes.len() - 1 {
            let a = obj.env_nodes[seg];
            let b = obj.env_nodes[seg + 1];
            for k in 0..=12 {
                let t = k as f32 / 12.0;
                let q = cubic_point(a.p, a.h_out, b.h_in, b.p, t);
                let d = (q.0 - p.0).hypot(q.1 - p.1);
                if d <= tol && best.map(|(_, bd)| d < bd).unwrap_or(true) {
                    best = Some(((oi, seg), d));
                }
            }
        }
    }
    best.map(|(hit, _)| hit)
}

fn cubic_point(
    a: (f32, f32),
    c1: (f32, f32),
    c2: (f32, f32),
    b: (f32, f32),
    t: f32,
) -> (f32, f32) {
    let u = 1.0 - t;
    let x = u * u * u * a.0
        + 3.0 * u * u * t * c1.0
        + 3.0 * u * t * t * c2.0
        + t * t * t * b.0;
    let y = u * u * u * a.1
        + 3.0 * u * u * t * c1.1
        + 3.0 * u * t * t * c2.1
        + t * t * t * b.1;
    (x, y)
}

/// Tirador Bézier activo bajo el cursor entre los objetos seleccionados.
fn handle_under_cursor(
    edit: &EditState,
    p: (f32, f32),
    scale: f32,
) -> Option<(usize, usize, bool)> {
    let r = 7.0 / scale.max(0.2);
    for &oi in &edit.selected {
        let Some(obj) = edit.objects.get(oi) else {
            continue;
        };
        if obj.handles.len() != obj.points.len() {
            continue;
        }
        for (pi, h) in obj.handles.iter().enumerate() {
            let node = obj.points[pi];
            for (out, q) in [(false, h.0), (true, h.1)] {
                // Los tiradores nulos están sobre el nodo: no son agarrables.
                if (q.0 - node.0).hypot(q.1 - node.1) <= 0.01 {
                    continue;
                }
                if (q.0 - p.0).powi(2) + (q.1 - p.1).powi(2) <= r * r {
                    return Some((oi, pi, out));
                }
            }
        }
    }
    None
}

/// Proyección de `p` sobre el segmento `a-b` y su distancia.
fn project_on_seg(
    p: (f32, f32),
    a: (f32, f32),
    b: (f32, f32),
) -> ((f32, f32), f32) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l2 = dx * dx + dy * dy;
    if l2 < 1e-9 {
        return (a, ((p.0 - a.0).powi(2) + (p.1 - a.1).powi(2)).sqrt());
    }
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l2).clamp(0.0, 1.0);
    let q = (a.0 + dx * t, a.1 + dy * t);
    (q, ((p.0 - q.0).powi(2) + (p.1 - q.1).powi(2)).sqrt())
}

/// Tramo bajo el cursor: objeto, índice de inserción y punto proyectado.
fn segment_under_cursor(
    edit: &EditState,
    p: (f32, f32),
    scale: f32,
) -> Option<(usize, usize, (f32, f32))> {
    let tol = 6.0 / scale.max(0.2);
    let mut best: Option<(usize, usize, (f32, f32), f32)> = None;
    for &oi in &edit.selected {
        let obj = match edit.objects.get(oi) {
            Some(o) => o,
            None => continue,
        };
        let n = obj.points.len();
        if n < 2 {
            continue;
        }
        let segs = if is_closed_kind(obj.kind) { n } else { n - 1 };
        for i in 0..segs {
            let a = obj.points[i];
            let b = obj.points[(i + 1) % n];
            let (q, d) = project_on_seg(p, a, b);
            if d <= tol && best.map(|(_, _, _, bd)| d < bd).unwrap_or(true) {
                // Se inserta justo después del vértice de inicio del tramo.
                best = Some((oi, i + 1, q, d));
            }
        }
    }
    best.map(|(oi, idx, q, _)| (oi, idx, q))
}

/// Selecciona los objetos cuyo centro de caja cae dentro del polígono.
fn select_inside_polygon(edit: &mut EditState, poly: &[(f32, f32)]) {
    edit.selected = (0..edit.objects.len())
        .filter(|&i| {
            !edit.objects[i].locked
                && object_bbox(&edit.objects[i])
                    .map(|bb| {
                        point_in_polygon(((bb.0 .0 + bb.1 .0) * 0.5, (bb.0 .1 + bb.1 .1) * 0.5), poly)
                    })
                    .unwrap_or(false)
        })
        .collect();
}

/// Selecciona los objetos que pasan cerca de una polilínea de selección.
fn select_touching_polyline(edit: &mut EditState, line: &[(f32, f32)]) {
    const TOL: f32 = 2.0;
    edit.selected = (0..edit.objects.len())
        .filter(|&i| {
            let obj = &edit.objects[i];
            if obj.locked {
                return false;
            }
            if obj
                .points
                .iter()
                .any(|p| dist_to_polyline(*p, line, false) <= TOL)
            {
                return true;
            }
            object_bbox(obj)
                .map(|bb| {
                    let c = ((bb.0 .0 + bb.1 .0) * 0.5, (bb.0 .1 + bb.1 .1) * 0.5);
                    dist_to_polyline(c, line, false) <= TOL
                })
                .unwrap_or(false)
        })
        .collect();
}

/// Relleno desbloqueado que contiene el punto (aunque sea dentro de un agujero).
fn fill_under(objects: &[EmbObject], p: (f32, f32)) -> Option<usize> {
    objects.iter().enumerate().rev().find_map(|(i, o)| {
        if o.locked || o.kind != ObjKind::Fill {
            return None;
        }
        if point_in_polygon(p, &o.points) {
            Some(i)
        } else {
            None
        }
    })
}

/// Agujero concreto bajo el punto: (objeto, índice de agujero).
fn hole_under(objects: &[EmbObject], p: (f32, f32)) -> Option<(usize, usize)> {
    objects.iter().enumerate().rev().find_map(|(i, o)| {
        if o.locked || o.kind != ObjKind::Fill {
            return None;
        }
        o.holes
            .iter()
            .position(|h| point_in_polygon(p, h))
            .map(|hi| (i, hi))
    })
}

/// Relleno al que se le añadirá un agujero: el seleccionado o el que está
/// debajo del primer punto dibujado.
fn hole_target(edit: &EditState, pts: &[(f32, f32)]) -> Option<usize> {
    let selected = edit.selected.iter().copied().find(|&i| {
        edit.objects
            .get(i)
            .map(|o| o.kind == ObjKind::Fill && !o.locked)
            .unwrap_or(false)
    });
    selected.or_else(|| pts.first().and_then(|p| fill_under(&edit.objects, *p)))
}

/// Aplica una herramienta de desfase al objeto `target` y devuelve los
/// índices de los objetos creados (vacío si no había nada que desfasar).
fn make_offsets(edit: &mut EditState, target: usize, tool: StubTool) -> Vec<usize> {
    let src = match edit.objects.get(target) {
        Some(o) if !o.locked => o.clone(),
        _ => return Vec::new(),
    };
    let d = edit.offset_dist.clamp(0.2, 30.0);
    let rings = edit.offset_rings.clamp(1, 8);
    let objs = match tool {
        StubTool::SimpleOffsets => design::offset_objects(&src, d, 1, edit.offset_inside, false),
        StubTool::OutlinesOffsets => {
            crate::design::offset_objects(&src, d, rings, edit.offset_inside, false)
        }
        StubTool::OpenOffsets => crate::design::offset_objects(&src, d, rings, edit.offset_inside, true),
        StubTool::AddBorder => crate::design::border_object(&src, d).into_iter().collect(),
        _ => Vec::new(),
    };
    if objs.is_empty() {
        return Vec::new();
    }
    edit.snapshot();
    let first = edit.objects.len();
    let n = objs.len();
    edit.objects.extend(objs);
    let created: Vec<usize> = (first..first + n).collect();
    edit.selected = created.clone();
    created
}

/// Hit test: devuelve el índice del objeto bajo el cursor (el superior).
/// Puntada real más cercana al cursor (para la herramienta de edición).
fn stitch_under(
    design: Option<&Design>,
    p: (f32, f32),
    scale: f32,
) -> Option<usize> {
    let d = design?;
    let tol = 8.0 / scale.max(0.2);
    d.stitches
        .iter()
        .enumerate()
        .filter(|(_, st)| !st.jump)
        .map(|(i, st)| (i, (st.x - p.0).hypot(st.y - p.1)))
        .filter(|(_, dist)| *dist <= tol)
        .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(i, _)| i)
}

fn hit_test(objects: &[EmbObject], p: (f32, f32), scale: f32) -> Option<usize> {
    let tol = 8.0 / scale.max(0.2);
    objects.iter().enumerate().rev().find_map(|(i, obj)| {
        if obj.locked {
            return None;
        }
        if obj.kind == ObjKind::Lettering {
            // El texto se pilla por su caja (los puntos solo tienen el origen)
            if let Some(bb) = object_bbox(obj) {
                let m = 1.0;
                let in_box =
                    p.0 >= bb.0.0 - m && p.0 <= bb.1.0 + m && p.1 >= bb.0.1 - m && p.1 <= bb.1.1 + m;
                return if in_box { Some(i) } else { None };
            }
            return None;
        }
        if obj.kind == ObjKind::Fringe {
            // El satén sale hacia un lado del anclaje: se selecciona pulsando
            // sobre cualquier puntada del fleco, no solo sobre el borde.
            return if obj.fringe_hit(p, tol) { Some(i) } else { None };
        }
        let closed = obj.kind == ObjKind::Fill;
        let path = obj.sampled_points();
        let mut on_edge = dist_to_polyline(p, &path, closed) <= tol;
        if closed {
            for hole in &obj.holes {
                if dist_to_polyline(p, hole, true) <= tol {
                    on_edge = true;
                }
            }
        }
        let in_hole = obj.holes.iter().any(|h| point_in_polygon(p, h));
        let inside = closed && !in_hole && point_in_polygon(p, &path);
        if on_edge || inside {
            Some(i)
        } else {
            None
        }
    })
}

/// Punto de entrada y de salida de un objeto para la secuencia de costura.
/// Si no hay puntos (por ejemplo, una forma vacía) se usa su caja envolvente.
pub(crate) fn object_endpoints(obj: &EmbObject) -> ((f32, f32), (f32, f32)) {
    match (obj.points.first(), obj.points.last()) {
        (Some(s), Some(e)) => (*s, *e),
        _ => {
            let b = object_bbox(obj).unwrap_or(((0.0, 0.0), (0.0, 0.0)));
            (b.0, b.1)
        }
    }
}

/// Caja envolvente (min, max) de un objeto, incluido el texto.
pub fn object_bbox(obj: &EmbObject) -> Option<((f32, f32), (f32, f32))> {
    if obj.kind == ObjKind::Lettering {
        // Cualquier línea base deformada (curva, envolvente, onda o arco)
        // ocupa toda la ruta: se usa su caja y se deja sitio para la altura
        // de las letras sobre la línea base.
        if let Some(path) = obj.text_path() {
            let size = obj.size.max(1.0);
            let mut minx = f32::MAX;
            let mut miny = f32::MAX;
            let mut maxx = f32::MIN;
            let mut maxy = f32::MIN;
            for p in &path {
                minx = minx.min(p.0);
                miny = miny.min(p.1);
                maxx = maxx.max(p.0);
                maxy = maxy.max(p.1);
            }
            return Some((
                (minx, miny - size * 0.4),
                (maxx, maxy + size * 1.15),
            ));
        }
        // El punto de inserción es el borde superior del texto: la línea base
        // queda `size` por debajo y los glifos suben desde ella (Y del diseño
        // hacia arriba). La caja debe ir de abajo-arriba, no al revés, o el
        // clic nunca cae dentro y el texto solo se puede seleccionar con arco.
        let (x0, y_click) = *obj.points.first()?;
        let size = obj.size.max(1.0);
        let w = design::measure_text_with(
            &obj.text,
            size,
            obj.font,
            obj.letter_spacing,
            &obj.kerning,
        )
        .max(1.0);
        let lines = obj.text.lines().count().max(1) as f32;
        let baseline = y_click - size + obj.baseline;
        let y_bottom = baseline - size * 0.25 - (lines - 1.0) * size * 1.45;
        let y_top = baseline + size * 1.1;
        return Some(((x0, y_bottom), (x0 + w, y_top)));
    }
    let mut path = if obj.has_bezier() {
        obj.sampled_points()
    } else {
        obj.points.clone()
    };
    // Los flecos ocupan la banda del anclaje a las puntas: la caja debe
    // incluirla para el marco de selección y la selección por área.
    if obj.kind == ObjKind::Fringe {
        path.extend(obj.fringe_region());
    }
    let first = *path.first()?;
    let (mut minx, mut miny, mut maxx, mut maxy) = (first.0, first.1, first.0, first.1);
    for (x, y) in &path {
        minx = minx.min(*x);
        miny = miny.min(*y);
        maxx = maxx.max(*x);
        maxy = maxy.max(*y);
    }
    Some(((minx, miny), (maxx, maxy)))
}

/// ¿Se intersectan dos cajas (min,max)?
fn bbox_intersects(a: (f32, f32, f32, f32), bb: ((f32, f32), (f32, f32))) -> bool {
    a.0 <= bb.1.0 && a.2 >= bb.0.0 && a.1 <= bb.1.1 && a.3 >= bb.0.1
}

/// Línea discontinua entre dos puntos.
/// Aclara un color mezclándolo con blanco (0 = igual, 1 = blanco).
fn lighten(c: Color32, amount: f32) -> Color32 {
    let t = amount.clamp(0.0, 1.0);
    let mix = |v: u8| (v as f32 + (255.0 - v as f32) * t) as u8;
    Color32::from_rgb(mix(c.r()), mix(c.g()), mix(c.b()))
}

/// Oscurece un color hacia negro (sombra del hilo en TrueView).
fn darken(c: Color32, amount: f32) -> Color32 {
    let t = 1.0 - amount.clamp(0.0, 1.0);
    let mix = |v: u8| (v as f32 * t) as u8;
    Color32::from_rgb(mix(c.r()), mix(c.g()), mix(c.b()))
}

fn draw_dashed(painter: &egui::Painter, a: Pos2, b: Pos2, dash: f32, stroke: Stroke) {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1e-3 {
        return;
    }
    let (ux, uy) = (dx / len, dy / len);
    let mut t = 0.0;
    while t < len {
        let t2 = (t + dash).min(len);
        painter.line_segment(
            [Pos2::new(a.x + ux * t, a.y + uy * t), Pos2::new(a.x + ux * t2, a.y + uy * t2)],
            stroke,
        );
        t += dash * 2.0;
    }
}

/// Paso de ajuste manual (mm) mientras se dibuja: Ctrl = 10, Shift = 1.
pub(crate) fn snap_step(modifiers: &egui::Modifiers) -> Option<f32> {
    if modifiers.ctrl {
        Some(10.0)
    } else if modifiers.shift {
        Some(1.0)
    } else {
        None
    }
}

/// Redondea una posición en mm al múltiplo de `step` más cercano.
pub(crate) fn snap_to(p: (f32, f32), step: f32) -> (f32, f32) {
    if step <= 0.0 {
        return p;
    }
    ((p.0 / step).round() * step, (p.1 / step).round() * step)
}

/// Ajusta `value` a pasos de `step` medidos desde `origin` (para que el ancho y
/// el alto de una forma salgan en pasos exactos).
pub(crate) fn snap_len(origin: f32, value: f32, step: f32) -> f32 {
    if step <= 0.0 {
        return value;
    }
    origin + ((value - origin) / step).round() * step
}

/// Etiqueta flotante con el tamaño de la forma que se está creando.
fn draw_dimension_badge(painter: &egui::Painter, canvas: Rect, anchor: Pos2, text: &str) {
    let font = FontId::proportional(12.0);
    let galley = painter.layout_no_wrap(text.to_owned(), font, Color32::WHITE);
    let pad = Vec2::new(6.0, 3.0);
    let size = galley.size() + pad * 2.0;
    let max_x = (canvas.right() - size.x - 4.0).max(canvas.left() + 4.0);
    let max_y = (canvas.bottom() - size.y - 4.0).max(canvas.top() + 4.0);
    let min = Pos2::new(
        (anchor.x + 8.0).clamp(canvas.left() + 4.0, max_x),
        (anchor.y - size.y - 8.0).clamp(canvas.top() + 4.0, max_y),
    );
    let bg = Rect::from_min_size(min, size);
    painter.rect_filled(bg, 4.0, Color32::from_rgba_unmultiplied(0x14, 0x1B, 0x38, 230));
    painter.rect_stroke(
        bg,
        4.0,
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 70)),
    );
    painter.galley(min + pad, galley, Color32::WHITE);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn estado_con_cuadrado() -> EditState {
        let mut e = EditState::default();
        let sq = vec![(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (0.0, 20.0)];
        e.objects.push(EmbObject::open(ObjKind::Fill, sq, 0));
        e.selected = vec![0];
        e
    }

    #[test]
    fn reforma_detecta_punto_y_tramo() {
        let e = estado_con_cuadrado();
        assert_eq!(point_under_cursor(&e, (0.2, 0.1), 3.0), Some((0, 0)));
        assert_eq!(point_under_cursor(&e, (10.0, 10.0), 3.0), None);
        // Punto medio del lado inferior: se inserta tras el vértice 0.
        let (oi, idx, p) = segment_under_cursor(&e, (10.0, 0.1), 3.0).unwrap();
        assert_eq!((oi, idx), (0, 1));
        assert!((p.0 - 10.0).abs() < 0.01 && p.1.abs() < 0.01);
        // Tramo de cierre (lado izquierdo): se inserta al final.
        let (_, idx, _) = segment_under_cursor(&e, (0.1, 10.0), 3.0).unwrap();
        assert_eq!(idx, 4);
    }

    #[test]
    fn rueda_hace_zoom_antes_de_dibujar_las_barras() {
        let ctx = egui::Context::default();
        let canvas = Rect::from_min_size(Pos2::new(100.0, 80.0), Vec2::new(400.0, 300.0));
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(
            Pos2::ZERO,
            Vec2::new(800.0, 600.0),
        ));
        raw.events.push(egui::Event::PointerMoved(canvas.center()));
        raw.events.push(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: Vec2::new(0.0, 1.0),
            modifiers: egui::Modifiers::default(),
        });
        let mut viewer = Viewer::default();
        viewer.last_canvas = Some(canvas);
        let before = viewer.scale;
        let _ = ctx.run(raw, |ctx| viewer.wheel_zoom(ctx));
        assert!(
            viewer.scale > before,
            "la rueda sobre el lienzo debe acercar ({before} -> {})",
            viewer.scale
        );

        // Fuera del lienzo la rueda no cambia la escala.
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(
            Pos2::ZERO,
            Vec2::new(800.0, 600.0),
        ));
        raw.events.push(egui::Event::PointerMoved(Pos2::new(20.0, 20.0)));
        raw.events.push(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: Vec2::new(0.0, 1.0),
            modifiers: egui::Modifiers::default(),
        });
        let before = viewer.scale;
        let _ = ctx.run(raw, |ctx| viewer.wheel_zoom(ctx));
        assert_eq!(viewer.scale, before, "la rueda fuera del lienzo no hace zoom");
    }

    #[test]
    fn flecos_se_insertan_al_principio() {
        let mut e = EditState::default();
        e.objects.push(EmbObject::open(
            ObjKind::Run,
            vec![(0.0, 0.0), (10.0, 0.0)],
            0,
        ));
        e.selected = vec![0];
        e.tool = Tool::Fringe;
        e.pending = vec![(0.0, 5.0), (20.0, 5.0)];
        assert!(finish_pending(&mut e));
        assert_eq!(e.objects.len(), 2);
        assert_eq!(e.objects[0].kind, ObjKind::Fringe);
        assert_eq!(e.objects[1].kind, ObjKind::Run);
        // El fleco recién creado pasa a estar seleccionado.
        assert_eq!(e.selected, vec![0]);
        assert_eq!(e.objects[0].fringe.length, 8.0);
        assert!(e.objects[0].auto_lock);
    }

    #[test]
    fn el_objeto_recien_creado_queda_seleccionado() {
        let mut e = EditState::default();
        e.objects.push(EmbObject::open(
            ObjKind::Run,
            vec![(0.0, 0.0), (10.0, 0.0)],
            0,
        ));
        e.selected = vec![0];
        e.tool = Tool::Fill;
        e.pending = vec![(0.0, 5.0), (20.0, 5.0), (20.0, 25.0), (0.0, 25.0)];
        assert!(finish_pending(&mut e));
        assert_eq!(e.objects.len(), 2);
        assert_eq!(
            e.selected,
            vec![1],
            "la selección debe pasar al relleno nuevo, no quedarse en el anterior"
        );
        assert_eq!(e.objects[1].kind, ObjKind::Fill);
    }

    #[test]
    fn reforma_insertar_mover_y_deshacer() {
        let mut e = estado_con_cuadrado();
        let (oi, idx, p) = segment_under_cursor(&e, (10.0, 0.2), 3.0).unwrap();
        e.snapshot();
        e.objects[oi].insert_point(idx, p);
        assert_eq!(e.objects[0].points.len(), 5);
        assert_eq!(e.objects[0].handles.len(), 5);
        let before = object_bbox(&e.objects[0]).unwrap();
        e.objects[0].points[idx] = (10.0, -10.0);
        let after = object_bbox(&e.objects[0]).unwrap();
        assert!(after.0 .1 < before.0 .1, "mover el punto debe agrandar la bbox");
        assert!(e.undo());
        assert_eq!(e.objects[0].points.len(), 4);
    }

    #[test]
    fn tirador_bezier_se_agarra_fuera_del_nodo() {
        let mut e = estado_con_cuadrado();
        e.objects[0].smooth_node(0);
        let node = e.objects[0].points[0];
        let tip = e.objects[0].handles[0].1;
        assert_eq!(handle_under_cursor(&e, tip, 4.0), Some((0, 0, true)));
        // El nodo no es un tirador: los nulos están sobre el nodo.
        assert_eq!(handle_under_cursor(&e, node, 4.0), None);
        // En el estado base no hay tiradores que agarrar.
        let base = estado_con_cuadrado();
        assert_eq!(
            handle_under_cursor(&base, base.objects[0].points[0], 4.0),
            None
        );
    }

    #[test]
    fn formas_basicas_generan_contornos_cerrados() {
        let mut e = EditState::default();
        for tool in [
            Tool::Triangle,
            Tool::Star,
            Tool::Heart,
            Tool::Cross,
            Tool::RoundedRect,
        ] {
            e.tool = tool;
            let o = shape_object(&e, (0.0, 0.0), (30.0, 20.0));
            assert!(o.points.len() >= 3, "{tool:?} debe tener contorno");
            let (bb0, bb1) = object_bbox(&o).unwrap();
            assert!(
                bb1.0 - bb0.0 > 15.0 && bb1.1 - bb0.1 > 10.0,
                "{tool:?} debe ocupar el arrastre"
            );
            assert!(bb0.0 >= -0.5 && bb1.0 <= 30.5, "{tool:?} en X");
            assert!(bb0.1 >= -0.5 && bb1.1 <= 20.5, "{tool:?} en Y");
        }
    }

    #[test]
    fn todas_las_formas_tienen_previsualizacion_cerrada() {
        let mut e = EditState::default();
        for tool in [
            Tool::Circle,
            Tool::Ellipse,
            Tool::Rect,
            Tool::RoundedRect,
            Tool::Diamond,
            Tool::Hexagon,
            Tool::Triangle,
            Tool::Star,
            Tool::Heart,
            Tool::Cross,
        ] {
            assert!(is_shape_tool(tool), "{tool:?} debe previsualizarse");
            e.tool = tool;
            let pts = shape_preview_points(&e, (0.0, 0.0), (30.0, 20.0));
            assert!(pts.len() >= 4, "{tool:?} debe tener contorno");
            assert_eq!(
                pts.first(),
                pts.last(),
                "{tool:?} debe cerrar la previsualización"
            );
        }
        assert!(!is_shape_tool(Tool::Select));
        assert!(!is_shape_tool(Tool::Polygon));
    }

    #[test]
    fn trueview_ensombrece_y_aclara_el_hilo() {
        let c = Color32::from_rgb(0xC0, 0x30, 0x30);
        let hi = lighten(c, 0.55);
        let sh = darken(c, 0.55);
        assert!(hi.r() > c.r() && hi.g() > c.g() && hi.b() > c.b());
        assert!(sh.r() < c.r() && sh.g() < c.g() && sh.b() < c.b());
        // La sombra mantiene el tono (los canales no se cruzan).
        assert!(sh.r() > sh.g() && sh.g() >= sh.b());
        assert_eq!(darken(c, 0.0), c, "sin oscurecer deja el color intacto");
        assert_eq!(lighten(c, 0.0), c, "sin aclarar deja el color intacto");
    }
}

#[cfg(test)]
mod tests_seleccion {
    use super::*;

    fn cuadrado() -> EditState {
        let mut e = EditState::default();
        let sq = vec![(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (0.0, 20.0)];
        e.objects.push(EmbObject::open(ObjKind::Fill, sq, 0));
        e.selected = vec![0];
        e
    }

    #[test]
    fn seleccion_por_poligono_y_duplicado() {
        let mut e = EditState::default();
        let sq = vec![(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (0.0, 20.0)];
        e.objects.push(EmbObject::open(ObjKind::Fill, sq, 0));
        e.tool = Tool::PolygonSelect;
        e.pending = vec![(-5.0, -5.0), (25.0, -5.0), (25.0, 25.0), (-5.0, 25.0)];
        assert!(finish_pending(&mut e));
        assert_eq!(e.selected, vec![0]);
        assert!(e.duplicate_selection());
        assert_eq!(e.objects.len(), 2);
        assert_eq!(e.selected, vec![1]);
        assert!(e.undo());
        assert_eq!(e.objects.len(), 1);
    }

    #[test]
    fn anadir_agujero_con_la_herramienta() {
        let mut e = cuadrado();
        e.tool = Tool::Stub(StubTool::AddHole);
        e.pending = vec![(5.0, 5.0), (15.0, 5.0), (15.0, 15.0), (5.0, 15.0)];
        assert!(finish_pending(&mut e));
        assert_eq!(e.objects[0].holes.len(), 1);
        assert_eq!(e.objects[0].holes[0].len(), 4);
        assert_eq!(e.selected, vec![0]);
    }

    #[test]
    fn hit_test_ignora_el_interior_del_agujero() {
        let mut e = cuadrado();
        e.objects[0].add_hole(vec![(5.0, 5.0), (15.0, 5.0), (15.0, 15.0), (5.0, 15.0)]);
        // scale 4 => tolerancia 2 mm: el centro del hueco no toca sus bordes.
        assert_eq!(hit_test(&e.objects, (10.0, 10.0), 4.0), None);
        assert_eq!(hit_test(&e.objects, (2.0, 10.0), 4.0), Some(0));
    }

    #[test]
    fn herramienta_desfase_crea_anillos_y_selecciona() {
        let mut e = cuadrado();
        e.offset_dist = 2.0;
        e.offset_rings = 2;
        let creados = make_offsets(&mut e, 0, StubTool::OutlinesOffsets);
        assert_eq!(creados.len(), 2);
        assert_eq!(e.objects.len(), 3);
        assert_eq!(e.selected, creados);
        let borde = make_offsets(&mut e, 0, StubTool::AddBorder);
        assert_eq!(borde.len(), 1);
        assert_eq!(e.objects[borde[0]].kind, ObjKind::Satin);
        assert!(e.undo());
        assert_eq!(e.objects.len(), 3);
    }

    #[test]
    fn flecos_se_seleccionan_pulsando_sobre_las_puntadas() {
        let mut o = EmbObject::open(ObjKind::Fringe, vec![(0.0, 0.0), (20.0, 0.0)], 0);
        o.fringe.length = 8.0;
        o.fringe.rows = 1;
        o.fringe.side = crate::design::FringeSide::Right;
        // El fleco sale hacia +Y: pulsar en mitad del pelo no toca el anclaje.
        assert_eq!(
            hit_test(std::slice::from_ref(&o), (10.0, 5.0), 4.0),
            Some(0)
        );
        assert_eq!(
            hit_test(std::slice::from_ref(&o), (10.0, 8.0), 4.0),
            Some(0)
        );
        // Fuera de la banda (al otro lado del anclaje) no se selecciona.
        assert_eq!(hit_test(std::slice::from_ref(&o), (10.0, -5.0), 4.0), None);
        // La caja incluye el largo de las puntadas.
        let bb = object_bbox(&o).expect("caja del fleco");
        assert!(
            bb.1 .1 >= 8.0,
            "la caja debe cubrir las puntadas: {}",
            bb.1 .1
        );
        // Con varias filas también se agarra el extremo de la última fila.
        o.fringe.rows = 3;
        o.fringe.row_spacing = 1.75;
        assert_eq!(
            hit_test(std::slice::from_ref(&o), (10.0, 11.0), 4.0),
            Some(0)
        );
    }

    #[test]
    fn caja_de_lettering_con_envolvente_cubre_la_curva() {
        let mut o = EmbObject::open(ObjKind::Lettering, vec![(0.0, 0.0)], 0);
        o.text = "ARCO".into();
        o.size = 10.0;
        o.envelope = vec![(-30.0, -10.0), (0.0, 5.0), (30.0, -10.0)];
        let bb = object_bbox(&o).expect("caja del lettering");
        assert!(bb.0 .0 <= -30.0 && bb.1 .0 >= 30.0, "cubre la curva");
        assert!(bb.1 .1 >= 15.0, "deja sitio sobre el vértice: {}", bb.1 .1);
        // El texto se selecciona por su caja, no solo por la línea base.
        assert!(hit_test(std::slice::from_ref(&o), (0.0, 8.0), 4.0).is_some());
        assert!(hit_test(&[o], (0.0, -40.0), 4.0).is_none());
    }

    #[test]
    fn caja_de_lettering_recto_permite_seleccionar() {
        let mut o = EmbObject::open(ObjKind::Lettering, vec![(10.0, 20.0)], 0);
        o.text = "HOLA".into();
        o.size = 10.0;
        let bb = object_bbox(&o).expect("caja del lettering recto");
        assert!(
            bb.0 .1 < bb.1 .1,
            "la caja debe estar normalizada (min < max): {bb:?}"
        );
        // Un clic en el cuerpo de las letras debe seleccionar el texto, no
        // solo dentro de un arco de selección.
        assert_eq!(
            hit_test(std::slice::from_ref(&o), (15.0, 12.0), 4.0),
            Some(0)
        );
        assert!(hit_test(&[o], (15.0, -10.0), 4.0).is_none());
    }
}
