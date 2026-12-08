//! Macros: editor de secuencias con línea temporal vertical (centro) y lista/propiedades (panel).
use std::time::Instant;

use eframe::egui::{self, pos2, vec2, Align2, CornerRadius, FontId, PointerButton, Rect, RichText, Sense, Stroke, Ui, UiBuilder};

use crate::app::Shared;
use crate::data::{self, MacroDef, MACRO_MAX_PAIRS, MOUSE_CODES};
use crate::protocol::{MacroEvent, MACRO};
use crate::theme::{self as t, Capture, BORDER, MUTED, SURFACE, TEXT};

#[derive(Default)]
pub struct MacrosPage {
    current: Option<String>,
    row: Option<usize>,
    recording: bool,
    last_t: Option<Instant>,
    prev_mods: (bool, bool, bool),
    naming: Option<(String, Option<String>)>, // (texto, nombre anterior si es renombrar)
    confirm_delete: bool,
    default_delay: Option<u32>,
    capture: Option<Capture>,
}

impl MacrosPage {
    pub fn stop(&mut self) {
        self.recording = false;
    }

    fn events<'a>(&self, sh: &'a mut Shared) -> Option<&'a mut Vec<MacroEvent>> {
        self.current.as_ref().and_then(|n| sh.profile.macros.get_mut(n)).map(|m| &mut m.events)
    }

    fn append(&mut self, sh: &mut Shared, code: u8, down: bool) {
        let delay = self.default_delay.unwrap_or(30);
        let (recording, last) = (self.recording, self.last_t);
        let Some(events) = self.events(sh) else {
            return sh.fail("Primero crea o elige una macro.");
        };
        let now = Instant::now();
        if let (true, Some(last), Some(prev)) = (recording, last, events.last_mut()) {
            prev.delay = (now - last).as_millis().clamp(1, 60_000) as u32; // retardo real entre eventos
        }
        events.push(MacroEvent { code, down, delay });
        self.last_t = Some(now);
    }

    fn add_pair(&mut self, sh: &mut Shared, code: u8) {
        self.append(sh, code, true);
        self.append(sh, code, false);
    }

    // ---------- panel: lista de macros y propiedades del evento ----------
    pub fn panel(&mut self, ui: &mut Ui, sh: &mut Shared) {
        if self.current.as_ref().is_none_or(|n| !sh.profile.macros.contains_key(n)) {
            self.current = sh.profile.macros.keys().next().cloned();
        }
        t::head(ui, "Mis macros", |_| {});
        ui.spacing_mut().item_spacing.y = 2.0;
        let names: Vec<String> = sh.profile.macros.keys().cloned().collect();
        for name in &names {
            let pairs = data::macro_pairs(&sh.profile.macros[name].events);
            let on = self.current.as_ref() == Some(name);
            let (row, act) = t::item_row(ui, on, name, &format!("{pairs} eventos"), &[('\u{E8AC}', "Renombrar"), ('\u{EDE1}', "Exportar"), ('\u{E74D}', "Eliminar")]);
            match act {
                Some(0) => self.naming = Some((name.clone(), Some(name.clone()))),
                Some(1) => self.export(sh),
                Some(_) => self.confirm_delete = true,
                None if row.clicked() && !on => {
                    self.current = Some(name.clone());
                    self.row = None;
                    self.recording = false;
                    self.confirm_delete = false;
                }
                None => {}
            }
        }
        if names.is_empty() {
            ui.label(t::muted("Aún no hay macros."));
        }
        ui.spacing_mut().item_spacing.y = t::S8;
        self.list_actions(ui, sh);
        ui.add_space(t::S16);
        t::head(ui, "Evento", |_| {});
        self.event_props(ui, sh);
    }

    fn list_actions(&mut self, ui: &mut Ui, sh: &mut Shared) {
        if let Some((text, old)) = &mut self.naming {
            let edit = ui.add(egui::TextEdit::singleline(text).char_limit(24).hint_text("Nombre de la macro").desired_width(f32::INFINITY));
            edit.request_focus();
            let (text, old) = (text.trim().to_string(), old.clone());
            let ok = ui.horizontal(|ui| {
                let ok = t::primary(ui, "Aceptar", !text.is_empty()).clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter));
                ui.add_space(t::S8);
                if t::action(ui, '\u{E711}', "Cancelar").clicked() {
                    self.naming = None;
                }
                ok
            }).inner;
            if ok && !text.is_empty() {
                if old.as_deref() != Some(text.as_str()) && sh.profile.macros.contains_key(&text) {
                    sh.fail("Ya existe una macro con ese nombre.");
                } else {
                    let def = old.as_ref().and_then(|o| sh.profile.macros.remove(o)).unwrap_or_default();
                    for b in sh.profile.buttons.iter_mut().chain(&mut sh.profile.soft).filter(|b| b.action == MACRO) {
                        if b.macro_name.is_some() && b.macro_name == old {
                            b.macro_name = Some(text.clone()); // los botones siguen apuntando a la macro renombrada
                        }
                    }
                    sh.profile.macros.insert(text.clone(), def);
                    self.current = Some(text);
                    self.naming = None;
                    sh.save();
                }
            }
            return;
        }
        if self.confirm_delete {
            ui.label(RichText::new(format!("¿Eliminar «{}»? No se puede deshacer.", self.current.clone().unwrap_or_default())).color(TEXT));
            ui.horizontal(|ui| {
                if t::primary(ui, "Sí, eliminar", true).clicked() {
                    if let Some(c) = self.current.take() {
                        sh.profile.macros.remove(&c);
                        sh.save();
                    }
                    self.confirm_delete = false;
                }
                ui.add_space(t::S8);
                if t::action(ui, '\u{E711}', "Cancelar").clicked() {
                    self.confirm_delete = false;
                }
            });
            return;
        }
        ui.horizontal(|ui| {
            if t::action(ui, '\u{E710}', "Nueva macro").clicked() {
                self.naming = Some((String::new(), None));
            }
            if t::action(ui, '\u{E8B5}', "Importar").clicked() {
                self.import(sh);
            }
        });
    }

    fn event_props(&mut self, ui: &mut Ui, sh: &mut Shared) {
        let d = self.default_delay.get_or_insert(30);
        ui.horizontal(|ui| {
            ui.label("Retardo por defecto");
            ui.add(egui::DragValue::new(d).range(1..=60_000).suffix(" ms"));
        });
        ui.add_space(t::S16);
        let row = self.row;
        let Some(ev) = self.events(sh) else { return };
        let Some(r) = row.filter(|&r| r < ev.len()) else {
            ui.label(t::muted("Elige un evento en la línea temporal para editarlo."));
            return;
        };
        ui.label(t::tech(format!("Evento {} de {}", r + 1, ev.len())));
        let e = &ev[r];
        ui.label(t::title(&format!("{}  {}", if e.down { "Pulsar" } else { "Soltar" }, data::key_name(e.code))));
        let mut action = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = t::S4;
            if t::icon_button(ui, '\u{E70E}', "Subir").clicked() { action = Some(-1); }
            if t::icon_button(ui, '\u{E70D}', "Bajar").clicked() { action = Some(1); }
            if t::icon_button(ui, '\u{E74D}', "Quitar evento").clicked() { action = Some(0); }
        });
        match action {
            Some(0) => {
                ev.remove(r);
                self.row = (!ev.is_empty()).then(|| r.min(ev.len() - 1));
            }
            Some(step) => {
                let to = r as isize + step;
                if to >= 0 && (to as usize) < ev.len() {
                    ev.swap(r, to as usize);
                    self.row = Some(to as usize);
                }
            }
            None => {}
        }
        ui.add_space(t::S16);
        if t::action(ui, '\u{E74D}', "Vaciar macro").clicked() {
            ev.clear();
            self.row = None;
        }
    }

    fn import(&mut self, sh: &mut Shared) {
        let Some(path) = rfd::FileDialog::new().add_filter("Macro X6", &["json"]).pick_file() else { return };
        #[derive(serde::Deserialize)]
        struct File {
            name: Option<String>,
            events: Vec<MacroEvent>,
        }
        let parsed = std::fs::read_to_string(&path).ok().and_then(|s| serde_json::from_str::<File>(&s).ok());
        let Some(file) = parsed else { return sh.fail("El archivo no es una macro válida.") };
        let events = file.events.into_iter().map(|e| MacroEvent { delay: e.delay.clamp(1, 60_000), ..e }).collect();
        let mut name: String = file.name.unwrap_or_else(|| path.file_stem().unwrap_or_default().to_string_lossy().into()).chars().take(24).collect();
        while sh.profile.macros.contains_key(&name) {
            name = name.chars().take(21).collect::<String>() + " 2";
        }
        sh.profile.macros.insert(name.clone(), MacroDef { events });
        self.current = Some(name);
        sh.save();
    }

    fn export(&self, sh: &mut Shared) {
        let Some(name) = &self.current else { return };
        let Some(path) = rfd::FileDialog::new().add_filter("Macro X6", &["json"]).set_file_name(format!("{name}.json")).save_file() else { return };
        let json = serde_json::json!({ "name": name, "events": sh.profile.macros[name].events });
        match std::fs::write(&path, serde_json::to_string_pretty(&json).unwrap_or_default()) {
            Ok(()) => sh.toast(format!("Macro exportada a {}.", path.display())),
            Err(e) => sh.fail(format!("No se pudo exportar: {e}")),
        }
    }

    // ---------- centro: cabecera, grabación y línea temporal ----------
    pub fn center(&mut self, ui: &mut Ui, rect: Rect, sh: &mut Shared) {
        if self.current.as_ref().is_none_or(|n| !sh.profile.macros.contains_key(n)) {
            self.current = sh.profile.macros.keys().next().cloned();
        }
        let inner = rect.shrink(t::S24);
        ui.scope_builder(UiBuilder::new().max_rect(inner), |ui| {
            let (pairs, longs, total) = self.current.as_ref().and_then(|n| sh.profile.macros.get(n)).map_or((0, 0, 0), |m| {
                (data::macro_pairs(&m.events), m.events.iter().filter(|e| e.delay > 1270).count(), m.events.iter().map(|e| e.delay as u64).sum::<u64>())
            });
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = t::S4;
                    ui.heading(self.current.as_deref().unwrap_or("Sin macro"));
                    let limit = if longs > 10 { "   máximo 10 retardos de más de 1,27 s".to_string() }
                                else if pairs > MACRO_MAX_PAIRS { "   supera el límite del mouse".into() } else { String::new() };
                    ui.label(t::tech(format!("{pairs} / {MACRO_MAX_PAIRS} eventos   duración {:.2} s{limit}", total as f32 / 1000.0)));
                });
            });
            ui.add_space(t::S8);
            ui.horizontal(|ui| self.toolbar(ui, sh));
            ui.add_space(t::S16);
            self.click_pad(ui, sh);
            ui.add_space(t::S16);
            self.timeline(ui, sh);
        });
        if self.recording {
            self.record_keys(ui.ctx(), sh);
        }
        if let Some(cap) = &mut self.capture {
            if let Some(ok) = t::capture_modal(ui.ctx(), cap) {
                let key = cap.key;
                self.capture = None;
                if ok && key != 0 {
                    self.add_pair(sh, key);
                }
            }
        }
    }

    fn toolbar(&mut self, ui: &mut Ui, sh: &mut Shared) {
        let rec = t::primary(ui, if self.recording { "Detener grabación" } else { "Grabar" }, true);
        ui.add_space(t::S16);
        if t::action(ui, '\u{E765}', "Añadir tecla").clicked() {
            if self.current.is_some() {
                self.capture = Some(Capture { combo: false, modifiers: 0, key: 0 });
            } else {
                sh.fail("Primero crea o elige una macro.");
            }
        }
        let click = t::action(ui, '\u{E962}', "Añadir clic");
        egui::Popup::menu(&click).show(|ui| {
            for code in MOUSE_CODES {
                if t::select_row(ui, false, &data::key_name(code), "").clicked() {
                    self.add_pair(sh, code);
                    ui.close();
                }
            }
        });
        if rec.clicked() {
            if self.recording {
                self.recording = false;
            } else if self.current.is_some() {
                self.recording = true;
                self.last_t = None;
                self.prev_mods = (false, false, false);
                ui.memory_mut(|m| m.stop_text_input());
            } else {
                sh.fail("Primero crea o elige una macro.");
            }
        }
    }

    /// Zona para grabar clics del mouse mientras se graba.
    fn click_pad(&mut self, ui: &mut Ui, sh: &mut Shared) {
        let (pad, _) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::click());
        let p = ui.painter();
        p.rect_stroke(pad, CornerRadius::same(4), Stroke::new(1.0, if self.recording { TEXT } else { BORDER }), egui::StrokeKind::Inside);
        let text = if self.recording { "Grabando. Pulsa teclas o haz clic aquí con los botones que quieras grabar." }
                   else { "Al grabar se registran las teclas, los clics en esta zona y los retardos reales." };
        p.text(pad.center(), Align2::CENTER_CENTER, text, FontId::proportional(13.0), if self.recording { TEXT } else { MUTED });
        if self.recording {
            let clicks: Vec<(PointerButton, bool)> = ui.input(|i| i.events.iter().filter_map(|e| match e {
                egui::Event::PointerButton { pos, button, pressed, .. } if pad.contains(*pos) => Some((*button, *pressed)),
                _ => None,
            }).collect());
            for (button, pressed) in clicks {
                let code = match button {
                    PointerButton::Primary => 0xF1, PointerButton::Secondary => 0xF2, PointerButton::Middle => 0xF3,
                    PointerButton::Extra1 => 0xF4, PointerButton::Extra2 => 0xF5,
                };
                self.append(sh, code, pressed);
            }
        }
    }

    /// Línea temporal vertical: tiempo de inicio, nodo (lleno = pulsar, anillo = soltar), acción y retardo.
    fn timeline(&mut self, ui: &mut Ui, sh: &mut Shared) {
        let row_sel = self.row;
        let Some(events) = self.events(sh) else {
            ui.label(t::muted("Crea una macro con «Nueva» en el panel derecho."));
            return;
        };
        if events.is_empty() {
            ui.add_space(t::S24);
            ui.vertical_centered(|ui| ui.label(t::muted("Sin eventos. Pulsa Grabar o añade una tecla.")));
            return;
        }
        let mut clicked = None;
        egui::ScrollArea::vertical().auto_shrink(false).stick_to_bottom(true).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.style_mut().override_font_id = Some(FontId::new(12.0, t::mono())); // tiempos tabulares
            let mut start = 0u64;
            let n = events.len();
            for (i, e) in events.iter_mut().enumerate() {
                let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
                let on = row_sel == Some(i);
                let line_x = rect.left() + 96.0;
                let p = ui.painter();
                if on {
                    p.rect_filled(rect, CornerRadius::same(4), SURFACE);
                    p.rect_filled(Rect::from_min_size(rect.left_top(), vec2(2.0, rect.height())), CornerRadius::ZERO, TEXT);
                } else if resp.hovered() {
                    p.rect_filled(rect, CornerRadius::same(4), t::BG2);
                }
                let top = if i == 0 { rect.center().y } else { rect.top() };
                let bottom = if i + 1 == n { rect.center().y } else { rect.bottom() };
                p.line_segment([pos2(line_x, top), pos2(line_x, bottom)], Stroke::new(1.0, BORDER));
                let node = pos2(line_x, rect.center().y);
                if e.down {
                    p.circle_filled(node, 4.0, TEXT);
                } else {
                    p.circle(node, 3.5, t::BG, Stroke::new(1.5, TEXT));
                }
                p.text(pos2(line_x - 16.0, node.y), Align2::RIGHT_CENTER, format!("{start} ms"), FontId::new(11.0, t::mono()), MUTED);
                p.text(pos2(line_x + 20.0, node.y), Align2::LEFT_CENTER, if e.down { "Pulsar" } else { "Soltar" }, FontId::proportional(12.0), MUTED);
                p.text(pos2(line_x + 80.0, node.y), Align2::LEFT_CENTER, data::key_name(e.code), FontId::proportional(13.5), TEXT);
                let field = Rect::from_min_size(pos2(rect.right() - 100.0, rect.top() + 2.0), vec2(92.0, 28.0));
                ui.put(field, egui::DragValue::new(&mut e.delay).range(1..=60_000).suffix(" ms"));
                if resp.clicked() {
                    clicked = Some(i);
                }
                start += e.delay as u64;
            }
        });
        if clicked.is_some() {
            self.row = clicked;
        }
    }

    /// Teclas durante la grabación: eventos de egui + cambios de Ctrl/Shift/Alt (egui no siempre los envía como tecla).
    fn record_keys(&mut self, ctx: &egui::Context, sh: &mut Shared) {
        let (keys, mods) = ctx.input(|i| {
            let keys: Vec<(u8, bool)> = i.events.iter().filter_map(|e| match e {
                egui::Event::Key { key, pressed, repeat: false, .. } => data::hid_of(*key).filter(|u| !(0xE0..=0xE7).contains(u)).map(|u| (u, *pressed)),
                _ => None,
            }).collect();
            (keys, (i.modifiers.ctrl, i.modifiers.shift, i.modifiers.alt))
        });
        for ((now, before), code) in [((mods.0, self.prev_mods.0), 0xE0u8), ((mods.1, self.prev_mods.1), 0xE1), ((mods.2, self.prev_mods.2), 0xE2)] {
            if now != before {
                self.append(sh, code, now);
            }
        }
        self.prev_mods = mods;
        for (u, pressed) in keys {
            self.append(sh, u, pressed);
        }
    }
}
