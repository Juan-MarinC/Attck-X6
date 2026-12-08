//! Resumen: estado del dispositivo y configuración activa, sin gráficos decorativos.
use eframe::egui::{pos2, vec2, CornerRadius, Rect, Sense, Ui};

use crate::app::Shared;
use crate::theme::{self as t, Link, BORDER, TEXT};
use crate::viewer::link_of;

fn status(ui: &mut Ui, text: &str, link: Link) {
    t::head(ui, text, |ui| {
        let (r, _) = ui.allocate_exact_size(vec2(8.0, 24.0), Sense::hover());
        t::status_mark(ui.painter(), r.center(), link);
    });
}

/// Mouse sin protocolo conocido: identificación y capa de software.
fn generic(ui: &mut Ui, sh: &Shared, m: &crate::mice::Mouse) {
    status(ui, "Detectado", Link::On);
    ui.label(t::muted("Se configura con la capa de software de X6 Control."));
    ui.add_space(t::S24);
    t::head(ui, "Dispositivo", |_| {});
    t::kv(ui, "Fabricante", t::value(m.vendor.clone(), 13.0));
    t::kv(ui, "Identificador", t::value(format!("{:04X}:{:04X}", m.vid, m.pid), 13.0));
    t::kv(ui, "Modo", t::value("Capa de software", 13.0));
    t::kv(ui, "Botones reasignados", t::value(sh.soft_count().to_string(), 13.0));
    t::kv(ui, "Perfil", t::value(sh.profile.name.clone(), 13.0));
    ui.add_space(t::S16);
    ui.label(t::muted("Botones y macros funcionan con cualquier mouse mientras X6 Control esté abierto o en la bandeja. DPI y polling se guardan en la memoria del mouse y necesitan su protocolo, que aún no es compatible.").size(12.0));
}

pub fn panel(ui: &mut Ui, sh: &mut Shared) {
    if let Some(m) = sh.device().filter(|m| !m.hardware()).cloned() {
        return generic(ui, sh, &m);
    }
    let s = &sh.status;
    let link = link_of(s);
    status(ui, match link { Link::On => "Conectado", Link::Asleep => "Dormido", Link::Off => "Sin conexión" }, link);
    ui.label(t::muted(match link {
        Link::On => "El mouse responde y acepta cambios.",
        Link::Asleep => "En reposo o fuera de alcance. Muévelo para despertarlo.",
        Link::Off => "Conecta el receptor 2.4G o el cable USB.",
    }));
    ui.add_space(t::S24);

    let p = &sh.profile;
    let stage = p.active.clamp(1, p.dpi.len());
    t::head(ui, "DPI activo", |_| {});
    t::big_value(ui, p.dpi[stage - 1].to_string(), format!("nivel {stage} de {}", p.dpi.len()));
    ui.add_space(t::S24);

    t::head(ui, "Dispositivo", |_| {});
    let dash = || t::value("—", 13.0);
    let battery = match (s.connected, s.charging, s.battery) {
        (false, _, _) => dash(),
        (true, true, _) => t::value("Cargando", 13.0),
        (true, false, Some(b)) => t::value(format!("{b} %"), 13.0),
        (true, false, None) => t::value("No informada", 13.0),
    };
    t::kv(ui, "Batería", battery);
    // 10 segmentos: el mouse informa la carga en pasos de 10 %
    let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.0), Sense::hover());
    let lit = if s.connected { s.battery.unwrap_or(0) as usize / 10 } else { 0 };
    let seg = (bar.width() - 9.0 * 4.0) / 10.0;
    for i in 0..10 {
        let r = Rect::from_min_size(pos2(bar.left() + i as f32 * (seg + 4.0), bar.top()), vec2(seg, bar.height()));
        ui.painter().rect_filled(r, CornerRadius::same(1), if i < lit { TEXT } else { BORDER });
    }
    ui.add_space(t::S8);
    t::kv(ui, "Polling rate", t::value(format!("{} Hz", p.polling), 13.0));
    t::kv(ui, "Perfil", t::value(p.name.clone(), 13.0));
    t::kv(ui, "Conexión", if s.connected { t::value(s.link.clone(), 13.0) } else { dash() });
    t::kv(ui, "Identificador", if s.connected { t::value(format!("{:04X}:{:04X}", s.vid, s.pid), 13.0) } else { dash() });
    t::kv(ui, "Firmware", t::tech("No informado por el dispositivo"));
}
