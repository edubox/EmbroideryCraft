// SPDX-License-Identifier: GPL-3.0-or-later
//! Barra de menús completa del editor. Las acciones aún no implementadas
//! muestran un aviso en la barra de estado para que la interfaz quede
//! completa sin bloquear el trabajo.

use eframe::egui::{self, Ui};

use crate::viewer::{self, StubTool, Tool};
use crate::{apply_toolbar_group, design, i18n, transform_selected, App, Screen, Xf};
use crate::i18n::{t, tf};

pub fn draw_menu_bar(ui: &mut Ui, app: &mut App) {
    for key in [
        "Archivo", "Editar", "Ver", "Diseño", "Objeto", "Organizar", "Función", "Puntada",
        "Gráficos", "Configuración", "Ventana", "Ayuda",
    ] {
        ui.menu_button(t(key), |ui| match key {
            "Archivo" => archivo(ui, app),
            "Editar" => editar(ui, app),
            "Ver" => ver(ui, app),
            "Diseño" => diseno(ui, app),
            "Objeto" => objeto(ui, app),
            "Organizar" => organizar(ui, app),
            "Función" => funcion(ui, app),
            "Puntada" => puntada(ui, app),
            "Gráficos" => graficos(ui, app),
            "Configuración" => configuracion(ui, app),
            "Ventana" => ventana(ui, app),
            "Ayuda" => ayuda(ui, app),
            _ => {}
        });
        ui.add_space(2.0);
    }
}

// ── Utilidades ────────────────────────────────────────────────────────

fn recompile(app: &mut App) {
    app.recompile();
}

/// Intercambia los dos bordes (A/B) de las columnas seleccionadas.
fn intercambiar_lados(app: &mut App) {
    if app.edit.selected.is_empty() {
        app.message = t("Selecciona una columna de dos bordes").into();
        return;
    }
    app.edit.snapshot();
    let mut n = 0;
    for i in app.edit.selected.clone() {
        let Some(o) = app.edit.objects.get_mut(i) else {
            continue;
        };
        if matches!(
            o.kind,
            design::ObjKind::InputA | design::ObjKind::InputB | design::ObjKind::InputC
        ) && o.points.len() >= 4
            && o.points.len() % 2 == 0
        {
            for c in o.points.chunks_exact_mut(2) {
                c.swap(0, 1);
            }
            if o.handles.len() == o.points.len() {
                for c in o.handles.chunks_exact_mut(2) {
                    c.swap(0, 1);
                }
            }
            n += 1;
        }
    }
    if n > 0 {
        recompile(app);
        app.message = tf("Lados intercambiados en {} columna(s)", &[&format!("{n:}")]);
    } else {
        app.message = t("La selección no tiene columnas de dos bordes").into();
    }
}

/// Aplica una envolvente predefinida: 0 puente, 1 banderín, 2 perspectiva, 3 diamante.
fn envolvente_preset(app: &mut App, preset: usize) {
    if app.edit.selected.is_empty() {
        app.message = t("Selecciona uno o más objetos para la envolvente").into();
        return;
    }
    app.edit.snapshot();
    let mut n = 0;
    for i in app.edit.selected.clone() {
        let Some(o) = app.edit.objects.get_mut(i) else {
            continue;
        };
        if o.kind == design::ObjKind::Lettering {
            o.env_nodes.clear();
            o.envelope.clear();
            o.text_wave = 0.0;
            o.text_arch = 0.0;
            match preset {
                0 => o.text_arch = 10.0,
                1 => {
                    o.text_arch = -6.0;
                    o.text_wave = 3.0;
                    o.text_wave_period = 18.0;
                }
                2 => {
                    o.text_arch = 6.0;
                    o.text_wave = 1.5;
                    o.text_wave_period = 60.0;
                }
                _ => {
                    if o.make_text_curve() {
                        if let Some(mid) = o.env_nodes.get_mut(1) {
                            mid.p.1 -= 14.0;
                            mid.h_in.1 -= 14.0;
                            mid.h_out.1 -= 14.0;
                        }
                        o.refresh_envelope();
                    }
                }
            }
        } else {
            let mut lo = (f32::MAX, f32::MAX);
            let mut hi = (f32::MIN, f32::MIN);
            for p in &o.points {
                lo.0 = lo.0.min(p.0);
                lo.1 = lo.1.min(p.1);
                hi.0 = hi.0.max(p.0);
                hi.1 = hi.1.max(p.1);
            }
            let w = hi.0 - lo.0;
            if w <= 0.01 {
                continue;
            }
            let deform = |p: (f32, f32)| -> (f32, f32) {
                let t = ((p.0 - lo.0) / w).clamp(0.0, 1.0);
                let s = (t * std::f32::consts::PI).sin();
                let dy = match preset {
                    0 => 12.0 * s,
                    1 => -8.0 * s + 2.5 * (4.0 * t * std::f32::consts::PI).sin(),
                    2 => 6.0 * s + (t - 0.5) * 5.0,
                    _ => 14.0 * (1.0 - (2.0 * t - 1.0).abs()) - 7.0,
                };
                (p.0, p.1 + dy)
            };
            for p in &mut o.points {
                *p = deform(*p);
            }
            for h in &mut o.handles {
                h.0 = deform(h.0);
                h.1 = deform(h.1);
            }
            for hole in &mut o.holes {
                for p in hole.iter_mut() {
                    *p = deform(*p);
                }
            }
        }
        n += 1;
    }
    if n > 0 {
        recompile(app);
        let nombre = [t("Puente"), t("Banderín"), t("Perspectiva"), t("Diamante")][preset.min(3)];
        app.message = tf("Envolvente «{}» aplicada a {} objeto(s)", &[&format!("{nombre:}"), &format!("{n:}")]);
    } else {
        app.message = t("No se pudo aplicar la envolvente a la selección").into();
    }
}

/// Muestra la prenda en la vista 3D.
fn mostrar_producto(app: &mut App) {
    app.view3d.fabric = crate::preview3d::Fabric::Tee;
    app.view3d.show_fabric = true;
    app.show_3d = true;
    app.message = t("Vista 3D sobre camiseta (elige la prenda en la ventana)").into();
}

/// Muestra el efecto bling (lentejuelas y relieve exagerado) en 3D.
fn mostrar_bling(app: &mut App) {
    app.show_3d = true;
    app.view3d.relief = 2.0;
    app.show_sequins = true;
    app.message = t("Bling: volumen 3D exagerado y lentejuelas activadas").into();
}

/// Inserta una parada al inicio de la rama seleccionada.
fn ramificacion(app: &mut App) {
    if app.edit.objects.is_empty() {
        app.message = t("No hay objetos para ramificar").into();
        return;
    }
    let first = app.edit.selected.iter().min().copied().unwrap_or(0);
    let mut index = 0usize;
    for (i, o) in app.edit.objects.iter().enumerate() {
        if i >= first {
            break;
        }
        index += design::compile_objects(std::slice::from_ref(o), "").stitches.len();
    }
    if let Some(d) = app.design.as_mut() {
        d.insert_function(design::FunctionMark {
            index,
            kind: design::StitchFunction::Stop,
        });
        app.message = tf("Ramificación: parada antes de la puntada {}", &[&format!("{index:}")]);
    } else {
        app.message = t("Genera las puntadas antes de ramificar").into();
    }
}

/// Encoge los rellenos seleccionados para quitar el solape con el contorno.
fn eliminar_solapamientos(app: &mut App) {
    if app.edit.selected.is_empty() {
        app.message = t("Selecciona rellenos para eliminar solapamientos").into();
        return;
    }
    app.edit.snapshot();
    let mut n = 0;
    for i in app.edit.selected.clone() {
        if let Some(o) = app.edit.objects.get_mut(i) {
            if o.fill_on {
                o.margin = (o.margin + 0.4).min(3.0);
                n += 1;
            }
        }
    }
    if n > 0 {
        recompile(app);
        app.message = tf("Margen interior de {} relleno(s) ajustado (0,4 mm)", &[&format!("{n:}")]);
    } else {
        app.message = t("La selección no contiene rellenos").into();
    }
}

fn abrir_compensacion(app: &mut App) {
    app.show_compensation = true;
    app.message = t("Compensación de tracción: ajusta el valor y aplica").into();
}

/// Inserta una función al final de la secuencia.
fn insertar_funcion(app: &mut App, kind: design::StitchFunction) {
    if let Some(d) = app.design.as_mut() {
        let mark = d.push_function(kind);
        app.message = tf("{} insertada en la puntada {}", &[&format!("{:}", kind.label()), &format!("{:}", mark.index)]);
    } else {
        app.message = t("Genera las puntadas antes de insertar funciones").into();
    }
}

fn abrir_dialogo_funcion(app: &mut App, editing: bool) {
    let Some(d) = app.design.as_ref() else {
        app.message = t("No hay diseño").into();
        return;
    };
    if editing {
        let Some(last) = d.functions.last().copied() else {
            app.message = t("No hay funciones que editar").into();
            return;
        };
        app.function_index = last.index;
        app.function_kind = match last.kind {
            design::StitchFunction::Stop => 0,
            design::StitchFunction::Trim => 1,
        };
    } else {
        app.function_index = d.stitches.len();
        app.function_kind = 0;
    }
    app.function_editing = editing;
    app.show_function = true;
}

/// Reduce la imagen de referencia a los colores de la paleta de hilo.
fn preparar_colores_bitmap(app: &mut App) {
    let Some(bm) = app.viewer.bitmap.as_mut() else {
        app.message = t("No hay bitmap de referencia").into();
        return;
    };
    if bm.backup.is_none() {
        bm.backup = Some(viewer::BitmapBackup {
            image: bm.image.clone(),
            center: bm.center,
            size_mm: bm.size_mm,
        });
    }
    bm.image = std::sync::Arc::new(viewer::imagen_a_paleta(&bm.image));
    bm.tex = None;
    app.message = t("Bitmap reducido a la paleta de hilo (Quitar recorte lo restaura)").into();
}

/// Recorta el bitmap de referencia a los límites del diseño activo.
fn recortar_bitmap(app: &mut App) {
    let bounds = app.design.as_ref().filter(|d| {
        d.stats.max_x > d.stats.min_x && d.stats.max_y > d.stats.min_y
    });
    let Some(d) = bounds else {
        app.message = t("No hay un diseño con tamaño para recortar").into();
        return;
    };
    let (x0, y0, x1, y1) = (d.stats.min_x, d.stats.min_y, d.stats.max_x, d.stats.max_y);
    let Some(bm) = app.viewer.bitmap.as_mut() else {
        app.message = t("No hay bitmap de referencia").into();
        return;
    };
    bm.backup = Some(viewer::BitmapBackup {
        image: bm.image.clone(),
        center: bm.center,
        size_mm: bm.size_mm,
    });
    if bm.crop_to(x0, y0, x1, y1) {
        bm.tex = None;
        app.message = t("Bitmap recortado a los límites del diseño").into();
    } else {
        bm.backup = None;
        app.message = t("El diseño no se solapa con el bitmap").into();
    }
}

fn quitar_recorte_bitmap(app: &mut App) {
    let Some(bm) = app.viewer.bitmap.as_mut() else {
        app.message = t("No hay bitmap de referencia").into();
        return;
    };
    if bm.restore_crop() {
        bm.tex = None;
        app.message = t("Recorte deshecho: bitmap original restaurado").into();
    } else {
        app.message = t("No hay un recorte que quitar").into();
    }
}

fn finalizar_recorte(app: &mut App) {
    let Some(bm) = app.viewer.bitmap.as_mut() else {
        app.message = t("No hay bitmap de referencia").into();
        return;
    };
    if bm.backup.take().is_some() {
        app.message = t("Recorte finalizado (ya no se puede deshacer)").into();
    } else {
        app.message = t("No hay recorte pendiente de finalizar").into();
    }
}

fn convertir_fuente(app: &mut App) {
    let Some(path) = rfd::FileDialog::new()
        .add_filter(t("Tipografías (TTF, OTF)"), &["ttf", "otf"])
        .add_filter(t("Todos los archivos"), &["*"])
        .set_title(t("Convertir fuente TrueType"))
        .pick_file()
    else {
        return;
    };
    match crate::fonts::add_file(&path) {
        Ok(idx) => {
            app.message = tf("Fuente convertida y disponible: {} (#{})", &[&format!("{:}", crate::fonts::name(idx)), &format!("{idx:}")]);
        }
        Err(e) => app.message = tf("No se pudo convertir la fuente: {}", &[&format!("{e:}")]),
    }
}

/// Añade un taladro circular a cada relleno seleccionado.
fn add_round_holes(app: &mut App) {
    if app.edit.selected.is_empty() {
        app.message = t("Selecciona un relleno para añadir un taladro").into();
        return;
    }
    app.edit.snapshot();
    let mut n = 0;
    for i in app.edit.selected.clone() {
        if let Some(o) = app.edit.objects.get_mut(i) {
            if o.fill_on && design::add_round_hole(o, 0.35, 24) {
                n += 1;
            }
        }
    }
    if n > 0 {
        recompile(app);
        app.message = tf("Taladro añadido a {} objeto(s)", &[&format!("{n:}")]);
    } else {
        app.message = t("No hay rellenos cerrados en la selección").into();
    }
}

pub(crate) fn set_tool(app: &mut App, tool: Tool) {
    app.edit.tool = tool;
    app.edit.pending.clear();
    app.edit.drag_start = None;
    app.edit.drag_cur = None;
    app.edit.freehand.clear();
}

/// Fusiona por espejo la selección sobre un eje en el centro de su caja.
fn mirror_selected(app: &mut App, axis: design::MirrorAxis) {
    let indices = app.edit.selected.clone();
    if indices.is_empty() {
        app.message = t("Selecciona al menos un objeto para fusionar por espejo").into();
        return;
    }
    let mut bb: Option<(f32, f32, f32, f32)> = None;
    for &i in &indices {
        if let Some((a, b)) = app.edit.objects.get(i).and_then(viewer::object_bbox) {
            bb = Some(match bb {
                Some((x0, y0, x1, y1)) => (x0.min(a.0), y0.min(a.1), x1.max(b.0), y1.max(b.1)),
                None => (a.0, a.1, b.0, b.1),
            });
        }
    }
    let Some((x0, y0, x1, y1)) = bb else {
        app.message = t("La selección no tiene geometría que reflejar").into();
        return;
    };
    let at = match axis {
        design::MirrorAxis::Vertical => (x0 + x1) * 0.5,
        design::MirrorAxis::Horizontal => (y0 + y1) * 0.5,
    };
    app.edit.snapshot();
    let res = design::mirror_merge(&mut app.edit.objects, &indices, axis, at, 0.75);
    if res.created + res.merged == 0 {
        app.edit.undo.pop();
        app.message = t("Fusión por espejo: no hay objetos válidos en la selección").into();
        return;
    }
    app.edit.selected = res.selected;
    recompile(app);
    app.message = tf("Fusión por espejo ({}): {} copias, {} trazos unidos{}", &[&format!("{:}", axis.label()), &format!("{:}", res.created), &format!("{:}", res.merged), &format!("{:}", if res.skipped > 0 {
            tf(", {} omitidos", &[&format!("{:}", res.skipped)])
        } else {
            String::new()
        })]);
}

