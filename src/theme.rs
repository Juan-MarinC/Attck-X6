//! Sistema de diseño (brief «Premium Futuristic Peripheral Control Software»): negro y blanco frío.
//! Sin colores de acento: los estados se distinguen por contraste, peso y forma.
use std::sync::Arc;

use eframe::egui::{
    self, vec2, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Frame, Margin,
    RichText, Sense, Stroke, Ui,
};

use crate::data;

// Tokens
pub const BG: Color32 = Color32::from_rgb(0x08, 0x08, 0x09); // background primary
pub const BG2: Color32 = Color32::from_rgb(0x10, 0x10, 0x12); // background secondary
pub const SURFACE: Color32 = Color32::from_rgb(0x18, 0x18, 0x1b); // surface interactive
pub const BORDER: Color32 = Color32::from_rgb(0x29, 0x29, 0x2d); // border subtle
pub const MUTED: Color32 = Color32::from_rgb(0x85, 0x85, 0x8b); // text secondary
pub const TEXT: Color32 = Color32::from_rgb(0xf2, 0xf2, 0xf5); // text primary
pub const ACCENT: Color32 = TEXT; // accent primary
pub const ON_ACCENT: Color32 = BG;
// Los estados se distinguen por contraste, iconos, bordes y texto: no hay colores de estado.

// Espaciado (múltiplos de 4)
pub const S4: f32 = 4.0;
pub const S8: f32 = 8.0;
pub const S12: f32 = 12.0;
pub const S16: f32 = 16.0;
pub const S24: f32 = 24.0;
pub const S32: f32 = 32.0;

pub fn semibold() -> FontFamily { FontFamily::Name("semibold".into()) }
pub fn mono() -> FontFamily { FontFamily::Monospace }
pub fn mono_medium() -> FontFamily { FontFamily::Name("mono_medium".into()) }
pub fn icons() -> FontFamily { FontFamily::Name("icons".into()) }

/// Interfaz: Segoe UI Variable. Técnica (valores tabulares): IBM Plex Mono, incrustada (licencia OFL).
pub fn setup(ctx: &egui::Context) {
    let dir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into()) + r"\Fonts\";
    let mut fonts = FontDefinitions::default();
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    let mut family = |family: FontFamily, name: &str, data: Option<Vec<u8>>| {
        let mut list = fallback.clone();
        if let Some(bytes) = data {
            fonts.font_data.insert(name.into(), Arc::new(FontData::from_owned(bytes)));
            list.insert(0, name.into());
        }
        fonts.families.insert(family, list);
    };
    let read = |file: &str| std::fs::read(format!("{dir}{file}")).ok();
    family(FontFamily::Proportional, "segoe_var", read("SegUIVar.ttf").or_else(|| read("segoeui.ttf")));
    family(semibold(), "segoe_sb", read("seguisb.ttf"));
    family(FontFamily::Monospace, "plex_mono", Some(include_bytes!("../assets/fonts/IBMPlexMono-Regular.ttf").to_vec()));
    family(mono_medium(), "plex_mono_medium", Some(include_bytes!("../assets/fonts/IBMPlexMono-Medium.ttf").to_vec()));
    family(icons(), "icons", read("SegoeIcons.ttf"));
    ctx.set_fonts(fonts);

    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = BG2;
    v.window_stroke = Stroke::new(1.0, BORDER);
    v.window_shadow = egui::Shadow::NONE;
    v.popup_shadow = egui::Shadow::NONE;
    v.extreme_bg_color = SURFACE;
    v.faint_bg_color = BG2;
    v.override_text_color = Some(TEXT);
    v.selection.bg_fill = BORDER;
    v.selection.stroke = Stroke::new(1.0, TEXT);
    v.hyperlink_color = TEXT;
    let w = &mut v.widgets;
    for (wv, fill, stroke) in [(&mut w.inactive, SURFACE, BORDER), (&mut w.hovered, SURFACE, MUTED),
                               (&mut w.active, SURFACE, TEXT), (&mut w.open, SURFACE, MUTED)] {
        wv.bg_fill = fill;
        wv.weak_bg_fill = fill;
        wv.bg_stroke = Stroke::new(1.0, stroke);
        wv.corner_radius = CornerRadius::same(4);
        wv.fg_stroke = Stroke::new(1.5, TEXT);
        wv.expansion = 0.0;
    }
    w.noninteractive.bg_fill = BG2;
    w.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    w.noninteractive.corner_radius = CornerRadius::same(4);
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = vec2(S8, S8);
        s.spacing.button_padding = vec2(S12, 6.0);
        s.spacing.interact_size.y = 32.0;
        // Escala: etiquetas 11, texto 13–14, secundarios 17, títulos 28, valores 40
        for (style, font) in [(egui::TextStyle::Body, FontId::proportional(13.5)), (egui::TextStyle::Button, FontId::proportional(13.5)),
                              (egui::TextStyle::Small, FontId::proportional(11.0)), (egui::TextStyle::Monospace, FontId::monospace(12.0)),
                              (egui::TextStyle::Heading, FontId::new(28.0, semibold()))] {
            s.text_styles.insert(style, font);
        }
    });
}

