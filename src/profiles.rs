//! Perfiles: activo, guardados en este PC y acciones para crear, duplicar, renombrar, importar y exportar.
use eframe::egui::{self, Ui};

use crate::app::Shared;
use crate::data::{valid_name, Profile};
use crate::theme::{self as t};
use crate::{buttons, perf};

#[derive(PartialEq, Clone, Copy)]
enum Naming {
    New,
    Rename,
    Duplicate,
}

#[derive(Default)]
pub struct ProfilesPage {
    saved: Option<Vec<String>>, // caché de la carpeta; None = volver a leer
    sel: Option<String>,
    naming: Option<(Naming, String)>,
    confirm_delete: bool,
}

const BAD_NAME: &str = "Nombre no válido: letras, números, espacios, - _ ( ) y hasta 32 caracteres.";

impl ProfilesPage {
    pub fn panel(&mut self, ui: &mut Ui, sh: &mut Shared) {
        let saved = self.saved.get_or_insert_with(Profile::saved).clone();
        let p = &sh.profile;
        t::head(ui, "Perfil activo", |_| {});
        ui.label(t::title(&p.name).size(22.0));
        let plural = |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
        ui.label(t::tech(format!("{}   {} Hz   {}", plural(p.dpi.len(), "nivel", "niveles"), p.polling, plural(p.macros.len(), "macro", "macros"))));
        if let Some((kind, text)) = &mut self.naming {
            let kind = *kind;
            let hint = match kind { Naming::New => "Nombre del perfil nuevo", Naming::Rename => "Nuevo nombre", Naming::Duplicate => "Nombre de la copia" };
            ui.add(egui::TextEdit::singleline(text).hint_text(hint).char_limit(32).desired_width(f32::INFINITY)).request_focus();
            let name = text.clone();
            ui.horizontal(|ui| {
                if t::primary(ui, "Aceptar", !name.trim().is_empty()).clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    self.confirm_name(sh, kind, &name, &saved);
                }
                ui.add_space(t::S8);
                if t::action(ui, '\u{E711}', "Cancelar").clicked() {
                    self.naming = None;
                }
            });
        } else {
            ui.horizontal_wrapped(|ui| {
                if t::action(ui, '\u{E8AC}', "Renombrar").clicked() {
                    self.naming = Some((Naming::Rename, sh.profile.name.clone()));
                }
                if t::action(ui, '\u{E8C8}', "Duplicar").clicked() {
                    self.naming = Some((Naming::Duplicate, Profile::free_name(&format!("{} copia", sh.profile.name))));
                }
                if t::action(ui, '\u{EDE1}', "Exportar").clicked() {
                    export(sh);
                }
            });
        }
        ui.add_space(t::S24);