/// Marca u omite la última puntada de los objetos seleccionados.
fn set_omit_last_selected(app: &mut App, omit: bool) {
    if app.edit.selected.is_empty() {
        app.message = t("Selecciona al menos un objeto").into();
        return;
    }
    app.edit.snapshot();
    let mut n = 0;
    for i in app.edit.selected.clone() {
        if let Some(o) = app.edit.objects.get_mut(i) {
            if o.locked {
                continue;
            }
            o.omit_last = omit;
            n += 1;
        }
    }
    if n == 0 {
        app.edit.undo.pop();
        app.message = t("Los objetos seleccionados están bloqueados").into();
        return;
    }
    recompile(app);
    app.message = if omit {
        tf("Última puntada omitida en {} objeto(s)", &[&format!("{n:}")])
    } else {
        tf("Última puntada conservada en {} objeto(s)", &[&format!("{n:}")])
    };
}

/// Aplica un motivo de relleno a los objetos seleccionados (o al valor por
/// defecto si no hay selección). Si un objeto tenía el relleno apagado, se
/// enciende: así el motivo elegido se ve de inmediato en el lienzo.
pub fn apply_fill_pattern(app: &mut App, pat: usize) {
    let name = t(design::FILL_PATTERN_NAMES[pat % 12]);
    if app.edit.selected.is_empty() {
        app.edit.new_fill_pattern = pat % 12;
        app.message = tf("Motivo de relleno para objetos nuevos: {}", &[&format!("{name:}")]);
        return;
    }
    app.edit.snapshot();
    let mut n = 0;
    let mut turned_on = 0;
    for i in app.edit.selected.clone() {
        if let Some(o) = app.edit.objects.get_mut(i) {
            if o.locked {
                continue;
            }
            o.fill_pattern = pat % 12;
            if !o.fill_on {
                o.fill_on = true;
                o.outline_on = false;
                turned_on += 1;
            }
            n += 1;
        }
    }
    if n == 0 {
        app.edit.undo.pop();
        app.message = t("Los objetos seleccionados están bloqueados").into();
        return;
    }
    recompile(app);
    app.edit.new_fill_pattern = pat % 12;
    app.message = if turned_on > 0 {
        tf("Motivo «{}» aplicado a {} objeto(s); relleno activado en {}", &[&format!("{name:}"), &format!("{n:}"), &format!("{turned_on:}")])
    } else {
        tf("Motivo «{}» aplicado a {} objeto(s)", &[&format!("{name:}"), &format!("{n:}")])
    };
}

/// Aplica un motivo de contorno a los objetos seleccionados (o al valor por
/// defecto si no hay selección). Si el contorno estaba apagado, se enciende.
pub fn apply_outline_pattern(app: &mut App, pat: usize) {
    let name = t(design::OUTLINE_PATTERN_NAMES[pat % 12]);
    if app.edit.selected.is_empty() {
        app.edit.new_outline_pattern = pat % 12;
        app.message = tf("Motivo de contorno para objetos nuevos: {}", &[&format!("{name:}")]);
        return;
    }
    app.edit.snapshot();
    let mut n = 0;
    let mut turned_on = 0;
    for i in app.edit.selected.clone() {
        if let Some(o) = app.edit.objects.get_mut(i) {
            if o.locked {
                continue;
            }
            o.outline_pattern = pat % 12;
            if !o.outline_on {
                o.outline_on = true;
                turned_on += 1;
            }
            n += 1;
        }
    }
    if n == 0 {
        app.edit.undo.pop();
        app.message = t("Los objetos seleccionados están bloqueados").into();
        return;
    }
    recompile(app);
    app.edit.new_outline_pattern = pat % 12;
    app.message = if turned_on > 0 {
        tf("Contorno «{}» aplicado a {} objeto(s); contorno activado en {}", &[&format!("{name:}"), &format!("{n:}"), &format!("{turned_on:}")])
    } else {
        tf("Contorno «{}» aplicado a {} objeto(s)", &[&format!("{name:}"), &format!("{n:}")])
    };
}

/// Aplica o quita un efecto del menú Efectos en la selección. Si no hay
/// selección, cambia el efecto de los objetos nuevos.
pub fn apply_effect(app: &mut App, fx: design::Effect) {
    let label = fx.label();
    if app.edit.selected.is_empty() {
        app.edit.new_effect = fx;
        app.edit.new_effect_amount = if fx == design::Effect::None {
            0.0
        } else {
            fx.default_amount()
        };
        app.message = if fx == design::Effect::None {
            t("Efectos desactivados para objetos nuevos").into()
        } else {
            tf("Efecto «{}» para objetos nuevos", &[&format!("{label:}")])
        };
        return;
    }
    app.edit.snapshot();
    let mut n = 0;
    for i in app.edit.selected.clone() {
        if let Some(o) = app.edit.objects.get_mut(i) {
            if o.locked {
                continue;
            }
            // Volver a elegir el mismo efecto lo quita.
            let next = if o.effect == fx {
                design::Effect::None
            } else {
                fx
            };
            o.effect = next;
            o.effect_amount = if next == design::Effect::None {
                0.0
            } else {
                next.default_amount()
            };
            n += 1;
        }
    }
    if n == 0 {
        app.edit.undo.pop();
        app.message = t("Los objetos seleccionados están bloqueados").into();
        return;
    }
    recompile(app);
    app.message = if fx == design::Effect::None {
        tf("Efecto quitado en {} objeto(s)", &[&format!("{n:}")])
    } else {
        tf("Efecto «{}» aplicado a {} objeto(s)", &[&format!("{label:}"), &format!("{n:}")])
    };
}

/// Activa o desactiva el contorno de los objetos seleccionados.
fn set_outline(app: &mut App, on: bool) {
    if app.edit.selected.is_empty() {
        app.edit.new_outline_on = on;
        app.message = if on {
            t("Contorno activado para objetos nuevos").into()
        } else {
            t("Contorno desactivado para objetos nuevos").into()
        };
        return;
    }
    app.edit.snapshot();
    for i in app.edit.selected.clone() {
        if let Some(o) = app.edit.objects.get_mut(i) {
            if !o.locked {
                o.outline_on = on;
            }
        }
    }
    recompile(app);
    app.message = if on {
        t("Contorno activado en la selección").into()
    } else {
        t("Contorno desactivado en la selección").into()
    };
}

/// Quita todos los agujeros de los rellenos seleccionados (o de todos si no
/// hay selección) para volver a coser esas zonas.
fn fill_holes_selected(app: &mut App) {
    let targets: Vec<usize> = if app.edit.selected.is_empty() {
        app.edit
            .objects
            .iter()
            .enumerate()
            .filter(|(_, o)| o.kind == design::ObjKind::Fill && !o.locked && !o.holes.is_empty())
            .map(|(i, _)| i)
            .collect()
    } else {
        app.edit.selected.clone()
    };
    if targets.is_empty() {
        app.message = t("No hay agujeros que rellenar").into();
        return;
    }
    if targets
        .iter()
        .any(|&i| app.edit.objects.get(i).map(|o| !o.holes.is_empty()).unwrap_or(false))
    {
        app.edit.snapshot();
    }
    let mut removed = 0;
    for i in targets {
        if let Some(o) = app.edit.objects.get_mut(i) {
            if o.kind == design::ObjKind::Fill && !o.locked {
                removed += o.holes.len();
                o.holes.clear();
            }
        }
    }
    if removed == 0 {
        app.message = t("No hay agujeros que rellenar").into();
        return;
    }
    recompile(app);
    app.message = tf("{} agujero(s) rellenados", &[&format!("{removed:}")]);
}

/// Activa o quita la puntada de base (laydown) en los rellenos seleccionados
/// o, si no hay selección, en todos los rellenos.
fn toggle_laydown_selected(app: &mut App) {
    let targets: Vec<usize> = if app.edit.selected.is_empty() {
        app.edit
            .objects
            .iter()
            .enumerate()
            .filter(|(_, o)| o.kind == design::ObjKind::Fill && !o.locked)
            .map(|(i, _)| i)
            .collect()
    } else {
        app.edit
            .selected
            .iter()
            .copied()
            .filter(|&i| {
                app.edit
                    .objects
                    .get(i)
                    .map(|o| o.kind == design::ObjKind::Fill && !o.locked)
                    .unwrap_or(false)
            })
            .collect()
    };
    if targets.is_empty() {
        app.message = t("Puntada de base: selecciona un relleno").into();
        return;
    }
    let enable = targets.iter().any(|&i| !app.edit.objects[i].laydown);
    app.edit.snapshot();
    for i in targets {
        if let Some(o) = app.edit.objects.get_mut(i) {
            o.laydown = enable;
        }
    }
    recompile(app);
    app.message = if enable {
        t("Puntada de base activada (rejilla cruzada bajo el relleno)").into()
    } else {
        t("Puntada de base desactivada").into()
    };
}

/// Mezcla los dos primeros contornos cerrados seleccionados creando formas
/// intermedias (geometría y color interpolados).
pub fn blend_selected(app: &mut App) {
    let sel: Vec<usize> = app
        .edit
        .selected
        .iter()
        .copied()
        .filter(|&i| {
            app.edit
                .objects
                .get(i)
                .map(|o| {
                    !o.locked
                        && o.kind != design::ObjKind::Lettering
                        && design::is_closed_contour(o)
                })
                .unwrap_or(false)
        })
        .collect();
    if sel.len() < 2 {
        app.message =
            t("Mezcla: selecciona dos contornos cerrados (rellenos o trazos cerrados)").into();
        return;
    }
    let a = app.edit.objects[sel[0]].clone();
    let b = app.edit.objects[sel[1]].clone();
    let steps = app.edit.blend_steps.clamp(1, 10);
    let objs = design::blend_objects(&a, &b, steps);
    if objs.is_empty() {
        app.message = t("Mezcla: los dos objetos deben ser contornos cerrados").into();
        return;
    }
    app.edit.snapshot();
    let first = app.edit.objects.len();
    let n = objs.len();
    app.edit.objects.extend(objs);
    app.edit.selected = (first..first + n).collect();
    recompile(app);
    app.message = tf("Mezcla: {} forma(s) intermedias creadas", &[&format!("{n:}")]);
}

/// Activa/desactiva el underlay en la selección (o en los objetos nuevos).
fn set_underlay(app: &mut App, on: bool) {
    if app.edit.selected.is_empty() {
        app.edit.new_underlay = on;
        app.message = if on {
            t("Underlay activado para objetos nuevos").into()
        } else {
            t("Underlay desactivado para objetos nuevos").into()
        };
        return;
    }
    app.edit.snapshot();
    for i in app.edit.selected.clone() {
        if let Some(o) = app.edit.objects.get_mut(i) {
            if !o.locked {
                o.underlay = on;
            }
        }
    }
    recompile(app);
    app.message = if on {
        t("Underlay activado en la selección").into()
    } else {
        t("Underlay desactivado en la selección").into()
    };
}

fn fit_design(app: &mut App) {
    let Some(canvas) = app.viewer.last_canvas else {
        return;
    };
    let bbox = if let Some(d) = &app.design {
        Some((d.stats.min_x, d.stats.min_y, d.stats.max_x, d.stats.max_y))
    } else if !app.edit.objects.is_empty() {
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for o in &app.edit.objects {
            for (px, py) in &o.points {
                x0 = x0.min(*px);
                y0 = y0.min(*py);
                x1 = x1.max(*px);
                y1 = y1.max(*py);
            }
        }
        Some((x0, y0, x1, y1))
    } else {
        None
    };
    if let Some(b) = bbox {
        app.viewer.fit_to_mm(canvas, b);
    }
}

fn zoom_selected(app: &mut App) {
    if let (Some((a, b)), Some(canvas)) =
        (crate::selection_bbox(&app.edit), app.viewer.last_canvas)
    {
        app.viewer.fit_to_mm(canvas, (a.0, a.1, b.0, b.1));
    }
}

fn duplicate(app: &mut App) {
    if app.edit.duplicate_selection() {
        recompile(app);
    }
}

fn select_by_color(app: &mut App) {
    if let Some(&first) = app.edit.selected.first() {
        if let Some(obj) = app.edit.objects.get(first) {
            let color = obj.color;
            app.edit.selected = (0..app.edit.objects.len())
                .filter(|&i| app.edit.objects[i].color == color)
                .collect();
        }
    }
}

fn select_by_kind(app: &mut App) {
    if let Some(&first) = app.edit.selected.first() {
        if let Some(obj) = app.edit.objects.get(first) {
            let kind = obj.kind;
            app.edit.selected = (0..app.edit.objects.len())
                .filter(|&i| app.edit.objects[i].kind == kind)
                .collect();
        }
    }
}

fn convert_selected(app: &mut App, kind: design::ObjKind) {
    if app.edit.selected.is_empty() {
        return;
    }
    app.edit.snapshot();
    for i in app.edit.selected.clone() {
        if let Some(o) = app.edit.objects.get_mut(i) {
            o.kind = kind;
            if kind == design::ObjKind::Satin && o.width < 1.0 {
                o.width = app.edit.new_width;
            }
        }
    }
    recompile(app);
}

