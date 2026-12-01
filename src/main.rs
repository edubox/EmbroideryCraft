// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! EmbroideryCraft - editor/visor de bordados en Rust.
//! Interfaz propia inspirada en flujos de digitalización profesionales.

mod autodigitize;
mod batch;
mod caydo;
mod clipart;
mod design;
mod emb;
mod export;
mod fonts;
mod formats;
mod i18n;
mod machine;
mod menus;
mod photo;
mod platform;
mod preview3d;
mod recent;
mod split;
mod threads;
mod viewer;
mod vector;

use eframe::egui;
use egui::{Align2, Color32, FontId, Layout, Pos2, Rect, Stroke, Vec2};
use i18n::{t, tf};
use viewer::{EditState, StubTool, Tool};
use viewer::Viewer;

/// Lee una imagen de referencia desde disco.
///
/// Los `.EMB` no guardan puntadas (son archivos de digitalización con
/// objetos), pero sí una vista previa del diseño que sirve como imagen para
/// digitalizar encima o para trazar automáticamente.
fn load_image_rgba(path: &std::path::Path) -> Result<image::RgbaImage, String> {
    let es_emb = path
        .extension()
        .map(|e| e.to_string_lossy().eq_ignore_ascii_case("emb"))
        .unwrap_or(false);
    if es_emb {
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        let imagen = emb::preview(&bytes)?;
        return image::load_from_memory(&imagen)
            .map(|i| i.to_rgba8())
            .map_err(|e| tf("la vista previa del .EMB no es una imagen válida: {}", &[&format!("{e:}")]));
    }
    image::open(path)
        .map(|i| i.to_rgba8())
        .map_err(|e| e.to_string())
}

// Paleta de la pantalla de inicio.
const HOME_NAVY: Color32 = Color32::from_rgb(0x23, 0x2E, 0x57);
const HOME_GLOW: Color32 = Color32::from_rgb(0x3A, 0x4A, 0x85);
const HOME_CREAM: Color32 = Color32::from_rgb(0xFF, 0xF3, 0xE3);
const HOME_MUTED: Color32 = Color32::from_rgb(0xC7, 0xCC, 0xE0);
const HOME_RED: Color32 = Color32::from_rgb(0xF0, 0x54, 0x4F);
const HOME_RED_DARK: Color32 = Color32::from_rgb(0xB8, 0x32, 0x3F);
const HOME_AMBER: Color32 = Color32::from_rgb(0xF5, 0xB8, 0x3D);
const HOME_GREEN: Color32 = Color32::from_rgb(0x5C, 0xC4, 0xA0);
const HOME_PANEL: Color32 = Color32::from_rgba_premultiplied(14, 19, 40, 184);
const BTN_BLUE: Color32 = Color32::from_rgb(0x2F, 0x7C, 0xE0);
const CANVAS_CHROME: Color32 = Color32::from_rgb(0xF0, 0xF0, 0xF0);
const CHROME_BORDER: Color32 = Color32::from_rgb(0xC0, 0xC0, 0xC0);

/// Tamaño de la ventana de splash: el arte es 780×1688 (vertical).
const SPLASH_W: f32 = 440.0;
const SPLASH_H: f32 = SPLASH_W * 1688.0 / 780.0;
/// Tamaño de la ventana normal del editor.
const MAIN_W: f32 = 1500.0;
const MAIN_H: f32 = 950.0;

#[derive(PartialEq)]
enum Screen {
    Splash { start: std::time::Instant },
    Home,
    Editor,
}

/// Propiedades copiables de un objeto (menú Diseño → propiedades actuales).
#[derive(Clone, Copy, Debug)]
struct ObjStyle {
    kind: design::ObjKind,
    color: usize,
    width: f32,
    density: f32,
    angle: f32,
    fill_on: bool,
    outline_on: bool,
    fill_pattern: usize,
    outline_pattern: usize,
    font: usize,
    size: f32,
}

impl ObjStyle {
    fn from_object(o: &design::EmbObject) -> Self {
        Self {
            kind: o.kind,
            color: o.color,
            width: o.width,
            density: o.density,
            angle: o.angle,
            fill_on: o.fill_on,
            outline_on: o.outline_on,
            fill_pattern: o.fill_pattern,
            outline_pattern: o.outline_pattern,
            font: o.font,
            size: o.size,
        }
    }

    fn apply(&self, o: &mut design::EmbObject) {
        o.kind = self.kind;
        o.color = self.color;
        o.width = self.width;
        o.density = self.density;
        o.angle = self.angle;
        o.fill_on = self.fill_on;
        o.outline_on = self.outline_on;
        o.fill_pattern = self.fill_pattern;
        o.outline_pattern = self.outline_pattern;
        o.font = self.font;
        o.size = self.size;
    }
}

/// Documento abierto que no está activo. El documento activo vive en
/// `App::edit` / `App::design` / `App::viewer`; al cambiar de pestaña se
/// intercambia con su entrada en `App::docs`.
struct Document {
    /// Nombre visible en la pestaña.
    name: String,
    edit: EditState,
    design: Option<design::Design>,
    viewer: Viewer,
    /// Ruta del archivo del que se abrió o al que se guardó.
    path: Option<std::path::PathBuf>,
    /// Longitud de la pila de deshacer al abrir/guardar (detecta cambios).
    saved_undo_len: usize,
    /// Revisión de edición de puntada al abrir/guardar (detecta cambios).
    saved_stitch_rev: usize,
    /// Grupo de pestañas (0–4) para organizar varios documentos.
    group: Option<u8>,
}

impl Document {
    fn is_dirty(&self) -> bool {
        self.edit.undo.len() != self.saved_undo_len
            || self.edit.stitch_rev != self.saved_stitch_rev
    }

    fn blank(name: String) -> Self {
        Self {
            name,
            edit: EditState::default(),
            design: None,
            viewer: Viewer::default(),
            path: None,
            saved_undo_len: 0,
            saved_stitch_rev: 0,
            group: None,
        }
    }
}

/// Grupo de barras de herramientas: un espacio de trabajo con la visibilidad
/// de las barras y dockers que el usuario quiera conservar.
#[derive(Clone)]
struct ToolbarGroup {
    name: String,
    toolbar1: bool,
    toolbar2: bool,
    toolbox: bool,
    toolbar3: bool,
    graphics: bool,
    traditional: bool,
    props: bool,
    builtin: bool,
}

/// Eventos que un envío en segundo plano manda a la interfaz.
enum SendEvent {
    Progress(f32),
    Done(Result<String, String>),
}

/// Envío a máquina en curso (hilo + canal de progreso + cancelación).
struct SendJob {
    rx: std::sync::mpsc::Receiver<SendEvent>,
    cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    progress: f32,
    started: std::time::Instant,
    target: String,
    /// Ítem de la cola que se está enviando (si el envío vino de la cola).
    queue_id: Option<usize>,
    /// Conexión de destino, para mostrar su estado en Hardware Setup.
    machine: usize,
    /// El usuario pidió cancelar: no se arranca el siguiente de la cola.
    cancelled: bool,
}

/// Estado de un diseño dentro de la cola de envío.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum QueueState {
    Pending,
    Sending,
    Done,
    Failed,
    Cancelled,
}

impl QueueState {
    fn label(self) -> &'static str {
        match self {
            QueueState::Pending => t("En cola"),
            QueueState::Sending => t("Enviando"),
            QueueState::Done => t("Hecho"),
            QueueState::Failed => t("Error"),
            QueueState::Cancelled => t("Cancelado"),
        }
    }
}

/// Un diseño ya codificado, esperando su turno para una conexión concreta.
#[derive(Clone)]
struct QueueItem {
    id: usize,
    machine: usize,
    target: String,
    format: String,
    design: String,
    bytes: Vec<u8>,
    state: QueueState,
}

/// Cola de envíos multi-máquina. Un solo hilo envía a la vez; la cola conserva
/// el orden y el estado de cada diseño.
#[derive(Default)]
struct SendQueue {
    items: Vec<QueueItem>,
    next_id: usize,
}

impl SendQueue {
    fn push(
        &mut self,
        machine: usize,
        target: String,
        format: String,
        design: String,
        bytes: Vec<u8>,
    ) -> usize {
        let id = self.next_id;
        self.next_id += 1;
        self.items.push(QueueItem {
            id,
            machine,
            target,
            format,
            design,
            bytes,
            state: QueueState::Pending,
        });
        id
    }

    fn next_pending(&self) -> Option<usize> {
        self.items
            .iter()
            .find(|i| i.state == QueueState::Pending)
            .map(|i| i.id)
    }

    fn get(&self, id: usize) -> Option<&QueueItem> {
        self.items.iter().find(|i| i.id == id)
    }

    fn set_state(&mut self, id: usize, state: QueueState) -> bool {
        if let Some(i) = self.items.iter_mut().find(|i| i.id == id) {
            i.state = state;
            true
        } else {
            false
        }
    }

    fn pending(&self) -> usize {
        self.items
            .iter()
            .filter(|i| i.state == QueueState::Pending)
            .count()
    }

    /// Diseños pendientes o en curso para una conexión (Hardware Setup).
    fn count_for(&self, machine: usize) -> usize {
        self.items
            .iter()
            .filter(|i| {
                i.machine == machine
                    && matches!(i.state, QueueState::Pending | QueueState::Sending)
            })
            .count()
    }

    /// Quita un ítem terminado; el que se está enviando no se puede quitar.
    fn remove(&mut self, id: usize) -> bool {
        if let Some(pos) = self.items.iter().position(|i| i.id == id) {
            if self.items[pos].state == QueueState::Sending {
                return false;
            }
            self.items.remove(pos);
            return true;
        }
        false
    }

    fn clear_finished(&mut self) {
        self.items
            .retain(|i| matches!(i.state, QueueState::Pending | QueueState::Sending));
    }

    /// Al borrar una conexión: descarta sus ítems y reindexa las demás.
    fn remove_machine(&mut self, idx: usize) {
        self.items.retain(|i| i.machine != idx);
        for i in &mut self.items {
            if i.machine > idx {
                i.machine -= 1;
            }
        }
    }
}

/// Valores en edición de la ventana «Letras refinadas». Se cargan de la
/// selección (o de los valores por defecto) y se aplican al pulsar un botón,
/// para no ensuciar el historial de deshacer en cada arrastre.
#[derive(Clone)]
struct LetterDraft {
    font: usize,
    size: f32,
    spacing: f32,
    baseline: f32,
    satin: bool,
    /// Efecto del menú Efectos y su intensidad.
    effect: design::Effect,
    amount: f32,
    kerning: Vec<(char, char, f32)>,
    pair_a: String,
    pair_b: String,
    pair_value: f32,
    /// Descripción del destino actual («2 textos» u «objetos nuevos»).
    target: String,
}

impl Default for LetterDraft {
    fn default() -> Self {
        Self {
            font: 0,
            size: 8.0,
            spacing: 0.0,
            baseline: 0.0,
            satin: false,
            effect: design::Effect::None,
            amount: 0.0,
            kerning: Vec::new(),
            pair_a: String::new(),
            pair_b: String::new(),
            pair_value: -0.4,
            target: t("objetos nuevos").into(),
        }
    }
}

/// Arte transparente de la pantalla de inicio (logo y decoraciones).
struct HomeArt {
    badge: egui::TextureHandle,
    wordmark: egui::TextureHandle,
    github: egui::TextureHandle,
    decor_tl: egui::TextureHandle,
    decor_br: egui::TextureHandle,
}

impl HomeArt {
    fn load(ctx: &egui::Context) -> Self {
        Self {
            badge: load_png_texture(
                ctx,
                include_bytes!("../assets/brand/home/home-badge.png"),
                "home_badge",
            ),
            wordmark: load_png_texture(
                ctx,
                include_bytes!("../assets/brand/home/home-wordmark.png"),
                "home_wordmark",
            ),
            github: load_png_texture(
                ctx,
                include_bytes!("../assets/brand/home/home-github.png"),
                "home_github",
            ),
            decor_tl: load_png_texture(
                ctx,
                include_bytes!("../assets/brand/home/home-decor-tl.png"),
                "home_decor_tl",
            ),
            decor_br: load_png_texture(
                ctx,
                include_bytes!("../assets/brand/home/home-decor-br.png"),
                "home_decor_br",
            ),
        }
    }
}

/// Imagen elegida para digitalizar, con su miniatura y la textura de vista previa.
struct AutoPreview {
    path: std::path::PathBuf,
    /// Imagen completa (se usa al trazar).
    rgba: image::RgbaImage,
    /// Copia reducida para la miniatura.
    preview: image::RgbaImage,
    tex: Option<egui::TextureHandle>,
    /// Ajustes con los que se generó la textura actual (recorte, tolerancia y
    /// número de recortes manuales).
    tex_key: (bool, u8, u32),
    /// Zonas borradas con clic, en coordenadas de la miniatura: (x, y, tolerancia).
    clicks: Vec<(u32, u32, u8)>,
    /// Se incrementa con cada clic para forzar el repintado de la textura.
    rev: u32,
}

impl AutoPreview {
    /// Miniatura con los recortes manuales aplicados.
    fn preview_image(&self) -> image::RgbaImage {
        let mut img = self.preview.clone();
        for &(x, y, tol) in &self.clicks {
            autodigitize::remove_region_at(&mut img, x, y, tol);
        }
        img
    }

    /// Imagen completa con los recortes manuales (coordenadas escaladas).
    fn full_image(&self) -> image::RgbaImage {
        let mut img = self.rgba.clone();
        let (pw, ph) = self.preview.dimensions();
        let (fw, fh) = img.dimensions();
        if pw == 0 || ph == 0 || fw == 0 || fh == 0 {
            return img;
        }
        let sx = fw as f32 / pw as f32;
        let sy = fh as f32 / ph as f32;
        for &(x, y, tol) in &self.clicks {
            let fx = (((x as f32 + 0.5) * sx) as u32).min(fw - 1);
            let fy = (((y as f32 + 0.5) * sy) as u32).min(fh - 1);
            autodigitize::remove_region_at(&mut img, fx, fy, tol);
        }
        img
    }
}

/// Primer grupo de pestañas libre (0-4) según los grupos ya usados.
fn primer_grupo_libre(usados: &[Option<u8>]) -> Option<u8> {
    (0u8..5).find(|g| usados.iter().all(|u| *u != Some(*g)))
}

struct App {
    screen: Screen,
    /// El splash ya se ha centrado en el monitor.
    splash_centered: bool,
    design: Option<design::Design>,
    viewer: Viewer,
    edit: EditState,
    /// Documentos abiertos que no están activos, en orden de pestaña.
    docs: Vec<Document>,
    /// Pestaña activa (0..doc_count).
    active_doc: usize,
    /// Nombre del documento activo (también viaja a `Design::name`).
    doc_name: String,
    /// Ruta del documento activo.
    doc_path: Option<std::path::PathBuf>,
    /// Longitud de la pila de deshacer al abrir/guardar el documento activo.
    saved_undo_len: usize,
    /// Revisión de edición de puntada al abrir/guardar el documento activo.
    saved_stitch_rev: usize,
    /// Cierre pendiente de confirmación (índice de pestaña).
    pending_close: Option<usize>,
    /// Cierre de todos los documentos pendiente de confirmación.
    pending_close_all: bool,
    lettering_text: String,
    /// Texto inicial del monograma (se conserva entre aperturas).
    monogram_text: String,
    /// Nombres del equipo, uno por línea.
    team_names: String,
    right_tab: usize,
    /// Contenido del docker derecho visible (la tira de iconos sigue siempre).
    right_open: bool,
    /// Grupos de barras de herramientas guardados.
    toolbar_groups: Vec<ToolbarGroup>,
    /// Diálogo de administración de grupos de barras.
    show_groups: bool,
    /// Nombre para guardar el grupo actual.
    group_name: String,
    /// Barra flotante de la paleta (grupo abierto y armado del cierre).
    flyout: FlyoutState,
    /// Grupo cuyo botón está pulsado y desde cuándo (pulsación larga).
    press_group: Option<usize>,
    press_time: f64,
    /// Grupo de la paleta que se abre al dibujarlo (capturas del manual).
    pending_flyout: Option<usize>,
    /// Desplazamiento fijo de la paleta izquierda (capturas del manual).
    toolbox_scroll: f32,
    /// Evita seleccionar la herramienta al soltar tras una pulsación larga.
    suppress_click: bool,
    zoom_pct: f32,
    /// Escala X/Y de la selección (%, se aplica como delta al cambiar).
    scale_x: f32,
    scale_y: f32,
    last_scale_x: f32,
    last_scale_y: f32,
    message: String,
    show_about: bool,
    /// Vista previa de impresión.
    show_print_preview: bool,
    /// Diálogo de opciones (unidades, bastidor, fondo).
    show_options: bool,
    /// Catálogo de bastidores.
    show_hoops: bool,
    /// Carta de hilos.
    show_palette: bool,
    /// Cartas de hilos reales y carta activa.
    charts: Vec<threads::Chart>,
    chart_idx: usize,
    /// Filtro de la carta de hilos (código o nombre).
    thread_query: String,
    /// Transformación numérica de la selección.
    show_transform: bool,
    /// Pegado con desplazamiento manual.
    show_paste_offset: bool,
    paste_dx: f32,
    paste_dy: f32,
    /// Diálogo de densidad de puntada.
    show_density: bool,
    /// Compensación de tracción (mm; positivo expande, negativo encoge).
    show_compensation: bool,
    comp_value: f32,
    /// Diálogo de desfases, contornos y borde.
    show_offsets: bool,
    /// Opciones de diseño inteligente / trazado de imágenes.
    show_autodigitize: bool,
    /// Última imagen elegida para trazar.
    auto_path: Option<std::path::PathBuf>,
    /// Imagen elegida con su miniatura para la vista previa.
    auto_preview: Option<AutoPreview>,
    /// Recortar el fondo de la imagen antes de vectorizarla.
    auto_remove_bg: bool,
    /// Tolerancia por canal del recorte de fondo (0–255).
    auto_bg_tolerance: u8,
    /// Ventana de foto-bordado (retrato con densidad variable).
    show_photo: bool,
    /// Foto elegida para el foto-bordado.
    photo_path: Option<std::path::PathBuf>,
    /// Miniatura de la foto elegida.
    photo_preview: Option<AutoPreview>,
    /// Ajustes del foto-bordado.
    photo_opts: photo::PhotoOptions,
    /// Formas que produjo el último análisis de la foto (0 = sin analizar).
    photo_shapes: usize,
    /// Ventana «Orden de puntada» (secuencia y sentido de costura).
    show_sequence: bool,
    /// Catálogo de telas automáticas.
    show_fabrics: bool,
    /// Catálogo de motivos de relleno/contorno.
    show_motifs: bool,
    motif_fill_sel: usize,
    motif_outline_sel: usize,
    /// Ventana de letras refinadas (kerning manual y ajustes de texto).
    show_letters: bool,
    letter_draft: LetterDraft,
    /// Ventana «Rellenar con texto» (plantilla desde una imagen).
    show_text_fill: bool,
    text_fill_text: String,
    text_fill_size: f32,
    text_fill_width: f32,
    text_fill_step: f32,
    text_fill_repeat: bool,
    /// Ventana de lentejuelas (forma, fijación y parámetros).
    show_sequins: bool,
    /// Tela seleccionada en el catálogo.
    fabric_idx: usize,
    /// Remate automático de inicio/fin.
    show_lock: bool,
    /// Diálogo de ángulo de puntada.
    show_angle: bool,
    /// Selección del formato de máquina de salida.
    show_format: bool,
    /// Reproductor de puntadas.
    show_player: bool,
    show_3d: bool,
    view3d: preview3d::View3D,
    /// División de ventana: segundo lienzo de la misma página.
    split_view: bool,
    viewer2: Viewer,
    /// Grupo de pestañas del documento activo (0–4).
    doc_group: Option<u8>,
    /// Ventana «Dividir en varios bastidores».
    show_split: bool,
    split_hoop: (f32, f32),
    split_overlap: f32,
    split_pattern: String,
    split_pieces: Vec<split::Piece>,
    split_cells: Option<split::Cells>,
    /// Diálogo de funciones (parada/recorte) y edición de la última.
    show_function: bool,
    function_index: usize,
    function_kind: usize,
    function_editing: bool,
    /// Calibración de pantalla (puntos por milímetro) y configuración del escáner.
    show_calibration: bool,
    calib_ppmm: f32,
    show_scanner: bool,
    scanner_name: String,
    scanner_dpi: u32,
    scanner_source: usize,
    /// Ventana «Más ventanas»: lista de documentos abiertos.
    show_windows: bool,
    /// Ventana «Conversión por lotes».
    show_batch: bool,
    batch_inputs: Vec<std::path::PathBuf>,
    batch_output: Option<std::path::PathBuf>,
    batch_format: String,
    batch_pattern: String,
    batch_split: bool,
    batch_hoop: (f32, f32),
    batch_overlap: f32,
    batch_rx: Option<std::sync::mpsc::Receiver<batch::BatchMsg>>,
    batch_log: Vec<String>,
    batch_done: usize,
    batch_total: usize,
    batch_running: bool,
    /// Administrador de estilos guardados.
    show_styles: bool,
    /// Administrador de alfabetos (fuentes incrustadas).
    show_fonts: bool,
    /// Repeticiones en cuadrícula de la selección.
    show_repeat: bool,
    /// Estilos guardados por el usuario.
    saved_styles: Vec<(String, ObjStyle)>,
    /// Visibilidad de la barra de galerías (Puntadas / Efectos).
    show_toolbar3: bool,
    /// Visibilidad de los grupos de la paleta Graphics Digitizing.
    show_graphics_palette: bool,
    /// Visibilidad de los grupos de la paleta Traditional Digitizing.
    show_traditional_palette: bool,
    /// Extensión de salida por defecto (dst, exp, pes, jef, vp3, xxx).
    output_format: String,
    /// Visibilidad de las barras y la paleta (menú Ventana).
    show_toolbar1: bool,
    show_toolbar2: bool,
    show_toolbox: bool,
    /// Valores del diálogo de transformación.
    xf_dx: f32,
    xf_dy: f32,
    xf_rot: f32,
    xf_scale: f32,
    /// Propiedades copiadas desde el último objeto (Hacer/Aplicar actuales).
    current_style: Option<ObjStyle>,
    /// Docker derecho «Propiedades de objeto» visible.
    show_props: bool,
    // Conexiones de máquina (F5)
    machines: Vec<machine::MachineConnection>,
    show_machines: bool,
    show_send: bool,
    send_sel: usize,
    send_msg: String,
    /// Envío en segundo plano; `None` si no hay ninguno activo.
    send_job: Option<SendJob>,
    /// Diseños esperando turno (multi-máquina).
    send_queue: SendQueue,
    /// La cola procesa automáticamente los pendientes.
    queue_running: bool,
    new_name: String,
    new_kind: usize,
    new_port: String,
    new_baud: usize,
    new_host: String,
    new_tcpport: String,
    new_folder: String,
    /// Índice en `machine::FORMATS` para la conexión nueva.
    new_format: usize,
    tex_splash: Option<egui::TextureHandle>,
    tex_logo: Option<egui::TextureHandle>,
    /// Logo transparente y adornos de la pantalla de inicio.
    home_art: HomeArt,
    /// Diseños abiertos recientemente (con miniatura cacheada).
    recent: Vec<recent::Entry>,
    /// Texturas de las miniaturas ya subidas a la GPU.
    recent_tex: std::collections::HashMap<std::path::PathBuf, egui::TextureHandle>,
    /// Iconos de la paleta de herramientas (clave = nombre de archivo sin extensión).
    icons: std::collections::HashMap<&'static str, egui::TextureHandle>,
    /// Tema oscuro de la interfaz (el lienzo conserva su color de tela).
    dark: bool,
    /// Último tema aplicado a egui, para no reasignar los `Visuals` cada frame.
    theme_applied: bool,
}

/// PNG 64×64 incrustado para cada icono de herramienta.
fn icon_bytes(key: &str) -> &'static [u8] {
    match key {
        "tool-select" => include_bytes!("../assets/brand/toolbox/tool-select.png"),
        "tool-reforma" => include_bytes!("../assets/brand/toolbox/tool-reforma.png"),
        "tool-zoom" => include_bytes!("../assets/brand/toolbox/tool-zoom.png"),
        "tool-pan" => include_bytes!("../assets/brand/toolbox/tool-pan.png"),
        "tool-run" => include_bytes!("../assets/brand/toolbox/tool-run.png"),
        "tool-triple" => include_bytes!("../assets/brand/toolbox/tool-triple.png"),
        "tool-bean" => include_bytes!("../assets/brand/toolbox/tool-bean.png"),
        "tool-satin" => include_bytes!("../assets/brand/toolbox/tool-satin.png"),
        "tool-fringe" => include_bytes!("../assets/brand/toolbox/tool-fringe.png"),
        "tool-inputa" => include_bytes!("../assets/brand/toolbox/tool-inputa.png"),
        "tool-inputb" => include_bytes!("../assets/brand/toolbox/tool-inputb.png"),
        "tool-inputc" => include_bytes!("../assets/brand/toolbox/tool-inputc.png"),
        "tool-fill" => include_bytes!("../assets/brand/toolbox/tool-fill.png"),
        "tool-polygon" => include_bytes!("../assets/brand/toolbox/tool-polygon.png"),
        "tool-circle" => include_bytes!("../assets/brand/toolbox/tool-circle.png"),
        "tool-ellipse" => include_bytes!("../assets/brand/toolbox/tool-ellipse.png"),
        "tool-rect" => include_bytes!("../assets/brand/toolbox/tool-rect.png"),
        "tool-rounded-rect" => include_bytes!("../assets/brand/toolbox/tool-rounded-rect.png"),
        "tool-diamond" => include_bytes!("../assets/brand/toolbox/tool-diamond.png"),
        "tool-hexagon" => include_bytes!("../assets/brand/toolbox/tool-hexagon.png"),
        "tool-triangle" => include_bytes!("../assets/brand/toolbox/tool-triangle.png"),
        "tool-star" => include_bytes!("../assets/brand/toolbox/tool-star.png"),
        "tool-heart" => include_bytes!("../assets/brand/toolbox/tool-heart.png"),
        "tool-cross" => include_bytes!("../assets/brand/toolbox/tool-cross.png"),
        "tool-arc" => include_bytes!("../assets/brand/toolbox/tool-arc.png"),
        "tool-lettering" => include_bytes!("../assets/brand/toolbox/tool-lettering.png"),
        "tool-picker" => include_bytes!("../assets/brand/toolbox/tool-picker.png"),
        "tool-freehand-select" => include_bytes!("../assets/brand/toolbox/tool-freehand-select.png"),
        "tool-select-current" => include_bytes!("../assets/brand/toolbox/tool-select-current.png"),
        "tool-polygon-select" => include_bytes!("../assets/brand/toolbox/tool-polygon-select.png"),
        "tool-polyline-select" => include_bytes!("../assets/brand/toolbox/tool-polyline-select.png"),
        "tool-show-nodes" => include_bytes!("../assets/brand/toolbox/tool-show-nodes.png"),
        "tool-show-bezier" => include_bytes!("../assets/brand/toolbox/tool-show-bezier.png"),
        "tool-show-angles" => include_bytes!("../assets/brand/toolbox/tool-show-angles.png"),
        "tool-show-entryexit" => include_bytes!("../assets/brand/toolbox/tool-show-entryexit.png"),
        "tool-stitch-edit" => include_bytes!("../assets/brand/toolbox/tool-stitch-edit.png"),
        "tool-keep-last" => include_bytes!("../assets/brand/toolbox/tool-keep-last.png"),
        "tool-omit-last" => include_bytes!("../assets/brand/toolbox/tool-omit-last.png"),
        "tool-team-names" => include_bytes!("../assets/brand/toolbox/tool-team-names.png"),
        "tool-monogram" => include_bytes!("../assets/brand/toolbox/tool-monogram.png"),
        "tool-buttonhole" => include_bytes!("../assets/brand/toolbox/tool-buttonhole.png"),
        "tool-laydown" => include_bytes!("../assets/brand/toolbox/tool-laydown.png"),
        "tool-offset-simple" => include_bytes!("../assets/brand/toolbox/tool-offset-simple.png"),
        "tool-offset-outlines" => include_bytes!("../assets/brand/toolbox/tool-offset-outlines.png"),
        "tool-offset-open" => include_bytes!("../assets/brand/toolbox/tool-offset-open.png"),
        "tool-border" => include_bytes!("../assets/brand/toolbox/tool-border.png"),
        "tool-blend" => include_bytes!("../assets/brand/toolbox/tool-blend.png"),
        "tool-auto-digitizing" => include_bytes!("../assets/brand/toolbox/tool-auto-digitizing.png"),
        "tool-envelope" => include_bytes!("../assets/brand/toolbox/tool-envelope.png"),
        "tool-shaping" => include_bytes!("../assets/brand/toolbox/tool-shaping.png"),
        "tool-mirror-merge" => include_bytes!("../assets/brand/toolbox/tool-mirror-merge.png"),
        "tool-stitch-angle" => include_bytes!("../assets/brand/toolbox/tool-stitch-angle.png"),
        "tool-add-hole" => include_bytes!("../assets/brand/toolbox/tool-add-hole.png"),
        "tool-remove-holes" => include_bytes!("../assets/brand/toolbox/tool-remove-holes.png"),
        "tool-fill-holes" => include_bytes!("../assets/brand/toolbox/tool-fill-holes.png"),
        "tool-freehand-open" => include_bytes!("../assets/brand/toolbox/tool-freehand-open.png"),
        "tool-freehand-closed" => include_bytes!("../assets/brand/toolbox/tool-freehand-closed.png"),
        "docker-properties" => include_bytes!("../assets/brand/toolbox/docker-properties.png"),
        "docker-objects" => include_bytes!("../assets/brand/toolbox/docker-objects.png"),
        "docker-threads" => include_bytes!("../assets/brand/toolbox/docker-threads.png"),
        "docker-clipart" => include_bytes!("../assets/brand/toolbox/docker-clipart.png"),
        "action-delete" => include_bytes!("../assets/brand/toolbox/action-delete.png"),
        "cw-add-thread" => include_bytes!("../assets/brand/toolbox/cw-add-thread.png"),
        "cw-remove-thread" => include_bytes!("../assets/brand/toolbox/cw-remove-thread.png"),
        "cw-duplicate" => include_bytes!("../assets/brand/toolbox/cw-duplicate.png"),
        "cw-delete" => include_bytes!("../assets/brand/toolbox/cw-delete.png"),
        "tab-document" => include_bytes!("../assets/brand/toolbox/tab-document.png"),
        "panel-close" => include_bytes!("../assets/brand/toolbox/panel-close.png"),
        "tb-new" => include_bytes!("../assets/brand/toolbox/tb-new.png"),
        "tb-open" => include_bytes!("../assets/brand/toolbox/tb-open.png"),
        "tb-save" => include_bytes!("../assets/brand/toolbox/tb-save.png"),
        "tb-print" => include_bytes!("../assets/brand/toolbox/tb-print.png"),
        "tb-cut" => include_bytes!("../assets/brand/toolbox/tb-cut.png"),
        "tb-copy" => include_bytes!("../assets/brand/toolbox/tb-copy.png"),
        "tb-paste" => include_bytes!("../assets/brand/toolbox/tb-paste.png"),
        "tb-undo" => include_bytes!("../assets/brand/toolbox/tb-undo.png"),
        "tb-redo" => include_bytes!("../assets/brand/toolbox/tb-redo.png"),
        "tb-send" => include_bytes!("../assets/brand/toolbox/tb-send.png"),
        "tb-rotate-left" => include_bytes!("../assets/brand/toolbox/tb-rotate-left.png"),
        "tb-rotate-right" => include_bytes!("../assets/brand/toolbox/tb-rotate-right.png"),
        "tb-skew-left" => include_bytes!("../assets/brand/toolbox/tb-skew-left.png"),
        "tb-skew-right" => include_bytes!("../assets/brand/toolbox/tb-skew-right.png"),
        "tb-units" => include_bytes!("../assets/brand/toolbox/tb-units.png"),
        _ => &[],
    }
}

const TOOL_ICON_KEYS: &[&str] = &[
    "tool-select", "tool-reforma", "tool-zoom", "tool-pan", "tool-run", "tool-triple", "tool-bean",
    "tool-satin", "tool-fringe", "tool-inputa", "tool-inputb", "tool-inputc", "tool-fill",
    "tool-polygon", "tool-circle", "tool-ellipse", "tool-rect", "tool-rounded-rect",
    "tool-diamond", "tool-hexagon", "tool-triangle", "tool-star", "tool-heart", "tool-cross",
    "tool-arc", "tool-lettering", "tool-picker",
    "tool-freehand-select", "tool-select-current", "tool-polygon-select", "tool-polyline-select",
    "tool-show-nodes", "tool-show-bezier", "tool-show-angles", "tool-show-entryexit",
    "tool-stitch-edit", "tool-keep-last", "tool-omit-last",
    "tool-team-names", "tool-monogram", "tool-buttonhole", "tool-laydown",
    "tool-offset-simple", "tool-offset-outlines", "tool-offset-open", "tool-border", "tool-blend",
    "tool-auto-digitizing", "tool-envelope", "tool-shaping", "tool-mirror-merge",
    "tool-stitch-angle", "tool-add-hole", "tool-remove-holes", "tool-fill-holes",
    "tool-freehand-open", "tool-freehand-closed",
    "docker-properties", "docker-objects", "docker-threads", "docker-clipart",
    "action-delete", "cw-add-thread", "cw-remove-thread", "cw-duplicate", "cw-delete",
    "tab-document", "panel-close",
    "tb-new", "tb-open", "tb-save", "tb-print", "tb-cut", "tb-copy", "tb-paste",
    "tb-undo", "tb-redo", "tb-send", "tb-rotate-left", "tb-rotate-right",
    "tb-skew-left", "tb-skew-right", "tb-units",
];

/// Decodifica un PNG incrustado y lo sube como textura de egui.
fn load_png_texture(ctx: &egui::Context, bytes: &[u8], name: &str) -> egui::TextureHandle {
    let img = image::load_from_memory(bytes).expect(t("PNG de marca")).to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    ctx.load_texture(
        name,
        egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw()),
        egui::TextureOptions::LINEAR,
    )
}

// ── Paleta del tema ──────────────────────────────────────────────
// El lienzo conserva su color de tela en ambos temas; solo cambian las
// barras, los docks y las ventanas.

fn theme_chrome(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(0x2A, 0x2C, 0x30)
    } else {
        CANVAS_CHROME
    }
}

fn theme_border(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(0x4A, 0x4D, 0x52)
    } else {
        CHROME_BORDER
    }
}

fn theme_panel(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(0x24, 0x26, 0x2A)
    } else {
        Color32::from_rgb(0xF7, 0xF8, 0xFA)
    }
}

fn theme_card(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(0x30, 0x33, 0x39)
    } else {
        Color32::from_rgb(0xF4, 0xF6, 0xF8)
    }
}

fn theme_hover(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(0x3A, 0x40, 0x48)
    } else {
        Color32::from_rgb(0xE4, 0xEC, 0xF6)
    }
}

fn theme_selected(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(0x2F, 0x4A, 0x6A)
    } else {
        Color32::from_rgb(0xCC, 0xE0, 0xF5)
    }
}

fn theme_fg(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(0xD8, 0xDA, 0xDF)
    } else {
        Color32::from_rgb(0x40, 0x40, 0x40)
    }
}

/// Color del estado de un ítem de la cola, legible en ambos temas.
fn queue_state_color(state: QueueState, dark: bool) -> Color32 {
    match state {
        QueueState::Pending => {
            if dark {
                Color32::from_rgb(0xB0, 0xB3, 0xB8)
            } else {
                Color32::from_rgb(0x60, 0x60, 0x60)
            }
        }
        QueueState::Sending => {
            if dark {
                Color32::from_rgb(0x6F, 0xA8, 0xF0)
            } else {
                BTN_BLUE
            }
        }
        QueueState::Done => {
            if dark {
                Color32::from_rgb(0x6F, 0xD0, 0x7A)
            } else {
                Color32::from_rgb(0x1E, 0x7A, 0x30)
            }
        }
        QueueState::Failed => {
            if dark {
                Color32::from_rgb(0xFF, 0x8A, 0x7A)
            } else {
                Color32::from_rgb(0xB0, 0x30, 0x20)
            }
        }
        QueueState::Cancelled => {
            if dark {
                Color32::from_rgb(0xA8, 0xAB, 0xB2)
            } else {
                Color32::from_rgb(0x80, 0x80, 0x80)
            }
        }
    }
}

impl App {
    // ── Tema (claro/oscuro) ────────────────────────────────────────

    /// Aplica los `Visuals` de egui cuando cambia el tema. Se llama al inicio
    /// del frame para que menús, ventanas y widgets usen el tema vigente.
    fn apply_theme(&mut self, ctx: &egui::Context) {
        if self.theme_applied == self.dark {
            return;
        }
        let mut visuals = if self.dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        visuals.panel_fill = self.panel_bg();
        visuals.window_fill = self.panel_bg();
        visuals.faint_bg_color = self.card_bg();
        // Sin esto, títulos de ventana y etiquetas por defecto quedan grises
        // sobre el fondo oscuro (egui usa un gris muy apagado).
        visuals.override_text_color = if self.dark {
            Some(theme_fg(true))
        } else {
            None
        };
        ctx.set_visuals(visuals);
        self.theme_applied = self.dark;
    }

    /// Fondo de barras, paletas y docks.
    fn chrome(&self) -> Color32 {
        theme_chrome(self.dark)
    }

    /// Bordes y separadores de las barras.
    fn chrome_border(&self) -> Color32 {
        theme_border(self.dark)
    }

    /// Fondo de ventanas y del docker de propiedades.
    fn panel_bg(&self) -> Color32 {
        theme_panel(self.dark)
    }

    /// Fondo de tarjetas y muestras.
    fn card_bg(&self) -> Color32 {
        theme_card(self.dark)
    }

    /// Fondo de un botón bajo el puntero.
    fn hover_bg(&self) -> Color32 {
        theme_hover(self.dark)
    }

    /// Fondo de la herramienta o pestaña activa.
    fn selected_bg(&self) -> Color32 {
        theme_selected(self.dark)
    }

    /// Texto secundario sobre las barras.
    fn label_fg(&self) -> Color32 {
        theme_fg(self.dark)
    }

    // ── Documentos y pestañas ──────────────────────────────────────

    /// Número de documentos abiertos (incluye el activo).
    fn doc_count(&self) -> usize {
        self.docs.len() + 1
    }

    /// Índice en `docs` de una pestaña que no es la activa.
    fn inactive_index(&self, tab: usize) -> usize {
        if tab < self.active_doc {
            tab
        } else {
            tab - 1
        }
    }

    /// El documento activo tiene cambios sin guardar.
    fn doc_is_dirty(&self) -> bool {
        self.edit.undo.len() != self.saved_undo_len
            || self.edit.stitch_rev != self.saved_stitch_rev
    }

    /// El documento activo está en blanco y sin historial.
    fn doc_is_pristine(&self) -> bool {
        self.design.is_none() && self.edit.objects.is_empty() && self.edit.undo.is_empty()
    }

    /// Nombre visible de una pestaña.
    fn tab_name(&self, tab: usize) -> String {
        if tab == self.active_doc {
            self.doc_name.clone()
        } else {
            self.docs[self.inactive_index(tab)].name.clone()
        }
    }

    /// ¿La pestaña tiene cambios sin guardar?
    fn tab_is_dirty(&self, tab: usize) -> bool {
        if tab == self.active_doc {
            self.doc_is_dirty()
        } else {
            self.docs[self.inactive_index(tab)].is_dirty()
        }
    }

    /// Ruta del archivo de una pestaña, si la tiene.
    fn tab_path(&self, tab: usize) -> Option<std::path::PathBuf> {
        if tab == self.active_doc {
            self.doc_path.clone()
        } else {
            self.docs[self.inactive_index(tab)].path.clone()
        }
    }

    /// Grupo de color de una pestaña.
    fn tab_group(&self, tab: usize) -> Option<u8> {
        if tab == self.active_doc {
            self.doc_group
        } else {
            self.docs
                .get(self.inactive_index(tab))
                .and_then(|d| d.group)
        }
    }

    fn set_tab_group(&mut self, tab: usize, group: Option<u8>) {
        if tab == self.active_doc {
            self.doc_group = group;
        } else {
            let i = self.inactive_index(tab);
            if let Some(d) = self.docs.get_mut(i) {
                d.group = group;
            }
        }
    }

    /// Primer grupo de pestañas (0-4) que no usa ningún documento.
    fn next_free_group(&self) -> Option<u8> {
        let used: Vec<Option<u8>> = (0..self.doc_count()).map(|t| self.tab_group(t)).collect();
        primer_grupo_libre(&used)
    }

    /// Mete la pestaña activa en un grupo nuevo (el primero libre).
    fn new_tab_group(&mut self) {
        let name = self.tab_name(self.active_doc);
        match self.next_free_group() {
            Some(g) => {
                self.set_tab_group(self.active_doc, Some(g));
                self.message = tf("Pestaña «{}» en el grupo {}", &[&format!("{name:}"), &format!("{:}", g + 1)]);
            }
            None => {
                self.message = t("No quedan grupos libres (máximo 5).").into();
            }
        }
    }

    /// Mueve la pestaña activa a un grupo concreto (o la saca de todos).
    fn move_tab_group(&mut self, group: Option<u8>) {
        let name = self.tab_name(self.active_doc);
        self.set_tab_group(self.active_doc, group);
        self.message = match group {
            Some(g) => tf("Pestaña «{}» movida al grupo {}", &[&format!("{name:}"), &format!("{:}", g + 1)]),
            None => tf("Pestaña «{}» fuera de los grupos", &[&format!("{name:}")]),
        };
    }

    /// Pestaña que tiene abierto ese archivo (evita duplicados).
    fn find_doc_by_path(&self, path: &std::path::Path) -> Option<usize> {
        if self.doc_path.as_deref() == Some(path) {
            return Some(self.active_doc);
        }
        self.docs
            .iter()
            .position(|d| d.path.as_deref() == Some(path))
            .map(|i| if i < self.active_doc { i } else { i + 1 })
    }

    fn take_active_doc(&mut self) -> Document {
        Document {
            name: std::mem::take(&mut self.doc_name),
            edit: std::mem::take(&mut self.edit),
            design: self.design.take(),
            viewer: std::mem::take(&mut self.viewer),
            path: self.doc_path.take(),
            saved_undo_len: self.saved_undo_len,
            saved_stitch_rev: self.saved_stitch_rev,
            group: self.doc_group,
        }
    }

    fn put_active_doc(&mut self, doc: Document) {
        self.doc_name = doc.name;
        self.edit = doc.edit;
        self.design = doc.design;
        self.viewer = doc.viewer;
        self.doc_path = doc.path;
        self.saved_undo_len = doc.saved_undo_len;
        self.saved_stitch_rev = doc.saved_stitch_rev;
        self.doc_group = doc.group;
        self.flyout.close();
        self.press_group = None;
        self.suppress_click = false;
    }

    /// Cambia a otra pestaña conservando el orden de todas ellas.
    fn switch_doc(&mut self, target: usize) {
        if target >= self.doc_count() || target == self.active_doc {
            return;
        }
        let old = self.active_doc;
        let current = self.take_active_doc();
        let src = if target < old { target } else { target - 1 };
        let next = self.docs.remove(src);
        let insert = if target > old { old } else { old - 1 };
        self.docs.insert(insert, current);
        self.put_active_doc(next);
        self.active_doc = target;
        self.message = tf("Documento activo: {}", &[&format!("{:}", self.doc_name)]);
    }

    /// Nombre para el siguiente documento en blanco.
    fn next_blank_name(&self) -> String {
        let prefijo = format!("{} ", t("Diseño"));
        let n = self
            .docs
            .iter()
            .filter(|d| d.name.starts_with(&prefijo))
            .count()
            + usize::from(self.doc_name.starts_with(&prefijo));
        tf("Diseño {}", &[&format!("{:}", n + 1)])
    }

    /// Añade un documento al final de la tira de pestañas y lo activa.
    fn add_document(&mut self, doc: Document) {
        if self.doc_is_pristine() && self.docs.is_empty() {
            self.put_active_doc(doc);
            self.active_doc = 0;
            return;
        }
        let old = self.active_doc;
        let current = self.take_active_doc();
        self.docs.insert(old, current);
        self.put_active_doc(doc);
        self.active_doc = self.docs.len();
    }

    /// Crea una pestaña nueva (reutiliza la actual si está en blanco).
    fn new_document(&mut self) {
        if self.doc_is_pristine() {
            // Un documento en blanco puede tener una imagen de referencia:
            // «Nuevo» también debe quitarla y dejar el lienzo limpio.
            self.viewer.bitmap = None;
            self.viewer.vectors.clear();
            self.viewer.show_vectors = false;
            self.edit.selected.clear();
            self.edit.pending.clear();
            self.edit.clipboard.clear();
            self.viewer.prev_view = None;
            self.message = t("Documento nuevo").into();
            return;
        }
        let name = self.next_blank_name();
        self.add_document(Document::blank(name.clone()));
        self.message = tf("Nuevo documento: {}", &[&format!("{name:}")]);
    }

    /// Documento activo en blanco (al cerrar la única pestaña).
    fn reset_active_blank(&mut self) {
        let name = if self.docs.is_empty() {
            t("Diseño 1").to_string()
        } else {
            self.next_blank_name()
        };
        self.doc_name = name;
        self.doc_path = None;
        self.saved_undo_len = 0;
        self.saved_stitch_rev = 0;
        self.edit = EditState::default();
        self.design = None;
        self.viewer = Viewer::default();
    }

    /// Cierra una pestaña; si es la única, deja un documento en blanco.
    fn close_doc(&mut self, tab: usize) {
        let total = self.doc_count();
        if tab >= total {
            return;
        }
        if tab != self.active_doc {
            let src = self.inactive_index(tab);
            self.docs.remove(src);
            if tab < self.active_doc {
                self.active_doc -= 1;
            }
            self.message = t("Documento cerrado").into();
            return;
        }
        if total == 1 {
            self.reset_active_blank();
            self.message = t("Documento nuevo").into();
            return;
        }
        let old = self.active_doc;
        let target = if old + 1 < total { old + 1 } else { old - 1 };
        let _ = self.take_active_doc();
        let src = if target < old { target } else { target - 1 };
        let next = self.docs.remove(src);
        self.put_active_doc(next);
        self.active_doc = if target > old { target - 1 } else { target };
        self.message = tf("Documento cerrado. Activo: {}", &[&format!("{:}", self.doc_name)]);
    }

    fn close_all_docs(&mut self) {
        self.docs.clear();
        self.active_doc = 0;
        self.reset_active_blank();
        self.message = t("Todos los documentos cerrados").into();
    }

    /// Cierra una pestaña pidiendo confirmación solo si hay cambios.
    fn request_close(&mut self, tab: usize) {
        if tab >= self.doc_count() {
            return;
        }
        if self.tab_is_dirty(tab) {
            self.pending_close = Some(tab);
            self.pending_close_all = false;
        } else {
            self.close_doc(tab);
        }
    }

    fn request_close_all(&mut self) {
        let any_dirty = self.doc_is_dirty() || self.docs.iter().any(Document::is_dirty);
        if any_dirty {
            self.pending_close = None;
            self.pending_close_all = true;
        } else {
            self.close_all_docs();
        }
    }

    /// Recompila el documento activo conservando su nombre. Los ajustes
    /// manuales de puntadas (herramienta de edición) se descartan porque
    /// dejan de corresponder con los objetos: se avisa y se olvida el
    /// historial de puntadas.
    fn recompile(&mut self) {
        let had_manual = self.edit.stitch_rev != 0
            || !self.edit.stitch_undo.is_empty()
            || !self.edit.stitch_redo.is_empty();
        // Las paradas/recortes insertados por el usuario viven fuera de los
        // objetos; se conservan (y se recortan si cambia el número de puntadas).
        let functions = self
            .design
            .as_ref()
            .map(|d| d.functions.clone())
            .unwrap_or_default();
        let mut compiled = design::compile_objects(&self.edit.objects, &self.doc_name);
        compiled.functions = functions;
        compiled.clamp_functions();
        self.design = Some(compiled);
        if had_manual {
            self.edit.stitch_undo.clear();
            self.edit.stitch_redo.clear();
            self.edit.stitch_sel = None;
            self.edit.stitch_drag = None;
            self.edit.stitch_rev = 0;
            self.message =
                t("Diseño regenerado: se descartaron los ajustes manuales de puntadas").into();
        }
    }

    /// Aplica una operación de la herramienta de edición de puntadas.
    /// El historial (deshacer/rehacer) vive en `EditState` y las estadísticas
    /// se recalculan tras mover o borrar.
    fn apply_stitch_action(&mut self, action: viewer::StitchAction) {
        let Some(d) = self.design.as_mut() else { return };
        let mut stats_dirty = false;
        match action {
            viewer::StitchAction::BeginDrag(i) => {
                self.edit.stitch_undo.push(d.stitches.clone());
                if self.edit.stitch_undo.len() > 80 {
                    self.edit.stitch_undo.remove(0);
                }
                self.edit.stitch_redo.clear();
                self.edit.stitch_rev = self.edit.stitch_rev.wrapping_add(1);
                self.edit.stitch_sel = Some(i);
            }
            viewer::StitchAction::Move(i, x, y) => {
                if let Some(st) = d.stitches.get_mut(i) {
                    st.x = x;
                    st.y = y;
                    self.edit.stitch_sel = Some(i);
                }
            }
            viewer::StitchAction::EndDrag => {
                stats_dirty = true;
            }
            viewer::StitchAction::Delete(i) => {
                if i < d.stitches.len() {
                    self.edit.stitch_undo.push(d.stitches.clone());
                    if self.edit.stitch_undo.len() > 80 {
                        self.edit.stitch_undo.remove(0);
                    }
                    self.edit.stitch_redo.clear();
                    d.stitches.remove(i);
                    self.edit.stitch_rev = self.edit.stitch_rev.wrapping_add(1);
                    self.edit.stitch_sel = None;
                    self.edit.stitch_drag = None;
                    self.edit.stitch_drag_moved = false;
                    stats_dirty = true;
                }
            }
            viewer::StitchAction::Undo => {
                if let Some(prev) = self.edit.stitch_undo.pop() {
                    self.edit.stitch_redo.push(std::mem::replace(&mut d.stitches, prev));
                    self.edit.stitch_rev = self.edit.stitch_rev.wrapping_add(1);
                    self.edit.stitch_sel = None;
                    self.edit.stitch_drag = None;
                    self.edit.stitch_drag_moved = false;
                    stats_dirty = true;
                }
            }
            viewer::StitchAction::Redo => {
                if let Some(next) = self.edit.stitch_redo.pop() {
                    self.edit.stitch_undo.push(std::mem::replace(&mut d.stitches, next));
                    self.edit.stitch_rev = self.edit.stitch_rev.wrapping_add(1);
                    self.edit.stitch_sel = None;
                    self.edit.stitch_drag = None;
                    self.edit.stitch_drag_moved = false;
                    stats_dirty = true;
                }
            }
        }
        if stats_dirty {
            design::recompute_stats(d);
        }
    }

    /// Añade puntadas al final del diseño (desplazamientos en mm respecto a la
    /// última puntada). `extra` lleva (dx, dy, salto). Devuelve si cambió algo.
    fn push_end_stitches(&mut self, extra: &[(f32, f32, bool)]) -> bool {
        let Some(last) = self.design.as_ref().and_then(|d| d.stitches.last()) else {
            self.message = t("El diseño no tiene puntadas").into();
            return false;
        };
        let (bx, by, color) = (last.x, last.y, last.color);
        let Some(d) = self.design.as_mut() else {
            return false;
        };
        self.edit.stitch_undo.push(d.stitches.clone());
        if self.edit.stitch_undo.len() > 80 {
            self.edit.stitch_undo.remove(0);
        }
        self.edit.stitch_redo.clear();
        for &(dx, dy, jump) in extra {
            d.stitches.push(design::Stitch {
                x: bx + dx,
                y: by + dy,
                color,
                jump,
            });
        }
        design::recompute_stats(d);
        self.edit.stitch_rev = self.edit.stitch_rev.wrapping_add(1);
        true
    }

    /// Ajusta el gráfico de referencia al área del diseño (o al bastidor).
    fn fit_bitmap_to_design(&mut self) {
        if self.viewer.bitmap.is_none() {
            self.message = t("No hay gráfico de referencia").into();
            return;
        }
        let mut lo = (f32::MAX, f32::MAX);
        let mut hi = (f32::MIN, f32::MIN);
        for o in &self.edit.objects {
            if let Some((a, b)) = viewer::object_bbox(o) {
                lo.0 = lo.0.min(a.0.min(b.0));
                lo.1 = lo.1.min(a.1.min(b.1));
                hi.0 = hi.0.max(a.0.max(b.0));
                hi.1 = hi.1.max(a.1.max(b.1));
            }
        }
        let (cx, cy, bw, bh) = if hi.0 > lo.0 && hi.1 > lo.1 {
            (
                (lo.0 + hi.0) * 0.5,
                (lo.1 + hi.1) * 0.5,
                hi.0 - lo.0,
                hi.1 - lo.1,
            )
        } else {
            (0.0, 0.0, self.viewer.hoop.0 * 0.8, self.viewer.hoop.1 * 0.8)
        };
        let bm = self.viewer.bitmap.as_mut().unwrap();
        let aspect = (bm.size_mm.0 / bm.size_mm.1.max(0.01)).max(0.01);
        let (w, h) = if bw / bh.max(0.01) > aspect {
            (bh * aspect, bh)
        } else {
            (bw, bw / aspect)
        };
        bm.size_mm = (w.max(1.0), h.max(1.0));
        bm.center = (cx, cy);
        self.message = tf("Gráfico ajustado al diseño ({} × {} mm)", &[&format!("{w:.0}"), &format!("{h:.0}")]);
    }

    /// Traza el gráfico de referencia actual, o abre el diálogo si no hay uno.
    fn trace_reference(&mut self) {
        match self.viewer.bitmap.as_ref().and_then(|b| b.path.clone()) {
            Some(path) => {
                self.auto_path = Some(path);
                self.trace_auto_path();
            }
            None if self.viewer.bitmap.is_some() => {
                self.message =
                    t("El gráfico no guarda su ruta original; vuelve a importarlo").into();
            }
            None => self.auto_digitize_dialog(),
        }
    }

    /// Carga el diseño de ejemplo como documento activo.
    fn set_sample_design(&mut self) {
        let d = design::sample_design();
        self.doc_name = d.name.clone();
        self.doc_path = None;
        self.design = Some(d);
        self.edit.objects.clear();
        self.edit.pending.clear();
        self.edit.selected.clear();
        self.edit.undo.clear();
        self.edit.redo.clear();
        self.edit.clipboard.clear();
        self.edit.drag_start = None;
        self.edit.drag_cur = None;
        self.edit.freehand.clear();
        self.edit.stitch_sel = None;
        self.edit.stitch_drag = None;
        self.edit.stitch_undo.clear();
        self.edit.stitch_redo.clear();
        self.edit.stitch_rev = 0;
        self.saved_undo_len = 0;
        self.saved_stitch_rev = 0;
        self.viewer.reset();
    }

    /// Atajos de documentos: Ctrl+T nuevo, Ctrl+W cerrar, Ctrl+Tab siguiente.
    fn handle_doc_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.memory(|m| m.focused().is_some()) {
            return;
        }
        let (new_tab, close_tab, next_tab) = ctx.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::CTRL, egui::Key::T),
                i.consume_key(egui::Modifiers::CTRL, egui::Key::W),
                i.consume_key(egui::Modifiers::CTRL, egui::Key::Tab),
            )
        });
        if new_tab {
            self.new_document();
        }
        if close_tab {
            let active = self.active_doc;
            self.request_close(active);
        }
        if next_tab {
            let total = self.doc_count();
            if total > 1 {
                self.switch_doc((self.active_doc + 1) % total);
            }
        }
    }

    /// Devuelve (y cachea) la textura de una miniatura reciente.
    fn recent_thumb(
        &mut self,
        ctx: &egui::Context,
        path: &std::path::Path,
        png: Option<&[u8]>,
    ) -> Option<egui::TextureHandle> {
        if let Some(t) = self.recent_tex.get(path) {
            return Some(t.clone());
        }
        let img = image::load_from_memory(png?).ok()?.to_rgba8();
        let size = [img.width() as usize, img.height() as usize];
        let tex = ctx.load_texture(
            format!("recent:{}", path.display()),
            egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw()),
            egui::TextureOptions::LINEAR,
        );
        self.recent_tex.insert(path.to_path_buf(), tex.clone());
        Some(tex)
    }

    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        Self {
            screen: Screen::Splash {
                start: std::time::Instant::now(),
            },
            splash_centered: false,
            design: None,
            viewer: Viewer::default(),
            edit: EditState::default(),
            docs: Vec::new(),
            active_doc: 0,
            doc_name: t("Diseño 1").into(),
            doc_path: None,
            saved_undo_len: 0,
            saved_stitch_rev: 0,
            pending_close: None,
            pending_close_all: false,
            lettering_text: String::new(),
            monogram_text: "A".into(),
            team_names: t("ANA\nLUIS\nMARTA").into(),
            right_tab: 0,
            right_open: true,
            toolbar_groups: vec![
                ToolbarGroup {
                    name: t("Digitalizar").into(),
                    toolbar1: true,
                    toolbar2: true,
                    toolbox: true,
                    toolbar3: true,
                    graphics: true,
                    traditional: false,
                    props: true,
                    builtin: true,
                },
                ToolbarGroup {
                    name: t("Editar").into(),
                    toolbar1: true,
                    toolbar2: true,
                    toolbox: true,
                    toolbar3: false,
                    graphics: false,
                    traditional: false,
                    props: true,
                    builtin: true,
                },
                ToolbarGroup {
                    name: t("Lettering").into(),
                    toolbar1: true,
                    toolbar2: true,
                    toolbox: true,
                    toolbar3: true,
                    graphics: false,
                    traditional: true,
                    props: true,
                    builtin: true,
                },
                ToolbarGroup {
                    name: t("Todo").into(),
                    toolbar1: true,
                    toolbar2: true,
                    toolbox: true,
                    toolbar3: true,
                    graphics: true,
                    traditional: true,
                    props: true,
                    builtin: true,
                },
            ],
            show_groups: false,
            group_name: String::new(),
            flyout: FlyoutState::new(),
            pending_flyout: None,
            toolbox_scroll: 0.0,
            press_group: None,
            press_time: 0.0,
            suppress_click: false,
            zoom_pct: 100.0,
            scale_x: 100.0,
            scale_y: 100.0,
            last_scale_x: 100.0,
            last_scale_y: 100.0,
            message: String::new(),
            show_about: false,
            show_print_preview: false,
            show_options: false,
            show_hoops: false,
            show_palette: false,
            charts: threads::charts(),
            chart_idx: 0,
            thread_query: String::new(),
            show_transform: false,
            show_paste_offset: false,
            paste_dx: 10.0,
            paste_dy: -10.0,
            show_density: false,
            show_compensation: false,
            comp_value: 0.2,
            show_offsets: false,
            show_autodigitize: false,
            auto_path: None,
            auto_preview: None,
            auto_remove_bg: true,
            auto_bg_tolerance: 24,
            show_photo: false,
            photo_path: None,
            photo_preview: None,
            photo_opts: photo::PhotoOptions::default(),
            photo_shapes: 0,
            show_sequence: false,
            show_fabrics: false,
            show_motifs: false,
            motif_fill_sel: 0,
            motif_outline_sel: 0,
            show_letters: false,
            letter_draft: LetterDraft::default(),
            show_text_fill: false,
            text_fill_text: t("TEXTO").into(),
            text_fill_size: 7.0,
            text_fill_width: 80.0,
            text_fill_step: 1.35,
            text_fill_repeat: true,
            show_sequins: false,
            fabric_idx: 0,
            show_lock: false,
            show_angle: false,
            show_format: false,
            show_player: false,
    show_3d: false,
    view3d: preview3d::View3D::default(),
    split_view: false,
    viewer2: Viewer::default(),
    doc_group: None,
    show_split: false,
    split_hoop: (100.0, 100.0),
    split_overlap: 10.0,
    split_pattern: default_split_pattern(),
    split_pieces: Vec::new(),
    split_cells: None,
    show_function: false,
    function_index: 0,
    function_kind: 0,
    function_editing: false,
    show_calibration: false,
    calib_ppmm: 96.0 / 25.4,
    show_scanner: false,
    scanner_name: t("Escáner TWAIN").into(),
    scanner_dpi: 300,
    scanner_source: 0,
    show_windows: false,
    show_batch: false,
    batch_inputs: Vec::new(),
    batch_output: None,
    batch_format: "dst".into(),
    batch_pattern: default_batch_pattern(),
    batch_split: false,
    batch_hoop: (100.0, 100.0),
    batch_overlap: 10.0,
    batch_rx: None,
    batch_log: Vec::new(),
    batch_done: 0,
    batch_total: 0,
    batch_running: false,
            show_styles: false,
            show_fonts: false,
            show_repeat: false,
            saved_styles: Vec::new(),
            show_toolbar3: true,
            show_graphics_palette: true,
            show_traditional_palette: true,
            output_format: "dst".into(),
            show_toolbar1: true,
            show_toolbar2: true,
            show_toolbox: true,
            xf_dx: 0.0,
            xf_dy: 0.0,
            xf_rot: 0.0,
            xf_scale: 100.0,
            current_style: None,
            show_props: true,
            machines: vec![machine::MachineConnection::new_simulator()],
            show_machines: false,
            show_send: false,
            send_sel: 0,
            send_msg: String::new(),
            send_job: None,
            send_queue: SendQueue::default(),
            queue_running: false,
            new_name: t("Tajima #1").into(),
            new_kind: 0,
            new_port: machine::list_serial_ports().first().cloned().unwrap_or_default(),
            new_baud: 1, // 38400
            new_host: "192.168.1.100".into(),
            new_tcpport: "9000".into(),
            new_folder: default_send_folder(),
            new_format: 0,
            tex_splash: Some(load_png_texture(
                &cc.egui_ctx,
                include_bytes!("../assets/brand/embroiderycraft-svg/splash.png"),
                "brand_splash",
            )),
            tex_logo: Some(load_png_texture(
                &cc.egui_ctx,
                include_bytes!("../assets/brand/embroiderycraft-svg/logo-dark.png"),
                "brand_logo",
            )),
            home_art: HomeArt::load(&cc.egui_ctx),
            recent: recent::load(),
            recent_tex: std::collections::HashMap::new(),
            icons: TOOL_ICON_KEYS
                .iter()
                .map(|k| (*k, load_png_texture(&cc.egui_ctx, icon_bytes(k), k)))
                .collect(),
            dark: false,
            theme_applied: false,
        }
    }

    /// Abre un diseño desde una ruta, recuerda la entrada reciente y genera su
    /// miniatura. Compartido por el diálogo, el menú y la pantalla de inicio.
    fn open_design_path(&mut self, path: &std::path::Path) {
        if let Some(tab) = self.find_doc_by_path(path) {
            self.switch_doc(tab);
            self.message = tf("Ya estaba abierto: {}", &[&format!("{:}", self.doc_name)]);
            return;
        }
        let ext = path
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        if ext == "emb" {
            self.message = t("Un .EMB no guarda puntadas: usa Archivo → Importar gráfico o Digitalización automática para cargar su vista previa, o expórtalo como DST desde el programa que lo creó.").into();
            return;
        }
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        match std::fs::read(path) {
            Ok(bytes) => match formats::read_any(&ext, &bytes) {
                Ok(mut d) => {
                    if !stem.is_empty() {
                        d.name = stem;
                    }
                    let name = d.name.clone();
                    let thumb = export::png_bytes(&d, None, 2.0).ok();
                    recent::remember(path, thumb.as_deref());
                    self.recent = recent::load();
                    self.recent_tex.remove(path);
                    let doc = Document {
                        name: name.clone(),
                        edit: EditState::default(),
                        design: Some(d),
                        viewer: Viewer::default(),
                        path: Some(path.to_path_buf()),
                        saved_undo_len: 0,
                        saved_stitch_rev: 0,
                        group: None,
                    };
                    self.add_document(doc);
                    self.message = tf("Diseño cargado: {}", &[&format!("{name:}")]);
                }
                Err(e) => {
                    self.message = tf("Error al abrir: {}", &[&format!("{e:}")]);
                }
            },
            Err(e) => {
                self.message = tf("No se pudo leer el archivo: {}", &[&format!("{e:}")]);
            }
        }
    }

    /// Digitalización automática: pide una imagen y abre su vista previa con
    /// los ajustes de trazado (incluido el recorte de fondo).
    fn auto_digitize_dialog(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter(t("Imágenes (PNG, JPG, WebP)"), &["png", "jpg", "jpeg", "webp"])
            .add_filter(t(".EMB (vista previa)"), &["emb"])
            .add_filter(t("Todos los archivos"), &["*"])
            .set_title(t("Digitalización automática"))
            .pick_file()
        else {
            return;
        };
        self.load_auto_preview(path);
        self.show_autodigitize = true;
    }

    /// Carga la imagen elegida y prepara la miniatura de la vista previa.
    fn load_auto_preview(&mut self, path: std::path::PathBuf) {
        let img = match load_image_rgba(&path) {
            Ok(i) => i,
            Err(e) => {
                self.message = tf("No se pudo leer la imagen: {}", &[&format!("{e:}")]);
                return;
            }
        };
        let (w, h) = img.dimensions();
        if w == 0 || h == 0 {
            self.message = t("La imagen está vacía").into();
            return;
        }
        // Miniatura de como máximo 420 px de lado para no cargar texturas enormes.
        let (pw, ph) = if w.max(h) > 420 {
            let f = 420.0 / w.max(h) as f32;
            (
                ((w as f32 * f).round() as u32).max(1),
                ((h as f32 * f).round() as u32).max(1),
            )
        } else {
            (w, h)
        };
        let preview = if (pw, ph) != (w, h) {
            image::imageops::resize(&img, pw, ph, image::imageops::FilterType::Triangle)
        } else {
            img.clone()
        };
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "imagen".into());
        self.auto_path = Some(path.clone());
        self.auto_preview = Some(AutoPreview {
            path,
            rgba: img,
            preview,
            tex: None,
            tex_key: (self.auto_remove_bg, self.auto_bg_tolerance, 0),
            clicks: Vec::new(),
            rev: 0,
        });
        self.message = if name.to_ascii_lowercase().ends_with(".emb") {
            tf("Vista previa del .EMB cargada: {}. Un .EMB no guarda puntadas; revisa el trazado y pulsa «Trazar como rellenos».", &[&format!("{name:}")])
        } else {
            tf("Imagen cargada: {}. Revisa la vista previa y pulsa «Trazar como rellenos».", &[&format!("{name:}")])
        };
    }

    /// Vectoriza la última imagen elegida con los ajustes actuales.
    fn trace_auto_path(&mut self) {
        let Some(path) = self.auto_path.clone() else {
            self.message = t("Elige primero una imagen para trazar").into();
            return;
        };
        // Se reutiliza la imagen ya cargada; si no está en memoria, se lee.
        let rgba = match self.auto_preview.as_ref().filter(|p| p.path == path) {
            Some(p) => {
                let img = p.full_image();
                if self.auto_remove_bg {
                    autodigitize::remove_background(&img, self.auto_bg_tolerance)
                } else {
                    img
                }
            }
            None => match load_image_rgba(&path) {
                Ok(img) => {
                    if self.auto_remove_bg {
                        autodigitize::remove_background(&img, self.auto_bg_tolerance)
                    } else {
                        img
                    }
                }
                Err(e) => {
                    self.message = tf("No se pudo leer la imagen: {}", &[&format!("{e:}")]);
                    return;
                }
            },
        };
        let shapes = autodigitize::trace_rgba_with(&rgba, &self.edit.auto_opts);
        if shapes.is_empty() {
            self.message =
                t("La imagen no tiene formas detectables (prueba a quitar el fondo o ajusta el umbral)")
                    .into();
            return;
        }
        // La digitalización funciona también con un documento en blanco: se
        // crea el diseño si aún no existe.
        if self.design.is_none() {
            self.design = Some(design::Design::default());
        }
        self.edit.snapshot();
        if !self.edit.keep_graphic_objects {
            self.edit.objects.clear();
        }
        let base = self.edit.objects.len();
        for shape in &shapes {
            let mut o = viewer::new_obj(&self.edit, design::ObjKind::Fill, shape.outer.clone());
            o.holes = shape.holes.clone();
            o.fill_on = true;
            o.outline_on = false;
            o.color = if self.edit.auto_color_match {
                threads::nearest_index(design::DEFAULT_PALETTE, shape.rgb)
                    .unwrap_or(self.edit.color)
            } else {
                self.edit.color
            };
            self.edit.objects.push(o);
        }
        self.edit.selected = (base..self.edit.objects.len()).collect();
        self.edit.tool = Tool::Select;
        // Los objetos ya dibujan la forma: no se dejan vectores de guía, porque
        // al borrar las piezas quedaría su contorno «fantasma» en el lienzo.
        self.viewer.vectors.clear();
        self.viewer.show_vectors = false;
        self.recompile();
        self.screen = Screen::Editor;
        self.show_autodigitize = false;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.message = tf("Diseño inteligente: {} forma(s) trazadas desde {}", &[&format!("{:}", shapes.len()), &format!("{name:}")]);
    }

    /// Foto-bordado: pide una fotografía y abre sus ajustes de retrato.
    fn photo_dialog(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter(t("Fotografías (PNG, JPG, WebP)"), &["png", "jpg", "jpeg", "webp"])
            .add_filter(t("Todos los archivos"), &["*"])
            .set_title(t("Foto-bordado"))
            .pick_file()
        else {
            return;
        };
        self.load_photo_preview(path);
        self.show_photo = true;
    }

    /// Carga la foto elegida y prepara su miniatura (sin recorte de fondo).
    fn load_photo_preview(&mut self, path: std::path::PathBuf) {
        let img = match image::open(&path) {
            Ok(i) => i.to_rgba8(),
            Err(e) => {
                self.message = tf("No se pudo leer la foto: {}", &[&format!("{e:}")]);
                return;
            }
        };
        let (w, h) = img.dimensions();
        if w == 0 || h == 0 {
            self.message = t("La foto está vacía").into();
            return;
        }
        let (pw, ph) = if w.max(h) > 420 {
            let f = 420.0 / w.max(h) as f32;
            (
                ((w as f32 * f).round() as u32).max(1),
                ((h as f32 * f).round() as u32).max(1),
            )
        } else {
            (w, h)
        };
        let preview = if (pw, ph) != (w, h) {
            image::imageops::resize(&img, pw, ph, image::imageops::FilterType::Triangle)
        } else {
            img.clone()
        };
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "foto".into());
        self.photo_shapes = 0;
        self.photo_path = Some(path.clone());
        self.photo_preview = Some(AutoPreview {
            path,
            rgba: img,
            preview,
            tex: None,
            tex_key: (false, 0, 0),
            clicks: Vec::new(),
            rev: 0,
        });
        self.message = tf("Foto cargada: {}. Ajusta los colores y la densidad; la vista previa \
             no crea puntadas hasta pulsar «Bordar la foto».", &[&format!("{name:}")]);
    }

    /// Analiza la foto sin crear objetos: cuenta las formas que saldrían.
    fn analyze_photo(&mut self) {
        let Some(p) = self.photo_preview.as_ref() else {
            self.message = t("Elige primero una foto").into();
            return;
        };
        let shapes = photo::digitize(&p.rgba, &self.photo_opts);
        self.photo_shapes = shapes.len();
        if shapes.is_empty() {
            self.message = t("La foto no tiene zonas bordables (prueba más colores o bandas)").into();
        } else {
            self.message = tf("Foto analizada: {} forma(s). Las zonas oscuras se cosen más densas.", &[&format!("{:}", shapes.len())]);
        }
    }

    /// Crea los rellenos del foto-bordado en el documento activo.
    fn apply_photo(&mut self) {
        let Some(p) = self.photo_preview.as_ref() else {
            self.message = t("Elige primero una foto").into();
            return;
        };
        let shapes = photo::digitize(&p.rgba, &self.photo_opts);
        if shapes.is_empty() {
            self.message = t("La foto no tiene zonas bordables").into();
            return;
        }
        if self.design.is_none() {
            self.design = Some(design::Design::default());
        }
        self.edit.snapshot();
        if !self.edit.keep_graphic_objects {
            self.edit.objects.clear();
        }
        let base = self.edit.objects.len();
        let angle = self.photo_opts.angle;
        for shape in &shapes {
            let mut o = viewer::new_obj(&self.edit, design::ObjKind::Fill, shape.outer.clone());
            o.holes = shape.holes.clone();
            o.fill_on = true;
            o.outline_on = false;
            o.density = shape.density;
            o.angle = angle;
            o.color = threads::nearest_index(design::DEFAULT_PALETTE, shape.rgb)
                .unwrap_or(self.edit.color);
            self.edit.objects.push(o);
        }
        self.edit.selected = (base..self.edit.objects.len()).collect();
        self.edit.tool = Tool::Select;
        // Sin vectores de guía: los rellenos ya dibujan la imagen.
        self.viewer.vectors.clear();
        self.viewer.show_vectors = false;
        self.photo_shapes = shapes.len();
        self.recompile();
        self.screen = Screen::Editor;
        self.show_photo = false;
        self.message = tf("Foto-bordado: {} relleno(s) con densidad variable ({}–{} mm)", &[&format!("{:}", shapes.len()), &format!("{:.2}", self.photo_opts.dark_spacing), &format!("{:.2}", self.photo_opts.light_spacing)]);
    }

    /// Importa una imagen como referencia (capa de bitmap) bajo el diseño.
    fn import_graphic_dialog(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter(t("Imágenes (PNG, JPG, WebP)"), &["png", "jpg", "jpeg", "webp"])
            .add_filter(t(".EMB (vista previa)"), &["emb"])
            .add_filter(t("Todos los archivos"), &["*"])
            .set_title(t("Importar gráfico"))
            .pick_file()
        else {
            return;
        };
        self.load_graphic_path(&path);
    }

    fn load_graphic_path(&mut self, path: &std::path::Path) {
        let es_emb = path
            .extension()
            .map(|e| e.to_string_lossy().eq_ignore_ascii_case("emb"))
            .unwrap_or(false);
        let img = match load_image_rgba(path) {
            Ok(i) => i,
            Err(e) => {
                self.message = tf("No se pudo leer el gráfico: {}", &[&format!("{e:}")]);
                return;
            }
        };
        let (w, h) = img.dimensions();
        if w == 0 || h == 0 {
            self.message = t("El gráfico está vacío").into();
            return;
        }
        let image = egui::ColorImage::from_rgba_unmultiplied(
            [w as usize, h as usize],
            img.as_raw(),
        );
        // Ancho inicial: el del diseño si lo hay; si no, 80 mm.
        let mut target_w = 80.0f32;
        let mut center = (0.0f32, 0.0f32);
        if !self.edit.objects.is_empty() {
            let mut lo = (f32::MAX, f32::MAX);
            let mut hi = (f32::MIN, f32::MIN);
            for o in &self.edit.objects {
                if let Some((a, b)) = viewer::object_bbox(o) {
                    lo.0 = lo.0.min(a.0.min(b.0));
                    lo.1 = lo.1.min(a.1.min(b.1));
                    hi.0 = hi.0.max(a.0.max(b.0));
                    hi.1 = hi.1.max(a.1.max(b.1));
                }
            }
            if hi.0 > lo.0 {
                target_w = (hi.0 - lo.0).clamp(10.0, 300.0);
                center = ((lo.0 + hi.0) * 0.5, (lo.1 + hi.1) * 0.5);
            }
        }
        let target_h = target_w * h as f32 / w as f32;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "grafico.png".into());
        self.viewer.set_bitmap(
            name.clone(),
            Some(path.to_path_buf()),
            image,
            (target_w, target_h),
            center,
        );
        self.screen = Screen::Editor;
        self.message = if es_emb {
            tf("Vista previa del .EMB importada: {} ({} × {} mm). Un .EMB no guarda puntadas: traza encima o expórtalo como DST desde el programa que lo creó.", &[&format!("{name:}"), &format!("{target_w:.0}"), &format!("{target_h:.0}")])
        } else {
            tf("Gráfico importado: {} ({} × {} mm). Ajusta opacidad en Gráficos.", &[&format!("{name:}"), &format!("{target_w:.0}"), &format!("{target_h:.0}")])
        };
    }

    /// Importa un gráfico vectorial (SVG, EPS o AI clásico) como objetos de
    /// bordado editables.
    fn import_vector_dialog(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter(t("Gráficos vectoriales (SVG, EPS, AI)"), &["svg", "eps", "ai", "ps"])
            .add_filter(t("Todos los archivos"), &["*"])
            .set_title(t("Importar gráfico vectorial"))
            .pick_file()
        else {
            return;
        };
        self.load_vector_path(&path);
    }

    fn load_vector_path(&mut self, path: &std::path::Path) {
        let shapes = match vector::load(path) {
            Ok(s) => s,
            Err(e) => {
                self.message = tf("No se pudo importar el vector: {}", &[&format!("{e:}")]);
                return;
            }
        };
        if shapes.is_empty() {
            self.message = t("El vector no contiene formas importables").into();
            return;
        }
        if self.design.is_none() {
            self.design = Some(design::Design::default());
        }
        self.edit.snapshot();
        if !self.edit.keep_graphic_objects {
            self.edit.objects.clear();
        }
        let base = self.edit.objects.len();
        let mut fills = 0;
        let mut runs = 0;
        for s in &shapes {
            let color = threads::nearest_index(design::DEFAULT_PALETTE, s.rgb)
                .unwrap_or(self.edit.color);
            if s.stroke {
                let mut o = viewer::new_obj(&self.edit, design::ObjKind::Run, s.outer.clone());
                o.color = color;
                o.width = s.stroke_width.max(0.3);
                o.fill_on = false;
                o.outline_on = true;
                o.outline_pattern = 0;
                self.edit.objects.push(o);
                runs += 1;
            } else {
                let mut o = viewer::new_obj(&self.edit, design::ObjKind::Fill, s.outer.clone());
                o.color = color;
                o.holes = s.holes.clone();
                o.fill_on = true;
                o.outline_on = false;
                self.edit.objects.push(o);
                fills += 1;
            }
        }
        self.edit.selected = (base..self.edit.objects.len()).collect();
        self.edit.tool = Tool::Select;
        self.viewer.vectors.clear();
        self.viewer.show_vectors = false;
        self.recompile();
        self.show_autodigitize = false;
        self.screen = Screen::Editor;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.message = tf("Vector importado: {} — {} relleno(s) y {} trazo(s). \
             Revisa colores y puntadas en Propiedades.", &[&format!("{name:}"), &format!("{fills:}"), &format!("{runs:}")]);
    }

    /// Calcula la rejilla y las piezas de la ventana «Dividir en varios bastidores».
    fn compute_split_pieces(&mut self) {
        match split::split_objects(&self.edit.objects, self.split_hoop, self.split_overlap) {
            Some((cells, pieces)) => {
                self.split_cells = Some(cells);
                self.split_pieces = pieces;
                let notes: usize = self.split_pieces.iter().map(|p| p.notes.len()).sum();
                self.message = tf("División: {} pieza(s) en {} columna(s) × {} fila(s){}", &[&format!("{:}", self.split_pieces.len()), &format!("{:}", cells.cols), &format!("{:}", cells.rows), &format!("{:}", if notes > 0 {
                        format!(" · {}", tf("{} aviso(s)", &[&format!("{notes:}")]))
                    } else {
                        String::new()
                    })]);
            }
            None => {
                self.split_cells = None;
                self.split_pieces.clear();
                self.message = t("No hay objetos que dividir").into();
            }
        }
    }

    /// Crea una pestaña por pieza, con nombres automáticos y grupo de pestañas.
    fn create_split_documents(&mut self) {
        if self.split_pieces.is_empty() {
            self.compute_split_pieces();
        }
        let pieces = self.split_pieces.clone();
        if pieces.is_empty() {
            return;
        }
        let base = if self.doc_name.is_empty() {
            t("diseño").to_string()
        } else {
            self.doc_name.clone()
        };
        let mut n = 0;
        for p in &pieces {
            let name = batch::expand_name(
                &self.split_pattern,
                &base,
                1,
                p.row,
                p.col,
                "",
            );
            let d = p.to_design(&name);
            let doc = Document {
                name: name.clone(),
                edit: EditState::default(),
                design: Some(d),
                viewer: Viewer::default(),
                path: None,
                saved_undo_len: 0,
                saved_stitch_rev: 0,
                group: Some(0),
            };
            self.add_document(doc);
            n += 1;
        }
        self.show_split = false;
        self.message = tf("{} pestaña(s) creadas, agrupadas en el grupo 1", &[&format!("{n:}")]);
    }

    /// Exporta cada pieza al formato de salida actual.
    fn export_split_pieces(&mut self) {
        if self.split_pieces.is_empty() {
            self.compute_split_pieces();
        }
        if self.split_pieces.is_empty() {
            return;
        }
        let Some(dir) = rfd::FileDialog::new().pick_folder() else {
            return;
        };
        let format = self.output_format.trim_start_matches('.').to_ascii_lowercase();
        let base = if self.doc_name.is_empty() {
            t("diseño").to_string()
        } else {
            self.doc_name.clone()
        };
        let mut ok = 0;
        let mut errors = Vec::new();
        for p in self.split_pieces.clone() {
            let name = batch::expand_name(&self.split_pattern, &base, 1, p.row, p.col, &format);
            let d = p.to_design(&name);
            match formats::write_any(&d, &format) {
                Ok(bytes) => {
                    let file = dir.join(format!("{name}.{format}"));
                    match std::fs::write(&file, bytes) {
                        Ok(_) => ok += 1,
                        Err(e) => errors.push(format!("{}: {e}", file.display())),
                    }
                }
                Err(e) => errors.push(e),
            }
        }
        self.message = if errors.is_empty() {
            tf("{} pieza(s) exportadas a .{}", &[&format!("{ok:}"), &format!("{format:}")])
        } else {
            tf("{} exportadas; {} error(es): {}", &[&format!("{ok:}"), &format!("{:}", errors.len()), &format!("{:}", errors[0])])
        };
    }

    /// Arranca la conversión por lotes en un hilo aparte.
    fn start_batch(&mut self) {
        let Some(output) = self.batch_output.clone() else {
            self.message = t("Elige una carpeta de salida para el lote").into();
            return;
        };
        if self.batch_inputs.is_empty() {
            return;
        }
        let job = batch::BatchJob {
            inputs: self.batch_inputs.clone(),
            output_dir: output,
            format: self.batch_format.clone(),
            pattern: self.batch_pattern.clone(),
            split: self
                .batch_split
                .then_some((self.batch_hoop.0, self.batch_hoop.1, self.batch_overlap)),
        };
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || batch::run(job, tx));
        self.batch_rx = Some(rx);
        self.batch_running = true;
        self.batch_done = 0;
        self.batch_total = self.batch_inputs.len();
        self.batch_log.clear();
        self.batch_log
            .push(tf("Convirtiendo {} archivo(s)…", &[&format!("{:}", self.batch_inputs.len())]));
    }

    /// Recoge el progreso de la conversión por lotes.
    fn poll_batch(&mut self) {
        let mut msgs = Vec::new();
        if let Some(rx) = &self.batch_rx {
            while let Ok(m) = rx.try_recv() {
                msgs.push(m);
            }
        }
        let mut finished = false;
        for m in msgs {
            match m {
                batch::BatchMsg::Progress { done, total, line } => {
                    self.batch_done = done;
                    self.batch_total = total;
                    self.batch_log.push(line);
                }
                batch::BatchMsg::Finished { ok, errors, outputs } => {
                    finished = true;
                    self.batch_running = false;
                    self.batch_log.push(tf("Terminado: {} archivo(s)", &[&format!("{ok:}")]));
                    if let Some(dir) = outputs.first().and_then(|p| p.parent()) {
                        self.batch_log
                            .push(tf("Carpeta: {}", &[&format!("{:}", dir.display())]));
                    }
                    for e in &errors {
                        self.batch_log.push(tf("Error: {}", &[&format!("{e:}")]));
                    }
                    self.message = tf("Conversión por lotes: {} archivo(s), {} error(es)", &[&format!("{ok:}"), &format!("{:}", errors.len())]);
                }
            }
        }
        if finished {
            self.batch_rx = None;
        }
    }

    fn open_file_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter(
                t("Formatos de bordado (dst, exp, pes, pec, jef, vp3, xxx, hus, sew, pcs, u01, shv)"),
                &["dst", "exp", "pes", "pec", "jef", "vp3", "xxx", "hus", "sew", "pcs", "u01", "shv", "jpx"],
            )
            .add_filter(t("Todos los archivos"), &["*"])
            .set_title(t("Abrir diseño"))
            .pick_file()
        {
            self.open_design_path(&path);
        }
    }

    /// Abre una entrada reciente y pasa al editor si se cargó bien.
    fn open_recent(&mut self, path: &std::path::Path) {
        self.open_design_path(path);
        if self.design.is_some() {
            self.screen = Screen::Editor;
        }
    }

    /// Guarda el documento activo en su ruta o pide una nueva.
    /// Devuelve `true` si el archivo se escribió.
    fn save_document(&mut self) -> bool {
        let Some(path) = self.doc_path.clone() else {
            return self.save_file_dialog();
        };
        let ext = path
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_else(|| self.output_format.clone());
        let Some(design) = &self.design else {
            self.message = t("No hay diseño que guardar").into();
            return false;
        };
        match formats::write_any(design, &ext) {
            Ok(bytes) => match std::fs::write(&path, &bytes) {
                Ok(_) => {
                    self.saved_undo_len = self.edit.undo.len();
                    self.saved_stitch_rev = self.edit.stitch_rev;
                    self.message = tf("Guardado: {}", &[&format!("{:}", path.display())]);
                    true
                }
                Err(e) => {
                    self.message = tf("No se pudo guardar: {}", &[&format!("{e:}")]);
                    false
                }
            },
            Err(e) => {
                self.message = e;
                false
            }
        }
    }

    fn save_file_dialog(&mut self) -> bool {
        let Some(design) = &self.design else {
            self.message = t("No hay diseño que guardar").into();
            return false;
        };
        let default = format!("{}.{}", self.doc_name.replace(' ', "_"), self.output_format);
        let Some(path) = rfd::FileDialog::new()
            .add_filter(t("DST (Tajima)"), &["dst"])
            .add_filter(t("EXP (Melco)"), &["exp"])
            .add_filter(t("PES (Brother)"), &["pes"])
            .add_filter(t("JEF (Janome)"), &["jef"])
            .add_filter(t("VP3 (Pfaff)"), &["vp3"])
            .add_filter(t("XXX (Singer)"), &["xxx"])
            .add_filter(t("SEW (Janome)"), &["sew"])
            .add_filter(t("PCS (Pfaff)"), &["pcs", "pcq", "pcd"])
            .add_filter(t("U01 (Barudan)"), &["u01"])
            .set_title(t("Guardar diseño como"))
            .set_file_name(&default)
            .save_file()
        else {
            return false;
        };
        let ext = path
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_else(|| self.output_format.clone());
        match formats::write_any(design, &ext) {
            Ok(bytes) => match std::fs::write(&path, &bytes) {
                Ok(_) => {
                    if let Some(stem) = path.file_stem() {
                        self.doc_name = stem.to_string_lossy().to_string();
                        if let Some(d) = self.design.as_mut() {
                            d.name = self.doc_name.clone();
                        }
                    }
                    self.doc_path = Some(path.clone());
                    self.saved_undo_len = self.edit.undo.len();
                    self.saved_stitch_rev = self.edit.stitch_rev;
                    self.message = tf("Guardado: {}", &[&format!("{:}", path.display())]);
                    true
                }
                Err(e) => {
                    self.message = tf("No se pudo guardar: {}", &[&format!("{e:}")]);
                    false
                }
            },
            Err(e) => {
                self.message = e;
                false
            }
        }
    }

    /// Carpeta de plantillas guardadas por el usuario.
    fn plantillas_dir() -> Option<std::path::PathBuf> {
        #[cfg(target_os = "windows")]
        let base = std::env::var_os("APPDATA").map(std::path::PathBuf::from);
        #[cfg(not(target_os = "windows"))]
        let base = std::env::var_os("HOME").map(|h| {
            std::path::PathBuf::from(h)
                .join(".local")
                .join("share")
        });
        base.map(|p| p.join("EmbroideryCraft").join("plantillas"))
    }

    /// Plantillas `.dst` guardadas, ordenadas por nombre.
    fn listar_plantillas() -> Vec<(std::path::PathBuf, String)> {
        let Some(dir) = Self::plantillas_dir() else {
            return Vec::new();
        };
        let Ok(rd) = std::fs::read_dir(dir) else {
            return Vec::new();
        };
        let mut out: Vec<(std::path::PathBuf, String)> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.extension()
                    .map(|x| x.eq_ignore_ascii_case("dst"))
                    .unwrap_or(false)
            })
            .map(|p| {
                let name = p
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "plantilla".into());
                (p, name)
            })
            .collect();
        out.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()));
        out
    }

    /// Guarda el diseño actual como plantilla DST en la carpeta del usuario.
    fn save_template(&mut self, kind: &str) {
        if !self.edit.objects.is_empty() {
            self.recompile();
        }
        if self.design.is_none() {
            self.message = t("No hay diseño que guardar como plantilla").into();
            return;
        }
        let dir = match Self::plantillas_dir() {
            Some(d) => d,
            None => {
                self.message = t("No hay carpeta de usuario para plantillas").into();
                return;
            }
        };
        if let Err(e) = std::fs::create_dir_all(&dir) {
            self.message = tf("No se pudo crear {}: {}", &[&format!("{:}", dir.display()), &format!("{e:}")]);
            return;
        }
        let limpio: String = self
            .doc_name
            .chars()
            .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
            .collect();
        let default = format!("{kind}-{limpio}.dst");
        let Some(path) = rfd::FileDialog::new()
            .add_filter(t("Plantilla DST"), &["dst"])
            .set_directory(&dir)
            .set_file_name(&default)
            .set_title(t("Guardar como plantilla"))
            .save_file()
        else {
            return;
        };
        let bytes = match self.design.as_ref() {
            Some(d) => formats::write_any(d, "dst"),
            None => Err(t("No hay diseño").into()),
        };
        match bytes.and_then(|b| {
            std::fs::write(&path, &b).map_err(|e| tf("No se pudo escribir: {}", &[&format!("{e:}")]))
        }) {
            Ok(_) => {
                self.message = tf("Plantilla guardada: {}", &[&format!("{:}", path.display())]);
            }
            Err(e) => self.message = e,
        }
    }

    /// Photo Flash: elige una foto, la analiza y crea los rellenos de una vez.
    fn photo_flash(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter(t("Fotografías (PNG, JPG, WebP)"), &["png", "jpg", "jpeg", "webp"])
            .add_filter(t("Todos los archivos"), &["*"])
            .set_title(t("Photo Flash"))
            .pick_file()
        else {
            return;
        };
        self.load_photo_preview(path);
        if self.photo_preview.is_none() {
            return;
        }
        self.analyze_photo();
        self.apply_photo();
        self.show_photo = false;
    }

    /// Escanear gráfico: abre un archivo de imagen escaneada como referencia.
    fn scan_graphic_dialog(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter(t("Imágenes escaneadas (PNG, JPG, WebP, TIFF)"), &["png", "jpg", "jpeg", "webp", "tif", "tiff"])
            .add_filter(t("Todos los archivos"), &["*"])
            .set_title(t("Escanear gráfico"))
            .pick_file()
        else {
            return;
        };
        self.load_graphic_path(&path);
    }

    /// Colorway activo como vector de índices de paleta.
    fn active_colorway(&self) -> Option<Vec<usize>> {
        self.edit
            .colorways
            .get(self.edit.active_colorway)
            .cloned()
    }

    /// Nombre base del diseño para exportaciones.
    fn design_name(&self) -> String {
        self.design
            .as_ref()
            .map(|d| d.name.replace(' ', "_"))
            .unwrap_or_else(|| "diseno".into())
    }

    /// Guarda una captura PNG del diseño (Archivo → Capturar bitmap).
    fn export_png_dialog(&mut self) {
        let Some(design) = &self.design else {
            self.message = t("No hay diseño que exportar").into();
            return;
        };
        let cw = self.active_colorway();
        let default = format!("{}.png", self.design_name());
        if let Some(path) = rfd::FileDialog::new()
            .add_filter(t("PNG"), &["png"])
            .set_title(t("Capturar diseño como bitmap"))
            .set_file_name(&default)
            .save_file()
        {
            self.message = match export::write_png(design, cw.as_deref(), &path, 8.0) {
                Ok(_) => tf("Bitmap guardado: {}", &[&format!("{:}", path.display())]),
                Err(e) => e,
            };
        }
    }

    /// Guarda el diseño como SVG vectorial (Archivo → Exportar como vector).
    fn export_svg_dialog(&mut self) {
        let Some(design) = &self.design else {
            self.message = t("No hay diseño que exportar").into();
            return;
        };
        let cw = self.active_colorway();
        let default = format!("{}.svg", self.design_name());
        if let Some(path) = rfd::FileDialog::new()
            .add_filter(t("SVG"), &["svg"])
            .set_title(t("Exportar diseño como vector"))
            .set_file_name(&default)
            .save_file()
        {
            self.message = match export::write_svg(design, cw.as_deref(), &path) {
                Ok(_) => tf("Vector guardado: {}", &[&format!("{:}", path.display())]),
                Err(e) => e,
            };
        }
    }

    /// Notas de producción de todos los objetos Flecos del diseño.
    fn fringe_notes(&self) -> Vec<String> {
        self.edit
            .objects
            .iter()
            .enumerate()
            .filter(|(_, o)| o.kind == design::ObjKind::Fringe)
            .map(|(i, o)| {
                let mut fp = o.fringe.clone();
                fp.clamp();
                let filas = if fp.rows == 1 {
                    t("1 fila").to_string()
                } else {
                    tf("{} filas cada {} mm", &[&format!("{:}", fp.rows), &format!("{:.1}", fp.row_spacing)])
                };
                tf("{} — largo {} mm, densidad {} mm, {}, anclaje {} mm × {} pasada(s). {}", &[&format!("{:}", fp.production_note(o.color, i)), &format!("{:.1}", fp.length), &format!("{:.2}", fp.density), &format!("{:}", filas), &format!("{:.1}", fp.anchor_stitch), &format!("{:}", fp.anchor_passes), &format!("{:}", fp.style.hint())])
            })
            .collect()
    }

    /// Guarda una hoja de producción en texto (Archivo → Guardar hoja de
    /// producción), con las instrucciones de los objetos Flecos.
    fn save_production_sheet_dialog(&mut self) {
        let notas = self.fringe_notes();
        if notas.is_empty() {
            self.message = t("No hay objetos Flecos en el diseño").into();
            return;
        }
        let default = format!("{}-produccion.txt", self.design_name());
        let Some(path) = rfd::FileDialog::new()
            .add_filter(t("Texto"), &["txt"])
            .set_title(t("Guardar hoja de producción"))
            .set_file_name(&default)
            .save_file()
        else {
            return;
        };
        let mut txt = String::new();
        txt.push_str(t("EmbroideryCraft — hoja de producción\n"));
        txt.push_str(&tf("Diseño: {}\n", &[&format!("{:}", self.design_name())]));
        if let Some(d) = &self.design {
            txt.push_str(&tf("Puntadas: {} | Tamaño: {} × {} mm\n", &[&format!("{:}", d.stats.stitch_count), &format!("{:.1}", d.stats.width_mm()), &format!("{:.1}", d.stats.height_mm())]));
        }
        txt.push_str(t("\nInstrucciones de flecos (faux chenille)\n"));
        txt.push_str("----------------------------------------\n");
        for n in &notas {
            txt.push_str(n);
            txt.push_str("\n\n");
        }
        txt.push_str(
            t("Consejo general: los objetos Flecos se cosen primero. Usar hilo soluble\n\
             en agua en la bobina facilita retirar el hilo de bobina sin deshacer el\n\
             anclaje. Cortar SIEMPRE por detrás, nunca por delante, para no dañar el\n\
             satén ni el anclaje.\n"),
        );
        self.message = match std::fs::write(&path, txt) {
            Ok(_) => tf("Hoja de producción guardada: {}", &[&format!("{:}", path.display())]),
            Err(e) => tf("No se pudo guardar la hoja: {}", &[&format!("{e:}")]),
        };
    }

    /// Genera PNG + SVG + DST en una carpeta (Archivo → Generar salidas).
    fn generate_outputs_dialog(&mut self) {
        let Some(design) = &self.design else {
            self.message = t("No hay diseño del que generar salidas").into();
            return;
        };
        let Some(dir) = rfd::FileDialog::new()
            .set_title(t("Carpeta para las salidas"))
            .pick_folder()
        else {
            return;
        };
        let cw = self.active_colorway();
        let base = self.design_name();
        let png = dir.join(format!("{base}.png"));
        let svg = dir.join(format!("{base}.svg"));
        let dst = dir.join(format!("{base}.dst"));
        let mut errs = Vec::new();
        if let Err(e) = export::write_png(design, cw.as_deref(), &png, 8.0) {
            errs.push(e);
        }
        if let Err(e) = export::write_svg(design, cw.as_deref(), &svg) {
            errs.push(e);
        }
        match formats::write_any(design, "dst") {
            Ok(bytes) => {
                if let Err(e) = std::fs::write(&dst, bytes) {
                    errs.push(tf("DST: {}", &[&format!("{e:}")]));
                }
            }
            Err(e) => errs.push(e),
        }
        self.message = if errs.is_empty() {
            tf("Salidas generadas en {}", &[&format!("{:}", dir.display())])
        } else {
            tf("Salidas con errores: {}", &[&format!("{:}", errs.join(" · "))])
        };
    }

    /// Exporta PES + DST + EXP con nombres 8.3 para la memoria USB de la Caydo.
    ///
    /// La CE01 lee los tres formatos; se generan juntos para que el usuario
    /// elija en la máquina el que mejor conserve los colores.
    fn export_caydo_dialog(&mut self) {
        let Some(design) = self.design.clone() else {
            self.message = t("No hay diseño que exportar").into();
            return;
        };
        if design.stitches.is_empty() {
            self.message = t("El diseño no tiene puntadas").into();
            return;
        }
        let Some(dir) = rfd::FileDialog::new()
            .set_title(t("Raíz del USB de la Caydo"))
            .pick_folder()
        else {
            return;
        };
        let files = match caydo::files(&design) {
            Ok(f) => f,
            Err(e) => {
                self.message = e;
                return;
            }
        };
        let mut written = Vec::new();
        let mut errs = Vec::new();
        for (name, bytes) in files {
            match std::fs::write(dir.join(&name), bytes) {
                Ok(_) => written.push(name),
                Err(e) => errs.push(format!("{name}: {e}")),
            }
        }
        let (w, h) = (design.stats.width_mm(), design.stats.height_mm());
        let mut msg = if errs.is_empty() {
            tf("Caydo: {} en {} ({}×{} mm). USB en FAT32 y archivos en la raíz.", &[&format!("{:}", written.join(", ")), &format!("{:}", dir.display()), &format!("{w:.1}"), &format!("{h:.1}")])
        } else {
            tf("Caydo: no se pudo escribir {}", &[&format!("{:}", errs.join(" · "))])
        };
        if !caydo::fits_rotated(&design, caydo::HOOPS[1]) {
            msg.push(' ');
            msg.push_str(&tf("Aviso: el diseño supera el campo de {}.", &[&format!("{:}", caydo::HOOPS[1].name)]));
        } else if !caydo::fits_rotated(&design, caydo::HOOPS[0]) {
            msg.push(' ');
            msg.push_str(&tf("Cabe en el campo de {}, no en el de {}.", &[&format!("{:}", caydo::HOOPS[1].name), &format!("{:}", caydo::HOOPS[0].name)]));
        }
        self.message = msg;
    }

    /// Imprime el diseño en la impresora predeterminada (Paint en Windows, `lp` en Linux/macOS).
    fn print_design(&mut self) {
        let Some(design) = &self.design else {
            self.message = t("No hay diseño que imprimir").into();
            return;
        };
        let cw = self.active_colorway();
        let path = std::env::temp_dir().join("embroiderycraft_print.png");
        if let Err(e) = export::write_png(design, cw.as_deref(), &path, 8.0) {
            self.message = e;
            return;
        }
        self.message = platform::print_png(&path);
    }

    /// Encola el diseño actual para `idx` y arranca la cola («Enviar a cola»).
    fn send_to_queue(&mut self) {
        let idx = self
            .send_sel
            .min(self.machines.len().saturating_sub(1));
        if self.enqueue_current(idx) {
            self.show_send = true;
            self.queue_running = true;
            self.start_next_queued();
        }
    }

    /// Codifica el diseño y lo añade a la cola de la conexión `idx`.
    fn enqueue_current(&mut self, idx: usize) -> bool {
        let Some(design) = &self.design else {
            self.send_msg = t("No hay diseño que enviar").into();
            return false;
        };
        let Some(conn) = self.machines.get(idx).cloned() else {
            self.send_msg = t("Configura una conexión en Hardware Setup").into();
            return false;
        };
        let ext = if conn.format.is_empty() {
            "dst".to_string()
        } else {
            conn.format.clone()
        };
        let bytes = match formats::write_any(design, &ext) {
            Ok(b) => b,
            Err(e) => {
                self.send_msg = tf("Error: {}", &[&format!("{e:}")]);
                return false;
            }
        };
        let target = format!("{} ({})", conn.name, conn.kind.detail());
        let name = if design.name.is_empty() {
            t("Diseño").to_string()
        } else {
            design.name.clone()
        };
        let id = self.send_queue.push(
            idx,
            target.clone(),
            ext.to_uppercase(),
            name.clone(),
            bytes,
        );
        self.send_msg = tf("Añadido a la cola (#{}): {} -> {}", &[&format!("{id:}"), &format!("{name:}"), &format!("{target:}")]);
        self.message = self.send_msg.clone();
        true
    }

    /// Lanza un envío a la conexión `idx` en un hilo aparte, con progreso y
    /// cancelación. Los eventos llegan por canal y se procesan en `poll_send`.
    fn start_send(&mut self, idx: usize) {
        if self.send_job.is_some() {
            self.send_msg = t("Ya hay un envío en curso").into();
            return;
        }
        let Some(design) = &self.design else {
            self.send_msg = t("No hay diseño que enviar").into();
            return;
        };
        let Some(conn) = self.machines.get(idx).cloned() else {
            self.send_msg = t("Configura una conexión en Hardware Setup").into();
            return;
        };
        let ext = if conn.format.is_empty() {
            "dst".to_string()
        } else {
            conn.format.clone()
        };
        let bytes = match formats::write_any(design, &ext) {
            Ok(b) => b,
            Err(e) => {
                self.send_msg = tf("Error: {}", &[&format!("{e:}")]);
                return;
            }
        };
        let name = if design.name.is_empty() {
            t("Diseño").to_string()
        } else {
            design.name.clone()
        };
        self.begin_send(idx, bytes, name, None);
    }

    /// Arranca el hilo de envío con bytes ya codificados (envío directo o ítem
    /// de la cola). Devuelve `false` si no se pudo lanzar.
    fn begin_send(
        &mut self,
        idx: usize,
        bytes: Vec<u8>,
        name: String,
        queue_id: Option<usize>,
    ) -> bool {
        if self.send_job.is_some() {
            self.send_msg = t("Ya hay un envío en curso").into();
            return false;
        }
        let Some(conn) = self.machines.get(idx).cloned() else {
            self.send_msg = t("Configura una conexión en Hardware Setup").into();
            return false;
        };
        let target = format!("{} ({})", conn.name, conn.kind.detail());
        let (tx, rx) = std::sync::mpsc::channel();
        let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let cancel_bg = std::sync::Arc::clone(&cancel);
        std::thread::spawn(move || {
            let tx_progress = tx.clone();
            let mut progress = |frac: f32| -> bool {
                let _ = tx_progress.send(SendEvent::Progress(frac));
                !cancel_bg.load(std::sync::atomic::Ordering::Relaxed)
            };
            let res = machine::send_with(&conn, &bytes, &name, &mut progress);
            let _ = tx.send(SendEvent::Done(res));
        });
        self.send_job = Some(SendJob {
            rx,
            cancel,
            progress: 0.0,
            started: std::time::Instant::now(),
            target: target.clone(),
            queue_id,
            machine: idx,
            cancelled: false,
        });
        self.send_msg = tf("Enviando a {}…", &[&format!("{target:}")]);
        self.message = self.send_msg.clone();
        true
    }

    /// Procesa la cola: arranca el primer pendiente si no hay envío activo.
    fn start_queue(&mut self) {
        if self.send_queue.pending() == 0 {
            self.send_msg = t("La cola está vacía").into();
            return;
        }
        self.queue_running = true;
        self.start_next_queued();
    }

    /// Busca el siguiente ítem pendiente y lo envía. Si su conexión ya no
    /// existe, lo marca como error y sigue con el resto.
    fn start_next_queued(&mut self) {
        if self.send_job.is_some() {
            return;
        }
        loop {
            let Some(id) = self.send_queue.next_pending() else {
                self.queue_running = false;
                self.send_msg = t("Cola de envío terminada").into();
                self.message = self.send_msg.clone();
                return;
            };
            let Some(item) = self.send_queue.get(id).cloned() else {
                return;
            };
            if item.machine >= self.machines.len() {
                self.send_queue.set_state(id, QueueState::Failed);
                self.send_msg = tf("«{}»: la conexión ya no existe", &[&format!("{:}", item.design)]);
                continue;
            }
            self.send_queue.set_state(id, QueueState::Sending);
            let name = item.design.clone();
            if !self.begin_send(item.machine, item.bytes.clone(), name, Some(id)) {
                self.send_queue.set_state(id, QueueState::Failed);
                self.queue_running = false;
                return;
            }
            return;
        }
    }

    /// Procesa los eventos del envío en curso y mantiene la UI refrescándose.
    fn poll_send(&mut self, ctx: &egui::Context) {
        use std::sync::mpsc::TryRecvError;
        let mut finished: Option<Result<String, String>> = None;
        let mut disconnected = false;
        if let Some(job) = &mut self.send_job {
            loop {
                match job.rx.try_recv() {
                    Ok(SendEvent::Progress(frac)) => job.progress = frac.clamp(0.0, 1.0),
                    Ok(SendEvent::Done(res)) => {
                        finished = Some(res);
                        break;
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }
        if let Some(res) = finished {
            let (queue_id, cancelled) = self
                .send_job
                .as_ref()
                .map(|j| (j.queue_id, j.cancelled))
                .unwrap_or((None, false));
            let ok = res.is_ok();
            self.send_msg = match res {
                Ok(msg) => tf("Enviado: {}", &[&format!("{msg:}")]),
                Err(e) => tf("Error: {}", &[&format!("{e:}")]),
            };
            self.message = self.send_msg.clone();
            self.send_job = None;
            if let Some(id) = queue_id {
                let state = if cancelled {
                    QueueState::Cancelled
                } else if ok {
                    QueueState::Done
                } else {
                    QueueState::Failed
                };
                self.send_queue.set_state(id, state);
            }
            if cancelled {
                self.queue_running = false;
            }
            if self.queue_running {
                self.start_next_queued();
            }
            return;
        }
        if disconnected {
            let queue_id = self.send_job.as_ref().and_then(|j| j.queue_id);
            self.send_msg = t("El envío se interrumpió").into();
            self.message = self.send_msg.clone();
            self.send_job = None;
            if let Some(id) = queue_id {
                self.send_queue.set_state(id, QueueState::Failed);
            }
            self.queue_running = false;
            return;
        }
        if self.send_job.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(80));
        }
    }

    /// Elimina puntadas consecutivas más cortas que `min_mm`.
    fn remove_short_stitches(&mut self, min_mm: f32) -> usize {
        let Some(d) = &mut self.design else { return 0 };
        let mut out: Vec<design::Stitch> = Vec::with_capacity(d.stitches.len());
        let mut removed = 0usize;
        let mut last: Option<(usize, f32, f32)> = None;
        for st in &d.stitches {
            if st.jump {
                out.push(*st);
                last = None;
                continue;
            }
            match last {
                Some((c, x, y)) if c == st.color && (st.x - x).hypot(st.y - y) < min_mm => {
                    removed += 1;
                }
                _ => {
                    out.push(*st);
                    last = Some((st.color, st.x, st.y));
                }
            }
        }
        d.stitches = out;
        design::recompute_stats(d);
        removed
    }

    /// Índices de los textos seleccionados y editables.
    fn lettering_selection(&self) -> Vec<usize> {
        self.edit
            .selected
            .iter()
            .copied()
            .filter(|&i| {
                self.edit
                    .objects
                    .get(i)
                    .map(|o| !o.locked && o.kind == design::ObjKind::Lettering)
                    .unwrap_or(false)
            })
            .collect()
    }

    /// Abre la ventana «Letras refinadas» cargando el borrador de la selección.
    pub(crate) fn open_letters(&mut self) {
        self.load_letter_draft();
        self.show_letters = true;
    }

    /// Carga en el borrador los valores del primer texto seleccionado o los
    /// predeterminados para textos nuevos.
    fn load_letter_draft(&mut self) {
        let idxs = self.lettering_selection();
        if let Some(&i) = idxs.first() {
            let o = &self.edit.objects[i];
            let target = if idxs.len() == 1 {
                format!("«{}»", o.text.replace('\n', " "))
            } else {
                tf("{} textos", &[&format!("{:}", idxs.len())])
            };
            self.letter_draft = LetterDraft {
                font: o.font,
                size: o.size.max(1.0),
                spacing: o.letter_spacing,
                baseline: o.baseline,
                satin: o.letter_satin,
                effect: o.effect,
                amount: o.effect_amount,
                kerning: o.kerning.clone(),
                pair_a: String::new(),
                pair_b: String::new(),
                pair_value: -0.4,
                target,
            };
        } else {
            let e = &self.edit;
            self.letter_draft = LetterDraft {
                font: e.new_font,
                size: e.new_size,
                spacing: e.new_letter_spacing,
                baseline: e.new_baseline,
                satin: e.new_letter_satin,
                effect: e.new_effect,
                amount: e.new_effect_amount,
                kerning: e.new_kerning.clone(),
                ..LetterDraft::default()
            };
        }
    }

    /// Aplica el borrador a todos los textos seleccionados en un solo paso.
    fn apply_letter_draft(&mut self) {
        let idxs = self.lettering_selection();
        if idxs.is_empty() {
            self.message = t("Selecciona al menos un texto para aplicar los ajustes").into();
            return;
        }
        let d = self.letter_draft.clone();
        let font = d.font.min(design::font_count().saturating_sub(1));
        self.edit.snapshot();
        for i in idxs.iter().copied() {
            if let Some(o) = self.edit.objects.get_mut(i) {
                o.font = font;
                o.size = d.size.max(1.0);
                o.letter_spacing = d.spacing;
                o.baseline = d.baseline;
                o.letter_satin = d.satin;
                o.effect = d.effect;
                o.effect_amount = d.amount;
                o.kerning = d.kerning.clone();
            }
        }
        self.recompile();
        self.message = tf("Letras refinadas aplicadas a {} texto(s)", &[&format!("{:}", idxs.len())]);
    }

    /// Guarda el borrador como valores por defecto para textos nuevos.
    fn save_letter_defaults(&mut self) {
        let d = self.letter_draft.clone();
        let font = d.font.min(design::font_count().saturating_sub(1));
        let pares = d.kerning.len();
        self.edit.new_font = font;
        self.edit.new_size = d.size.max(1.0);
        self.edit.new_letter_spacing = d.spacing;
        self.edit.new_baseline = d.baseline;
        self.edit.new_letter_satin = d.satin;
        self.edit.new_effect = d.effect;
        self.edit.new_effect_amount = d.amount;
        self.edit.new_kerning = d.kerning;
        self.message = tf("Valores de letra para objetos nuevos ({} pares de kerning)", &[&format!("{pares:}")]);
    }

    /// Aplica o quita lentejuelas simuladas en los objetos seleccionados.
    fn apply_sequins(&mut self, on: bool) {
        let idxs: Vec<usize> = self
            .edit
            .selected
            .iter()
            .copied()
            .filter(|&i| {
                self.edit
                    .objects
                    .get(i)
                    .map(|o| !o.locked)
                    .unwrap_or(false)
            })
            .collect();
        if idxs.is_empty() {
            self.message = t("Selecciona al menos una forma para las lentejuelas").into();
            return;
        }
        self.edit.snapshot();
        let (d, sp, tack, flip) = (
            self.edit.new_sequin_diameter,
            self.edit.new_sequin_spacing,
            self.edit.new_sequin_tack,
            self.edit.new_sequin_flip,
        );
        let mut n = 0;
        for i in idxs {
            if let Some(o) = self.edit.objects.get_mut(i) {
                if on && o.kind != design::ObjKind::Fill {
                    continue;
                }
                o.sequin = on;
                if on {
                    o.sequin_diameter = d;
                    o.sequin_spacing = sp;
                    o.sequin_tack = tack;
                    o.sequin_flip = flip;
                }
                n += 1;
            }
        }
        self.recompile();
        self.message = if on {
            tf("Lentejuelas aplicadas a {} forma(s) (simuladas con anillos)", &[&format!("{n:}")])
        } else {
            tf("Lentejuelas quitadas de {} objeto(s)", &[&format!("{n:}")])
        };
    }

    /// Voltea la orientación de las lentejuelas seleccionadas o del valor por
    /// defecto si no hay ninguna.
    fn flip_sequins(&mut self) {
        let idxs = self.edit.selected.clone();
        let mut any = false;
        for &i in &idxs {
            if let Some(o) = self.edit.objects.get(i) {
                if o.sequin && !o.locked {
                    any = true;
                    break;
                }
            }
        }
        if !any {
            self.edit.new_sequin_flip = !self.edit.new_sequin_flip;
            self.message = tf("Orientación alterna para lentejuelas nuevas: {}", &[&format!("{:}", if self.edit.new_sequin_flip { t("sí") } else { t("no") })]);
            return;
        }
        self.edit.snapshot();
        let mut n = 0;
        for i in idxs {
            if let Some(o) = self.edit.objects.get_mut(i) {
                if o.sequin && !o.locked {
                    o.sequin_flip = !o.sequin_flip;
                    n += 1;
                }
            }
        }
        self.recompile();
        self.message = tf("Orientación de lentejuelas volteada en {} objeto(s)", &[&format!("{n:}")]);
    }

    /// Ajusta el bastidor a la caja del diseño (con 10 mm de margen).
    fn auto_hoop(&mut self) {
        let Some((min_x, min_y, max_x, max_y)) = self
            .design
            .as_ref()
            .map(|d| (d.stats.min_x, d.stats.min_y, d.stats.max_x, d.stats.max_y))
        else {
            self.message = t("No hay diseño: bastidor sin cambios").into();
            return;
        };
        let w = ((max_x - min_x).abs() + 20.0).max(60.0).ceil();
        let h = ((max_y - min_y).abs() + 20.0).max(60.0).ceil();
        self.viewer.hoop = (w, h);
        self.viewer.fit_hoop();
        self.message = tf("Bastidor ajustado a {} × {} mm", &[&format!("{w:.0}"), &format!("{h:.0}")]);
    }

    /// Aplica un estilo a los objetos seleccionados.
    fn apply_style(&mut self, style: ObjStyle) {
        let idxs: Vec<usize> = self
            .edit
            .selected
            .iter()
            .copied()
            .filter(|&i| self.edit.objects.get(i).map(|o| !o.locked).unwrap_or(false))
            .collect();
        if idxs.is_empty() {
            self.message = t("Selecciona al menos un objeto").into();
            return;
        }
        self.edit.snapshot();
        for i in idxs {
            if let Some(o) = self.edit.objects.get_mut(i) {
                style.apply(o);
            }
        }
        self.recompile();
        self.message = t("Estilo aplicado a la selección").into();
    }
}

impl eframe::App for App {
    /// Fondo con el que se limpia la superficie antes del primer `paint`.
    /// Durante el splash es el azul marino del arte, de modo que el instante
    /// previo a dibujar la textura no muestre un rectángulo claro.
    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        let color = if matches!(self.screen, Screen::Splash { .. }) {
            Color32::from_rgb(0x23, 0x2E, 0x57)
        } else {
            visuals.window_fill
        };
        egui::Rgba::from(color).to_array()
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.apply_theme(ctx);
        self.poll_send(ctx);
        // Un envío recién arrancado (p. ej. el siguiente de la cola) debe
        // seguir refrescando la barra aunque no haya interacción.
        if self.send_job.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(80));
        }
        match self.screen {
            Screen::Splash { start } => {
                if !self.splash_centered {
                    if let Some(cmd) = egui::ViewportCommand::center_on_screen(ctx) {
                        ctx.send_viewport_cmd(cmd);
                        self.splash_centered = true;
                    }
                }
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
                if start.elapsed().as_secs_f32() > 2.2 || ctx.input(|i| i.pointer.any_click()) {
                    to_main_window(ctx);
                    self.screen = Screen::Home;
                }
                draw_splash(ctx, self.tex_splash.as_ref());
            }
            Screen::Home => {
                if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                    self.screen = Screen::Splash {
                        start: std::time::Instant::now(),
                    };
                    self.splash_centered = false;
                    to_splash_window(ctx);
                }
                draw_home(ctx, self);
            }
            Screen::Editor => {
                self.handle_doc_shortcuts(ctx);
                draw_editor(ctx, self);
            }
        }
    }
}

/// Pasa la ventana al modo splash: sin marco, tamaño del arte vertical.
fn to_splash_window(ctx: &egui::Context) {
    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(false));
    ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(false));
    ctx.send_viewport_cmd(egui::ViewportCommand::Resizable(false));
    ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(egui::vec2(100.0, 100.0)));
    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(
        SPLASH_W, SPLASH_H,
    )));
}

/// Restaura la ventana normal del editor después del splash.
fn to_main_window(ctx: &egui::Context) {
    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(false));
    ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(true));
    ctx.send_viewport_cmd(egui::ViewportCommand::Resizable(true));
    ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(egui::vec2(900.0, 600.0)));
    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(MAIN_W, MAIN_H)));
    if let Some(m) = ctx.input(|i| i.viewport().monitor_size) {
        let x = ((m.x - MAIN_W) * 0.5).max(0.0);
        let y = ((m.y - MAIN_H) * 0.5).max(0.0);
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(x, y)));
    }
}

fn draw_splash(ctx: &egui::Context, tex: Option<&egui::TextureHandle>) {
    // Azul marino del SVG de splash: el PNG encaja sin costuras sobre él
    let bg = Color32::from_rgb(0x23, 0x2E, 0x57);
    egui::CentralPanel::default()
        .frame(egui::Frame::none().fill(bg))
        .show(ctx, |ui| {
            let rect = ui.available_rect_before_wrap();
            if let Some(tex) = tex {
                // Encajar el arte (retrato 390:844) en la ventana
                let mut size = tex.size_vec2();
                let scale = (rect.width() / size.x).min(rect.height() / size.y);
                size *= scale;
                let pos = rect.center() - size * 0.5;
                ui.painter().image(
                    tex.id(),
                    egui::Rect::from_min_size(pos, size),
                    egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
        });
}

// ── Pantalla de inicio ───────────────────────────────────────────────

enum HomeAction {
    NewDesign,
    OpenOther,
    Recent(std::path::PathBuf),
    Github,
}

struct HomeRecent {
    path: std::path::PathBuf,
    name: String,
    format: String,
    subtitle: String,
    date: String,
    thumb: Option<Vec<u8>>,
}

fn home_recent(app: &App) -> Vec<HomeRecent> {
    app.recent
        .iter()
        .take(5)
        .map(|e| {
            let format = e
                .path
                .extension()
                .map(|x| x.to_string_lossy().to_uppercase())
                .unwrap_or_default();
            let name = e
                .path
                .file_name()
                .map(|x| x.to_string_lossy().into_owned())
                .unwrap_or_else(|| e.name.clone());
            let subtitle = match e.stats {
                Some((n, w, h)) => {
                    tf("{} puntadas · {} × {} mm", &[&format!("{:}", thousands(n)), &format!("{:.0}", w), &format!("{:.0}", h)])
                }
                None if e.size > 0 => format!("{:.1} KB", e.size as f32 / 1024.0),
                None => t("Diseño de bordado").to_string(),
            };
            HomeRecent {
                path: e.path.clone(),
                name,
                format,
                subtitle,
                date: format_date(e.modified),
                thumb: e.thumb_png.clone(),
            }
        })
        .collect()
}

/// `12345` → `12.345` (separador de miles habitual en español).
fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    out
}

fn format_date(t: Option<std::time::SystemTime>) -> String {
    let Some(t) = t else {
        return String::new();
    };
    let Ok(d) = t.duration_since(std::time::UNIX_EPOCH) else {
        return String::new();
    };
    let (y, m, day) = civil_from_days((d.as_secs() / 86_400) as i64);
    format!("{day:02}/{m:02}/{y}")
}

/// Fecha civil (UTC) a partir de días desde 1970-01-01.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    (y + if m <= 2 { 1 } else { 0 }, m as u32, d as u32)
}

fn cream_alpha(a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(0xFF, 0xF3, 0xE3, a)
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(
        mix(a.r(), b.r()),
        mix(a.g(), b.g()),
        mix(a.b(), b.b()),
    )
}

/// Texto con un trazo extra de 0,5 px para simular seminegrita.
fn paint_bold(p: &egui::Painter, pos: Pos2, align: Align2, text: &str, size: f32, color: Color32) {
    let font = FontId::proportional(size);
    p.text(pos, align, text, font.clone(), color);
    p.text(pos + Vec2::new(0.5, 0.0), align, text, font, color);
}

fn ellipsize(p: &egui::Painter, text: &str, font: &FontId, max_w: f32) -> String {
    if max_w <= 0.0 {
        return String::new();
    }
    if p.layout_no_wrap(text.to_string(), font.clone(), HOME_CREAM)
        .size()
        .x
        <= max_w
    {
        return text.to_string();
    }
    let mut cut = text.to_string();
    while !cut.is_empty() {
        cut.pop();
        let candidate = format!("{}…", cut.trim_end());
        if p.layout_no_wrap(candidate.clone(), font.clone(), HOME_CREAM)
            .size()
            .x
            <= max_w
        {
            return candidate;
        }
    }
    "…".into()
}

fn paint_home_background(p: &egui::Painter, rect: Rect) {
    p.rect_filled(rect, 0.0, HOME_NAVY);

    // Resplandor radial al 50 % / 22 % del lienzo.
    let center = Pos2::new(rect.center().x, rect.min.y + rect.height() * 0.22);
    let dx = (rect.width() * 0.5).max(1.0);
    let dy = (rect.height() * 0.78).max(1.0);
    let far = (dx * dx + dy * dy).sqrt();
    let radius = far * 0.55;
    let steps = 56;
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        p.circle_filled(
            center,
            radius * (1.0 - t),
            lerp_color(HOME_NAVY, HOME_GLOW, t),
        );
    }

    // Rejilla de 24 px por encima del resplandor.
    let grid = Color32::from_rgba_unmultiplied(0xFF, 0xF3, 0xE3, 13);
    let stroke = Stroke::new(1.0_f32, grid);
    let mut x = rect.min.x;
    while x <= rect.max.x {
        p.line_segment([Pos2::new(x, rect.min.y), Pos2::new(x, rect.max.y)], stroke);
        x += 24.0;
    }
    let mut y = rect.min.y;
    while y <= rect.max.y {
        p.line_segment([Pos2::new(rect.min.x, y), Pos2::new(rect.max.x, y)], stroke);
        y += 24.0;
    }
}

fn paint_home_decor(p: &egui::Painter, view: Rect, art: &HomeArt) {
    let uv = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0));
    let tl = Rect::from_min_size(
        Pos2::new(view.min.x - 40.0, view.min.y - 40.0),
        Vec2::new(420.0, 420.0),
    );
    p.image(art.decor_tl.id(), tl, uv, Color32::WHITE);
    let br = Rect::from_min_size(
        Pos2::new(view.max.x + 30.0 - 460.0, view.max.y + 30.0 - 400.0),
        Vec2::new(460.0, 400.0),
    );
    p.image(art.decor_br.id(), br, uv, Color32::WHITE);
}

fn round_rect_path(rect: Rect, radius: f32) -> Vec<Pos2> {
    let r = radius
        .min(rect.width() * 0.5)
        .min(rect.height() * 0.5);
    let corners = [
        (Pos2::new(rect.max.x - r, rect.min.y + r), -std::f32::consts::FRAC_PI_2),
        (Pos2::new(rect.max.x - r, rect.max.y - r), 0.0),
        (Pos2::new(rect.min.x + r, rect.max.y - r), std::f32::consts::FRAC_PI_2),
        (Pos2::new(rect.min.x + r, rect.min.y + r), std::f32::consts::PI),
    ];
    let mut points = Vec::new();
    let segments = 8;
    for (corner, start) in corners {
        for i in 0..=segments {
            let angle = start + i as f32 / segments as f32 * std::f32::consts::FRAC_PI_2;
            points.push(corner + Vec2::new(r * angle.cos(), r * angle.sin()));
        }
    }
    points
}

fn dashed_round_rect(
    p: &egui::Painter,
    rect: Rect,
    radius: f32,
    stroke: Stroke,
    dash: f32,
    gap: f32,
) {
    let mut points = round_rect_path(rect, radius);
    if let Some(first) = points.first().copied() {
        points.push(first);
    }
    p.extend(egui::Shape::dashed_line(&points, stroke, dash, gap));
}

fn dashed_hline(p: &egui::Painter, a: Pos2, b: Pos2, stroke: Stroke, dash: f32, gap: f32) {
    p.extend(egui::Shape::dashed_line(&[a, b], stroke, dash, gap));
}

fn draw_home_thumb_placeholder(p: &egui::Painter, r: Rect) {
    let c = r.center();
    let red = Color32::from_rgb(0xF0, 0x54, 0x4F);
    let teal = Color32::from_rgb(0x2B, 0xA5, 0x9A);
    // Cruces rojas arriba.
    for i in 0..3 {
        let x = r.left() + 10.0 + i as f32 * 10.0;
        let y = r.top() + 14.0;
        p.line_segment(
            [Pos2::new(x - 3.0, y - 3.0), Pos2::new(x + 3.0, y + 3.0)],
            Stroke::new(1.4_f32, red),
        );
        p.line_segment(
            [Pos2::new(x + 3.0, y - 3.0), Pos2::new(x - 3.0, y + 3.0)],
            Stroke::new(1.4_f32, red),
        );
    }
    // Pespunte inferior.
    let mut pts = Vec::new();
    for i in 0..5 {
        pts.push(Pos2::new(
            r.left() + 9.0 + i as f32 * 6.0,
            r.center().y + if i % 2 == 0 { 4.0 } else { -2.0 },
        ));
    }
    p.add(egui::Shape::line(pts, Stroke::new(1.4_f32, teal)));
    p.circle_filled(c + Vec2::new(0.0, -1.0), 2.2, HOME_AMBER);
}

fn home_content(ui: &mut egui::Ui, app: &mut App, w: f32, screen_bottom: f32) -> Option<HomeAction> {
    let mut action = None;
    let p = ui.painter().clone();
    let ctx = ui.ctx().clone();
    let uv = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0));

    // ── Marca ────────────────────────────────────────────────────────
    let horizontal = w >= 680.0;
    let word_w = if horizontal {
        (w - 176.0 - 22.0).min(500.0)
    } else {
        (w - 40.0).min(500.0)
    };
    let word_h = word_w * 248.0 / 1578.0;
    let brand_h = if horizontal {
        176.0
    } else {
        176.0 + 12.0 + word_h + 6.0 + 26.0
    };
    let (brand_row, _) = ui.allocate_exact_size(Vec2::new(w, brand_h), egui::Sense::hover());
    if horizontal {
        let group_w = 176.0 + 22.0 + word_w;
        let badge = Rect::from_min_size(
            Pos2::new(brand_row.center().x - group_w * 0.5, brand_row.min.y),
            Vec2::splat(176.0),
        );
        let col_h = word_h + 6.0 + 26.0;
        let word = Rect::from_min_size(
            Pos2::new(badge.max.x + 22.0, brand_row.center().y - col_h * 0.5),
            Vec2::new(word_w, word_h),
        );
        p.image(app.home_art.badge.id(), badge, uv, Color32::WHITE);
        p.image(app.home_art.wordmark.id(), word, uv, Color32::WHITE);
        p.text(
            Pos2::new(word.min.x + 6.0, word.max.y + 6.0),
            Align2::LEFT_TOP,
            t("El bordado Open Source"),
            FontId::proportional(20.0),
            cream_alpha(230),
        );
    } else {
        let badge = Rect::from_min_size(
            Pos2::new(brand_row.center().x - 88.0, brand_row.min.y),
            Vec2::splat(176.0),
        );
        let word = Rect::from_min_size(
            Pos2::new(brand_row.center().x - word_w * 0.5, badge.max.y + 12.0),
            Vec2::new(word_w, word_h),
        );
        p.image(app.home_art.badge.id(), badge, uv, Color32::WHITE);
        p.image(app.home_art.wordmark.id(), word, uv, Color32::WHITE);
        p.text(
            Pos2::new(brand_row.center().x, word.max.y + 6.0),
            Align2::CENTER_TOP,
            t("El bordado Open Source"),
            FontId::proportional(20.0),
            cream_alpha(230),
        );
    }

    // ── Nuevo diseño ─────────────────────────────────────────────────
    ui.add_space(28.0);
    let (button_row, _) = ui.allocate_exact_size(Vec2::new(w, 72.0), egui::Sense::hover());
    let button_w = 320.0_f32.min((w - 40.0).max(240.0));
    let button = Rect::from_center_size(button_row.center(), Vec2::new(button_w, 72.0));
    let button_resp = ui
        .interact(
            button,
            egui::Id::new("home_new_design"),
            egui::Sense::click(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand);

    // Sombra difusa y borde inferior sólido.
    for i in (0..6).rev() {
        let grow = 2.0 + i as f32 * 4.0;
        let alpha = (26.0 * (1.0 - i as f32 / 6.0)).round() as u8;
        p.rect_filled(
            button.translate(Vec2::new(0.0, 14.0)).expand(grow),
            18.0 + grow,
            Color32::from_rgba_unmultiplied(0, 0, 0, alpha),
        );
    }
    p.rect_filled(
        button.translate(Vec2::new(0.0, 6.0)),
        18.0,
        HOME_RED_DARK,
    );
    let fill = if button_resp.hovered() {
        lerp_color(HOME_RED, Color32::WHITE, 0.06)
    } else {
        HOME_RED
    };
    p.rect_filled(button, 18.0, fill);
    dashed_round_rect(
        &p,
        button.shrink(8.0),
        11.0,
        Stroke::new(2.0_f32, cream_alpha(217)),
        10.0,
        8.0,
    );
    let label_font = FontId::proportional(24.0);
    let label_w = p
        .layout_no_wrap(t("Nuevo diseño").into(), label_font, Color32::WHITE)
        .size()
        .x;
    let group_w = 26.0 + 14.0 + label_w;
    let start = button.center().x - group_w * 0.5;
    let plus = Pos2::new(start + 13.0, button.center().y);
    let plus_stroke = Stroke::new(3.6_f32, Color32::WHITE);
    p.line_segment(
        [plus + Vec2::new(-9.0, 0.0), plus + Vec2::new(9.0, 0.0)],
        plus_stroke,
    );
    p.line_segment(
        [plus + Vec2::new(0.0, -9.0), plus + Vec2::new(0.0, 9.0)],
        plus_stroke,
    );
    p.circle_filled(plus + Vec2::new(-9.0, 0.0), 1.8, Color32::WHITE);
    p.circle_filled(plus + Vec2::new(9.0, 0.0), 1.8, Color32::WHITE);
    p.circle_filled(plus + Vec2::new(0.0, -9.0), 1.8, Color32::WHITE);
    p.circle_filled(plus + Vec2::new(0.0, 9.0), 1.8, Color32::WHITE);
    paint_bold(
        &p,
        Pos2::new(start + 40.0, button.center().y),
        Align2::LEFT_CENTER,
        t("Nuevo diseño"),
        24.0,
        Color32::WHITE,
    );
    if button_resp.clicked() {
        action = Some(HomeAction::NewDesign);
    }

    // ── Recientes ────────────────────────────────────────────────────
    ui.add_space(28.0);
    let entries = home_recent(app);
    let n = entries.len();
    let panel_h = if n == 0 {
        22.0 + 24.0 + 8.0 + 70.0 + 14.0
    } else {
        22.0 + 24.0 + 8.0 + n as f32 * 76.0 + 14.0
    };
    let (panel, _) = ui.allocate_exact_size(Vec2::new(w, panel_h), egui::Sense::hover());
    p.rect_filled(panel, 22.0, HOME_PANEL);
    dashed_round_rect(
        &p,
        panel,
        22.0,
        Stroke::new(2.0_f32, cream_alpha(71)),
        8.0,
        6.0,
    );
    let inner_l = panel.min.x + 36.0;
    let inner_r = panel.max.x - 36.0;
    paint_bold(
        &p,
        Pos2::new(inner_l, panel.min.y + 22.0),
        Align2::LEFT_TOP,
        t("Abiertos recientemente"),
        20.0,
        HOME_CREAM,
    );
    let link_text = t("Abrir otro diseño…");
    let link_font = FontId::proportional(14.0);
    let link_w = p
        .layout_no_wrap(link_text.into(), link_font.clone(), HOME_GREEN)
        .size()
        .x;
    let link_rect = Rect::from_min_size(
        Pos2::new(inner_r - link_w, panel.min.y + 24.0),
        Vec2::new(link_w, 18.0),
    );
    let link_resp = ui
        .interact(
            link_rect.expand2(Vec2::new(5.0, 4.0)),
            egui::Id::new("home_open_other"),
            egui::Sense::click(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    p.text(
        Pos2::new(inner_r, panel.min.y + 22.0),
        Align2::RIGHT_TOP,
        link_text,
        link_font,
        if link_resp.hovered() {
            HOME_AMBER
        } else {
            HOME_GREEN
        },
    );
    if link_resp.clicked() {
        action = Some(HomeAction::OpenOther);
    }

    let rows_top = panel.min.y + 22.0 + 24.0 + 8.0;
    for (i, entry) in entries.iter().enumerate() {
        let top = rows_top + i as f32 * 76.0;
        let row = Rect::from_min_max(Pos2::new(inner_l, top), Pos2::new(inner_r, top + 76.0));
        let row_resp = ui
            .interact(
                row,
                egui::Id::new(("home_recent", i)),
                egui::Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if row_resp.hovered() {
            p.rect_filled(row, 12.0, cream_alpha(10));
        }

        let plate =
            Rect::from_center_size(Pos2::new(row.min.x + 28.0, row.center().y), Vec2::splat(56.0));
        p.rect_filled(plate, 12.0, Color32::from_rgb(0xC9, 0xD0, 0xDC));
        let thumb_rect = plate.shrink(6.0);
        p.rect_filled(thumb_rect, 9.0, Color32::from_rgb(0xFF, 0xF8, 0xEE));
        if let Some(tex) = app.recent_thumb(&ctx, &entry.path, entry.thumb.as_deref()) {
            let s = tex.size_vec2();
            let k = (thumb_rect.width() / s.x).min(thumb_rect.height() / s.y);
            p.image(
                tex.id(),
                Rect::from_center_size(thumb_rect.center(), s * k),
                uv,
                Color32::WHITE,
            );
        } else {
            draw_home_thumb_placeholder(&p, thumb_rect);
        }

        let text_x = plate.max.x + 18.0;
        let badge_text = if entry.format.is_empty() {
            "—".to_string()
        } else {
            entry.format.clone()
        };
        let badge_font = FontId::proportional(12.0);
        let badge_w = (p
            .layout_no_wrap(badge_text.clone(), badge_font.clone(), HOME_NAVY)
            .size()
            .x
            + 16.0)
            .max(34.0);
        let badge_right = inner_r - 96.0 - 18.0;
        let name_font = FontId::proportional(16.0);
        let name_max = (badge_right - badge_w - 16.0 - text_x).max(40.0);
        let name = ellipsize(&p, &entry.name, &name_font, name_max);
        paint_bold(
            &p,
            Pos2::new(text_x, row.center().y - 11.0),
            Align2::LEFT_CENTER,
            &name,
            16.0,
            HOME_CREAM,
        );
        p.text(
            Pos2::new(text_x, row.center().y + 12.0),
            Align2::LEFT_CENTER,
            &entry.subtitle,
            FontId::proportional(13.0),
            HOME_MUTED,
        );
        let badge = Rect::from_min_size(
            Pos2::new(badge_right - badge_w, row.center().y - 11.0),
            Vec2::new(badge_w, 22.0),
        );
        p.rect_filled(badge, 6.0, HOME_AMBER);
        paint_bold(
            &p,
            badge.center(),
            Align2::CENTER_CENTER,
            &badge_text,
            12.0,
            HOME_NAVY,
        );
        if !entry.date.is_empty() {
            p.text(
                Pos2::new(inner_r, row.center().y),
                Align2::RIGHT_CENTER,
                &entry.date,
                FontId::proportional(13.0),
                HOME_MUTED,
            );
        }
        if i + 1 < n {
            dashed_hline(
                &p,
                Pos2::new(row.min.x, row.max.y),
                Pos2::new(row.max.x, row.max.y),
                Stroke::new(1.0_f32, cream_alpha(41)),
                6.0,
                4.0,
            );
        }
        let row_resp = row_resp.on_hover_text(entry.path.display().to_string());
        if row_resp.clicked() {
            action = Some(HomeAction::Recent(entry.path.clone()));
        }
    }

    if n == 0 {
        p.text(
            Pos2::new(panel.center().x, panel.min.y + 54.0),
            Align2::CENTER_TOP,
            t("Aún no hay diseños recientes"),
            FontId::proportional(15.0),
            HOME_MUTED,
        );
        p.text(
            Pos2::new(panel.center().x, panel.min.y + 78.0),
            Align2::CENTER_TOP,
            t("Crea un diseño nuevo o abre un archivo guardado."),
            FontId::proportional(13.0),
            cream_alpha(150),
        );
    }

    // ── Pie ──────────────────────────────────────────────────────────
    let footer_gap = (screen_bottom - 28.0 - 40.0 - ui.cursor().top()).max(32.0);
    ui.add_space(footer_gap);
    let (footer, _) = ui.allocate_exact_size(Vec2::new(w, 40.0), egui::Sense::hover());
    let github_text = t("Ver el proyecto en GitHub");
    let github_font = FontId::proportional(14.0);
    let github_text_w = p
        .layout_no_wrap(github_text.into(), github_font.clone(), HOME_CREAM)
        .size()
        .x;
    let pill_w = (16.0 + 22.0 + 10.0 + github_text_w + 16.0).min(w);
    let pill = Rect::from_min_size(
        Pos2::new(footer.min.x, footer.center().y - 20.0),
        Vec2::new(pill_w, 40.0),
    );
    let github_resp = ui
        .interact(pill, egui::Id::new("home_github"), egui::Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    p.rect_filled(
        pill,
        20.0,
        cream_alpha(if github_resp.hovered() { 34 } else { 26 }),
    );
    p.image(
        app.home_art.github.id(),
        Rect::from_center_size(
            Pos2::new(pill.min.x + 16.0 + 11.0, pill.center().y),
            Vec2::splat(22.0),
        ),
        uv,
        Color32::WHITE,
    );
    paint_bold(
        &p,
        Pos2::new(pill.min.x + 16.0 + 22.0 + 10.0, pill.center().y),
        Align2::LEFT_CENTER,
        github_text,
        14.0,
        HOME_CREAM,
    );
    if github_resp.clicked() {
        action = Some(HomeAction::Github);
    }
    p.text(
        Pos2::new(footer.max.x, footer.center().y),
        Align2::RIGHT_CENTER,
        &format!("v{}", env!("CARGO_PKG_VERSION")),
        FontId::proportional(13.0),
        HOME_MUTED,
    );

    if !app.message.is_empty() {
        ui.add_space(14.0);
        let (message, _) = ui.allocate_exact_size(Vec2::new(w, 20.0), egui::Sense::hover());
        let font = FontId::proportional(13.0);
        let text = ellipsize(&p, &app.message, &font, (w - 40.0).max(40.0));
        p.text(
            message.center(),
            Align2::CENTER_CENTER,
            text,
            font,
            HOME_AMBER,
        );
    }

    ui.add_space(28.0);
    action
}

fn draw_home(ctx: &egui::Context, app: &mut App) {
    let mut action = None;
    egui::CentralPanel::default()
        .frame(egui::Frame::none().fill(HOME_NAVY))
        .show(ctx, |ui| {
            let view = ui.max_rect();
            let p = ui.painter().clone();
            paint_home_background(&p, view);
            paint_home_decor(&p, view, &app.home_art);
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.add_space(48.0);
                    let avail = ui.available_width();
                    let w = 780.0_f32.min((avail - 48.0).max(320.0));
                    let pad = ((avail - w) * 0.5).max(24.0);
                    ui.horizontal(|ui| {
                        ui.add_space(pad);
                        ui.vertical(|ui| {
                            ui.set_width(w);
                            action = home_content(ui, app, w, view.max.y);
                        });
                    });
                });
        });

    match action {
        Some(HomeAction::NewDesign) => {
            app.new_document();
            app.viewer.reset();
            app.screen = Screen::Editor;
        }
        Some(HomeAction::OpenOther) => app.open_file_dialog(),
        Some(HomeAction::Recent(path)) => app.open_recent(&path),
        Some(HomeAction::Github) => {
            ctx.open_url(egui::OpenUrl::new_tab(
                "https://github.com/edubox/EmbroideryCraft",
            ));
        }
        None => {}
    }
}

fn tool_button(
    ui: &mut egui::Ui,
    app: &App,
    cell_w: f32,
    tool: Tool,
    icon_key: &'static str,
    label: &str,
    tip: &str,
    has_more: bool,
) -> egui::Response {
    let selected = match tool {
        Tool::Stub(StubTool::ShowNodes) => app.edit.view_nodes,
        Tool::Stub(StubTool::ShowBezier) => app.edit.view_bezier,
        Tool::Stub(StubTool::ShowStitchAngles) => app.edit.view_stitch_angles,
        Tool::Stub(StubTool::ShowEntryExit) => app.edit.view_entry_exit,
        _ => app.edit.tool == tool,
    };
    let size = Vec2::new(cell_w, 54.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let fill = if selected {
        app.selected_bg()
    } else if resp.hovered() {
        app.hover_bg()
    } else {
        app.chrome()
    };
    ui.painter().rect_filled(rect, 3.0, fill);
    ui.painter()
        .rect_stroke(rect, 3.0, Stroke::new(1.0_f32, app.chrome_border()));
    // Icono (PNG 64×64 mostrado a 24 px, filtrado lineal)
    if let Some(tex) = app.icons.get(icon_key) {
        let center = Pos2::new(rect.center().x, rect.top() + 16.0);
        ui.painter().image(
            tex.id(),
            Rect::from_center_size(center, Vec2::splat(24.0)),
            Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            Color32::WHITE,
        );
    }
    // Etiqueta pequeña bajo el icono
    ui.painter().text(
        Pos2::new(rect.center().x, rect.bottom() - 8.0),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(9.0),
        app.label_fg(),
    );
    // Triángulo en la esquina inferior derecha si el grupo tiene más
    // herramientas (pulsación larga o clic derecho abre la barra).
    if has_more {
        let c = Pos2::new(rect.right() - 5.0, rect.bottom() - 4.0);
        ui.painter().add(egui::Shape::convex_polygon(
            vec![
                Pos2::new(c.x - 8.0, c.y),
                Pos2::new(c.x, c.y),
                Pos2::new(c.x, c.y - 8.0),
            ],
            app.label_fg(),
            Stroke::NONE,
        ));
    }
    resp.on_hover_text(tip)
}

/// Aplica la selección de una herramienta (incluye los conmutadores de vista).
fn select_tool(app: &mut App, tool: Tool) {
    app.edit.pending.clear();
    app.edit.drag_start = None;
    app.edit.drag_cur = None;
    app.edit.freehand.clear();
    app.edit.monogram_at = None;
    app.edit.team_at = None;
    if let Tool::Stub(k) = tool {
        match k {
            StubTool::ShowNodes => {
                app.edit.view_nodes = !app.edit.view_nodes;
                return;
            }
            StubTool::ShowBezier => {
                app.edit.view_bezier = !app.edit.view_bezier;
                return;
            }
            StubTool::ShowStitchAngles => {
                app.edit.view_stitch_angles = !app.edit.view_stitch_angles;
                return;
            }
            StubTool::ShowEntryExit => {
                app.edit.view_entry_exit = !app.edit.view_entry_exit;
                return;
            }
            StubTool::MultiBlend => {
                menus::blend_selected(app);
                app.edit.tool = Tool::Select;
                return;
            }
            StubTool::AutoDigitizing => {
                app.auto_digitize_dialog();
                return;
            }
            _ => {}
        }
    }
    app.edit.tool = tool;
}

/// Selector de fuente con buscador. Incluye las fuentes incrustadas y las
/// tipografías del sistema (TTF/OTF). Devuelve `true` si cambió la selección.
fn font_combo(ui: &mut egui::Ui, id: &str, width: f32, sel: &mut usize) -> bool {
    let mut changed = false;
    let mut picked = None;
    egui::ComboBox::from_id_salt(id)
        .width(width)
        .selected_text(design::font_name(*sel))
        .show_ui(ui, |ui| {
            let filter_id = ui.id().with("filtro_fuente");
            let mut filter = ui
                .data(|d| d.get_temp::<String>(filter_id))
                .unwrap_or_default();
            ui.add(
                egui::TextEdit::singleline(&mut filter)
                    .hint_text(t("Buscar fuente…").to_string())
                    .desired_width(width.max(160.0)),
            );
            ui.data_mut(|d| d.insert_temp(filter_id, filter.clone()));
            let needle = filter.trim().to_lowercase();
            egui::ScrollArea::vertical()
                .max_height(260.0)
                .show(ui, |ui| {
                    for i in 0..design::font_count() {
                        let name = design::font_name(i);
                        if !needle.is_empty() && !name.to_lowercase().contains(&needle) {
                            continue;
                        }
                        if ui.selectable_label(*sel == i, name).clicked() {
                            picked = Some(i);
                        }
                    }
                });
        });
    if let Some(i) = picked {
        *sel = i;
        changed = true;
        ui.close_menu();
    }
    changed
}

/// Botón compacto de icono para toolbars y barras de acciones.
fn icon_button(
    ui: &mut egui::Ui,
    app: &App,
    key: &str,
    size: Vec2,
    tip: &str,
    enabled: bool,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let hovered = enabled && resp.hovered();
    let fill = if hovered {
        app.hover_bg()
    } else {
        app.chrome()
    };
    ui.painter().rect_filled(rect, 3.0, fill);
    ui.painter()
        .rect_stroke(rect, 3.0, Stroke::new(1.0_f32, app.chrome_border()));
    let tint = if enabled {
        Color32::WHITE
    } else {
        Color32::from_white_alpha(160)
    };
    if let Some(tex) = app.icons.get(key) {
        let icon = (size.x.min(size.y) - 8.0).max(12.0);
        ui.painter().image(
            tex.id(),
            Rect::from_center_size(rect.center(), Vec2::splat(icon)),
            Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            tint,
        );
    }
    let resp = resp.on_hover_text(tip);
    enabled && resp.clicked()
}

/// Pinta un icono sin interacción (para adornar un control existente).
fn icon_image(ui: &mut egui::Ui, app: &App, key: &str, size: Vec2) {
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    if let Some(tex) = app.icons.get(key) {
        ui.painter().image(
            tex.id(),
            rect,
            Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            Color32::WHITE,
        );
    }
}

/// Botón de zoom dibujado (lupa con + o −) para la barra de colorway.
fn zoom_icon_button(ui: &mut egui::Ui, plus: bool, tip: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(22.0, 22.0), egui::Sense::click());
    let painter = ui.painter();
    if resp.hovered() {
        painter.rect_filled(rect, 3.0, Color32::from_rgb(0xDC, 0xE8, 0xF5));
    }
    let col = Color32::from_rgb(0x2C, 0x5A, 0x8A);
    let lens = rect.center() + Vec2::new(-1.5, -1.5);
    let r = 5.5;
    painter.circle_stroke(lens, r, Stroke::new(1.3_f32, col));
    painter.line_segment(
        [lens + Vec2::new(r * 0.72, r * 0.72), rect.center() + Vec2::new(7.5, 7.5)],
        Stroke::new(1.6_f32, col),
    );
    painter.line_segment(
        [lens - Vec2::new(3.0, 0.0), lens + Vec2::new(3.0, 0.0)],
        Stroke::new(1.3_f32, col),
    );
    if plus {
        painter.line_segment(
            [lens - Vec2::new(0.0, 3.0), lens + Vec2::new(0.0, 3.0)],
            Stroke::new(1.3_f32, col),
        );
    }
    resp.on_hover_text(tip).clicked()
}

/// Línea discontinua para pictogramas (guiones de 3 px).
fn draw_dashed_line(p: &egui::Painter, a: Pos2, b: Pos2, stroke: Stroke) {
    let d = b - a;
    let len = d.length();
    if len < 0.01 {
        return;
    }
    let dir = d / len;
    let mut t = 0.0;
    while t < len {
        let t2 = (t + 3.0).min(len);
        p.line_segment([a + dir * t, a + dir * t2], stroke);
        t += 6.0;
    }
}

/// Botón de pictograma vectorial (30×26) con estado activo y tooltip.
fn glyph_icon_button(ui: &mut egui::Ui, glyph: Glyph, active: bool, tip: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(30.0, 26.0), egui::Sense::click());
    let dark = ui.visuals().dark_mode;
    let p = ui.painter();
    if active {
        let fill = if dark {
            theme_selected(true)
        } else {
            Color32::from_rgb(0xCC, 0xE0, 0xF5)
        };
        let border = if dark {
            theme_border(true)
        } else {
            Color32::from_rgb(0x7A, 0xA6, 0xD0)
        };
        p.rect_filled(rect, 3.0, fill);
        p.rect_stroke(rect, 3.0, Stroke::new(1.0_f32, border));
    } else if resp.hovered() {
        let fill = if dark {
            theme_hover(true)
        } else {
            Color32::from_rgb(0xE6, 0xEC, 0xF2)
        };
        p.rect_filled(rect, 3.0, fill);
    }
    let c = if active {
        if dark {
            Color32::from_rgb(0x8F, 0xBF, 0xF2)
        } else {
            Color32::from_rgb(0x00, 0x50, 0xB0)
        }
    } else if dark {
        theme_fg(true)
    } else {
        Color32::from_rgb(0x33, 0x3A, 0x44)
    };
    let ctr = rect.center();
    match glyph {
        Glyph::ZoomOut | Glyph::ZoomIn => {
            let lens = ctr + Vec2::new(-2.0, -2.0);
            let r = 5.5;
            p.circle_stroke(lens, r, Stroke::new(1.4_f32, c));
            p.line_segment(
                [lens + Vec2::new(r * 0.72, r * 0.72), ctr + Vec2::new(7.0, 7.0)],
                Stroke::new(1.6_f32, c),
            );
            p.line_segment(
                [lens - Vec2::new(3.0, 0.0), lens + Vec2::new(3.0, 0.0)],
                Stroke::new(1.4_f32, c),
            );
            if matches!(glyph, Glyph::ZoomIn) {
                p.line_segment(
                    [lens - Vec2::new(0.0, 3.0), lens + Vec2::new(0.0, 3.0)],
                    Stroke::new(1.4_f32, c),
                );
            }
        }
        Glyph::Fit => {
            let r = Rect::from_center_size(ctr, Vec2::splat(12.0));
            p.rect_stroke(r, 1.0, Stroke::new(1.2_f32, c));
            p.line_segment([r.left_top(), r.center()], Stroke::new(1.0_f32, c));
            p.line_segment([r.right_bottom(), r.center()], Stroke::new(1.0_f32, c));
        }
        Glyph::Grid => {
            for d in [-4.0_f32, 0.0, 4.0] {
                p.line_segment(
                    [ctr + Vec2::new(d, -6.0), ctr + Vec2::new(d, 6.0)],
                    Stroke::new(1.0_f32, c),
                );
                p.line_segment(
                    [ctr + Vec2::new(-6.0, d), ctr + Vec2::new(6.0, d)],
                    Stroke::new(1.0_f32, c),
                );
            }
        }
        Glyph::Rulers => {
            p.line_segment(
                [ctr + Vec2::new(-9.0, 4.0), ctr + Vec2::new(9.0, 4.0)],
                Stroke::new(1.3_f32, c),
            );
            for (i, dx) in [-6.0_f32, -2.0, 2.0, 6.0].iter().enumerate() {
                let h = if i % 2 == 0 { 6.0 } else { 4.0 };
                p.line_segment(
                    [ctr + Vec2::new(*dx, 4.0), ctr + Vec2::new(*dx, 4.0 - h)],
                    Stroke::new(1.0_f32, c),
                );
            }
        }
        Glyph::Stitches => {
            let pts = vec![
                ctr + Vec2::new(-9.0, 4.0),
                ctr + Vec2::new(-4.5, -3.0),
                ctr + Vec2::new(0.0, 4.0),
                ctr + Vec2::new(4.5, -3.0),
                ctr + Vec2::new(9.0, 4.0),
            ];
            p.add(egui::Shape::line(pts, Stroke::new(1.4_f32, c)));
        }
        Glyph::TrueView => {
            p.circle_stroke(ctr, 6.0, Stroke::new(1.2_f32, c));
            p.circle_filled(ctr, 2.2, c);
            p.line_segment(
                [ctr + Vec2::new(-9.0, 0.0), ctr + Vec2::new(9.0, 0.0)],
                Stroke::new(1.0_f32, c),
            );
        }
        Glyph::Options => {
            p.circle_stroke(ctr, 4.0, Stroke::new(1.3_f32, c));
            for k in 0..6 {
                let a = k as f32 * std::f32::consts::TAU / 6.0;
                let d = Vec2::new(a.cos(), a.sin());
                p.line_segment([ctr + d * 5.0, ctr + d * 7.5], Stroke::new(1.3_f32, c));
            }
        }
        Glyph::Hoops => {
            let r = Rect::from_center_size(ctr, Vec2::new(16.0, 12.0));
            p.rect_stroke(r, 1.0, Stroke::new(1.3_f32, c));
            for pt in [r.left_top(), r.right_top(), r.left_bottom(), r.right_bottom()] {
                p.circle_filled(pt, 1.2, c);
            }
        }
        Glyph::Player => {
            p.add(egui::Shape::convex_polygon(
                vec![
                    ctr + Vec2::new(-4.0, -6.0),
                    ctr + Vec2::new(-4.0, 6.0),
                    ctr + Vec2::new(7.0, 0.0),
                ],
                c,
                Stroke::new(0.0_f32, Color32::TRANSPARENT),
            ));
        }
        Glyph::Info => {
            p.circle_stroke(ctr, 6.5, Stroke::new(1.3_f32, c));
            p.circle_filled(ctr + Vec2::new(0.0, -3.0), 1.2, c);
            p.line_segment(
                [ctr + Vec2::new(0.0, -0.5), ctr + Vec2::new(0.0, 4.0)],
                Stroke::new(1.3_f32, c),
            );
        }
        Glyph::MirrorH => {
            draw_dashed_line(
                &p,
                ctr - Vec2::new(0.0, 7.0),
                ctr + Vec2::new(0.0, 7.0),
                Stroke::new(1.0_f32, c),
            );
            p.add(egui::Shape::convex_polygon(
                vec![
                    ctr + Vec2::new(-8.0, -5.0),
                    ctr + Vec2::new(-8.0, 5.0),
                    ctr + Vec2::new(-2.0, 0.0),
                ],
                Color32::TRANSPARENT,
                Stroke::new(1.2_f32, c),
            ));
            p.add(egui::Shape::convex_polygon(
                vec![
                    ctr + Vec2::new(8.0, -5.0),
                    ctr + Vec2::new(8.0, 5.0),
                    ctr + Vec2::new(2.0, 0.0),
                ],
                Color32::TRANSPARENT,
                Stroke::new(1.2_f32, c),
            ));
        }
        Glyph::MirrorV => {
            draw_dashed_line(
                &p,
                ctr - Vec2::new(7.0, 0.0),
                ctr + Vec2::new(7.0, 0.0),
                Stroke::new(1.0_f32, c),
            );
            for sy in [-1.0_f32, 1.0] {
                let base = ctr + Vec2::new(0.0, 8.0 * sy);
                let tip = ctr + Vec2::new(0.0, 2.0 * sy);
                p.add(egui::Shape::convex_polygon(
                    vec![
                        base + Vec2::new(-5.0, 0.0),
                        base + Vec2::new(5.0, 0.0),
                        tip,
                    ],
                    Color32::TRANSPARENT,
                    Stroke::new(1.2_f32, c),
                ));
            }
        }
        Glyph::Duplicate => {
            p.rect_stroke(
                Rect::from_min_size(ctr + Vec2::new(-7.0, -7.0), Vec2::new(9.0, 9.0)),
                1.0,
                Stroke::new(1.2_f32, c),
            );
            p.rect_stroke(
                Rect::from_min_size(ctr + Vec2::new(-2.0, -2.0), Vec2::new(9.0, 9.0)),
                1.0,
                Stroke::new(1.2_f32, c),
            );
        }
        Glyph::Lock => {
            let body = Rect::from_min_size(ctr + Vec2::new(-6.0, -1.0), Vec2::new(12.0, 9.0));
            p.rect_stroke(body, 1.5, Stroke::new(1.2_f32, c));
            p.circle_stroke(ctr + Vec2::new(0.0, -1.0), 4.0, Stroke::new(1.2_f32, c));
            p.circle_filled(ctr + Vec2::new(0.0, 3.0), 1.1, c);
        }
    }
    resp.on_hover_text(tip).clicked()
}

/// Título de sección del docker de propiedades, con aire arriba y abajo.
fn props_heading(ui: &mut egui::Ui, title: &str) {
    let color = if ui.visuals().dark_mode {
        Color32::from_rgb(0xA8, 0xAB, 0xB2)
    } else {
        Color32::from_rgb(0x5B, 0x67, 0x76)
    };
    ui.add_space(6.0);
    ui.add(
        egui::Label::new(
            egui::RichText::new(title.to_uppercase())
                .size(10.0)
                .strong()
                .color(color),
        )
        .selectable(false),
    );
    ui.add_space(1.0);
}

/// Separador vertical de altura fija para cintas horizontales.
/// `ui.separator()` dentro de un layout horizontal toma toda la altura
/// disponible y estira el panel que lo contiene.
fn vsep(ui: &mut egui::Ui) {
    let alto = 18.0;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(7.0, alto), egui::Sense::hover());
    let x = rect.center().x;
    let c = ui.visuals().widgets.noninteractive.bg_stroke.color;
    ui.painter().line_segment(
        [
            egui::pos2(x, rect.center().y - alto * 0.45),
            egui::pos2(x, rect.center().y + alto * 0.45),
        ],
        egui::Stroke::new(1.0_f32, c),
    );
}

/// Marco de una barra de herramientas "flexible": crece en vertical cuando
/// los controles ya no caben a lo ancho y bajan a una nueva fila.
fn bar_frame(app: &App) -> egui::Frame {
    egui::Frame::none()
        .fill(app.chrome())
        .inner_margin(egui::Margin {
            left: 6.0,
            right: 6.0,
            top: 4.0,
            bottom: 4.0,
        })
}

/// Fila de la barra de estado: texto recortado a la izquierda y datos fijos
/// a la derecha, sin solaparse aunque la ventana sea estrecha.
/// Color del punto que marca el grupo de una pestaña.
fn group_color(g: u8) -> Color32 {
    match g % 5 {
        0 => Color32::from_rgb(0xE0, 0x5A, 0x5A),
        1 => Color32::from_rgb(0xE0, 0xA5, 0x3A),
        2 => Color32::from_rgb(0x4F, 0xB3, 0x6A),
        3 => Color32::from_rgb(0x4A, 0x8F, 0xE0),
        _ => Color32::from_rgb(0xA7, 0x6B, 0xD6),
    }
}

fn status_row(ui: &mut egui::Ui, left: egui::RichText, right: String, right_color: Color32) {
    ui.horizontal(|ui| {
        ui.add_space(6.0);
        let font = egui::TextStyle::Body.resolve(ui.style());
        let galley = ui
            .painter()
            .layout_no_wrap(right.clone(), font, right_color);
        let reserve = galley.size().x + 16.0;
        let width = (ui.available_width() - reserve).max(40.0);
        ui.add_sized(
            [width, 16.0],
            egui::Label::new(left).truncate().selectable(false),
        );
        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(6.0);
            ui.add(
                egui::Label::new(egui::RichText::new(right).color(right_color))
                    .selectable(false),
            );
        });
    });
}

/// Cabecera integrada de un docker: título y botón para ocultarlo.
fn panel_header(ui: &mut egui::Ui, app: &App, title: &str) -> bool {
    let mut close = false;
    ui.horizontal(|ui| {
        ui.add(
            egui::Label::new(
                egui::RichText::new(title)
                    .size(13.5)
                    .strong()
                    .color(app.label_fg()),
            )
            .selectable(false),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if icon_button(
                ui,
                app,
                "panel-close",
                Vec2::new(18.0, 18.0),
                t("Cerrar panel (deja los iconos)"),
                true,
            ) {
                close = true;
            }
        });
    });
    ui.add_space(4.0);
    ui.separator();
    ui.add_space(2.0);
    close
}

/// Estado de la barra flotante de un grupo de la paleta.
///
/// El clic derecho deja el cierre exterior armado de inmediato. La pulsación
/// larga espera a que se suelte el botón y arma el cierre un frame después,
/// para no cerrar la barra con el mismo gesto que la abrió.
#[derive(Clone, Debug)]
struct FlyoutState {
    /// Grupo abierto; `usize::MAX` = ninguno.
    open: usize,
    /// Rectángulo del botón que abrió la barra.
    anchor: Option<Rect>,
    /// Se abrió con una pulsación que aún no se ha soltado.
    wait_release: bool,
    /// Hay que armar la capa de cierre en el siguiente frame.
    arm_next: bool,
    /// La capa de cierre ya puede capturar clics.
    armed: bool,
}

impl FlyoutState {
    fn new() -> Self {
        Self {
            open: usize::MAX,
            anchor: None,
            wait_release: false,
            arm_next: false,
            armed: false,
        }
    }

    fn is_open(&self) -> bool {
        self.open != usize::MAX
    }

    /// Abre el grupo `gi` anclado al botón `rect`.
    fn open_at(&mut self, gi: usize, rect: Rect, long_press: bool) {
        self.open = gi;
        self.anchor = Some(rect);
        self.wait_release = long_press;
        self.arm_next = false;
        self.armed = !long_press;
    }

    fn close(&mut self) {
        self.open = usize::MAX;
        self.anchor = None;
        self.wait_release = false;
        self.arm_next = false;
        self.armed = false;
    }

    /// Avanza la espera de soltar/armar. Devuelve `true` si cambió el estado.
    fn after_input(&mut self, any_down: bool) -> bool {
        if self.wait_release {
            if !any_down {
                self.wait_release = false;
                self.arm_next = true;
                return true;
            }
        } else if self.arm_next {
            self.arm_next = false;
            self.armed = true;
            return true;
        }
        false
    }
}

/// Abre la barra flotante de un grupo.
fn open_group_flyout(app: &mut App, gi: usize, rect: Rect, long_press: bool) {
    app.suppress_click = long_press;
    app.flyout.open_at(gi, rect, long_press);
}

fn close_group_flyout(app: &mut App) {
    app.flyout.close();
}

/// Botón compacto (icono solo) para la barra flotante de un grupo.
fn flyout_tool_button(
    ui: &mut egui::Ui,
    app: &App,
    tool: Tool,
    icon_key: &'static str,
    label: &str,
) -> bool {
    let selected = match tool {
        Tool::Stub(StubTool::ShowNodes) => app.edit.view_nodes,
        Tool::Stub(StubTool::ShowBezier) => app.edit.view_bezier,
        Tool::Stub(StubTool::ShowStitchAngles) => app.edit.view_stitch_angles,
        Tool::Stub(StubTool::ShowEntryExit) => app.edit.view_entry_exit,
        _ => app.edit.tool == tool,
    };
    let size = Vec2::new(40.0, 40.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let fill = if selected {
        app.selected_bg()
    } else if resp.hovered() {
        app.hover_bg()
    } else {
        app.chrome()
    };
    ui.painter().rect_filled(rect, 3.0, fill);
    ui.painter()
        .rect_stroke(rect, 3.0, Stroke::new(1.0_f32, app.chrome_border()));
    if let Some(tex) = app.icons.get(icon_key) {
        ui.painter().image(
            tex.id(),
            Rect::from_center_size(rect.center(), Vec2::splat(26.0)),
            Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            Color32::WHITE,
        );
    }
    resp.on_hover_text(label).clicked()
}

fn swatch(ui: &mut egui::Ui, color: Color32, selected: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(20.0, 16.0), egui::Sense::click());
    ui.painter().rect_filled(rect, 2.0, color);
    ui.painter().rect_stroke(rect, 2.0, Stroke::new(if selected { 2.5 } else { 1.0_f32 }, if selected { Color32::BLACK } else { CHROME_BORDER }));
    resp.clicked()
}

/// Muestra procedural de puntada para las paletas Contornos/Rellenos.
fn draw_stitch_sample(
    ui: &egui::Ui,
    rect: egui::Rect,
    outline: bool,
    index: usize,
    selected: bool,
) {
    let p = ui.painter().with_clip_rect(egui::Rect::from_min_max(
        egui::pos2(rect.left() - 1.0, rect.top() - 1.0),
        egui::pos2(rect.right() + 1.0, rect.bottom() + 1.0),
    ));
    let fill = if selected {
        Color32::from_rgb(0xCC, 0xE0, 0xF5)
    } else {
        Color32::from_rgb(0xF6, 0xF6, 0xF6)
    };
    p.rect_filled(rect, 2.0, fill);
    p.rect_stroke(
        rect,
        2.0,
        Stroke::new(if selected { 1.6 } else { 0.8_f32 }, CHROME_BORDER),
    );
    let red = Color32::from_rgb(0xE8, 0x11, 0x23);
    let l = rect.left() + 3.0;
    let r = rect.right() - 3.0;
    let t = rect.top() + 3.0;
    let b = rect.bottom() - 3.0;
    let cy = (t + b) / 2.0;
    let seg = |x1: f32, y1: f32, x2: f32, y2: f32| {
        p.line_segment(
            [egui::pos2(x1, y1), egui::pos2(x2, y2)],
            Stroke::new(1.4_f32, red),
        );
    };
    if outline {
        match index % 12 {
            0 => seg(l, cy, r, cy),
            1 => {
                seg(l, cy - 3.0, r, cy - 3.0);
                seg(l, cy, r, cy);
                seg(l, cy + 3.0, r, cy + 3.0);
            }
            2 => {
                seg(l, cy, r, cy);
                seg(l, cy + 2.5, r, cy + 2.5);
            }
            3 => {
                let n = 6;
                let step = (r - l) / n as f32;
                let mut up = true;
                for i in 0..n {
                    let x1 = l + i as f32 * step;
                    let x2 = x1 + step;
                    let y1 = if up { t + 1.0 } else { b - 1.0 };
                    let y2 = if up { b - 1.0 } else { t + 1.0 };
                    seg(x1, y1, x2, y2);
                    up = !up;
                }
            }
            4 => {
                let n = 7;
                let step = (r - l) / (n - 1) as f32;
                for i in 0..n {
                    let x = l + i as f32 * step;
                    seg(x, t + 1.0, x, b - 1.0);
                }
            }
            6 => {
                // Punteado: guion corto, hueco, guion…
                let n = 5;
                let step = (r - l) / n as f32;
                for i in 0..n {
                    if i % 2 == 0 {
                        seg(l + i as f32 * step, cy, l + (i as f32 + 0.7) * step, cy);
                    }
                }
            }
            7 => {
                // Cadena: lazos pequeños encadenados.
                let n = 4;
                let step = (r - l) / n as f32;
                for i in 0..n {
                    p.circle_stroke(
                        egui::pos2(l + (i as f32 + 0.5) * step, cy),
                        3.2,
                        Stroke::new(1.2_f32, red),
                    );
                }
            }
            8 => {
                // Líneas dobles: dos pasadas paralelas juntas.
                seg(l, cy - 1.6, r, cy - 1.6);
                seg(l, cy + 1.6, r, cy + 1.6);
            }
            9 => {
                // Onda sinusoidal.
                let n = 12;
                let step = (r - l) / n as f32;
                for i in 0..n {
                    let x1 = l + i as f32 * step;
                    let x2 = x1 + step;
                    let y1 = cy + (i as f32 / n as f32 * 4.0 * std::f32::consts::PI).sin() * 5.0;
                    let y2 =
                        cy + ((i + 1) as f32 / n as f32 * 4.0 * std::f32::consts::PI).sin() * 5.0;
                    seg(x1, y1, x2, y2);
                }
            }
            10 => {
                // Bean 4x: cuatro pasadas.
                for k in 0..4 {
                    let y = cy - 4.5 + k as f32 * 3.0;
                    seg(l, y, r, y);
                }
            }
            11 => {
                // Trenza: dos zigzags en contrafase.
                for fase in [0.0, 1.0] {
                    let n = 6;
                    let step = (r - l) / n as f32;
                    let mut up = fase == 0.0;
                    for i in 0..n {
                        let x1 = l + i as f32 * step;
                        let x2 = x1 + step;
                        let y1 = if up { cy - 3.5 } else { cy + 3.5 };
                        let y2 = if up { cy + 3.5 } else { cy - 3.5 };
                        seg(x1, y1, x2, y2);
                        up = !up;
                    }
                }
            }
            _ => {
                let n = 4;
                let step = (r - l) / n as f32;
                for k in 0..2 {
                    let dy = if k == 0 { -3.0 } else { 3.0 };
                    let mut up = true;
                    for i in 0..n {
                        let x1 = l + i as f32 * step;
                        let x2 = x1 + step;
                        let y1 = if up { cy + dy - 2.0 } else { cy + dy + 2.0 };
                        let y2 = if up { cy + dy + 2.0 } else { cy + dy - 2.0 };
                        seg(x1, y1, x2, y2);
                        up = !up;
                    }
                }
            }
        }
    } else {
        match index % 12 {
            0 => {
                for k in 0..3 {
                    let y = t + k as f32 * (b - t) / 2.0;
                    seg(l, y, r, y);
                }
            }
            1 => {
                for k in 0..4 {
                    let x = l + k as f32 * (r - l) / 3.0;
                    seg(x, t, x, b);
                }
            }
            2 => {
                seg(l, b, r, t);
                seg(l, b / 2.0 + t / 2.0 + 4.0, l + (r - l) / 2.0, t + (b - t) / 2.0 + 4.0);
                seg(r - (r - l) / 2.0, b - (b - t) / 2.0 - 4.0, r, b / 2.0 + t / 2.0 - 4.0);
            }
            3 => {
                seg(l, cy, r, cy);
                seg((l + r) / 2.0, t, (l + r) / 2.0, b);
                seg(l, t, r, b);
                seg(l, b, r, t);
            }
            4 => {
                seg(l, cy, l + (r - l) * 0.25, t + 1.0);
                seg(l + (r - l) * 0.25, t + 1.0, l + (r - l) * 0.5, cy);
                seg(l + (r - l) * 0.5, cy, l + (r - l) * 0.75, t + 1.0);
                seg(l + (r - l) * 0.75, t + 1.0, r, cy);
                seg(l, b, l + (r - l) * 0.5, cy + 2.0);
                seg(l + (r - l) * 0.5, cy + 2.0, r, b);
            }
            6 => {
                // Puntos: retícula de rombitos.
                for fila in 0..3 {
                    let y = t + fila as f32 * (b - t) / 2.0;
                    for col in 0..4 {
                        let x = l + col as f32 * (r - l) / 3.0 + 2.0;
                        seg(x - 1.5, y, x, y - 1.5);
                        seg(x, y - 1.5, x + 1.5, y);
                        seg(x + 1.5, y, x, y + 1.5);
                        seg(x, y + 1.5, x - 1.5, y);
                    }
                }
            }
            7 => {
                // Tramos: líneas discontinuas.
                for fila in 0..3 {
                    let y = t + fila as f32 * (b - t) / 2.0;
                    for col in 0..2 {
                        let x1 = l + col as f32 * (r - l) / 2.0;
                        seg(x1, y, x1 + (r - l) * 0.3, y);
                    }
                }
            }
            8 => {
                // Escalera: ticks perpendiculares alternados.
                let n = 6;
                let step = (r - l) / n as f32;
                for i in 0..=n {
                    let x = l + i as f32 * step;
                    seg(x, cy, x, if i % 2 == 0 { cy - 4.0 } else { cy + 4.0 });
                }
            }
            9 => {
                // Doble onda: senos en contrafase.
                for (k, fase) in [0.0, std::f32::consts::PI].iter().enumerate() {
                    let n = 10;
                    let step = (r - l) / n as f32;
                    for i in 0..n {
                        let x1 = l + i as f32 * step;
                        let x2 = x1 + step;
                        let y1 = cy + (i as f32 / n as f32 * 4.0 * std::f32::consts::PI + fase).sin() * (4.0 - k as f32);
                        let y2 = cy + ((i + 1) as f32 / n as f32 * 4.0 * std::f32::consts::PI + fase).sin() * (4.0 - k as f32);
                        seg(x1, y1, x2, y2);
                    }
                }
            }
            10 => {
                // Triple diagonal: 0°, 45° y 90°.
                seg(l, cy, r, cy);
                let n = 4;
                let step = (r - l) / n as f32;
                for i in 0..n {
                    let x = l + i as f32 * step + step / 2.0;
                    seg(x, t, x, b);
                    seg(x, b, x + step * 0.5, t + 1.0);
                }
            }
            11 => {
                // Espiga: chevrones agudos.
                let n = 4;
                let step = (r - l) / n as f32;
                for i in 0..n {
                    let x1 = l + i as f32 * step;
                    let xm = x1 + step / 2.0;
                    let x2 = x1 + step;
                    seg(x1, cy + 4.0, xm, cy - 4.0);
                    seg(xm, cy - 4.0, x2, cy + 4.0);
                }
            }
            _ => {
                for k in 0..3 {
                    let y = t + k as f32 * (b - t) / 2.0;
                    seg(l, y + 2.0, r / 3.0 + l / 3.0, y - 2.0);
                    seg(r / 3.0 + l / 3.0, y - 2.0, 2.0 * (r / 3.0) - l / 3.0, y + 2.0);
                    seg(2.0 * (r / 3.0) - l / 3.0, y + 2.0, r, y - 2.0);
                }
            }
        }
    }
}

/// Fila de muestras Contornos/Rellenos. Devuelve el índice pulsado, si lo hay.
fn pattern_row(
    ui: &mut egui::Ui,
    label: &str,
    outline: bool,
    current: &mut usize,
) -> Option<usize> {
    let mut clicked = None;
    ui.label(label);
    for i in 0..12 {
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(26.0, 18.0), egui::Sense::click());
        draw_stitch_sample(ui, rect, outline, i, *current == i);
        if resp.clicked() {
            *current = i;
            clicked = Some(i);
        }
        resp.on_hover_text(if outline {
            t(design::OUTLINE_PATTERN_NAMES[i])
        } else {
            t(design::FILL_PATTERN_NAMES[i])
        });
    }
    ui.separator();
    clicked
}

/// Transformación de selección (cinta contextual y fila 2).
#[derive(Clone, Copy)]
enum Xf {
    MirrorH,
    MirrorV,
    Rot90,
    /// Giro −90°.
    RotNeg90,
    /// Escala relativa (sx, sy) sobre el centro de la bbox.
    Scale(f32, f32),
    /// Inclinación (skew) en grados sobre el eje X.
    Skew(f32),
}

/// Pictogramas vectoriales para la fila 1 del toolbar.
#[derive(Clone, Copy)]
enum Glyph {
    ZoomOut,
    ZoomIn,
    Fit,
    Grid,
    Rulers,
    Stitches,
    TrueView,
    Options,
    Hoops,
    Player,
    Info,
    MirrorH,
    MirrorV,
    Duplicate,
    Lock,
}

/// Transforma los objetos seleccionados sobre el centro de su caja envolvente.
fn transform_selected(edit: &mut EditState, xf: Xf) {
    edit.snapshot();
    let idxs = edit.selected.clone();
    for &i in &idxs {
        if let Some(o) = edit.objects.get_mut(i) {
            if let Some((min, max)) = viewer::object_bbox(o) {
                let cx = (min.0 + max.0) / 2.0;
                let cy = (min.1 + max.1) / 2.0;
                // El contorno y los agujeros reciben la misma transformación.
                o.map_points(|(px, py)| match xf {
                    Xf::MirrorH => (2.0 * cx - px, py),
                    Xf::MirrorV => (px, 2.0 * cy - py),
                    Xf::Rot90 => (cx - (py - cy), cy + (px - cx)),
                    Xf::RotNeg90 => (cx + (py - cy), cy - (px - cx)),
                    Xf::Scale(sx, sy) => (cx + (px - cx) * sx, cy + (py - cy) * sy),
                    Xf::Skew(deg) => {
                        let t = deg.to_radians().tan();
                        (cx + (px - cx) + (py - cy) * t, py)
                    }
                });
            }
        }
    }
}

/// Caja envolvente de los objetos seleccionados (min, max) en mm.
fn selection_bbox(edit: &EditState) -> Option<((f32, f32), (f32, f32))> {
    let mut best: Option<((f32, f32), (f32, f32))> = None;
    for &i in &edit.selected {
        if let Some(o) = edit.objects.get(i) {
            if let Some((min, max)) = viewer::object_bbox(o) {
                best = Some(match best {
                    None => (min, max),
                    Some((bmin, bmax)) => (
                        (bmin.0.min(min.0), bmin.1.min(min.1)),
                        (bmax.0.max(max.0), bmax.1.max(max.1)),
                    ),
                });
            }
        }
    }
    best
}

/// Mueve los objetos seleccionados al frente (true) o al fondo (false).
/// Distancias entre el final de cada objeto y el inicio del siguiente, en el
/// orden en que se cose. Sirve para comprobar la secuencia.
pub(crate) fn sequence_jumps(objects: &[design::EmbObject]) -> Vec<f32> {
    objects
        .windows(2)
        .map(|w| {
            let (_, e) = viewer::object_endpoints(&w[0]);
            let (s, _) = viewer::object_endpoints(&w[1]);
            (e.0 - s.0).hypot(e.1 - s.1)
        })
        .collect()
}

/// Mueve la selección un puesto arriba o abajo en el orden de costura,
/// conservando el orden interno del bloque seleccionado.
pub(crate) fn move_selected_order(edit: &mut EditState, up: bool) -> bool {
    let mut sel = edit.selected.clone();
    sel.sort_unstable();
    sel.dedup();
    sel.retain(|&i| i < edit.objects.len());
    if sel.is_empty() {
        return false;
    }
    let puede = if up {
        sel.iter()
            .any(|&i| i > 0 && !sel.contains(&(i - 1)))
    } else {
        let n = edit.objects.len();
        sel.iter()
            .any(|&i| i + 1 < n && !sel.contains(&(i + 1)))
    };
    if !puede {
        return false;
    }
    edit.snapshot();
    let mut moved = false;
    if up {
        for k in 0..sel.len() {
            let i = sel[k];
            if i > 0 && !sel.contains(&(i - 1)) {
                edit.objects.swap(i, i - 1);
                sel[k] = i - 1;
                moved = true;
            }
        }
    } else {
        for k in (0..sel.len()).rev() {
            let i = sel[k];
            if i + 1 < edit.objects.len() && !sel.contains(&(i + 1)) {
                edit.objects.swap(i, i + 1);
                sel[k] = i + 1;
                moved = true;
            }
        }
    }
    edit.selected = sel;
    moved
}

/// Lleva la selección al principio o al final de la secuencia de costura.
pub(crate) fn move_selected_to_edge(edit: &mut EditState, to_end: bool) -> bool {
    let mut sel = edit.selected.clone();
    sel.sort_unstable();
    sel.dedup();
    sel.retain(|&i| i < edit.objects.len());
    if sel.is_empty() {
        return false;
    }
    let n_sel = sel.len();
    let ya_esta = if to_end {
        sel == (edit.objects.len().saturating_sub(n_sel)..edit.objects.len()).collect::<Vec<_>>()
    } else {
        sel == (0..n_sel).collect::<Vec<_>>()
    };
    if ya_esta {
        return false;
    }
    edit.snapshot();
    let moved: Vec<design::EmbObject> = sel
        .iter()
        .filter_map(|&i| edit.objects.get(i).cloned())
        .collect();
    let mut rest: Vec<design::EmbObject> = edit
        .objects
        .iter()
        .enumerate()
        .filter(|(i, _)| !sel.contains(i))
        .map(|(_, o)| o.clone())
        .collect();
    if to_end {
        let base = rest.len();
        rest.extend(moved);
        edit.selected = (base..rest.len()).collect();
    } else {
        let n = moved.len();
        let mut out = moved;
        out.extend(rest);
        rest = out;
        edit.selected = (0..n).collect();
    }
    edit.objects = rest;
    true
}

fn reorder_objects(edit: &mut EditState, front: bool) {
    let sel = edit.selected.clone();
    let mut moved = Vec::new();
    for &i in &sel {
        if let Some(o) = edit.objects.get(i) {
            moved.push(o.clone());
        }
    }
    if moved.is_empty() {
        return;
    }
    let mut idxs = sel;
    idxs.sort_unstable();
    idxs.reverse();
    for i in idxs {
        if i < edit.objects.len() {
            edit.objects.remove(i);
        }
    }
    if front {
        let base = edit.objects.len();
        edit.objects.extend(moved);
        edit.selected = (base..edit.objects.len()).collect();
    } else {
        let n = moved.len();
        let rest = std::mem::take(&mut edit.objects);
        edit.objects = moved;
        edit.objects.extend(rest);
        edit.selected = (0..n).collect();
    }
}

/// Primer objeto de lettering seleccionado, si lo hay.
pub(crate) fn lettering_selection(app: &App) -> Option<usize> {
    app.edit.selected.iter().copied().find(|&i| {
        app.edit
            .objects
            .get(i)
            .map(|o| o.kind == design::ObjKind::Lettering)
            .unwrap_or(false)
    })
}

/// Cinta contextual de texto: curva editable, enderezar, onda, arco y relleno
/// desde una imagen. Devuelve `true` si había un texto seleccionado.
fn text_ribbon(ui: &mut egui::Ui, app: &mut App) -> bool {
    let Some(i) = lettering_selection(app) else {
        return false;
    };
    let Some(obj) = app.edit.objects.get(i) else {
        return false;
    };
    let curve = obj.env_nodes.len() >= 2;
    let can_straight = curve || obj.text_warp_active();
    let mut wave = obj.text_wave;
    let mut period = obj.text_wave_period.max(2.0);
    let mut arch = obj.text_arch;
    let text = obj.text.clone();
    let font = obj.font;
    let size = obj.size.max(1.0);
    let editing = app.edit.tool == Tool::Stub(StubTool::TextCurve);

    let mut do_curve = false;
    let mut do_straight = false;
    let mut do_fill = false;
    let mut changed = false;

    ui.strong( t("Texto:") );
    if ui
        .selectable_label(editing, t("Curva"))
        .on_hover_text( t("Nodos y tiradores Bézier en el lienzo · doble clic en un tramo añade nodo · clic derecho borra") ,
        )
        .clicked()
    {
        do_curve = true;
    }
    if ui
        .add_enabled(can_straight, egui::Button::new( t("Enderezar") ))
        .on_hover_text( t("Quita curva, envolvente, onda y arco") )
        .clicked()
    {
        do_straight = true;
    }
    vsep(ui);
    ui.label( t("Onda:") );
    let r = ui.add(
        egui::DragValue::new(&mut wave)
            .speed(0.2)
            .range(0.0..=15.0)
            .suffix(" mm"),
    );
    if r.drag_started() || (r.changed() && !r.dragged()) {
        app.edit.snapshot();
    }
    changed |= r.changed();
    if wave > 0.001 {
        let r = ui.add(
            egui::DragValue::new(&mut period)
                .speed(1.0)
                .range(6.0..=120.0)
                .suffix(" mm"),
        );
        if r.drag_started() || (r.changed() && !r.dragged()) {
            app.edit.snapshot();
        }
        changed |= r.changed();
    }
    ui.label( t("Arco:") );
    let r = ui.add(
        egui::DragValue::new(&mut arch)
            .speed(0.2)
            .range(-30.0..=30.0)
            .suffix(" mm"),
    );
    if r.drag_started() || (r.changed() && !r.dragged()) {
        app.edit.snapshot();
    }
    changed |= r.changed();
    if ui.button( t("Rellenar...") ).clicked() {
        do_fill = true;
    }

    if do_curve {
        // Si ya hay curva editable, el botón solo activa la herramienta: no
        // reinicia los nodos que el usuario haya movido.
        if !curve {
            app.edit.snapshot();
            if let Some(o) = app.edit.objects.get_mut(i) {
                if o.make_text_curve() {
                    app.message =
                        t("Curva de texto: arrastra nodos y tiradores; doble clic añade nodo").into();
                }
            }
            app.recompile();
        }
        app.edit.selected = vec![i];
        app.edit.tool = Tool::Stub(StubTool::TextCurve);
    } else if do_straight {
        app.edit.snapshot();
        if let Some(o) = app.edit.objects.get_mut(i) {
            o.straighten_text();
        }
        app.recompile();
        app.message = t("Texto enderezado").into();
    } else if do_fill {
        app.text_fill_text = if text.trim().is_empty() {
            t("TEXTO").into()
        } else {
            text
        };
        app.text_fill_size = size.clamp(3.0, 30.0);
        app.edit.new_font = font;
        app.show_text_fill = true;
    } else if changed {
        if let Some(o) = app.edit.objects.get_mut(i) {
            o.text_wave = wave;
            o.text_wave_period = period.max(2.0);
            o.text_arch = arch;
        }
        app.recompile();
        app.message = t("Texto: onda y arco actualizados").into();
    }
    true
}

fn draw_editor(ctx: &egui::Context, app: &mut App) {
    // La rueda se procesa antes que las barras: el zoom del lienzo y el
    // porcentaje de la barra quedan sincronizados en el mismo frame.
    app.viewer.wheel_zoom(ctx);
    // Sincroniza el porcentaje de zoom con la escala real del visor
    app.zoom_pct = app.viewer.scale / 3.0 * 100.0;

    // ── Barra de menús ─────────────────────────────────────────────
    egui::TopBottomPanel::top("menubar")
        .exact_height(22.0)
        .frame(egui::Frame::none().fill(app.chrome()))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.add_space(6.0);
                menus::draw_menu_bar(ui, app);
            });
        });

    // ── Fila de herramientas 1: archivo / edición / zoom ───────────
    // Sin altura fija: si la ventana es estrecha, los iconos bajan a una
    // nueva fila en vez de salirse por la derecha.
    if app.show_toolbar1 {
    egui::TopBottomPanel::top("toolbar1")
        .frame(bar_frame(app))
        .show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let icons = [
                    ("tb-new", t("Nuevo")),
                    ("tb-open", t("Abrir")),
                    ("tb-save", t("Guardar")),
                    ("tb-print", t("Imprimir")),
                    ("tb-cut", t("Cortar")),
                    ("tb-copy", t("Copiar")),
                    ("tb-paste", t("Pegar")),
                    ("tb-undo", t("Deshacer")),
                    ("tb-redo", t("Rehacer")),
                    ("tb-units", t("Unidades")),
                    ("tb-send", t("Enviar a máquina")),
                ];
                for (key, tip) in icons {
                    let enabled = match key {
                        "tb-undo" => !app.edit.undo.is_empty(),
                        "tb-redo" => !app.edit.redo.is_empty(),
                        "tb-cut" | "tb-copy" => !app.edit.selected.is_empty(),
                        "tb-paste" => !app.edit.clipboard.is_empty(),
                        _ => true,
                    };
                    if icon_button(ui, app, key, Vec2::new(30.0, 26.0), tip, enabled) {
                        match key {
                            "tb-new" => app.new_document(),
                            "tb-send" => app.show_send = true,
                            "tb-print" => app.show_print_preview = true,
                            "tb-units" => {
                                app.viewer.units = match app.viewer.units {
                                    viewer::Units::Metric => viewer::Units::Imperial,
                                    viewer::Units::Imperial => viewer::Units::Metric,
                                };
                                app.message = tf("Unidades: {}", &[&format!("{:}", app.viewer.units.name())]);
                            }
                            "tb-open" => app.open_file_dialog(),
                            "tb-save" => {
                                app.save_document();
                            }
                            "tb-cut" => {
                                app.edit.copy_selection();
                                if app.edit.delete_selection() {
                                    app.recompile();
                                }
                            }
                            "tb-copy" => app.edit.copy_selection(),
                            "tb-paste" => {
                                if app.edit.paste() {
                                    app.recompile();
                                }
                            }
                            "tb-undo" => {
                                if app.edit.undo() {
                                    app.recompile();
                                }
                            }
                            "tb-redo" => {
                                if app.edit.redo() {
                                    app.recompile();
                                }
                            }
                            _ => {}
                        }
                    }
                }
                let sel = !app.edit.selected.is_empty();
                vsep(ui);
                if icon_button(ui, app, "tb-rotate-left", Vec2::new(30.0, 26.0), t("Rotar −90°"), sel) {
                    transform_selected(&mut app.edit, Xf::RotNeg90);
                    app.recompile();
                }
                if icon_button(ui, app, "tb-rotate-right", Vec2::new(30.0, 26.0), t("Rotar +90°"), sel) {
                    transform_selected(&mut app.edit, Xf::Rot90);
                    app.recompile();
                }
                if icon_button(ui, app, "tb-skew-left", Vec2::new(30.0, 26.0), t("Inclinar −15°"), sel) {
                    transform_selected(&mut app.edit, Xf::Skew(-15.0));
                    app.recompile();
                }
                if icon_button(ui, app, "tb-skew-right", Vec2::new(30.0, 26.0), t("Inclinar +15°"), sel) {
                    transform_selected(&mut app.edit, Xf::Skew(15.0));
                    app.recompile();
                }
                ui.add_enabled_ui(sel, |ui| {
                    if glyph_icon_button(ui, Glyph::MirrorH, false, t("Espejo horizontal")) {
                        transform_selected(&mut app.edit, Xf::MirrorH);
                        app.recompile();
                    }
                    if glyph_icon_button(ui, Glyph::MirrorV, false, t("Espejo vertical")) {
                        transform_selected(&mut app.edit, Xf::MirrorV);
                        app.recompile();
                    }
                    if glyph_icon_button(ui, Glyph::Duplicate, false, t("Duplicar selección")) {
                        if app.edit.duplicate_selection() {
                            app.recompile();
                            app.message = t("Selección duplicada").into();
                        }
                    }
                    if glyph_icon_button(ui, Glyph::Lock, false, t("Bloquear selección")) {
                        menus::lock_selected(app);
                    }
                });
                vsep(ui);
                if glyph_icon_button(ui, Glyph::ZoomOut, false, t("Alejar")) {
                    app.viewer.zoom_out();
                }
                if glyph_icon_button(ui, Glyph::ZoomIn, false, t("Acercar")) {
                    app.viewer.zoom_in();
                }
                if glyph_icon_button(ui, Glyph::Fit, false, t("Ajustar el bastidor a la vista")) {
                    app.viewer.fit_hoop();
                }
                vsep(ui);
                for (glyph, on, tip) in [
                    (Glyph::Grid, app.viewer.show_grid, t("Cuadrícula")),
                    (Glyph::Rulers, app.viewer.show_rulers, t("Reglas y guías")),
                    (Glyph::Stitches, app.viewer.show_stitches, t("Puntadas")),
                    (Glyph::TrueView, app.viewer.trueview, t("TrueView (hilo)")),
                ] {
                    if glyph_icon_button(ui, glyph, on, tip) {
                        match glyph {
                            Glyph::Grid => app.viewer.show_grid = !app.viewer.show_grid,
                            Glyph::Rulers => app.viewer.show_rulers = !app.viewer.show_rulers,
                            Glyph::Stitches => app.viewer.show_stitches = !app.viewer.show_stitches,
                            Glyph::TrueView => app.viewer.trueview = !app.viewer.trueview,
                            _ => {}
                        }
                        app.message = tf("{}: {}", &[&format!("{tip:}"), &format!("{:}", if on { "oculto" } else { "visible" })]);
                    }
                }
                vsep(ui);
                for (key, tool, tip) in [
                    ("tool-select", Tool::Select, t("Seleccionar")),
                    ("tool-reforma", Tool::Reforma, t("Reforma")),
                    ("tool-lettering", Tool::Lettering, t("Lettering")),
                    ("tool-fill", Tool::Fill, t("Relleno")),
                    ("tool-run", Tool::Run, t("Corrida")),
                    ("tool-satin", Tool::Satin, t("Satén")),
                    ("tool-fringe", Tool::Fringe, t("Flecos")),
                ] {
                    if icon_button(ui, app, key, Vec2::new(30.0, 26.0), tip, true) {
                        select_tool(app, tool);
                    }
                }
                vsep(ui);
                if glyph_icon_button(ui, Glyph::Options, false, t("Opciones")) {
                    app.show_options = true;
                }
                if glyph_icon_button(ui, Glyph::Hoops, false, t("Mis bastidores")) {
                    app.show_hoops = true;
                }
                if glyph_icon_button(ui, Glyph::Player, false, t("Reproductor de puntadas")) {
                    app.show_player = true;
                }
                if glyph_icon_button(ui, Glyph::Info, false, t("Acerca de EmbroideryCraft")) {
                    app.show_about = true;
                }
                ui.add_space(20.0);
                ui.label( t("Zoom:") );
                if ui.add(egui::DragValue::new(&mut app.zoom_pct).speed(1.0).suffix(" %")).changed() {
                    app.viewer.scale = app.zoom_pct / 100.0 * 3.0;
                }
            });
        });
    }

    // ── Fila de herramientas 2: posición / tamaño / escala / giro ──────
    if app.show_toolbar2 {
    egui::TopBottomPanel::top("toolbar2")
        .frame(bar_frame(app))
        .show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                // Con selección: caja envolvente de la selección; sin ella,
                // la del diseño completo.
                let (px, py, w, h) = if !app.edit.selected.is_empty() {
                    selection_bbox(&app.edit)
                        .map(|(min, max)| {
                            (
                                format!("{:.2}", (min.0 + max.0) / 2.0),
                                format!("{:.2}", (min.1 + max.1) / 2.0),
                                format!("{:.2}", max.0 - min.0),
                                format!("{:.2}", max.1 - min.1),
                            )
                        })
                        .unwrap_or_else(|| ("0.00".into(), "0.00".into(), "0.00".into(), "0.00".into()))
                } else if let Some(d) = &app.design {
                    (
                        format!("{:.2}", d.stats.min_x),
                        format!("{:.2}", d.stats.min_y),
                        format!("{:.2}", d.stats.width_mm()),
                        format!("{:.2}", d.stats.height_mm()),
                    )
                } else {
                    ("0.00".into(), "0.00".into(), "0.00".into(), "0.00".into())
                };
                let (en_x, en_y) = ("X", "Y");
                ui.label(tf("Pos. {}:", &[&format!("{en_x:}")])); ui.monospace(px); ui.label( t("mm") );
                ui.label(tf("Pos. {}:", &[&format!("{en_y:}")])); ui.monospace(py); ui.label( t("mm") );
                ui.label( t("Anch.:") ); ui.monospace(w); ui.label( t("mm") );
                ui.label( t("Alt.:") ); ui.monospace(h); ui.label( t("mm") );
                ui.add_space(12.0);
                // Escalas X/Y editables: al cambiar se aplica el delta sobre
                // la selección (con deshacer). Sin selección, deshabilitado.
                ui.add_enabled_ui(!app.edit.selected.is_empty(), |ui| {
                    ui.label( t("Escala X:") );
                    if ui
                        .add(egui::DragValue::new(&mut app.scale_x).speed(1.0)
                            .range(10.0..=500.0).suffix(" %"))
                        .changed()
                    {
                        let f = app.scale_x / app.last_scale_x;
                        if (f - 1.0).abs() > 1e-4 {
                            transform_selected(&mut app.edit, Xf::Scale(f, 1.0));
                            app.recompile();
                            app.last_scale_x = app.scale_x;
                        }
                    }
                    ui.label( t("Escala Y:") );
                    if ui
                        .add(egui::DragValue::new(&mut app.scale_y).speed(1.0)
                            .range(10.0..=500.0).suffix(" %"))
                        .changed()
                    {
                        let f = app.scale_y / app.last_scale_y;
                        if (f - 1.0).abs() > 1e-4 {
                            transform_selected(&mut app.edit, Xf::Scale(1.0, f));
                            app.recompile();
                            app.last_scale_y = app.scale_y;
                        }
                    }
                });
                ui.add_space(12.0);
                // Rotar / inclinar la selección.
                let sel = !app.edit.selected.is_empty();
                if icon_button(
                    ui,
                    app,
                    "tb-rotate-left",
                    Vec2::new(30.0, 26.0),
                    t("Rotar −90° la selección"),
                    sel,
                ) {
                    transform_selected(&mut app.edit, Xf::RotNeg90);
                    app.recompile();
                }
                if icon_button(
                    ui,
                    app,
                    "tb-rotate-right",
                    Vec2::new(30.0, 26.0),
                    t("Rotar +90° la selección"),
                    sel,
                ) {
                    transform_selected(&mut app.edit, Xf::Rot90);
                    app.recompile();
                }
                if icon_button(
                    ui,
                    app,
                    "tb-skew-right",
                    Vec2::new(30.0, 26.0),
                    t("Inclinar +15° la selección"),
                    sel,
                ) {
                    transform_selected(&mut app.edit, Xf::Skew(15.0));
                    app.recompile();
                }
                if icon_button(
                    ui,
                    app,
                    "tb-skew-left",
                    Vec2::new(30.0, 26.0),
                    t("Inclinar −15° la selección"),
                    sel,
                ) {
                    transform_selected(&mut app.edit, Xf::Skew(-15.0));
                    app.recompile();
                }
                ui.add_space(24.0);
                let mut units = app.viewer.units;
                ui.allocate_ui_with_layout(
                    Vec2::new(150.0, 22.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        icon_image(ui, app, "tb-units", Vec2::new(18.0, 18.0));
                        ui.add_space(4.0);
                        egui::ComboBox::from_id_salt("units").width(110.0)
                            .selected_text(units.name())
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut units,
                                    viewer::Units::Metric, t("Métrico (mm)") ,
                                );
                                ui.selectable_value(
                                    &mut units,
                                    viewer::Units::Imperial, t("Imperial (pulgadas)") ,
                                );
                            });
                    },
                );
                if units != app.viewer.units {
                    app.viewer.units = units;
                    app.message = tf("Unidades: {}", &[&format!("{:}", units.name())]);
                }
            });
        });
    }

    // ── Fila de herramientas 3: galerías de contornos y rellenos ──
    if app.show_toolbar3 {
    egui::TopBottomPanel::top("toolbar3")
        .frame(bar_frame(app))
        .show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.label( t("Color nuevo:") );
                let palette: [u32; 8] = [0xED1C24, 0x00A651, 0x0066B3, 0xFFF200, 0x1A1A1A, 0xF7941D, 0x922B21, 0x00AEEF];
                for (i, c) in palette.iter().enumerate() {
                    let col = Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, *c as u8);
                    if swatch(ui, col, app.edit.color == i) {
                        app.edit.color = i;
                    }
                }
                vsep(ui);
                ui.colored_label(
                    Color32::from_rgb(0x60, 0x60, 0x60),
                    tf("Objetos: {}", &[&format!("{:}", app.edit.objects.len())]),
                );
            });
        });
    }

    // ── Paletas procedurales Contornos/Rellenos ────────────────────
    egui::TopBottomPanel::top("paleta_stitch")
        .frame(bar_frame(app))
        .show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if let Some(i) = pattern_row(ui, t("Contornos:"), true, &mut app.edit.new_outline_pattern)
                {
                    menus::apply_outline_pattern(app, i);
                }
                if let Some(i) = pattern_row(ui, t("Rellenos:"), false, &mut app.edit.new_fill_pattern) {
                    menus::apply_fill_pattern(app, i);
                }
            });
        });

    // ── Cinta contextual: opciones de la herramienta activa ────────
    egui::TopBottomPanel::top(t("opciones_herramienta"))
        .frame(bar_frame(app))
        .show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.strong( t("Opciones:") );
                if text_ribbon(ui, app) {
                    vsep(ui);
                }
                match app.edit.tool {
                    Tool::Run | Tool::TripleRun | Tool::Bean => {
                        ui.label( t("Espaciado:") );
                        ui.add(
                            egui::DragValue::new(&mut app.edit.new_density)
                                .speed(0.1)
                                .range(0.5..=10.0)
                                .suffix(" mm"),
                        );
                        vsep(ui);
                        ui.label( t("Unión:") );
                        egui::ComboBox::from_id_salt("union_corrida")
                            .width(110.0)
                            .selected_text(app.edit.new_join.label())
                            .show_ui(ui, |ui| {
                                for j in [design::Join::Round, design::Join::Miter, design::Join::Bevel] {
                                    ui.selectable_value(&mut app.edit.new_join, j, j.label());
                                }
                            });
                        ui.label( t("— distancia entre puntadas y forma de las esquinas") );
                    }
                    Tool::Satin => {
                        ui.label( t("Ancho del satén:") );
                        ui.add(
                            egui::DragValue::new(&mut app.edit.new_width)
                                .speed(0.2)
                                .range(1.0..=30.0)
                                .suffix(" mm"),
                        );
                        vsep(ui);
                        ui.label( t("Densidad:") );
                        ui.add(
                            egui::DragValue::new(&mut app.edit.new_density)
                                .speed(0.05)
                                .range(0.2..=2.0)
                                .suffix(" mm"),
                        );
                        ui.label( t("— separación entre pasadas") );
                        ui.checkbox(&mut app.edit.new_underlay, t("Underlay (corrida central)") );
                    }
                    Tool::Fringe => {
                        ui.label( t("Largo del fleco:") );
                        ui.add(
                            egui::DragValue::new(&mut app.edit.new_fringe_length)
                                .speed(0.2)
                                .range(3.0..=machine::MAX_STITCH_MM)
                                .suffix(" mm"),
                        )
                        .on_hover_text( t("Ancho del satén; máximo 12,1 mm (DST/PES)") );
                        vsep(ui);
                        ui.label( t("Densidad:") );
                        ui.add(
                            egui::DragValue::new(&mut app.edit.new_fringe_density)
                                .speed(0.02)
                                .range(0.15..=1.2)
                                .suffix(" mm"),
                        );
                        vsep(ui);
                        ui.label( t("Lado:") );
                        egui::ComboBox::from_id_salt(t("fringe_lado_cinta"))
                            .width(100.0)
                            .selected_text(app.edit.new_fringe_side.label())
                            .show_ui(ui, |ui| {
                                for s in [
                                    design::FringeSide::Left,
                                    design::FringeSide::Right,
                                ] {
                                    ui.selectable_value(
                                        &mut app.edit.new_fringe_side,
                                        s,
                                        s.label(),
                                    );
                                }
                            });
                        if ui
                            .button(t("Invertir"))
                            .on_hover_text( t("Cambia el lado hacia el que salen los flecos") )
                            .clicked()
                        {
                            app.edit.new_fringe_side = app.edit.new_fringe_side.flipped();
                        }
                        vsep(ui);
                        ui.small(t("Remates automáticos: el fleco siempre se remata."));
                    }
                    Tool::InputA | Tool::InputB | Tool::InputC => {
                        ui.label( t("Ancho de columna:") );
                        ui.add(
                            egui::DragValue::new(&mut app.edit.new_width)
                                .speed(0.2)
                                .range(1.0..=60.0)
                                .suffix(" mm"),
                        );
                        ui.checkbox(&mut app.edit.new_underlay, t("Underlay (corrida central)") );
                    }
                    Tool::Fill => {
                        ui.label( t("Espaciado:") );
                        ui.add(
                            egui::DragValue::new(&mut app.edit.new_density)
                                .speed(0.1)
                                .range(1.0..=20.0)
                                .suffix(" mm"),
                        );
                        vsep(ui);
                        ui.label( t("Ángulo:") );
                        ui.add(
                            egui::DragValue::new(&mut app.edit.new_angle)
                                .speed(1.0)
                                .range(0.0..=359.0)
                                .suffix(" °"),
                        );
                        vsep(ui);
                        ui.label( t("Margen:") );
                        ui.add(
                            egui::DragValue::new(&mut app.edit.new_margin)
                                .speed(0.1)
                                .range(-2.5..=10.0)
                                .suffix(" mm"),
                        );
                        ui.label( t("Contorno:") );
                        ui.add(
                            egui::DragValue::new(&mut app.edit.new_outline_width)
                                .speed(0.1)
                                .range(0.2..=10.0)
                                .suffix(" mm"),
                        );
                        ui.checkbox(&mut app.edit.new_underlay, t("Underlay (perímetro)") );
                        ui.checkbox(&mut app.edit.new_laydown, t("Puntada de base (laydown)") );
                    }
                    Tool::Polygon
                    | Tool::Circle
                    | Tool::Ellipse
                    | Tool::Rect
                    | Tool::RoundedRect
                    | Tool::Diamond
                    | Tool::Hexagon
                    | Tool::Triangle
                    | Tool::Star
                    | Tool::Heart
                    | Tool::Cross
                    | Tool::Arc => {
                        ui.checkbox(&mut app.edit.new_outline_on, t("Contorno") );
                        ui.checkbox(&mut app.edit.new_fill_on, t("Relleno") );
                        ui.checkbox(&mut app.edit.new_laydown, t("Base (laydown)") );
                        vsep(ui);
                        ui.label( t("Espaciado:") );
                        ui.add(
                            egui::DragValue::new(&mut app.edit.new_density)
                                .speed(0.1)
                                .range(1.0..=20.0)
                                .suffix(" mm"),
                        );
                        ui.label( t("Margen:") );
                        ui.add(
                            egui::DragValue::new(&mut app.edit.new_margin)
                                .speed(0.1)
                                .range(-2.5..=10.0)
                                .suffix(" mm"),
                        );
                        ui.label( t("Contorno:") );
                        ui.add(
                            egui::DragValue::new(&mut app.edit.new_outline_width)
                                .speed(0.1)
                                .range(0.2..=10.0)
                                .suffix(" mm"),
                        );
                    }
                    Tool::Lettering => {
                        ui.label( t("Fuente:") );
                        font_combo(ui, "fuente_lettering", 140.0, &mut app.edit.new_font);
                        vsep(ui);
                        ui.label( t("Altura:") );
                        ui.add(
                            egui::DragValue::new(&mut app.edit.new_size)
                                .speed(0.5)
                                .range(3.0..=60.0)
                                .suffix(" mm"),
                        );
                        vsep(ui);
                        ui.label( t("Entreletra:") );
                        ui.add(
                            egui::DragValue::new(&mut app.edit.new_letter_spacing)
                                .speed(0.1)
                                .range(-3.0..=10.0)
                                .suffix(" mm"),
                        );
                        ui.label( t("Línea base:") );
                        ui.add(
                            egui::DragValue::new(&mut app.edit.new_baseline)
                                .speed(0.2)
                                .range(-20.0..=20.0)
                                .suffix(" mm"),
                        );
                        vsep(ui);
                        ui.checkbox(&mut app.edit.new_letter_satin, t("Satén") );
                        if app.edit.new_letter_satin {
                            ui.label( t("Ancho:") );
                            ui.add(
                                egui::DragValue::new(&mut app.edit.new_width)
                                    .speed(0.2)
                                    .range(0.5..=12.0)
                                    .suffix(" mm"),
                            );
                        }
                        ui.label( t("— el texto se pide al hacer clic en el lienzo") );
                    }
                    Tool::Reforma => {
                        if app.edit.selected.is_empty() {
                            ui.label( t("clic en un objeto para mostrar sus puntos de control") );
                        } else {
                            ui.label( t("arrastra un punto · doble clic en un tramo = insertar punto · clic derecho en un punto = borrar") ,
                            );
                        }
                    }
                    Tool::Stub(StubTool::Buttonhole) => {
                        ui.label( t("Largo:") );
                        ui.add(
                            egui::DragValue::new(&mut app.edit.new_buttonhole_len)
                                .speed(0.5)
                                .range(4.0..=80.0)
                                .suffix(" mm"),
                        );
                        ui.label( t("Ancho:") );
                        ui.add(
                            egui::DragValue::new(&mut app.edit.new_buttonhole_width)
                                .speed(0.2)
                                .range(2.0..=20.0)
                                .suffix(" mm"),
                        );
                        ui.label( t("Ribete:") );
                        ui.add(
                            egui::DragValue::new(&mut app.edit.new_buttonhole_border)
                                .speed(0.1)
                                .range(0.5..=6.0)
                                .suffix(" mm"),
                        );
                        ui.label( t("Ángulo:") );
                        ui.add(
                            egui::DragValue::new(&mut app.edit.new_buttonhole_angle)
                                .speed(1.0)
                                .range(0.0..=180.0)
                                .suffix(" °"),
                        );
                        vsep(ui);
                        ui.label( t("— clic en el lienzo para colocar el ojal") );
                    }
                    Tool::Stub(StubTool::Monogram) => {
                        ui.label( t("Marco:") );
                        egui::ComboBox::from_id_salt("mono_marco")
                            .width(110.0)
                            .selected_text(
                                t(design::MONOGRAM_FRAME_NAMES
                                    [app.edit.new_mono_frame % design::MONOGRAM_FRAME_NAMES.len()]),
                            )
                            .show_ui(ui, |ui| {
                                for (i, name) in design::MONOGRAM_FRAME_NAMES.iter().enumerate() {
                                    ui.selectable_value(&mut app.edit.new_mono_frame, i, t(*name));
                                }
                            });
                        ui.label( t("Borde:") );
                        ui.add(
                            egui::DragValue::new(&mut app.edit.new_mono_border)
                                .speed(0.1)
                                .range(0.4..=6.0)
                                .suffix(" mm"),
                        );
                        ui.label( t("Altura:") );
                        ui.add(
                            egui::DragValue::new(&mut app.edit.new_size)
                                .speed(0.5)
                                .range(5.0..=60.0)
                                .suffix(" mm"),
                        );
                        ui.label( t("Fuente:") );
                        font_combo(ui, "mono_fuente", 130.0, &mut app.edit.new_font);
                        ui.checkbox(&mut app.edit.new_letter_satin, t("Letras satén") );
                        ui.label( t("— clic en el lienzo para escribir las iniciales") );
                    }
                    Tool::Stub(StubTool::TeamNames) => {
                        ui.label( t("Columnas:") );
                        ui.add(egui::DragValue::new(&mut app.edit.new_team_cols).range(1..=6));
                        ui.label( t("Paso filas:") );
                        ui.add(
                            egui::DragValue::new(&mut app.edit.new_team_row_gap)
                                .speed(0.5)
                                .range(0.0..=30.0)
                                .suffix(" mm"),
                        );
                        ui.label( t("Paso cols:") );
                        ui.add(
                            egui::DragValue::new(&mut app.edit.new_team_col_gap)
                                .speed(0.5)
                                .range(0.0..=40.0)
                                .suffix(" mm"),
                        );
                        ui.label( t("Altura:") );
                        ui.add(
                            egui::DragValue::new(&mut app.edit.new_size)
                                .speed(0.5)
                                .range(3.0..=40.0)
                                .suffix(" mm"),
                        );
                        ui.label( t("Fuente:") );
                        font_combo(ui, "equipos_fuente", 130.0, &mut app.edit.new_font);
                        ui.label( t("— clic en el lienzo para colocar los nombres") );
                    }
                    Tool::Stub(StubTool::Laydown) => {
                        ui.checkbox(&mut app.edit.new_laydown, t("Base en rellenos nuevos") );
                        ui.label( t("— clic en un relleno para activar o quitar la rejilla de base") );
                    }
                    Tool::Stub(StubTool::AutoDigitizing) => {
                        ui.label( t("Ancho:") );
                        ui.add(
                            egui::DragValue::new(&mut app.edit.auto_opts.target_w_mm)
                                .range(10.0..=300.0)
                                .speed(0.5)
                                .suffix(" mm"),
                        );
                        if ui.button( t("Opciones...") ).clicked() {
                            app.show_autodigitize = true;
                        }
                        if ui.button( t("Elegir imagen...") ).clicked() {
                            app.auto_digitize_dialog();
                        }
                    }
                    Tool::Stub(StubTool::TextCurve) => {
                        ui.label( t("arrastra nodos y tiradores · doble clic en un tramo = añadir nodo · clic derecho en un nodo = borrarlo") ,
                        );
                    }
                    Tool::Stub(StubTool::Shaping) => {
                        ui.label( t("Radio:") );
                        ui.add(
                            egui::DragValue::new(&mut app.edit.shape_radius)
                                .range(1.0..=60.0)
                                .speed(0.2)
                                .suffix(" mm"),
                        );
                        ui.label( t("— arrastra sobre la selección para empujar sus puntos") );
                    }
                    Tool::Stub(StubTool::MirrorMerge) => {
                        ui.label(app.edit.tool.hint());
                    }
                    Tool::Select => {
                        let n = app.edit.selected.len();
                        if n == 0 {
                            ui.label( t("clic = seleccionar · arrastrar en vacío = marco") );
                        } else {
                            ui.label(tf("{} seleccionado(s):", &[&format!("{:}", n)]));
                            if ui.button( t("Espejo ↔") ).clicked() {
                                transform_selected(&mut app.edit, Xf::MirrorH);
                                app.recompile();
                            }
                            if ui.button( t("Espejo ↕") ).clicked() {
                                transform_selected(&mut app.edit, Xf::MirrorV);
                                app.recompile();
                            }
                            if ui.button( t("Girar 90°") ).clicked() {
                                transform_selected(&mut app.edit, Xf::Rot90);
                                app.recompile();
                            }
                        }
                    }
                    Tool::Zoom => {
                        ui.label( t("clic = acercar · clic derecho = alejar · arrastrar = ampliar zona") );
                    }
                    Tool::Pan => {
                        ui.label( t("arrastra para desplazar el lienzo") );
                    }
                    Tool::PickColor => {
                        ui.label( t("clic sobre un objeto para tomar su color") );
                    }
                    Tool::FreehandSelect | Tool::SelectCurrent | Tool::PolygonSelect
                    | Tool::PolylineSelect => {
                        ui.label(app.edit.tool.hint());
                    }
                    Tool::FreehandOpen | Tool::FreehandClosed => {
                        ui.label(app.edit.tool.hint());
                    }
                    Tool::StitchAngle => {
                        ui.label(app.edit.tool.hint());
                    }
                    Tool::Stub(k) => {
                        ui.label(k.hint());
                    }
                }
                vsep(ui);
                ui.colored_label(
                    Color32::from_rgb(0x60, 0x60, 0x60),
                    t("Shift: pasos de 1 mm · Ctrl: pasos de 10 mm"),
                );
            });
        });

    // ── Paleta de herramientas izquierda (redimensionable) ─────────
    if app.show_toolbox {
    egui::SidePanel::left("tools")
        .resizable(true)
        // Arranca en el ancho mínimo: los botones quedan compactos y el
        // lienzo gana espacio; se puede ensanchar arrastrando el borde.
        .default_width(72.0)
        .width_range(72.0..=240.0)
        .frame(egui::Frame::none().fill(app.chrome()))
        .show(ctx, |ui| {
            let capture_layout = std::env::var_os("EC_LAYOUT_OUT");
            let mut layout_log = String::new();
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.add_space(2.0);
            // Grupos con flyout, siguiendo los tres toolbars del diseño de referencia:
            // Toolbox, Graphics Digitizing y Traditional Digitizing.
            let groups: &[&[(&'static str, Tool, &str)]] = &[
                // Toolbox — selección
                &[
                    ("tool-select", Tool::Select, t("Selec.")),
                    (t("tool-freehand-select"), Tool::FreehandSelect, t("Libre")),
                    (t("tool-select-current"), Tool::SelectCurrent, t("Actual")),
                    (t("tool-polygon-select"), Tool::PolygonSelect, t("Políg.")),
                    (t("tool-polyline-select"), Tool::PolylineSelect, t("Línea")),
                ],
                // Toolbox — remodelado y visualización
                &[
                    ("tool-reforma", Tool::Reforma, t("Reforma")),
                    ("tool-show-nodes", Tool::Stub(StubTool::ShowNodes), t("Nodos")),
                    ("tool-show-bezier", Tool::Stub(StubTool::ShowBezier), t("Bézier")),
                    ("tool-show-angles", Tool::Stub(StubTool::ShowStitchAngles), t("Ángulos")),
                    (t("tool-show-entryexit"), Tool::Stub(StubTool::ShowEntryExit), t("Entrada")),
                    ("tool-stitch-edit", Tool::Stub(StubTool::StitchEdit), t("Puntada")),
                    ("tool-keep-last", Tool::Stub(StubTool::KeepLastStitch), t("Última")),
                    ("tool-omit-last", Tool::Stub(StubTool::OmitLastStitch), t("Omitir")),
                ],
                // Navegación
                &[("tool-zoom", Tool::Zoom, t("Zoom")), ("tool-pan", Tool::Pan, t("Pan"))],
                // Traditional Digitizing — corridas
                &[
                    ("tool-run", Tool::Run, t("Corrida")),
                    ("tool-triple", Tool::TripleRun, t("Triple")),
                    ("tool-bean", Tool::Bean, t("Bean")),
                ],
                &[("tool-satin", Tool::Satin, t("Satén")), ("tool-fringe", Tool::Fringe, t("Flecos"))],
                &[
                    ("tool-inputa", Tool::InputA, t("Entr. A")),
                    ("tool-inputb", Tool::InputB, t("Entr. B")),
                    ("tool-inputc", Tool::InputC, t("Entr. C")),
                ],
                &[("tool-fill", Tool::Fill, t("Relleno"))],
                // Traditional Digitizing — ángulo y agujeros
                &[
                    (t("tool-stitch-angle"), Tool::StitchAngle, t("Ángulo")),
                    ("tool-add-hole", Tool::Stub(StubTool::AddHole), t("Agujero")),
                    (t("tool-remove-holes"), Tool::Stub(StubTool::RemoveHoles), t("Quitar")),
                    ("tool-fill-holes", Tool::Stub(StubTool::FillHoles), t("Rellenar")),
                ],
                // Formas básicas (grupo con flyout: polígono, círculo,
                // elipse, rectángulos, rombo, hexágono, triángulo, estrella,
                // corazón, cruz y arco).
                &[
                    ("tool-polygon", Tool::Polygon, t("Políg.")),
                    ("tool-circle", Tool::Circle, t("Círculo")),
                    ("tool-ellipse", Tool::Ellipse, t("Elipse")),
                    ("tool-rect", Tool::Rect, t("Rect.")),
                    (t("tool-rounded-rect"), Tool::RoundedRect, t("Redondeado")),
                    ("tool-diamond", Tool::Diamond, t("Diam.")),
                    ("tool-hexagon", Tool::Hexagon, t("Hexág.")),
                    ("tool-triangle", Tool::Triangle, t("Triáng.")),
                    ("tool-star", Tool::Star, t("Estrella")),
                    ("tool-heart", Tool::Heart, t("Corazón")),
                    ("tool-cross", Tool::Cross, t("Cruz")),
                    ("tool-arc", Tool::Arc, t("Arco")),
                ],
                // Graphics Digitizing — formas a mano alzada
                &[
                    (t("tool-freehand-open"), Tool::FreehandOpen, t("M. abierta")),
                    (t("tool-freehand-closed"), Tool::FreehandClosed, t("M. cerrada")),
                ],
                // Lettering y cuentagotas
                &[
                    ("tool-lettering", Tool::Lettering, t("Lettering")),
                    ("tool-picker", Tool::PickColor, t("Cuentag.")),
                ],
                // Toolbox — lettering avanzado
                &[
                    ("tool-team-names", Tool::Stub(StubTool::TeamNames), t("Equipos")),
                    ("tool-monogram", Tool::Stub(StubTool::Monogram), t("Monogr.")),
                    ("tool-buttonhole", Tool::Stub(StubTool::Buttonhole), t("Ojal")),
                    ("tool-laydown", Tool::Stub(StubTool::Laydown), t("Base")),
                ],
                // Toolbox — desfases y bordes
                &[
                    (t("tool-offset-simple"), Tool::Stub(StubTool::SimpleOffsets), t("Desfase")),
                    (t("tool-offset-outlines"), Tool::Stub(StubTool::OutlinesOffsets), t("Contorno")),
                    ("tool-offset-open", Tool::Stub(StubTool::OpenOffsets), t("Abierto")),
                    ("tool-border", Tool::Stub(StubTool::AddBorder), t("Borde")),
                    ("tool-blend", Tool::Stub(StubTool::MultiBlend), t("Mezcla")),
                ],
                // Toolbox — automatización y efectos
                &[
                    (t("tool-auto-digitizing"), Tool::Stub(StubTool::AutoDigitizing), t("Auto")),
                    ("tool-envelope", Tool::Stub(StubTool::Envelope), t("Envol.")),
                    ("tool-shaping", Tool::Stub(StubTool::Shaping), t("Forma")),
                    (t("tool-mirror-merge"), Tool::Stub(StubTool::MirrorMerge), t("Espejo")),
                ],
            ];
            let mut area = egui::ScrollArea::vertical().id_salt("toolbox_scroll");
            if app.toolbox_scroll > 0.0 {
                area = area.vertical_scroll_offset(app.toolbox_scroll);
            }
            area.show(ui, |ui| {
                // 0 = Toolbox, 1 = Traditional Digitizing, 2 = Graphics Digitizing.
                let sections = [0u8, 0, 0, 1, 1, 1, 1, 1, 0, 2, 0, 0, 1, 2];
                let mut first_group = true;
                for (gi, group) in groups.iter().enumerate() {
                    let visible = match sections.get(gi).copied().unwrap_or(0) {
                        1 => app.show_traditional_palette,
                        2 => app.show_graphics_palette,
                        _ => true,
                    };
                    if !visible {
                        continue;
                    }
                    if !first_group {
                        ui.add_space(3.0);
                        ui.separator();
                        ui.add_space(1.0);
                    }
                    first_group = false;
                    // Herramienta visible del grupo: la activa si es del grupo;
                    // si no, la primera del grupo.
                    let shown = group
                        .iter()
                        .find(|(_, tool, _)| *tool == app.edit.tool)
                        .unwrap_or(&group[0]);
                    let has_more = group.len() > 1;
                    let bw = (ui.available_width() - 6.0).max(56.0);
                    let resp = tool_button(
                        ui,
                        app,
                        bw,
                        shown.1,
                        shown.0,
                        shown.2,
                        shown.1.hint(),
                        has_more,
                    );

                    if capture_layout.is_some() {
                        layout_log.push_str(&format!(
                            "grupo\t{}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\n",
                            gi,
                            resp.rect.left(),
                            resp.rect.top(),
                            resp.rect.right(),
                            resp.rect.bottom()
                        ));
                    }

                    // Capturas del manual: abrir el grupo pedido por consola.
                    if app.pending_flyout == Some(gi) && has_more {
                        app.pending_flyout = None;
                        open_group_flyout(app, gi, resp.rect, false);
                    }

                    // Clic normal: elige la herramienta visible.
                    if resp.clicked() {
                        if app.suppress_click {
                            app.suppress_click = false;
                        } else {
                            select_tool(app, shown.1);
                            close_group_flyout(app);
                        }
                    }

                    // Clic derecho: abre (o cierra) la barra del grupo.
                    if has_more && resp.secondary_clicked() {
                        if app.flyout.open == gi {
                            close_group_flyout(app);
                        } else {
                            open_group_flyout(app, gi, resp.rect, false);
                        }
                    }

                    // Pulsación larga (~350 ms): abre la barra del grupo.
                    if has_more {
                        if resp.is_pointer_button_down_on() {
                            let now = ui.input(|i| i.time);
                            match app.press_group {
                                Some(g) if g == gi => {
                                    if !app.suppress_click && now - app.press_time >= 0.35 {
                                        open_group_flyout(app, gi, resp.rect, true);
                                    }
                                }
                                _ => {
                                    app.press_group = Some(gi);
                                    app.press_time = now;
                                    app.suppress_click = false;
                                }
                            }
                        } else if app.press_group == Some(gi) {
                            app.press_group = None;
                            if !resp.clicked() {
                                app.suppress_click = false;
                            }
                        }
                    }
                }
            });

            // ── Barra flotante con las herramientas del grupo abierto ──
            if app.flyout.is_open() {
                let any_down = ctx.input(|i| i.pointer.any_down());
                if app.flyout.after_input(any_down) {
                    ctx.request_repaint();
                }
                if let Some(anchor) = app.flyout.anchor {
                    let screen = ctx.screen_rect();
                    if app.flyout.armed {
                        // Capa transparente para cerrar al hacer clic fuera.
                        egui::Area::new(egui::Id::new("tool_flyout_close"))
                            .order(egui::Order::Middle)
                            .fixed_pos(screen.min)
                            .show(ctx, |ui| {
                                let r = ui.allocate_rect(screen, egui::Sense::click());
                                if r.clicked() {
                                    close_group_flyout(app);
                                }
                            });
                    }
                    if app.flyout.is_open() {
                        let group = groups[app.flyout.open];
                        let bar_w = group.len() as f32 * 44.0 + 12.0;
                        let mut x = anchor.right() + 6.0;
                        if x + bar_w > screen.right() {
                            x = (screen.right() - bar_w).max(screen.left() + 4.0);
                        }
                        let mut y = anchor.top();
                        if y + 60.0 > screen.bottom() {
                            y = (anchor.bottom() - 60.0).max(screen.top() + 4.0);
                        }
                        let pos = Pos2::new(x, y);
                        if capture_layout.is_some() {
                            layout_log.push_str(&format!(
                                "flyout\t{}\t{:.1}\t{:.1}\t{:.1}\t48.0\n",
                                app.flyout.open, x, y, bar_w
                            ));
                        }
                        egui::Area::new(egui::Id::new("tool_flyout_bar"))
                            .order(egui::Order::Foreground)
                            .fixed_pos(pos)
                            .show(ctx, |ui| {
                                egui::Frame::none()
                                    .fill(app.card_bg())
                                    .stroke(Stroke::new(1.0_f32, app.chrome_border()))
                                    .inner_margin(4.0)
                                    .rounding(4.0)
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            for &(key, tool, label) in group {
                                                if flyout_tool_button(ui, app, tool, key, label) {
                                                    select_tool(app, tool);
                                                    close_group_flyout(app);
                                                }
                                            }
                                        });
                                    });
                            });
                    }
                }
            }
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                close_group_flyout(app);
            }
            if let Some(path) = &capture_layout {
                let _ = std::fs::write(std::path::Path::new(path), &layout_log);
            }
        });
    }

    // ── Pestañas del panel derecho ─────────────────────────────────
    if app.show_props {
        egui::SidePanel::right("righttabs")
            .exact_width(30.0)
            .frame(egui::Frame::none().fill(app.chrome()).inner_margin(2.0))
            .show(ctx, |ui| {
                let r = ui.max_rect();
                ui.painter().line_segment(
                    [r.left_top(), r.left_bottom()],
                    Stroke::new(1.0_f32, app.chrome_border()),
                );
                ui.add_space(4.0);
                let tabs = [
                    (t("docker-properties"), t("Propiedades de objeto")),
                    ("docker-objects", t("Lista color-objeto")),
                    ("docker-threads", t("Hilos")),
                    ("docker-clipart", t("Clipart de bordado")),
                ];
                for (i, (key, name)) in tabs.iter().enumerate() {
                    let selected = app.right_open && app.right_tab == i;
                    let (rect, resp) =
                        ui.allocate_exact_size(Vec2::new(26.0, 42.0), egui::Sense::click());
                    let fill = if selected {
                        app.selected_bg()
                    } else if resp.hovered() {
                        app.hover_bg()
                    } else {
                        app.chrome()
                    };
                    ui.painter().rect_filled(rect, 3.0, fill);
                    if selected {
                        let x = rect.left() + 1.5;
                        ui.painter().line_segment(
                            [
                                Pos2::new(x, rect.top() + 7.0),
                                Pos2::new(x, rect.bottom() - 7.0),
                            ],
                            Stroke::new(2.0_f32, BTN_BLUE),
                        );
                    }
                    if let Some(tex) = app.icons.get(*key) {
                        ui.painter().image(
                            tex.id(),
                            Rect::from_center_size(rect.center(), Vec2::splat(20.0)),
                            Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    }
                    if resp.on_hover_text(*name).clicked() {
                        app.right_tab = i;
                        app.right_open = true;
                    }
                    ui.add_space(3.0);
                }
            });

    // ── Contenido del panel derecho según pestaña activa ──────────
    if app.right_open {
    egui::SidePanel::right("rightpanel")
        .resizable(true)
        .default_width(268.0)
        .width_range(230.0..=400.0)
        .frame(
            egui::Frame::none()
                .fill(app.panel_bg())
                .inner_margin(egui::Margin::symmetric(14.0, 10.0)),
        )
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
            match app.right_tab {
                0 => {
                    if panel_header(ui, app, t("Propiedades de objeto")) {
                        app.right_open = false;
                    }
                    egui::ScrollArea::vertical()
                        .id_salt("props_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                    // Imagen de referencia: se gestiona aquí para poder
                    // ocultarla, cambiarla o quitarla sin buscar el menú.
                    if app.viewer.bitmap.is_some() {
                        let mut change = false;
                        let mut fit = false;
                        let mut remove = false;
                        let card_bg = app.card_bg();
                        let border = app.chrome_border();
                        egui::Frame::none()
                            .fill(card_bg)
                            .stroke(Stroke::new(1.0_f32, border))
                            .rounding(5.0)
                            .inner_margin(egui::Margin::symmetric(9.0, 7.0))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(
                                    egui::RichText::new( t("Imagen de fondo") )
                                        .size(13.0)
                                        .strong(),
                                );
                                if let Some(bm) = app.viewer.bitmap.as_mut() {
                                    ui.small(format!(
                                        "{} · {:.0} × {:.0} mm",
                                        bm.name, bm.size_mm.0, bm.size_mm.1
                                    ));
                                    ui.checkbox(&mut bm.visible, t("Visible en el lienzo") );
                                    ui.add(
                                        egui::Slider::new(&mut bm.opacity, 0.05..=1.0)
                                            .text(t("Opacidad").to_string()),
                                    );
                                }
                                ui.horizontal(|ui| {
                                    if ui.button( t("Cambiar…") ).clicked() {
                                        change = true;
                                    }
                                    if ui.button( t("Ajustar al diseño") ).clicked() {
                                        fit = true;
                                    }
                                    if ui.button( t("Quitar") ).clicked() {
                                        remove = true;
                                    }
                                });
                            });
                        ui.add_space(4.0);
                        if change {
                            app.import_graphic_dialog();
                        }
                        if fit {
                            app.fit_bitmap_to_design();
                        }
                        if remove {
                            app.viewer.bitmap = None;
                            app.message = t("Imagen de fondo quitada").into();
                        }
                        ui.separator();
                    }
                    if matches!(app.edit.tool, Tool::Stub(StubTool::StitchEdit)) {
                        let total = app.design.as_ref().map(|d| d.stitches.len()).unwrap_or(0);
                        ui.label(tf("Edición de puntadas · {}", &[&format!("{total:}")]));
                        ui.add_space(2.0);
                        if let Some(st) = app.edit.stitch_sel.and_then(|i| {
                            app.design
                                .as_ref()
                                .and_then(|d| d.stitches.get(i))
                                .map(|s| (i, *s))
                        }) {
                            ui.label(tf("Puntada #{} · {}, {} mm{}", &[&format!("{:}", st.0 + 1), &format!("{:.1}", st.1.x), &format!("{:.1}", st.1.y), &format!("{:}", if st.1.jump { format!("  {}", t("(salto)")) } else { String::new() })]));
                        } else {
                            ui.small(t("Clic sobre una puntada del lienzo para elegirla."));
                        }
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            if ui
                                .add_enabled(
                                    !app.edit.stitch_undo.is_empty(),
                                    egui::Button::new( t("Deshacer") ),
                                )
                                .clicked()
                            {
                                app.apply_stitch_action(viewer::StitchAction::Undo);
                            }
                            if ui
                                .add_enabled(
                                    !app.edit.stitch_redo.is_empty(),
                                    egui::Button::new( t("Rehacer") ),
                                )
                                .clicked()
                            {
                                app.apply_stitch_action(viewer::StitchAction::Redo);
                            }
                        });
                        ui.horizontal(|ui| {
                            if ui
                                .add_enabled(
                                    app.edit.stitch_sel.is_some(),
                                    egui::Button::new( t("Borrar puntada") ),
                                )
                                .clicked()
                            {
                                if let Some(i) = app.edit.stitch_sel {
                                    app.apply_stitch_action(viewer::StitchAction::Delete(i));
                                }
                            }
                            if ui
                                .add_enabled(
                                    !app.edit.objects.is_empty()
                                        && (app.edit.stitch_rev != 0
                                            || !app.edit.stitch_undo.is_empty()),
                                    egui::Button::new( t("Restaurar") ),
                                )
                                .clicked()
                            {
                                app.recompile();
                                app.message = t("Puntadas regeneradas desde los objetos").into();
                            }
                        });
                        ui.add_space(4.0);
                        ui.small(
                            t("Arrastra una puntada para moverla · Supr la borra · Ctrl+Z/Y deshace."),
                        );
                        ui.separator();
                    } else if app.edit.selected.is_empty() {
                        ui.label( t("Sin objeto seleccionado.") );
                        ui.add_space(4.0);
                        ui.small(t("Usa Selección: clic sobre un objeto o arrastra un marco en el lienzo."));
                    } else if app.edit.selected.len() > 1 {
                        ui.label(tf("{} objetos seleccionados", &[&format!("{:}", app.edit.selected.len())]));
                        ui.add_space(4.0);
                    let b = if let Some(tex) = app.icons.get("action-delete") {
                        egui::Button::image_and_text(
                            egui::Image::from_texture((tex.id(), Vec2::new(14.0, 14.0))),
                            t("Borrar selección"),
                        )
                    } else {
                        egui::Button::new( t("Borrar selección") )
                    };
                    if ui.add(b).clicked() {
                        if app.edit.delete_selection() {
                            app.recompile();
                        }
                    }
                    } else {
                        let i = app.edit.selected[0];
                        if i >= app.edit.objects.len() {
                            ui.label( t("Sin objeto seleccionado.") );
                        } else {
                            // Fase 1: leer eventos y valores en temporales, sin mutar.
                            let theme_card_bg = app.card_bg();
                            let theme_border = app.chrome_border();
                            let theme_fg = app.label_fg();
                            let obj = &mut app.edit.objects[i];
                            let mut snap = false; // inicio de una edición discreta
                            let mut dirty = false;
                            let mut new_color: Option<usize> = None;
                            let mut new_text: Option<String> = None;
                            let mut new_size: Option<f32> = None;
                            let mut new_font: Option<usize> = None;
                            let mut new_spacing: Option<f32> = None;
                            let mut new_baseline: Option<f32> = None;
                            let mut new_width: Option<f32> = None;
                            let mut new_join: Option<design::Join> = None;
                            let mut new_margin: Option<f32> = None;
                            let mut new_outline_width: Option<f32> = None;
                            let mut new_density: Option<f32> = None;
                            let mut new_angle: Option<f32> = None;
                            let mut toggled_fill: Option<bool> = None;
                            let mut toggled_outline: Option<bool> = None;
                            let mut toggled_sublayer: Option<bool> = None;
                            let mut toggled_letter_satin: Option<bool> = None;
                            let mut toggled_underlay: Option<bool> = None;
                            let mut toggled_laydown: Option<bool> = None;
                            let mut toggled_omit_last: Option<bool> = None;
                            let mut clear_holes = false;
                            let mut new_object_kind: Option<design::ObjKind> = None;
                            let mut new_target_w: Option<f32> = None;
                            let mut new_target_h: Option<f32> = None;
                            let mut new_effect: Option<design::Effect> = None;
                            let mut new_effect_amount: Option<f32> = None;
                            let mut new_fringe: Option<design::FringeParams> = None;

                            ui.add_space(2.0);
                            egui::Frame::none()
                                .fill(theme_card_bg)
                                .stroke(Stroke::new(1.0_f32, theme_border))
                                .rounding(5.0)
                                .inner_margin(egui::Margin::symmetric(9.0, 7.0))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.label(
                                        egui::RichText::new(obj.label())
                                            .size(13.0)
                                            .strong()
                                            .color(theme_fg),
                                    );
                                    ui.small(tf("Objeto {} · {} puntos de control", &[&format!("{:}", i + 1), &format!("{:}", obj.points.len())]));
                                });

                            props_heading(ui, t("Tipo de puntada"));
                            ui.horizontal(|ui| {
                                ui.label( t("Tipo:") );
                                let mut nk = obj.kind;
                                ui.add_enabled_ui(obj.kind != design::ObjKind::Lettering, |ui| {
                                    egui::ComboBox::from_id_salt("props_kind")
                                        .width(150.0)
                                        .selected_text(nk.label())
                                        .show_ui(ui, |ui| {
                                            for k in [
                                                design::ObjKind::Run,
                                                design::ObjKind::TripleRun,
                                                design::ObjKind::Bean,
                                                design::ObjKind::Satin,
                                                design::ObjKind::InputA,
                                                design::ObjKind::InputB,
                                                design::ObjKind::InputC,
                                                design::ObjKind::Fill,
                                            ] {
                                                ui.selectable_value(&mut nk, k, k.label());
                                            }
                                        });
                                });
                                if nk != obj.kind {
                                    new_object_kind = Some(nk);
                                }
                            });
                            if obj.kind == design::ObjKind::Lettering {
                                ui.small(t("El texto se edita con la herramienta Lettering."));
                            }

                            props_heading(ui, t("Color de hilo"));
                            for (row, chunk) in design::DEFAULT_PALETTE.chunks(8).enumerate() {
                                ui.horizontal(|ui| {
                                    for (k, c) in chunk.iter().enumerate() {
                                        let ci = row * 8 + k;
                                        let col = Color32::from_rgb(c[0], c[1], c[2]);
                                        let sel = obj.color == ci;
                                        let (r, resp) = ui.allocate_exact_size(
                                            Vec2::new(18.0, 14.0),
                                            egui::Sense::click(),
                                        );
                                        ui.painter().rect_filled(r, 2.0, col);
                                        ui.painter().rect_stroke(
                                            r,
                                            2.0,
                                            Stroke::new(
                                                if sel { 2.5 } else { 0.8_f32 },
                                                if sel { Color32::BLACK } else { CHROME_BORDER },
                                            ),
                                        );
                                        if resp.clicked() && obj.color != ci {
                                            new_color = Some(ci);
                                        }
                                    }
                                });
                            }
                            ui.add_space(4.0);
                            if obj.kind != design::ObjKind::Lettering {
                                props_heading(ui, t("Tamaño"));
                                if let Some(bb) = viewer::object_bbox(obj) {
                                    let bw = (bb.1.0 - bb.0.0).abs().max(0.1);
                                    let bh = (bb.1.1 - bb.0.1).abs().max(0.1);
                                    ui.horizontal(|ui| {
                                        ui.label( t("Ancho:") );
                                        let mut v = bw;
                                        let r = ui.add(
                                            egui::DragValue::new(&mut v)
                                                .speed(0.5)
                                                .range(0.5..=1000.0)
                                                .suffix(" mm"),
                                        );
                                        if r.drag_started() {
                                            snap = true;
                                        }
                                        if r.changed() && (v - bw).abs() > 0.01 {
                                            new_target_w = Some(v);
                                        }
                                    });
                                    ui.horizontal(|ui| {
                                        ui.label( t("Alto:") );
                                        let mut v = bh;
                                        let r = ui.add(
                                            egui::DragValue::new(&mut v)
                                                .speed(0.5)
                                                .range(0.5..=1000.0)
                                                .suffix(" mm"),
                                        );
                                        if r.drag_started() {
                                            snap = true;
                                        }
                                        if r.changed() && (v - bh).abs() > 0.01 {
                                            new_target_h = Some(v);
                                        }
                                    });
                                    ui.checkbox(&mut app.edit.size_lock, t("Mantener proporción") );
                                }
                            }
                            props_heading(ui, t("Puntada"));
                            match obj.kind {
                                design::ObjKind::Lettering => {
                                    ui.label( t("Texto:") );
                                    let mut tmp = obj.text.clone();
                                    let r = ui.text_edit_singleline(&mut tmp);
                                    if r.gained_focus() {
                                        snap = true;
                                    }
                                    if r.changed() {
                                        dirty = true;
                                    }
                                    new_text = Some(tmp);
                                    ui.horizontal(|ui| {
                                        ui.label( t("Altura:") );
                                        let mut v = obj.size;
                                        let r = ui
                                            .add(egui::DragValue::new(&mut v)
                                                .speed(0.5)
                                                .range(3.0..=60.0)
                                                .suffix(" mm"));
                                        if r.drag_started() {
                                            snap = true;
                                        }
                                        if r.changed() {
                                            dirty = true;
                                        }
                                        new_size = Some(v);
                                    });
                                    ui.horizontal(|ui| {
                                        ui.label( t("Fuente:") );
                                        let mut nf = obj.font;
                                        let r = font_combo(ui, "fuente_obj", 130.0, &mut nf);
                                        if r {
                                            snap = true;
                                            new_font = Some(nf);
                                        }
                                    });
                                    ui.horizontal(|ui| {
                                        ui.label( t("Entreletra:") );
                                        let mut v = obj.letter_spacing;
                                        let r = ui.add(
                                            egui::DragValue::new(&mut v)
                                                .speed(0.1)
                                                .range(-3.0..=10.0)
                                                .suffix(" mm"),
                                        );
                                        if r.drag_started() {
                                            snap = true;
                                        }
                                        if r.changed() {
                                            dirty = true;
                                        }
                                        new_spacing = Some(v);
                                    });
                                    ui.horizontal(|ui| {
                                        ui.label( t("Línea base:") );
                                        let mut v = obj.baseline;
                                        let r = ui.add(
                                            egui::DragValue::new(&mut v)
                                                .speed(0.2)
                                                .range(-20.0..=20.0)
                                                .suffix(" mm"),
                                        );
                                        if r.drag_started() {
                                            snap = true;
                                        }
                                        if r.changed() {
                                            dirty = true;
                                        }
                                        new_baseline = Some(v);
                                    });
                                    let mut vls = obj.letter_satin;
                                    if ui.checkbox(&mut vls, t("Letra satén") ).changed() {
                                        toggled_letter_satin = Some(vls);
                                    }
                                    if obj.letter_satin {
                                        ui.horizontal(|ui| {
                                            ui.label( t("Ancho satén:") );
                                            let mut v = obj.width;
                                            let r = ui.add(
                                                egui::DragValue::new(&mut v)
                                                    .speed(0.2)
                                                    .range(0.5..=12.0)
                                                    .suffix(" mm"),
                                            );
                                            if r.drag_started() {
                                                snap = true;
                                            }
                                            if r.changed() {
                                                dirty = true;
                                            }
                                            new_width = Some(v);
                                        });
                                    }
                                    let mut vf = obj.fill_on;
                                    if ui.checkbox(&mut vf, t("Relleno") ).changed() {
                                        toggled_fill = Some(vf);
                                    }
                                    let mut vo = obj.outline_on;
                                    if ui.checkbox(&mut vo, t("Contorno") ).changed() {
                                        toggled_outline = Some(vo);
                                    }
                                }
                                design::ObjKind::Run | design::ObjKind::TripleRun | design::ObjKind::Bean => {
                                    ui.horizontal(|ui| {
                                        ui.label( t("Unión:") );
                                        let mut v = obj.join;
                                        egui::ComboBox::from_id_salt("props_union")
                                            .width(120.0)
                                            .selected_text(v.label())
                                            .show_ui(ui, |ui| {
                                                for j in [
                                                    design::Join::Round,
                                                    design::Join::Miter,
                                                    design::Join::Bevel,
                                                ] {
                                                    ui.selectable_value(&mut v, j, j.label());
                                                }
                                            });
                                        if v != obj.join {
                                            snap = true;
                                            dirty = true;
                                            new_join = Some(v);
                                        }
                                    });
                                }
                                design::ObjKind::Satin | design::ObjKind::InputA | design::ObjKind::InputB | design::ObjKind::InputC => {
                                    ui.horizontal(|ui| {
                                        ui.label( t("Ancho satén:") );
                                        let mut v = obj.width;
                                        let r = ui
                                            .add(egui::DragValue::new(&mut v)
                                                .speed(0.2)
                                                .range(1.0..=30.0)
                                                .suffix(" mm"));
                                        if r.drag_started() {
                                            snap = true;
                                        }
                                        if r.changed() {
                                            dirty = true;
                                        }
                                        new_width = Some(v);
                                    });
                                    if obj.kind == design::ObjKind::InputC {
                                        let mut vs = obj.sublayer;
                                        if ui.checkbox(&mut vs, t("Subcapa central") ).changed() {
                                            toggled_sublayer = Some(vs);
                                        }
                                    }
                                    let mut vu = obj.underlay;
                                    if ui.checkbox(&mut vu, t("Underlay") ).changed() {
                                        toggled_underlay = Some(vu);
                                    }
                                }
                                design::ObjKind::Fringe => {
                                    let mut fp = obj.fringe.clone();
                                    let mut changed = false;
                                    ui.horizontal(|ui| {
                                        ui.label( t("Largo:") );
                                        let r = ui.add(
                                            egui::DragValue::new(&mut fp.length)
                                                .speed(0.2)
                                                .range(3.0..=machine::MAX_STITCH_MM)
                                                .suffix(" mm"),
                                        );
                                        if r.drag_started() {
                                            snap = true;
                                        }
                                        if r.changed() {
                                            changed = true;
                                        }
                                    });
                                    if obj.fringe.length_over_limit() {
                                        ui.colored_label(
                                            Color32::from_rgb(0xB8, 0x32, 0x3F),
                                            tf("Supera el máximo de puntada ({} mm). Se recorta al compilar.", &[&format!("{:.1}", machine::MAX_STITCH_MM)]),
                                        );
                                        if ui.button( t("Recortar al máximo") ).clicked() {
                                            fp.length = machine::MAX_STITCH_MM;
                                            changed = true;
                                            snap = true;
                                        }
                                    }
                                    ui.horizontal(|ui| {
                                        ui.label( t("Densidad:") );
                                        let r = ui.add(
                                            egui::DragValue::new(&mut fp.density)
                                                .speed(0.02)
                                                .range(0.15..=1.2)
                                                .suffix(" mm"),
                                        );
                                        if r.drag_started() {
                                            snap = true;
                                        }
                                        if r.changed() {
                                            changed = true;
                                        }
                                    });
                                    ui.horizontal(|ui| {
                                        ui.label( t("Filas:") );
                                        let r = ui.add(
                                            egui::DragValue::new(&mut fp.rows)
                                                .speed(0.1)
                                                .range(1..=6),
                                        );
                                        if r.drag_started() {
                                            snap = true;
                                        }
                                        if r.changed() {
                                            changed = true;
                                        }
                                        ui.label( t("Separación:") );
                                        let r = ui.add(
                                            egui::DragValue::new(&mut fp.row_spacing)
                                                .speed(0.05)
                                                .range(1.5..=2.0)
                                                .suffix(" mm"),
                                        );
                                        if r.drag_started() {
                                            snap = true;
                                        }
                                        if r.changed() {
                                            changed = true;
                                        }
                                    });
                                    ui.horizontal(|ui| {
                                        ui.label( t("Anclaje:") );
                                        let r = ui.add(
                                            egui::DragValue::new(&mut fp.anchor_stitch)
                                                .speed(0.05)
                                                .range(0.5..=4.0)
                                                .suffix(" mm"),
                                        );
                                        if r.drag_started() {
                                            snap = true;
                                        }
                                        if r.changed() {
                                            changed = true;
                                        }
                                        ui.label( t("Pasadas:") );
                                        let r = ui.add(
                                            egui::DragValue::new(&mut fp.anchor_passes)
                                                .speed(0.1)
                                                .range(1..=3),
                                        );
                                        if r.drag_started() {
                                            snap = true;
                                        }
                                        if r.changed() {
                                            changed = true;
                                        }
                                    });
                                    ui.horizontal(|ui| {
                                        ui.label( t("Acabado:") );
                                        let mut st = fp.style;
                                        egui::ComboBox::from_id_salt("fringe_estilo")
                                            .width(190.0)
                                            .selected_text(st.label())
                                            .show_ui(ui, |ui| {
                                                for s in [
                                                    design::FringeStyle::Cut,
                                                    design::FringeStyle::Loop,
                                                ] {
                                                    ui.selectable_value(&mut st, s, s.label());
                                                }
                                            });
                                        if st != fp.style {
                                            fp.style = st;
                                            changed = true;
                                            snap = true;
                                        }
                                    });
                                    ui.horizontal(|ui| {
                                        ui.label( t("Aleatorio:") );
                                        let r = ui.add(
                                            egui::DragValue::new(&mut fp.random_length)
                                                .speed(0.5)
                                                .range(0.0..=30.0)
                                                .suffix(" %"),
                                        );
                                        if r.drag_started() {
                                            snap = true;
                                        }
                                        if r.changed() {
                                            changed = true;
                                        }
                                    });
                                    ui.horizontal(|ui| {
                                        ui.label( t("Lado:") );
                                        let mut sd = fp.side;
                                        egui::ComboBox::from_id_salt("fringe_lado")
                                            .width(110.0)
                                            .selected_text(sd.label())
                                            .show_ui(ui, |ui| {
                                                for s in [
                                                    design::FringeSide::Left,
                                                    design::FringeSide::Right,
                                                ] {
                                                    ui.selectable_value(&mut sd, s, s.label());
                                                }
                                            });
                                        if sd != fp.side {
                                            fp.side = sd;
                                            changed = true;
                                            snap = true;
                                        }
                                        if ui
                                            .button(t("Invertir"))
                                            .on_hover_text( t("Cambia el lado del fleco") )
                                            .clicked()
                                        {
                                            fp.side = fp.side.flipped();
                                            changed = true;
                                            snap = true;
                                        }
                                    });
                                    if changed {
                                        new_fringe = Some(fp);
                                        dirty = true;
                                    }
                                    ui.small(obj.fringe.style.hint());
                                }
                                _ => {}
                            }
                            props_heading(ui, t("Efecto"));
                            ui.horizontal(|ui| {
                                ui.label( t("Tipo:") );
                                let mut fx = obj.effect;
                                egui::ComboBox::from_id_salt("props_effect")
                                    .width(150.0)
                                    .selected_text(fx.label())
                                    .show_ui(ui, |ui| {
                                        for e in design::Effect::ALL {
                                            ui.selectable_value(&mut fx, e, e.label());
                                        }
                                    });
                                if fx != obj.effect {
                                    snap = true;
                                    dirty = true;
                                    new_effect = Some(fx);
                                    new_effect_amount = Some(if fx == design::Effect::None {
                                        0.0
                                    } else {
                                        fx.default_amount()
                                    });
                                }
                            });
                            if obj.effect != design::Effect::None {
                                ui.horizontal(|ui| {
                                    ui.label( t("Intensidad:") );
                                    let mut v = obj.effect_amount;
                                    let r = ui.add(
                                        egui::DragValue::new(&mut v)
                                            .speed(0.05)
                                            .range(obj.effect.amount_range())
                                            .suffix(obj.effect.amount_suffix()),
                                    );
                                    if r.drag_started() {
                                        snap = true;
                                    }
                                    if r.changed() {
                                        dirty = true;
                                    }
                                    new_effect_amount = Some(v);
                                });
                                ui.small(obj.effect.hint());
                            }
                            // Espaciado común a todos los tipos de puntada.
                            // En flecos la densidad vive en `fringe` y ya tiene
                            // su propio control en la sección superior.
                            if obj.kind != design::ObjKind::Fringe {
                                ui.horizontal(|ui| {
                                    ui.label( t("Espaciado:") );
                                    let mut v = obj.density;
                                    let r = ui.add(
                                        egui::DragValue::new(&mut v)
                                            .speed(0.1)
                                            .range(0.2..=20.0)
                                            .suffix(" mm"),
                                    );
                                    if r.drag_started() {
                                        snap = true;
                                    }
                                    if r.changed() {
                                        dirty = true;
                                    }
                                    new_density = Some(v);
                                });
                            }
                            // Ángulo y capas del relleno.
                            if obj.kind == design::ObjKind::Fill {
                                ui.horizontal(|ui| {
                                    ui.label( t("Ángulo:") );
                                    let mut v = obj.angle;
                                    let r = ui.add(
                                        egui::DragValue::new(&mut v)
                                            .speed(1.0)
                                            .range(0.0..=359.0)
                                            .suffix(" °"),
                                    );
                                    if r.drag_started() {
                                        snap = true;
                                    }
                                    if r.changed() {
                                        dirty = true;
                                    }
                                    new_angle = Some(v);
                                });
                                ui.horizontal(|ui| {
                                    ui.label( t("Margen:") );
                                    let mut v = obj.margin;
                                    let r = ui.add(
                                        egui::DragValue::new(&mut v)
                                            .speed(0.1)
                                            .range(-2.5..=10.0)
                                            .suffix(" mm"),
                                    );
                                    if r.drag_started() {
                                        snap = true;
                                    }
                                    if r.changed() {
                                        dirty = true;
                                    }
                                    new_margin = Some(v);
                                });
                                ui.horizontal(|ui| {
                                    ui.label( t("Ancho de contorno:") );
                                    let mut v = obj.outline_width;
                                    let r = ui.add(
                                        egui::DragValue::new(&mut v)
                                            .speed(0.1)
                                            .range(0.2..=10.0)
                                            .suffix(" mm"),
                                    );
                                    if r.drag_started() {
                                        snap = true;
                                    }
                                    if r.changed() {
                                        dirty = true;
                                    }
                                    new_outline_width = Some(v);
                                });
                                let mut vf = obj.fill_on;
                                if ui.checkbox(&mut vf, t("Relleno") ).changed() {
                                    toggled_fill = Some(vf);
                                }
                                let mut vo = obj.outline_on;
                                if ui.checkbox(&mut vo, t("Contorno") ).changed() {
                                    toggled_outline = Some(vo);
                                }
                                let mut vu = obj.underlay;
                                if ui.checkbox(&mut vu, t("Underlay") ).changed() {
                                    toggled_underlay = Some(vu);
                                }
                                let mut vl = obj.laydown;
                                if ui
                                    .checkbox(&mut vl, t("Puntada de base (laydown)"))
                                    .on_hover_text( t("Rejilla cruzada ligera bajo el relleno para telas con pelo") ,
                                    )
                                    .changed()
                                {
                                    toggled_laydown = Some(vl);
                                }
                                let mut vol = obj.omit_last;
                                if ui
                                    .checkbox(&mut vol, t("Omitir última puntada"))
                                    .on_hover_text( t("No cose la última puntada del objeto (columnas y rellenos)") ,
                                    )
                                    .changed()
                                {
                                    toggled_omit_last = Some(vol);
                                }
                                ui.horizontal(|ui| {
                                    ui.label(tf("Agujeros: {}", &[&format!("{:}", obj.holes.len())]));
                                    if ui
                                        .add_enabled(
                                            !obj.holes.is_empty(),
                                            egui::Button::new( t("Rellenar") ),
                                        )
                                        .on_hover_text( t("Quita los agujeros del relleno seleccionado para coser esas zonas") ,
                                        )
                                        .clicked()
                                    {
                                        clear_holes = true;
                                    }
                                });
                            }
                            ui.add_space(4.0);
                            if let Some(bb) = viewer::object_bbox(obj) {
                                ui.label(tf("Medidas: {} × {} mm", &[&format!("{:.1}", (bb.1.0 - bb.0.0).abs()), &format!("{:.1}", (bb.1.1 - bb.0.1).abs())]));
                            }
                            ui.label(tf("Puntos de control: {}", &[&format!("{:}", obj.points.len())]));
                            if obj.has_bezier() {
                                let curved = obj
                                    .handles
                                    .iter()
                                    .enumerate()
                                    .filter(|(i, _)| obj.node_is_smooth(*i))
                                    .count();
                                ui.label(tf("Curvas Bézier: {} nodo(s) suave(s)", &[&format!("{curved:}")]));
                            }

                            // Fase 2: snapshot del estado previo y aplicación a
                            // todos los objetos seleccionados.
                            if snap
                                || new_color.is_some()
                                || toggled_fill.is_some()
                                || toggled_outline.is_some()
                                || toggled_sublayer.is_some()
                                || toggled_letter_satin.is_some()
                                || toggled_underlay.is_some()
                                || toggled_laydown.is_some()
                                || toggled_omit_last.is_some()
                                || clear_holes
                                || new_object_kind.is_some()
                                || new_target_w.is_some()
                                || new_target_h.is_some()
                                || new_effect.is_some()
                            {
                                app.edit.snapshot();
                            }
                            let idxs: Vec<usize> = app.edit.selected.clone();
                            let size_lock = app.edit.size_lock;
                            for &si in &idxs {
                                if let Some(obj) = app.edit.objects.get_mut(si) {
                                    if let Some(k) = new_object_kind {
                                        if obj.kind != k {
                                            obj.set_kind(k);
                                            dirty = true;
                                        }
                                    }
                                    if let Some(tw) = new_target_w {
                                        if let Some((a, b)) = viewer::object_bbox(obj) {
                                            let cw = (b.0 - a.0).abs();
                                            if cw > 0.05 {
                                                let sx = tw / cw;
                                                let sy = if size_lock { sx } else { 1.0 };
                                                let c = ((a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5);
                                                obj.scale_geometry(sx, sy, c);
                                                dirty = true;
                                            }
                                        }
                                    }
                                    if let Some(th) = new_target_h {
                                        if let Some((a, b)) = viewer::object_bbox(obj) {
                                            let ch = (b.1 - a.1).abs();
                                            if ch > 0.05 {
                                                let sy = th / ch;
                                                let sx = if size_lock { sy } else { 1.0 };
                                                let c = ((a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5);
                                                obj.scale_geometry(sx, sy, c);
                                                dirty = true;
                                            }
                                        }
                                    }
                                    if let Some(ci) = new_color {
                                        if obj.color != ci {
                                            obj.color = ci;
                                            dirty = true;
                                        }
                                    }
                                    if let Some(t) = &new_text {
                                        obj.text = t.clone();
                                    }
                                    if let Some(v) = new_size {
                                        obj.size = v;
                                    }
                                    if let Some(v) = new_font {
                                        obj.font = v;
                                    }
                                    if let Some(v) = new_spacing {
                                        obj.letter_spacing = v;
                                    }
                                    if let Some(v) = new_baseline {
                                        obj.baseline = v;
                                    }
                                    if let Some(v) = new_width {
                                        obj.width = v;
                                    }
                                    if let Some(j) = new_join {
                                        if obj.join != j {
                                            obj.join = j;
                                            dirty = true;
                                        }
                                    }
                                    if let Some(v) = new_density {
                                        obj.density = v;
                                    }
                                    if let Some(v) = new_angle {
                                        obj.angle = v;
                                    }
                                    if let Some(v) = new_margin {
                                        obj.margin = v;
                                    }
                                    if let Some(v) = new_outline_width {
                                        obj.outline_width = v;
                                    }
                                    if let Some(fx) = new_effect {
                                        obj.effect = fx;
                                    }
                                    if let Some(v) = new_effect_amount {
                                        obj.effect_amount = v;
                                    }
                                    if let Some(fp) = &new_fringe {
                                        obj.fringe = fp.clone();
                                        obj.width = fp.length;
                                        obj.density = fp.density;
                                    }
                                    if let Some(v) = toggled_fill {
                                        obj.fill_on = v;
                                    }
                                    if let Some(v) = toggled_outline {
                                        obj.outline_on = v;
                                    }
                                    if let Some(v) = toggled_sublayer {
                                        obj.sublayer = v;
                                    }
                                    if let Some(v) = toggled_letter_satin {
                                        obj.letter_satin = v;
                                    }
                                    if let Some(v) = toggled_underlay {
                                        obj.underlay = v;
                                    }
                                    if let Some(v) = toggled_laydown {
                                        obj.laydown = v;
                                        dirty = true;
                                    }
                                    if let Some(v) = toggled_omit_last {
                                        obj.omit_last = v;
                                        dirty = true;
                                    }
                                    if clear_holes {
                                        obj.holes.clear();
                                        dirty = true;
                                    }
                                }
                            }
                            if let Some(k) = new_object_kind {
                                app.message =
                                    tf("Tipo de puntada cambiado a {}.", &[&format!("{:}", k.label())]);
                            }
                            if dirty {
                                app.recompile();
                            }
                        }
                    }
                    });
                }
                1 => {
                    if panel_header(ui, app, t("Lista color-objeto")) {
                        app.right_open = false;
                    }
                    if app.edit.objects.is_empty() {
                        ui.label( t("Diseño vacío") );
                    } else {
                        for (i, obj) in app.edit.objects.iter().enumerate() {
                            let sel = app.edit.selected.contains(&i);
                            let label = tf("{}. {} ({} pts)", &[&format!("{:}", i + 1), &format!("{:}", obj.label()), &format!("{:}", obj.points.len())]);
                            if ui.selectable_label(sel, &label).clicked() {
                                app.edit.selected = vec![i];
                            }
                        }
                        ui.add_space(8.0);
                        if !app.edit.selected.is_empty() {
                            let b = if let Some(tex) = app.icons.get("action-delete") {
                                egui::Button::image_and_text(
                                    egui::Image::from_texture((tex.id(), Vec2::new(14.0, 14.0))),
                                    t("Borrar seleccionado"),
                                )
                            } else {
                                egui::Button::new( t("Borrar seleccionado") )
                            };
                            if ui.add(b).clicked() {
                                if app.edit.delete_selection() {
                                    app.recompile();
                                }
                            }
                            ui.horizontal(|ui| {
                                if ui
                                    .small_button(t("Subir"))
                                    .on_hover_text( t("Coser antes") )
                                    .clicked()
                                    && move_selected_order(&mut app.edit, true)
                                {
                                    app.recompile();
                                }
                                if ui
                                    .small_button(t("Bajar"))
                                    .on_hover_text( t("Coser después") )
                                    .clicked()
                                    && move_selected_order(&mut app.edit, false)
                                {
                                    app.recompile();
                                }
                                if ui
                                    .small_button(t("Orden…"))
                                    .on_hover_text( t("Secuencia y sentido de costura") )
                                    .clicked()
                                {
                                    app.show_sequence = true;
                                    app.edit.view_stitch_order = true;
                                }
                            });
                        }
                    }
                    ui.separator();
                    if let Some(d) = &app.design {
                        ui.label(tf("{} — {} puntadas", &[&format!("{:}", d.name), &format!("{:}", d.stats.stitch_count)]));
                    }
                }
                2 => {
                    if panel_header(ui, app, t("Hilos")) {
                        app.right_open = false;
                    }
                    ui.horizontal(|ui| {
                        ui.label( t("Carta:") );
                        let names: Vec<&str> =
                            app.charts.iter().map(|c| c.name.as_str()).collect();
                        egui::ComboBox::from_id_salt("carta_docker")
                            .width(140.0)
                            .selected_text(names.get(app.chart_idx).copied().unwrap_or("—"))
                            .show_ui(ui, |ui| {
                                for (i, n) in names.iter().enumerate() {
                                    ui.selectable_value(&mut app.chart_idx, i, *n);
                                }
                            });
                        if ui.button( t("Ver carta") ).clicked() {
                            app.show_palette = true;
                        }
                    });
                    ui.separator();
                    if let Some(d) = &app.design {
                        if d.color_indices.is_empty() {
                            ui.label( t("Sin hilos") );
                        }
                        for (i, ci) in d.color_indices.iter().enumerate() {
                            let c = design::DEFAULT_PALETTE
                                .get(*ci)
                                .copied()
                                .unwrap_or([0, 0, 0]);
                            ui.horizontal(|ui| {
                                let (rect, _) = ui.allocate_exact_size(
                                    Vec2::new(20.0, 20.0),
                                    egui::Sense::hover(),
                                );
                                ui.painter().rect_filled(
                                    rect,
                                    3.0,
                                    Color32::from_rgb(c[0], c[1], c[2]),
                                );
                                ui.vertical(|ui| {
                                    ui.label(tf("Color {}", &[&format!("{:}", i + 1)]));
                                    if let Some(chart) = app.charts.get(app.chart_idx) {
                                        if let Some(k) = threads::nearest(&chart.threads, c) {
                                            let t = &chart.threads[k];
                                            ui.small(format!(
                                                "{} {} {}",
                                                chart.name, t.code, t.name
                                            ));
                                        }
                                    }
                                });
                            });
                        }
                    } else {
                        ui.label( t("Sin hilos") );
                    }
                }
                _ => {
                    if panel_header(ui, app, t("Clipart de bordado")) {
                        app.right_open = false;
                    }
                    ui.small(t("Artes vectoriales integrados: clic para insertar en el centro."));
                    ui.add_space(4.0);
                    egui::ScrollArea::vertical()
                        .id_salt("clipart_scroll")
                        .show(ui, |ui| {
                            if let Some(i) = clipart_list(ui, app) {
                                add_clipart(app, i);
                            }
                        });
                }
            }
        });
    }
    }

    // ── Barra de colorways inferior ────────────────────────────────
    if let Some(d) = &app.design {
        app.edit.ensure_colorways(d);
    }
    egui::TopBottomPanel::bottom("colorway")
        .frame(bar_frame(app))
        .show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                // Selector de colorway activo (real: cada colorway remapea
                // los slots de color del diseño).
                let n_cw = app.edit.colorways.len();
                egui::ComboBox::from_id_salt("colorway").width(140.0)
                    .selected_text(tf("Colorway {}", &[&format!("{:}", app.edit.active_colorway + 1)]))
                    .show_ui(ui, |ui| {
                        for i in 0..n_cw {
                            let sel = ui.selectable_label(
                                i == app.edit.active_colorway,
                                tf("Colorway {}", &[&format!("{:}", i + 1)]),
                            );
                            if sel.clicked() {
                                app.edit.active_colorway = i;
                            }
                        }
                    });
                ui.separator();
                // Muestras de hilo del colorway activo: clic = siguiente
                // hilo de la paleta, clic derecho = anterior.
                if let Some(d) = &app.design {
                    // La barra muestra los hilos del colorway activo (puede
                    // tener más/menos slots que el diseño si se ajustó a mano).
                    let n_slots = app
                        .edit
                        .colorways
                        .get(app.edit.active_colorway)
                        .map(|cw| cw.len())
                        .unwrap_or(d.color_indices.len());
                    for i in 0..n_slots {
                        let pal_len = design::DEFAULT_PALETTE.len();
                        let def = d.color_indices.get(i).copied().unwrap_or(0);
                        let cur = app
                            .edit
                            .colorways
                            .get(app.edit.active_colorway)
                            .and_then(|cw| cw.get(i).copied())
                            .unwrap_or(def);
                        let c = design::DEFAULT_PALETTE.get(cur).copied().unwrap_or([0, 0, 0]);
                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(30.0, 24.0), egui::Sense::click());
                        ui.painter().rect_filled(rect, 2.0, Color32::from_rgb(c[0], c[1], c[2]));
                        ui.painter().rect_stroke(rect, 2.0, Stroke::new(1.0_f32, CHROME_BORDER));
                        ui.painter().text(
                            rect.right_bottom() - Vec2::new(3.0, 2.0),
                            Align2::RIGHT_BOTTOM,
                            format!("{}", i + 1),
                            FontId::proportional(9.0),
                            Color32::from_rgb(255 - c[0], 255 - c[1], 255 - c[2]),
                        );
                        if resp.clicked() {
                            if let Some(cw) = app.edit.colorways.get_mut(app.edit.active_colorway) {
                                if let Some(v) = cw.get_mut(i) {
                                    *v = (*v + 1) % pal_len;
                                }
                            }
                        }
                        if resp.secondary_clicked() {
                            if let Some(cw) = app.edit.colorways.get_mut(app.edit.active_colorway) {
                                if let Some(v) = cw.get_mut(i) {
                                    *v = (*v + pal_len - 1) % pal_len;
                                }
                            }
                        }
                        resp.on_hover_text(tf("Hilo {} — clic: siguiente hilo · clic dcho.: anterior", &[&format!("{:}", i + 1)]));
                    }
                }
                ui.separator();
                if icon_button(
                    ui,
                    app,
                    "cw-add-thread",
                    Vec2::new(26.0, 22.0),
                    t("Añadir un hilo nuevo al colorway activo"),
                    true,
                ) {
                    let pal_len = design::DEFAULT_PALETTE.len();
                    let next = app
                        .edit
                        .colorways
                        .get(app.edit.active_colorway)
                        .and_then(|cw| cw.last().copied())
                        .map(|v| (v + 1) % pal_len)
                        .unwrap_or(0);
                    if let Some(cw) = app.edit.colorways.get_mut(app.edit.active_colorway) {
                        cw.push(next);
                    }
                    app.edit.manual_threads = true;
                }
                let can_remove_thread = app
                    .edit
                    .colorways
                    .get(app.edit.active_colorway)
                    .map(|cw| cw.len() > 1)
                    .unwrap_or(false);
                if icon_button(
                    ui,
                    app,
                    "cw-remove-thread",
                    Vec2::new(26.0, 22.0),
                    t("Quitar el último hilo del colorway activo"),
                    can_remove_thread,
                ) {
                    if let Some(cw) = app.edit.colorways.get_mut(app.edit.active_colorway) {
                        cw.pop();
                    }
                    app.edit.manual_threads = true;
                }
                ui.separator();
                if zoom_icon_button(ui, false, t("Alejar")) {
                    app.viewer.zoom_out();
                }
                if zoom_icon_button(ui, true, t("Acercar")) {
                    app.viewer.zoom_in();
                }
                ui.separator();
                if icon_button(
                    ui,
                    app,
                    "cw-duplicate",
                    Vec2::new(26.0, 22.0),
                    t("Duplicar el colorway activo"),
                    true,
                ) {
                    let cw = app
                        .edit
                        .colorways
                        .get(app.edit.active_colorway)
                        .cloned()
                        .unwrap_or_default();
                    let at = (app.edit.active_colorway + 1).min(app.edit.colorways.len());
                    app.edit.colorways.insert(at, cw);
                    app.edit.active_colorway = at;
                }
                let can_delete_cw = app.edit.colorways.len() > 1;
                if icon_button(
                    ui,
                    app,
                    "cw-delete",
                    Vec2::new(26.0, 22.0),
                    t("Quitar el colorway activo"),
                    can_delete_cw,
                ) {
                    app.edit.colorways.remove(app.edit.active_colorway);
                    app.edit.active_colorway = app
                        .edit
                        .active_colorway
                        .min(app.edit.colorways.len() - 1);
                }
            });
        });

    // ── Barra de estado ────────────────────────────────────────────
    egui::TopBottomPanel::bottom("statusbar")
        .exact_height(48.0)
        .frame(egui::Frame::none().fill(app.chrome()))
        .show(ctx, |ui| {
            ui.add_space(3.0);
            let muted = if app.dark {
                Color32::from_rgb(0xA8, 0xAB, 0xB2)
            } else {
                Color32::from_rgb(0x60, 0x60, 0x60)
            };
            let hint = if app.dark {
                Color32::from_rgb(0x8F, 0xBF, 0xF2)
            } else {
                Color32::from_rgb(0x00, 0x50, 0xB0)
            };
            ui.vertical(|ui| {
                let text = if let Some(d) = &app.design {
                    tf("{}  —  St: {}  Saltos: {}  CC: {}  ({} × {} mm)", &[&format!("{:}", d.name), &format!("{:}", d.stats.stitch_count), &format!("{:}", d.stats.jump_count), &format!("{:}", d.stats.color_changes), &format!("{:.1}", d.stats.width_mm()), &format!("{:.1}", d.stats.height_mm())])
                } else {
                    t("Diseño vacío").to_string()
                };
                status_row(
                    ui,
                    egui::RichText::new(text).color(app.label_fg()),
                    t("Plumetis Auto 90%  ·  EmbroideryCraft").to_string(),
                    muted,
                );
                let pointer = match app.viewer.cursor_mm {
                    Some((x, y)) => tf("Puntero: X {}  Y {} mm", &[&format!("{x:.2}"), &format!("{y:.2}")]),
                    None => t("Puntero: —").to_string(),
                };
                status_row(
                    ui,
                    egui::RichText::new(app.edit.tool.hint()).color(hint),
                    pointer,
                    muted,
                );
                // Aire bajo la línea azul: sin esto queda pegada al borde inferior.
                ui.add_space(6.0);
            });
        });

    // ── Pestañas de documento ──────────────────────────────────────
    let mut switch_to: Option<usize> = None;
    let mut close_tab: Option<usize> = None;
    let mut add_tab = false;
    let mut group_change: Option<(usize, Option<u8>)> = None;
    egui::TopBottomPanel::top("document_tabs")
        .exact_height(22.0)
        .frame(egui::Frame::none().fill(app.chrome()))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.add_space(6.0);
                for i in 0..app.doc_count() {
                    ui.push_id(("doc_tab", i), |ui| {
                        let active = i == app.active_doc;
                        let dirty = app.tab_is_dirty(i);
                        let name = app.tab_name(i);
                        let label = if dirty {
                            format!("{name} •")
                        } else {
                            name
                        };
                        let fill = if active {
                            if app.dark {
                                Color32::from_rgb(0x3A, 0x3D, 0x43)
                            } else {
                                Color32::from_rgb(0xFA, 0xFA, 0xFA)
                            }
                        } else if app.dark {
                            Color32::from_rgb(0x24, 0x26, 0x2A)
                        } else {
                            Color32::from_rgb(0xDE, 0xDE, 0xDE)
                        };
                        let color = if active {
                            app.label_fg()
                        } else if app.dark {
                            Color32::from_rgb(0xA8, 0xAB, 0xB2)
                        } else {
                            Color32::from_rgb(0x55, 0x55, 0x55)
                        };
                        let text = egui::RichText::new(label).size(11.0).color(color);
                        if let Some(g) = app.tab_group(i) {
                            ui.label(
                                egui::RichText::new( t("●") )
                                    .size(9.0)
                                    .color(group_color(g)),
                            );
                        }
                        let button = if active {
                            if let Some(tex) = app.icons.get("tab-document") {
                                egui::Button::image_and_text(
                                    egui::Image::from_texture((tex.id(), Vec2::new(13.0, 13.0))),
                                    text,
                                )
                            } else {
                                egui::Button::new(text)
                            }
                        } else {
                            egui::Button::new(text)
                        }
                        .fill(fill);
                        let mut resp = ui.add(button);
                        if let Some(p) = app.tab_path(i) {
                            resp = resp.on_hover_text(p.display().to_string());
                        }
                        if resp.clicked() {
                            switch_to = Some(i);
                        }
                        if resp.middle_clicked() {
                            close_tab = Some(i);
                        }
                        resp.context_menu(|ui| {
                            if ui.button( t("Cerrar") ).clicked() {
                                close_tab = Some(i);
                                ui.close_menu();
                            }
                            ui.menu_button( t("Grupo de pestañas") , |ui| {
                                for g in 0u8..5 {
                                    if ui
                                        .button(tf("Grupo {}", &[&format!("{:}", g + 1)]))
                                        .clicked()
                                    {
                                        group_change = Some((i, Some(g)));
                                        ui.close_menu();
                                    }
                                }
                                if ui.button(t("Quitar del grupo")).clicked() {
                                    group_change = Some((i, None));
                                    ui.close_menu();
                                }
                            });
                            ui.menu_button( t("Ir al grupo") , |ui| {
                                if let Some(g) = app.tab_group(i) {
                                    let targets: Vec<usize> = (0..app.doc_count())
                                        .filter(|&t| app.tab_group(t) == Some(g))
                                        .collect();
                                    for t in targets {
                                        if ui.button(app.tab_name(t)).clicked() {
                                            switch_to = Some(t);
                                            ui.close_menu();
                                        }
                                    }
                                } else {
                                    ui.label(t("Sin grupo").to_string());
                                }
                            });
                        });
                        if active
                            && ui
                                .small_button("✕")
                                .on_hover_text( t("Cerrar documento") )
                                .clicked()
                        {
                            close_tab = Some(i);
                        }
                        ui.add_space(2.0);
                    });
                }
                if ui
                    .small_button("+")
                    .on_hover_text( t("Nuevo documento") )
                    .clicked()
                {
                    add_tab = true;
                }
            });
        });
    if add_tab {
        app.new_document();
    } else if let Some(i) = close_tab {
        app.request_close(i);
    } else if let Some(i) = switch_to {
        app.switch_doc(i);
    }
    if let Some((i, g)) = group_change {
        app.set_tab_group(i, g);
        app.message = match g {
            Some(g) => tf("Pestaña «{}» en el grupo {}", &[&format!("{:}", app.tab_name(i)), &format!("{:}", g + 1)]),
            None => tf("Pestaña «{}» sin grupo", &[&format!("{:}", app.tab_name(i))]),
        };
    }

    // ── Lienzo central ─────────────────────────────────────────────
    egui::CentralPanel::default()
        .frame(egui::Frame::none())
        .show(ctx, |ui| {
            if app.split_view {
                let full = ui.available_rect_before_wrap();
                let gap = 8.0;
                let half = ((full.width() - gap) * 0.5).max(120.0);
                let cw_active: Vec<usize> = app
                    .edit
                    .colorways
                    .get(app.edit.active_colorway)
                    .cloned()
                    .unwrap_or_default();
                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(
                        egui::vec2(half, full.height()),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            let r = ui.available_rect_before_wrap();
                            let outcome = viewer::show_canvas(
                                ui,
                                r,
                                app.design.as_ref(),
                                Some(cw_active.as_slice()),
                                &mut app.viewer,
                                Some(&mut app.edit),
                            );
                            if outcome.objects_changed {
                                app.recompile();
                            }
                            for action in outcome.stitch_actions {
                                app.apply_stitch_action(action);
                            }
                            if let Some(notice) = outcome.notice {
                                app.message = notice;
                            }
                        },
                    );
                    let sep = ui.available_rect_before_wrap();
                    ui.painter().line_segment(
                        [
                            egui::pos2(sep.left() + gap * 0.5, sep.top()),
                            egui::pos2(sep.left() + gap * 0.5, sep.bottom()),
                        ],
                        Stroke::new(1.0_f32, Color32::from_gray(0x55)),
                    );
                    ui.allocate_ui_with_layout(
                        egui::vec2(half, full.height()),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            let r = ui.available_rect_before_wrap();
                            let outcome = viewer::show_canvas(
                                ui,
                                r,
                                app.design.as_ref(),
                                Some(cw_active.as_slice()),
                                &mut app.viewer2,
                                None,
                            );
                            let _ = outcome;
                            ui.painter().text(
                                r.right_top() + egui::vec2(-10.0, 10.0),
                                egui::Align2::RIGHT_TOP,
                                t("Vista 2 · solo lectura"),
                                egui::FontId::proportional(11.0),
                                Color32::from_gray(0x8C),
                            );
                        },
                    );
                });
            } else {
                let rect = ui.available_rect_before_wrap();
                // El colorway activo se clona (vec pequeño) para no cruzar borrows.
                let cw_active: Vec<usize> = app
                    .edit
                    .colorways
                    .get(app.edit.active_colorway)
                    .cloned()
                    .unwrap_or_default();
                let outcome = viewer::show_canvas(
                    ui,
                    rect,
                    app.design.as_ref(),
                    Some(cw_active.as_slice()),
                    &mut app.viewer,
                    Some(&mut app.edit),
                );
                if outcome.objects_changed {
                    app.recompile();
                }
                for action in outcome.stitch_actions {
                    app.apply_stitch_action(action);
                }
                if let Some(notice) = outcome.notice {
                    app.message = notice;
                }
            }
        });

    // Ventana "Acerca de..." (menú Ayuda)
    if app.show_print_preview {
        print_preview_window(ctx, app);
    }
    if app.show_options {
        options_window(ctx, app);
    }
    if app.show_hoops {
        hoops_window(ctx, app);
    }
    if app.show_palette {
        palette_window(ctx, app);
    }
    if app.show_transform {
        transform_window(ctx, app);
    }
    if app.show_paste_offset {
        paste_offset_window(ctx, app);
    }
    if app.pending_close.is_some() || app.pending_close_all {
        close_document_window(ctx, app);
    }
    if app.show_density {
        density_window(ctx, app);
    }
    if app.show_compensation {
        compensation_window(ctx, app);
    }
    if app.show_offsets {
        offsets_window(ctx, app);
    }
    if app.show_autodigitize {
        autodigitize_window(ctx, app);
    }
    if app.show_photo {
        photo_window(ctx, app);
    }
    if app.show_sequence {
        sequence_window(ctx, app);
    }
    if app.show_fabrics {
        fabrics_window(ctx, app);
    }
    if app.show_motifs {
        motifs_window(ctx, app);
    }
    if app.show_letters {
        letters_window(ctx, app);
    }
    if app.show_text_fill {
        text_fill_window(ctx, app);
    }
    if app.show_sequins {
        sequins_window(ctx, app);
    }
    if app.show_groups {
        groups_window(ctx, app);
    }
    if app.show_lock {
        lock_window(ctx, app);
    }
    if app.show_angle {
        angle_window(ctx, app);
    }
    if app.show_format {
        format_window(ctx, app);
    }
    if app.show_player {
        player_window(ctx, app);
    }
    if app.show_3d {
        vista3d_window(ctx, app);
    }
    if app.show_split {
        split_window(ctx, app);
    }
    if app.show_function {
        function_window(ctx, app);
    }
    if app.show_calibration {
        calibration_window(ctx, app);
    }
    if app.show_scanner {
        scanner_window(ctx, app);
    }
    if app.show_windows {
        windows_window(ctx, app);
    }
    if app.show_batch {
        batch_window(ctx, app);
    }
    app.poll_batch();
    if app.batch_running {
        ctx.request_repaint_after(std::time::Duration::from_millis(120));
    }
    if app.show_styles {
        styles_window(ctx, app);
    }
    if app.show_fonts {
        fonts_window(ctx, app);
    }
    if app.show_repeat {
        repeat_window(ctx, app);
    }
    if app.edit.monogram_at.is_some() {
        monogram_window(ctx, app);
    }
    if app.edit.team_at.is_some() {
        team_names_window(ctx, app);
    }
    if app.show_about {
        egui::Window::new( t("Acerca de EmbroideryCraft") )
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(6.0);
                    if let Some(tex) = app.tex_logo.as_ref() {
                        ui.image((tex.id(), Vec2::new(220.0, 56.0)));
                    }
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(concat!("EmbroideryCraft v", env!("CARGO_PKG_VERSION")))
                            .size(16.0),
                    );
                    ui.add_space(2.0);
                    ui.colored_label(
                        Color32::from_rgb(0x60, 0x60, 0x60),
                        t("Editor de bordados — digitalización, formatos de máquina y colorways"),
                    );
                    ui.colored_label(
                        Color32::from_rgb(0x60, 0x60, 0x60),
                        t("Formatos: DST · EXP · PES · JEF · VP3 · XXX · HUS · SEW · PCS · U01 · SHV · JPX"),
                    );
                    ui.add_space(8.0);
                    if ui.button( t("Cerrar") ).clicked() {
                        app.show_about = false;
                    }
                    ui.add_space(4.0);
                });
            });
    }

    // Diálogo de conexiones de máquina (Hardware Setup del original)
    if app.show_machines {
        const KINDS: [&str; 4] = ["Serie (COM)", "TCP / LAN", "Carpeta vigilada", "Simulador"];
        egui::Window::new( t("Conexiones de máquina (Hardware Setup)") )
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                if app.machines.is_empty() {
                    ui.label( t("No hay conexiones configuradas.") );
                    ui.add_space(4.0);
                }
                let mut remove: Option<usize> = None;
                for (i, m) in app.machines.iter().enumerate() {
                    ui.horizontal(|ui| {
                        icon_image(ui, app, "tb-print", Vec2::new(14.0, 14.0));
                        ui.label(&m.name);
                        ui.label(tf("{} — {}", &[&format!("{:}", m.kind.label()), &format!("{:}", m.kind.detail())]));
                        ui.label(tf("({})", &[&format!("{:}", m.format.to_uppercase())]));
                        let activa = app.send_job.as_ref().map_or(false, |j| j.machine == i);
                        let en_cola = app.send_queue.count_for(i);
                        if activa {
                            ui.colored_label(
                                queue_state_color(QueueState::Sending, app.dark),
                                t("Enviando"),
                            );
                        } else if en_cola > 0 {
                            ui.label(tf("· {} en cola", &[&format!("{en_cola:}")]));
                        }
                        if icon_button(
                            ui,
                            app,
                            "action-delete",
                            Vec2::new(20.0, 18.0),
                            t("Eliminar conexión"),
                            !activa,
                        ) {
                            remove = Some(i);
                        }
                    });
                }
                if let Some(i) = remove {
                    app.machines.remove(i);
                    app.send_queue.remove_machine(i);
                    if let Some(job) = &mut app.send_job {
                        if job.machine > i {
                            job.machine -= 1;
                        }
                    }
                    if app.send_sel > i && app.send_sel > 0 {
                        app.send_sel -= 1;
                    }
                    app.send_sel = app
                        .send_sel
                        .min(app.machines.len().saturating_sub(1));
                }
                ui.add_space(8.0);
                ui.separator();
                ui.heading( t("Nueva conexión") );
                ui.horizontal(|ui| {
                    ui.label( t("Nombre:") );
                    ui.text_edit_singleline(&mut app.new_name);
                });
                ui.horizontal(|ui| {
                    ui.label( t("Tipo:") );
                    egui::ComboBox::from_id_salt("tipo_maquina").width(140.0)
                        .selected_text(KINDS[app.new_kind])
                        .show_ui(ui, |ui| {
                            for (i, k) in KINDS.iter().enumerate() {
                                ui.selectable_value(&mut app.new_kind, i, *k);
                            }
                        });
                    if app.new_kind == 0 {
                        ui.label( t("Baudios:") );
                        egui::ComboBox::from_id_salt("baudios").width(80.0)
                            .selected_text(if app.new_baud == 0 { "9600" } else { "38400" })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut app.new_baud, 0, t("9600") );
                                ui.selectable_value(&mut app.new_baud, 1, t("38400") );
                            });
                    }
                });
                ui.horizontal(|ui| {
                    ui.label( t("Formato:") );
                    let format = machine::FORMATS
                        [app.new_format.min(machine::FORMATS.len() - 1)]
                    .to_uppercase();
                    egui::ComboBox::from_id_salt("formato_maquina").width(90.0)
                        .selected_text(format)
                        .show_ui(ui, |ui| {
                            for (i, ext) in machine::FORMATS.iter().enumerate() {
                                ui.selectable_value(&mut app.new_format, i, ext.to_uppercase());
                            }
                        });
                    if ui
                        .button(t("Caydo (USB)"))
                        .on_hover_text( t("Prepara una conexión de carpeta para el USB de la Caydo") )
                        .clicked()
                    {
                        // El preset vive en `MachineConnection::new_caydo` para
                        // que el nombre y el formato por defecto no se dupliquen.
                        let preset = machine::MachineConnection::new_caydo(app.new_folder.clone());
                        app.new_name = preset.name;
                        app.new_kind = 2;
                        app.new_format = machine::FORMATS
                            .iter()
                            .position(|f| *f == preset.format)
                            .unwrap_or(0); // PES conserva los colores
                    }
                });
                ui.small(
                    t("Caydo CE01: USB en FAT32, archivos en la raíz y formatos PES, DST o EXP. \
                     Los nombres se acortan a 8.3 y en mayúsculas."),
                );
                match app.new_kind {
                    0 => {
                        ui.horizontal(|ui| {
                            ui.label( t("Puerto:") );
                            ui.text_edit_singleline(&mut app.new_port);
                            for p in machine::list_serial_ports() {
                                if ui.small_button(&p).clicked() {
                                    app.new_port = p;
                                }
                            }
                        });
                        ui.small(t("8 bits de datos · 1 parada · sin paridad · handshake hardware"));
                    }
                    1 => {
                        ui.horizontal(|ui| {
                            ui.label( t("Host:") );
                            ui.text_edit_singleline(&mut app.new_host);
                            ui.label( t("Puerto:") );
                            ui.text_edit_singleline(&mut app.new_tcpport);
                        });
                    }
                    2 => {
                        ui.horizontal(|ui| {
                            ui.label( t("Carpeta:") );
                            ui.text_edit_singleline(&mut app.new_folder);
                            if ui.button( t("Elegir…") ).clicked() {
                                if let Some(dir) = rfd::FileDialog::new()
                                    .set_title(t("Carpeta de la máquina o raíz del USB"))
                                    .pick_folder()
                                {
                                    app.new_folder = dir.display().to_string();
                                }
                            }
                        });
                        ui.small(
                            t("La máquina (o su software) lee los diseños de esta carpeta. \
                             Para la Caydo, elige la raíz del USB."),
                        );
                    }
                    _ => {
                        ui.label( t("No requiere configuración. Verifica el flujo sin hardware.") );
                    }
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button( t("Añadir conexión") ).clicked() {
                        let kind = match app.new_kind {
                            0 => machine::LinkKind::Serial {
                                port: app.new_port.clone(),
                                baud: if app.new_baud == 0 { 9600 } else { 38400 },
                            },
                            1 => machine::LinkKind::Tcp {
                                host: app.new_host.clone(),
                                port: app.new_tcpport.parse().unwrap_or(9000),
                            },
                            2 => machine::LinkKind::Folder { path: app.new_folder.clone() },
                            _ => machine::LinkKind::Simulator,
                        };
                        app.machines.push(machine::MachineConnection {
                            name: app.new_name.clone(),
                            kind,
                            format: machine::FORMATS
                                [app.new_format.min(machine::FORMATS.len() - 1)]
                            .to_string(),
                            auto_download: true,
                        });
                    }
                    if ui.button( t("Cerrar") ).clicked() {
                        app.show_machines = false;
                    }
                });
            });
    }

    // Diálogo de envío (Stitch Manager / Connection Manager)
    if app.show_send {
        egui::Window::new( t("Enviar a máquina (Stitch Manager)") )
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                if app.machines.is_empty() {
                    ui.label( t("Configure una conexión en Hardware Setup (menú Configuración).") );
                } else {
                    app.send_sel = app.send_sel.min(app.machines.len() - 1);
                    let names: Vec<String> = app
                        .machines
                        .iter()
                        .map(|m| format!("{} — {}", m.name, m.kind.detail()))
                        .collect();
                    egui::ComboBox::from_id_salt("maquina_destino").width(280.0)
                        .selected_text(names[app.send_sel].as_str())
                        .show_ui(ui, |ui| {
                            for (i, n) in names.iter().enumerate() {
                                ui.selectable_value(&mut app.send_sel, i, n.as_str());
                            }
                        });
                    ui.horizontal(|ui| {
                        ui.label( t("Formato:") );
                        let current = app.machines[app.send_sel].format.to_uppercase();
                        egui::ComboBox::from_id_salt("formato_envio").width(90.0)
                            .selected_text(current)
                            .show_ui(ui, |ui| {
                                for ext in machine::FORMATS {
                                    ui.selectable_value(
                                        &mut app.machines[app.send_sel].format,
                                        ext.to_string(),
                                        ext.to_uppercase(),
                                    );
                                }
                            });
                        ui.checkbox(
                            &mut app.machines[app.send_sel].auto_download, t("Auto descarga") ,
                        );
                    });
                    ui.small(
                        t("Caydo CE01: PES conserva los colores; DST es universal; EXP no lleva color."),
                    );
                    ui.add_space(8.0);
                    let busy = app.send_job.is_some();
                    ui.horizontal(|ui| {
                        ui.add_enabled_ui(!busy, |ui| {
                            if ui.button( t("Enviar diseño actual") ).clicked() {
                                app.start_send(app.send_sel);
                            }
                        });
                        if ui
                            .button(t("Añadir a la cola"))
                            .on_hover_text( t("Prepara el diseño y lo deja esperando su turno") )
                            .clicked()
                        {
                            app.enqueue_current(app.send_sel);
                        }
                        if busy {
                            if ui.button( t("Cancelar") ).clicked() {
                                if let Some(job) = &mut app.send_job {
                                    job.cancelled = true;
                                    job.cancel
                                        .store(true, std::sync::atomic::Ordering::Relaxed);
                                }
                                app.queue_running = false;
                                app.send_msg = t("Cancelando envío…").into();
                            }
                        }
                    });
                    if let Some(job) = &app.send_job {
                        let elapsed = job.started.elapsed().as_secs_f32();
                        ui.add_space(6.0);
                        ui.add(
                            egui::ProgressBar::new(job.progress)
                                .desired_width(300.0)
                                .show_percentage(),
                        );
                        ui.small(format!(
                            "{} · {:.1} s · {} %",
                            job.target,
                            elapsed,
                            (job.progress * 100.0).round() as i32
                        ));
                    }
                    ui.add_space(8.0);
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.strong( t("Cola") );
                        ui.label(tf("{} pendiente(s)", &[&format!("{:}", app.send_queue.pending())]));
                        ui.add_enabled_ui(!busy && app.send_queue.pending() > 0, |ui| {
                            if ui.button( t("Iniciar cola") ).clicked() {
                                app.start_queue();
                            }
                        });
                        if ui.button( t("Vaciar terminados") ).clicked() {
                            app.send_queue.clear_finished();
                        }
                    });
                    if app.send_queue.items.is_empty() {
                        ui.small(
                            t("La cola está vacía. «Añadir a la cola» deja el diseño \
                             esperando para la conexión elegida."),
                        );
                    } else {
                        let mut remove = None;
                        egui::ScrollArea::vertical()
                            .id_salt("cola_envio")
                            .max_height(150.0)
                            .show(ui, |ui| {
                                for it in &app.send_queue.items {
                                    ui.horizontal(|ui| {
                                        ui.label(tf("#{}", &[&format!("{:}", it.id)]));
                                        ui.label(&it.design);
                                        ui.label(tf("-> {}", &[&format!("{:}", it.target)]));
                                        ui.label(tf("[{}]", &[&format!("{:}", it.format)]));
                                        let color = queue_state_color(it.state, app.dark);
                                        ui.colored_label(color, it.state.label());
                                        if it.state != QueueState::Sending
                                            && icon_button(
                                                ui,
                                                app,
                                                "action-delete",
                                                Vec2::new(20.0, 18.0),
                                                t("Quitar de la cola"),
                                                true,
                                            )
                                        {
                                            remove = Some(it.id);
                                        }
                                    });
                                }
                            });
                        if let Some(id) = remove {
                            app.send_queue.remove(id);
                        }
                    }
                }
                if !app.send_msg.is_empty() {
                    ui.add_space(4.0);
                    ui.colored_label(app.label_fg(), &app.send_msg);
                }
                ui.add_space(8.0);
                if ui.button( t("Cerrar") ).clicked() {
                    app.show_send = false;
                }
            });
    }

    // Diálogo de Lettering (aparece al hacer clic con la herramienta A)
    if let Some(at) = app.edit.lettering_at {
        let mut done = false;
        egui::Window::new( t("Lettering") )
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label( t("Texto a bordar (acentos, ñ y minúsculas incluidos):") );
                ui.add(
                    egui::TextEdit::multiline(&mut app.lettering_text)
                        .desired_width(200.0)
                        .desired_rows(2),
                );
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label( t("Fuente:") );
                    font_combo(ui, "fuente_dialogo", 140.0, &mut app.edit.new_font);
                    ui.label( t("Altura:") );
                    ui.add(
                        egui::DragValue::new(&mut app.edit.new_size)
                            .speed(0.5)
                            .range(3.0..=60.0)
                            .suffix(" mm"),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label( t("Entreletra:") );
                    ui.add(
                        egui::DragValue::new(&mut app.edit.new_letter_spacing)
                            .speed(0.1)
                            .range(-3.0..=10.0)
                            .suffix(" mm"),
                    );
                    ui.label( t("Línea base:") );
                    ui.add(
                        egui::DragValue::new(&mut app.edit.new_baseline)
                            .speed(0.2)
                            .range(-20.0..=20.0)
                            .suffix(" mm"),
                    );
                });
                ui.horizontal(|ui| {
                    ui.checkbox(&mut app.edit.new_letter_satin, t("Letra satén") );
                    if app.edit.new_letter_satin {
                        ui.label( t("Ancho:") );
                        ui.add(
                            egui::DragValue::new(&mut app.edit.new_width)
                                .speed(0.2)
                                .range(0.5..=12.0)
                                .suffix(" mm"),
                        );
                    }
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button( t("Bordar") ).clicked() && !app.lettering_text.trim().is_empty() {
                        app.edit.snapshot();
                        let mut obj = design::EmbObject::open(
                            design::ObjKind::Lettering,
                            vec![at],
                            app.edit.color,
                        );
                        obj.text = app.lettering_text.clone();
                        obj.size = app.edit.new_size;
                        obj.font = app.edit.new_font;
                        obj.letter_spacing = app.edit.new_letter_spacing;
                        obj.baseline = app.edit.new_baseline;
                        obj.letter_satin = app.edit.new_letter_satin;
                        obj.effect = app.edit.new_effect;
                        obj.effect_amount = app.edit.new_effect_amount;
                        obj.width = app.edit.new_width;
                        obj.density = 0.4;
                        app.edit.objects.push(obj);
                        app.edit.selected = vec![app.edit.objects.len() - 1];
                        app.lettering_text.clear();
                        app.recompile();
                        done = true;
                    }
                    if ui.button( t("Cancelar") ).clicked() {
                        done = true;
                    }
                });
            });
        if done {
            app.edit.lettering_at = None;
        }
    }
}

/// Vista previa de impresión con acciones reales (imprimir / PNG / SVG).
fn print_preview_window(ctx: &egui::Context, app: &mut App) {
    let cw = app.active_colorway();
    let notas = app.fringe_notes();
    let mut do_print = false;
    let mut do_png = false;
    let mut do_svg = false;
    let mut do_notes = false;
    let mut close = false;
    egui::Window::new( t("Vista previa de impresión") )
        .collapsible(false)
        .resizable(false)
        .default_width(520.0)
        .show(ctx, |ui| {
            if let Some(d) = &app.design {
                let (rect, _) =
                    ui.allocate_exact_size(Vec2::new(480.0, 340.0), egui::Sense::hover());
                export::paint_preview(ui.painter(), rect, d, cw.as_deref());
                ui.add_space(4.0);
                ui.label(tf("{} · {} puntadas · {} × {} mm", &[&format!("{:}", d.name), &format!("{:}", d.stats.stitch_count), &format!("{:.1}", d.stats.width_mm()), &format!("{:.1}", d.stats.height_mm())]));
            } else {
                ui.label( t("No hay diseño que imprimir.") );
            }
            if !notas.is_empty() {
                ui.add_space(6.0);
                ui.separator();
                ui.label(
                    egui::RichText::new( t("Instrucciones de producción (flecos)") )
                        .strong()
                        .color(Color32::from_rgb(0xB8, 0x32, 0x3F)),
                );
                egui::ScrollArea::vertical()
                    .id_salt(t("fringe_notes_scroll"))
                    .max_height(132.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for n in &notas {
                            ui.label(n);
                            ui.add_space(2.0);
                        }
                    });
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button( t("Imprimir") ).clicked() {
                    do_print = true;
                }
                if ui.button( t("Guardar PNG...") ).clicked() {
                    do_png = true;
                }
                if ui.button( t("Guardar SVG...") ).clicked() {
                    do_svg = true;
                }
                if ui
                    .add_enabled(!notas.is_empty(), egui::Button::new( t("Hoja de producción...") ))
                    .clicked()
                {
                    do_notes = true;
                }
                if ui.button( t("Cerrar") ).clicked() {
                    close = true;
                }
            });
        });
    if do_print {
        app.print_design();
    }
    if do_png {
        app.export_png_dialog();
    }
    if do_svg {
        app.export_svg_dialog();
    }
    if do_notes {
        app.save_production_sheet_dialog();
    }
    if close {
        app.show_print_preview = false;
    }
}

/// Opciones de visualización y unidades (Configuración → Opciones).
fn options_window(ctx: &egui::Context, app: &mut App) {
    let mut close = false;
    egui::Window::new( t("Opciones") )
        .collapsible(false)
        .resizable(false)
        .default_width(340.0)
        .show(ctx, |ui| {
            ui.heading( t("Unidades") );
            let mut units = app.viewer.units;
            egui::ComboBox::from_id_salt("opt_units")
                .width(200.0)
                .selected_text(units.name())
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut units, viewer::Units::Metric, t("Métrico (mm)") );
                    ui.selectable_value(
                        &mut units,
                        viewer::Units::Imperial, t("Imperial (pulgadas)") ,
                    );
                });
            app.viewer.units = units;
            ui.separator();
            ui.heading( t("Bastidor") );
            ui.horizontal(|ui| {
                ui.label( t("Ancho:") );
                ui.add(
                    egui::DragValue::new(&mut app.viewer.hoop.0)
                        .speed(1.0)
                        .range(0.0..=1000.0)
                        .suffix(" mm"),
                );
                ui.label( t("Alto:") );
                ui.add(
                    egui::DragValue::new(&mut app.viewer.hoop.1)
                        .speed(1.0)
                        .range(0.0..=1000.0)
                        .suffix(" mm"),
                );
            });
            ui.checkbox(
                &mut app.viewer.show_hoop, t("Mostrar el límite del bastidor en el lienzo") ,
            );
            if ui.button( t("Ajustar bastidor al diseño") ).clicked() {
                app.auto_hoop();
            }
            ui.separator();
            ui.heading( t("Fondo del lienzo") );
            ui.horizontal(|ui| {
                for (name, c) in [
                    (t("Gris"), Color32::from_rgb(0xE4, 0xE4, 0xE4)),
                    (t("Blanco"), Color32::WHITE),
                    (t("Azulado"), Color32::from_rgb(0xF2, 0xF5, 0xFA)),
                ] {
                    if swatch(ui, c, app.viewer.canvas_bg == c) {
                        app.viewer.canvas_bg = c;
                    }
                    ui.label(name);
                }
            });
            ui.separator();
            ui.heading( t("Visualización") );
            ui.checkbox(&mut app.viewer.show_grid, t("Cuadrícula") );
            ui.checkbox(&mut app.viewer.show_rulers, t("Reglas y guías") );
            ui.checkbox(&mut app.viewer.show_stitches, t("Puntadas") );
            ui.checkbox(&mut app.viewer.trueview, t("TrueView (hilo)") );
            ui.checkbox(&mut app.viewer.dim_background, t("Atenuar fondo") );
            ui.checkbox(&mut app.viewer.snap_grid, t("Ajustar a la cuadrícula") );
            ui.checkbox(&mut app.viewer.show_outlines, t("Contornos de objetos") );
            ui.checkbox(&mut app.viewer.show_jumps, t("Conectores (saltos)") );
            ui.checkbox(&mut app.viewer.show_needle_points, t("Puntos de aguja") );
            ui.checkbox(&mut app.viewer.show_functions, t("Funciones (cambios de color)") );
            ui.add_space(8.0);
            if ui.button( t("Cerrar") ).clicked() {
                close = true;
            }
        });
    if close {
        app.show_options = false;
    }
}

/// Catálogo de bastidores con medidas habituales.
/// Aplica un grupo de barras guardado a la visibilidad actual.
fn apply_toolbar_group(app: &mut App, idx: usize) {
    let Some(g) = app.toolbar_groups.get(idx).cloned() else {
        return;
    };
    app.show_toolbar1 = g.toolbar1;
    app.show_toolbar2 = g.toolbar2;
    app.show_toolbox = g.toolbox;
    app.show_toolbar3 = g.toolbar3;
    app.show_graphics_palette = g.graphics;
    app.show_traditional_palette = g.traditional;
    app.show_props = g.props;
    if g.props {
        app.right_open = true;
    }
    app.message = tf("Grupo de barras: {}", &[&format!("{:}", g.name)]);
}

/// Administración de los grupos de barras de herramientas.
fn groups_window(ctx: &egui::Context, app: &mut App) {
    let mut close = false;
    let mut apply: Option<usize> = None;
    let mut remove: Option<usize> = None;
    let mut save = false;
    egui::Window::new( t("Grupos de barras de herramientas") )
        .collapsible(false)
        .resizable(false)
        .default_width(380.0)
        .show(ctx, |ui| {
            ui.label( t("Un grupo guarda qué barras y dockers están visibles:") );
            for (i, g) in app.toolbar_groups.iter().enumerate() {
                ui.horizontal(|ui| {
                    if ui.button(&g.name).clicked() {
                        apply = Some(i);
                    }
                    if g.builtin {
                        ui.small("incorporado");
                    } else if ui.small_button( t("Eliminar") ).clicked() {
                        remove = Some(i);
                    }
                });
            }
            ui.separator();
            ui.label( t("Guardar la visibilidad actual como grupo nuevo:") );
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut app.group_name)
                        .hint_text(t("Nombre del grupo").to_string())
                        .desired_width(200.0),
                );
                if ui.button( t("Guardar") ).clicked() {
                    save = true;
                }
            });
            ui.separator();
            if ui.button( t("Cerrar") ).clicked() {
                close = true;
            }
        });
    if save {
        let name = app.group_name.trim().to_string();
        if name.is_empty() {
            app.message = t("Escribe un nombre para el grupo").into();
        } else {
            let g = ToolbarGroup {
                name: name.clone(),
                toolbar1: app.show_toolbar1,
                toolbar2: app.show_toolbar2,
                toolbox: app.show_toolbox,
                toolbar3: app.show_toolbar3,
                graphics: app.show_graphics_palette,
                traditional: app.show_traditional_palette,
                props: app.show_props,
                builtin: false,
            };
            app.toolbar_groups.push(g);
            app.group_name.clear();
            app.message = tf("Grupo de barras «{}» guardado", &[&format!("{name:}")]);
        }
    }
    if let Some(i) = apply {
        apply_toolbar_group(app, i);
    }
    if let Some(i) = remove {
        if app
            .toolbar_groups
            .get(i)
            .map(|g| !g.builtin)
            .unwrap_or(false)
        {
            let g = app.toolbar_groups.remove(i);
            app.message = tf("Grupo «{}» eliminado", &[&format!("{:}", g.name)]);
        }
    }
    if close {
        app.show_groups = false;
    }
}

/// Catálogo de motivos de relleno y contorno, con muestras reales y acciones.
fn motifs_window(ctx: &egui::Context, app: &mut App) {
    let mut close = false;
    let mut open = true;
    egui::Window::new( t("Motivos de puntada") )
        .open(&mut open)
        .collapsible(false)
        .default_width(600.0)
        .show(ctx, |ui| {
            ui.label( t("Elige un motivo y aplícalo a la selección o úsalo en objetos nuevos. \
                 Si no hay selección, el botón de aplicar también cambia el valor por defecto.") ,
            );
            for outline in [false, true] {
                let title = if outline { t("Contornos") } else { t("Rellenos") };
                let names = if outline {
                    &design::OUTLINE_PATTERN_NAMES
                } else {
                    &design::FILL_PATTERN_NAMES
                };
                ui.add_space(8.0);
                ui.strong(title);
                // Dos filas de 6 para que la ventana no se estire de más.
                for start in (0..names.len()).step_by(6) {
                    ui.horizontal(|ui| {
                        for i in start..(start + 6).min(names.len()) {
                            ui.vertical(|ui| {
                                let (rect, resp) = ui
                                    .allocate_exact_size(Vec2::new(74.0, 44.0), egui::Sense::click());
                                let sel = if outline {
                                    app.motif_outline_sel == i
                                } else {
                                    app.motif_fill_sel == i
                                };
                                draw_stitch_sample(ui, rect, outline, i, sel);
                                if resp.clicked() {
                                    if outline {
                                        app.motif_outline_sel = i;
                                    } else {
                                        app.motif_fill_sel = i;
                                    }
                                }
                                resp.on_hover_text(t(names[i]));
                                ui.small(t(names[i]));
                            });
                        }
                    });
                }
                ui.horizontal(|ui| {
                    let sel = if outline {
                        app.motif_outline_sel
                    } else {
                        app.motif_fill_sel
                    };
                    if ui.button(tf("Aplicar {} a la selección", &[&format!("{title:}")])).clicked() {
                        if outline {
                            menus::apply_outline_pattern(app, sel);
                        } else {
                            menus::apply_fill_pattern(app, sel);
                        }
                    }
                    if ui.button( t("Usar en objetos nuevos") ).clicked() {
                        if outline {
                            app.edit.new_outline_pattern = sel;
                        } else {
                            app.edit.new_fill_pattern = sel;
                        }
                        app.message = tf("Motivo de {} para objetos nuevos: {}", &[&format!("{:}", if outline { t("contorno") } else { t("relleno") }), &format!("{:}", t(names[sel]))]);
                    }
                });
            }
            ui.add_space(10.0);
            let active_fill = design::FILL_PATTERN_NAMES
                .get(app.edit.new_fill_pattern % 12)
                .copied()
                .unwrap_or("");
            let active_outline = design::OUTLINE_PATTERN_NAMES
                .get(app.edit.new_outline_pattern % 12)
                .copied()
                .unwrap_or("");
            ui.small(tf("Nuevos objetos: relleno «{}», contorno «{}».", &[&format!("{:}", t(active_fill)), &format!("{:}", t(active_outline))]));
            ui.add_space(6.0);
            if ui.button( t("Cerrar") ).clicked() {
                close = true;
            }
        });
    if close || !open {
        app.show_motifs = false;
    }
}

/// Ventana «Rellenar con texto»: usa una imagen como plantilla de contorno y
/// reparte líneas de lettering dentro de la silueta. La imagen no se añade.
fn text_fill_window(ctx: &egui::Context, app: &mut App) {
    let mut open = true;
    let mut pick = false;
    egui::Window::new( t("Rellenar con texto") )
        .open(&mut open)
        .collapsible(false)
        .default_width(420.0)
        .show(ctx, |ui| {
            ui.label( t("Convierte una imagen en plantilla y rellena su silueta con texto.") );
            ui.small(t("La imagen solo se usa para trazar el contorno: no se añade al diseño."));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label( t("Texto:") );
                ui.add(
                    egui::TextEdit::singleline(&mut app.text_fill_text)
                        .desired_width(220.0)
                        .hint_text(t("TEXTO").to_string()),
                );
            });
            ui.horizontal(|ui| {
                ui.label( t("Fuente:") );
                font_combo(ui, "text_fill_font", 140.0, &mut app.edit.new_font);
            });
            ui.horizontal(|ui| {
                ui.label( t("Altura:") );
                ui.add(
                    egui::DragValue::new(&mut app.text_fill_size)
                        .speed(0.2)
                        .range(3.0..=30.0)
                        .suffix(" mm"),
                );
                ui.label( t("Ancho:") );
                ui.add(
                    egui::DragValue::new(&mut app.text_fill_width)
                        .speed(1.0)
                        .range(20.0..=300.0)
                        .suffix(" mm"),
                );
            });
            ui.horizontal(|ui| {
                ui.label( t("Interlínea:") );
                ui.add(
                    egui::DragValue::new(&mut app.text_fill_step)
                        .speed(0.01)
                        .range(1.05..=2.5)
                        .suffix(" ×"),
                );
                ui.checkbox(&mut app.text_fill_repeat, t("Repetir hasta llenar") );
            });
            ui.add_space(8.0);
            if ui.button( t("Elegir imagen...") ).clicked() {
                pick = true;
            }
        });
    app.show_text_fill = open;
    if pick {
        text_fill_from_image(app);
    }
}

/// Traza la imagen elegida y crea las líneas de texto dentro de su silueta.
fn text_fill_from_image(app: &mut App) {
    let Some(path) = rfd::FileDialog::new()
        .add_filter(t("Imágenes (PNG, JPG, WebP)"), &["png", "jpg", "jpeg", "webp"])
        .add_filter(t("Todos los archivos"), &["*"])
        .set_title(t("Rellenar con texto"))
        .pick_file()
    else {
        return;
    };
    let mut opts = app.edit.auto_opts;
    opts.target_w_mm = app.text_fill_width.clamp(10.0, 300.0);
    opts.min_area_mm2 = 1.0;
    opts.keep_holes = true;
    let shapes = match autodigitize::trace_png_with(&path, &opts) {
        Ok(s) => s,
        Err(e) => {
            app.message = e;
            return;
        }
    };
    let shape = match shapes
        .into_iter()
        .max_by(|a, b| contour_area(&a.outer).total_cmp(&contour_area(&b.outer)))
    {
        Some(s) => s,
        None => {
            app.message =
                t("La imagen no tiene formas detectables (usa fondo transparente o blanco)").into();
            return;
        }
    };
    let fill = design::TextFillOptions {
        text: app.text_fill_text.clone(),
        font: app.edit.new_font,
        size: app.text_fill_size,
        line_step: app.text_fill_step,
        density: app.edit.new_density.clamp(0.2, 1.5),
        color: app.edit.color,
        repeat: app.text_fill_repeat,
    };
    let objects = design::text_fill_objects(&shape.outer, &shape.holes, &fill);
    if objects.is_empty() {
        app.message = t("El contorno es demasiado pequeño para la altura de letra elegida").into();
        return;
    }
    app.edit.snapshot();
    let start = app.edit.objects.len();
    let count = objects.len();
    app.edit.objects.extend(objects);
    app.edit.selected = (start..app.edit.objects.len()).collect();
    app.recompile();
    app.show_text_fill = false;
    app.message = tf("Relleno de texto: {} líneas creadas desde la imagen (la imagen no se añade)", &[&format!("{count:}")]);
}

/// Área absoluta de un contorno cerrado (shoelace).
fn contour_area(p: &[(f32, f32)]) -> f32 {
    if p.len() < 3 {
        return 0.0;
    }
    let mut a = 0.0;
    for i in 0..p.len() {
        let q = p[(i + 1) % p.len()];
        a += p[i].0 * q.1 - q.0 * p[i].1;
    }
    a.abs() * 0.5
}

/// Ventana «Letras refinadas»: ajustes en bloque y kerning manual por pares.
fn letters_window(ctx: &egui::Context, app: &mut App) {
    let mut open = true;
    let mut close = false;
    egui::Window::new( t("Letras refinadas") )
        .open(&mut open)
        .collapsible(false)
        .default_width(440.0)
        .show(ctx, |ui| {
            ui.label(tf("Destino: {}", &[&format!("{:}", app.letter_draft.target)]));
            ui.small(t("Los cambios se aplican con los botones de abajo."));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label( t("Fuente:") );
                font_combo(ui, "letras_fuente", 180.0, &mut app.letter_draft.font);
            });
            ui.horizontal(|ui| {
                ui.label( t("Altura:") );
                ui.add(
                    egui::DragValue::new(&mut app.letter_draft.size)
                        .speed(0.2)
                        .range(2.0..=80.0)
                        .suffix(" mm"),
                );
                ui.label( t("Entreletra:") );
                ui.add(
                    egui::DragValue::new(&mut app.letter_draft.spacing)
                        .speed(0.05)
                        .range(-5.0..=10.0)
                        .suffix(" mm"),
                );
            });
            ui.horizontal(|ui| {
                ui.label( t("Línea base:") );
                ui.add(
                    egui::DragValue::new(&mut app.letter_draft.baseline)
                        .speed(0.1)
                        .range(-20.0..=20.0)
                        .suffix(" mm"),
                );
                ui.checkbox(&mut app.letter_draft.satin, t("Letra satén") );
            });
            ui.horizontal(|ui| {
                ui.label( t("Efecto:") );
                let mut fx = app.letter_draft.effect;
                egui::ComboBox::from_id_salt("letras_efecto")
                    .width(160.0)
                    .selected_text(fx.label())
                    .show_ui(ui, |ui| {
                        for e in design::Effect::ALL {
                            ui.selectable_value(&mut fx, e, e.label());
                        }
                    });
                if fx != app.letter_draft.effect {
                    app.letter_draft.effect = fx;
                    app.letter_draft.amount = if fx == design::Effect::None {
                        0.0
                    } else {
                        fx.default_amount()
                    };
                }
                if app.letter_draft.effect != design::Effect::None {
                    ui.add(
                        egui::DragValue::new(&mut app.letter_draft.amount)
                            .speed(0.05)
                            .range(app.letter_draft.effect.amount_range())
                            .suffix(app.letter_draft.effect.amount_suffix()),
                    );
                }
            });
            ui.small(app.letter_draft.effect.hint());
            ui.separator();
            ui.strong( t("Kerning de pares") );
            ui.small(t("Valor negativo acerca las letras; se suma al kerning de la fuente."));
            let mut remove: Option<usize> = None;
            for (j, (a, b, v)) in app.letter_draft.kerning.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.monospace(tf("{}{}", &[&format!("{a:}"), &format!("{b:}")]));
                    ui.add(
                        egui::DragValue::new(v)
                            .speed(0.02)
                            .range(-5.0..=5.0)
                            .suffix(" mm"),
                    );
                    if ui.small_button( t("Quitar") ).clicked() {
                        remove = Some(j);
                    }
                });
            }
            if let Some(j) = remove {
                app.letter_draft.kerning.remove(j);
            }
            if app.letter_draft.kerning.is_empty() {
                ui.small(t("Sin pares manuales."));
            }
            ui.horizontal(|ui| {
                ui.label( t("Par:") );
                ui.add(
                    egui::TextEdit::singleline(&mut app.letter_draft.pair_a)
                        .desired_width(30.0)
                        .hint_text("A"),
                );
                ui.label( t("/") );
                ui.add(
                    egui::TextEdit::singleline(&mut app.letter_draft.pair_b)
                        .desired_width(30.0)
                        .hint_text("V"),
                );
                ui.add(
                    egui::DragValue::new(&mut app.letter_draft.pair_value)
                        .speed(0.02)
                        .range(-5.0..=5.0)
                        .suffix(" mm"),
                );
                if ui.button( t("Añadir par") ).clicked() {
                    let a = app.letter_draft.pair_a.chars().next();
                    let b = app.letter_draft.pair_b.chars().next();
                    match (a, b) {
                        (Some(a), Some(b)) => {
                            if app
                                .letter_draft
                                .kerning
                                .iter()
                                .any(|(x, y, _)| *x == a && *y == b)
                            {
                                app.message = tf("El par «{}{}» ya existe", &[&format!("{a:}"), &format!("{b:}")]);
                            } else {
                                let v = app.letter_draft.pair_value;
                                app.letter_draft.kerning.push((a, b, v));
                                app.letter_draft.pair_a.clear();
                                app.letter_draft.pair_b.clear();
                                app.message = tf("Par «{}{}» añadido ({} mm)", &[&format!("{a:}"), &format!("{b:}"), &format!("{v:+.2}")]);
                            }
                        }
                        _ => {
                            app.message = t("Escribe una letra en cada casilla del par").into();
                        }
                    }
                }
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button( t("Aplicar a la selección") ).clicked() {
                    app.apply_letter_draft();
                }
                if ui.button( t("Usar en objetos nuevos") ).clicked() {
                    app.save_letter_defaults();
                }
                if ui.button( t("Recargar de la selección") ).clicked() {
                    app.load_letter_draft();
                }
            });
            ui.add_space(4.0);
            if ui.button( t("Cerrar") ).clicked() {
                close = true;
            }
        });
    if close || !open {
        app.show_letters = false;
    }
}

/// Ventana «Lentejuelas»: parámetros, creación de formas y fijaciones.
fn sequins_window(ctx: &egui::Context, app: &mut App) {
    let mut open = true;
    let mut close = false;
    egui::Window::new( t("Lentejuelas") )
        .open(&mut open)
        .collapsible(false)
        .default_width(440.0)
        .show(ctx, |ui| {
            ui.label( t("Las lentejuelas se simulan con anillos satén y una fijación central. \
                 Los formatos de archivo no llevan comandos de lentejuela: el diseño se \
                 cose y se exporta como puntadas normales.") ,
            );
            ui.add_space(4.0);
            ui.checkbox(
                &mut app.edit.new_sequin, t("Formas nuevas con lentejuelas") ,
            );
            ui.horizontal(|ui| {
                ui.label( t("Diámetro:") );
                ui.add(
                    egui::DragValue::new(&mut app.edit.new_sequin_diameter)
                        .speed(0.1)
                        .range(1.0..=9.0)
                        .suffix(" mm"),
                );
                ui.label( t("Separación:") );
                ui.add(
                    egui::DragValue::new(&mut app.edit.new_sequin_spacing)
                        .speed(0.05)
                        .range(0.0..=4.0)
                        .suffix(" mm"),
                );
            });
            ui.checkbox(&mut app.edit.new_sequin_tack, t("Fijación central (cruz)") );
            ui.checkbox(
                &mut app.edit.new_sequin_flip, t("Alternar orientación (voltear)") ,
            );
            ui.separator();
            ui.horizontal(|ui| {
                if ui
                    .button(t("Crear forma de lentejuela"))
                    .on_hover_text( t("Activa el círculo: arrastra en el lienzo para crear el área") )
                    .clicked()
                {
                    app.edit.new_sequin = true;
                    menus::set_tool(app, Tool::Circle);
                    app.message =
                        t("Lentejuelas: arrastra en el lienzo para crear el área").into();
                }
                if ui.button( t("Aplicar a la selección") ).clicked() {
                    app.apply_sequins(true);
                }
                if ui.button( t("Quitar de la selección") ).clicked() {
                    app.apply_sequins(false);
                }
            });
            ui.horizontal(|ui| {
                if ui
                    .button(t("Crear fijación"))
                    .on_hover_text( t("Activa la cruz central en las lentejuelas") )
                    .clicked()
                {
                    app.edit.new_sequin_tack = true;
                    app.message = t("Fijación central activada para lentejuelas").into();
                }
                if ui.button( t("Voltear lentejuelas") ).clicked() {
                    app.flip_sequins();
                }
            });
            ui.add_space(6.0);
            if ui.button( t("Cerrar") ).clicked() {
                close = true;
            }
        });
    if close || !open {
        app.show_sequins = false;
    }
}

/// Catálogo de telas automáticas: aplica densidad, base y compensación.
fn fabrics_window(ctx: &egui::Context, app: &mut App) {
    struct Fabric {
        name: &'static str,
        note: &'static str,
        density: f32,
        underlay: bool,
        laydown: bool,
        margin: f32,
        lock_len: f32,
    }
    let fabrics: [Fabric; 6] = [
        Fabric {
            name: t("Algodón / popelín"),
            note: t("Tela estable: satén 0,40 mm, sin base."),
            density: 0.4,
            underlay: false,
            laydown: false,
            margin: 0.2,
            lock_len: 2.5,
        },
        Fabric {
            name: t("Punto / jersey"),
            note: t("Elástica: satén 0,45 mm con underlay para que no se hunda."),
            density: 0.45,
            underlay: true,
            laydown: false,
            margin: 0.3,
            lock_len: 2.5,
        },
        Fabric {
            name: t("Poliéster / deportiva"),
            note: t("Resbaladiza: base ligera y remates más largos."),
            density: 0.5,
            underlay: true,
            laydown: true,
            margin: 0.35,
            lock_len: 3.0,
        },
        Fabric {
            name: t("Felpa / rizo"),
            note: t("Con pelo: puntada de base cruzada y densidad abierta."),
            density: 0.6,
            underlay: true,
            laydown: true,
            margin: 0.5,
            lock_len: 3.5,
        },
        Fabric {
            name: t("Cuero / ante"),
            note: t("Sin base densa; conviene compensar y no perforar de más."),
            density: 0.55,
            underlay: false,
            laydown: false,
            margin: 0.6,
            lock_len: 2.0,
        },
        Fabric {
            name: t("Toalla / bordado 3D"),
            note: t("Máxima base y densidad abierta para que el hilo flote."),
            density: 0.75,
            underlay: true,
            laydown: true,
            margin: 0.7,
            lock_len: 4.0,
        },
    ];
    let mut close = false;
    let mut apply_sel = false;
    let mut apply_new = false;
    egui::Window::new( t("Telas automáticas") )
        .collapsible(false)
        .resizable(false)
        .default_width(400.0)
        .show(ctx, |ui| {
            ui.label( t("Elige la tela; la app ajusta densidad, base y compensación:") );
            for (i, f) in fabrics.iter().enumerate() {
                let selected = app.fabric_idx == i;
                if ui
                    .selectable_label(
                        selected,
                        format!("{}  -  {:.2} mm", t(f.name), f.density),
                    )
                    .clicked()
                {
                    app.fabric_idx = i;
                }
            }
            let f = &fabrics[app.fabric_idx.min(fabrics.len() - 1)];
            ui.separator();
            ui.label(t(f.note));
            ui.horizontal(|ui| {
                ui.label( t("Densidad:") );
                ui.label(tf("{} mm", &[&format!("{:.2}", f.density)]));
                ui.label( t("Compensación:") );
                ui.label(tf("{} mm", &[&format!("{:.2}", f.margin)]));
            });
            ui.label(tf("Underlay: {} · Puntada de base: {} · Remate: {} mm", &[&format!("{:}", if f.underlay { t("sí") } else { t("no") }), &format!("{:}", if f.laydown { t("sí") } else { t("no") }), &format!("{:.1}", f.lock_len)]));
            ui.separator();
            ui.horizontal(|ui| {
                if ui
                    .button(t("Aplicar a la selección"))
                    .on_hover_text( t("Si no hay selección, se aplica a todo el diseño") )
                    .clicked()
                {
                    apply_sel = true;
                }
                if ui
                    .button(t("Usar en objetos nuevos"))
                    .on_hover_text( t("Cambia los valores por defecto de las próximas puntadas") )
                    .clicked()
                {
                    apply_new = true;
                }
            });
            if ui.button( t("Cerrar") ).clicked() {
                close = true;
            }
        });
    let f = &fabrics[app.fabric_idx.min(fabrics.len() - 1)];
    if apply_new {
        app.edit.new_density = f.density;
        app.edit.new_underlay = f.underlay;
        app.edit.new_laydown = f.laydown;
        app.edit.new_margin = f.margin;
        app.edit.new_lock_len = f.lock_len;
        app.message = tf("Tela «{}» aplicada a los objetos nuevos", &[&format!("{:}", t(f.name))]);
    }
    if apply_sel {
        let idxs: Vec<usize> = if app.edit.selected.is_empty() {
            (0..app.edit.objects.len()).collect()
        } else {
            app.edit.selected.clone()
        };
        if idxs.is_empty() {
            app.message = t("No hay objetos a los que aplicar la tela").into();
        } else {
            app.edit.snapshot();
            let mut n = 0;
            for i in idxs {
                if let Some(o) = app.edit.objects.get_mut(i) {
                    if o.locked {
                        continue;
                    }
                    o.density = f.density;
                    o.underlay = f.underlay;
                    o.laydown = f.laydown;
                    o.margin = f.margin;
                    o.lock_len = f.lock_len;
                    n += 1;
                }
            }
            app.recompile();
            app.message = tf("Tela «{}» aplicada a {} objeto(s)", &[&format!("{:}", t(f.name)), &format!("{n:}")]);
        }
    }
    if close {
        app.show_fabrics = false;
    }
}

fn hoops_window(ctx: &egui::Context, app: &mut App) {
    let mut close = false;
    egui::Window::new( t("Mis bastidores") )
        .collapsible(false)
        .resizable(false)
        .default_width(300.0)
        .show(ctx, |ui| {
            ui.label( t("Elige un bastidor para encuadrarlo en el lienzo:") );
            if ui
                .button(t("Elegir automáticamente según el diseño"))
                .on_hover_text( t("Busca el bastidor más pequeño que contiene el bordado") )
                .clicked()
            {
                let mut lo = (f32::MAX, f32::MAX);
                let mut hi = (f32::MIN, f32::MIN);
                for o in &app.edit.objects {
                    if let Some((a, b)) = viewer::object_bbox(o) {
                        lo.0 = lo.0.min(a.0.min(b.0));
                        lo.1 = lo.1.min(a.1.min(b.1));
                        hi.0 = hi.0.max(a.0.max(b.0));
                        hi.1 = hi.1.max(a.1.max(b.1));
                    }
                }
                if hi.0 <= lo.0 || hi.1 <= lo.1 {
                    app.message = t("El diseño está vacío: no hay nada que encuadrar").into();
                } else {
                    let need_w = (hi.0 - lo.0) + 20.0;
                    let need_h = (hi.1 - lo.1) + 20.0;
                    let mut best: Option<(&str, f32, f32)> = None;
                    for (name, w, h) in [
                        (t("Pequeño 100 × 100 mm"), 100.0, 100.0),
                        (t("Mediano 130 × 180 mm"), 130.0, 180.0),
                        (t("Cuadrado 200 × 200 mm"), 200.0, 200.0),
                        (t("Rectangular 260 × 200 mm"), 260.0, 200.0),
                        (t("Grande 300 × 400 mm"), 300.0, 400.0),
                    ] {
                        if need_w <= w && need_h <= h {
                            let area = w * h;
                            if best.map(|(_, bw, bh)| area < bw * bh).unwrap_or(true) {
                                best = Some((name, w, h));
                            }
                        }
                    }
                    if let Some((name, w, h)) = best {
                        app.viewer.hoop = (w, h);
                        app.viewer.fit_hoop();
                        app.message = tf("Bastidor automático: {} (diseño {} × {} mm)", &[&format!("{name:}"), &format!("{:.0}", hi.0 - lo.0), &format!("{:.0}", hi.1 - lo.1)]);
                    } else {
                        app.message =
                            t("El diseño supera el bastidor mayor (300 × 400 mm)").into();
                    }
                }
            }
            for (name, w, h) in [
                (t("Pequeño 100 × 100 mm"), 100.0, 100.0),
                (t("Mediano 130 × 180 mm"), 130.0, 180.0),
                (t("Cuadrado 200 × 200 mm"), 200.0, 200.0),
                (t("Rectangular 260 × 200 mm"), 260.0, 200.0),
                (t("Grande 300 × 400 mm"), 300.0, 400.0),
            ] {
                if ui.button(name).clicked() {
                    app.viewer.hoop = (w, h);
                    app.viewer.fit_hoop();
                    app.message = tf("Bastidor: {} ({} × {} mm)", &[&format!("{:}", name), &format!("{w:.0}"), &format!("{h:.0}")]);
                }
            }
            ui.separator();
            ui.horizontal(|ui| {
                ui.label( t("Personalizado:") );
                ui.add(
                    egui::DragValue::new(&mut app.viewer.hoop.0)
                        .speed(1.0)
                        .range(0.0..=1000.0)
                        .suffix(" mm"),
                );
                ui.label( t("×") );
                ui.add(
                    egui::DragValue::new(&mut app.viewer.hoop.1)
                        .speed(1.0)
                        .range(0.0..=1000.0)
                        .suffix(" mm"),
                );
                if ui.button( t("Aplicar") ).clicked() {
                    app.viewer.fit_hoop();
                }
            });
            ui.add_space(8.0);
            if ui.button( t("Cerrar") ).clicked() {
                close = true;
            }
        });
    if close {
        app.show_hoops = false;
    }
}

/// Dibuja una figura en miniatura dentro de `rect` (mm → píxeles).
fn clip_preview(ui: &egui::Ui, rect: Rect, pts: &[(f32, f32)], col: Color32) {
    if pts.len() < 2 {
        return;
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
    let w = (x1 - x0).max(1e-3);
    let h = (y1 - y0).max(1e-3);
    let s = (rect.width() / w).min(rect.height() / h);
    let c = rect.center();
    let mut line: Vec<Pos2> = pts
        .iter()
        .map(|&(x, y)| {
            Pos2::new(
                c.x + (x - (x0 + x1) * 0.5) * s,
                c.y - (y - (y0 + y1) * 0.5) * s,
            )
        })
        .collect();
    line.push(line[0]);
    ui.painter()
        .add(egui::Shape::line(line, Stroke::new(1.2_f32, col)));
}

/// Lista de artes integrados con vista previa. Devuelve el índice pulsado.
fn clipart_list(ui: &mut egui::Ui, app: &App) -> Option<usize> {
    let cat = clipart::catalog();
    let mut picked = None;
    for (i, clip) in cat.iter().enumerate() {
        let (rect, resp) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 44.0), egui::Sense::click());
        let fill = if resp.hovered() {
            app.hover_bg()
        } else {
            app.card_bg()
        };
        ui.painter().rect_filled(rect, 3.0, fill);
        ui.painter()
            .rect_stroke(rect, 3.0, Stroke::new(1.0_f32, app.chrome_border()));
        let pr = Rect::from_min_size(
            Pos2::new(rect.left() + 4.0, rect.top() + 4.0),
            Vec2::splat(36.0),
        );
        clip_preview(ui, pr, &clip.outline, Color32::from_rgb(0x2E, 0x5C, 0x8A));
        ui.painter().text(
            Pos2::new(pr.right() + 8.0, rect.center().y),
            Align2::LEFT_CENTER,
            t(clip.name),
            FontId::proportional(13.0),
            app.label_fg(),
        );
        if resp.clicked() {
            picked = Some(i);
        }
        resp.on_hover_text( t("Insertar en el centro del bastidor") );
    }
    picked
}

/// Inserta un arte de la biblioteca como objeto de relleno.
fn add_clipart(app: &mut App, idx: usize) {
    let cat = clipart::catalog();
    let Some(clip) = cat.get(idx) else {
        return;
    };
    let mut obj = design::EmbObject::open(
        design::ObjKind::Fill,
        clip.outline.clone(),
        app.edit.color,
    );
    obj.density = app.edit.new_density;
    obj.angle = app.edit.new_angle;
    obj.fill_on = app.edit.new_fill_on;
    obj.outline_on = app.edit.new_outline_on;
    obj.outline_pattern = app.edit.new_outline_pattern;
    obj.fill_pattern = app.edit.new_fill_pattern;
    obj.margin = app.edit.new_margin;
    obj.outline_width = app.edit.new_outline_width;
    app.edit.snapshot();
    app.edit.objects.push(obj);
    app.edit.selected = vec![app.edit.objects.len() - 1];
    app.recompile();
    app.message = tf("Arte insertado: {}", &[&format!("{:}", t(clip.name))]);
}

/// Carta de hilos reales + paleta integrada de puntadas.
fn palette_window(ctx: &egui::Context, app: &mut App) {
    let mut close = false;
    let mut picked: Option<([u8; 3], String)> = None;
    egui::Window::new( t("Carta de hilos") )
        .collapsible(false)
        .resizable(true)
        .default_width(540.0)
        .default_height(560.0)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label( t("Carta:") );
                let names: Vec<&str> = app.charts.iter().map(|c| c.name.as_str()).collect();
                egui::ComboBox::from_id_salt("carta_hilos")
                    .width(180.0)
                    .selected_text(names.get(app.chart_idx).copied().unwrap_or("—"))
                    .show_ui(ui, |ui| {
                        for (i, n) in names.iter().enumerate() {
                            ui.selectable_value(&mut app.chart_idx, i, *n);
                        }
                    });
                ui.label( t("Buscar:") );
                ui.add(
                    egui::TextEdit::singleline(&mut app.thread_query)
                        .desired_width(120.0)
                        .hint_text(t("código o nombre").to_string()),
                );
            });
            ui.small(
                t("Colores de pantalla aproximados. Al elegir un hilo se usa la muestra más \
                 cercana de la paleta de puntadas."),
            );
            ui.separator();
            if let Some(chart) = app.charts.get(app.chart_idx) {
                let q = app.thread_query.clone();
                egui::ScrollArea::vertical()
                    .id_salt(t("carta_hilos_scroll"))
                    .max_height(430.0)
                    .show(ui, |ui| {
                        egui::Grid::new("hilos_grid")
                            .num_columns(3)
                            .spacing([12.0, 3.0])
                            .show(ui, |ui| {
                                for t in chart.threads.iter().filter(|t| threads::matches(t, &q)) {
                                    let c = Color32::from_rgb(t.rgb[0], t.rgb[1], t.rgb[2]);
                                    let (rect, resp) = ui.allocate_exact_size(
                                        Vec2::new(24.0, 18.0),
                                        egui::Sense::click(),
                                    );
                                    ui.painter().rect_filled(rect, 2.0, c);
                                    ui.painter().rect_stroke(
                                        rect,
                                        2.0,
                                        Stroke::new(1.0_f32, CHROME_BORDER),
                                    );
                                    if resp.clicked() {
                                        picked = Some((
                                            t.rgb,
                                            format!("{} {} {}", chart.name, t.code, t.name),
                                        ));
                                    }
                                    ui.label(&t.code);
                                    ui.label(&t.name);
                                    ui.end_row();
                                }
                            });
                    });
            }
            if let Some((rgb, label)) = &picked {
                if let Some(i) = threads::nearest_index(design::DEFAULT_PALETTE, *rgb) {
                    app.edit.color = i;
                    app.message = tf("{} -> hilo {} (aprox.)", &[&format!("{label:}"), &format!("{:}", i + 1)]);
                }
            }
            ui.add_space(6.0);
            ui.label( t("Paleta integrada de puntadas:") );
            ui.horizontal_wrapped(|ui| {
                for (i, c) in design::DEFAULT_PALETTE.iter().enumerate() {
                    let color = Color32::from_rgb(c[0], c[1], c[2]);
                    let btn = egui::Button::new( t("   ") )
                        .fill(color)
                        .min_size(Vec2::new(28.0, 24.0));
                    if ui.add(btn).on_hover_text(tf("Hilo {}", &[&format!("{:}", i + 1)])).clicked() {
                        app.edit.color = i;
                        app.message = tf("Color actual: hilo {}", &[&format!("{:}", i + 1)]);
                    }
                }
            });
            ui.add_space(8.0);
            if ui.button( t("Cerrar") ).clicked() {
                close = true;
            }
        });
    if close {
        app.show_palette = false;
    }
}

/// Pegado del portapapeles con un desplazamiento en milímetros.
fn paste_offset_window(ctx: &egui::Context, app: &mut App) {
    let mut paste = false;
    let mut close = false;
    egui::Window::new( t("Pegar con desplazamiento") )
        .collapsible(false)
        .resizable(false)
        .default_width(260.0)
        .show(ctx, |ui| {
            ui.label( t("Desplazamiento del pegado (mm):") );
            ui.horizontal(|ui| {
                ui.label( t("X:") );
                ui.add(egui::DragValue::new(&mut app.paste_dx).speed(0.5));
                ui.label( t("Y:") );
                ui.add(egui::DragValue::new(&mut app.paste_dy).speed(0.5));
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        !app.edit.clipboard.is_empty(),
                        egui::Button::new( t("Pegar") ),
                    )
                    .clicked()
                {
                    paste = true;
                }
                if ui.button( t("Cancelar") ).clicked() {
                    close = true;
                }
            });
        });
    if paste {
        let (dx, dy) = (app.paste_dx, app.paste_dy);
        if app.edit.paste_with_offset(dx, dy) {
            app.recompile();
            app.message = tf("Pegado con desplazamiento ({}, {}) mm", &[&format!("{dx:.1}"), &format!("{dy:.1}")]);
        } else {
            app.message = t("El portapapeles está vacío").into();
        }
        close = true;
    }
    if close {
        app.show_paste_offset = false;
    }
}

fn transform_window(ctx: &egui::Context, app: &mut App) {
    let mut apply = false;
    let mut close = false;
    egui::Window::new( t("Transformar con valores") )
        .collapsible(false)
        .resizable(false)
        .default_width(280.0)
        .show(ctx, |ui| {
            ui.label( t("Desplazamiento (mm):") );
            ui.horizontal(|ui| {
                ui.label( t("X:") );
                ui.add(egui::DragValue::new(&mut app.xf_dx).speed(0.5));
                ui.label( t("Y:") );
                ui.add(egui::DragValue::new(&mut app.xf_dy).speed(0.5));
            });
            ui.horizontal(|ui| {
                ui.label( t("Giro:") );
                ui.add(
                    egui::DragValue::new(&mut app.xf_rot)
                        .speed(1.0)
                        .range(-360.0..=360.0)
                        .suffix(" °"),
                );
            });
            ui.horizontal(|ui| {
                ui.label( t("Escala:") );
                ui.add(
                    egui::DragValue::new(&mut app.xf_scale)
                        .speed(1.0)
                        .range(1.0..=1000.0)
                        .suffix(" %"),
                );
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button( t("Aplicar") ).clicked() {
                    apply = true;
                }
                if ui.button( t("Cancelar") ).clicked() {
                    close = true;
                }
            });
        });
    if apply {
        apply_numeric_transform(app);
        close = true;
    }
    if close {
        app.show_transform = false;
    }
}

fn apply_numeric_transform(app: &mut App) {
    let Some((min, max)) = selection_bbox(&app.edit) else {
        app.message = t("Selecciona al menos un objeto").into();
        return;
    };
    let cx = (min.0 + max.0) * 0.5;
    let cy = (min.1 + max.1) * 0.5;
    let s = (app.xf_scale / 100.0).max(0.01);
    let rad = app.xf_rot.to_radians();
    let (sin, cos) = rad.sin_cos();
    app.edit.snapshot();
    for i in app.edit.selected.clone() {
        if let Some(o) = app.edit.objects.get_mut(i) {
            if o.locked {
                continue;
            }
            o.map_points(|p| {
                let x = (p.0 - cx) * s;
                let y = (p.1 - cy) * s;
                let rx = x * cos - y * sin;
                let ry = x * sin + y * cos;
                (cx + rx + app.xf_dx, cy + ry + app.xf_dy)
            });
        }
    }
    app.recompile();
    app.message = t("Transformación aplicada").into();
}

/// Densidad de puntada para la selección.
/// Compensación de tracción: expande o encoge el relleno seleccionado.
fn compensation_window(ctx: &egui::Context, app: &mut App) {
    let mut apply = false;
    let mut close = false;
    egui::Window::new( t("Compensación de tracción") )
        .collapsible(false)
        .resizable(false)
        .default_width(300.0)
        .show(ctx, |ui| {
            ui.label( t("Ajusta el borde del relleno para compensar la tracción del hilo:") );
            ui.add(
                egui::DragValue::new(&mut app.comp_value)
                    .speed(0.05)
                    .range(-2.0..=2.0)
                    .suffix(" mm"),
            );
            ui.small(t("Positivo expande la forma; negativo la encoge. Solo afecta a rellenos."));
            ui.label( t("Se aplica a los objetos seleccionados.") );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button( t("Aplicar") ).clicked() {
                    apply = true;
                }
                if ui.button( t("Cerrar") ).clicked() {
                    close = true;
                }
            });
        });
    if apply {
        if app.edit.selected.is_empty() {
            app.message = t("Selecciona al menos un objeto").into();
        } else {
            app.edit.snapshot();
            let comp = app.comp_value;
            let mut n = 0;
            for i in app.edit.selected.clone() {
                if let Some(o) = app.edit.objects.get_mut(i) {
                    if !o.locked && o.kind == design::ObjKind::Fill {
                        o.margin = -comp;
                        n += 1;
                    }
                }
            }
            app.recompile();
            app.message = if n == 0 {
                t("La compensación solo se aplica a objetos de relleno").into()
            } else {
                tf("Compensación {} mm aplicada a {} relleno(s)", &[&format!("{comp:+.2}"), &format!("{n:}")])
            };
        }
    }
    if close {
        app.show_compensation = false;
    }
}

/// Miniatura de la imagen elegida y controles de recorte de fondo.
fn auto_preview_ui(ui: &mut egui::Ui, app: &mut App) {
    let remove = app.auto_remove_bg;
    let tol = app.auto_bg_tolerance;
    if let Some(p) = app.auto_preview.as_mut() {
        let key = (remove, tol, p.rev);
        if p.tex.is_none() || p.tex_key != key {
            let mut rgba = p.preview_image();
            if remove {
                rgba = autodigitize::remove_background(&rgba, tol);
            }
            let (w, h) = rgba.dimensions();
            let ci = egui::ColorImage::from_rgba_unmultiplied(
                [w as usize, h as usize],
                rgba.as_raw(),
            );
            p.tex = Some(ui.ctx().load_texture(
                format!("auto_preview_{}", p.path.display()),
                ci,
                egui::TextureOptions::LINEAR,
            ));
            p.tex_key = key;
        }
    }
    let Some(p) = app.auto_preview.as_ref() else {
        ui.label( t("Elige una imagen para ver su vista previa.") );
        return;
    };
    let Some(tex) = p.tex.as_ref() else {
        return;
    };
    let (pw, ph) = p.preview.dimensions();
    let avail = ui.available_width().clamp(120.0, 320.0);
    let scale = (avail / pw.max(1) as f32)
        .min(200.0 / ph.max(1) as f32)
        .min(2.0);
    let size = Vec2::new(
        (pw as f32 * scale).max(24.0),
        (ph as f32 * scale).max(24.0),
    );
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    // Fondo a cuadros para que se vea la transparencia.
    let cell = 8.0;
    let mut y = rect.top();
    let mut row = 0;
    while y < rect.bottom() {
        let mut x = rect.left();
        let mut col = 0;
        while x < rect.right() {
            let shade = if (row + col) % 2 == 0 {
                Color32::from_gray(0xE8)
            } else {
                Color32::from_gray(0xC6)
            };
            let r = Rect::from_min_max(
                egui::pos2(x, y),
                egui::pos2((x + cell).min(rect.right()), (y + cell).min(rect.bottom())),
            );
            ui.painter().rect_filled(r, 0.0, shade);
            x += cell;
            col += 1;
        }
        y += cell;
        row += 1;
    }
    ui.painter().image(
        tex.id(),
        rect,
        Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        Color32::WHITE,
    );
    let name = p
        .path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
    }
    // Clic sobre la miniatura: borra el manchón de ese color (con la tolerancia
    // marcada), que es justo lo que hace falta para rematar los huecos.
    if response.clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            let fx = ((pos.x - rect.left()) / rect.width()).clamp(0.0, 0.999);
            let fy = ((pos.y - rect.top()) / rect.height()).clamp(0.0, 0.999);
            let cx = (fx * pw as f32) as u32;
            let cy = (fy * ph as f32) as u32;
            if let Some(p) = app.auto_preview.as_mut() {
                p.clicks.push((cx, cy, tol));
                p.rev = p.rev.wrapping_add(1);
            }
        }
    }
    ui.small(tf("Vista previa: {}", &[&format!("{name:}")]));
    ui.checkbox(
        &mut app.auto_remove_bg, t("Quitar fondo (desde los bordes)") ,
    );
    if app.auto_remove_bg {
        ui.add(
            egui::Slider::new(&mut app.auto_bg_tolerance, 0..=96).text(t("Tolerancia de fondo").to_string()),
        );
    }
    ui.small(
        t("Se quita solo el fondo conectado con el borde; los blancos interiores \
         del dibujo se conservan. Pulsa sobre la vista previa para borrar un \
         resto de fondo (se borra toda la zona de ese color conectada al clic)."),
    );
    let n = app.auto_preview.as_ref().map(|p| p.clicks.len()).unwrap_or(0);
    if n > 0 {
        ui.horizontal(|ui| {
            ui.small(tf("Recortes a mano: {}", &[&format!("{n:}")]));
            if ui.small_button( t("Deshacer último") ).clicked() {
                if let Some(p) = app.auto_preview.as_mut() {
                    p.clicks.pop();
                    p.rev = p.rev.wrapping_add(1);
                }
            }
            if ui.small_button( t("Restablecer recortes") ).clicked() {
                if let Some(p) = app.auto_preview.as_mut() {
                    p.clicks.clear();
                    p.rev = p.rev.wrapping_add(1);
                }
            }
        });
    }
}

/// Opciones de diseño inteligente y vectorización de imágenes.
fn autodigitize_window(ctx: &egui::Context, app: &mut App) {
    let mut close = false;
    let mut pick = false;
    let mut trace = false;
    let mut clear = false;
    egui::Window::new( t("Digitalización automática / Diseño inteligente") )
        .collapsible(false)
        .resizable(false)
        .default_width(380.0)
        .show(ctx, |ui| {
            ui.label( t("Imagen de origen:") );
            ui.horizontal(|ui| {
                let name = app
                    .auto_path
                    .as_ref()
                    .and_then(|p| p.file_name())
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| t("(ninguna)").into());
                ui.label(name);
                if ui.button( t("Elegir imagen...") ).clicked() {
                    pick = true;
                }
                if app.auto_path.is_some() && ui.small_button( t("Quitar") ).clicked() {
                    clear = true;
                }
            });
            if app.auto_path.is_some() {
                ui.add_space(4.0);
                auto_preview_ui(ui, app);
            }
            ui.separator();
            ui.label( t("Ajustes de trazado:") );
            egui::Grid::new("auto_grid")
                .num_columns(2)
                .spacing([8.0, 6.0])
                .show(ui, |ui| {
                    ui.label( t("Ancho del diseño:") );
                    ui.add(
                        egui::DragValue::new(&mut app.edit.auto_opts.target_w_mm)
                            .range(10.0..=300.0)
                            .speed(0.5)
                            .suffix(" mm"),
                    );
                    ui.end_row();
                    ui.label( t("Área mínima:") );
                    ui.add(
                        egui::DragValue::new(&mut app.edit.auto_opts.min_area_mm2)
                            .range(0.05..=200.0)
                            .speed(0.05)
                            .suffix(" mm²"),
                    );
                    ui.end_row();
                    ui.label( t("Simplificar:") );
                    ui.add(
                        egui::DragValue::new(&mut app.edit.auto_opts.simplify_mm)
                            .range(0.02..=3.0)
                            .speed(0.01)
                            .suffix(" mm"),
                    );
                    ui.end_row();
                    ui.label( t("Umbral de blanco:") );
                    ui.add(egui::Slider::new(
                        &mut app.edit.auto_opts.white_cutoff,
                        180..=254,
                    ));
                    ui.end_row();
                    ui.label( t("Transparencia mínima:") );
                    ui.add(egui::Slider::new(
                        &mut app.edit.auto_opts.alpha_cutoff,
                        1..=254,
                    ));
                    ui.end_row();
                });
            ui.checkbox(
                &mut app.edit.auto_opts.keep_holes, t("Conservar agujeros interiores") ,
            );
            ui.small(
                t("Cada zona de color se convierte en un relleno con el hilo más \
                 cercano de la paleta. Un blanco alto ignora más fondo."),
            );
            ui.separator();
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(app.auto_path.is_some(), egui::Button::new( t("Trazar como rellenos") ))
                    .clicked()
                {
                    trace = true;
                }
                if ui.button( t("Cerrar") ).clicked() {
                    close = true;
                }
            });
        });
    if pick {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter(t("Imágenes (PNG, JPG, WebP)"), &["png", "jpg", "jpeg", "webp"])
            .add_filter(t("Todos los archivos"), &["*"])
            .set_title(t("Diseño inteligente"))
            .pick_file()
        {
            app.load_auto_preview(path);
        }
    }
    if clear {
        app.auto_path = None;
        app.auto_preview = None;
    }
    if trace {
        app.trace_auto_path();
    }
    if close {
        app.show_autodigitize = false;
    }
}

/// Miniatura de la foto elegida para el foto-bordado.
fn photo_preview_ui(ui: &mut egui::Ui, app: &mut App) {
    if let Some(p) = app.photo_preview.as_mut() {
        if p.tex.is_none() {
            let (w, h) = p.preview.dimensions();
            let ci = egui::ColorImage::from_rgba_unmultiplied(
                [w as usize, h as usize],
                p.preview.as_raw(),
            );
            p.tex = Some(ui.ctx().load_texture(
                format!("photo_preview_{}", p.path.display()),
                ci,
                egui::TextureOptions::LINEAR,
            ));
        }
    }
    let Some(p) = app.photo_preview.as_ref() else {
        ui.label( t("Elige una foto para ver su vista previa.") );
        return;
    };
    let Some(tex) = p.tex.as_ref() else {
        return;
    };
    let (pw, ph) = p.preview.dimensions();
    let avail = ui.available_width().clamp(140.0, 300.0);
    let scale = (avail / pw.max(1) as f32)
        .min(220.0 / ph.max(1) as f32)
        .min(2.0);
    let size = Vec2::new(
        (pw as f32 * scale).max(24.0),
        (ph as f32 * scale).max(24.0),
    );
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    ui.painter().rect_filled(rect, 4.0, Color32::from_gray(0xE8));
    ui.painter().image(
        tex.id(),
        rect,
        Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        Color32::WHITE,
    );
    let name = p
        .path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    ui.small(tf("Foto: {}", &[&format!("{name:}")]));
    if app.photo_shapes > 0 {
        ui.small(tf("Último análisis: {} forma(s)", &[&format!("{:}", app.photo_shapes)]));
    }
}

/// Ventana de foto-bordado: retrato con pocos colores y densidad variable.
fn photo_window(ctx: &egui::Context, app: &mut App) {
    let mut close = false;
    let mut pick = false;
    let mut clear = false;
    let mut analyze = false;
    let mut apply = false;
    egui::Window::new( t("Foto-bordado (retrato)") )
        .collapsible(false)
        .resizable(false)
        .default_width(390.0)
        .show(ctx, |ui| {
            ui.label( t("Foto de origen:") );
            ui.horizontal(|ui| {
                let name = app
                    .photo_path
                    .as_ref()
                    .and_then(|p| p.file_name())
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| t("(ninguna)").into());
                ui.label(name);
                if ui.button( t("Elegir foto…") ).clicked() {
                    pick = true;
                }
                if app.photo_path.is_some() && ui.small_button( t("Quitar") ).clicked() {
                    clear = true;
                }
            });
            if app.photo_path.is_some() {
                ui.add_space(4.0);
                photo_preview_ui(ui, app);
            }
            ui.separator();
            ui.label( t("Colores y tono:") );
            egui::Grid::new("photo_grid")
                .num_columns(2)
                .spacing([8.0, 6.0])
                .show(ui, |ui| {
                    ui.label( t("Colores:") );
                    let text = if app.photo_opts.colors < 2 {
                        t("Escala de grises").to_string()
                    } else {
                        tf("{} colores", &[&format!("{:}", app.photo_opts.colors)])
                    };
                    egui::ComboBox::from_id_salt("photo_colors")
                        .width(150.0)
                        .selected_text(text)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut app.photo_opts.colors,
                                0, t("Escala de grises") ,
                            );
                            for n in 2..=8 {
                                ui.selectable_value(
                                    &mut app.photo_opts.colors,
                                    n,
                                    tf("{} colores", &[&format!("{n:}")]),
                                );
                            }
                        });
                    ui.end_row();
                    ui.label( t("Bandas de luz:") );
                    ui.add(egui::Slider::new(&mut app.photo_opts.bands, 1..=4));
                    ui.end_row();
                    ui.label( t("Densidad en sombras:") );
                    ui.add(
                        egui::DragValue::new(&mut app.photo_opts.dark_spacing)
                            .range(0.25..=1.6)
                            .speed(0.05)
                            .suffix(" mm"),
                    );
                    ui.end_row();
                    ui.label( t("Densidad en luces:") );
                    ui.add(
                        egui::DragValue::new(&mut app.photo_opts.light_spacing)
                            .range(0.25..=1.6)
                            .speed(0.05)
                            .suffix(" mm"),
                    );
                    ui.end_row();
                    ui.label( t("Ángulo del relleno:") );
                    ui.add(
                        egui::DragValue::new(&mut app.photo_opts.angle)
                            .range(-90.0..=90.0)
                            .speed(1.0)
                            .suffix("°"),
                    );
                    ui.end_row();
                    ui.label( t("Ancho del bordado:") );
                    ui.add(
                        egui::DragValue::new(&mut app.photo_opts.target_w_mm)
                            .range(20.0..=250.0)
                            .speed(1.0)
                            .suffix(" mm"),
                    );
                    ui.end_row();
                });
            ui.checkbox(
                &mut app.photo_opts.keep_holes, t("Conservar huecos interiores (ojos, fondo)") ,
            );
            ui.collapsing( t("Ajustes avanzados") , |ui| {
                ui.horizontal(|ui| {
                    ui.label(t("Área mínima:").to_string());
                    ui.add(
                        egui::DragValue::new(&mut app.photo_opts.min_area_mm2)
                            .range(0.05..=20.0)
                            .speed(0.05)
                            .suffix(" mm²"),
                    );
                    ui.label(t("Simplificar:").to_string());
                    ui.add(
                        egui::DragValue::new(&mut app.photo_opts.simplify_mm)
                            .range(0.02..=2.0)
                            .speed(0.01)
                            .suffix(" mm"),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label(t("Máximo de formas:").to_string());
                    ui.add(
                        egui::DragValue::new(&mut app.photo_opts.max_objects)
                            .range(20..=600)
                            .speed(5.0),
                    );
                });
            });
            ui.checkbox(
                &mut app.edit.keep_graphic_objects, t("Conservar los objetos actuales del diseño") ,
            );
            ui.small(
                t("Pocos colores y densidad variable: las zonas oscuras se cosen más \
                 juntas y las claras más separadas, como un retrato bordado."),
            );
            ui.separator();
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(app.photo_path.is_some(), egui::Button::new( t("Analizar") ))
                    .clicked()
                {
                    analyze = true;
                }
                if ui
                    .add_enabled(
                        app.photo_path.is_some(),
                        egui::Button::new( t("Bordar la foto") ),
                    )
                    .clicked()
                {
                    apply = true;
                }
                if ui.button( t("Cerrar") ).clicked() {
                    close = true;
                }
            });
        });
    if pick {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter(t("Fotografías (PNG, JPG, WebP)"), &["png", "jpg", "jpeg", "webp"])
            .add_filter(t("Todos los archivos"), &["*"])
            .set_title(t("Foto-bordado"))
            .pick_file()
        {
            app.load_photo_preview(path);
        }
    }
    if clear {
        app.photo_path = None;
        app.photo_preview = None;
        app.photo_shapes = 0;
    }
    if analyze {
        app.analyze_photo();
    }
    if apply {
        app.apply_photo();
    }
    if close {
        app.show_photo = false;
    }
}

/// Ventana «Orden de puntada»: lista la secuencia real de costura, permite
/// reordenar e invertir el sentido y comprobar los saltos entre objetos.
fn sequence_window(ctx: &egui::Context, app: &mut App) {
    let mut close = false;
    let mut pick = None;
    let mut move_up = false;
    let mut move_down = false;
    let mut to_first = false;
    let mut to_last = false;
    let mut invert = false;
    let mut check = false;
    let mut by_selection = false;
    let mut nearest = false;
    let mut by_color = false;
    egui::Window::new( t("Orden de puntada") )
        .collapsible(false)
        .resizable(true)
        .default_width(440.0)
        .show(ctx, |ui| {
            ui.label( t("La máquina cose la lista de arriba abajo. Cada número del lienzo \
                 marca la entrada del objeto y la flecha, su sentido.") ,
            );
            ui.checkbox(
                &mut app.edit.view_stitch_order, t("Mostrar números, flechas y saltos en el lienzo") ,
            );
            ui.separator();
            let sel = !app.edit.selected.is_empty();
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(sel, egui::Button::new( t("Subir") ))
                    .on_hover_text( t("Cose este objeto antes") )
                    .clicked()
                {
                    move_up = true;
                }
                if ui
                    .add_enabled(sel, egui::Button::new( t("Bajar") ))
                    .on_hover_text( t("Cose este objeto después") )
                    .clicked()
                {
                    move_down = true;
                }
                if ui
                    .add_enabled(sel, egui::Button::new( t("Al inicio") ))
                    .clicked()
                {
                    to_first = true;
                }
                if ui.add_enabled(sel, egui::Button::new( t("Al final") )).clicked() {
                    to_last = true;
                }
                if ui
                    .add_enabled(sel, egui::Button::new( t("Invertir sentido") ))
                    .on_hover_text( t("Empieza por el otro extremo del objeto") )
                    .clicked()
                {
                    invert = true;
                }
            });
            ui.add_space(4.0);
            if app.edit.objects.is_empty() {
                ui.label( t("El diseño está vacío.") );
            } else {
                egui::ScrollArea::vertical()
                    .max_height(300.0)
                    .show(ui, |ui| {
                        for (i, obj) in app.edit.objects.iter().enumerate() {
                            let selected = app.edit.selected.contains(&i);
                            let (start, end) = viewer::object_endpoints(obj);
                            let len = (end.0 - start.0).hypot(end.1 - start.1);
                            ui.horizontal(|ui| {
                                let c = design::DEFAULT_PALETTE
                                    .get(obj.color)
                                    .copied()
                                    .unwrap_or([0, 0, 0]);
                                let (rect, _) = ui.allocate_exact_size(
                                    Vec2::new(12.0, 12.0),
                                    egui::Sense::hover(),
                                );
                                ui.painter().rect_filled(
                                    rect,
                                    2.0,
                                    Color32::from_rgb(c[0], c[1], c[2]),
                                );
                                let label = tf("{}. {} · {} nodo(s)", &[&format!("{:>2}", i + 1), &format!("{:}", obj.label()), &format!("{:}", obj.points.len())]);
                                if ui.selectable_label(selected, label).clicked() {
                                    pick = Some(i);
                                }
                                ui.small(tf("largo {} mm desde ({}, {})", &[&format!("{len:.0}"), &format!("{:.0}", start.0), &format!("{:.0}", start.1)]));
                            });
                        }
                    });
                ui.add_space(6.0);
                let jumps = sequence_jumps(&app.edit.objects);
                let long = jumps.iter().filter(|d| **d > 12.0).count();
                let max = jumps.iter().cloned().fold(0.0_f32, f32::max);
                let empty = app
                    .edit
                    .objects
                    .iter()
                    .filter(|o| o.points.len() < 2)
                    .count();
                ui.label(tf("{} objeto(s) · {} salto(s) > 12 mm · mayor salto: {} mm · {} vacío(s)", &[&format!("{:}", app.edit.objects.len()), &format!("{:}", long), &format!("{:.0}", max), &format!("{:}", empty)]));
                if long > 0 || empty > 0 {
                    ui.colored_label(
                        Color32::from_rgb(0xB4, 0x6A, 0x00),
                        t("Revisa los saltos largos: acercar el objeto anterior o \
                         invertir su sentido suele reducir el recorrido."),
                    );
                } else {
                    ui.colored_label(
                        Color32::from_rgb(0x2E, 0x7D, 0x32),
                        t("La secuencia no tiene saltos largos ni objetos vacíos."),
                    );
                }
            }
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button( t("Comprobar") ).clicked() {
                    check = true;
                }
                if ui
                    .add_enabled(sel, egui::Button::new( t("Por orden de selección") ))
                    .clicked()
                {
                    by_selection = true;
                }
                if ui.button( t("Unión más cercana") ).clicked() {
                    nearest = true;
                }
                if ui.button( t("Por color") ).clicked() {
                    by_color = true;
                }
                if ui.button( t("Cerrar") ).clicked() {
                    close = true;
                }
            });
        });
    if let Some(i) = pick {
        app.edit.selected = vec![i];
    }
    if move_up || move_down {
        if move_selected_order(&mut app.edit, move_up) {
            app.recompile();
            app.message = if move_up {
                t("Objeto adelantado en la secuencia").into()
            } else {
                t("Objeto retrasado en la secuencia").into()
            };
        }
    }
    if to_first || to_last {
        if move_selected_to_edge(&mut app.edit, to_last) {
            app.recompile();
            app.message = if to_last {
                t("Objeto movido al final de la secuencia").into()
            } else {
                t("Objeto movido al inicio de la secuencia").into()
            };
        }
    }
    if invert {
        menus::reverse_selected(app);
        app.message = t("Sentido de costura invertido").into();
    }
    if by_selection {
        menus::sequence_by_selection(app);
    }
    if nearest {
        menus::sequence_nearest(app);
    }
    if by_color {
        menus::sequence_by_color(app);
    }
    if check {
        let jumps = sequence_jumps(&app.edit.objects);
        let long = jumps.iter().filter(|d| **d > 12.0).count();
        let max = jumps.iter().cloned().fold(0.0_f32, f32::max);
        let empty = app
            .edit
            .objects
            .iter()
            .filter(|o| o.points.len() < 2)
            .count();
        app.message = if long == 0 && empty == 0 {
            tf("Secuencia correcta: {} objeto(s), sin saltos > 12 mm (mayor {} mm) y sin objetos vacíos", &[&format!("{:}", app.edit.objects.len()), &format!("{:.0}", max)])
        } else {
            tf("Secuencia a revisar: {} salto(s) > 12 mm (mayor {} mm) y {} objeto(s) vacío(s)", &[&format!("{long:}"), &format!("{max:.0}"), &format!("{empty:}")])
        };
    }
    if close {
        app.show_sequence = false;
    }
}

/// Desfases, contornos múltiples, borde satén y mezcla entre contornos.
fn offsets_window(ctx: &egui::Context, app: &mut App) {
    #[derive(Clone, Copy, PartialEq)]
    enum Action {
        Contours,
        Border,
        Blend,
        None,
    }
    let mut action = Action::None;
    let mut close = false;
    egui::Window::new( t("Desfases y contornos") )
        .collapsible(false)
        .resizable(false)
        .default_width(350.0)
        .show(ctx, |ui| {
            ui.label( t("Distancia entre contornos y ancho del borde:") );
            ui.add(
                egui::DragValue::new(&mut app.edit.offset_dist)
                    .speed(0.1)
                    .range(0.2..=30.0)
                    .suffix(" mm"),
            );
            ui.horizontal(|ui| {
                ui.label( t("Anillos:") );
                ui.add(egui::DragValue::new(&mut app.edit.offset_rings).range(1..=8));
                ui.checkbox(&mut app.edit.offset_inside, t("Hacia dentro") );
            });
            ui.horizontal(|ui| {
                ui.label( t("Pasos de mezcla:") );
                ui.add(egui::DragValue::new(&mut app.edit.blend_steps).range(1..=10));
            });
            ui.small(
                t("En el lienzo: clic con Desfase, Contorno, Abierto o Borde. \
                 Los contornos abiertos se desfasan por ambos lados."),
            );
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button( t("Contornos a la selección") ).clicked() {
                    action = Action::Contours;
                }
                if ui.button( t("Borde satén") ).clicked() {
                    action = Action::Border;
                }
            });
            ui.horizontal(|ui| {
                let can = app.edit.selected.len() >= 2;
                if ui
                    .add_enabled(can, egui::Button::new( t("Mezclar seleccionados") ))
                    .on_hover_text( t("Crea las formas intermedias entre los dos primeros contornos cerrados") ,
                    )
                    .clicked()
                {
                    action = Action::Blend;
                }
                if ui.button( t("Cerrar") ).clicked() {
                    close = true;
                }
            });
        });
    match action {
        Action::Contours | Action::Border => {
            let selected = app.edit.selected.clone();
            if selected.is_empty() {
                app.message = t("Selecciona al menos un objeto para desfasar").into();
            } else {
                let d = app.edit.offset_dist.clamp(0.2, 30.0);
                let rings = app.edit.offset_rings.clamp(1, 8);
                let inside = app.edit.offset_inside;
                let border = action == Action::Border;
                let mut created = Vec::new();
                for i in selected {
                    let Some(o) = app.edit.objects.get(i) else {
                        continue;
                    };
                    if o.locked || o.kind == design::ObjKind::Lettering {
                        continue;
                    }
                    let objs: Vec<design::EmbObject> = if border {
                        design::border_object(o, d).into_iter().collect()
                    } else {
                        design::offset_objects(o, d, rings, inside, !design::is_closed_contour(o))
                    };
                    created.extend(objs);
                }
                if created.is_empty() {
                    app.message = t("No hay contornos que desfasar en la selección").into();
                } else {
                    app.edit.snapshot();
                    let first = app.edit.objects.len();
                    let n = created.len();
                    app.edit.objects.extend(created);
                    app.edit.selected = (first..first + n).collect();
                    app.recompile();
                    app.message = if border {
                        tf("Borde satén de {} mm creado en {} contorno(s)", &[&format!("{d:.1}"), &format!("{n:}")])
                    } else {
                        tf("{} contorno(s) de desfase creados", &[&format!("{n:}")])
                    };
                }
            }
        }
        Action::Blend => menus::blend_selected(app),
        Action::None => {}
    }
    if close {
        app.show_offsets = false;
    }
}

/// Remate automático de inicio y fin de cada objeto.
fn lock_window(ctx: &egui::Context, app: &mut App) {
    let mut apply = false;
    let mut close = false;
    egui::Window::new( t("Inicio y fin automáticos") )
        .collapsible(false)
        .resizable(false)
        .default_width(300.0)
        .show(ctx, |ui| {
            ui.checkbox(
                &mut app.edit.new_auto_lock, t("Remate al inicio y al final") ,
            );
            ui.horizontal(|ui| {
                ui.label( t("Longitud:") );
                ui.add(
                    egui::DragValue::new(&mut app.edit.new_lock_len)
                        .speed(0.05)
                        .range(0.2..=2.0)
                        .suffix(" mm"),
                );
            });
            ui.small(
                t("Añade puntadas en cruz que anclan el hilo antes y después de la \
                 puntada principal. Se aplica a los objetos seleccionados."),
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button( t("Aplicar") ).clicked() {
                    apply = true;
                }
                if ui.button( t("Cerrar") ).clicked() {
                    close = true;
                }
            });
        });
    if apply {
        let on = app.edit.new_auto_lock;
        let len = app.edit.new_lock_len;
        if app.edit.selected.is_empty() {
            app.message = if on {
                tf("Remate activado para objetos nuevos ({} mm)", &[&format!("{len:.2}")])
            } else {
                t("Remate desactivado para objetos nuevos").into()
            };
        } else {
            app.edit.snapshot();
            for i in app.edit.selected.clone() {
                if let Some(o) = app.edit.objects.get_mut(i) {
                    if !o.locked {
                        o.auto_lock = on;
                        o.lock_len = len;
                    }
                }
            }
            app.recompile();
            app.message = if on {
                tf("Remate de {} mm aplicado a la selección", &[&format!("{len:.2}")])
            } else {
                t("Remate desactivado en la selección").into()
            };
        }
    }
    if close {
        app.show_lock = false;
    }
}

/// Confirmación al cerrar el documento activo o todos ellos.
fn close_document_window(ctx: &egui::Context, app: &mut App) {
    let all = app.pending_close_all;
    let name = if all {
        tf("{} documento(s)", &[&format!("{:}", app.doc_count())])
    } else {
        app.tab_name(app.pending_close.unwrap_or(app.active_doc))
    };
    let mut save = false;
    let mut discard = false;
    let mut cancel = false;
    egui::Window::new(if all {
        t("Cerrar todos los documentos")
    } else {
        t("Cerrar documento")
    })
    .collapsible(false)
    .resizable(false)
    .default_width(330.0)
    .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
    .show(ctx, |ui| {
        ui.label(if all {
            t("Hay cambios sin guardar en los documentos abiertos.").to_string()
        } else {
            tf("«{}» tiene cambios sin guardar.", &[&format!("{name:}")])
        });
        ui.small(if all {
            t("Se cerrarán todos los documentos abiertos.")
        } else {
            t("Guarda antes de cerrar para no perder los cambios.")
        });
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if !all && ui.button( t("Guardar y cerrar") ).clicked() {
                save = true;
            }
            if ui
                .button(if all { t("Descartar todo") } else { t("Descartar") })
                .clicked()
            {
                discard = true;
            }
            if ui.button( t("Cancelar") ).clicked() {
                cancel = true;
            }
        });
    });
    if save {
        let idx = app.pending_close.unwrap_or(app.active_doc);
        if idx != app.active_doc {
            app.switch_doc(idx);
        }
        if app.save_document() {
            let active = app.active_doc;
            app.pending_close = None;
            app.close_doc(active);
        }
    }
    if discard {
        if all {
            app.pending_close_all = false;
            app.close_all_docs();
        } else if let Some(i) = app.pending_close.take() {
            app.close_doc(i);
        }
    }
    if cancel {
        app.pending_close = None;
        app.pending_close_all = false;
    }
}

fn density_window(ctx: &egui::Context, app: &mut App) {
    let mut apply = false;
    let mut close = false;
    egui::Window::new( t("Densidad de puntada") )
        .collapsible(false)
        .resizable(false)
        .default_width(260.0)
        .show(ctx, |ui| {
            ui.label( t("Separación entre pasadas:") );
            ui.add(
                egui::DragValue::new(&mut app.edit.new_density)
                    .speed(0.05)
                    .range(0.2..=10.0)
                    .suffix(" mm"),
            );
            ui.label( t("Se aplica a los objetos seleccionados.") );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button( t("Aplicar") ).clicked() {
                    apply = true;
                }
                if ui.button( t("Cerrar") ).clicked() {
                    close = true;
                }
            });
        });
    if apply {
        if app.edit.selected.is_empty() {
            app.message = t("Selecciona al menos un objeto").into();
        } else {
            app.edit.snapshot();
            let density = app.edit.new_density;
            for i in app.edit.selected.clone() {
                if let Some(o) = app.edit.objects.get_mut(i) {
                    if !o.locked {
                        o.density = density;
                    }
                }
            }
            app.recompile();
            app.message = tf("Densidad aplicada: {} mm", &[&format!("{density:.2}")]);
        }
    }
    if close {
        app.show_density = false;
    }
}

/// Ángulo de relleno personalizado.
fn angle_window(ctx: &egui::Context, app: &mut App) {
    let mut apply = false;
    let mut close = false;
    egui::Window::new( t("Ángulo de puntada") )
        .collapsible(false)
        .resizable(false)
        .default_width(240.0)
        .show(ctx, |ui| {
            ui.add(
                egui::DragValue::new(&mut app.edit.new_angle)
                    .speed(1.0)
                    .range(0.0..=180.0)
                    .suffix(" °"),
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button( t("Aplicar") ).clicked() {
                    apply = true;
                }
                if ui.button( t("Cerrar") ).clicked() {
                    close = true;
                }
            });
        });
    if apply {
        if app.edit.selected.is_empty() {
            app.message = t("Selecciona al menos un objeto").into();
        } else {
            app.edit.snapshot();
            let angle = app.edit.new_angle;
            for i in app.edit.selected.clone() {
                if let Some(o) = app.edit.objects.get_mut(i) {
                    if !o.locked {
                        o.angle = angle;
                    }
                }
            }
            app.recompile();
            app.message = tf("Ángulo aplicado: {}°", &[&format!("{angle:.0}")]);
        }
    }
    if close {
        app.show_angle = false;
    }
}

/// Administrador de alfabetos incrustados para Lettering.
fn fonts_window(ctx: &egui::Context, app: &mut App) {
    let mut close = false;
    let mut apply = false;
    egui::Window::new( t("Administrar alfabetos") )
        .collapsible(false)
        .resizable(false)
        .default_width(320.0)
        .show(ctx, |ui| {
            ui.label( t("Fuente para los nuevos textos:") );
            font_combo(ui, "alfabetos_fuente", 220.0, &mut app.edit.new_font);
            if app.edit.new_font >= 3 {
                ui.small(t("Tipografía del sistema: se convierte a puntadas al compilar."));
            }
            ui.add_space(6.0);
            if ui
                .add_enabled(
                    !app.edit.selected.is_empty(),
                    egui::Button::new( t("Aplicar fuente a los textos seleccionados") ),
                )
                .clicked()
            {
                apply = true;
            }
            ui.add_space(6.0);
            if ui.button( t("Cerrar") ).clicked() {
                close = true;
            }
        });
    if apply {
        let font = app.edit.new_font;
        let mut n = 0;
        app.edit.snapshot();
        for i in app.edit.selected.clone() {
            if let Some(o) = app.edit.objects.get_mut(i) {
                if o.kind == design::ObjKind::Lettering && !o.locked {
                    o.font = font;
                    n += 1;
                }
            }
        }
        if n > 0 {
            app.recompile();
            app.message = tf("Fuente {} aplicada a {} texto(s)", &[&format!("{:}", design::font_name(font)), &format!("{n:}")]);
        } else {
            app.message = t("La selección no contiene textos").into();
        }
    }
    if close {
        app.show_fonts = false;
    }
}

/// Repeticiones en cuadrícula de la selección.
fn repeat_window(ctx: &egui::Context, app: &mut App) {
    let mut close = false;
    let mut apply = false;
    egui::Window::new( t("Repeticiones") )
        .collapsible(false)
        .resizable(false)
        .default_width(300.0)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label( t("Filas:") );
                ui.add(egui::DragValue::new(&mut app.viewer.repeat_rows).range(1..=20));
                ui.label( t("Columnas:") );
                ui.add(egui::DragValue::new(&mut app.viewer.repeat_cols).range(1..=20));
            });
            ui.horizontal(|ui| {
                ui.label( t("Paso X:") );
                ui.add(egui::DragValue::new(&mut app.viewer.repeat_dx).speed(0.5).suffix(" mm"));
                ui.label( t("Paso Y:") );
                ui.add(egui::DragValue::new(&mut app.viewer.repeat_dy).speed(0.5).suffix(" mm"));
            });
            ui.checkbox(&mut app.viewer.show_repeats, t("Mostrar copias fantasma en el lienzo") );
            ui.label( t("Se repite la selección; si no hay selección, todo el diseño.") );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button( t("Aplicar") ).clicked() {
                    apply = true;
                }
                if ui.button( t("Cerrar") ).clicked() {
                    close = true;
                }
            });
        });
    if apply {
        let base: Vec<design::EmbObject> = if app.edit.selected.is_empty() {
            app.edit.objects.clone()
        } else {
            app.edit
                .selected
                .iter()
                .filter_map(|&i| app.edit.objects.get(i).cloned())
                .collect()
        };
        if base.is_empty() {
            app.message = t("No hay objetos que repetir").into();
        } else {
            let (rows, cols) = (
                app.viewer.repeat_rows.max(1),
                app.viewer.repeat_cols.max(1),
            );
            let (dx, dy) = (app.viewer.repeat_dx, app.viewer.repeat_dy);
            app.edit.snapshot();
            let start = app.edit.objects.len();
            let mut added = 0;
            for r in 0..rows {
                for c in 0..cols {
                    if r == 0 && c == 0 {
                        continue;
                    }
                    for o in &base {
                        let mut copy = o.clone();
                        copy.translate(c as f32 * dx, r as f32 * dy);
                        copy.group = 0;
                        app.edit.objects.push(copy);
                        added += 1;
                    }
                }
            }
            app.edit.selected = (start..start + added).collect();
            app.recompile();
            app.message = tf("{} copia(s) creadas en {}×{}", &[&format!("{added:}"), &format!("{rows:}"), &format!("{cols:}")]);
        }
        close = true;
    }
    if close {
        app.show_repeat = false;
    }
}

/// Diálogo del monograma: iniciales, marco y borde. Se abre al hacer clic en
/// el lienzo con la herramienta Monograma.
fn monogram_window(ctx: &egui::Context, app: &mut App) {
    let Some(at) = app.edit.monogram_at else {
        return;
    };
    let mut create = false;
    let mut close = false;
    egui::Window::new( t("Monograma") )
        .collapsible(false)
        .resizable(false)
        .default_width(320.0)
        .show(ctx, |ui| {
            ui.label( t("Iniciales (1 a 3 letras):") );
            ui.add(
                egui::TextEdit::singleline(&mut app.monogram_text)
                    .desired_width(90.0)
                    .hint_text("A"),
            );
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label( t("Marco:") );
                egui::ComboBox::from_id_salt("mono_dialogo_marco")
                    .width(120.0)
                    .selected_text(
                        t(design::MONOGRAM_FRAME_NAMES
                            [app.edit.new_mono_frame % design::MONOGRAM_FRAME_NAMES.len()]),
                    )
                    .show_ui(ui, |ui| {
                        for (i, name) in design::MONOGRAM_FRAME_NAMES.iter().enumerate() {
                            ui.selectable_value(&mut app.edit.new_mono_frame, i, t(*name));
                        }
                    });
                ui.label( t("Borde:") );
                ui.add(
                    egui::DragValue::new(&mut app.edit.new_mono_border)
                        .speed(0.1)
                        .range(0.4..=6.0)
                        .suffix(" mm"),
                );
            });
            ui.horizontal(|ui| {
                ui.label( t("Altura:") );
                ui.add(
                    egui::DragValue::new(&mut app.edit.new_size)
                        .speed(0.5)
                        .range(5.0..=60.0)
                        .suffix(" mm"),
                );
                ui.label( t("Fuente:") );
                font_combo(ui, "mono_dialogo_fuente", 130.0, &mut app.edit.new_font);
            });
            ui.horizontal(|ui| {
                ui.checkbox(&mut app.edit.new_letter_satin, t("Letras satén") );
                if app.edit.new_letter_satin {
                    ui.label( t("Ancho:") );
                    ui.add(
                        egui::DragValue::new(&mut app.edit.new_width)
                            .speed(0.2)
                            .range(0.5..=12.0)
                            .suffix(" mm"),
                    );
                }
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button( t("Bordar") ).clicked() && !app.monogram_text.trim().is_empty() {
                    create = true;
                }
                if ui.button( t("Cancelar") ).clicked() {
                    close = true;
                }
            });
        });
    if create {
        let mut objs = design::monogram_objects(
            at,
            &app.monogram_text,
            app.edit.new_size,
            app.edit.new_font,
            app.edit.new_mono_frame,
            app.edit.new_mono_border,
            app.edit.color,
        );
        if let Some(letras) = objs
            .iter_mut()
            .rev()
            .find(|o| o.kind == design::ObjKind::Lettering)
        {
            letras.letter_satin = app.edit.new_letter_satin;
            letras.effect = app.edit.new_effect;
            letras.effect_amount = app.edit.new_effect_amount;
            letras.width = app.edit.new_width;
            letras.letter_spacing = app.edit.new_letter_spacing;
            letras.baseline = app.edit.new_baseline;
        }
        if objs.is_empty() {
            app.edit.monogram_at = None;
            return;
        }
        app.edit.snapshot();
        let gid = design::next_group_id(&app.edit.objects);
        let start = app.edit.objects.len();
        for o in &mut objs {
            o.group = gid;
        }
        let n = objs.len();
        app.edit.objects.extend(objs);
        app.edit.selected = (start..start + n).collect();
        app.edit.monogram_at = None;
        app.recompile();
        app.message = tf("Monograma colocado ({} objeto(s), grupo {})", &[&format!("{n:}"), &format!("{gid:}")]);
    } else if close {
        app.edit.monogram_at = None;
    }
}

/// Diálogo de nombres de equipo: una línea por nombre, en cuadrícula.
fn team_names_window(ctx: &egui::Context, app: &mut App) {
    let Some(at) = app.edit.team_at else {
        return;
    };
    let mut create = false;
    let mut close = false;
    egui::Window::new( t("Nombres de equipo") )
        .collapsible(false)
        .resizable(true)
        .default_width(340.0)
        .show(ctx, |ui| {
            ui.label( t("Nombres (uno por línea):") );
            ui.add(
                egui::TextEdit::multiline(&mut app.team_names)
                    .desired_width(250.0)
                    .desired_rows(5),
            );
            ui.horizontal(|ui| {
                ui.label( t("Columnas:") );
                ui.add(egui::DragValue::new(&mut app.edit.new_team_cols).range(1..=6));
                ui.label( t("Altura:") );
                ui.add(
                    egui::DragValue::new(&mut app.edit.new_size)
                        .speed(0.5)
                        .range(3.0..=40.0)
                        .suffix(" mm"),
                );
            });
            ui.horizontal(|ui| {
                ui.label( t("Paso filas:") );
                ui.add(
                    egui::DragValue::new(&mut app.edit.new_team_row_gap)
                        .speed(0.5)
                        .range(0.0..=30.0)
                        .suffix(" mm"),
                );
                ui.label( t("Paso cols:") );
                ui.add(
                    egui::DragValue::new(&mut app.edit.new_team_col_gap)
                        .speed(0.5)
                        .range(0.0..=40.0)
                        .suffix(" mm"),
                );
            });
            ui.horizontal(|ui| {
                ui.label( t("Fuente:") );
                font_combo(ui, t("equipos_dialogo_fuente"), 130.0, &mut app.edit.new_font);
                ui.checkbox(&mut app.edit.new_letter_satin, t("Letras satén") );
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button( t("Crear equipo") ).clicked() && !app.team_names.trim().is_empty() {
                    create = true;
                }
                if ui.button( t("Cancelar") ).clicked() {
                    close = true;
                }
            });
        });
    if create {
        let mut objs = design::team_name_objects(
            at,
            &app.team_names,
            app.edit.new_team_cols,
            app.edit.new_size,
            app.edit.new_font,
            app.edit.new_team_row_gap,
            app.edit.new_team_col_gap,
            app.edit.color,
        );
        if objs.is_empty() {
            app.edit.team_at = None;
            return;
        }
        app.edit.snapshot();
        let gid = design::next_group_id(&app.edit.objects);
        let start = app.edit.objects.len();
        for o in &mut objs {
            o.group = gid;
            o.letter_satin = app.edit.new_letter_satin;
            o.effect = app.edit.new_effect;
            o.effect_amount = app.edit.new_effect_amount;
            o.width = app.edit.new_width;
        }
        let n = objs.len();
        app.edit.objects.extend(objs);
        app.edit.selected = (start..start + n).collect();
        app.edit.team_at = None;
        app.recompile();
        app.message = tf("Equipo colocado: {} nombre(s), grupo {}", &[&format!("{n:}"), &format!("{gid:}")]);
    } else if close {
        app.edit.team_at = None;
    }
}

/// Administrador de estilos: guarda y aplica conjuntos de propiedades.
fn styles_window(ctx: &egui::Context, app: &mut App) {    let mut close = false;
    let mut save = false;
    let mut apply: Option<usize> = None;
    let mut remove: Option<usize> = None;
    egui::Window::new( t("Administrar estilos") )
        .collapsible(false)
        .resizable(false)
        .default_width(340.0)
        .show(ctx, |ui| {
            if ui
                .add_enabled(
                    !app.edit.selected.is_empty(),
                    egui::Button::new( t("Guardar propiedades de la selección") ),
                )
                .clicked()
            {
                save = true;
            }
            ui.separator();
            if app.saved_styles.is_empty() {
                ui.label( t("Todavía no hay estilos guardados.") );
            }
            for (i, (name, _style)) in app.saved_styles.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(name);
                    if ui.small_button( t("Aplicar") ).clicked() {
                        apply = Some(i);
                    }
                    if ui.small_button( t("Eliminar") ).clicked() {
                        remove = Some(i);
                    }
                });
            }
            ui.add_space(8.0);
            if ui.button( t("Cerrar") ).clicked() {
                close = true;
            }
        });
    if save {
        let style = app
            .edit
            .selected
            .first()
            .and_then(|&i| app.edit.objects.get(i))
            .map(ObjStyle::from_object);
        if let Some(style) = style {
            let name = tf("Estilo {}", &[&format!("{:}", app.saved_styles.len() + 1)]);
            app.saved_styles.push((name.clone(), style));
            app.message = tf("{} guardado", &[&format!("{name:}")]);
        }
    }
    if let Some(i) = apply {
        if let Some((name, style)) = app.saved_styles.get(i).cloned() {
            app.apply_style(style);
            app.message = tf("Estilo aplicado: {}", &[&format!("{name:}")]);
        }
    }
    if let Some(i) = remove {
        if i < app.saved_styles.len() {
            app.saved_styles.remove(i);
        }
    }
    if close {
        app.show_styles = false;
    }
}

/// Reproductor de puntadas: avanza por la secuencia real del diseño.
/// Ventana «Dividir en varios bastidores».
fn split_window(ctx: &egui::Context, app: &mut App) {
    let mut open = app.show_split;
    egui::Window::new( t("Dividir en varios bastidores") )
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_width(420.0)
        .show(ctx, |ui| {
            ui.label( t("Parte el diseño en piezas que quepan en el bastidor, con un \
                 margen de solape para alinear la costura.") ,
            );
            ui.horizontal(|ui| {
                ui.label( t("Bastidor:") );
                ui.add(
                    egui::DragValue::new(&mut app.split_hoop.0)
                        .range(20.0..=500.0)
                        .speed(1.0)
                        .suffix(" mm"),
                );
                ui.label( t("×") );
                ui.add(
                    egui::DragValue::new(&mut app.split_hoop.1)
                        .range(20.0..=500.0)
                        .speed(1.0)
                        .suffix(" mm"),
                );
                if ui.small_button( t("Usar el del lienzo") ).clicked() {
                    app.split_hoop = app.viewer.hoop;
                }
            });
            ui.add(
                egui::Slider::new(&mut app.split_overlap, 0.0..=50.0)
                    .text(t("Solape entre piezas").to_string())
                    .suffix(" mm"),
            );
            ui.horizontal(|ui| {
                ui.label( t("Nombres:") );
                ui.add(
                    egui::TextEdit::singleline(&mut app.split_pattern)
                        .desired_width(180.0),
                );
                ui.small(t("({nombre} {fila} {col} {n} {fecha})"));
            });
            ui.horizontal(|ui| {
                if ui.button( t("Calcular piezas") ).clicked() {
                    app.compute_split_pieces();
                }
                if ui
                    .add_enabled(
                        !app.split_pieces.is_empty(),
                        egui::Button::new( t("Crear pestañas") ),
                    )
                    .clicked()
                {
                    app.create_split_documents();
                }
                if ui
                    .add_enabled(
                        !app.split_pieces.is_empty(),
                        egui::Button::new( t("Exportar piezas...") ),
                    )
                    .clicked()
                {
                    app.export_split_pieces();
                }
            });
            ui.separator();
            if let Some(cells) = app.split_cells {
                ui.label(tf("{} pieza(s): {} columna(s) × {} fila(s)", &[&format!("{:}", app.split_pieces.len()), &format!("{:}", cells.cols), &format!("{:}", cells.rows)]));
            } else {
                ui.label( t("Pulsa «Calcular piezas» para ver la división.") );
            }
            // Miniaturas de la rejilla.
            let (rect, _) = ui.allocate_exact_size(
                egui::vec2(ui.available_width().max(200.0), 170.0),
                egui::Sense::hover(),
            );
            ui.painter()
                .rect_filled(rect, 4.0, Color32::from_rgb(0x18, 0x1C, 0x21));
            if let Some(cells) = app.split_cells {
                let bounds = app
                    .edit
                    .objects
                    .iter()
                    .flat_map(|o| o.points.iter())
                    .fold(
                        (f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY),
                        |(a, b, c, d), p| {
                            (a.min(p.0), b.min(p.1), c.max(p.0), d.max(p.1))
                        },
                    );
                let total_w = cells.cols as f32 * app.split_hoop.0
                    - app.split_overlap * (cells.cols.saturating_sub(1)) as f32;
                let total_h = cells.rows as f32 * app.split_hoop.1
                    - app.split_overlap * (cells.rows.saturating_sub(1)) as f32;
                let s = (rect.width() / total_w.max(1.0))
                    .min(rect.height() / total_h.max(1.0))
                    * 0.92;
                let ox = rect.center().x - total_w * s * 0.5;
                let oy = rect.center().y - total_h * s * 0.5;
                for row in 0..cells.rows {
                    for col in 0..cells.cols {
                        let x = ox + col as f32 * cells.step.0 * s;
                        let y = oy
                            + (total_h - (row as f32 * cells.step.1 + app.split_hoop.1)) * s;
                        let r = Rect::from_min_size(
                            egui::pos2(x, y),
                            egui::vec2(app.split_hoop.0 * s, app.split_hoop.1 * s),
                        );
                        ui.painter().rect_stroke(
                            r,
                            2.0,
                            Stroke::new(1.5_f32, Color32::from_rgb(0x6E, 0x93, 0xBE)),
                        );
                        ui.painter().text(
                            r.left_top() + egui::vec2(5.0, 5.0),
                            egui::Align2::LEFT_TOP,
                            format!("{}-{}", row + 1, col + 1),
                            egui::FontId::proportional(11.0),
                            Color32::from_gray(0xB0),
                        );
                    }
                }
                // Contorno del diseño dentro de la rejilla.
                if bounds.0.is_finite() {
                    let pts = [
                        egui::pos2(
                            ox + (bounds.0 - cells.start.0) * s,
                            oy + total_h * s - (bounds.1 - cells.start.1) * s,
                        ),
                        egui::pos2(
                            ox + (bounds.2 - cells.start.0) * s,
                            oy + total_h * s - (bounds.1 - cells.start.1) * s,
                        ),
                        egui::pos2(
                            ox + (bounds.2 - cells.start.0) * s,
                            oy + total_h * s - (bounds.3 - cells.start.1) * s,
                        ),
                        egui::pos2(
                            ox + (bounds.0 - cells.start.0) * s,
                            oy + total_h * s - (bounds.3 - cells.start.1) * s,
                        ),
                    ];
                    ui.painter().add(egui::Shape::convex_polygon(
                        pts.to_vec(),
                        Color32::from_rgba_unmultiplied(0x6E, 0x93, 0xBE, 30),
                        Stroke::new(1.0_f32, Color32::from_rgb(0x9A, 0xB8, 0xD8)),
                    ));
                }
            }
            for p in &app.split_pieces {
                for note in &p.notes {
                    ui.small(format!("{}: {note}", p.label()));
                }
            }
        });
    app.show_split = open;
}

/// Ventana «Conversión por lotes».
fn batch_window(ctx: &egui::Context, app: &mut App) {
    let mut open = app.show_batch;
    egui::Window::new( t("Conversión por lotes") )
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_width(480.0)
        .show(ctx, |ui| {
            ui.label( t("Convierte muchos archivos de una vez, con nombres automáticos y \
                 división opcional por bastidor.") ,
            );
            ui.horizontal(|ui| {
                if ui.button( t("Añadir archivos...") ).clicked() {
                    if let Some(files) = rfd::FileDialog::new()
                        .add_filter(
                            t("Bordados"),
                            &[
                                "dst", "exp", "pes", "pec", "jef", "vp3", "xxx", "hus", "sew",
                                "pcs", "u01", "shv", "jpx",
                            ],
                        )
                        .pick_files()
                    {
                        for f in files {
                            if !app.batch_inputs.contains(&f) {
                                app.batch_inputs.push(f);
                            }
                        }
                    }
                }
                if ui.button( t("Añadir carpeta...") ).clicked() {
                    if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                        if let Ok(rd) = std::fs::read_dir(&dir) {
                            let mut found: Vec<std::path::PathBuf> = rd
                                .filter_map(|e| e.ok().map(|e| e.path()))
                                .filter(|p| {
                                    p.extension()
                                        .map(|e| {
                                            let e = e.to_string_lossy().to_ascii_lowercase();
                                            matches!(
                                                e.as_str(),
                                                "dst" | "exp" | "pes" | "pec" | "jef" | "vp3"
                                                    | "xxx" | "hus" | "sew" | "pcs" | "u01"
                                                    | "shv" | "jpx"
                                            )
                                        })
                                        .unwrap_or(false)
                                })
                                .collect();
                            found.sort();
                            for f in found {
                                if !app.batch_inputs.contains(&f) {
                                    app.batch_inputs.push(f);
                                }
                            }
                        }
                    }
                }
                if ui
                    .add_enabled(!app.batch_inputs.is_empty(), egui::Button::new( t("Vaciar lista") ))
                    .clicked()
                {
                    app.batch_inputs.clear();
                }
            });
            egui::ScrollArea::vertical()
                .max_height(110.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    if app.batch_inputs.is_empty() {
                        ui.small(t("Sin archivos. Añade uno o varios, o una carpeta entera."));
                    }
                    let mut remove = None;
                    for (i, f) in app.batch_inputs.iter().enumerate() {
                        ui.horizontal(|ui| {
                            let name = f
                                .file_name()
                                .map(|n| n.to_string_lossy().into_owned())
                                .unwrap_or_default();
                            if ui.small_button( t("✕") ).clicked() {
                                remove = Some(i);
                            }
                            ui.small(name);
                        });
                    }
                    if let Some(i) = remove {
                        app.batch_inputs.remove(i);
                    }
                });
            ui.horizontal(|ui| {
                if ui.button( t("Carpeta de salida...") ).clicked() {
                    if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                        app.batch_output = Some(dir);
                    }
                }
                ui.small(
                    app.batch_output
                        .as_ref()
                        .map(|p| p.display().to_string())
                        .unwrap_or_else(|| t("(ninguna)").into()),
                );
            });
            ui.horizontal(|ui| {
                ui.label( t("Formato:") );
                egui::ComboBox::from_id_salt("batch_format")
                    .selected_text(app.batch_format.clone())
                    .show_ui(ui, |ui| {
                        for f in batch::OUTPUT_FORMATS {
                            ui.selectable_value(&mut app.batch_format, (*f).to_string(), *f);
                        }
                    });
                ui.label( t("Nombres:") );
                ui.add(
                    egui::TextEdit::singleline(&mut app.batch_pattern)
                        .desired_width(150.0),
                );
            });
            ui.small(t("{nombre} · {n} · {nn} · {fila} · {col} · {formato} · {fecha}"));
            ui.checkbox(&mut app.batch_split, t("Dividir por bastidor") );
            if app.batch_split {
                ui.horizontal(|ui| {
                    ui.label( t("Bastidor:") );
                    ui.add(
                        egui::DragValue::new(&mut app.batch_hoop.0)
                            .range(20.0..=500.0)
                            .suffix(" mm"),
                    );
                    ui.label( t("×") );
                    ui.add(
                        egui::DragValue::new(&mut app.batch_hoop.1)
                            .range(20.0..=500.0)
                            .suffix(" mm"),
                    );
                    ui.add(
                        egui::DragValue::new(&mut app.batch_overlap)
                            .range(0.0..=50.0)
                            .suffix(format!(" {}", t("mm de solape"))),
                    );
                });
            }
            let ready = !app.batch_inputs.is_empty()
                && app.batch_output.is_some()
                && !app.batch_running;
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(ready, egui::Button::new( t("Convertir") ))
                    .clicked()
                {
                    app.start_batch();
                }
                if app.batch_running {
                    ui.spinner();
                }
                if let Some(dir) = app.batch_output.clone() {
                    if ui.button( t("Abrir carpeta") ).clicked() {
                        let _ = std::process::Command::new("explorer").arg(&dir).spawn();
                    }
                }
            });
            if app.batch_total > 0 {
                let frac = app.batch_done as f32 / app.batch_total as f32;
                ui.add(
                    egui::ProgressBar::new(frac)
                        .show_percentage()
                        .desired_width(300.0),
                );
            }
            egui::ScrollArea::vertical()
                .max_height(150.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for line in &app.batch_log {
                        ui.small(line);
                    }
                });
        });
    app.show_batch = open;
}

fn vista3d_window(ctx: &egui::Context, app: &mut App) {
    let mut open = app.show_3d;
    egui::Window::new( t("Vista 3D (prenda)") )
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_width(600.0)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                egui::ComboBox::from_label( t("Prenda") )
                    .selected_text(app.view3d.fabric.label())
                    .show_ui(ui, |ui| {
                        for f in preview3d::Fabric::ALL {
                            ui.selectable_value(&mut app.view3d.fabric, f, f.label());
                        }
                    });
                ui.checkbox(&mut app.view3d.show_fabric, t("Mostrar prenda") );
                ui.checkbox(&mut app.view3d.spin, t("Girar solo") );
            });
            ui.horizontal(|ui| {
                ui.add(
                    egui::Slider::new(&mut app.view3d.relief, 0.0..=2.5)
                        .text(t("Volumen del hilo").to_string()),
                );
                ui.add(
                    egui::Slider::new(&mut app.view3d.zoom, 0.3..=4.0)
                        .text(t("Zoom").to_string())
                        .logarithmic(true),
                );
                if ui.button( t("Centrar vista") ).clicked() {
                    app.view3d.reset();
                }
            });
            ui.separator();
            preview3d::draw(ui, app.design.as_ref(), &mut app.view3d);
            ui.small(
                t("Arrastra con el ratón para girar la vista y usa la rueda para acercar. \
                 El volumen es una exageración del relieve real del hilo."),
            );
        });
    app.show_3d = open;
}

fn function_window(ctx: &egui::Context, app: &mut App) {
    let max = app.design.as_ref().map(|d| d.stitches.len()).unwrap_or(0);
    let mut index = app.function_index.min(max);
    let mut kind = app.function_kind.min(1);
    let editing = app.function_editing;
    let mut close = false;
    let mut apply = false;
    egui::Window::new(if editing { t("Editar función") } else { t("Insertar función") })
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            ui.label( t("La función se ejecuta justo antes de esa puntada; el total la coloca al final.") ,
            );
            ui.horizontal(|ui| {
                ui.label( t("Puntada:") );
                ui.add(egui::DragValue::new(&mut index).range(0..=max).speed(1.0));
                ui.label(tf("de {}", &[&format!("{max:}")]));
            });
            ui.horizontal(|ui| {
                ui.label( t("Tipo:") );
                ui.radio_value(&mut kind, 0, t("Parada") );
                ui.radio_value(&mut kind, 1, t("Recorte") );
            });
            ui.horizontal(|ui| {
                if ui.button( t("Aplicar") ).clicked() {
                    apply = true;
                }
                if ui.button( t("Cancelar") ).clicked() {
                    close = true;
                }
            });
        });
    if apply {
        let mark = design::FunctionMark {
            index: index.min(max),
            kind: if kind == 1 {
                design::StitchFunction::Trim
            } else {
                design::StitchFunction::Stop
            },
        };
        if let Some(d) = app.design.as_mut() {
            if editing {
                d.replace_last_function(mark);
            } else {
                d.insert_function(mark);
            }
            app.message = tf("{} en la puntada {}", &[&format!("{:}", mark.kind.label()), &format!("{:}", mark.index)]);
        } else {
            app.message = t("No hay diseño").into();
        }
        close = true;
    }
    if close {
        app.show_function = false;
    }
}

fn calibration_window(ctx: &egui::Context, app: &mut App) {
    let mut ppmm = app.calib_ppmm;
    let mut close = false;
    egui::Window::new( t("Calibrar pantalla") )
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            ui.label( t("Ajusta el valor hasta que la regla mida 100 mm reales sobre tu monitor.") ,
            );
            ui.horizontal(|ui| {
                ui.label( t("Puntos por mm:") );
                ui.add(
                    egui::DragValue::new(&mut ppmm)
                        .range(1.0..=12.0)
                        .speed(0.01)
                        .fixed_decimals(3),
                );
            });
            let w = (100.0 * ppmm).clamp(80.0, 2000.0);
            let (rect, _) =
                ui.allocate_exact_size(egui::vec2(w + 24.0, 52.0), egui::Sense::hover());
            let painter = ui.painter();
            let x0 = rect.left() + 12.0;
            let y = rect.top() + 32.0;
            let azul = Color32::from_rgb(0x20, 0x40, 0x80);
            painter.line_segment(
                [egui::pos2(x0, y), egui::pos2(x0 + w, y)],
                Stroke::new(2.0_f32, azul),
            );
            for i in 0..=10 {
                let x = x0 + w * i as f32 / 10.0;
                let h = if i % 5 == 0 { 12.0 } else { 7.0 };
                painter.line_segment(
                    [egui::pos2(x, y - h), egui::pos2(x, y)],
                    Stroke::new(1.5_f32, azul),
                );
            }
            painter.text(
                egui::pos2(x0, rect.top() + 2.0),
                egui::Align2::LEFT_TOP,
                "0",
                FontId::proportional(11.0),
                azul,
            );
            painter.text(
                egui::pos2(x0 + w, rect.top() + 2.0),
                egui::Align2::RIGHT_TOP,
                "100 mm",
                FontId::proportional(11.0),
                azul,
            );
            ui.horizontal(|ui| {
                if ui.button( t("1:1 (96 ppp)") ).clicked() {
                    ppmm = 96.0 / 25.4;
                }
                if ui.button( t("Cerrar") ).clicked() {
                    close = true;
                }
            });
        });
    app.calib_ppmm = ppmm;
    if close {
        app.show_calibration = false;
    }
}

fn scanner_window(ctx: &egui::Context, app: &mut App) {
    let mut name = app.scanner_name.clone();
    let mut dpi = app.scanner_dpi;
    let mut source = app.scanner_source.min(2);
    let mut close = false;
    let mut save = false;
    egui::Window::new( t("Configuración de escáner") )
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            ui.label( t("Origen de las imágenes escaneadas (TWAIN/WIA):") );
            ui.horizontal(|ui| {
                ui.label( t("Nombre:") );
                ui.text_edit_singleline(&mut name);
            });
            ui.horizontal(|ui| {
                ui.label( t("Resolución:") );
                ui.add(
                    egui::DragValue::new(&mut dpi)
                        .range(75..=1200)
                        .speed(25.0)
                        .suffix(format!(" {}", t("ppp"))),
                );
            });
            let fuentes = [t("Cristal"), t("Alimentador"), t("Cama plana")];
            ui.horizontal(|ui| {
                ui.label( t("Fuente:") );
                egui::ComboBox::from_id_salt("scanner_source")
                    .selected_text(fuentes[source])
                    .show_ui(ui, |ui| {
                        for (i, f) in fuentes.iter().enumerate() {
                            ui.selectable_value(&mut source, i, *f);
                        }
                    });
            });
            ui.small(t("Se usa al importar una imagen con Gráficos → Escanear gráfico."));
            ui.horizontal(|ui| {
                if ui.button( t("Guardar") ).clicked() {
                    save = true;
                }
                if ui.button( t("Cancelar") ).clicked() {
                    close = true;
                }
            });
        });
    if save {
        app.scanner_name = name;
        app.scanner_dpi = dpi;
        app.scanner_source = source;
        app.message = tf("Escáner configurado: {} · {} ppp · {}", &[&format!("{:}", app.scanner_name), &format!("{:}", app.scanner_dpi), &format!("{:}", [t("Cristal").to_string(), t("Alimentador").to_string(), t("Cama plana").to_string()][app.scanner_source.min(2)])]);
        close = true;
    }
    if close {
        app.show_scanner = false;
    }
}

fn windows_window(ctx: &egui::Context, app: &mut App) {
    let count = app.doc_count();
    let active = app.active_doc;
    let entries: Vec<(String, bool)> = (0..count)
        .map(|i| (app.tab_name(i), app.tab_is_dirty(i)))
        .collect();
    let mut close = false;
    let mut switch = None;
    let mut cerrar = None;
    egui::Window::new( t("Más ventanas") )
        .collapsible(false)
        .resizable(true)
        .default_width(420.0)
        .show(ctx, |ui| {
            ui.label(tf("{} documento(s) abierto(s):", &[&format!("{count:}")]));
            ui.separator();
            for (i, (name, dirty)) in entries.iter().enumerate() {
                ui.horizontal(|ui| {
                    let marca = if i == active { "●" } else { "○" };
                    let sufijo = if *dirty { " *" } else { "" };
                    ui.label(tf("{} {}{}", &[&format!("{marca:}"), &format!("{name:}"), &format!("{sufijo:}")]));
                    if i != active && ui.button( t("Activar") ).clicked() {
                        switch = Some(i);
                    }
                    if ui.button( t("Cerrar") ).clicked() {
                        cerrar = Some(i);
                    }
                });
            }
            ui.separator();
            if ui.button( t("Cerrar ventana") ).clicked() {
                close = true;
            }
        });
    if let Some(i) = switch {
        app.switch_doc(i);
        app.message = tf("Ventana activa: {}", &[&format!("{:}", app.doc_name)]);
        close = true;
    }
    if let Some(i) = cerrar {
        app.request_close(i);
        close = true;
    }
    if close {
        app.show_windows = false;
    }
}

fn player_window(ctx: &egui::Context, app: &mut App) {
    let mut close = false;
    let mut open = app.show_player;
    egui::Window::new( t("Reproductor de puntadas") )
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(320.0)
        .show(ctx, |ui| {
            let total = app
                .design
                .as_ref()
                .map(|d| d.stitches.len())
                .unwrap_or(0);
            let current = if total == 0 {
                0
            } else {
                ((app.viewer.player_pos.clamp(0.0, 1.0) * total as f32) as usize).min(total)
            };
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(tf("Puntada {} de {}", &[&format!("{current:}"), &format!("{total:}")]))
                        .strong()
                        .size(13.0),
                );
                if total > 0 {
                    let pct = current as f32 * 100.0 / total as f32;
                    ui.small(format!("{pct:.0} %"));
                }
            });
            if let Some(s) = app
                .design
                .as_ref()
                .and_then(|d| d.stitches.get(current.saturating_sub(1)))
                .copied()
            {
                ui.small(tf("Aguja: X {} mm · Y {} mm{}", &[&format!("{:.1}", s.x), &format!("{:.1}", s.y), &format!("{:}", if s.jump { format!(" · {}", t("salto")) } else { String::new() })]));
            }
            let slider = ui.add(
                egui::Slider::new(&mut app.viewer.player_pos, 0.0..=1.0)
                    .show_value(false),
            );
            if slider.changed() {
                app.viewer.player_on = true;
                app.viewer.player_playing = false;
            }
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                let back = ui
                    .add_enabled(current > 0, egui::Button::new( t("◀ Puntada") ))
                    .on_hover_text( t("Retroceder una puntada") );
                if back.clicked() && total > 0 {
                    app.viewer.player_pos = (current.saturating_sub(1)) as f32 / total as f32;
                    app.viewer.player_on = true;
                    app.viewer.player_playing = false;
                }
                let fwd = ui
                    .add_enabled(current < total, egui::Button::new( t("Puntada ▶") ))
                    .on_hover_text( t("Avanzar una puntada") );
                if fwd.clicked() && total > 0 {
                    app.viewer.player_pos = (current + 1) as f32 / total as f32;
                    app.viewer.player_on = true;
                    app.viewer.player_playing = false;
                }
                if ui
                    .button(if app.viewer.player_playing {
                        t("Pausa")
                    } else {
                        t("Reproducir")
                    })
                    .clicked()
                {
                    app.viewer.player_on = true;
                    app.viewer.player_playing = !app.viewer.player_playing;
                }
            });
            ui.horizontal(|ui| {
                if ui.button( t("Reiniciar") ).clicked() {
                    app.viewer.player_pos = 0.0;
                    app.viewer.player_playing = false;
                    app.viewer.player_on = true;
                }
                if ui.button( t("Ver todo") ).clicked() {
                    app.viewer.player_pos = 1.0;
                    app.viewer.player_playing = false;
                    app.viewer.player_on = false;
                }
            });
            ui.add_space(4.0);
            ui.checkbox(&mut app.viewer.player_on, t("Modo reproductor") );
            ui.checkbox(&mut app.viewer.show_needle_points, t("Mostrar puntos de aguja") );
            ui.small(
                t("Modo máquina: avanza puntada a puntada para ver cómo la aguja recorre el diseño."),
            );
            ui.add_space(6.0);
            if ui.button( t("Cerrar") ).clicked() {
                close = true;
            }
        });
    if close || !open {
        // Al cerrar la ventana se detiene la reproducción y se muestra el
        // diseño completo, para poder seguir editando sin reabrir el control.
        app.show_player = false;
        app.viewer.player_playing = false;
        app.viewer.player_pos = 1.0;
        app.viewer.player_on = false;
        app.message = t("Reproductor cerrado: se muestra el diseño completo").into();
    }
}

/// Formato de máquina usado al guardar y exportar.
fn format_window(ctx: &egui::Context, app: &mut App) {
    let mut close = false;
    egui::Window::new( t("Formato de máquina") )
        .collapsible(false)
        .resizable(false)
        .default_width(300.0)
        .show(ctx, |ui| {
            ui.label( t("Formato de salida por defecto:") );
            for (ext, name) in [
                ("dst", t("DST — Tajima")),
                ("exp", t("EXP — Melco")),
                ("pes", t("PES — Brother")),
                ("jef", t("JEF — Janome")),
                ("vp3", t("VP3 — Pfaff")),
                ("xxx", t("XXX — Singer")),
                ("sew", t("SEW — Janome")),
                ("pcs", t("PCS — Pfaff")),
                ("u01", t("U01 — Barudan")),
            ] {
                ui.selectable_value(
                    &mut app.output_format,
                    ext.to_string(),
                    format!("{name} (.{ext})"),
                );
            }
            ui.add_space(6.0);
            ui.label(tf("Actual: .{}", &[&format!("{:}", app.output_format)]));
            ui.add_space(6.0);
            if ui.button( t("Cerrar") ).clicked() {
                close = true;
            }
        });
    if close {
        app.show_format = false;
    }
}

/// Patrón de nombres por defecto al dividir en bastidores. Los textos en
/// inglés usan alias ingleses (`{name}`, `{row}`, `{col}`); `batch::expand_name`
/// acepta ambos.
fn default_split_pattern() -> String {
    if i18n::current().code == "en" {
        "{name}_F{row}C{col}".into()
    } else {
        "{nombre}_F{fila}C{col}".into()
    }
}

/// Patrón de nombres por defecto de la conversión por lotes.
fn default_batch_pattern() -> String {
    if i18n::current().code == "en" {
        "{name}_{nn}".into()
    } else {
        "{nombre}_{nn}".into()
    }
}

/// Carpeta de salida por defecto de las máquinas tipo carpeta.
fn default_send_folder() -> String {
    #[cfg(windows)]
    {
        "C:\\Máquinas\\Cola".into()
    }
    #[cfg(not(windows))]
    {
        let base = std::env::var_os("HOME")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from("."));
        base.join("EmbroideryCraft")
            .join("Cola")
            .display()
            .to_string()
    }
}

/// Icono de ventana (512×512 rasterizado desde el SVG de marca).
fn brand_icon() -> egui::IconData {
    let img = image::load_from_memory(include_bytes!(
        "../assets/brand/embroiderycraft-svg/icon.png"
    ))
    .expect(t("icon.png de marca"))
    .to_rgba8();
    egui::IconData {
        width: img.width(),
        height: img.height(),
        rgba: img.into_raw(),
    }
}

fn main() -> Result<(), eframe::Error> {
    env_logger::init();
    i18n::init();
    // Atajos de desarrollo para abrir directamente el editor (y el ejemplo)
    // sin pasar por la pantalla de inicio.
    let args: Vec<String> = std::env::args().collect();
    let with_clipart = args.iter().any(|a| a == "--clipart");
    let with_threads = args.iter().any(|a| a == "--threads");
    let with_recent = args.iter().any(|a| a == "--recent");
    let with_docs = args.iter().any(|a| a == "--docs");
    let with_holes = args.iter().any(|a| a == "--holes");
    let with_offsets = args.iter().any(|a| a == "--offsets");
    let with_bezier = args.iter().any(|a| a == "--bezier");
    let with_p21 = args.iter().any(|a| a == "--p21");
    let with_shapes = args.iter().any(|a| a == "--shapes");
    let with_p26 = args.iter().any(|a| a == "--p26");
    let with_fringe = args.iter().any(|a| a == "--fringe");
    let with_textwarp = args.iter().any(|a| a == "--textwarp");
    let with_p23 = args.iter().any(|a| a == "--p23");
    let with_player = args.iter().any(|a| a == "--player");
    let with_graphics = args.iter().any(|a| a == "--graphics");
    let with_fabrics = args.iter().any(|a| a == "--fabrics");
    let with_groups = args.iter().any(|a| a == "--groups");
    let with_send = args.iter().any(|a| a == "--send");
    let with_motifs = args.iter().any(|a| a == "--motifs");
    let with_letters = args.iter().any(|a| a == "--letters");
    let with_sequins = args.iter().any(|a| a == "--sequins");
    let with_queue = args.iter().any(|a| a == "--queue");
    let queue_run = args.iter().any(|a| a == "--queue-run");
    let with_dark = args.iter().any(|a| a == "--dark");
    let with_trueview = args.iter().any(|a| a == "--trueview");
    let with_flyout = args.iter().any(|a| a == "--flyout");
    let with_autotrace = args.iter().any(|a| a == "--autotrace");
    let with_bgreference = args.iter().any(|a| a == "--bgreference");
    // `--emb <ruta>`: carga la vista previa de un .EMB como imagen de referencia.
    let emb_path = args
        .iter()
        .position(|a| a == "--emb")
        .and_then(|i| args.get(i + 1))
        .cloned();
    let with_photo = args.iter().any(|a| a == "--photo");
    let with_sequence = args.iter().any(|a| a == "--sequence");
    let start_editor = with_clipart
        || with_threads
        || with_recent
        || with_docs
        || with_holes
        || with_offsets
        || with_bezier
        || with_p21
        || with_shapes
        || with_p26
        || with_fringe
        || with_p23
        || with_player
        || with_graphics
        || with_fabrics
        || with_groups
        || with_send
        || with_motifs
        || with_letters
        || with_sequins
        || with_queue
        || with_dark
        || with_trueview
        || with_flyout
        || with_autotrace
        || with_bgreference
        || emb_path.is_some()
        || with_photo
        || with_sequence
        || args.iter().any(|a| a == "--editor");
    let with_demo = args.iter().any(|a| a == "--demo");
    let viewport = if start_editor {
        // Modo desarrollo: abrir directamente la ventana normal del editor.
        egui::ViewportBuilder::default()
            .with_inner_size([MAIN_W, MAIN_H])
            .with_min_inner_size([900.0, 600.0])
            .with_clamp_size_to_monitor_size(true)
    } else {
        // Splash: ventana sin marco, con la proporción exacta del arte vertical.
        egui::ViewportBuilder::default()
            .with_inner_size([SPLASH_W, SPLASH_H])
            .with_resizable(false)
            .with_decorations(false)
            .with_clamp_size_to_monitor_size(true)
    };
    let options = eframe::NativeOptions {
        viewport: viewport
            .with_title(t("EmbroideryCraft"))
            .with_icon(std::sync::Arc::new(brand_icon())),
        ..Default::default()
    };
    eframe::run_native(
        t("EmbroideryCraft"),
        options,
        Box::new(move |cc| {
            // Tema claro como el original
            cc.egui_ctx.set_visuals(egui::Visuals::light());
            let mut app = App::new(cc);
            if start_editor {
                app.screen = Screen::Editor;
            }
            if with_clipart {
                app.right_tab = 3;
                app.show_props = true;
                app.right_open = true;
                app.set_sample_design();
            }
            if with_threads {
                app.right_tab = 2;
                app.show_props = true;
                app.right_open = true;
                app.show_palette = true;
                app.set_sample_design();
            }
            if with_docs {
                app.set_sample_design();
                app.new_document();
                app.set_sample_design();
                app.doc_name = t("Variante B").into();
                app.recompile();
                app.switch_doc(0);
                app.message = t("Dos documentos abiertos (Ctrl+Tab cambia, Ctrl+W cierra)").into();
            }
            if with_holes {
                app.edit.objects.clear();
                app.edit.undo.clear();
                app.edit.redo.clear();
                app.edit.selected.clear();
                let mut fill = design::EmbObject::open(
                    design::ObjKind::Fill,
                    vec![
                        (-45.0, -30.0),
                        (45.0, -30.0),
                        (45.0, 30.0),
                        (-45.0, 30.0),
                    ],
                    2,
                );
                fill.density = 2.0;
                fill.margin = 1.0;
                fill.outline_on = true;
                fill.outline_pattern = 3;
                fill.underlay = true;
                fill.add_hole(vec![
                    (-24.0, -14.0),
                    (-8.0, -14.0),
                    (-8.0, 14.0),
                    (-24.0, 14.0),
                ]);
                fill.add_hole(vec![
                    (8.0, -14.0),
                    (24.0, -14.0),
                    (24.0, -2.0),
                    (16.0, 14.0),
                    (8.0, -2.0),
                ]);
                app.edit.objects.push(fill);
                app.edit.selected = vec![0];
                app.doc_name = t("Agujeros").into();
                app.recompile();
                app.viewer.show_outlines = true;
                app.message =
                    t("Agujeros: Puntada > Agujeros (dibujar, quitar con clic o rellenar)").into();
            }
            if with_offsets {
                app.edit.objects.clear();
                app.edit.undo.clear();
                app.edit.redo.clear();
                app.edit.selected.clear();
                let mut base = design::EmbObject::open(
                    design::ObjKind::Fill,
                    vec![
                        (-42.0, -22.0),
                        (-6.0, -22.0),
                        (-6.0, 22.0),
                        (-42.0, 22.0),
                    ],
                    2,
                );
                base.density = 2.0;
                base.outline_on = false;
                let mut objs = vec![base.clone()];
                // Borde satén pegado al contorno y tres anillos de desfase.
                if let Some(borde) = design::border_object(&base, 3.0) {
                    objs.push(borde);
                }
                objs.extend(design::offset_objects(&base, 5.0, 3, false, false));
                // Mezcla entre dos contornos cerrados a la derecha.
                let mut a = design::EmbObject::open(
                    design::ObjKind::Fill,
                    vec![(6.0, -22.0), (22.0, -22.0), (22.0, -6.0), (6.0, -6.0)],
                    1,
                );
                a.density = 1.6;
                let b = design::EmbObject::open(
                    design::ObjKind::Fill,
                    vec![(22.0, 6.0), (42.0, 6.0), (42.0, 26.0), (22.0, 26.0)],
                    3,
                );
                objs.push(a.clone());
                objs.extend(design::blend_objects(&a, &b, 3));
                objs.push(b);
                app.edit.objects = objs;
                app.edit.selected = vec![0];
                app.doc_name = t("Desfases").into();
                app.recompile();
                app.message =
                    t("Desfases: Puntada > Desfases (clic con Desfase/Contorno/Abierto/Borde)")
                        .into();
            }
            if with_bezier {
                app.edit.objects.clear();
                app.edit.undo.clear();
                app.edit.redo.clear();
                app.edit.selected.clear();
                let mut hoja = design::EmbObject::open(
                    design::ObjKind::Fill,
                    vec![(-40.0, -25.0), (40.0, -25.0), (40.0, 25.0), (-40.0, 25.0)],
                    4,
                );
                // Curvas solo arriba y abajo: laterales rectos y puntas vivas.
                hoja.handles = vec![
                    ((-40.0, -25.0), (-40.0, -50.0)),
                    ((40.0, -50.0), (40.0, -25.0)),
                    ((40.0, 25.0), (40.0, 50.0)),
                    ((-40.0, 50.0), (-40.0, 25.0)),
                ];
                hoja.density = 1.4;
                hoja.outline_on = true;
                hoja.outline_width = 1.2;
                hoja.underlay = true;
                app.edit.objects = vec![hoja];
                app.edit.selected = vec![0];
                app.edit.view_bezier = true;
                app.edit.tool = Tool::Reforma;
                app.doc_name = t("Bézier").into();
                app.recompile();
                app.message =
                    t("Bézier: arrastra los tiradores; doble clic en un nodo lo suaviza o lo hace esquina")
                        .into();
            }
            if with_p21 {
                app.edit.objects.clear();
                app.edit.undo.clear();
                app.edit.redo.clear();
                app.edit.selected.clear();
                let mut base = design::EmbObject::open(
                    design::ObjKind::Fill,
                    design::rounded_rect_points(42.0, 42.0, 6.0, 10)
                        .iter()
                        .map(|p| (p.0 - 45.0, p.1))
                        .collect(),
                    2,
                );
                base.density = 1.8;
                base.angle = 15.0;
                base.laydown = true;
                base.outline_on = true;
                base.outline_width = 1.2;
                let mut objs = vec![base];
                let mut mono = design::monogram_objects(
                    (0.0, 10.0),
                    "A",
                    22.0,
                    2,
                    0,
                    2.2,
                    9,
                );
                let mono_gid = design::next_group_id(&objs);
                let mono_start = objs.len();
                for o in &mut mono {
                    o.group = mono_gid;
                }
                objs.extend(mono);
                objs.push(design::buttonhole_object(
                    (0.0, -32.0),
                    30.0,
                    7.0,
                    2.0,
                    4,
                    0.0,
                ));
                let mut equipo = design::team_name_objects(
                    (45.0, 8.0),
                    t("ANA\nLUIS\nMARTA\nSOFÍA"),
                    1,
                    7.0,
                    0,
                    4.0,
                    8.0,
                    15,
                );
                let team_gid = design::next_group_id(&objs);
                for o in &mut equipo {
                    o.group = team_gid;
                }
                objs.extend(equipo);
                app.edit.objects = objs;
                app.edit.selected = (mono_start..mono_start + 2).collect();
                app.doc_name = t("Monogramas y base").into();
                app.recompile();
                app.message =
                    t("P2-1: monograma con marco, ojal satén, puntada de base y nombres de equipo")
                        .into();
            }
            if with_shapes {
                // Formas básicas nuevas del grupo Formas (P2-4).
                app.edit.objects.clear();
                app.edit.undo.clear();
                app.edit.redo.clear();
                app.edit.selected.clear();
                let formas = [
                    (Tool::Triangle, (-52.0, 4.0), (-22.0, 32.0)),
                    (Tool::Star, (-15.0, 4.0), (15.0, 34.0)),
                    (Tool::Heart, (23.0, 4.0), (53.0, 34.0)),
                    (Tool::Cross, (-45.0, -34.0), (-15.0, -4.0)),
                    (Tool::RoundedRect, (-5.0, -34.0), (45.0, -4.0)),
                ];
                for (tool, a, b) in formas {
                    app.edit.tool = tool;
                    let mut o = viewer::shape_object(&app.edit, a, b);
                    o.kind = design::ObjKind::Fill;
                    o.fill_on = true;
                    o.density = 1.6;
                    o.outline_on = true;
                    o.outline_width = 0.8;
                    o.color = app.edit.objects.len() % 3;
                    app.edit.objects.push(o);
                }
                // La estrella demuestra «Omitir última puntada».
                if let Some(estrella) = app.edit.objects.get_mut(1) {
                    estrella.omit_last = true;
                }
                app.edit.selected = vec![1];
                app.doc_name = t("Formas básicas").into();
                app.recompile();
                app.message =
                    t("P2-4: triángulo, estrella, corazón, cruz y rectángulo redondeado").into();
            }
            if with_p26 {
                // Edición de puntadas sobre un diseño de ejemplo (P2-6).
                app.edit.objects.clear();
                app.edit.undo.clear();
                app.edit.redo.clear();
                app.edit.selected.clear();
                let circulo: Vec<(f32, f32)> = (0..=48)
                    .map(|k| {
                        let a = k as f32 * std::f32::consts::TAU / 48.0;
                        (a.cos() * 30.0 - 12.0, a.sin() * 30.0)
                    })
                    .collect();
                let mut satin = design::EmbObject::open(design::ObjKind::Satin, circulo, 0);
                satin.width = 4.0;
                let mut relleno = design::EmbObject::open(
                    design::ObjKind::Fill,
                    vec![(2.0, -22.0), (42.0, -22.0), (22.0, 22.0)],
                    2,
                );
                relleno.density = 1.4;
                relleno.outline_on = true;
                relleno.outline_width = 0.8;
                app.edit.objects = vec![satin, relleno];
                app.doc_name = t("Edición de puntadas").into();
                app.recompile();
                app.edit.tool = Tool::Stub(StubTool::StitchEdit);
                let idx = app
                    .design
                    .as_ref()
                    .and_then(|d| {
                        let reales: Vec<usize> = d
                            .stitches
                            .iter()
                            .enumerate()
                            .filter(|(_, s)| !s.jump)
                            .map(|(i, _)| i)
                            .collect();
                        reales.get(reales.len() / 2).copied()
                    })
                    .unwrap_or(0);
                app.edit.stitch_sel = Some(idx);
                app.doc_name = t("Edición de puntadas").into();
                app.message =
                    t("P2-6: clic = elegir puntada · arrastra = mover · Supr = borrar · Ctrl+Z/Y").into();
            }
            if with_fringe {
                // P2-15: flecos cortados, en bucle y conversión desde satén.
                app.edit.objects.clear();
                app.edit.undo.clear();
                app.edit.redo.clear();
                app.edit.selected.clear();
                let onda: Vec<(f32, f32)> = (0..=24)
                    .map(|k| {
                        let t = k as f32 / 24.0;
                        (
                            -48.0 + 96.0 * t,
                            -18.0 + (t * std::f32::consts::TAU).sin() * 7.0,
                        )
                    })
                    .collect();
                let mut cortado =
                    design::EmbObject::open(design::ObjKind::Fringe, onda, 0);
                cortado.fringe = design::FringeParams {
                    length: 8.0,
                    rows: 2,
                    row_spacing: 1.9,
                    random_length: 15.0,
                    side: design::FringeSide::Right,
                    ..Default::default()
                };
                cortado.auto_lock = true;
                cortado.lock_len = 0.6;
                let mut bucle = design::EmbObject::open(
                    design::ObjKind::Fringe,
                    vec![
                        (-42.0, 20.0),
                        (-21.0, 14.0),
                        (0.0, 20.0),
                        (21.0, 14.0),
                        (42.0, 20.0),
                    ],
                    1,
                );
                bucle.fringe.style = design::FringeStyle::Loop;
                bucle.fringe.length = 7.0;
                bucle.fringe.side = design::FringeSide::Left;
                bucle.auto_lock = true;
                bucle.lock_len = 0.6;
                let mut satin = design::EmbObject::open(
                    design::ObjKind::Satin,
                    vec![(-30.0, 40.0), (30.0, 40.0)],
                    2,
                );
                satin.width = 6.0;
                let desde_satin = design::fringe_from_satin(&satin, false)
                    .expect(t("línea satén convertible"));
                app.edit.objects = vec![cortado, bucle, desde_satin];
                app.edit.selected = vec![0];
                app.edit.tool = Tool::Fringe;
                app.viewer.trueview = true;
                app.doc_name = t("Flecos (faux chenille)").into();
                app.recompile();
                app.message = t("P2-15: flecos cortados (arriba), en bucle (medio) y convertidos desde satén (abajo); TrueView activo").into();
            }
            if with_textwarp {
                // Texto deformado: onda, arco, curva Bézier editable y relleno
                // de una silueta con líneas de texto.
                app.edit.objects.clear();
                app.edit.undo.clear();
                app.edit.redo.clear();
                app.edit.selected.clear();
                let mut onda = design::EmbObject::open(
                    design::ObjKind::Lettering,
                    vec![(-92.0, 52.0)],
                    1,
                );
                onda.text = t("ONDULADO").to_string().repeat(2).trim_end().to_string();
                onda.size = 8.5;
                onda.density = 0.8;
                onda.text_wave = 3.0;
                onda.text_wave_period = 42.0;
                let mut arco = design::EmbObject::open(
                    design::ObjKind::Lettering,
                    vec![(-62.0, 18.0)],
                    3,
                );
                arco.text = t("ARCO DE TEXTO").into();
                arco.size = 10.0;
                arco.density = 0.8;
                arco.text_arch = 16.0;
                let mut curva = design::EmbObject::open(
                    design::ObjKind::Lettering,
                    vec![(-88.0, -18.0)],
                    2,
                );
                curva.text = t("CURVA EDITABLE").into();
                curva.size = 9.0;
                curva.density = 0.8;
                curva.env_nodes = vec![
                    design::WarpNode::smooth((-88.0, -20.0), (1.0, 0.7), 9.0),
                    design::WarpNode::smooth((-30.0, -6.0), (1.0, -0.4), 9.0),
                    design::WarpNode::smooth((30.0, -26.0), (1.0, 0.6), 9.0),
                ];
                curva.refresh_envelope();
                let circle: Vec<(f32, f32)> = (0..=64)
                    .map(|k| {
                        let a = std::f32::consts::TAU * k as f32 / 64.0;
                        (a.cos() * 28.0, a.sin() * 28.0)
                    })
                    .collect();
                let fill = design::TextFillOptions {
                    text: t("TEXTO").into(),
                    font: 0,
                    size: 6.0,
                    line_step: 1.35,
                    density: 0.9,
                    color: 0,
                    repeat: true,
                };
                let mut relleno = design::text_fill_objects(&circle, &[], &fill);
                for o in &mut relleno {
                    o.translate(66.0, -4.0);
                }
                let curve_idx = 2;
                app.edit.objects = vec![onda, arco, curva];
                app.edit.objects.extend(relleno);
                app.edit.selected = vec![curve_idx];
                app.edit.tool = Tool::Stub(StubTool::TextCurve);
                app.doc_name = t("Texto deformado").into();
                app.recompile();
                app.message = t("Texto: onda, arco, curva Bézier editable (naranja) y relleno de un círculo con líneas de texto").to_string()
                    .into();
            }
            if with_p23 {
                // P2-3: envolvente, conformado, fusión por espejo y auto trazar.
                app.edit.objects.clear();
                app.edit.undo.clear();
                app.edit.redo.clear();
                app.edit.selected.clear();
                let mut texto = design::EmbObject::open(
                    design::ObjKind::Lettering,
                    vec![(0.0, 0.0)],
                    1,
                );
                texto.text = t("ARCO").into();
                texto.size = 11.0;
                texto.density = 0.9;
                texto.envelope = vec![(-46.0, -36.0), (0.0, -18.0), (46.0, -36.0)];
                let mut forma = design::EmbObject::open(
                    design::ObjKind::Fill,
                    {
                        // Borde superior con varios puntos para que el pincel
                        // de conformado deje una onda visible.
                        let mut pts: Vec<(f32, f32)> = (0..=8)
                            .map(|k| (24.0 + 3.0 * k as f32, 28.0))
                            .collect();
                        pts.push((48.0, 8.0));
                        pts.push((24.0, 8.0));
                        pts
                    },
                    2,
                );
                forma.density = 1.6;
                forma.outline_on = true;
                forma.outline_width = 0.8;
                design::shape_drag(&mut forma, (36.0, 28.0), (0.0, 10.0), 12.0);
                let mut hoja = design::EmbObject::open(
                    design::ObjKind::Fill,
                    vec![
                        (2.0, 8.0),
                        (24.0, 12.0),
                        (18.0, 24.0),
                        (24.0, 36.0),
                        (2.0, 34.0),
                        (2.0, 8.0),
                    ],
                    3,
                );
                hoja.density = 1.5;
                hoja.outline_on = true;
                hoja.outline_width = 0.8;
                let mut objects = vec![texto, forma, hoja];
                design::mirror_merge(
                    &mut objects,
                    &[2],
                    design::MirrorAxis::Vertical,
                    0.0,
                    0.75,
                );
                // Auto trazar: anillo trazado desde una máscara como la de un PNG.
                let (mw, mh) = (36usize, 36usize);
                let mut mask = vec![false; mw * mh];
                for y in 0..mh {
                    for x in 0..mw {
                        let outer = (6..30).contains(&x) && (6..30).contains(&y);
                        let inner = (12..24).contains(&x) && (12..24).contains(&y);
                        mask[y * mw + x] = outer && !inner;
                    }
                }
                for shape in autodigitize::trace_mask(mw, mh, &mask, 14.0) {
                    let mut o = design::EmbObject::open(design::ObjKind::Fill, shape.outer, 0);
                    o.holes = shape.holes;
                    o.fill_on = true;
                    o.outline_on = true;
                    o.outline_width = 0.6;
                    o.density = 1.2;
                    o.map_points(|p| (p.0 + 20.0, p.1 - 38.0));
                    objects.push(o);
                }
                let traced_start = objects.len().saturating_sub(1);
                app.edit.objects = objects;
                app.edit.selected = vec![traced_start];
                app.doc_name = t("Envolventes, espejo y trazado").into();
                app.recompile();
                app.edit.tool = Tool::Stub(StubTool::Shaping);
                app.message = t("P2-3: ARCO sobre envolvente, forma conformada, hoja fusionada por espejo y anillo auto trazado").to_string()
                    .into();
            }
            if with_recent {
                app.screen = Screen::Home;
                let dir = std::env::temp_dir();
                for (i, name) in [t("Rosa de muestra"), t("Logotipo de muestra")].iter().enumerate() {
                    let path = dir.join(format!("embroiderycraft-recent-{i}.dst"));
                    let mut d = design::sample_design();
                    d.name = (*name).to_string();
                    if let Ok(bytes) = formats::write_any(&d, "dst") {
                        if std::fs::write(&path, bytes).is_ok() {
                            app.open_design_path(&path);
                        }
                    }
                }
                app.recent = recent::load();
            }
            if with_demo {
                app.set_sample_design();
                app.viewer.show_repeats = true;
            }
            if with_player {
                if app.design.is_none() {
                    app.set_sample_design();
                }
                app.show_player = true;
                app.viewer.player_on = true;
                app.viewer.player_pos = 0.45;
                app.message = t("Reproductor: avanza puntada a puntada con ◀ / ▶").into();
            }
            if with_graphics {
                if app.design.is_none() {
                    app.set_sample_design();
                }
                // Bitmap de muestra: anillo azul sobre fondo blanco, para ver
                // la capa de referencia y el diálogo de diseño inteligente.
                let (w, h) = (120usize, 90usize);
                let mut rgba = vec![0u8; w * h * 4];
                for y in 0..h {
                    for x in 0..w {
                        let dx = x as f32 - w as f32 * 0.5;
                        let dy = y as f32 - h as f32 * 0.5;
                        let d = (dx * dx + dy * dy).sqrt();
                        if (28.0..38.0).contains(&d) {
                            let i = (y * w + x) * 4;
                            rgba[i] = 0x28;
                            rgba[i + 1] = 0x64;
                            rgba[i + 2] = 0xC8;
                            rgba[i + 3] = 255;
                        }
                    }
                }
                let image =
                    egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba);
                app.viewer.set_bitmap(
                    "referencia.png".into(),
                    None,
                    image,
                    (60.0, 45.0),
                    (0.0, 0.0),
                );
                if let Some(bm) = app.viewer.bitmap.as_mut() {
                    bm.opacity = 0.45;
                }
                app.show_autodigitize = true;
                app.message =
                    t("Gráficos: importa una imagen o ajusta el diseño inteligente").into();
            }
            if with_autotrace {
                // Digitalización automática sobre un documento en blanco: la
                // ventana muestra la miniatura y el recorte de fondo.
                let (w, h) = (160usize, 120usize);
                let mut rgba = vec![0u8; w * h * 4];
                for y in 0..h {
                    for x in 0..w {
                        let dx = x as f32 - w as f32 * 0.5;
                        let dy = y as f32 - h as f32 * 0.5;
                        let d = (dx * dx + dy * dy).sqrt();
                        if (30.0..48.0).contains(&d) {
                            let i = (y * w + x) * 4;
                            rgba[i] = 0xC8;
                            rgba[i + 1] = 0x30;
                            rgba[i + 2] = 0x40;
                            rgba[i + 3] = 255;
                        }
                    }
                }
                if let Some(img) = image::RgbaImage::from_raw(w as u32, h as u32, rgba) {
                    let path = std::env::temp_dir().join("embroiderycraft-auto-demo.png");
                    if img.save(&path).is_ok() {
                        app.load_auto_preview(path);
                    }
                }
                app.show_autodigitize = true;
                app.message =
                    t("Digitalización automática: vista previa y recorte de fondo").into();
            }
            if with_photo {
                // Foto-bordado sobre un retrato sintético: la ventana muestra
                // la miniatura y los ajustes de color/bandas.
                let (w, h) = (180usize, 220usize);
                let mut rgba = vec![0u8; w * h * 4];
                for y in 0..h {
                    for x in 0..w {
                        let fx = x as f32;
                        let fy = y as f32;
                        let mut rgb = [236u8, 232, 226];
                        // Fondo con viñeta suave.
                        let vign = 1.0 - (((fx - 90.0) / 130.0).powi(2)
                            + ((fy - 110.0) / 150.0).powi(2))
                        .sqrt()
                        .min(1.0)
                            * 0.25;
                        rgb = [
                            (rgb[0] as f32 * vign) as u8,
                            (rgb[1] as f32 * vign) as u8,
                            (rgb[2] as f32 * vign) as u8,
                        ];
                        // Camisa.
                        if fy > 170.0 {
                            rgb = [38, 52, 92];
                        }
                        // Cara.
                        let dx = (fx - 90.0) / 52.0;
                        let dy = (fy - 112.0) / 70.0;
                        if dx * dx + dy * dy < 1.0 {
                            let shade = 1.0 - (dx.abs() * 0.18 + dy.max(0.0) * 0.12);
                            rgb = [
                                (232.0 * shade) as u8,
                                (184.0 * shade) as u8,
                                (152.0 * shade) as u8,
                            ];
                        }
                        // Pelo.
                        let hx = (fx - 90.0) / 58.0;
                        let hy = (fy - 96.0) / 78.0;
                        if hx * hx + hy * hy < 1.0 && fy < 88.0 {
                            rgb = [64, 42, 34];
                        }
                        // Ojos, cejas y boca.
                        for ex in [70.0f32, 110.0] {
                            let exd = (fx - ex) / 10.0;
                            let eyd = (fy - 108.0) / 6.0;
                            if exd * exd + eyd * eyd < 1.0 {
                                rgb = [46, 34, 30];
                            }
                            let bd = (fx - ex) / 13.0;
                            let byd = (fy - 96.0) / 4.0;
                            if bd * bd + byd * byd < 1.0 {
                                rgb = [88, 58, 44];
                            }
                        }
                        let mx = (fx - 90.0) / 16.0;
                        let my = (fy - 142.0) / 5.0;
                        if mx * mx + my * my < 1.0 {
                            rgb = [160, 78, 74];
                        }
                        let i = (y * w + x) * 4;
                        rgba[i] = rgb[0];
                        rgba[i + 1] = rgb[1];
                        rgba[i + 2] = rgb[2];
                        rgba[i + 3] = 255;
                    }
                }
                if let Some(img) = image::RgbaImage::from_raw(w as u32, h as u32, rgba) {
                    let path = std::env::temp_dir().join("embroiderycraft-photo-demo.png");
                    if img.save(&path).is_ok() {
                        app.load_photo_preview(path);
                    }
                }
                app.show_photo = true;
                app.message =
                    t("Foto-bordado: pocos colores y densidad variable en sombras y luces").into();
            }
            if with_sequence {
                // Cuatro formas separadas a propósito: la ventana «Orden de
                // puntada» muestra la secuencia, los saltos y el sentido.
                app.edit.objects.clear();
                app.edit.undo.clear();
                app.edit.redo.clear();
                let sitios = [
                    (-58.0f32, -26.0f32),
                    (46.0, 22.0),
                    (-40.0, 30.0),
                    (54.0, -28.0),
                ];
                for (k, (x, y)) in sitios.iter().enumerate() {
                    let mut o = design::EmbObject::open(
                        design::ObjKind::Fill,
                        vec![
                            (*x - 16.0, *y - 11.0),
                            (*x + 16.0, *y - 11.0),
                            (*x + 16.0, *y + 11.0),
                            (*x - 16.0, *y + 11.0),
                        ],
                        k,
                    );
                    o.density = 1.6;
                    app.edit.objects.push(o);
                }
                app.edit.selected = vec![0];
                app.recompile();
                app.show_sequence = true;
                app.edit.view_stitch_order = true;
                app.message =
                    t("Orden de puntada: lista la secuencia, los saltos y el sentido").into();
            }
            if with_bgreference {
                // Documento en blanco con imagen de referencia: el docker
                // derecho ofrece cambiarla, ocultarla o quitarla.
                let (w, h) = (120usize, 90usize);
                let mut rgba = vec![0u8; w * h * 4];
                for y in 0..h {
                    for x in 0..w {
                        let dx = x as f32 - w as f32 * 0.5;
                        let dy = y as f32 - h as f32 * 0.5;
                        let d = (dx * dx + dy * dy).sqrt();
                        if (28.0..38.0).contains(&d) {
                            let i = (y * w + x) * 4;
                            rgba[i] = 0x28;
                            rgba[i + 1] = 0x64;
                            rgba[i + 2] = 0xC8;
                            rgba[i + 3] = 255;
                        }
                    }
                }
                let image = egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba);
                app.viewer.set_bitmap(
                    "referencia.png".into(),
                    None,
                    image,
                    (60.0, 45.0),
                    (0.0, 0.0),
                );
                app.right_tab = 0;
                app.right_open = true;
                app.message =
                    t("Imagen de fondo: gestionarla desde Propiedades de objeto").into();
            }
            if let Some(ruta) = &emb_path {
                // Vista previa de un .EMB como imagen de referencia.
                app.load_graphic_path(std::path::Path::new(ruta));
            }
            if with_fabrics {
                if app.design.is_none() {
                    app.set_sample_design();
                }
                app.show_fabrics = true;
                app.fabric_idx = 3;
                app.message = t("Configuración: telas automáticas por tipo de tejido").into();
            }
            if with_groups {
                if app.design.is_none() {
                    app.set_sample_design();
                }
                app.show_groups = true;
                app.group_name = t("Mi espacio").into();
                app.message = t("Ventana: grupos de barras de herramientas").into();
            }
            if with_send {
                if app.design.is_none() {
                    app.set_sample_design();
                }
                app.show_send = true;
                app.message = t("Enviar a máquina: el envío corre en segundo plano").into();
            }
            if with_queue {
                if app.design.is_none() {
                    app.set_sample_design();
                }
                if app.machines.len() < 2 {
                    let carpeta = std::env::temp_dir()
                        .join("EmbroideryCraft-cola")
                        .to_string_lossy()
                        .into_owned();
                    app.machines.push(machine::MachineConnection {
                        name: t("Carpeta local").into(),
                        kind: machine::LinkKind::Folder { path: carpeta },
                        format: "dst".into(),
                        auto_download: true,
                    });
                }
                app.enqueue_current(0);
                app.enqueue_current(0);
                if app.machines.len() > 1 {
                    app.enqueue_current(1);
                }
                app.show_send = true;
                app.message = t("Cola multi-máquina: diseños preparados sin enviar").into();
                if queue_run {
                    app.start_queue();
                }
            }
            if with_dark {
                app.dark = true;
                app.message = t("Tema oscuro activado (Ventana > Tema)").into();
            }
            if with_trueview {
                if app.design.is_none() {
                    app.set_sample_design();
                }
                app.viewer.trueview = true;
                app.message = t("TrueView 2.5D: sombra, hilo y brillo").into();
            }
            if let Some(pos) = args.iter().position(|a| a == "--toolbox-scroll") {
                if let Some(v) = args.get(pos + 1).and_then(|s| s.parse::<f32>().ok()) {
                    app.toolbox_scroll = v;
                }
            }
            if with_flyout {
                let group = args
                    .iter()
                    .position(|a| a == "--flyout")
                    .and_then(|i| args.get(i + 1))
                    .and_then(|s| s.parse::<usize>().ok())
                    .unwrap_or(1);
                app.pending_flyout = Some(group);
                app.message = tf("Flyout de paleta abierto (grupo {})", &[&format!("{:}", group + 1)]);
            }
            if with_motifs {
                if app.design.is_none() {
                    app.set_sample_design();
                }
                app.show_motifs = true;
                app.message = t("Catálogo de motivos de relleno y contorno").into();
            }
            if with_letters {
                if app.design.is_none() {
                    app.set_sample_design();
                }
                let mut texto =
                    design::EmbObject::open(design::ObjKind::Lettering, vec![(20.0, 60.0)], 0);
                texto.text = t("AVATAR To").into();
                texto.size = 18.0;
                texto.density = 0.45;
                texto.kerning = vec![('A', 'V', -1.2), ('T', 'o', -0.8)];
                app.edit.objects.push(texto);
                let last = app.edit.objects.len() - 1;
                app.edit.selected = vec![last];
                app.recompile();
                app.open_letters();
                app.message = t("Letras refinadas: ajustes en bloque y kerning manual").into();
            }
            if with_sequins {
                if app.design.is_none() {
                    app.set_sample_design();
                }
                let mut forma = design::EmbObject::open(
                    design::ObjKind::Fill,
                    design::ellipse_points(28.0, 20.0, 64)
                        .into_iter()
                        .map(|(x, y)| (x + 10.0, y + 10.0))
                        .collect(),
                    0,
                );
                forma.sequin = true;
                forma.sequin_diameter = 4.0;
                forma.sequin_spacing = 0.6;
                forma.outline_on = true;
                app.edit.objects.push(forma);
                let last = app.edit.objects.len() - 1;
                app.edit.selected = vec![last];
                app.recompile();
                app.show_sequins = true;
                app.message = t("Lentejuelas: forma de demostración con anillos y fijación").into();
            }
            Ok(Box::new(app))
        }),
    )
}

#[cfg(test)]
mod tests_flyout {
    use super::*;

    fn anchor() -> Rect {
        Rect::from_min_size(Pos2::new(10.0, 20.0), Vec2::new(24.0, 24.0))
    }

    #[test]
    fn clic_derecho_abre_la_barra_armada() {
        let mut f = FlyoutState::new();
        assert!(!f.is_open());
        f.open_at(3, anchor(), false);
        assert!(f.is_open());
        assert_eq!(f.open, 3);
        assert_eq!(f.anchor, Some(anchor()));
        assert!(f.armed, "el clic derecho no espera a soltar");
        assert!(!f.wait_release && !f.arm_next);
        assert!(!f.after_input(true), "ya estaba armada");
    }

    #[test]
    fn pulsacion_larga_espera_soltar_y_arma_despues() {
        let mut f = FlyoutState::new();
        f.open_at(1, anchor(), true);
        assert!(f.is_open());
        assert!(f.wait_release && !f.armed && !f.arm_next);
        assert!(!f.after_input(true), "con el botón pulsado no cambia nada");
        assert!(f.after_input(false), "al soltar pasa a esperar un frame");
        assert!(!f.wait_release && f.arm_next && !f.armed);
        assert!(f.after_input(false), "el frame siguiente arma el cierre");
        assert!(f.armed && !f.arm_next);
        assert!(!f.after_input(false), "armada no vuelve a cambiar");
    }

    #[test]
    fn abrir_otro_grupo_reemplaza_ancla_y_estado() {
        let mut f = FlyoutState::new();
        f.open_at(0, anchor(), true);
        let other = Rect::from_min_size(Pos2::new(60.0, 90.0), Vec2::new(24.0, 24.0));
        f.open_at(4, other, false);
        assert_eq!(f.open, 4);
        assert_eq!(f.anchor, Some(other));
        assert!(f.armed && !f.wait_release && !f.arm_next);
    }

    #[test]
    fn cerrar_reinicia_todo_el_estado() {
        let mut f = FlyoutState::new();
        f.open_at(2, anchor(), true);
        f.after_input(false);
        f.close();
        assert!(!f.is_open());
        assert_eq!(f.open, usize::MAX);
        assert_eq!(f.anchor, None);
        assert!(!f.armed && !f.wait_release && !f.arm_next);
        assert!(!f.after_input(false));
    }
}

#[cfg(test)]
mod tests_tema {
    use super::*;

    fn luma(c: Color32) -> u32 {
        c.r() as u32 + c.g() as u32 + c.b() as u32
    }

    #[test]
    fn tema_oscuro_oscurece_barras_y_aclara_el_texto() {
        assert_eq!(theme_chrome(false), CANVAS_CHROME);
        assert_eq!(theme_border(false), CHROME_BORDER);
        assert!(luma(theme_chrome(true)) < luma(theme_chrome(false)));
        assert!(luma(theme_panel(true)) < luma(theme_panel(false)));
        assert!(luma(theme_card(true)) < luma(theme_card(false)));
        assert!(luma(theme_hover(true)) < luma(theme_hover(false)));
        assert!(luma(theme_selected(true)) < luma(theme_selected(false)));
        assert!(
            luma(theme_fg(true)) > luma(theme_fg(false)),
            "el texto debe aclararse sobre fondo oscuro"
        );
    }

    #[test]
    fn tema_oscuro_mantiene_el_orden_de_luminancia() {
        // Panel < chrome < tarjeta < texto: el contenido tiene más contraste
        // que el fondo y el texto siempre queda por encima.
        assert!(luma(theme_panel(true)) < luma(theme_chrome(true)));
        assert!(luma(theme_chrome(true)) < luma(theme_card(true)));
        assert!(luma(theme_chrome(true)) < luma(theme_hover(true)));
        assert!(luma(theme_card(true)) < luma(theme_fg(true)));
    }
}

#[cfg(test)]
mod tests_cola {
    use super::*;

    fn item(q: &mut SendQueue, machine: usize) -> usize {
        q.push(
            machine,
            format!("M{machine}"),
            "DST".into(),
            format!("d{machine}"),
            vec![1, 2, 3],
        )
    }

    fn luma(c: Color32) -> u32 {
        c.r() as u32 + c.g() as u32 + c.b() as u32
    }

    #[test]
    fn cola_usa_colores_legibles_en_cada_tema() {
        for state in [
            QueueState::Pending,
            QueueState::Sending,
            QueueState::Done,
            QueueState::Failed,
            QueueState::Cancelled,
        ] {
            let light = queue_state_color(state, false);
            let dark = queue_state_color(state, true);
            assert!(
                luma(dark) > luma(light),
                "{state:?} debe aclararse sobre fondo oscuro"
            );
        }
    }

    #[test]
    fn cola_encadena_pendientes_en_orden() {
        let mut q = SendQueue::default();
        let a = item(&mut q, 0);
        let b = item(&mut q, 1);
        assert_eq!(q.next_pending(), Some(a), "el primero en entrar va primero");
        assert!(q.set_state(a, QueueState::Sending));
        assert_eq!(q.next_pending(), Some(b), "el activo no se repite");
        assert!(q.set_state(a, QueueState::Done));
        assert_eq!(q.pending(), 1);
        assert_eq!(q.count_for(0), 0);
        assert_eq!(q.count_for(1), 1);
    }

    #[test]
    fn cola_quita_terminados_pero_no_el_activo() {
        let mut q = SendQueue::default();
        let a = item(&mut q, 0);
        let b = item(&mut q, 0);
        assert!(q.set_state(a, QueueState::Sending));
        assert!(!q.remove(a), "el ítem en envío no se puede quitar");
        assert!(q.set_state(b, QueueState::Failed));
        assert!(q.remove(b));
        assert_eq!(q.items.len(), 1);
        assert_eq!(q.items[0].id, a);
    }

    #[test]
    fn cola_reindexa_al_borrar_una_maquina() {
        let mut q = SendQueue::default();
        let a = item(&mut q, 0);
        let b = item(&mut q, 1);
        let c = item(&mut q, 2);
        assert!(q.set_state(a, QueueState::Done));
        q.remove_machine(0);
        assert_eq!(q.items.len(), 2);
        assert_eq!(q.get(b).unwrap().machine, 0, "la máquina 1 pasa a 0");
        assert_eq!(q.get(c).unwrap().machine, 1, "la máquina 2 pasa a 1");
        q.clear_finished();
        assert_eq!(q.items.len(), 2, "los pendientes se conservan");
    }
}

#[cfg(test)]
mod tests_transformaciones {
    use super::*;

    fn estado() -> EditState {
        let mut e = EditState::default();
        let sq = vec![(0.0, 0.0), (20.0, 0.0), (20.0, 10.0), (0.0, 10.0)];
        e.objects.push(design::EmbObject::open(design::ObjKind::Fill, sq, 0));
        e.selected = vec![0];
        e
    }

    fn caja(e: &EditState) -> ((f32, f32), (f32, f32)) {
        viewer::object_bbox(&e.objects[0]).unwrap()
    }

    #[test]
    fn espejo_doble_vuelve_al_original() {
        let mut e = estado();
        let antes = caja(&e);
        transform_selected(&mut e, Xf::MirrorH);
        transform_selected(&mut e, Xf::MirrorH);
        let despues = caja(&e);
        assert!((antes.0 .0 - despues.0 .0).abs() < 1e-4);
        assert!((antes.0 .1 - despues.0 .1).abs() < 1e-4);
        assert!((antes.1 .0 - despues.1 .0).abs() < 1e-4);
        assert!((antes.1 .1 - despues.1 .1).abs() < 1e-4);
    }

    #[test]
    fn girar_cuatro_veces_conserva_la_caja() {
        let mut e = estado();
        let antes = caja(&e);
        for _ in 0..4 {
            transform_selected(&mut e, Xf::Rot90);
        }
        let despues = caja(&e);
        assert!((antes.0 .0 - despues.0 .0).abs() < 1e-3);
        assert!((antes.0 .1 - despues.0 .1).abs() < 1e-3);
        assert!((antes.1 .0 - despues.1 .0).abs() < 1e-3);
        assert!((antes.1 .1 - despues.1 .1).abs() < 1e-3);
    }

    #[test]
    fn escala_relativa_respeta_el_centro() {
        let mut e = estado();
        let (min, max) = caja(&e);
        let (cx, cy) = ((min.0 + max.0) / 2.0, (min.1 + max.1) / 2.0);
        transform_selected(&mut e, Xf::Scale(2.0, 0.5));
        let (min2, max2) = caja(&e);
        assert!(((max2.0 - min2.0) - 40.0).abs() < 1e-4, "ancho x2");
        assert!(((max2.1 - min2.1) - 5.0).abs() < 1e-4, "alto x0.5");
        assert!(((min2.0 + max2.0) / 2.0 - cx).abs() < 1e-4, "centro X fijo");
        assert!(((min2.1 + max2.1) / 2.0 - cy).abs() < 1e-4, "centro Y fijo");
    }

    #[test]
    fn inclinacion_desplaza_x_segun_y() {
        let mut e = estado();
        transform_selected(&mut e, Xf::Skew(45.0));
        // Skew 45° alrededor del centro (10, 5): x' = x + (y - 5).
        let esperado = [(-5.0, 0.0), (15.0, 0.0), (25.0, 10.0), (5.0, 10.0)];
        for (p, q) in e.objects[0].points.iter().zip(esperado) {
            assert!((p.0 - q.0).abs() < 1e-4, "x {} != {}", p.0, q.0);
            assert!((p.1 - q.1).abs() < 1e-4, "y {} != {}", p.1, q.1);
        }
    }
}

#[cfg(test)]
mod tests_secuencia {
    use super::*;

    /// Tres trazos horizontales separados; el color sirve de identidad.
    fn estado() -> EditState {
        let mut e = EditState::default();
        for (k, x) in [(0usize, 0.0_f32), (1, 100.0), (2, 200.0)] {
            e.objects.push(design::EmbObject::open(
                design::ObjKind::Run,
                vec![(x, 0.0), (x + 10.0, 0.0)],
                k,
            ));
        }
        e
    }

    fn colores(e: &EditState) -> Vec<usize> {
        e.objects.iter().map(|o| o.color).collect()
    }

    #[test]
    fn saltos_miden_final_contra_inicio_siguiente() {
        let mut e = estado();
        // El objeto 1 termina en 110 y el 2 empieza en 200: 90 mm. El 0 -> 1 son 90.
        let saltos = sequence_jumps(&e.objects);
        assert_eq!(saltos.len(), 2);
        assert!((saltos[0] - 90.0).abs() < 1e-4, "{:?}", saltos);
        assert!((saltos[1] - 90.0).abs() < 1e-4, "{:?}", saltos);
        // Invertir el sentido mueve la entrada al otro extremo: el objeto 1
        // pasaría a empezar en 110 y a terminar en 100.
        e.objects[1].reverse_points();
        let (ini, fin) = viewer::object_endpoints(&e.objects[1]);
        assert_eq!((ini, fin), ((110.0, 0.0), (100.0, 0.0)));
        let saltos = sequence_jumps(&e.objects);
        assert!((saltos[0] - 100.0).abs() < 1e-4, "{:?}", saltos);
    }

    #[test]
    fn subir_y_bajar_conserva_el_bloque_seleccionado() {
        let mut e = estado();
        e.selected = vec![1, 2];
        assert!(move_selected_order(&mut e, true));
        assert_eq!(colores(&e), vec![1, 2, 0], "el bloque sube junto");
        assert_eq!(e.selected, vec![0, 1], "la selección sigue al bloque");
        assert!(move_selected_order(&mut e, false));
        assert_eq!(colores(&e), vec![0, 1, 2]);
        assert_eq!(e.selected, vec![1, 2]);
        assert_eq!(e.undo.len(), 2, "cada reordenación deja un paso de deshacer");
    }

    #[test]
    fn los_extremos_no_mueven_ni_pierden_la_seleccion() {
        let mut e = estado();
        e.selected = vec![0];
        assert!(!move_selected_order(&mut e, true), "ya es el primero");
        assert_eq!(colores(&e), vec![0, 1, 2]);
        assert_eq!(e.selected, vec![0]);
        e.selected = vec![2];
        assert!(!move_selected_order(&mut e, false), "ya es el último");
        assert_eq!(colores(&e), vec![0, 1, 2]);
        assert_eq!(e.selected, vec![2]);
        assert!(e.undo.is_empty(), "sin cambio no se ensucia el historial");
    }

    #[test]
    fn mover_al_inicio_o_al_final_ordena_el_bloque() {
        let mut e = estado();
        e.selected = vec![1, 2];
        assert!(move_selected_to_edge(&mut e, false));
        assert_eq!(colores(&e), vec![1, 2, 0], "el bloque conserva su orden");
        assert_eq!(e.selected, vec![0, 1]);
        e.selected = vec![0];
        assert!(move_selected_to_edge(&mut e, true));
        assert_eq!(colores(&e), vec![2, 0, 1]);
        assert_eq!(e.selected, vec![2]);
        assert!(
            !move_selected_to_edge(&mut e, true),
            "ya está al final: no hay cambio que deshacer"
        );
    }

    #[test]
    fn sentido_invertido_intercambia_entrada_y_salida() {
        let mut obj = design::EmbObject::open(
            design::ObjKind::Run,
            vec![(0.0, 0.0), (10.0, 0.0), (10.0, 5.0)],
            0,
        );
        let (ini, fin) = viewer::object_endpoints(&obj);
        assert_eq!((ini, fin), ((0.0, 0.0), (10.0, 5.0)));
        obj.reverse_points();
        let (ini, fin) = viewer::object_endpoints(&obj);
        assert_eq!((ini, fin), ((10.0, 5.0), (0.0, 0.0)));
    }
}

#[cfg(test)]
mod tests_docs {
    /// Reconstruye el orden de pestañas insertando el documento activo.
    fn order(inactive: &[char], active: usize, label: char) -> Vec<char> {
        let mut v = inactive.to_vec();
        v.insert(active, label);
        v
    }

    #[test]
    fn cambiar_de_pestana_conserva_el_orden() {
        let labels = ['A', 'B', 'C'];
        for old in 0..3 {
            for target in 0..3 {
                if old == target {
                    continue;
                }
                let mut inactive: Vec<char> = labels
                    .iter()
                    .copied()
                    .filter(|c| *c != labels[old])
                    .collect();
                let before = order(&inactive, old, labels[old]);
                let src = if target < old { target } else { target - 1 };
                let next = inactive.remove(src);
                let insert = if target > old { old } else { old - 1 };
                inactive.insert(insert, labels[old]);
                let after = order(&inactive, target, next);
                assert_eq!(before, after, "old={old} target={target}");
            }
        }
    }

    #[test]
    fn documento_nuevo_se_anade_al_final() {
        let labels = ['A', 'B', 'C'];
        for old in 0..3 {
            let mut inactive: Vec<char> = labels
                .iter()
                .copied()
                .filter(|c| *c != labels[old])
                .collect();
            inactive.insert(old, labels[old]);
            let active = inactive.len();
            let after = order(&inactive, active, 'N');
            assert_eq!(
                after,
                vec!['A', 'B', 'C', 'N'],
                "old={old} debe dejar la pestaña nueva al final"
            );
        }
    }

    #[test]
    fn cerrar_la_pestana_activa_mantiene_el_resto() {
        // [A,B,C] con B activo (old=1): al cerrar, C pasa a activo.
        let total = 3;
        let old = 1;
        let target = if old + 1 < total { old + 1 } else { old - 1 };
        assert_eq!(target, 2);
        let new_active = if target > old { target - 1 } else { target };
        assert_eq!(new_active, 1, "C ocupa el hueco de B");
    }

    #[test]
    fn nuevo_grupo_usa_el_primero_libre() {
        use crate::primer_grupo_libre;
        assert_eq!(primer_grupo_libre(&[]), Some(0));
        assert_eq!(primer_grupo_libre(&[Some(0), Some(0)]), Some(1));
        assert_eq!(
            primer_grupo_libre(&[Some(0), Some(2), Some(1)]),
            Some(3),
            "rellena el hueco antes de usar el 4"
        );
        assert_eq!(
            primer_grupo_libre(&[Some(0), Some(1), Some(2), Some(3), Some(4)]),
            None,
            "con cinco grupos usados no hay hueco"
        );
    }

    #[test]
    fn portapapeles_es_por_documento() {
        use crate::design::{EmbObject, ObjKind};
        use crate::viewer::EditState;
        let mut a = EditState::default();
        let mut b = EditState::default();
        a.objects.push(EmbObject::open(
            ObjKind::Run,
            vec![(0.0, 0.0), (10.0, 0.0)],
            0,
        ));
        a.selected = vec![0];
        a.copy_selection();
        assert_eq!(a.clipboard.len(), 1, "el documento A copia su objeto");
        assert!(
            b.clipboard.is_empty(),
            "el documento B no ve el portapapeles de A"
        );
        assert!(!b.paste(), "pegar en B no debe crear objetos");
        assert!(b.objects.is_empty());
        assert!(a.paste(), "pegar en A usa su propio portapapeles");
        assert_eq!(a.objects.len(), 2);
    }
}

/// Relleno de texto desde una imagen: traza el contorno y comprueba que las
/// líneas quedan dentro de la silueta y respetan el agujero.
#[cfg(test)]
mod tests_text_fill {
    use crate::{autodigitize, design};

    fn guardar(nombre: &str, img: &image::RgbaImage) -> std::path::PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!("ec_textfill_{}_{}.png", std::process::id(), nombre));
        img.save(&p).expect("guardar PNG de prueba");
        p
    }

    fn circulo(w: u32, cx: f32, cy: f32, r: f32, negro: bool) -> image::RgbaImage {
        image::RgbaImage::from_fn(w, w, |x, y| {
            let d = ((x as f32 - cx).powi(2) + (y as f32 - cy).powi(2)).sqrt();
            let dentro = d <= r;
            if dentro == negro {
                image::Rgba([0, 0, 0, 255])
            } else {
                image::Rgba([255, 255, 255, 255])
            }
        })
    }

    #[test]
    fn rellena_una_silueta_trazada_de_png() {
        let img = circulo(180, 90.0, 90.0, 55.0, true);
        let path = guardar("disco", &img);
        let mut opts = autodigitize::TraceOptions::default();
        opts.target_w_mm = 70.0;
        opts.min_area_mm2 = 1.0;
        opts.keep_holes = true;
        let shapes = autodigitize::trace_png_with(&path, &opts).expect("trazar PNG");
        let shape = shapes
            .into_iter()
            .max_by(|a, b| area(&a.outer).total_cmp(&area(&b.outer)))
            .expect("una forma");
        assert!(shape.outer.len() >= 8);

        let fill = design::TextFillOptions {
            text: "TEXTO".into(),
            font: 0,
            size: 5.0,
            line_step: 1.35,
            density: 0.8,
            color: 0,
            repeat: true,
        };
        let objs = design::text_fill_objects(&shape.outer, &shape.holes, &fill);
        assert!(objs.len() >= 4, "líneas: {}", objs.len());
        for o in &objs {
            assert_eq!(o.kind, design::ObjKind::Lettering);
            assert_eq!(o.envelope.len(), 2);
            let (x0, y) = o.envelope[0];
            let x1 = o.envelope[1].0;
            assert!(x0 < x1);
            // El centro de la línea está dentro del disco (radio ~21 mm).
            let ym = y + 2.5;
            assert!(x1 - x0 <= 44.0, "línea demasiado ancha: {}", x1 - x0);
            assert!(x0 * x0 + ym * ym <= 470.0, "inicio fuera: {x0},{ym}");
        }
        // La imagen solo es plantilla: no hay ningún objeto de imagen.
        assert!(objs
            .iter()
            .all(|o| o.kind == design::ObjKind::Lettering));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn el_agujero_trazado_deja_hueco_en_el_relleno() {
        let mut img = circulo(180, 90.0, 90.0, 55.0, true);
        // Borrar un disco interior (dona).
        for y in 0..180u32 {
            for x in 0..180u32 {
                let d = ((x as f32 - 90.0).powi(2) + (y as f32 - 90.0).powi(2)).sqrt();
                if d < 20.0 {
                    img.put_pixel(x, y, image::Rgba([255, 255, 255, 255]));
                }
            }
        }
        let path = guardar("dona", &img);
        let mut opts = autodigitize::TraceOptions::default();
        opts.target_w_mm = 70.0;
        opts.min_area_mm2 = 1.0;
        opts.keep_holes = true;
        let shapes = autodigitize::trace_png_with(&path, &opts).expect("trazar dona");
        let shape = shapes
            .into_iter()
            .max_by(|a, b| area(&a.outer).total_cmp(&area(&b.outer)))
            .expect("una forma");
        assert!(!shape.holes.is_empty(), "la dona debe conservar el agujero");

        let fill = design::TextFillOptions {
            text: "X".into(),
            font: 0,
            size: 4.0,
            line_step: 1.35,
            density: 0.8,
            color: 0,
            repeat: false,
        };
        let objs = design::text_fill_objects(&shape.outer, &shape.holes, &fill);
        assert!(!objs.is_empty());
        // Cerca del centro (y≈0) ninguna línea debe cruzar el hueco.
        let cruza = objs.iter().any(|o| {
            let (x0, y) = o.envelope[0];
            let x1 = o.envelope[1].0;
            (y + 2.0).abs() < 3.0 && x0 < -2.0 && x1 > 2.0
        });
        assert!(!cruza, "una línea cruzó el agujero central");
        let _ = std::fs::remove_file(path);
    }

    fn area(p: &[(f32, f32)]) -> f32 {
        if p.len() < 3 {
            return 0.0;
        }
        let mut a = 0.0;
        for i in 0..p.len() {
            let q = p[(i + 1) % p.len()];
            a += p[i].0 * q.1 - q.0 * p[i].1;
        }
        a.abs() * 0.5
    }
}
