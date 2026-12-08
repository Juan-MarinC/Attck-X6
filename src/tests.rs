//! Página de Tests con Raw Input: polling real, botones y rueda, doble clic fantasma y DPI real.
use std::collections::VecDeque;
use std::time::{Duration, Instant};

use eframe::egui::{self, pos2, vec2, Align2, CornerRadius, FontId, Sense, Shape, Stroke, Ui};

use crate::app::Shared;
use crate::rawinput::{RawEvent, BUTTONS, HWHEEL, L_DOWN, L_UP, WHEEL};
use crate::theme::{self as t, BORDER, MUTED, TEXT};

const NAMES: [&str; 5] = ["Izquierdo", "Derecho", "Central", "Atrás", "Adelante"];
const CAPS: [&str; 9] = ["Izquierdo", "Derecho", "Central", "Atrás", "Adelante", "Rueda arriba", "Rueda abajo", "Inclinar izq.", "Inclinar der."];

#[derive(Default, Clone, Copy)]
struct Chat {
    clicks: u32,
    sus: u32,
    min: Option<f32>,
}

#[derive(PartialEq, Default)]
enum Dpi {
    #[default]
    Idle,
    Armed,
    Measuring,
}

pub struct TestsPage {
    tab: usize,
    only_x6: bool,
    stamps: VecDeque<Instant>,
    samples: VecDeque<u32>,
    history: VecDeque<u32>,
    last_tick: Instant,
    hz: u32,
    caps: [(u32, bool, Option<Instant>); 9],
    keys: VecDeque<String>,
    chat: [Chat; 5],
    last_down: [Option<Instant>; 5],
    threshold: u32,
    log: VecDeque<String>,
    cm: u32,
    dpi: Dpi,
    sum: (i64, i64),
    results: Vec<f32>,
    dpi_status: String,
}

impl Default for TestsPage {
    fn default() -> Self {
        Self {
            tab: 0, only_x6: true, stamps: VecDeque::new(), samples: VecDeque::new(), history: VecDeque::new(),
            last_tick: Instant::now(), hz: 0, caps: [(0, false, None); 9], keys: VecDeque::new(), chat: [Chat::default(); 5],
            last_down: [None; 5], threshold: 60, log: VecDeque::new(), cm: 10, dpi: Dpi::Idle, sum: (0, 0), results: vec![],
            dpi_status: String::new(),
        }
    }
}

impl TestsPage {
    /// `sel` = mouse elegido en la barra lateral; con el filtro activo se ignoran los demás.
    pub fn on_raw(&mut self, e: &RawEvent, sel: Option<(u16, u16)>) {
        if self.only_x6 && sel.is_some() && e.ids.is_some() && e.ids != sel {
            return;
        }
        if e.dx != 0 || e.dy != 0 {
            self.stamps.push_back(e.t);
        }
        for (i, (down, up)) in BUTTONS.iter().enumerate() {
            if e.flags & down != 0 {
                self.caps[i].0 += 1;
                self.caps[i].1 = true;
                let c = &mut self.chat[i];
                c.clicks += 1;
                if let Some(prev) = self.last_down[i] {
                    let gap = (e.t - prev).as_secs_f32() * 1000.0;
                    c.min = Some(c.min.map_or(gap, |m| m.min(gap)));
                    if gap < self.threshold as f32 {
                        c.sus += 1;
                        self.log.push_front(format!("{}: segundo clic a los {gap:.1} ms", NAMES[i]));
                        self.log.truncate(50);
                    }
                }
                self.last_down[i] = Some(e.t);
            }
            if e.flags & up != 0 {
                self.caps[i].1 = false;
            }
        }
        let flash = |cap: &mut (u32, bool, Option<Instant>)| { cap.0 += 1; cap.2 = Some(Instant::now() + Duration::from_millis(140)); };
        if e.flags & WHEEL != 0 && e.wheel != 0 {
            flash(&mut self.caps[if e.wheel > 0 { 5 } else { 6 }]);
        }
        if e.flags & HWHEEL != 0 && e.wheel != 0 {
            flash(&mut self.caps[if e.wheel > 0 { 8 } else { 7 }]);
        }
        // DPI: suma de cuentas crudas mientras se mantiene el clic izquierdo
        if self.dpi == Dpi::Armed && e.flags & L_DOWN != 0 {
            self.dpi = Dpi::Measuring;
            self.sum = (0, 0);
            self.dpi_status = "Midiendo. Suelta al llegar a la marca.".into();
        } else if self.dpi == Dpi::Measuring {
            self.sum.0 += e.dx as i64;
            self.sum.1 += e.dy as i64;
            if e.flags & L_UP != 0 {
                self.dpi = Dpi::Idle;
                let counts = ((self.sum.0 * self.sum.0 + self.sum.1 * self.sum.1) as f32).sqrt();
                if counts < 50.0 {
                    self.dpi_status = "Movimiento demasiado corto, vuelve a intentarlo.".into();
                } else {
                    self.results.push(counts / (self.cm as f32 / 2.54));
                    if self.results.len() > 5 {
                        self.results.remove(0);
                    }
                    self.dpi_status = format!("{counts:.0} cuentas en {} cm. Repite unas veces para afinar.", self.cm);
                }
            }
        }
    }