/// Convierte las columnas o líneas satén seleccionadas en flecos. `anchor_b`
/// elige el borde B (o el derecho en una línea satén).
fn convert_to_fringe(app: &mut App, anchor_b: bool) {
    if app.edit.selected.is_empty() {
        return;
    }
    app.edit.snapshot();
    let mut n = 0;
    let mut over = false;
    for i in app.edit.selected.clone() {
        if let Some(o) = app.edit.objects.get_mut(i) {
            if let Some(f) = design::fringe_from_satin(o, anchor_b) {
                over |= f.fringe.length_over_limit();
                *o = f;
                n += 1;
            }
        }
    }
    if n == 0 {
        app.edit.undo.pop();
        app.message = t("Solo las columnas o líneas satén se pueden convertir en flecos").into();
        return;
    }
    recompile(app);
    app.message = if over {
        tf("{} objeto(s) convertidos en flecos. El largo supera {} mm: se recortará al compilar.", &[&format!("{n:}"), &format!("{:.1}", crate::machine::MAX_STITCH_MM)])
    } else {
        tf("{} objeto(s) convertidos en flecos", &[&format!("{n:}")])
    };
}

fn set_angle_selected(app: &mut App, angle: f32) {
    if app.edit.selected.is_empty() {
        app.edit.new_angle = angle;
        return;
    }
    app.edit.snapshot();
    for i in app.edit.selected.clone() {
        if let Some(o) = app.edit.objects.get_mut(i) {
            if !o.locked {
                o.angle = angle;
            }
        }
    }
    recompile(app);
}

/// Mueve la selección un puesto hacia delante (true) o hacia atrás (false).
fn reorder_step(app: &mut App, forward: bool) {
    if app.edit.selected.is_empty() {
        return;
    }
    app.edit.snapshot();
    let mut sel = app.edit.selected.clone();
    sel.sort_unstable();
    sel.dedup();
    if forward {
        for k in (0..sel.len()).rev() {
            let i = sel[k];
            if i + 1 < app.edit.objects.len() && !sel.contains(&(i + 1)) {
                app.edit.objects.swap(i, i + 1);
                sel[k] = i + 1;
            }
        }
    } else {
        for k in 0..sel.len() {
            let i = sel[k];
            if i > 0 && !sel.contains(&(i - 1)) {
                app.edit.objects.swap(i, i - 1);
                sel[k] = i - 1;
            }
        }
    }
    app.edit.selected = sel;
    recompile(app);
}

/// Invierte el orden de los puntos de la selección (dirección de costura).
pub(crate) fn reverse_selected(app: &mut App) {
    if app.edit.selected.is_empty() {
        return;
    }
    app.edit.snapshot();
    for i in app.edit.selected.clone() {
        if let Some(o) = app.edit.objects.get_mut(i) {
            if !o.locked {
                o.reverse_points();
            }
        }
    }
    recompile(app);
}

/// Cierra las formas abiertas seleccionadas con recta o con una curva suave.
fn close_selected(app: &mut App, curved: bool) {
    if app.edit.selected.is_empty() {
        return;
    }
    app.edit.snapshot();
    for i in app.edit.selected.clone() {
        let Some(o) = app.edit.objects.get_mut(i) else { continue };
        if o.locked || o.points.len() < 2 {
            continue;
        }
        let first = o.points[0];
        let last = *o.points.last().unwrap();
        if (first.0 - last.0).hypot(first.1 - last.1) < 0.01 {
            continue;
        }
        if curved {
            let mx = (first.0 + last.0) * 0.5;
            let my = (first.1 + last.1) * 0.5;
            let dx = last.0 - first.0;
            let dy = last.1 - first.1;
            let len = dx.hypot(dy).max(1e-3);
            let bow = len * 0.18;
            o.points.push((mx - dy / len * bow, my + dx / len * bow));
        }
        o.points.push(first);
        o.sync_handles();
    }
    recompile(app);
}

/// Suaviza la polilínea de la selección con una pasada de Chaikin.
fn smooth_selected(app: &mut App) {
    if app.edit.selected.is_empty() {
        return;
    }
    app.edit.snapshot();
    for i in app.edit.selected.clone() {
        let Some(o) = app.edit.objects.get_mut(i) else { continue };
        if o.locked || o.points.len() < 3 {
            continue;
        }
        let closed = viewer::object_bbox(o).is_some()
            && o.points.len() > 2
            && (o.points[0].0 - o.points[o.points.len() - 1].0)
                .hypot(o.points[0].1 - o.points[o.points.len() - 1].1)
                < 0.01;
        let pts = o.points.clone();
        let n = pts.len();
        let mut out = Vec::with_capacity(n * 2);
        let pairs = if closed { n } else { n - 1 };
        if !closed {
            out.push(pts[0]);
        }
        for k in 0..pairs {
            let a = pts[k];
            let b = pts[(k + 1) % n];
            out.push((a.0 * 0.75 + b.0 * 0.25, a.1 * 0.75 + b.1 * 0.25));
            out.push((a.0 * 0.25 + b.0 * 0.75, a.1 * 0.25 + b.1 * 0.75));
        }
        if closed {
            out.push(out[0]);
        } else {
            out.push(pts[n - 1]);
        }
        o.points = out;
        o.handles.clear();
        o.sync_handles();
    }
    recompile(app);
}

/// Divide los objetos seleccionados por la mitad de sus puntos.
fn split_selected(app: &mut App) {
    if app.edit.selected.is_empty() {
        return;
    }
    app.edit.snapshot();
    let sel = app.edit.selected.clone();
    let mut out = Vec::with_capacity(app.edit.objects.len() + sel.len());
    let mut new_sel = Vec::new();
    for (i, o) in app.edit.objects.iter().enumerate() {
        if sel.contains(&i) && !o.locked && o.points.len() >= 4 {
            let mid = o.points.len() / 2;
            let handles = if o.handles.len() == o.points.len() {
                Some(o.handles.clone())
            } else {
                None
            };
            let mut a = o.clone();
            let mut b = o.clone();
            a.points = o.points[..=mid].to_vec();
            b.points = o.points[mid..].to_vec();
            if let Some(h) = handles {
                a.handles = h[..=mid].to_vec();
                b.handles = h[mid..].to_vec();
            }
            a.group = 0;
            b.group = 0;
            new_sel.push(out.len());
            out.push(a);
            new_sel.push(out.len());
            out.push(b);
        } else {
            out.push(o.clone());
        }
    }
    app.edit.objects = out;
    app.edit.selected = new_sel;
    recompile(app);
}

/// Reparte los centros de la selección a intervalos iguales.
fn distribute_selected(app: &mut App, horizontal: bool) {
    let mut items: Vec<(usize, f32)> = app
        .edit
        .selected
        .iter()
        .copied()
        .filter_map(|i| {
            let o = app.edit.objects.get(i)?;
            if o.locked {
                return None;
            }
            let bb = viewer::object_bbox(o)?;
            let c = if horizontal {
                (bb.0 .0 + bb.1 .0) * 0.5
            } else {
                (bb.0 .1 + bb.1 .1) * 0.5
            };
            Some((i, c))
        })
        .collect();
    if items.len() < 3 {
        return;
    }
    items.sort_by(|a, b| a.1.total_cmp(&b.1));
    let first = items.first().unwrap().1;
    let last = items.last().unwrap().1;
    let n = items.len() as f32;
    let step = (last - first) / (n - 1.0);
    app.edit.snapshot();
    for (k, (i, c)) in items.iter().enumerate() {
        if k == 0 || k + 1 == items.len() {
            continue;
        }
        let target = first + step * k as f32;
        let delta = target - c;
        if let Some(o) = app.edit.objects.get_mut(*i) {
            if horizontal {
                o.translate(delta, 0.0);
            } else {
                o.translate(0.0, delta);
            }
        }
    }
    recompile(app);
}

/// Iguala el tamaño de la selección al primer objeto (0 ancho, 1 alto, 2 ambos).
fn same_size(app: &mut App, mode: u8) {
    let Some(first) = app.edit.selected.first().copied() else {
        return;
    };
    let Some(target) = app.edit.objects.get(first).and_then(viewer::object_bbox) else {
        return;
    };
    let tw = (target.1 .0 - target.0 .0).abs().max(1e-3);
    let th = (target.1 .1 - target.0 .1).abs().max(1e-3);
    app.edit.snapshot();
    for i in app.edit.selected.clone() {
        let Some(bb) = app
            .edit
            .objects
            .get(i)
            .filter(|o| !o.locked)
            .and_then(viewer::object_bbox)
        else {
            continue;
        };
        let w = (bb.1 .0 - bb.0 .0).abs().max(1e-3);
        let h = (bb.1 .1 - bb.0 .1).abs().max(1e-3);
        let sx = if mode == 0 || mode == 2 { tw / w } else { 1.0 };
        let sy = if mode == 1 || mode == 2 { th / h } else { 1.0 };
        let cx = (bb.0 .0 + bb.1 .0) * 0.5;
        let cy = (bb.0 .1 + bb.1 .1) * 0.5;
        if let Some(o) = app.edit.objects.get_mut(i) {
            o.map_points(|p| (cx + (p.0 - cx) * sx, cy + (p.1 - cy) * sy));
        }
    }
    recompile(app);
}

fn group_selected(app: &mut App) {
    if app.edit.selected.is_empty() {
        return;
    }
    let gid = app
        .edit
        .objects
        .iter()
        .map(|o| o.group)
        .max()
        .unwrap_or(0)
        + 1;
    app.edit.snapshot();
    for i in app.edit.selected.clone() {
        if let Some(o) = app.edit.objects.get_mut(i) {
            if !o.locked {
                o.group = gid;
            }
        }
    }
    app.message = tf("Grupo {} creado", &[&format!("{gid:}")]);
}

fn ungroup_selected(app: &mut App) {
    if app.edit.selected.is_empty() {
        return;
    }
    app.edit.snapshot();
    for i in app.edit.selected.clone() {
        if let Some(o) = app.edit.objects.get_mut(i) {
            o.group = 0;
        }
    }
    app.message = t("Grupo disuelto").into();
}

pub(crate) fn lock_selected(app: &mut App) {
    if app.edit.selected.is_empty() {
        return;
    }
    app.edit.snapshot();
    for i in app.edit.selected.clone() {
        if let Some(o) = app.edit.objects.get_mut(i) {
            o.locked = true;
            o.group = 0;
        }
    }
    app.edit.selected.clear();
    app.message = t("Objetos bloqueados").into();
}

fn unlock_all(app: &mut App) {
    let mut n = 0;
    for o in &mut app.edit.objects {
        if o.locked {
            o.locked = false;
            n += 1;
        }
    }
    app.message = tf("{} objeto(s) desbloqueado(s)", &[&format!("{n:}")]);
}

pub(crate) fn sequence_by_selection(app: &mut App) {
    if app.edit.selected.is_empty() {
        return;
    }
    app.edit.snapshot();
    let mut out = Vec::with_capacity(app.edit.objects.len());
    for &i in &app.edit.selected {
        if let Some(o) = app.edit.objects.get(i) {
            out.push(o.clone());
        }
    }
    let n = out.len();
    for (i, o) in app.edit.objects.iter().enumerate() {
        if !app.edit.selected.contains(&i) {
            out.push(o.clone());
        }
    }
    app.edit.objects = out;
    app.edit.selected = (0..n).collect();
    app.message = t("Secuencia ajustada al orden de selección").into();
    recompile(app);
}

pub(crate) fn sequence_by_color(app: &mut App) {
    app.edit.snapshot();
    app.edit.objects.sort_by_key(|o| o.color);
    app.edit.selected.clear();
    app.message = t("Secuencia ordenada por color").into();
    recompile(app);
}

/// Reordena los objetos para minimizar el salto entre el final de uno y el
/// comienzo del siguiente (unión más cercana, invirtiendo si conviene).
pub(crate) fn sequence_nearest(app: &mut App) {
    if app.edit.objects.len() < 2 {
        return;
    }
    app.edit.snapshot();
    let mut remaining = std::mem::take(&mut app.edit.objects);
    let mut out = Vec::with_capacity(remaining.len());
    let first = remaining.remove(0);
    let mut cursor = first
        .points
        .first()
        .copied()
        .or_else(|| viewer::object_bbox(&first).map(|b| b.0))
        .unwrap_or((0.0, 0.0));
    out.push(first);

    let endpoints = |o: &design::EmbObject| -> ((f32, f32), (f32, f32)) {
        match (o.points.first(), o.points.last()) {
            (Some(s), Some(e)) => (*s, *e),
            _ => {
                let b = viewer::object_bbox(o).unwrap_or(((0.0, 0.0), (0.0, 0.0)));
                (b.0, b.1)
            }
        }
    };

    while !remaining.is_empty() {
        let mut best = 0usize;
        let mut best_d = f32::INFINITY;
        let mut reverse = false;
        for (i, o) in remaining.iter().enumerate() {
            let (s, e) = endpoints(o);
            let d_start = (s.0 - cursor.0).hypot(s.1 - cursor.1);
            let d_end = (e.0 - cursor.0).hypot(e.1 - cursor.1);
            if d_start <= d_end && d_start < best_d {
                best = i;
                best_d = d_start;
                reverse = false;
            } else if d_end < best_d {
                best = i;
                best_d = d_end;
                reverse = true;
            }
        }
        let mut o = remaining.remove(best);
        if reverse {
            o.reverse_points();
        }
        cursor = o.points.last().copied().unwrap_or(cursor);
        out.push(o);
    }

    app.edit.objects = out;
    app.edit.selected.clear();
    app.message = t("Secuencia reordenada por unión más cercana").into();
    recompile(app);
}

/// Redwork: convierte la selección en contorno corrido de un solo color.
fn redwork_selected(app: &mut App) {
    if app.edit.selected.is_empty() {
        app.message = t("Selecciona al menos un objeto").into();
        return;
    }
    app.edit.snapshot();
    let color = app.edit.color;
    let mut n = 0;
    for i in app.edit.selected.clone() {
        if let Some(o) = app.edit.objects.get_mut(i) {
            if o.locked {
                continue;
            }
            o.kind = design::ObjKind::Run;
            o.color = color;
            o.fill_on = false;
            o.outline_on = true;
            o.width = 0.4;
            n += 1;
        }
    }
    recompile(app);
    app.message = tf("Redwork aplicado a {} objeto(s)", &[&format!("{n:}")]);
}

fn make_current_props(app: &mut App) {
    let Some(&i) = app.edit.selected.first() else {
        app.message = t("Selecciona un objeto para copiar sus propiedades").into();
        return;
    };
    let Some(o) = app.edit.objects.get(i) else { return };
    app.current_style = Some(crate::ObjStyle::from_object(o));
    app.message = t("Propiedades actuales copiadas del objeto").into();
}

