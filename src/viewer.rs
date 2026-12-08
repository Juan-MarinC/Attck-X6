//! Device Viewer en modalidad imagen: foto del mouse detectado (o de uno parecido, indicado como
//! referencia), puntos de interacción y resaltado de la pieza elegida.
use eframe::egui::{self, pos2, vec2, Color32, ColorImage, FontId, Pos2, Rect, Sense, Stroke, TextureOptions, Ui, UiBuilder};

use crate::device::Status;
use crate::theme::{self as t, Link, BG, MUTED, TEXT};

/// Alto de la etiqueta de un botón: nombre y acción.
const LABEL_H: f32 = 40.0;

/// Imagen de un modelo: puntos (ranura, u, v) y piezas en coordenadas relativas de la foto.
pub struct Model {
    pub name: &'static str,
    ids: &'static [(u16, u16)],
    png: &'static [u8],
    /// Vacío si la foto es del modelo exacto; si no, qué mouse se muestra en su lugar.
    reference: &'static str,
    credit: &'static str,
    spots: &'static [(usize, f32, f32)],
    part: fn(usize, f32, f32) -> bool,
}

// Foto de un Pulsar X2 v3 (forma simétrica similar; no hay foto libre del X6).
// Medidas sobre la imagen de 538×1000: junta central x 270, fin de los botones y 470, rueda (230..311, 123..283).
const X6: Model = Model {
    name: "Attack Shark X6",
    ids: &[(0x1D57, 0xFA60), (0x1D57, 0xFA61)],
    png: include_bytes!("../assets/devices/x6_reference.png"),
    reference: "Imagen de referencia: Pulsar X2 v3, de forma similar",
    credit: "Foto: Anil Öztas, CC BY 4.0 (recortada y sin logotipo)",
    spots: &[(0, 0.28, 0.33), (1, 0.72, 0.33), (17, 0.505, 0.16), (2, 0.505, 0.202), (16, 0.505, 0.244),
             (6, 0.035, 0.408), (7, 0.035, 0.549)],
    part: |slot, u, v| {
        let (x, y) = (u * 538.0, v * 1000.0);
        let wheel = rounded((x - 270.0).abs(), (y - 203.0).abs(), 41.0, 80.0, 28.0);
        // Placa de los botones: hasta la junta negra, algo curva, con las esquinas de abajo redondeadas
        let edge = 232.0 - 5.5 * ((y - 240.0) / 200.0).powi(2);
        let plate = rounded((x - 270.0).abs(), y, edge, 473.0, 22.0) && !wheel;
        match slot {
            0 => plate && x < 270.0,
            1 => plate && x > 270.0,
            2 | 16 | 17 => wheel,
            6 => u < 0.056 && (0.34..0.475).contains(&v),
            7 => u < 0.056 && (0.482..0.615).contains(&v),
            _ => false,
        }
    },
};

/// Dentro de un rectángulo de semiejes `w`×`h` con esquinas de radio `r` (distancias al centro).
fn rounded(dx: f32, dy: f32, w: f32, h: f32, r: f32) -> bool {
    dx <= w && dy <= h && (dx <= w - r || dy <= h - r || (dx - w + r).hypot(dy - h + r) <= r)
}

// shortcut: un solo modelo; cada mouse nuevo añade aquí su foto, puntos y piezas.
const MODELS: [Model; 1] = [X6];

/// Modelo para un VID:PID y si la foto es suya; si no hay, la imagen de referencia genérica (la primera).
pub fn model_for(vid: u16, pid: u16) -> (&'static Model, bool) {
    MODELS.iter().find(|m| m.ids.contains(&(vid, pid))).map_or((&MODELS[0], false), |m| (m, true))
}

/// Nombre comercial de un modelo del catálogo.
pub fn known_name(vid: u16, pid: u16) -> Option<&'static str> {
    MODELS.iter().find(|m| m.ids.contains(&(vid, pid))).map(|m| m.name)
}

/// Lo que el visor muestra del dispositivo elegido.
pub struct Shown {
    pub name: String,
    pub vid: u16,
    pub pid: u16,
    pub tech: String,
    pub connected: bool,
}

/// Punto de interacción: ranura del botón y el texto de su etiqueta.
pub struct Hotspot {
    pub slot: usize,
    pub value: String,
}

pub fn link_of(s: &Status) -> Link {
    if !s.connected { Link::Off } else if s.asleep { Link::Asleep } else { Link::On }
}

struct Loaded {
    model: &'static Model,
    rgba: Vec<u8>,
    size: [usize; 2],
    tex: egui::TextureHandle,
    part: Option<(usize, Option<egui::TextureHandle>)>, // pieza resaltada de la ranura elegida
}

