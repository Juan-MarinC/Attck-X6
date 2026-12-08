//! Botones: se eligen sobre la foto; el panel muestra sus acciones por categorías.
//! Con protocolo conocido (X6) se configura la memoria del mouse; con cualquier otro, la capa de software.
use eframe::egui::{self, vec2, Align2, FontId, Sense, Stroke, Ui};

use crate::app::Shared;
use crate::data::{self, ButtonCfg, ACTION_GROUPS, DEFAULT_ACTIONS, MACRO_MODES};
use crate::device::Job;
use crate::protocol::{self, Slot, KEY_COMBO, MACRO};
use crate::soft;
use crate::theme::{self as t, Capture, BORDER, MUTED, TEXT};
use crate::viewer::Hotspot;

/// Ranuras con botón físico en el X6 (la 5 y la 6 del firmware no tienen y conservan su valor).
const SLOTS: [usize; 8] = [0, 1, 2, 17, 16, 3, 6, 7];

fn slots(sh: &Shared) -> &'static [usize] {
    if sh.hw() { &SLOTS } else { &soft::SLOTS }
}

/// Asignaciones que se editan: las del mouse o las de la capa de software.
fn cfgs(sh: &Shared) -> &Vec<ButtonCfg> {
    if sh.hw() { &sh.profile.buttons } else { &sh.profile.soft }
}

fn cfgs_mut(sh: &mut Shared) -> &mut Vec<ButtonCfg> {
    if sh.hw() { &mut sh.profile.buttons } else { &mut sh.profile.soft }
}

#[derive(Default)]
pub struct ButtonsPage {
    sel: usize,
    /// Categoría abierta y el botón para el que se abrió: al cambiar de botón se abre la de su acción.
    tab: Option<(usize, usize)>,
    capture: Option<Capture>,
}

impl ButtonsPage {
    pub fn selected(&self) -> usize { self.sel }
    pub fn select(&mut self, slot: usize) { self.sel = slot; }

    pub fn hotspots(&self, sh: &Shared) -> Vec<Hotspot> {
        slots(sh).iter().map(|&slot| Hotspot { slot, value: sh.profile.slot_text(&cfgs(sh)[slot]) }).collect()
    }