fn apply_current_props(app: &mut App) {
    let Some(style) = app.current_style else {
        app.message = t("Primero usa «Hacer propiedades actuales»").into();
        return;
    };
    app.apply_style(style);
}

fn new_colorway(app: &mut App) {
    let base = app
        .active_colorway()
        .unwrap_or_else(|| vec![0; app.design.as_ref().map(|d| d.color_indices.len()).unwrap_or(1)]);
    let shifted: Vec<usize> = base
        .iter()
        .map(|&i| (i + 8) % design::DEFAULT_PALETTE.len())
        .collect();
    let at = (app.edit.active_colorway + 1).min(app.edit.colorways.len());
    app.edit.colorways.insert(at, shifted);
    app.edit.active_colorway = at;
    app.edit.manual_threads = true;
    app.message = tf("Colorway {} creado", &[&format!("{:}", at + 1)]);
}

fn duplicate_colorway(app: &mut App) {
    let Some(cw) = app.active_colorway() else { return };
    let at = (app.edit.active_colorway + 1).min(app.edit.colorways.len());
    app.edit.colorways.insert(at, cw);
    app.edit.active_colorway = at;
    app.edit.manual_threads = true;
    app.message = tf("Colorway duplicado como {}", &[&format!("{:}", at + 1)]);
}

fn delete_colorway(app: &mut App) {
    if app.edit.colorways.len() <= 1 {
        app.message = t("Debe quedar al menos un colorway").into();
        return;
    }
    let i = app.edit.active_colorway.min(app.edit.colorways.len() - 1);
    app.edit.colorways.remove(i);
    app.edit.active_colorway = app.edit.active_colorway.min(app.edit.colorways.len() - 1);
    app.message = t("Colorway eliminado").into();
}

fn align_selected(app: &mut App, mode: u8) {
    if app.edit.selected.len() < 2 {
        return;
    }
    let Some((min, max)) = crate::selection_bbox(&app.edit) else {
        return;
    };
    let idxs = app.edit.selected.clone();
    app.edit.snapshot();
    for i in idxs {
        let bb = app
            .edit
            .objects
            .get(i)
            .and_then(viewer::object_bbox);
        let Some(bb) = bb else { continue };
        let dx = match mode {
            0 => min.0 - bb.0 .0,
            1 => (min.0 + max.0) * 0.5 - (bb.0 .0 + bb.1 .0) * 0.5,
            2 => max.0 - bb.1 .0,
            _ => 0.0,
        };
        let dy = match mode {
            3 => max.1 - bb.1 .1,
            4 => (min.1 + max.1) * 0.5 - (bb.0 .1 + bb.1 .1) * 0.5,
            5 => min.1 - bb.0 .1,
            _ => 0.0,
        };
        if dx != 0.0 || dy != 0.0 {
            if let Some(o) = app.edit.objects.get_mut(i) {
                o.translate(dx, dy);
            }
        }
    }
    recompile(app);
}

fn palette_menu(ui: &mut Ui, app: &mut App) {
    if app.edit.selected.is_empty() {
        ui.label( t("Sin objetos seleccionados") );
        return;
    }
    ui.label( t("Color de hilo:") );
    let idxs = app.edit.selected.clone();
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        for (i, c) in design::DEFAULT_PALETTE.iter().enumerate() {
            let b = egui::Button::new( t("  ") )
                .fill(egui::Color32::from_rgb(c[0], c[1], c[2]))
                .min_size(egui::vec2(18.0, 16.0));
            if ui.add(b).on_hover_text(tf("Color {}", &[&format!("{:}", i + 1)])).clicked() {
                picked = Some(i);
            }
        }
    });
    if let Some(i) = picked {
        app.edit.snapshot();
        for oi in idxs {
            if let Some(o) = app.edit.objects.get_mut(oi) {
                o.color = i;
            }
        }
        recompile(app);
        ui.close_menu();
    }
}

// ── Menús ─────────────────────────────────────────────────────────────

fn archivo(ui: &mut Ui, app: &mut App) {
    if ui.button( t("Nuevo diseño") ).clicked() {
        app.new_document();
        app.screen = Screen::Editor;
        ui.close_menu();
    }
    ui.menu_button( t("Nuevo de plantilla") , |ui| {
        let cat = crate::clipart::catalog();
        for (i, clip) in cat.iter().enumerate() {
            if ui.button(t(clip.name)).clicked() {
                app.new_document();
                app.screen = Screen::Editor;
                crate::add_clipart(app, i);
                ui.close_menu();
            }
        }
        let plantillas = App::listar_plantillas();
        if !plantillas.is_empty() {
            ui.separator();
            ui.label(t("Plantillas guardadas:").to_string());
            for (path, name) in plantillas {
                if ui
                    .button(name)
                    .on_hover_text(path.display().to_string())
                    .clicked()
                {
                    app.open_design_path(&path);
                    ui.close_menu();
                }
            }
        }
    });
    if ui.button( t("Abrir...   (dst, exp, pes, pec, jef, vp3, xxx, hus, sew, pcs, u01, shv, jpx)") ).clicked() {
        app.open_file_dialog();
        ui.close_menu();
    }
    ui.menu_button( t("Abrir reciente") , |ui| {
        let entries: Vec<(std::path::PathBuf, String)> = app
            .recent
            .iter()
            .map(|e| (e.path.clone(), e.name.clone()))
            .collect();
        if entries.is_empty() {
            ui.label(t("(sin archivos recientes)").to_string());
        }
        let mut pending: Option<std::path::PathBuf> = None;
        for (path, name) in &entries {
            if ui
                .button(name)
                .on_hover_text(path.display().to_string())
                .clicked()
            {
                pending = Some(path.clone());
                ui.close_menu();
            }
        }
        if let Some(p) = pending {
            app.open_recent(&p);
        }
        ui.separator();
        if ui.button(t("Cargar diseño de ejemplo")).clicked() {
            app.set_sample_design();
            ui.close_menu();
        }
    });
    if ui.button( t("Cerrar") ).clicked() {
        let active = app.active_doc;
        app.request_close(active);
        ui.close_menu();
    }
    if ui.button( t("Cerrar todo") ).clicked() {
        app.request_close_all();
        ui.close_menu();
    }
    ui.separator();
    if ui.button( t("Guardar") ).clicked() {
        app.save_document();
        ui.close_menu();
    }
    if ui.button( t("Guardar como...") ).clicked() {
        app.save_file_dialog();
        ui.close_menu();
    }
    if ui.button( t("Guardar como plantilla...") ).clicked() {
        app.save_template("plantilla");
        ui.close_menu();
    }
    if ui.button( t("Guardar como plantilla de monograma...") ).clicked() {
        app.save_template("monograma");
        ui.close_menu();
    }
    if ui.button( t("Guardar como plantilla de equipo...") ).clicked() {
        app.save_template("equipo");
        ui.close_menu();
    }
    ui.separator();
    if ui.button( t("Imprimir...") ).clicked() {
        app.show_print_preview = true;
        ui.close_menu();
    }
    if ui.button( t("Vista previa de impresión...") ).clicked() {
        app.show_print_preview = true;
        ui.close_menu();
    }
    ui.separator();
    if ui.button( t("Importar bordado...") ).clicked() {
        app.open_file_dialog();
        ui.close_menu();
    }
    if ui.button( t("Importar gráfico...") ).clicked() {
        app.import_graphic_dialog();
        ui.close_menu();
    }
    if ui.button( t("Exportar archivo de máquina...") ).clicked() {
        app.save_file_dialog();
        ui.close_menu();
    }
    if ui.button( t("Generar salidas...") ).clicked() {
        app.generate_outputs_dialog();
        ui.close_menu();
    }
    if ui
        .button(t("Exportar para Caydo (PES + DST + EXP)..."))
        .on_hover_text( t("Copia los tres formatos al USB con nombres 8.3") )
        .clicked()
    {
        app.export_caydo_dialog();
        ui.close_menu();
    }
    ui.separator();
    if ui.button( t("Dividir en varios bastidores...") ).clicked() {
        app.show_split = true;
        ui.close_menu();
    }
    if ui.button( t("Conversión por lotes...") ).clicked() {
        app.show_batch = true;
        ui.close_menu();
    }
    ui.separator();
    if ui.button( t("Enviar a máquina (Stitch Manager)...") ).clicked() {
        app.show_send = true;
        ui.close_menu();
    }
    if ui.button( t("Enviar a cola...") ).clicked() {
        app.send_to_queue();
        ui.close_menu();
    }
    if ui.button( t("Exportar diseño como vector...") ).clicked() {
        app.export_svg_dialog();
        ui.close_menu();
    }
    if ui.button( t("Capturar diseño como bitmap...") ).clicked() {
        app.export_png_dialog();
        ui.close_menu();
    }
    if ui
        .button(t("Guardar hoja de producción..."))
        .on_hover_text( t("Texto con las instrucciones de los objetos Flecos") )
        .clicked()
    {
        app.save_production_sheet_dialog();
        ui.close_menu();
    }
    ui.separator();
    if ui.button( t("Propiedades del diseño...") ).clicked() {
        app.message = if let Some(d) = &app.design {
            tf("Propiedades — {}: {} puntadas, {} saltos, {} cambios de color, {} × {} mm", &[&format!("{:}", d.name), &format!("{:}", d.stats.stitch_count), &format!("{:}", d.stats.jump_count), &format!("{:}", d.stats.color_changes), &format!("{:.1}", d.stats.width_mm()), &format!("{:.1}", d.stats.height_mm())])
        } else {
            t("Diseño vacío").into()
        };
        ui.close_menu();
    }
    ui.separator();
    if ui.button( t("Salir") ).clicked() {
        std::process::exit(0);
    }
}

fn editar(ui: &mut Ui, app: &mut App) {
    if ui
        .add_enabled(!app.edit.undo.is_empty(), egui::Button::new( t("Deshacer   Ctrl+Z") ))
        .clicked()
    {
        if app.edit.undo() {
            recompile(app);
        }
        ui.close_menu();
    }
    if ui
        .add_enabled(!app.edit.redo.is_empty(), egui::Button::new( t("Rehacer   Ctrl+Y") ))
        .clicked()
    {
        if app.edit.redo() {
            recompile(app);
        }
        ui.close_menu();
    }
    ui.separator();
    let sel = !app.edit.selected.is_empty();
    if ui.add_enabled(sel, egui::Button::new( t("Cortar   Ctrl+X") )).clicked() {
        app.edit.copy_selection();
        if app.edit.delete_selection() {
            recompile(app);
        }
        ui.close_menu();
    }
    if ui.add_enabled(sel, egui::Button::new( t("Copiar   Ctrl+C") )).clicked() {
        app.edit.copy_selection();
        ui.close_menu();
    }
    if ui.button( t("Pegar   Ctrl+V") ).clicked() {
        if app.edit.paste() {
            recompile(app);
        }
        ui.close_menu();
    }
    if ui
        .add_enabled(
            !app.edit.clipboard.is_empty(),
            egui::Button::new( t("Pegar después del seleccionado") ),
        )
        .clicked()
    {
        if app.edit.paste_after_selected() {
            recompile(app);
        }
        ui.close_menu();
    }
    ui.menu_button( t("Pegar especial") , |ui| {
        if ui
            .add_enabled(
                !app.edit.clipboard.is_empty(),
                egui::Button::new(t("Pegar en su lugar")),
            )
            .clicked()
        {
            if app.edit.paste_in_place() {
                recompile(app);
            }
            ui.close_menu();
        }
        if ui
            .add_enabled(
                !app.edit.clipboard.is_empty(),
                egui::Button::new(t("Pegar en el centro")),
            )
            .clicked()
        {
            if app.edit.paste_centered() {
                recompile(app);
            }
            ui.close_menu();
        }
        if ui
            .add_enabled(
                !app.edit.clipboard.is_empty(),
                egui::Button::new(t("Pegar con desplazamiento...")),
            )
            .clicked()
        {
            app.show_paste_offset = true;
            ui.close_menu();
        }
    });
    if ui.add_enabled(sel, egui::Button::new( t("Duplicar") )).clicked() {
        duplicate(app);
        ui.close_menu();
    }
    if ui
        .add_enabled(sel, egui::Button::new( t("Duplicar con desplazamiento") ))
        .clicked()
    {
        duplicate(app);
        ui.close_menu();
    }
    if ui.add_enabled(sel, egui::Button::new( t("Borrar   Supr") )).clicked() {
        if app.edit.delete_selection() {
            recompile(app);
        }
        ui.close_menu();
    }
    ui.separator();
    if ui.button( t("Seleccionar todo   Ctrl+A") ).clicked() {
        app.edit.select_all();
        ui.close_menu();
    }
    if ui.button( t("Deseleccionar todo   Esc") ).clicked() {
        app.edit.selected.clear();
        ui.close_menu();
    }
    if ui.add_enabled(sel, egui::Button::new( t("Seleccionar por color") )).clicked() {
        select_by_color(app);
        ui.close_menu();
    }
    if ui
        .add_enabled(sel, egui::Button::new( t("Seleccionar por tipo de puntada") ))
        .clicked()
    {
        select_by_kind(app);
        ui.close_menu();
    }
    ui.separator();
    ui.menu_button( t("Cerrar forma") , |ui| {
        if ui.add_enabled(sel, egui::Button::new(t("Con línea recta"))).clicked() {
            close_selected(app, false);
            ui.close_menu();
        }
        if ui.add_enabled(sel, egui::Button::new(t("Con curva"))).clicked() {
            close_selected(app, true);
            ui.close_menu();
        }
    });
    ui.menu_button( t("Invertir") , |ui| {
        if ui.add_enabled(sel, egui::Button::new(t("Invertir curvas"))).clicked() {
            reverse_selected(app);
            ui.close_menu();
        }
        if ui
            .add_enabled(sel, egui::Button::new(t("Intercambiar lados")))
            .clicked()
        {
            intercambiar_lados(app);
            ui.close_menu();
        }
    });
    if ui.add_enabled(sel, egui::Button::new( t("Suavizar curvas") )).clicked() {
        smooth_selected(app);
        ui.close_menu();
    }
    ui.menu_button( t("Transformar") , |ui| {
        if ui.add_enabled(sel, egui::Button::new(t("Espejo horizontal"))).clicked() {
            transform_selected(&mut app.edit, Xf::MirrorH);
            recompile(app);
            ui.close_menu();
        }
        if ui.add_enabled(sel, egui::Button::new(t("Espejo vertical"))).clicked() {
            transform_selected(&mut app.edit, Xf::MirrorV);
            recompile(app);
            ui.close_menu();
        }
        if ui.add_enabled(sel, egui::Button::new(t("Girar 90° ⟲"))).clicked() {
            transform_selected(&mut app.edit, Xf::RotNeg90);
            recompile(app);
            ui.close_menu();
        }
        if ui.add_enabled(sel, egui::Button::new(t("Girar 90° ⟳"))).clicked() {
            transform_selected(&mut app.edit, Xf::Rot90);
            recompile(app);
            ui.close_menu();
        }
        if ui.add_enabled(sel, egui::Button::new(t("Escala +10%"))).clicked() {
            transform_selected(&mut app.edit, Xf::Scale(1.1, 1.1));
            recompile(app);
            ui.close_menu();
        }
        if ui.add_enabled(sel, egui::Button::new(t("Escala −10%"))).clicked() {
            transform_selected(&mut app.edit, Xf::Scale(0.9, 0.9));
            recompile(app);
            ui.close_menu();
        }
        if ui.button(t("Transformar con valores...")).clicked() {
            app.show_transform = true;
            ui.close_menu();
        }
    });
    ui.menu_button( t("Envolvente") , |ui| {
        for (i, nombre) in [t("Puente"), t("Banderín"), t("Perspectiva"), t("Diamante")]
            .iter()
            .enumerate()
        {
            if ui.add_enabled(sel, egui::Button::new(*nombre)).clicked() {
                envolvente_preset(app, i);
                ui.close_menu();
            }
        }
    });
    ui.menu_button( t("Mostrar") , |ui| {
        ui.checkbox(&mut app.viewer.show_grid, t("Cuadrícula"));
        ui.checkbox(&mut app.viewer.show_rulers, t("Reglas y guías"));
        ui.checkbox(&mut app.viewer.show_stitches, t("Puntadas"));
        ui.checkbox(&mut app.edit.view_nodes, t("Nodos"));
        ui.checkbox(&mut app.edit.view_stitch_angles, t("Ángulos de puntada"));
        ui.checkbox(&mut app.edit.view_entry_exit, t("Entrada/salida"));
        ui.checkbox(
            &mut app.edit.view_stitch_order,
            t("Orden y sentido de costura"),
        );
    });
    ui.menu_button( t("Zoom") , |ui| {
        if ui.button(t("Zoom ➕")).clicked() {
            app.viewer.zoom_in();
            ui.close_menu();
        }
        if ui.button(t("Zoom ➖")).clicked() {
            app.viewer.zoom_out();
            ui.close_menu();
        }
        if ui.button(t("Zoom 100%")).clicked() {
            app.viewer.reset();
            ui.close_menu();
        }
        if ui.button(t("Ajustar a la ventana")).clicked() {
            fit_design(app);
            ui.close_menu();
        }
        if ui.button(t("Zoom a la selección")).clicked() {
            zoom_selected(app);
            ui.close_menu();
        }
    });
    if ui.button( t("Pan") ).clicked() {
        set_tool(app, Tool::Pan);
        ui.close_menu();
    }
    if ui.button( t("Vista anterior") ).clicked() {
        if app.viewer.previous_view() {
            app.message = t("Vista anterior restaurada").into();
        } else {
            app.message = t("No hay una vista anterior guardada").into();
        }
        ui.close_menu();
    }
}