// Jerarquía: página 28 (Heading) > sección 18 con regla blanca > mando y valor en blanco > ayuda en gris.
// El gris es solo para ayuda, unidades y opciones de navegación: nada que se pueda usar parece una nota.
pub fn title(text: &str) -> RichText { RichText::new(text).font(FontId::new(18.0, semibold())) }
pub fn muted(text: impl Into<String>) -> RichText { RichText::new(text.into()).color(MUTED) }
/// Etiqueta técnica pequeña en monoespaciada (unidades, coordenadas, tiempos).
pub fn tech(text: impl Into<String>) -> RichText { RichText::new(text.into()).font(FontId::new(11.0, mono())).color(MUTED) }
/// Valor numérico destacado (tabular).
pub fn value(text: impl Into<String>, size: f32) -> RichText { RichText::new(text.into()).font(FontId::new(size, mono_medium())) }
pub fn icon(ch: char, size: f32) -> RichText { RichText::new(ch.to_string()).font(FontId::new(size, icons())) }

pub fn rule(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(r, CornerRadius::ZERO, BORDER);
}

/// Título de sección: regla blanca de 2 px y, a la derecha, los mandos propios de la sección.
pub fn head(ui: &mut Ui, name: &str, right: impl FnOnce(&mut Ui)) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 2.0), Sense::hover());
    ui.painter().rect_filled(r, CornerRadius::ZERO, TEXT);
    ui.horizontal(|ui| {
        ui.set_min_height(32.0);
        ui.label(title(name));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), right);
    });
}

/// Grupo funcional del panel: título y contenido (sin tarjeta).
pub fn section(ui: &mut Ui, name: &str, add: impl FnOnce(&mut Ui)) {
    head(ui, name, |_| {});
    add(ui);
    ui.add_space(S24);
}

/// Fila «No compatible»: el control existe en el sistema de diseño pero este dispositivo no lo admite (aún).
pub fn unsupported(ui: &mut Ui, name: &str, why: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(name).color(MUTED));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(tech("No compatible")));
    });
    ui.label(muted(why).size(11.5));
}

/// Valor numérico grande con su unidad sobre la misma línea base.
pub fn big_value(ui: &mut Ui, value: impl Into<String>, unit: impl Into<String>) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::hover());
    let n = ui.painter().text(rect.left_center(), Align2::LEFT_CENTER, value.into(), FontId::new(48.0, mono_medium()), TEXT);
    unit_at(ui, n, unit);
}

/// Unidad a la derecha de un número de 48 px, sobre su línea base.
pub fn unit_at(ui: &Ui, number: egui::Rect, unit: impl Into<String>) {
    ui.painter().text(number.right_center() + vec2(S8, 24.0), Align2::LEFT_BOTTOM, unit.into(), FontId::new(12.0, mono()), MUTED);
}

/// Fila clave-valor: etiqueta secundaria a la izquierda, valor tabular a la derecha.
pub fn kv(ui: &mut Ui, label: &str, value: RichText) {
    ui.horizontal(|ui| {
        ui.set_min_height(28.0);
        ui.label(RichText::new(label).color(MUTED));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(value));
    });
}

/// Estado de conexión sin colores: lleno = conectado, medio = dormido, anillo = sin conexión.
#[derive(Clone, Copy, PartialEq)]
pub enum Link {
    On,
    Asleep,
    Off,
}

pub fn status_mark(p: &egui::Painter, c: egui::Pos2, link: Link) {
    match link {
        Link::On => {
            p.circle_filled(c, 4.0, TEXT);
        }
        Link::Asleep => {
            p.circle_stroke(c, 3.5, Stroke::new(1.0, TEXT));
            p.add(egui::Shape::convex_polygon((0..=12).map(|i| {
                let a = std::f32::consts::PI * (0.5 + i as f32 / 12.0);
                c + vec2(a.cos(), a.sin()) * 4.0
            }).collect(), TEXT, Stroke::NONE));
        }
        Link::Off => {
            p.circle_stroke(c, 3.5, Stroke::new(1.0, MUTED));
        }
    }
}