    pub fn panel(&mut self, ui: &mut Ui, sh: &mut Shared) {
        let hw = sh.hw();
        if !slots(sh).contains(&self.sel) {
            self.sel = slots(sh)[0];
        }
        let cur = cfgs(sh)[self.sel].clone();
        let now = sh.profile.slot_text(&cur);
        let before = sh.applied.buttons.as_ref().filter(|_| hw && sh.applied.button_changed(&sh.profile, self.sel)).and_then(|o| Some(o.slot_text(o.buttons.get(self.sel)?)));
        t::head(ui, data::slot_name(self.sel), |_| {});
        // Con un cambio sin enviar se ve lo que hace hoy el mouse y lo que hará
        ui.label(t::value(before.map_or(now.clone(), |b| format!("{b} → {now}")), 13.0));
        if !hw {
            ui.label(t::muted("Vale para todos los mouse, menos el clic izquierdo, mientras X6 Control esté abierto o en la bandeja.").size(12.0));
        } else if sh.soft_count() > 0 {
            ui.label(t::muted(format!("Capa de software activa: {} botones reasignados en todos los mouse.", sh.soft_count())).size(12.0));
        }
        ui.add_space(t::S8);

        let home = ACTION_GROUPS.iter().position(|(name, items)| if cur.action == MACRO { *name == "Macro" } else { items.iter().any(|(a, _)| *a == cur.action) });
        let mut tab = self.tab.filter(|(slot, _)| *slot == self.sel).map_or(home.unwrap_or(0), |(_, i)| i);
        // Por software solo lo que no depende del firmware (sin DPI ni perfiles)
        let usable = |a: u8| hw || soft::supported(a);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(t::S16, 0.0);
            for (i, (name, items)) in ACTION_GROUPS.iter().enumerate() {
                if (*name == "Macro" || items.iter().any(|(a, _)| usable(*a))) && category(ui, name, i == tab) {
                    tab = i;
                }
            }
        });
        self.tab = Some((self.sel, tab));
        ui.add_space(t::S4);
        ui.spacing_mut().item_spacing.y = 2.0;
        let (name, items) = ACTION_GROUPS[tab];
        if name == "Macro" {
            self.macros(ui, sh, &cur);
        }
        for (aid, name) in items.iter().filter(|(a, _)| usable(*a)) {
            let combo = *aid == KEY_COMBO;
            let keys = if combo && cur.action == KEY_COMBO { data::combo_name(cur.modifiers, cur.key) } else { String::new() };
            if t::select_row(ui, cur.action == *aid, name, &keys).clicked() {
                if combo {
                    self.capture = Some(Capture { combo, modifiers: cur.modifiers, key: cur.key });
                } else {
                    self.set(sh, ButtonCfg::action(*aid));
                }
            }
        }
        if let Some(cap) = &mut self.capture {
            if let Some(ok) = t::capture_modal(ui.ctx(), cap) {
                if ok {
                    let mut b = ButtonCfg::action(KEY_COMBO);
                    (b.modifiers, b.key) = (cap.modifiers, cap.key);
                    self.set(sh, b);
                }
                self.capture = None;
            }
        }
    }

    /// Macros del perfil y, si el botón ya usa una, cómo se repite.
    fn macros(&mut self, ui: &mut Ui, sh: &mut Shared, cur: &ButtonCfg) {
        let names: Vec<String> = sh.profile.macros.keys().cloned().collect();
        if names.is_empty() {
            ui.label(t::muted("Aún no hay macros. Créalas en la sección Macros."));
        }
        let on = cur.action == MACRO;
        for name in names {
            let events = data::macro_pairs(&sh.profile.macros[&name].events);
            if t::select_row(ui, on && cur.macro_name.as_ref() == Some(&name), &name, &format!("{events} eventos")).clicked() {
                self.set(sh, ButtonCfg { macro_name: Some(name), mode: cur.mode, repeat: cur.repeat, ..ButtonCfg::action(MACRO) });
            }
        }
        if !on {
            return;
        }
        ui.add_space(t::S16);
        let mut next = cur.clone();
        t::section(ui, "Repetición", |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for (i, m) in MACRO_MODES.iter().enumerate() {
                if t::select_row(ui, next.mode == i as u8, m, "").clicked() {
                    next.mode = i as u8;
                }
            }
            if next.mode == 0 {
                ui.add_space(t::S8);
                ui.horizontal(|ui| {
                    ui.label("Veces");
                    ui.add(egui::DragValue::new(&mut next.repeat).range(1..=255));
                });
            }
        });
        if next != *cur && cfgs(sh)[self.sel] == *cur {
            self.set(sh, next);
        }
    }

    pub fn actions(&mut self, ui: &mut Ui, sh: &mut Shared) {
        if !sh.hw() {
            // Por software no hay nada que enviar: cada cambio vale al instante
            if t::action(ui, '\u{E7A7}', "Valores normales").clicked() {
                sh.profile.soft = DEFAULT_ACTIONS.iter().map(|&a| ButtonCfg::action(a)).collect();
                sh.save();
                sh.toast("Cada botón vuelve a hacer lo suyo.");
            }
            ui.label(t::muted("Se aplica al instante").size(12.0));
            return;
        }
        if sh.apply_button(ui, "Aplicar al mouse", sh.applied.button_changes(&sh.profile)) {
            apply(sh);
        }
        ui.add_space(t::S8);
        if t::action(ui, '\u{E7A7}', "De fábrica").clicked() {
            sh.profile.buttons = DEFAULT_ACTIONS.iter().map(|&a| ButtonCfg::action(a)).collect();
            sh.toast("Asignación de fábrica cargada. Aplícala para enviarla al mouse.");
        }
    }

    fn set(&mut self, sh: &mut Shared, b: ButtonCfg) {
        // En el mouse, algún botón debe seguir siendo clic izquierdo; por software el izquierdo nunca se toca
        let keeps_left = !sh.hw() || sh.profile.buttons.iter().enumerate().any(|(i, s)| if i == self.sel { b.action == 1 } else { s.action == 1 });
        if !keeps_left {
            return sh.fail("Al menos un botón debe seguir siendo clic izquierdo.");
        }
        let hw = sh.hw();
        cfgs_mut(sh)[self.sel] = b;
        if !hw {
            sh.save(); // la capa de software ya está aplicada: se guarda para la próxima vez
        }
    }
}

/// Categoría de acciones: la abierta va en negrita sobre una línea blanca.
fn category(ui: &mut Ui, name: &str, on: bool) -> bool {
    let font = FontId::new(13.5, if on { t::semibold() } else { egui::FontFamily::Proportional });
    let w = ui.painter().layout_no_wrap(name.into(), font.clone(), TEXT).size().x;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 32.0), Sense::click());
    ui.painter().text(rect.left_center(), Align2::LEFT_CENTER, name, font, TEXT);
    let line = if on { Stroke::new(3.0, TEXT) } else if resp.hovered() || resp.has_focus() { Stroke::new(1.0, MUTED) } else { Stroke::new(1.0, BORDER) };
    ui.painter().hline(rect.x_range(), rect.bottom() - 2.0, line);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// Trabajos para enviar la asignación de botones y las macros de cada ranura.
pub fn jobs(p: &data::Profile) -> Result<Vec<Job>, String> {
    let mut slots = vec![];
    for b in &p.buttons {
        let events = match (&b.macro_name, b.action == MACRO) {
            (Some(n), true) => p.macros.get(n).map(|m| m.events.clone()).unwrap_or_default(),
            _ => vec![],
        };
        if b.action == MACRO && events.is_empty() {
            return Err("hay un botón con una macro vacía o sin elegir".into());
        }
        slots.push(Slot { action: b.action, modifiers: b.modifiers, key: b.key, events, mode: b.mode, repeat: b.repeat });
    }
    let mut jobs = vec![Job::Feature(protocol::build_buttons(&slots)?)];
    for (i, s) in slots.iter().enumerate().filter(|(_, s)| s.action == MACRO) {
        jobs.push(Job::Macro(protocol::build_macro(i, &s.events, s.mode, s.repeat)?));
    }
    Ok(jobs)
}

fn apply(sh: &mut Shared) {
    match jobs(&sh.profile) {
        Ok(jobs) => {
            sh.save();
            sh.submit("Botones", jobs);
        }
        Err(e) => sh.fail(format!("No se puede aplicar: {e}")),
    }
}