        t::head(ui, "Guardados en este PC", |_| {});
        let others: Vec<&String> = saved.iter().filter(|n| **n != sh.profile.name).collect();
        if others.is_empty() {
            ui.label(t::muted("No hay otros perfiles guardados."));
        }
        ui.spacing_mut().item_spacing.y = 2.0;
        for name in &others {
            let (row, act) = t::item_row(ui, self.sel.as_ref() == Some(*name), name, "", &[('\u{E74D}', "Eliminar")]);
            if act.is_some() {
                self.confirm_delete = true;
            } else if row.clicked() {
                self.sel = Some((*name).clone());
                self.confirm_delete = false;
            }
        }
        ui.spacing_mut().item_spacing.y = t::S8;
        if let Some(sel) = self.sel.clone().filter(|s| others.iter().any(|o| **o == *s)) {
            ui.add_space(t::S8);
            if self.confirm_delete {
                ui.label(format!("¿Eliminar «{sel}» de este PC? No se puede deshacer."));
                ui.horizontal(|ui| {
                    if t::primary(ui, "Sí, eliminar", true).clicked() {
                        match Profile::delete_saved(&sel) {
                            Ok(()) => sh.toast(format!("Perfil «{sel}» eliminado.")),
                            Err(e) => sh.fail(format!("No se pudo eliminar: {e}")),
                        }
                        (self.saved, self.sel, self.confirm_delete) = (None, None, false);
                    }
                    ui.add_space(t::S8);
                    if t::action(ui, '\u{E711}', "Cancelar").clicked() {
                        self.confirm_delete = false;
                    }
                });
            } else if t::primary(ui, "Activar perfil", true).clicked() {
                activate(sh, &sel);
                (self.saved, self.sel) = (None, None);
            }
        }
        ui.add_space(t::S4);
        ui.horizontal(|ui| {
            if t::action(ui, '\u{E710}', "Nuevo perfil").clicked() {
                self.naming = Some((Naming::New, Profile::free_name("Perfil")));
            }
            if t::action(ui, '\u{E8B5}', "Importar").clicked() {
                if let Some(name) = import(sh) {
                    (self.saved, self.sel) = (None, Some(name));
                }
            }
        });
        ui.add_space(t::S8);
        ui.label(t::muted("Activar carga el perfil en la aplicación; «Aplicar perfil» lo envía al mouse.").size(12.0));
    }

    fn confirm_name(&mut self, sh: &mut Shared, kind: Naming, raw: &str, saved: &[String]) {
        let Some(name) = valid_name(raw) else { return sh.fail(BAD_NAME) };
        let same_as_active = name.to_lowercase() == sh.profile.name.to_lowercase();
        let taken = saved.iter().any(|n| n.to_lowercase() == name.to_lowercase());
        if taken && !(kind == Naming::Rename && same_as_active) {
            return sh.fail(format!("Ya existe un perfil llamado «{name}»."));
        }
        match kind {
            Naming::New => {
                sh.save();
                sh.profile = Profile { name: name.clone(), ..Profile::default() };
                sh.save();
                sh.toast(format!("Perfil «{name}» creado y activo. Aplícalo para enviarlo al mouse."));
            }
            Naming::Rename => {
                let old = std::mem::replace(&mut sh.profile.name, name.clone());
                sh.save();
                if old != name {
                    let _ = Profile::delete_saved(&old); // la copia con el nombre viejo ya no se usa
                }
            }
            Naming::Duplicate => match (Profile { name: name.clone(), ..sh.profile.clone() }).store() {
                Ok(()) => sh.toast(format!("Copia guardada como «{name}».")),
                Err(e) => sh.fail(format!("No se pudo guardar: {e}")),
            },
        }
        (self.naming, self.saved) = (None, None);
    }

    pub fn actions(&mut self, ui: &mut Ui, sh: &mut Shared) {
        let pending = sh.applied.perf_changes(&sh.profile).zip(sh.applied.button_changes(&sh.profile)).map(|(a, b)| a + b);
        if sh.apply_button(ui, "Aplicar perfil", pending) {
            apply_all(sh);
        }
    }
}

fn activate(sh: &mut Shared, name: &str) {
    sh.save(); // el perfil que se deja queda guardado
    match Profile::load_saved(name) {
        Ok(p) => {
            sh.profile = p;
            sh.save();
            sh.toast(format!("Perfil «{name}» activo. Aplícalo para enviarlo al mouse."));
        }
        Err(e) => sh.fail(format!("No se pudo leer el perfil: {e}")),
    }
}

/// Importa un perfil a la biblioteca (sin activarlo). Devuelve su nombre.
fn import(sh: &mut Shared) -> Option<String> {
    let path = rfd::FileDialog::new().add_filter("Perfil X6", &["json"]).pick_file()?;
    let parsed = std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|s| Profile::from_json(&s));
    let mut p = match parsed {
        Ok(p) => p,
        Err(_) => {
            sh.fail("El archivo no es un perfil válido.");
            return None;
        }
    };
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    p.name = Profile::free_name(&valid_name(&stem).unwrap_or(p.name));
    match p.store() {
        Ok(()) => {
            sh.toast(format!("Perfil importado como «{}».", p.name));
            Some(p.name)
        }
        Err(e) => {
            sh.fail(format!("No se pudo importar: {e}"));
            None
        }
    }
}

fn export(sh: &mut Shared) {
    let Some(path) = rfd::FileDialog::new().add_filter("Perfil X6", &["json"]).set_file_name(format!("{}.json", sh.profile.name)).save_file() else { return };
    match serde_json::to_string_pretty(&sh.profile).map_err(|e| e.to_string()).and_then(|j| std::fs::write(&path, j).map_err(|e| e.to_string())) {
        Ok(()) => sh.toast(format!("Perfil exportado a {}.", path.display())),
        Err(e) => sh.fail(format!("No se pudo exportar: {e}")),
    }
}

/// Envía todo el perfil: DPI, sensor, polling, botones y macros.
fn apply_all(sh: &mut Shared) {
    let jobs = perf::jobs(&mut sh.profile).and_then(|mut j| {
        j.extend(buttons::jobs(&sh.profile)?);
        Ok(j)
    });
    match jobs {
        Ok(jobs) => {
            sh.save();
            sh.submit("Perfil", jobs);
        }
        Err(e) => sh.fail(format!("No se puede aplicar: {e}")),
    }
}