fn ver(ui: &mut Ui, app: &mut App) {
    if ui.button( t("Zoom ➕  (más cerca)") ).clicked() {
        app.viewer.zoom_in();
        ui.close_menu();
    }
    if ui.button( t("Zoom ➖  (más lejos)") ).clicked() {
        app.viewer.zoom_out();
        ui.close_menu();
    }
    if ui.button( t("Zoom 100%  (centrar)") ).clicked() {
        app.viewer.reset();
        ui.close_menu();
    }
    if ui.button( t("Ajustar a la ventana") ).clicked() {
        fit_design(app);
        ui.close_menu();
    }
    if ui.button( t("Zoom a la selección") ).clicked() {
        zoom_selected(app);
        ui.close_menu();
    }
    if ui.button( t("Zoom al bastidor") ).clicked() {
        app.viewer.fit_hoop();
        ui.close_menu();
    }
    if ui.button( t("Pan") ).clicked() {
        set_tool(app, Tool::Pan);
        ui.close_menu();
    }
    ui.separator();
    ui.checkbox(&mut app.viewer.show_grid, t("Mostrar cuadrícula") );
    ui.checkbox(
        &mut app.viewer.show_hoop, t("Mostrar límite del bastidor (guía azul)") ,
    );
    ui.checkbox(&mut app.viewer.show_rulers, t("Mostrar reglas y guías") );
    ui.checkbox(&mut app.viewer.show_stitches, t("Mostrar puntadas") );
    ui.checkbox(&mut app.edit.view_nodes, t("Mostrar nodos") );
    ui.checkbox(&mut app.edit.view_stitch_angles, t("Mostrar ángulos de puntada") );
    ui.checkbox(&mut app.edit.view_entry_exit, t("Mostrar entrada/salida") );
    ui.checkbox(
        &mut app.edit.view_stitch_order, t("Mostrar orden y sentido de costura") ,
    );
    if ui.button( t("Orden de puntada…") ).clicked() {
        app.show_sequence = true;
        app.edit.view_stitch_order = true;
        ui.close_menu();
    }
    ui.checkbox(&mut app.viewer.show_outlines, t("Mostrar contornos") );
    ui.checkbox(&mut app.viewer.show_needle_points, t("Mostrar puntos de aguja") );
    ui.checkbox(&mut app.viewer.show_jumps, t("Mostrar conectores") );
    ui.checkbox(&mut app.viewer.show_functions, t("Mostrar funciones") );
    ui.checkbox(&mut app.viewer.show_repeats, t("Mostrar repeticiones") );
    if let Some(bm) = app.viewer.bitmap.as_mut() {
        ui.checkbox(&mut bm.visible, t("Mostrar bitmaps") );
    } else if ui.button( t("Importar gráfico...") ).clicked() {
        app.import_graphic_dialog();
        ui.close_menu();
    }
    ui.checkbox(&mut app.viewer.show_vectors, t("Mostrar vectores") );
    ui.checkbox(&mut app.viewer.dim_background, t("Atenuar fondo") );
    if ui.button( t("Mostrar producto") ).clicked() {
        mostrar_producto(app);
        ui.close_menu();
    }
    if ui.button( t("Mostrar bling") ).clicked() {
        mostrar_bling(app);
        ui.close_menu();
    }
    if ui.button( t("Voltear lentejuelas") ).clicked() {
        app.flip_sequins();
        ui.close_menu();
    }
    ui.separator();
    ui.menu_button( t("Ajustar (snap)") , |ui| {
        ui.checkbox(&mut app.viewer.snap_grid, t("A la cuadrícula"));
        ui.checkbox(&mut app.viewer.snap_guides, t("A las guías"));
        ui.checkbox(&mut app.viewer.snap_objects, t("A los objetos"));
    });
    ui.menu_button( t("Unidades") , |ui| {
        let mut units = app.viewer.units;
        ui.selectable_value(&mut units, viewer::Units::Metric, t("Métrico (mm)"));
        ui.selectable_value(&mut units, viewer::Units::Imperial, t("Imperial (pulgadas)"));
        if units != app.viewer.units {
            app.viewer.units = units;
            app.message = tf("Unidades: {}", &[&format!("{:}", units.name())]);
        }
    });
    ui.separator();
    ui.checkbox(&mut app.viewer.trueview, t("TrueView") );
    if ui
        .checkbox(&mut app.split_view, t("Dividir la ventana en dos vistas"))
        .changed()
    {
        app.message = if app.split_view {
            t("Vistas divididas: izquierda editable, derecha de referencia").into()
        } else {
            t("Vista única").into()
        };
    }
    if ui.button( t("Vista 3D (prenda)...") ).clicked() {
        app.show_3d = true;
        ui.close_menu();
    }
    if ui.button( t("Reproductor de puntadas...") ).clicked() {
        app.show_player = true;
        ui.close_menu();
    }
    if ui.button( t("Actualizar pantalla") ).clicked() {
        ui.ctx().request_repaint();
        app.message = t("Pantalla actualizada").into();
        ui.close_menu();
    }
}

fn diseno(ui: &mut Ui, app: &mut App) {
    if ui.button( t("Propiedades del diseño...") ).clicked() {
        app.message = if let Some(d) = &app.design {
            tf("Propiedades — {}: {} puntadas, {} saltos, {} cambios de color, {} × {} mm", &[&format!("{:}", d.name), &format!("{:}", d.stats.stitch_count), &format!("{:}", d.stats.jump_count), &format!("{:}", d.stats.color_changes), &format!("{:.1}", d.stats.width_mm()), &format!("{:.1}", d.stats.height_mm())])
        } else {
            t("Diseño vacío").into()
        };
        ui.close_menu();
    }
    if ui.button( t("Seleccionar formato de máquina...") ).clicked() {
        app.show_format = true;
        ui.close_menu();
    }
    if ui.button( t("Configuración de formato de máquina...") ).clicked() {
        app.show_format = true;
        ui.close_menu();
    }
    if ui.button( t("Auto tela...") ).clicked() {
        app.show_options = true;
        app.message = t("Fondo y visualización del lienzo").into();
        ui.close_menu();
    }
    if ui.button( t("Auto bastidor...") ).clicked() {
        app.auto_hoop();
        ui.close_menu();
    }
    if ui.button( t("Colores de fondo y visualización...") ).clicked() {
        app.show_options = true;
        ui.close_menu();
    }
    if ui.button( t("Inicio y fin automáticos...") ).clicked() {
        app.show_lock = true;
        ui.close_menu();
    }
    if ui.button( t("Eliminar puntadas pequeñas...") ).clicked() {
        let n = app.remove_short_stitches(0.4);
        app.message = tf("Eliminadas {} puntadas menores de 0,4 mm", &[&format!("{n:}")]);
        ui.close_menu();
    }
    if ui.button( t("Repeticiones...") ).clicked() {
        app.show_repeat = true;
        ui.close_menu();
    }
    ui.separator();
    if ui.button( t("Hacer propiedades actuales") ).clicked() {
        make_current_props(app);
        ui.close_menu();
    }
    if ui
        .add_enabled(
            app.current_style.is_some(),
            egui::Button::new( t("Aplicar propiedades actuales") ),
        )
        .clicked()
    {
        apply_current_props(app);
        ui.close_menu();
    }
    ui.menu_button( t("Aplicar estilo") , |ui| {
        if ui.button(t("Estilo 1 — contorno corrido")).clicked() {
            app.apply_style(crate::ObjStyle {
                kind: design::ObjKind::Run,
                color: app.edit.color,
                width: 0.4,
                density: 1.0,
                angle: 0.0,
                fill_on: false,
                outline_on: true,
                fill_pattern: 0,
                outline_pattern: 0,
                font: 0,
                size: 8.0,
            });
            ui.close_menu();
        }
        if ui.button(t("Estilo 2 — satén 45°")).clicked() {
            app.apply_style(crate::ObjStyle {
                kind: design::ObjKind::Satin,
                color: app.edit.color,
                width: 2.5,
                density: 0.4,
                angle: 45.0,
                fill_on: true,
                outline_on: false,
                fill_pattern: 0,
                outline_pattern: 0,
                font: 0,
                size: 8.0,
            });
            ui.close_menu();
        }
        if ui.button(t("Administrar estilos...")).clicked() {
        app.show_styles = true;
        ui.close_menu();
    }
    });
    ui.separator();
    if ui.button( t("Crear motivo...") ).clicked() {
        app.show_motifs = true;
        ui.close_menu();
    }
    if ui.button( t("Crear división de programa...") ).clicked() {
        app.show_split = true;
        app.message = t("División de programa: elige bastidor y patrón de piezas").into();
        ui.close_menu();
    }
    if ui.button( t("Crear letra...") ).clicked() {
        set_tool(app, Tool::Lettering);
        app.message = t("Lettering: haz clic en el lienzo para colocar el texto").into();
        ui.close_menu();
    }
    if ui.button( t("Envolvente para lettering...") ).clicked() {
        set_tool(app, Tool::Stub(StubTool::Envelope));
        app.message = StubTool::Envelope.hint().into();
        ui.close_menu();
    }
    let text_sel = crate::lettering_selection(app);
    if ui
        .add_enabled(text_sel.is_some(), egui::Button::new( t("Editar curva de texto...") ))
        .clicked()
    {
        if let Some(i) = text_sel {
            app.edit.selected = vec![i];
            set_tool(app, Tool::Stub(StubTool::TextCurve));
            app.message = StubTool::TextCurve.hint().into();
        }
        ui.close_menu();
    }
    if ui
        .add_enabled(text_sel.is_some(), egui::Button::new( t("Enderezar texto") ))
        .clicked()
    {
        if let Some(i) = text_sel {
            app.edit.snapshot();
            app.edit.objects[i].straighten_text();
            recompile(app);
            app.message = t("Texto enderezado").into();
        }
        ui.close_menu();
    }
    if ui.button( t("Rellenar con texto (imagen)...") ).clicked() {
        if let Some(i) = text_sel {
            if let Some(o) = app.edit.objects.get(i) {
                if !o.text.trim().is_empty() {
                    app.text_fill_text = o.text.clone();
                }
                app.text_fill_size = o.size.clamp(3.0, 30.0);
            }
        }
        app.show_text_fill = true;
        ui.close_menu();
    }
    if ui.button( t("Conformado por pincel...") ).clicked() {
        set_tool(app, Tool::Stub(StubTool::Shaping));
        app.message = StubTool::Shaping.hint().into();
        ui.close_menu();
    }
    if ui.button( t("Actualizar kerning...") ).clicked() {
        recompile(app);
        app.message = t("Kerning recalculado para los textos").into();
        ui.close_menu();
    }
    if ui.button( t("Crear forma de lentejuela...") ).clicked() {
        app.show_sequins = true;
        app.edit.new_sequin = true;
        set_tool(app, Tool::Circle);
        app.message = t("Lentejuelas: arrastra en el lienzo para crear el área").into();
        ui.close_menu();
    }
    if ui.button( t("Crear fijación de lentejuela...") ).clicked() {
        app.show_sequins = true;
        app.edit.new_sequin_tack = true;
        app.message = t("Fijación central activada para lentejuelas").into();
        ui.close_menu();
    }
    ui.separator();
    ui.menu_button( t("Colorway") , |ui| {
        if ui.button(t("Nuevo colorway")).clicked() {
            new_colorway(app);
            ui.close_menu();
        }
        if ui.button(t("Duplicar colorway")).clicked() {
            duplicate_colorway(app);
            ui.close_menu();
        }
        if ui
            .add_enabled(
                app.edit.colorways.len() > 1,
                egui::Button::new(t("Eliminar colorway")),
            )
            .clicked()
        {
            delete_colorway(app);
            ui.close_menu();
        }
    });
    if ui.button( t("Hilos...") ).clicked() {
        app.show_props = true;
        app.right_open = true;
        app.right_tab = 2;
        ui.close_menu();
    }
    if ui.button( t("Fondo...") ).clicked() {
        app.show_options = true;
        ui.close_menu();
    }
}