    /// Panel: pruebas disponibles, filtro y controles de la prueba elegida.
    pub fn panel(&mut self, ui: &mut Ui) {
        t::head(ui, "Prueba", |_| {});
        ui.spacing_mut().item_spacing.y = 2.0;
        for (i, name) in ["Polling rate", "Botones y rueda", "Doble clic fantasma", "DPI real"].iter().enumerate() {
            if t::select_row(ui, self.tab == i, name, "").clicked() {
                self.tab = i;
            }
        }
        ui.spacing_mut().item_spacing.y = t::S8;
        ui.add_space(t::S16);
        t::toggle(ui, &mut self.only_x6, "Solo el mouse elegido");
        ui.label(t::muted("Ignora los demás mouse conectados al PC.").size(12.0));
        ui.add_space(t::S24);
        t::head(ui, "Cómo se hace", |_| {});
        match self.tab {
            0 => {
                ui.label(t::muted("Mueve el mouse en círculos rápidos. Se cuenta cada informe que envía el sensor."));
                if t::action(ui, '\u{E72C}', "Reiniciar").clicked() {
                    self.samples.clear();
                    self.history.clear();
                }
            }
            1 => {
                ui.label(t::muted("Pulsa cada botón y gira la rueda. Si remapeaste un botón a una tecla o macro, aparece como tecla recibida."));
                if t::action(ui, '\u{E72C}', "Reiniciar contadores").clicked() {
                    self.caps = [(0, false, None); 9];
                    self.keys.clear();
                }
            }
            2 => {
                ui.label(t::muted("Haz clics normales, de uno en uno. Un switch gastado a veces envía dos clics muy seguidos: se marcan los que llegan antes del umbral."));
                ui.horizontal(|ui| {
                    ui.label("Umbral");
                    ui.add(egui::DragValue::new(&mut self.threshold).range(10..=200).suffix(" ms"));
                });
                if t::action(ui, '\u{E72C}', "Reiniciar").clicked() {
                    self.chat = [Chat::default(); 5];
                    self.last_down = [None; 5];
                    self.log.clear();
                }
            }
            _ => {
                ui.label(t::muted("Coloca el mouse junto a una regla. Pulsa Medir, mantén el clic izquierdo, desliza en línea recta la distancia indicada y suelta. Usa cuentas crudas, sin aceleración."));
                ui.horizontal(|ui| {
                    ui.label("Distancia");
                    ui.add(egui::DragValue::new(&mut self.cm).range(2..=60).suffix(" cm"));
                });
                if t::primary(ui, "Medir", self.dpi == Dpi::Idle).clicked() {
                    self.dpi = Dpi::Armed;
                    self.dpi_status = "Listo: mantén el clic izquierdo y desliza.".into();
                }
            }
        }
    }

    /// Centro: lectura de la prueba elegida.
    pub fn center(&mut self, ui: &mut Ui, rect: egui::Rect, sh: &mut Shared) {
        ui.ctx().request_repaint_after(Duration::from_millis(50)); // refresco continuo mientras se mide
        self.tick();
        ui.scope_builder(egui::UiBuilder::new().max_rect(rect.shrink(t::S24)), |ui| match self.tab {
            0 => self.polling(ui),
            1 => self.buttons(ui),
            2 => self.chatter(ui),
            _ => self.dpi(ui, sh),
        });
    }