/// Fila seleccionable: la elegida es una placa blanca con texto negro.
pub fn select_row(ui: &mut Ui, on: bool, left: &str, right: &str) -> egui::Response {
    item_row(ui, on, left, right, &[]).0
}

/// Fila de lista con sus acciones (icono, ayuda), visibles en la elegida. Devuelve la acción pulsada.
pub fn item_row(ui: &mut Ui, on: bool, left: &str, right: &str, actions: &[(char, &str)]) -> (egui::Response, Option<usize>) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
    if on || resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(4), if on { TEXT } else { SURFACE });
    }
    let ink = if on { ON_ACCENT } else { TEXT };
    let mut x = rect.right() - S12;
    let mut hit = None;
    if on {
        for (i, (glyph, hint)) in actions.iter().enumerate().rev() {
            let r = egui::Rect::from_center_size(egui::pos2(x - 8.0, rect.center().y), vec2(28.0, 28.0));
            let b = ui.interact(r, resp.id.with(i), Sense::click()).on_hover_text(*hint);
            if b.hovered() || b.has_focus() {
                ui.painter().rect_filled(r, CornerRadius::same(4), Color32::from_gray(0xd0));
            }
            ui.painter().text(r.center(), Align2::CENTER_CENTER, glyph, FontId::new(14.0, icons()), ink);
            if b.clicked() {
                hit = Some(i);
            }
            x -= 30.0;
        }
    }
    let p = ui.painter();
    if !right.is_empty() {
        x = p.text(egui::pos2(x, rect.center().y), Align2::RIGHT_CENTER, right, FontId::new(12.0, mono()), if on { ON_ACCENT } else { MUTED }).left();
    }
    let font = FontId::new(13.5, if on { semibold() } else { FontFamily::Proportional });
    p.with_clip_rect(egui::Rect::from_min_max(rect.min, egui::pos2(x - S8, rect.bottom())))
        .text(rect.left_center() + vec2(S12, 0.0), Align2::LEFT_CENTER, left, font, ink);
    if resp.has_focus() {
        p.rect_stroke(rect.expand(2.0), CornerRadius::same(5), Stroke::new(1.0, TEXT), egui::StrokeKind::Outside);
    }
    (resp, hit)
}

/// Botón cuadrado de icono (32 px), sin caja hasta pasar el puntero.
pub fn icon_button(ui: &mut Ui, glyph: char, hint: &str) -> egui::Response {
    ui.add(egui::Button::new(icon(glyph, 14.0)).frame_when_inactive(false).min_size(vec2(32.0, 32.0))).on_hover_text(hint)
}

/// Acción secundaria: icono y texto sin caja, subrayada al pasar el puntero.
pub fn action(ui: &mut Ui, glyph: char, text: &str) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(text.into(), FontId::proportional(13.5), TEXT);
    let (rect, resp) = ui.allocate_exact_size(vec2(22.0 + galley.size().x + S12, 32.0), Sense::click());
    let p = ui.painter();
    p.text(rect.left_center(), Align2::LEFT_CENTER, glyph, FontId::new(14.0, icons()), TEXT);
    let at = egui::pos2(rect.left() + 22.0, rect.center().y - galley.size().y / 2.0);
    let line = egui::Rangef::new(at.x, at.x + galley.size().x);
    p.galley(at, galley, TEXT);
    if resp.hovered() || resp.has_focus() {
        p.hline(line, rect.center().y + 10.0, Stroke::new(1.0, TEXT));
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Aplicar: dos placas con una junta; la derecha cuenta los cambios sin enviar.
/// Sin cambios queda en contorno y sirve para reenviar. `pending` None = no se sabe qué tiene el mouse.
pub fn apply(ui: &mut Ui, text: &str, pending: Option<usize>, enabled: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(200.0, 36.0), if enabled { Sense::click() } else { Sense::hover() });
    let solid = enabled && pending != Some(0);
    let count = pending.filter(|n| *n > 0 && enabled);
    let seam = if count.is_some() { rect.right() - 40.0 } else { rect.right() };
    let fill = if !solid { if resp.hovered() && enabled { SURFACE } else { BG } } else if resp.hovered() { Color32::WHITE } else { ACCENT };
    let line = Stroke::new(1.0, if solid { fill } else { BORDER });
    let ink = if solid { ON_ACCENT } else { MUTED };
    let p = ui.painter();
    let main = egui::Rect::from_min_max(rect.min, egui::pos2(seam, rect.bottom()));
    let (l, r) = (if count.is_some() { 0 } else { 4 }, 4);
    p.rect(main, CornerRadius { nw: r, sw: r, ne: l, se: l }, fill, line, egui::StrokeKind::Inside);
    p.text(main.center(), Align2::CENTER_CENTER, text, FontId::new(13.5, semibold()), ink);
    if let Some(n) = count {
        let side = egui::Rect::from_min_max(egui::pos2(seam + 2.0, rect.top()), rect.max);
        p.rect(side, CornerRadius { nw: 0, sw: 0, ne: r, se: r }, fill, line, egui::StrokeKind::Inside);
        p.text(side.center(), Align2::CENTER_CENTER, n, FontId::new(13.5, mono_medium()), ink);
    }
    if resp.has_focus() {
        p.rect_stroke(rect.expand(3.0), CornerRadius::same(6), Stroke::new(1.0, TEXT), egui::StrokeKind::Outside);
    }
    match pending {
        Some(0) if enabled => resp.on_hover_text("No hay cambios. Pulsa para enviarlo otra vez."),
        Some(_) if enabled => resp.on_hover_text("Cambios que aún no están en el mouse"),
        _ => resp,
    }
}