fn objeto(ui: &mut Ui, app: &mut App) {
    let sel = !app.edit.selected.is_empty();
    if ui.button( t("Propiedades...") ).clicked() {
        app.show_props = true;
        app.right_open = true;
        app.right_tab = 0;
        ui.close_menu();
    }
    ui.menu_button( t("Color") , |ui| palette_menu(ui, app));
    ui.separator();
    if ui.add_enabled(sel, egui::Button::new( t("Traer al frente") )).clicked() {
        crate::reorder_objects(&mut app.edit, true);
        recompile(app);
        ui.close_menu();
    }
    if ui.add_enabled(sel, egui::Button::new( t("Enviar al fondo") )).clicked() {
        crate::reorder_objects(&mut app.edit, false);
        recompile(app);
        ui.close_menu();
    }
    if ui.add_enabled(sel, egui::Button::new( t("Traer adelante") )).clicked() {
        reorder_step(app, true);
        ui.close_menu();
    }
    if ui.add_enabled(sel, egui::Button::new( t("Enviar atrás") )).clicked() {
        reorder_step(app, false);
        ui.close_menu();
    }
    ui.separator();
    if ui.add_enabled(sel, egui::Button::new( t("Grupo") )).clicked() {
        group_selected(app);
        ui.close_menu();
    }
    if ui.add_enabled(sel, egui::Button::new( t("Desagrupar") )).clicked() {
        ungroup_selected(app);
        ui.close_menu();
    }
    if ui.add_enabled(sel, egui::Button::new( t("Bloquear") )).clicked() {
        lock_selected(app);
        recompile(app);
        ui.close_menu();
    }
    if ui.button( t("Desbloquear todo") ).clicked() {
        unlock_all(app);
        ui.close_menu();
    }
    if ui
        .add_enabled(!app.edit.objects.is_empty(), egui::Button::new( t("Ramificación") ))
        .on_hover_text( t("Inserta una parada antes de la rama seleccionada") )
        .clicked()
    {
        ramificacion(app);
        ui.close_menu();
    }
    if ui.add_enabled(sel, egui::Button::new( t("Redwork") )).clicked() {
        redwork_selected(app);
        ui.close_menu();
    }
    if ui.add_enabled(sel, egui::Button::new( t("Aplicar unión más cercana") )).clicked() {
        sequence_nearest(app);
        ui.close_menu();
    }
    if ui.add_enabled(sel, egui::Button::new( t("Descomponer") )).clicked() {
        split_selected(app);
        app.message = t("Objeto descompuesto").into();
        ui.close_menu();
    }
    ui.menu_button( t("Secuenciar") , |ui| {
        if ui.button(t("Orden de puntada…")).clicked() {
            app.show_sequence = true;
            app.edit.view_stitch_order = true;
            ui.close_menu();
        }
        if ui.button(t("Por orden de selección")).clicked() {
            sequence_by_selection(app);
            ui.close_menu();
        }
        if ui.button(t("Por color")).clicked() {
            sequence_by_color(app);
            ui.close_menu();
        }
    });
    ui.menu_button( t("Alinear") , |ui| {
        if ui.add_enabled(sel, egui::Button::new(t("Izquierda"))).clicked() {
            align_selected(app, 0);
            ui.close_menu();
        }
        if ui.add_enabled(sel, egui::Button::new(t("Centro horizontal"))).clicked() {
            align_selected(app, 1);
            ui.close_menu();
        }
        if ui.add_enabled(sel, egui::Button::new(t("Derecha"))).clicked() {
            align_selected(app, 2);
            ui.close_menu();
        }
        if ui.add_enabled(sel, egui::Button::new(t("Arriba"))).clicked() {
            align_selected(app, 3);
            ui.close_menu();
        }
        if ui.add_enabled(sel, egui::Button::new(t("Centro vertical"))).clicked() {
            align_selected(app, 4);
            ui.close_menu();
        }
        if ui.add_enabled(sel, egui::Button::new(t("Abajo"))).clicked() {
            align_selected(app, 5);
            ui.close_menu();
        }
    });
    ui.menu_button( t("Espaciar uniformemente") , |ui| {
        if ui.button(t("Horizontal")).clicked() {
            distribute_selected(app, true);
            ui.close_menu();
        }
    });
    ui.menu_button( t("Mismo tamaño") , |ui| {
        if ui.add_enabled(sel, egui::Button::new(t("Ancho"))).clicked() {
            same_size(app, 0);
            ui.close_menu();
        }
        if ui.add_enabled(sel, egui::Button::new(t("Alto"))).clicked() {
            same_size(app, 1);
            ui.close_menu();
        }
        if ui.add_enabled(sel, egui::Button::new(t("Ambos"))).clicked() {
            same_size(app, 2);
            ui.close_menu();
        }
    });
    ui.menu_button( t("Dar forma") , |ui| {
        if ui.button(t("Aplicar conformado")).clicked() {
            set_tool(app, Tool::Stub(StubTool::Shaping));
            app.message = StubTool::Shaping.hint().into();
            ui.close_menu();
        }
    });
    if ui
        .add_enabled(sel, egui::Button::new( t("Eliminar solapamientos") ))
        .on_hover_text( t("Encoge el relleno 0,4 mm por dentro") )
        .clicked()
    {
        eliminar_solapamientos(app);
        ui.close_menu();
    }
    if ui.button( t("Penetraciones") ).clicked() {
        abrir_compensacion(app);
        ui.close_menu();
    }
    if ui.add_enabled(sel, egui::Button::new( t("Taladros") )).clicked() {
        add_round_holes(app);
        ui.close_menu();
    }
    ui.separator();
    ui.menu_button( t("Convertir a") , |ui| {
        if ui.add_enabled(sel, egui::Button::new(t("Puntada corrida"))).clicked() {
            convert_selected(app, design::ObjKind::Run);
            ui.close_menu();
        }
        if ui.add_enabled(sel, egui::Button::new(t("Puntada satén"))).clicked() {
            convert_selected(app, design::ObjKind::Satin);
            ui.close_menu();
        }
        ui.menu_button(t("Flecos (fringe)"), |ui| {
            if ui
                .add_enabled(sel, egui::Button::new(t("Anclar borde A / izquierdo")))
                .on_hover_text(t("El borde elegido queda fijo; el satén sale hacia el otro lado"))
                .clicked()
            {
                convert_to_fringe(app, false);
                ui.close_menu();
            }
            if ui
                .add_enabled(sel, egui::Button::new(t("Anclar borde B / derecho")))
                .clicked()
            {
                convert_to_fringe(app, true);
                ui.close_menu();
            }
        });
        if ui.add_enabled(sel, egui::Button::new(t("Relleno"))).clicked() {
            convert_selected(app, design::ObjKind::Fill);
            ui.close_menu();
        }
    });
    if ui.add_enabled(sel, egui::Button::new( t("Invertir dirección") )).clicked() {
        reverse_selected(app);
        ui.close_menu();
    }
}

fn organizar(ui: &mut Ui, app: &mut App) {
    let sel = !app.edit.selected.is_empty();
    ui.menu_button( t("Alinear") , |ui| {
        if ui.add_enabled(sel, egui::Button::new(t("Izquierda"))).clicked() {
            align_selected(app, 0);
            ui.close_menu();
        }
        if ui.add_enabled(sel, egui::Button::new(t("Centro horizontal"))).clicked() {
            align_selected(app, 1);
            ui.close_menu();
        }
        if ui.add_enabled(sel, egui::Button::new(t("Derecha"))).clicked() {
            align_selected(app, 2);
            ui.close_menu();
        }
        if ui.add_enabled(sel, egui::Button::new(t("Arriba"))).clicked() {
            align_selected(app, 3);
            ui.close_menu();
        }
        if ui.add_enabled(sel, egui::Button::new(t("Centro vertical"))).clicked() {
            align_selected(app, 4);
            ui.close_menu();
        }
        if ui.add_enabled(sel, egui::Button::new(t("Abajo"))).clicked() {
            align_selected(app, 5);
            ui.close_menu();
        }
    });
    ui.menu_button( t("Distribuir") , |ui| {
        if ui.add_enabled(sel, egui::Button::new(t("Horizontal"))).clicked() {
            distribute_selected(app, true);
            ui.close_menu();
        }
        if ui.add_enabled(sel, egui::Button::new(t("Vertical"))).clicked() {
            distribute_selected(app, false);
            ui.close_menu();
        }
    });
    if ui.add_enabled(sel, egui::Button::new( t("Espaciar uniformemente") )).clicked() {
        distribute_selected(app, true);
        ui.close_menu();
    }
    ui.menu_button( t("Mismo tamaño") , |ui| {
        if ui.add_enabled(sel, egui::Button::new(t("Ancho"))).clicked() {
            same_size(app, 0);
            ui.close_menu();
        }
        if ui.add_enabled(sel, egui::Button::new(t("Alto"))).clicked() {
            same_size(app, 1);
            ui.close_menu();
        }
        if ui.add_enabled(sel, egui::Button::new(t("Ambos"))).clicked() {
            same_size(app, 2);
            ui.close_menu();
        }
    });
    ui.separator();
    if ui.add_enabled(sel, egui::Button::new( t("Traer al frente") )).clicked() {
        crate::reorder_objects(&mut app.edit, true);
        recompile(app);
        ui.close_menu();
    }
    if ui.add_enabled(sel, egui::Button::new( t("Enviar al fondo") )).clicked() {
        crate::reorder_objects(&mut app.edit, false);
        recompile(app);
        ui.close_menu();
    }
    if ui.add_enabled(sel, egui::Button::new( t("Traer adelante") )).clicked() {
        reorder_step(app, true);
        ui.close_menu();
    }
    if ui.add_enabled(sel, egui::Button::new( t("Enviar atrás") )).clicked() {
        reorder_step(app, false);
        ui.close_menu();
    }
    ui.separator();
    if ui.add_enabled(sel, egui::Button::new( t("Agrupar") )).clicked() {
        group_selected(app);
        ui.close_menu();
    }
    if ui.add_enabled(sel, egui::Button::new( t("Desagrupar") )).clicked() {
        ungroup_selected(app);
        ui.close_menu();
    }
    if ui.add_enabled(sel, egui::Button::new( t("Bloquear") )).clicked() {
        lock_selected(app);
        recompile(app);
        ui.close_menu();
    }
    if ui.button( t("Desbloquear todo") ).clicked() {
        unlock_all(app);
        ui.close_menu();
    }
    ui.separator();
    if ui.add_enabled(sel, egui::Button::new( t("Espejo horizontal") )).clicked() {
        transform_selected(&mut app.edit, Xf::MirrorH);
        recompile(app);
        ui.close_menu();
    }
    if ui.add_enabled(sel, egui::Button::new( t("Espejo vertical") )).clicked() {
        transform_selected(&mut app.edit, Xf::MirrorV);
        recompile(app);
        ui.close_menu();
    }
    ui.menu_button( t("Fusión por espejo") , |ui| {
        if ui.add_enabled(sel, egui::Button::new(t("Eje vertical (centro de la selección)"))).clicked() {
            mirror_selected(app, design::MirrorAxis::Vertical);
            ui.close_menu();
        }
        if ui.add_enabled(sel, egui::Button::new(t("Eje horizontal (centro de la selección)"))).clicked() {
            mirror_selected(app, design::MirrorAxis::Horizontal);
            ui.close_menu();
        }
        ui.separator();
        if ui.button(t("Elegir eje en el lienzo...")).clicked() {
            set_tool(app, Tool::Stub(StubTool::MirrorMerge));
            ui.close_menu();
        }
    });
    if ui.add_enabled(sel, egui::Button::new( t("Girar 90° ⟲") )).clicked() {
        transform_selected(&mut app.edit, Xf::RotNeg90);
        recompile(app);
        ui.close_menu();
    }
    if ui.add_enabled(sel, egui::Button::new( t("Girar 90° ⟳") )).clicked() {
        transform_selected(&mut app.edit, Xf::Rot90);
        recompile(app);
        ui.close_menu();
    }
    if ui.add_enabled(sel, egui::Button::new( t("Inclinar +15°") )).clicked() {
        transform_selected(&mut app.edit, Xf::Skew(15.0));
        recompile(app);
        ui.close_menu();
    }
    if ui.add_enabled(sel, egui::Button::new( t("Inclinar −15°") )).clicked() {
        transform_selected(&mut app.edit, Xf::Skew(-15.0));
        recompile(app);
        ui.close_menu();
    }
    if ui.button( t("Transformar con valores...") ).clicked() {
        app.show_transform = true;
        ui.close_menu();
    }
}