    fn tick(&mut self) {
        let now = Instant::now();
        if now - self.last_tick < Duration::from_millis(100) {
            return;
        }
        self.last_tick = now;
        let window = Duration::from_millis(500);
        while self.stamps.front().is_some_and(|&s| now - s > window) {
            self.stamps.pop_front();
        }
        let moving = self.stamps.back().is_some_and(|&s| now - s < Duration::from_millis(120))
            && self.stamps.front().is_some_and(|&s| now - s > window.mul_f32(0.8));
        self.hz = if moving { (self.stamps.len() as f32 / 0.5).round() as u32 } else { 0 };
        self.history.push_back(self.hz);
        if self.history.len() > 120 {
            self.history.pop_front();
        }
        if self.hz > 0 {
            self.samples.push_back(self.hz);
            if self.samples.len() > 300 {
                self.samples.pop_front();
            }
        }
    }

    fn heading(ui: &mut Ui, title: &str, tech: String) {
        ui.heading(title);
        ui.add_space(t::S4);
        ui.label(t::tech(tech));
        ui.add_space(t::S24);
    }

    fn polling(&mut self, ui: &mut Ui) {
        let avg = if self.samples.is_empty() { "—".into() } else { format!("{} Hz", self.samples.iter().sum::<u32>() / self.samples.len() as u32) };
        let max = self.samples.iter().max().map_or("—".into(), |m| format!("{m} Hz"));
        Self::heading(ui, "Polling rate real", format!("promedio {avg}   máximo {max}"));
        if self.hz > 0 {
            t::big_value(ui, self.hz.to_string(), "Hz");
        } else {
            t::big_value(ui, "—", "esperando movimiento");
        }
        ui.add_space(t::S16);
        // Escala lineal con las frecuencias que admite el X6
        let (scale, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
        let p = ui.painter();
        let x_at = |hz: f32| scale.left() + 6.0 + (scale.width() - 12.0) * (hz / 1100.0).min(1.0);
        let y = scale.top() + 12.0;
        p.line_segment([pos2(x_at(0.0), y), pos2(x_at(1100.0), y)], Stroke::new(2.0, BORDER));
        for hz in [125.0, 250.0, 500.0, 1000.0] {
            p.line_segment([pos2(x_at(hz), y + 6.0), pos2(x_at(hz), y + 10.0)], Stroke::new(1.0, BORDER));
            p.text(pos2(x_at(hz), y + 22.0), Align2::CENTER_CENTER, format!("{hz}"), FontId::new(11.0, t::mono()), MUTED);
        }
        if self.hz > 0 {
            p.line_segment([pos2(x_at(0.0), y), pos2(x_at(self.hz as f32), y)], Stroke::new(2.0, TEXT));
            p.rect_filled(egui::Rect::from_center_size(pos2(x_at(self.hz as f32), y), vec2(4.0, 18.0)), 1.0, TEXT);
        }
        ui.add_space(t::S24);
        ui.label(t::tech("últimos 12 s"));
        ui.add_space(t::S8);
        let (g, _) = ui.allocate_exact_size(vec2(ui.available_width(), (ui.available_height() - 8.0).clamp(120.0, 320.0)), Sense::hover());
        let p = ui.painter();
        for f in [0.0, 0.5, 1.0] {
            let y = g.top() + g.height() * f;
            p.line_segment([pos2(g.left(), y), pos2(g.right(), y)], Stroke::new(1.0, BORDER));
        }
        let top = self.history.iter().copied().max().unwrap_or(0).max(1100) as f32;
        let step = g.width() / 119.0;
        let x0 = g.right() - step * (self.history.len().max(1) - 1) as f32;
        let pts: Vec<_> = self.history.iter().enumerate()
            .map(|(i, &v)| pos2(x0 + i as f32 * step, g.bottom() - (g.height() - 4.0) * v as f32 / top)).collect();
        if pts.len() > 1 {
            p.add(Shape::line(pts, Stroke::new(1.5, TEXT)));
        }
    }

    fn buttons(&mut self, ui: &mut Ui) {
        let keys: Vec<String> = ui.input(|i| i.events.iter().filter_map(|e| match e {
            egui::Event::Key { key, pressed: true, repeat: false, .. } => Some(key.name().to_string()),
            _ => None,
        }).collect());
        self.keys.extend(keys);
        while self.keys.len() > 12 {
            self.keys.pop_front();
        }
        let total: u32 = self.caps.iter().map(|c| c.0).sum();
        Self::heading(ui, "Botones y rueda", format!("{total} eventos"));
        let now = Instant::now();
        let w = (ui.available_width() - 4.0 * t::S8) / 5.0;
        for row in CAPS.chunks(5).enumerate() {
            ui.horizontal(|ui| {
                for (j, name) in row.1.iter().enumerate() {
                    let i = row.0 * 5 + j;
                    let (count, held, until) = self.caps[i];
                    let lit = held || until.is_some_and(|u| now < u);
                    let (r, _) = ui.allocate_exact_size(vec2(w, 72.0), Sense::hover());
                    let p = ui.painter();
                    // Pulsado = relleno blanco (estado por contraste)
                    p.rect(r, CornerRadius::same(4), if lit { TEXT } else { t::BG }, Stroke::new(1.0, if lit { TEXT } else { BORDER }), egui::StrokeKind::Inside);
                    let fg = if lit { t::ON_ACCENT } else { TEXT };
                    p.text(r.left_top() + vec2(12.0, 12.0), Align2::LEFT_TOP, *name, FontId::proportional(12.5), if lit { fg } else { MUTED });
                    p.text(r.left_bottom() + vec2(12.0, -12.0), Align2::LEFT_BOTTOM, count.to_string(), FontId::new(20.0, t::mono_medium()), fg);
                }
            });
        }
        ui.add_space(t::S16);
        let recv = if self.keys.is_empty() { "—".to_string() } else { self.keys.iter().cloned().collect::<Vec<_>>().join("  ") };
        t::kv(ui, "Teclas recibidas", t::value(recv, 13.0));
    }

    fn chatter(&mut self, ui: &mut Ui) {
        let sus: u32 = self.chat.iter().map(|c| c.sus).sum();
        Self::heading(ui, "Doble clic fantasma", format!("umbral {} ms   {sus} sospechosos", self.threshold));
        egui::Grid::new("chat").num_columns(4).min_col_width(120.0).spacing(vec2(t::S24, t::S12)).show(ui, |ui| {
            for h in ["Botón", "Clics", "Sospechosos", "Intervalo mínimo"] {
                ui.label(t::tech(h));
            }
            ui.end_row();
            for (i, c) in self.chat.iter().enumerate() {
                ui.label(NAMES[i]);
                ui.label(t::value(c.clicks.to_string(), 13.0));
                // Sospechosos: se marcan con peso y un icono, no con color
                if c.sus > 0 {
                    ui.horizontal(|ui| {
                        ui.label(t::icon('\u{E7BA}', 12.0));
                        ui.label(t::value(c.sus.to_string(), 13.0));
                    });
                } else {
                    ui.label(t::value("0", 13.0).color(MUTED));
                }
                ui.label(t::value(c.min.map_or("—".into(), |m| format!("{m:.1} ms")), 13.0));
                ui.end_row();
            }
        });
        ui.add_space(t::S24);
        ui.label(t::tech("Registro"));
        ui.add_space(t::S4);
        egui::ScrollArea::vertical().max_height(ui.available_height()).show(ui, |ui| {
            if self.log.is_empty() {
                ui.label(t::muted("Sin clics sospechosos."));
            }
            for line in &self.log {
                ui.label(t::tech(line.clone()));
            }
        });
    }

    fn dpi(&mut self, ui: &mut Ui, sh: &Shared) {
        let p = &sh.profile;
        let conf = p.dpi[p.active.clamp(1, p.dpi.len()) - 1];
        Self::heading(ui, "DPI real del sensor", format!("configurado {conf} DPI   distancia {} cm", self.cm));
        t::big_value(ui, self.results.last().map_or("—".into(), |d| format!("{d:.0}")), "DPI medido");
        ui.label(t::muted(&self.dpi_status));
        ui.add_space(t::S16);
        t::rule(ui);
        ui.add_space(t::S8);
        if let Some(d) = self.results.last() {
            t::kv(ui, "Desviación", t::value(format!("{:+.1} %", (d - conf as f32) / conf as f32 * 100.0), 13.0));
            t::kv(ui, &format!("Media de {}", self.results.len()), t::value(format!("{:.0} DPI", self.results.iter().sum::<f32>() / self.results.len() as f32), 13.0));
        } else {
            ui.label(t::muted("Repite la medida unas veces para afinar el resultado."));
        }
    }
}
