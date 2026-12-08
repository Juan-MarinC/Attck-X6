//! Rendimiento: número de DPI editable, cinta graduada, niveles, polling y sensor.
use eframe::egui::{self, pos2, vec2, Align2, Color32, CornerRadius, FontId, Key, MouseWheelUnit, Rect, Sense, Stroke, Ui};

use crate::app::Shared;
use crate::data::{Profile, POLLING};
use crate::device::Job;
use crate::protocol::{self, Performance, DPI_MAX, DPI_MIN, DPI_STEP};
use crate::theme::{self as t, BORDER, MUTED, TEXT};

/// Separación de la cinta: píxeles por muesca de 50 DPI.
const NOTCH: f32 = 9.0;

#[derive(Default)]
pub struct PerfPage;

fn snap(v: u32) -> u32 {
    ((v as f32 / DPI_STEP as f32).round() as u32 * DPI_STEP).clamp(DPI_MIN, DPI_MAX)
}

impl PerfPage {
    pub fn panel(&mut self, ui: &mut Ui, sh: &mut Shared) {
        if !sh.hw() {
            return t::unsupported(ui, "DPI, polling y sensor", "Se guardan en la memoria del mouse y este modelo no tiene un protocolo conocido. Configúralos con el software del fabricante.");
        }
        let p = &mut sh.profile;
        let i = p.active.clamp(1, p.dpi.len()) - 1;
        t::head(ui, "DPI", |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let n = p.dpi.len();
            if t::icon_button(ui, '\u{E710}', "Añadir nivel").clicked() && n < 8 {
                p.dpi.push((p.dpi[n - 1] * 2).min(DPI_MAX));
            }
            ui.label(t::value(if n == 1 { "1 nivel".into() } else { format!("{n} niveles") }, 12.0));
            if t::icon_button(ui, '\u{E738}', "Quitar el último nivel").clicked() && n > 1 {
                p.dpi.pop();
                p.active = p.active.min(n - 1);
            }
        });
        let i = i.min(p.dpi.len() - 1);
        dpi_number(ui, &mut p.dpi[i]);
        tape(ui, &mut p.dpi[i]);
        ui.add_space(t::S4);
        // Cada nivel muestra su DPI; elegir uno lo activa al aplicar
        let opts: Vec<(usize, String)> = p.dpi.iter().enumerate().map(|(k, d)| (k + 1, d.to_string())).collect();
        t::segmented(ui, &mut p.active, &opts);
        ui.add_space(t::S24);

        t::section(ui, "Polling rate", |ui| {
            let opts: Vec<(u32, String)> = POLLING.iter().map(|&hz| (hz, format!("{hz} Hz"))).collect();
            t::segmented(ui, &mut p.polling, &opts);
            ui.label(t::muted("Más alto: menos latencia y más consumo de batería.").size(12.0));
        });
        t::section(ui, "Sensor", |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (val, label, hint) in [
                (&mut p.motion_sync, "Motion sync", "Sincroniza las lecturas del sensor con el polling."),
                (&mut p.angle_snap, "Angle snapping", "Endereza las líneas casi rectas. No recomendado para juegos."),
                (&mut p.ripple, "Ripple control", "Suaviza el temblor del cursor a DPI muy altos."),
            ] {
                t::toggle(ui, val, label);
                ui.label(t::muted(hint).size(12.0));
                ui.add_space(t::S8);
            }
        });
        t::section(ui, "No disponible en el X6", |ui| {
            ui.label(t::muted("Lift-off distance y debounce time: su protocolo no los expone.").size(12.0));
        });
    }

    pub fn actions(&mut self, ui: &mut Ui, sh: &mut Shared) {
        if sh.apply_button(ui, "Aplicar al mouse", sh.applied.perf_changes(&sh.profile)) {
            apply(sh);
        }
        ui.add_space(t::S8);
        if t::action(ui, '\u{E7A7}', "De fábrica").clicked() {
            let d = Profile::default();
            let p = &mut sh.profile;
            (p.dpi, p.active, p.polling) = (d.dpi, d.active, d.polling);
            (p.ripple, p.angle_snap, p.motion_sync) = (d.ripple, d.angle_snap, d.motion_sync);
            sh.toast("Valores de fábrica cargados. Aplícalos para enviarlos al mouse.");
        }
    }
}

/// Número grande: clic para escribir el valor.
fn dpi_number(ui: &mut Ui, dpi: &mut u32) {
    let r = ui.scope(|ui| {
        ui.style_mut().override_font_id = Some(FontId::new(48.0, t::mono_medium()));
        ui.spacing_mut().button_padding = vec2(0.0, 0.0);
        ui.spacing_mut().interact_size = vec2(24.0, 56.0);
        let w = &mut ui.visuals_mut().widgets;
        for v in [&mut w.inactive, &mut w.hovered, &mut w.active] {
            (v.weak_bg_fill, v.bg_fill, v.bg_stroke) = (Color32::TRANSPARENT, Color32::TRANSPARENT, Stroke::NONE);
        }
        ui.add(egui::DragValue::new(dpi).range(DPI_MIN..=DPI_MAX).speed(0)).on_hover_text("Clic para escribir el valor")
    }).inner;
    if !r.has_focus() {
        *dpi = snap(*dpi);
    }
    t::unit_at(ui, r.rect, "DPI");
    if r.hovered() {
        ui.painter().hline(r.rect.x_range(), r.rect.bottom() - 2.0, Stroke::new(1.0, MUTED));
    }
}

