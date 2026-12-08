//! Ajustes de la aplicación: movimiento, datos, restablecer y créditos.
use eframe::egui::Ui;

use crate::app::Shared;
use crate::data::{data_dir, Profile};
use crate::theme as t;

#[derive(Default)]
pub struct SettingsPage {
    confirm_reset: bool,
    /// Valor del registro, leído al abrir la página por primera vez.
    autostart: Option<bool>,
}

impl SettingsPage {
    pub fn panel(&mut self, ui: &mut Ui, sh: &mut Shared) {
        t::section(ui, "Movimiento", |ui| {
            if t::toggle(ui, &mut sh.settings.animations, "Animaciones de la interfaz").changed() {
                if let Err(e) = sh.settings.save() {
                    sh.fail(format!("No se pudo guardar el ajuste: {e}"));
                }
            }
            ui.label(t::muted("Transiciones entre secciones, etiquetas y resaltado de botones. Si Windows tiene desactivados los efectos de animación, también se reducen.").size(12.0));
        });
        t::section(ui, "Segundo plano", |ui| {
            if t::toggle(ui, &mut sh.settings.tray, "Seguir en la bandeja al cerrar").changed() {
                if let Err(e) = sh.settings.save() {
                    sh.fail(format!("No se pudo guardar el ajuste: {e}"));
                }
            }
            ui.label(t::muted("Los botones reasignados siguen funcionando con la ventana cerrada. Para salir del todo, usa Salir en el ícono de la bandeja.").size(12.0));
            ui.add_space(t::S8);
            let auto = self.autostart.get_or_insert_with(crate::tray::autostart);
            if t::toggle(ui, auto, "Iniciar con Windows").changed() {
                if let Err(e) = crate::tray::set_autostart(*auto) {
                    *auto = !*auto;
                    sh.fail(format!("No se pudo cambiar el inicio con Windows: {e}"));
                }
            }
            ui.label(t::muted("Arranca oculto en la bandeja al iniciar sesión.").size(12.0));
        });
        t::section(ui, "Datos", |ui| {
            ui.label(t::tech(data_dir().display().to_string()));
            ui.label(t::muted("Perfil activo, perfiles guardados y ajustes.").size(12.0));
            if t::action(ui, '\u{E838}', "Abrir carpeta").clicked() {
                let _ = std::fs::create_dir_all(data_dir());
                if let Err(e) = std::process::Command::new("explorer").arg(data_dir()).spawn() {
                    sh.fail(format!("No se pudo abrir la carpeta: {e}"));
                }
            }
        });
        t::section(ui, "Restablecer", |ui| {
            ui.label(t::muted("Devuelve el perfil activo a los valores de fábrica del X6: DPI, polling, sensor y botones. Las macros se conservan.").size(12.0));
            if self.confirm_reset {
                ui.label(format!("¿Restablecer «{}»?", sh.profile.name));
                ui.horizontal(|ui| {
                    if t::primary(ui, "Sí, restablecer", true).clicked() {
                        let keep = (sh.profile.name.clone(), std::mem::take(&mut sh.profile.macros));
                        sh.profile = Profile { name: keep.0, macros: keep.1, ..Profile::default() };
                        sh.save();
                        sh.toast("Valores de fábrica cargados. Aplica el perfil para enviarlos al mouse.");
                        self.confirm_reset = false;
                    }
                    ui.add_space(t::S8);
                    if t::action(ui, '\u{E711}', "Cancelar").clicked() {
                        self.confirm_reset = false;
                    }
                });
            } else if t::action(ui, '\u{E7A7}', "Restablecer valores de fábrica").clicked() {
                self.confirm_reset = true;
            }
        });
        t::head(ui, "Acerca de", |_| {});
        t::kv(ui, "Versión", t::value(env!("CARGO_PKG_VERSION"), 13.0));
        t::kv(ui, "Licencia", t::value("MIT", 13.0));
        ui.add_space(t::S8);
        ui.label(t::muted("Software libre e independiente, sin afiliación con Attack Shark.").size(12.0));
        ui.label(t::tech("IBM Plex Mono  SIL Open Font License 1.1"));
        ui.label(t::tech("Imagen de referencia  Anil Öztas, CC BY 4.0"));
        ui.label(t::tech("Segoe UI Variable  fuente del sistema"));
    }
}