fn funcion(ui: &mut Ui, app: &mut App) {
    let con_puntadas = app
        .design
        .as_ref()
        .map(|d| !d.stitches.is_empty())
        .unwrap_or(false);
    let hay_funciones = app
        .design
        .as_ref()
        .map(|d| !d.functions.is_empty())
        .unwrap_or(false);
    if ui
        .add_enabled(con_puntadas, egui::Button::new( t("Insertar parada") ))
        .clicked()
    {
        insertar_funcion(app, design::StitchFunction::Stop);
        ui.close_menu();
    }
    if ui
        .add_enabled(con_puntadas, egui::Button::new( t("Insertar remate") ))
        .clicked()
    {
        if app.push_end_stitches(&[
            (0.0, 0.0, false),
            (0.6, 0.0, false),
            (0.0, 0.0, false),
            (0.0, 0.6, false),
            (0.0, 0.0, false),
        ]) {
            app.message = t("Remate añadido al final del diseño").into();
        }
        ui.close_menu();
    }
    if ui
        .add_enabled(con_puntadas, egui::Button::new( t("Insertar recorte") ))
        .clicked()
    {
        insertar_funcion(app, design::StitchFunction::Trim);
        ui.close_menu();
    }
    if ui
        .add_enabled(con_puntadas, egui::Button::new( t("Insertar puntada vacía") ))
        .clicked()
    {
        if app.push_end_stitches(&[(0.0, 0.0, false)]) {
            app.message = t("Puntada vacía añadida al final").into();
        }
        ui.close_menu();
    }
    if ui
        .add_enabled(con_puntadas, egui::Button::new( t("Insertar salto vacío") ))
        .clicked()
    {
        if app.push_end_stitches(&[(0.0, 0.0, true)]) {
            app.message = t("Salto vacío añadido al final").into();
        }
        ui.close_menu();
    }
    if ui.button( t("Insertar función...") ).clicked() {
        abrir_dialogo_funcion(app, false);
        ui.close_menu();
    }
    if ui
        .add_enabled(hay_funciones, egui::Button::new( t("Borrar función") ))
        .clicked()
    {
        if let Some(d) = app.design.as_mut() {
            match d.pop_function() {
                Some(f) => app.message = tf("Función borrada: {}", &[&format!("{:}", f.kind.label())]),
                None => app.message = t("No hay funciones que borrar").into(),
            }
        }
        ui.close_menu();
    }
    if ui
        .add_enabled(hay_funciones, egui::Button::new( t("Editar función") ))
        .clicked()
    {
        abrir_dialogo_funcion(app, true);
        ui.close_menu();
    }
    ui.separator();
    if ui.button( t("Generar puntadas") ).clicked() {
        recompile(app);
        app.message = t("Puntadas generadas.").into();
        ui.close_menu();
    }
    if ui.button( t("Selección de edición de puntadas") ).clicked() {
        set_tool(app, Tool::Stub(StubTool::StitchEdit));
        app.message = t("Editar puntadas: clic = elegir · arrastra = mover · Supr = borrar · Ctrl+Z/Y = deshacer/rehacer").into();
        ui.close_menu();
    }
    if ui
        .add_enabled(
            !app.edit.objects.is_empty()
                && (app.edit.stitch_rev != 0 || !app.edit.stitch_undo.is_empty()),
            egui::Button::new( t("Restaurar puntadas generadas") ),
        )
        .clicked()
    {
        recompile(app);
        app.message = t("Puntadas regeneradas desde los objetos").into();
        ui.close_menu();
    }
    if ui.button( t("Procesar puntadas...") ).clicked() {
        recompile(app);
        app.message = t("Puntadas procesadas y regeneradas").into();
        ui.close_menu();
    }
    if ui.button( t("Reconocer objetos/contornos") ).clicked() {
        app.trace_reference();
        ui.close_menu();
    }
    if ui
        .add_enabled(
            !app.edit.selected.is_empty(),
            egui::Button::new( t("Dividir objeto") ),
        )
        .clicked()
    {
        split_selected(app);
        app.message = t("Objeto dividido en dos").into();
        ui.close_menu();
    }
    ui.separator();
    if ui.button( t("Penetraciones") ).clicked() {
        abrir_compensacion(app);
        ui.close_menu();
    }
    if ui
        .add_enabled(
            !app.edit.selected.is_empty(),
            egui::Button::new( t("Taladros") ),
        )
        .clicked()
    {
        add_round_holes(app);
        ui.close_menu();
    }
}

fn puntada(ui: &mut Ui, app: &mut App) {
    let sel = !app.edit.selected.is_empty();
    ui.menu_button( t("Tipo de puntada") , |ui| {
        if ui.add_enabled(sel, egui::Button::new(t("Corrida"))).clicked() {
            convert_selected(app, design::ObjKind::Run);
            ui.close_menu();
        }
        if ui.add_enabled(sel, egui::Button::new(t("Triple"))).clicked() {
            convert_selected(app, design::ObjKind::TripleRun);
            ui.close_menu();
        }
        if ui.add_enabled(sel, egui::Button::new(t("Bean"))).clicked() {
            convert_selected(app, design::ObjKind::Bean);
            ui.close_menu();
        }
        if ui.add_enabled(sel, egui::Button::new(t("Satén"))).clicked() {
            convert_selected(app, design::ObjKind::Satin);
            ui.close_menu();
        }
        ui.menu_button(t("Flecos"), |ui| {
            if ui
                .add_enabled(sel, egui::Button::new(t("Anclar borde A / izquierdo")))
                .clicked()
            {
                convert_to_fringe(app, false);
                ui.close_menu();
            }
            if ui
                .add_enabled(sel, egui::Button::new(t("Anclar borde B / derecho")))
                .clicked()
            {
                convert_to_fringe(app, true);
                ui.close_menu();
            }
        });
        if ui.add_enabled(sel, egui::Button::new(t("Entrada A"))).clicked() {
            convert_selected(app, design::ObjKind::InputA);
            ui.close_menu();
        }
        if ui.add_enabled(sel, egui::Button::new(t("Entrada B"))).clicked() {
            convert_selected(app, design::ObjKind::InputB);
            ui.close_menu();
        }
        if ui.add_enabled(sel, egui::Button::new(t("Entrada C"))).clicked() {
            convert_selected(app, design::ObjKind::InputC);
            ui.close_menu();
        }
        if ui.add_enabled(sel, egui::Button::new(t("Relleno"))).clicked() {
            convert_selected(app, design::ObjKind::Fill);
            ui.close_menu();
        }
    });
    ui.menu_button( t("Ángulo de puntada") , |ui| {
        for a in [0.0, 15.0, 30.0, 45.0, 60.0, 90.0] {
            if ui.button(tf("{}°", &[&format!("{a:.0}")])).clicked() {
                set_angle_selected(app, a);
                ui.close_menu();
            }
        }
        if ui.button(t("Personalizado...")).clicked() {
            app.show_angle = true;
            ui.close_menu();
        }
    });
    if ui.button( t("Densidad...") ).clicked() {
        app.show_density = true;
        ui.close_menu();
    }
    if ui.button( t("Underlay automático") ).clicked() {
        set_underlay(app, true);
        ui.close_menu();
    }
    if ui.button( t("Compensación...") ).clicked() {
        app.show_compensation = true;
        ui.close_menu();
    }
    ui.menu_button( t("Agujeros") , |ui| {
        if ui.button(t("Añadir agujero (dibujar)")).clicked() {
            app.edit.tool = Tool::Stub(StubTool::AddHole);
            app.edit.pending.clear();
            app.message =
                t("Agujero: dibuja el contorno dentro del relleno y pulsa Enter o doble clic").into();
            ui.close_menu();
        }
        if ui.button(t("Quitar agujero (clic)")).clicked() {
            app.edit.tool = Tool::Stub(StubTool::RemoveHoles);
            app.edit.pending.clear();
            app.message = t("Quitar agujero: haz clic dentro del hueco que quieras recuperar").into();
            ui.close_menu();
        }
        if ui.button(t("Rellenar todos los agujeros")).clicked() {
            fill_holes_selected(app);
            ui.close_menu();
        }
    });
    ui.menu_button( t("Desfases") , |ui| {
        let mut tip = |ui: &mut egui::Ui, tool: StubTool, msg: &str| {
            if ui.button(msg).clicked() {
                app.edit.tool = Tool::Stub(tool);
                app.edit.pending.clear();
                app.message = tf("{} · distancia {} mm (ajústala en Ajustes de desfase)", &[&format!("{:}", msg), &format!("{:.1}", app.edit.offset_dist)]);
                ui.close_menu();
            }
        };
        tip(ui, StubTool::SimpleOffsets, t("Desfase simple (clic en el lienzo)"));
        tip(ui, StubTool::OutlinesOffsets, t("Contornos múltiples (clic)"));
        tip(ui, StubTool::OpenOffsets, t("Desfases abiertos (clic)"));
        tip(ui, StubTool::AddBorder, t("Borde satén (clic)"));
        ui.separator();
        if ui.button(t("Mezcla entre dos contornos")).clicked() {
            blend_selected(app);
            ui.close_menu();
        }
        if ui.button(t("Ajustes de desfase...")).clicked() {
            app.show_offsets = true;
            ui.close_menu();
        }
    });
    ui.menu_button( t("Monograma y equipos") , |ui| {
        if ui.button(t("Monograma (clic en el lienzo)")).clicked() {
            app.edit.tool = Tool::Stub(StubTool::Monogram);
            app.edit.pending.clear();
            app.message = t("Monograma: clic en el lienzo y elige iniciales y marco").into();
            ui.close_menu();
        }
        if ui.button(t("Nombres de equipo (clic en el lienzo)")).clicked() {
            app.edit.tool = Tool::Stub(StubTool::TeamNames);
            app.edit.pending.clear();
            app.message = t("Equipos: clic en el lienzo y escribe los nombres (uno por línea)").into();
            ui.close_menu();
        }
        if ui.button(t("Ojal (clic en el lienzo)")).clicked() {
            app.edit.tool = Tool::Stub(StubTool::Buttonhole);
            app.edit.pending.clear();
            app.message = t("Ojal: clic en el lienzo (largo, ancho y ribete en la cinta)").into();
            ui.close_menu();
        }
        ui.separator();
        if ui.button(t("Puntada de base en la selección")).clicked() {
            toggle_laydown_selected(app);
            ui.close_menu();
        }
        if ui.button(t("Puntada de base (clic en un relleno)")).clicked() {
            app.edit.tool = Tool::Stub(StubTool::Laydown);
            app.edit.pending.clear();
            app.message = t("Puntada de base: clic en un relleno para activarla o quitarla").into();
            ui.close_menu();
        }
        ui.separator();
        if ui.button(t("Conservar la última puntada")).clicked() {
            set_omit_last_selected(app, false);
            ui.close_menu();
        }
        if ui.button(t("Omitir la última puntada")).clicked() {
            set_omit_last_selected(app, true);
            ui.close_menu();
        }
        ui.menu_button(t("Última puntada (clic en un objeto)"), |ui| {
            if ui.button(t("Conservarla")).clicked() {
                set_tool(app, Tool::Stub(StubTool::KeepLastStitch));
                app.message = t("Conservar la última puntada: clic sobre un objeto").into();
                ui.close_menu();
            }
            if ui.button(t("Omitirla")).clicked() {
                set_tool(app, Tool::Stub(StubTool::OmitLastStitch));
                app.message = t("Omitir la última puntada: clic sobre un objeto").into();
                ui.close_menu();
            }
        });
    });
    ui.separator();
    ui.menu_button( t("Efectos") , |ui| {
        if ui.button(t("Multi blend (mezcla entre dos contornos)")).clicked() {
            blend_selected(app);
            ui.close_menu();
        }
        if ui.button(t("Contorno")).clicked() {
            set_outline(app, true);
            ui.close_menu();
        }
        ui.separator();
        for fx in [
            design::Effect::EStitch,
            design::Effect::Florentine,
            design::Effect::Irregular,
            design::Effect::Liquid,
            design::Effect::FlexDivision,
        ] {
            let active = app
                .edit
                .selected
                .first()
                .and_then(|&i| app.edit.objects.get(i))
                .map(|o| o.effect == fx)
                .unwrap_or(app.edit.new_effect == fx);
            let text = if active {
                format!("✓ {}", fx.label())
            } else {
                fx.label().to_string()
            };
            if ui.button(text).on_hover_text(fx.hint()).clicked() {
                apply_effect(app, fx);
                ui.close_menu();
            }
        }
        if ui
            .button(t("Quitar efecto"))
            .on_hover_text(t("Deja la puntada normal en la selección"))
            .clicked()
        {
            apply_effect(app, design::Effect::None);
            ui.close_menu();
        }
    });
    ui.menu_button( t("Motivos") , |ui| {
        ui.menu_button(t("Puntada de motivos"), |ui| {
            for (i, name) in design::FILL_PATTERN_NAMES.iter().enumerate() {
                if ui.button(t(*name)).clicked() {
                    apply_fill_pattern(app, i);
                    ui.close_menu();
                }
            }
        });
        if ui.button(t("Tatami")).clicked() {
            apply_fill_pattern(app, 0);
            app.message = t("Tatami (pasadas paralelas) aplicado").into();
            ui.close_menu();
        }
    });
    ui.separator();
    if ui.button( t("Eliminar puntadas pequeñas") ).clicked() {
        let n = app.remove_short_stitches(0.4);
        app.message = tf("Eliminadas {} puntadas menores de 0,4 mm", &[&format!("{n:}")]);
        ui.close_menu();
    }
    if ui.button( t("Generar puntadas") ).clicked() {
        recompile(app);
        ui.close_menu();
    }
}