/// Valor tras mover la cinta `notches` muescas de 50 DPI.
fn turn(dpi: u32, notches: i32) -> u32 {
    (dpi as i64 + notches as i64 * DPI_STEP as i64).clamp(DPI_MIN as i64, DPI_MAX as i64) as u32
}

/// Cinta graduada bajo una aguja fija: se arrastra, se gira con la rueda o, con foco, se mueve con las flechas.
fn tape(ui: &mut Ui, dpi: &mut u32) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::click_and_drag());
    let start = resp.id.with("start");
    if resp.drag_started() {
        ui.data_mut(|d| d.insert_temp(start, *dpi));
    }
    // Desde donde se pulsó: egui tarda unos píxeles en decidir que es un arrastre
    if let (true, Some(from), Some(pos), Some(v0)) = (resp.dragged(), ui.input(|i| i.pointer.press_origin()), resp.interact_pointer_pos(), ui.data(|d| d.get_temp::<u32>(start))) {
        *dpi = turn(v0, ((from.x - pos.x) / NOTCH).round() as i32);
    }
    if resp.hovered() {
        // Solo muescas de rueda: el desplazamiento continuo de un touchpad sigue moviendo el panel
        let notches: f32 = ui.input(|i| i.events.iter().filter_map(|e| match e {
            egui::Event::MouseWheel { unit: MouseWheelUnit::Line, delta, .. } => Some(delta.y),
            _ => None,
        }).sum());
        if notches != 0.0 {
            *dpi = turn(*dpi, if notches.abs() < 1.0 { notches.signum() } else { notches.round() } as i32);
        }
        ui.input_mut(|i| i.smooth_scroll_delta.y = 0.0);
    }
    if resp.has_focus() {
        let step = ui.input(|i| i.key_pressed(Key::ArrowRight) as i32 - i.key_pressed(Key::ArrowLeft) as i32);
        *dpi = turn(*dpi, step);
    }
    let p = ui.painter_at(rect);
    let (cx, top) = (rect.center().x, rect.top() + 6.0);
    let side = (rect.width() / 2.0 / NOTCH) as i32 + 4; // un poco más: las etiquetas entran cortadas, no de golpe
    for k in -side..=side {
        let v = *dpi as i64 + k as i64 * DPI_STEP as i64;
        if !(DPI_MIN as i64..=DPI_MAX as i64).contains(&v) {
            continue;
        }
        let x = cx + k as f32 * NOTCH;
        let (len, ink) = if v % 400 == 0 { (22.0, TEXT) } else if v % 200 == 0 { (14.0, MUTED) } else { (8.0, MUTED) };
        p.vline(x, top..=top + len, Stroke::new(1.0, ink));
        if v % 400 == 0 {
            p.text(pos2(x, top + 36.0), Align2::CENTER_CENTER, v, FontId::new(11.0, t::mono()), MUTED);
        }
    }
    p.rect_filled(Rect::from_min_max(pos2(cx - 1.5, rect.top()), pos2(cx + 1.5, top + 26.0)), CornerRadius::ZERO, TEXT);
    if resp.has_focus() {
        p.rect_stroke(rect, 4.0, Stroke::new(1.0, BORDER), egui::StrokeKind::Inside);
    }
    resp.on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
}

/// Trabajos para enviar DPI, colores de LED, sensor y polling.
pub fn jobs(p: &mut Profile) -> Result<Vec<Job>, String> {
    p.dpi.iter_mut().for_each(|d| *d = snap(*d));
    let perf = Performance {
        dpi: p.dpi.clone(),
        active: p.active,
        colors: p.colors.clone(),
        polling: p.polling,
        ripple: p.ripple,
        angle_snap: p.angle_snap,
        motion_sync: p.motion_sync,
    };
    Ok(vec![Job::Feature(protocol::build_dpi(&perf)?), Job::Feature(protocol::build_polling(perf.polling)?)])
}

pub fn apply(sh: &mut Shared) {
    match jobs(&mut sh.profile) {
        Ok(jobs) => {
            sh.save();
            sh.submit("Rendimiento", jobs);
        }
        Err(e) => sh.fail(format!("No se puede aplicar: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::tests::{drive, press};
    use egui::{Event, Modifiers, TouchPhase};

    #[test]
    fn tape_stays_on_valid_dpi() {
        assert_eq!(turn(1200, 3), 1350);
        assert_eq!(turn(100, -5), DPI_MIN);
        assert_eq!(turn(26000, 2), DPI_MAX);
    }

    #[test]
    fn tape_moves_with_wheel_and_drag() {
        let at = |x: f32| Event::PointerMoved(pos2(x, 20.0));
        let notch = |y: f32| Event::MouseWheel { unit: MouseWheelUnit::Line, delta: vec2(0.0, y), phase: TouchPhase::Move, modifiers: Modifiers::NONE, source: egui::MouseWheelSource::Wheel };
        let mut dpi = 1200;
        drive(vec![vec![at(200.0)], vec![notch(1.0)], vec![notch(1.0)], vec![notch(-1.0)]], |ui| tape(ui, &mut dpi));
        assert_eq!(dpi, 1250, "cada muesca de la rueda son 50 DPI");
        // Arrastrar a la izquierda trae valores más altos bajo la aguja
        drive(vec![vec![at(200.0)], vec![press(200.0, 20.0, true)], vec![at(180.0)], vec![at(200.0 - 4.0 * NOTCH)], vec![press(164.0, 20.0, false)]], |ui| tape(ui, &mut dpi));
        assert_eq!(dpi, 1450);
    }
}