pub fn primary(ui: &mut Ui, text: &str, enabled: bool) -> egui::Response {
    ui.add_enabled(
        enabled,
        egui::Button::new(RichText::new(text).font(FontId::new(13.5, semibold())).color(if enabled { ON_ACCENT } else { MUTED }))
            .fill(if enabled { ACCENT } else { SURFACE })
            .stroke(if enabled { Stroke::NONE } else { Stroke::new(1.0, BORDER) })
            .corner_radius(CornerRadius::same(4))
            .min_size(vec2(140.0, 36.0)),
    )
}

/// Interruptor de dos posiciones: fila completa pulsable, dos placas rectas a la derecha.
pub fn toggle(ui: &mut Ui, on: &mut bool, label: &str) -> egui::Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let p = ui.painter();
    p.text(rect.left_center(), Align2::LEFT_CENTER, label, FontId::proportional(13.5), TEXT);
    let edge = Stroke::new(1.0, if resp.hovered() { TEXT } else { MUTED });
    for (i, lit) in [(0.0, !*on), (1.0, *on)] {
        let r = egui::Rect::from_min_size(egui::pos2(rect.right() - 38.0 + i * 20.0, rect.center().y - 8.0), vec2(18.0, 16.0));
        let fill = match (lit, *on) { (true, true) => TEXT, (true, false) => MUTED, _ => BG };
        p.rect(r, CornerRadius::same(2), fill, if lit { Stroke::new(1.0, fill) } else { edge }, egui::StrokeKind::Inside);
    }
    p.text(egui::pos2(rect.right() - 48.0, rect.center().y), Align2::RIGHT_CENTER, if *on { "Sí" } else { "No" }, FontId::new(12.0, mono()), if *on { TEXT } else { MUTED });
    if resp.has_focus() {
        p.rect_stroke(rect.expand2(vec2(4.0, 0.0)), CornerRadius::same(4), Stroke::new(1.0, MUTED), egui::StrokeKind::Outside);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Opción que cuelga de una línea; elegida = placa blanca.
pub fn plate(ui: &mut Ui, on: bool, text: &str, width: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 32.0), Sense::click());
    let p = ui.painter();
    if on || resp.hovered() {
        p.rect_filled(rect, CornerRadius { nw: 0, ne: 0, sw: 4, se: 4 }, if on { TEXT } else { SURFACE });
    }
    p.hline(rect.x_range(), rect.top() + 0.5, Stroke::new(1.0, if on { TEXT } else { MUTED }));
    p.text(rect.center(), Align2::CENTER_CENTER, text, FontId::new(12.5, if on { mono_medium() } else { mono() }), if on { ON_ACCENT } else { TEXT });
    if resp.has_focus() {
        p.rect_stroke(rect.shrink(2.0), CornerRadius::same(3), Stroke::new(1.0, MUTED), egui::StrokeKind::Inside);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Opciones excluyentes a todo el ancho, separadas por juntas de 2 px. Devuelve true si cambió.
pub fn segmented<T: PartialEq + Copy>(ui: &mut Ui, value: &mut T, options: &[(T, String)]) -> bool {
    let before = *value;
    let width = (ui.available_width() - 2.0 * (options.len() - 1) as f32) / options.len() as f32;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        for (v, text) in options {
            if plate(ui, *value == *v, text, width).clicked() {
                *value = *v;
            }
        }
    });
    *value != before
}

/// Estado del diálogo de captura de teclas.
pub struct Capture {
    pub combo: bool,
    pub modifiers: u8,
    pub key: u8,
}