fn graficos(ui: &mut Ui, app: &mut App) {
    if ui.button( t("Digitalización automática (PNG, JPG, WebP)...") ).clicked() {
        app.auto_digitize_dialog();
        ui.close_menu();
    }
    ui.separator();
    if ui.button( t("Importar gráfico...") ).clicked() {
        app.import_graphic_dialog();
        ui.close_menu();
    }
    if ui
        .button(t("Importar vectorial (SVG, EPS, AI)..."))
        .clicked()
    {
        app.import_vector_dialog();
        ui.close_menu();
    }
    if ui.button( t("Escanear gráfico...") ).clicked() {
        app.scan_graphic_dialog();
        ui.close_menu();
    }
    ui.separator();
    if ui.button( t("Diseño inteligente instantáneo") ).clicked() {
        app.auto_digitize_dialog();
        ui.close_menu();
    }
    if ui.button( t("Diseño inteligente...") ).clicked() {
        app.show_autodigitize = true;
        ui.close_menu();
    }
    ui.separator();
    if ui
        .checkbox(&mut app.edit.keep_graphic_objects, t("Conservar objetos gráficos"))
        .changed()
    {
        app.message = if app.edit.keep_graphic_objects {
            t("Al trazar se conservarán los objetos actuales").into()
        } else {
            t("Al trazar se reemplazarán los objetos actuales").into()
        };
    }
    ui.menu_button( t("Método de coincidencia de color") , |ui| {
        ui.checkbox(
            &mut app.edit.auto_color_match,
            t("Coincidencia automática"),
        );
        if ui.button(t("Carta de hilos...")).clicked() {
            app.show_palette = true;
            ui.close_menu();
        }
    });
    ui.separator();
    let hay_bitmap = app.viewer.bitmap.is_some();
    if ui
        .add_enabled(hay_bitmap, egui::Button::new( t("Preparar colores de bitmap") ))
        .on_hover_text( t("Reduce la imagen a la paleta de hilo") )
        .clicked()
    {
        preparar_colores_bitmap(app);
        ui.close_menu();
    }
    if ui
        .add_enabled(hay_bitmap, egui::Button::new( t("Recortar bitmap") ))
        .on_hover_text( t("Recorta la imagen a los límites del diseño") )
        .clicked()
    {
        recortar_bitmap(app);
        ui.close_menu();
    }
    if ui
        .add_enabled(hay_bitmap, egui::Button::new( t("Quitar recorte") ))
        .clicked()
    {
        quitar_recorte_bitmap(app);
        ui.close_menu();
    }
    if ui
        .add_enabled(hay_bitmap, egui::Button::new( t("Finalizar recorte") ))
        .clicked()
    {
        finalizar_recorte(app);
        ui.close_menu();
    }
    if ui.button( t("Auto trazar a vectores (PNG, JPG, WebP)...") ).clicked() {
        app.show_autodigitize = true;
        ui.close_menu();
    }
    if let Some(bm) = app.viewer.bitmap.as_mut() {
        ui.separator();
        ui.label(tf("Gráfico: {}", &[&format!("{:}", bm.name)]));
        ui.checkbox(&mut bm.visible, t("Mostrar bitmap") );
        ui.horizontal(|ui| {
            ui.label( t("Opacidad:") );
            ui.add(egui::Slider::new(&mut bm.opacity, 0.05..=1.0));
        });
        ui.horizontal(|ui| {
            ui.label( t("Ancho:") );
            ui.add(
                egui::DragValue::new(&mut bm.size_mm.0)
                    .range(5.0..=400.0)
                    .speed(0.5)
                    .suffix(" mm"),
            );
            ui.label( t("Posición X:") );
            ui.add(
                egui::DragValue::new(&mut bm.center.0)
                    .range(-400.0..=400.0)
                    .speed(0.5)
                    .suffix(" mm"),
            );
        });
        ui.horizontal(|ui| {
            ui.label( t("Alto:") );
            ui.add(
                egui::DragValue::new(&mut bm.size_mm.1)
                    .range(5.0..=400.0)
                    .speed(0.5)
                    .suffix(" mm"),
            );
            ui.label( t("Posición Y:") );
            ui.add(
                egui::DragValue::new(&mut bm.center.1)
                    .range(-400.0..=400.0)
                    .speed(0.5)
                    .suffix(" mm"),
            );
        });
        if ui.button( t("Quitar gráfico") ).clicked() {
            app.viewer.clear_bitmap();
            ui.close_menu();
        }
    }
    if ui
        .add_enabled(app.viewer.bitmap.is_some(), egui::Button::new( t("Ajustar bitmap") ))
        .clicked()
    {
        app.fit_bitmap_to_design();
        ui.close_menu();
    }
    ui.separator();
    if ui.button( t("Foto-bordado (retrato)…") ).clicked() {
        app.photo_dialog();
        ui.close_menu();
    }
    if ui.button( t("Photo Flash") ).clicked() {
        app.photo_flash();
        ui.close_menu();
    }
    if ui
        .add_enabled(
            app.viewer.bitmap.is_some(),
            egui::Button::new( t("Añadir colores de bitmap") ),
        )
        .on_hover_text( t("Traza el bitmap conservando los objetos actuales") )
        .clicked()
    {
        app.edit.keep_graphic_objects = true;
        app.trace_reference();
        ui.close_menu();
    }
    ui.separator();
    ui.menu_button( t("Lentejuelas") , |ui| {
        if ui.button(t("Crear forma de lentejuela...")).clicked() {
            app.show_sequins = true;
            app.edit.new_sequin = true;
            set_tool(app, Tool::Circle);
            app.message = t("Lentejuelas: arrastra en el lienzo para crear el área").into();
            ui.close_menu();
        }
        if ui.button(t("Crear fijación de lentejuela...")).clicked() {
            app.show_sequins = true;
            app.edit.new_sequin_tack = true;
            app.message = t("Fijación central activada para lentejuelas").into();
            ui.close_menu();
        }
        if ui.button(t("Administrar formas...")).clicked() {
            app.show_sequins = true;
            ui.close_menu();
        }
        if ui.button(t("Administrar fijaciones...")).clicked() {
            app.show_sequins = true;
            app.edit.new_sequin_tack = true;
            ui.close_menu();
        }
    });
}

fn configuracion(ui: &mut Ui, app: &mut App) {
    if ui.button( t("Hardware Setup (conexiones de máquina)...") ).clicked() {
        app.show_machines = true;
        ui.close_menu();
    }
    if ui.button( t("Opciones...") ).clicked() {
        app.show_options = true;
        ui.close_menu();
    }
    ui.separator();
    if ui.button( t("Administrar cartas de hilos...") ).clicked() {
        app.show_palette = true;
        ui.close_menu();
    }
    if ui.button( t("Administrar telas automáticas...") ).clicked() {
        app.show_fabrics = true;
        ui.close_menu();
    }
    if ui.button( t("Administrar estilos...") ).clicked() {
        app.show_styles = true;
        ui.close_menu();
    }
    if ui.button( t("Mis bastidores...") ).clicked() {
        app.show_hoops = true;
        ui.close_menu();
    }
    if ui.button( t("Repeticiones...") ).clicked() {
        app.show_repeat = true;
        ui.close_menu();
    }
    if ui.button( t("Formato de exportación...") ).clicked() {
        app.show_format = true;
        ui.close_menu();
    }
    if ui.button( t("Administrar motivos...") ).clicked() {
        app.show_motifs = true;
        ui.close_menu();
    }
    if ui.button( t("Administrar letras refinadas...") ).clicked() {
        app.open_letters();
        ui.close_menu();
    }
    if ui.button( t("Administrar formas de lentejuela...") ).clicked() {
        app.show_sequins = true;
        ui.close_menu();
    }
    if ui.button( t("Administrar fijaciones de lentejuela...") ).clicked() {
        app.show_sequins = true;
        app.edit.new_sequin_tack = true;
        ui.close_menu();
    }
    if ui.button( t("Administrar alfabetos...") ).clicked() {
        app.show_fonts = true;
        ui.close_menu();
    }
    if ui.button( t("Convertir fuente TrueType...") ).clicked() {
        convertir_fuente(app);
        ui.close_menu();
    }
    ui.separator();
    if ui.button( t("Connection Manager setup...") ).clicked() {
        app.show_machines = true;
        ui.close_menu();
    }
    if ui.button( t("Configuración de máquina de bling...") ).clicked() {
        app.show_sequins = true;
        app.message = t("Máquina de bling: formas, fijaciones y parámetros de lentejuela").into();
        ui.close_menu();
    }
    if ui.button( t("Calibrar pantalla...") ).clicked() {
        app.show_calibration = true;
        ui.close_menu();
    }
    if ui.button( t("Configuración de escáner...") ).clicked() {
        app.show_scanner = true;
        ui.close_menu();
    }
    if ui.button( t("Runtime de máquina...") ).clicked() {
        app.show_machines = true;
        app.message = t("Conexiones de máquina disponibles en Hardware Setup").into();
        ui.close_menu();
    }
}

fn ventana(ui: &mut Ui, app: &mut App) {
    if ui.checkbox(&mut app.show_props, t("Propiedades de objeto") ).changed() {
        if app.show_props {
            app.right_open = true;
        }
        app.right_tab = 0;
        ui.close_menu();
    }
    if ui.button( t("Lista color-objeto") ).clicked() {
        app.show_props = true;
        app.right_open = true;
        app.right_tab = 1;
        ui.close_menu();
    }
    if ui.button( t("Hilos") ).clicked() {
        app.show_props = true;
        app.right_open = true;
        app.right_tab = 2;
        ui.close_menu();
    }
    if ui.button( t("Clipart de bordado") ).clicked() {
        app.show_props = true;
        app.right_open = true;
        app.right_tab = 3;
        ui.close_menu();
    }
    ui.separator();
    if ui
        .button(t("Nuevo grupo de pestañas..."))
        .on_hover_text( t("Mete la pestaña activa en el primer grupo libre (máximo 5)") )
        .clicked()
    {
        app.new_tab_group();
        ui.close_menu();
    }
    let actual = app.tab_group(app.active_doc);
    let mut cerrar = false;
    ui.menu_button( t("Mover a grupo de pestañas") , |ui| {
        for g in 0u8..5 {
            let texto = if actual == Some(g) {
                tf("Grupo {}  (actual)", &[&format!("{:}", g + 1)])
            } else {
                tf("Grupo {}", &[&format!("{:}", g + 1)])
            };
            if ui.button(texto).clicked() {
                app.move_tab_group(Some(g));
                cerrar = true;
                ui.close_menu();
            }
        }
        ui.separator();
        if ui
            .add_enabled(actual.is_some(), egui::Button::new(t("Quitar del grupo")))
            .clicked()
        {
            app.move_tab_group(None);
            cerrar = true;
            ui.close_menu();
        }
    });
    if cerrar {
        ui.close_menu();
    }
    if ui
        .add_enabled(!app.split_view, egui::Button::new( t("Dividir ventana") ))
        .on_hover_text( t("Dos vistas del mismo documento, lado a lado") )
        .clicked()
    {
        app.split_view = true;
        app.message = t("Ventana dividida: dos vistas del mismo documento").into();
        ui.close_menu();
    }
    if ui
        .add_enabled(app.split_view, egui::Button::new( t("Eliminar mosaico") ))
        .on_hover_text( t("Vuelve a la vista única") )
        .clicked()
    {
        app.split_view = false;
        app.message = t("Mosaico eliminado: vista única").into();
        ui.close_menu();
    }
    ui.separator();
    ui.menu_button( t("Idioma") , |ui| {
        let anterior = i18n::current().code;
        let mut activo = anterior;
        for idioma in i18n::languages() {
            let opcion = ui.selectable_value(&mut activo, idioma.code, idioma.name);
            if !idioma.authors.is_empty() {
                opcion.on_hover_text(idioma.authors);
            }
        }
        if activo != anterior {
            i18n::set(activo);
            ui.close_menu();
        }
    });
    ui.menu_button( t("Tema") , |ui| {
        ui.selectable_value(&mut app.dark, false, t("Claro"));
        ui.selectable_value(&mut app.dark, true, t("Oscuro"));
    });
    ui.menu_button( t("Barras de herramientas") , |ui| {
        ui.checkbox(&mut app.show_toolbar1, t("Estándar"));
        ui.checkbox(&mut app.show_toolbar2, t("Ver"));
        ui.checkbox(&mut app.show_toolbox, t("Toolbox"));
        ui.checkbox(&mut app.show_toolbar3, t("Puntadas / Efectos"));
        ui.checkbox(&mut app.show_graphics_palette, t("Graphics Digitizing"));
        ui.checkbox(&mut app.show_traditional_palette, t("Traditional Digitizing"));
        ui.separator();
        let names: Vec<String> = app
            .toolbar_groups
            .iter()
            .map(|g| g.name.clone())
            .collect();
        ui.menu_button(t("Grupos"), |ui| {
            for (i, name) in names.iter().enumerate() {
                if ui.button(name).clicked() {
                    apply_toolbar_group(app, i);
                    ui.close_menu();
                }
            }
            ui.separator();
            if ui.button(t("Guardar grupo actual...")).clicked() {
                app.show_groups = true;
                ui.close_menu();
            }
            if ui.button(t("Administrar grupos...")).clicked() {
                app.show_groups = true;
                ui.close_menu();
            }
        });
    });
    ui.menu_button( t("Dockers") , |ui| {
        if ui.button(t("Propiedades de objeto")).clicked() {
            app.show_props = true;
            app.right_open = true;
            app.right_tab = 0;
            ui.close_menu();
        }
        if ui.button(t("Lista color-objeto")).clicked() {
            app.show_props = true;
            app.right_open = true;
            app.right_tab = 1;
            ui.close_menu();
        }
        if ui.button(t("Hilos")).clicked() {
            app.show_props = true;
            app.right_open = true;
            app.right_tab = 2;
            ui.close_menu();
        }
        if ui.button(t("Clipart de bordado")).clicked() {
            app.show_props = true;
            app.right_open = true;
            app.right_tab = 3;
            ui.close_menu();
        }
    });
    if ui.button( t("Kiosco de lettering") ).clicked() {
        set_tool(app, Tool::Lettering);
        app.message = t("Lettering: haz clic en el lienzo para colocar el texto").into();
        ui.close_menu();
    }
    if ui.button( t("Más ventanas...") ).clicked() {
        app.show_windows = true;
        ui.close_menu();
    }
}

fn ayuda(ui: &mut Ui, app: &mut App) {
    if ui.button( t("Temas de ayuda") ).clicked() {
        if let Err(e) =
            crate::platform::open_external("https://github.com/edubox/EmbroideryCraft#readme")
        {
            app.message = tf("No se pudo abrir el navegador: {}", &[&format!("{e:}")]);
        }
        ui.close_menu();
    }
    if ui.button( t("Documentación (GitHub)") ).clicked() {
        if let Err(e) = crate::platform::open_external("https://github.com/edubox/EmbroideryCraft")
        {
            app.message = tf("No se pudo abrir el navegador: {}", &[&format!("{e:}")]);
        }
        ui.close_menu();
    }
    if ui.button( t("Cargar diseño de ejemplo") ).clicked() {
        app.design = Some(design::sample_design());
        app.edit.objects.clear();
        app.edit.pending.clear();
        app.edit.selected.clear();
        app.edit.undo.clear();
        app.edit.redo.clear();
        app.viewer.reset();
        ui.close_menu();
    }
    if ui.button( t("Comprobar actualizaciones") ).clicked() {
        app.message = tf("EmbroideryCraft {} - esta es la versión más reciente publicada", &[&format!("{:}", env!("CARGO_PKG_VERSION"))]);
        ui.close_menu();
    }
    ui.separator();
    if ui.button( t("Acerca de EmbroideryCraft...") ).clicked() {
        app.show_about = true;
        ui.close_menu();
    }
}