#[derive(Default)]
pub struct DeviceViewer {
    loaded: Option<Loaded>,
}

impl DeviceViewer {
    fn load(&mut self, ctx: &egui::Context, model: &'static Model) -> &mut Loaded {
        if self.loaded.as_ref().is_none_or(|l| !std::ptr::eq(l.model, model)) {
            // El decodificador PNG de los iconos de eframe sirve para cualquier PNG: sin dependencias extra
            let img = eframe::icon_data::from_png_bytes(model.png).expect("imagen del modelo incrustada");
            let size = [img.width as usize, img.height as usize];
            let tex = ctx.load_texture("device_image", ColorImage::from_rgba_unmultiplied(size, &img.rgba), TextureOptions::LINEAR);
            self.loaded = Some(Loaded { model, rgba: img.rgba, size, tex, part: None });
        }
        self.loaded.as_mut().unwrap()
    }

    /// Dibuja el visor en `rect`. Devuelve la ranura del punto de interacción pulsado.
    pub fn show(&mut self, ui: &mut Ui, rect: Rect, dev: &Shown, spots: &[Hotspot], selected: Option<usize>, reduced: bool) -> Option<usize> {
        let ctx = ui.ctx().clone();
        let (model, exact) = model_for(dev.vid, dev.pid);
        let inner = rect.shrink(t::S24);
        let header = Rect::from_min_size(inner.min, vec2(inner.width(), 60.0));
        let footer = Rect::from_min_max(pos2(inner.left(), inner.bottom() - 32.0), inner.max);
        let stage = Rect::from_min_max(pos2(inner.left(), header.bottom() + t::S16), pos2(inner.right(), footer.top() - t::S16));
        self.header(ui, header, dev);
        if stage.width() < 64.0 || stage.height() < 64.0 {
            return None;
        }
        let l = self.load(&ctx, model);

        // Foto centrada, dejando columnas a los lados para las etiquetas
        let [iw, ih] = [l.size[0] as f32, l.size[1] as f32];
        let room = if spots.is_empty() { 0.0 } else { 136.0 };
        let scale = ((stage.width() - 2.0 * room).max(stage.width() * 0.4) / iw).min(stage.height() / ih);
        let img = Rect::from_center_size(stage.center(), vec2(iw * scale, ih * scale));
        let at = |u: f32, v: f32| pos2(img.left() + u * img.width(), img.top() + v * img.height());

        // Pieza elegida: textura con solo sus píxeles; el resto de la foto se atenúa (120 ms)
        let slot = selected.filter(|s| model.spots.iter().any(|p| p.0 == *s));
        if l.part.as_ref().map(|p| p.0) != slot {
            l.part = slot.map(|s| (s, part_texture(&ctx, model, &l.rgba, l.size, s)));
        }
        let k = ctx.animate_bool_with_time(ui.scope_id().with("focus"), slot.is_some(), if reduced { 0.0 } else { 0.12 });
        let base = if dev.connected { 255.0 } else { 150.0 }; // sin conexión: menos contraste
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        ui.painter().image(l.tex.id(), img, uv, Color32::from_gray((base * (1.0 - 0.55 * k)) as u8));
        if let Some((_, Some(tex))) = &l.part {
            ui.painter().image(tex.id(), img, uv, Color32::from_gray(base as u8).gamma_multiply(k));
        }

        // Puntos de interacción, y todas las etiquetas a la vista en dos columnas
        let resp = ui.interact(stage, ui.scope_id().with("device_viewer"), Sense::click());
        let mut pts: Vec<(usize, Option<Pos2>, &Hotspot)> = spots.iter()
            .map(|h| (h.slot, model.spots.iter().find(|s| s.0 == h.slot).map(|&(_, u, v)| at(u, v)), h)).collect();
        // Un botón que no sale en la foto va al pie de la columna derecha, sin línea
        let want = |q: &Option<Pos2>| q.map_or(img.bottom() - LABEL_H / 2.0, |q| q.y);
        pts.sort_by(|a, b| want(&a.1).total_cmp(&want(&b.1)));
        let dot = resp.hover_pos().and_then(|h| {
            pts.iter().filter_map(|(s, q, _)| Some((*s, (*q)?.distance(h)))).filter(|(_, d)| *d < 12.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(s, _)| s)
        });
        if dot.is_some() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let mut hit = dot.filter(|_| resp.clicked());
        let p = ui.painter_at(stage);
        let mut free = [stage.top(); 2]; // primera altura libre de cada columna
        for (s, q, spot) in &pts {
            let left = q.is_some_and(|q| q.x < img.center().x - 4.0);
            let width = (img.left() - stage.left() - t::S12).min(136.0);
            let top = (want(q) - LABEL_H / 2.0).max(free[left as usize]);
            free[left as usize] = top + LABEL_H + t::S4;
            let label = Rect::from_min_size(pos2(if left { img.left() - t::S12 - width } else { img.right() + t::S12 }, top), vec2(width, LABEL_H));
            let r = ui.interact(label, ui.scope_id().with(("label", *s)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            if r.clicked() {
                hit = Some(*s);
            }
            let (on, hot) = (selected == Some(*s), dot == Some(*s) || r.hovered() || r.has_focus());
            let a = ctx.animate_bool_with_time(ui.scope_id().with(("spot", *s)), on, if reduced { 0.0 } else { 0.12 });
            if let Some(q) = q {
                if on || hot {
                    // Línea técnica con codo hasta la etiqueta
                    let (near, far) = if left { (img.left() - 4.0, label.right()) } else { (img.right() + 4.0, label.left()) };
                    let ink = Stroke::new(1.0, if on { TEXT } else { MUTED });
                    let over = Stroke::new(3.0, BG.gamma_multiply(0.5)); // se lee también sobre el mouse blanco
                    let path = [*q, pos2(near, q.y), pos2(far, label.center().y)];
                    p.line_segment([path[0], path[1]], over);
                    p.line_segment([path[0], path[1]], ink);
                    p.line_segment([path[1], path[2]], ink);
                }
                if on {
                    p.circle_stroke(*q, 9.0, Stroke::new(1.0, BG.gamma_multiply(0.6)));
                }
                p.circle(*q, 4.5, if on { BG } else if hot { MUTED } else { TEXT }, Stroke::new(1.5, BG));
            }
            let fill = if on { TEXT.gamma_multiply(a) } else if hot { t::SURFACE } else { BG };
            p.rect_filled(label, 4.0, fill);
            let line = |y: f32, text: &str, font: FontId, ink: Color32| {
                let mut job = egui::text::LayoutJob::simple_singleline(text.into(), font, ink);
                job.wrap = egui::text::TextWrapping::truncate_at_width(width - 2.0 * t::S8);
                let g = p.layout_job(job);
                let x = if left { label.right() - t::S8 - g.size().x } else { label.left() + t::S8 };
                p.galley(pos2(x, label.top() + y - g.size().y / 2.0), g, ink);
            };
            line(12.0, crate::data::slot_name(*s), FontId::proportional(12.0), if on { BG } else { MUTED });
            line(28.0, &spot.value, FontId::new(13.5, if on { t::semibold() } else { egui::FontFamily::Proportional }), if on { BG } else { TEXT });
        }

        // La foto no finge ser el modelo detectado: se dice cuál es y de quién
        let note = if exact { model.reference } else { "Imagen genérica de referencia: no es una foto de este modelo" };
        if !note.is_empty() {
            ui.painter().text(footer.left_top(), egui::Align2::LEFT_TOP, note, FontId::new(11.0, t::mono()), MUTED);
            ui.painter().text(footer.left_bottom(), egui::Align2::LEFT_BOTTOM, model.credit, FontId::new(11.0, t::mono()), MUTED);
        }
        hit
    }

    fn header(&self, ui: &mut Ui, r: Rect, dev: &Shown) {
        ui.scope_builder(UiBuilder::new().max_rect(r), |ui| {
            ui.spacing_mut().item_spacing.y = t::S4;
            ui.heading(&dev.name);
            ui.label(t::tech(&dev.tech));
        });
    }
}

/// Textura con solo los píxeles de la pieza de `slot` (transparente fuera).
fn part_texture(ctx: &egui::Context, model: &Model, rgba: &[u8], [w, h]: [usize; 2], slot: usize) -> Option<egui::TextureHandle> {
    let mut px = rgba.to_vec();
    let mut any = false;
    for y in 0..h {
        for x in 0..w {
            let inside = (model.part)(slot, (x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
            any |= inside;
            if !inside {
                px[(y * w + x) * 4 + 3] = 0;
            }
        }
    }
    any.then(|| ctx.load_texture("device_part", ColorImage::from_rgba_unmultiplied([w, h], &px), TextureOptions::LINEAR))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spots_sit_on_their_parts() {
        let (m, exact) = model_for(0x1D57, 0xFA60);
        assert!(exact);
        for &(slot, u, v) in m.spots {
            assert!((m.part)(slot, u, v), "el punto de la ranura {slot} debe caer sobre su pieza");
        }
        // un VID:PID desconocido recibe la imagen genérica marcada como tal, no un error
        let (g, exact) = model_for(0x046D, 0xC077);
        assert!(std::ptr::eq(g, m) && !exact);
    }

    #[test]
    fn image_decodes() {
        let img = eframe::icon_data::from_png_bytes(X6.png).unwrap();
        assert_eq!((img.width, img.height), (538, 1000));
    }
}