/// Muestra el diálogo. Some(true) = aceptado, Some(false) = cancelado, None = sigue abierto.
pub fn capture_modal(ctx: &egui::Context, cap: &mut Capture) -> Option<bool> {
    // Toda tecla se captura (Tab/Esc/Enter incluidas)
    let keys: Vec<egui::Key> = ctx.input(|i| i.events.iter().filter_map(|e| match e {
        egui::Event::Key { key, pressed: true, repeat: false, .. } => Some(*key),
        _ => None,
    }).collect());
    let mods = ctx.input(|i| i.modifiers);
    for key in keys {
        if let Some(u) = data::hid_of(key) {
            if !(cap.combo && (0xE0..=0xE7).contains(&u)) {
                cap.key = u;
            }
        }
    }
    if cap.combo {
        cap.modifiers |= (mods.ctrl as u8) | (mods.shift as u8) << 1 | (mods.alt as u8) << 2;
    }
    let mut result = None;
    egui::Modal::new(egui::Id::unique("capture")).frame(Frame::NONE.fill(BG2).stroke(Stroke::new(1.0, BORDER))
        .corner_radius(CornerRadius::same(6)).inner_margin(Margin::same(24))).show(ctx, |ui| {
        ui.set_width(380.0);
        ui.label(title(if cap.combo { "Combinación de teclas" } else { "Elegir tecla" }));
        ui.label(muted(if cap.combo { "Pulsa la tecla. Marca los modificadores o púlsalos." } else { "Pulsa la tecla en el teclado." }));
        let shown = if cap.combo { data::combo_name(cap.modifiers, cap.key) }
                    else if cap.key == 0 { "Pulsa una tecla".into() } else { data::key_name(cap.key) };
        ui.add_space(S12);
        ui.vertical_centered(|ui| ui.label(value(shown, 24.0)));
        ui.add_space(S12);
        if cap.combo {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (bit, name) in data::MODS {
                    if plate(ui, cap.modifiers & bit != 0, name, 93.0).clicked() {
                        cap.modifiers ^= bit;
                    }
                }
            });
            ui.add_space(S16);
        }
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if primary(ui, "Aceptar", cap.key != 0 || cap.modifiers != 0).clicked() {
                    result = Some(true);
                }
                if action(ui, '\u{E711}', "Cancelar").clicked() {
                    result = Some(false);
                }
            });
        });
    });
    result
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use egui::{pos2, Event, Modifiers, PointerButton, Pos2};

    /// Pinta `add` en un panel de 400×400 sin ventana, un cuadro por cada grupo de eventos.
    pub fn drive(frames: Vec<Vec<Event>>, mut add: impl FnMut(&mut Ui)) {
        let ctx = egui::Context::default();
        setup(&ctx);
        let screen_rect = Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(400.0, 400.0)));
        for events in [vec![], vec![]].into_iter().chain(frames).chain([vec![]]) {
            ctx.run_ui(egui::RawInput { screen_rect, events, ..Default::default() }, |ui| add(ui)).textures_delta.clear(); // no hay GPU que las reciba
        }
    }

    pub fn press(x: f32, y: f32, pressed: bool) -> Event {
        Event::PointerButton { pos: pos2(x, y), button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }
    }

    fn click(x: f32, y: f32) -> Vec<Vec<Event>> {
        vec![vec![Event::PointerMoved(pos2(x, y))], vec![press(x, y, true)], vec![press(x, y, false)]]
    }

    #[test]
    fn controls_answer_clicks() {
        let (mut hz, mut on) = (125, false);
        drive([click(390.0, 16.0), click(20.0, 56.0)].concat(), |ui| {
            segmented(ui, &mut hz, &[(125, "125".into()), (1000, "1000".into())]);
            toggle(ui, &mut on, "Motion sync"); // toda la fila es pulsable
        });
        assert_eq!((hz, on), (1000, true));

        // Las acciones de una fila solo existen en la elegida
        let mut hits = vec![];
        drive([click(380.0, 16.0), click(380.0, 56.0)].concat(), |ui| {
            for (i, on) in [true, false].into_iter().enumerate() {
                if item_row(ui, on, "Macro", "", &[('r', "Renombrar"), ('x', "Eliminar")]).1 == Some(1) {
                    hits.push(i);
                }
            }
        });
        assert_eq!(hits, [0]);

        // Aplicar: sin cambios se puede reenviar; desactivado no responde
        for (enabled, want) in [(true, 1), (false, 0)] {
            let mut n = 0;
            drive(click(50.0, 16.0), |ui| n += apply(ui, "Sin cambios", Some(0), enabled).clicked() as i32);
            assert_eq!(n, want);
        }
    }
}
