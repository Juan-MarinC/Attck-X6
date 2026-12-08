//! Ventana principal en tres zonas: barra lateral, Device Viewer central y panel contextual.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::Instant;

use eframe::egui::{self, pos2, vec2, Align2, CornerRadius, FontId, Frame, Margin, Rect, RichText, Sense, Stroke, Ui, UiBuilder};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use crate::buttons::ButtonsPage;
use crate::data::{Applied, Profile, Settings};
use crate::device::{self, Command, Job, Status, UiEvent};
use crate::macros::MacrosPage;
use crate::mice::Mouse;
use crate::overview;
use crate::perf::PerfPage;
use crate::profiles::ProfilesPage;
use crate::rawinput::{self, RawEvent};
use crate::settings::SettingsPage;
use crate::soft::{self, Act};
use crate::tests::TestsPage;
use crate::theme::{self as t, BG, BG2, BORDER, MUTED, SURFACE, TEXT};
use crate::viewer::{link_of, DeviceViewer, Hotspot, Shown};

/// Lo que comparten todas las páginas.
pub struct Shared {
    pub profile: Profile,
    pub settings: Settings,
    pub status: Status,
    pub mice: Vec<Mouse>,
    pick: Option<(u16, u16)>, // mouse elegido por el usuario (VID, PID)
    reduced_os: bool,
    cmd: Sender<Command>,
    /// Envío en curso: nombre, respuesta y copia de lo enviado.
    pending: Option<(&'static str, Receiver<&'static str>, Profile)>,
    pub applied: Applied,
    toast: Option<(String, bool, Instant)>,
}

impl Shared {
    pub fn toast(&mut self, text: impl Into<String>) {
        self.toast = Some((text.into(), false, Instant::now()));
    }

    pub fn fail(&mut self, text: impl Into<String>) {
        self.toast = Some((text.into(), true, Instant::now()));
    }

    pub fn busy(&self) -> bool {
        self.pending.is_some() || self.status.busy
    }

    pub fn can_apply(&self) -> bool {
        self.status.connected && !self.busy()
    }

    /// Movimiento reducido: preferencia de Windows o de la aplicación.
    pub fn reduced(&self) -> bool {
        self.reduced_os || !self.settings.animations
    }

    /// Envía trabajos al hilo del mouse; el resultado llega como aviso.
    pub fn submit(&mut self, what: &'static str, jobs: Vec<Job>) {
        if !self.status.connected {
            return self.fail("El mouse no está conectado.");
        }
        let (reply, rx) = mpsc::channel();
        if self.cmd.send(Command { jobs, reply }).is_ok() {
            self.pending = Some((what, rx, self.profile.clone()));
        }
    }

    pub fn save(&mut self) {
        // con el nivel y el polling que cambió el propio mouse
        if let Err(e) = self.profile.save().and_then(|_| self.applied.save()) {
            self.fail(format!("No se pudo guardar el perfil: {e}"));
        }
    }

    /// Botón de aplicar con los cambios sin enviar. Devuelve true al pulsarlo.
    pub fn apply_button(&self, ui: &mut Ui, text: &str, pending: Option<usize>) -> bool {
        let text = if self.busy() { "Aplicando" } else if !self.status.connected { "Mouse sin conexión" }
                   else if pending == Some(0) { "Sin cambios" } else { text };
        t::apply(ui, text, pending, self.can_apply()).clicked()
    }

    /// El mouse aceptó un envío: pasa a ser la referencia de «sin cambios».
    fn accepted(&mut self, what: &str, sent: Profile) {
        if what != "Botones" {
            self.applied.perf = Some(sent.clone());
        }
        if what != "Rendimiento" {
            self.applied.buttons = Some(sent);
        }
        if let Err(e) = self.applied.save() {
            self.fail(format!("No se pudo guardar el estado del mouse: {e}"));
        }
    }

    /// Mouse elegido: el que escogió el usuario si sigue conectado; si no, el primero (el X6 va delante).
    pub fn device(&self) -> Option<&Mouse> {
        self.pick.and_then(|k| self.mice.iter().find(|m| (m.vid, m.pid) == k)).or_else(|| self.mice.first())
    }

    /// Se configura en la memoria del mouse (protocolo conocido). Sin mouse detectado, se muestra el X6.
    pub fn hw(&self) -> bool {
        self.device().is_none_or(Mouse::hardware)
    }

    /// Ranuras que la capa de software está reasignando ahora.
    pub fn soft_count(&self) -> usize {
        soft::resolve(&self.profile).len()
    }

    fn shown(&self) -> Shown {
        match self.device().filter(|m| !m.hardware()) {
            Some(m) => Shown { name: m.name.clone(), vid: m.vid, pid: m.pid, connected: true,
                               tech: format!("{:04X}:{:04X}   {}   capa de software", m.vid, m.pid, m.vendor) },
            None => {
                let s = &self.status;
                let (vid, pid) = if s.connected { (s.vid, s.pid) } else { (crate::protocol::VID, crate::protocol::PID_WIRELESS) };
                let tech = if s.connected { format!("{vid:04X}:{pid:04X}   {}", s.link) } else { "Sin conexión".into() };
                Shown { name: "Attack Shark X6".into(), vid, pid, tech, connected: s.connected }
            }
        }
    }
}

/// Windows con "Efectos de animación" desactivado = movimiento reducido.
fn reduced_motion() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION};
    let mut on: i32 = 1;
    unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &mut on as *mut i32 as _, 0) };
    on == 0
}

#[derive(PartialEq, Clone, Copy)]
enum Page {
    Overview,
    Buttons,
    Perf,
    Macros,
    Profiles,
    Settings,
    Tests,
}

const NAV: [(Page, char, &str, &str); 7] = [
    (Page::Overview, '\u{E80F}', "Resumen", "overview"),
    (Page::Buttons, '\u{E962}', "Botones", "buttons"),
    (Page::Perf, '\u{EC4A}', "Rendimiento", "perf"),
    (Page::Macros, '\u{E765}', "Macros", "macros"),
    (Page::Profiles, '\u{E77B}', "Perfiles", "profiles"),
    (Page::Settings, '\u{E713}', "Ajustes", "settings"),
    (Page::Tests, '\u{E9D9}', "Diagnóstico", "tests"),
];

pub struct X6App {
    sh: Shared,
    page: Page,
    since: Instant,
    viewer: DeviceViewer,
    devices_open: bool,
    start_hidden: bool,
    engine: soft::Engine,
    table: Vec<(usize, Act)>,
    perf: PerfPage,
    buttons: ButtonsPage,
    macros: MacrosPage,
    profiles: ProfilesPage,
    settings: SettingsPage,
    tests: TestsPage,
    ui_rx: Receiver<UiEvent>,
    raw_rx: Receiver<RawEvent>,
    raw_on: Arc<AtomicBool>,
}

impl X6App {
    pub fn new(cc: &eframe::CreationContext) -> Self {
        t::setup(&cc.egui_ctx);
        let (ui_tx, ui_rx) = mpsc::channel();
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let ctx = cc.egui_ctx.clone();
        std::thread::spawn(move || device::run(ui_tx, ctx, cmd_rx));
        let (raw_tx, raw_rx) = mpsc::channel();
        let raw_on = Arc::new(AtomicBool::new(false));
        rawinput::spawn(raw_tx, cc.egui_ctx.clone(), raw_on.clone());
        // X6_PICK=VVVV:PPPP elige ese mouse al abrir (capturas y pruebas)
        let pick = std::env::var("X6_PICK").ok().and_then(|v| crate::rawinput::ids_in(&format!("VID_{}&PID_{}", &v.get(..4)?, &v.get(5..9)?)));
        let sh = Shared { profile: Profile::load(), settings: Settings::load(), status: Status::default(), mice: vec![], pick,
                          reduced_os: reduced_motion(), cmd: cmd_tx, pending: None, applied: Applied::load(), toast: None };
        if let Ok(RawWindowHandle::Win32(h)) = cc.window_handle().map(|h| h.as_raw()) {
            crate::tray::spawn(h.hwnd.get(), cc.egui_ctx.clone());
        }
        // la capa de software arranca ya: con --tray puede no pintarse ningún cuadro hasta abrir la ventana
        let table = soft::resolve(&sh.profile);
        let mut engine = soft::Engine::default();
        engine.set(table.clone());
        // X6_PAGE=<nombre> abre esa página (capturas y pruebas)
        let page = std::env::var("X6_PAGE").ok().and_then(|p| NAV.iter().find(|n| n.3 == p).map(|n| n.0)).unwrap_or(Page::Overview);
        Self {
            viewer: DeviceViewer::default(),
            sh,
            page,
            since: Instant::now(),
            devices_open: std::env::var("X6_DEVICES").is_ok(), // lista desplegada al abrir (capturas)
            start_hidden: std::env::args().any(|a| a == "--tray"),
            engine,
            table,
            perf: PerfPage::default(),
            buttons: ButtonsPage::default(),
            macros: MacrosPage::default(),
            profiles: ProfilesPage::default(),
            settings: SettingsPage::default(),
            tests: TestsPage::default(),
            ui_rx,
            raw_rx,
            raw_on,
        }
    }

    fn poll_threads(&mut self, ctx: &egui::Context) {
        while let Ok(ev) = self.ui_rx.try_recv() {
            match ev {
                UiEvent::Status(s) => self.sh.status = s,
                UiEvent::Mice(list) => self.sh.mice = list,
                UiEvent::DpiStage(stage) if (1..=self.sh.profile.dpi.len()).contains(&(stage as usize)) => {
                    self.sh.profile.active = stage as usize; // cambio con el botón DPI del mouse
                    if let Some(o) = &mut self.sh.applied.perf {
                        o.active = stage as usize;
                    }
                }
                UiEvent::Polling(hz) => {
                    self.sh.profile.polling = hz;
                    if let Some(o) = &mut self.sh.applied.perf {
                        o.polling = hz;
                    }
                }
                UiEvent::DpiStage(_) => {}
            }
        }
        if let Some(r) = self.sh.pending.as_ref().and_then(|(_, rx, _)| rx.try_recv().ok()) {
            if let Some((what, _, sent)) = self.sh.pending.take() {
                match r {
                    "ok" => self.sh.toast(format!("{what}: aplicado y confirmado por el mouse.")),
                    "sent" => self.sh.toast(format!("{what}: enviado al mouse.")),
                    _ => self.sh.fail(format!("{what}: el mouse no respondió.")),
                }
                if matches!(r, "ok" | "sent") {
                    self.sh.accepted(what, sent);
                }
            }
        }
        // Raw Input solo en Diagnóstico y con la ventana enfocada
        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
        self.raw_on.store(self.page == Page::Tests && focused, Ordering::Relaxed);
        let sel = self.sh.device().map(|m| (m.vid, m.pid));
        while let Ok(e) = self.raw_rx.try_recv() {
            if self.page == Page::Tests {
                self.tests.on_raw(&e, sel);
            }
        }
        // Capa de software: el gancho global recibe la tabla solo cuando cambia
        let table = soft::resolve(&self.sh.profile);
        if table != self.table {
            self.engine.set(table.clone());
            self.table = table;
        }
    }

    fn sidebar(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.label(RichText::new("X6 Control").font(FontId::new(17.0, t::semibold())));
        ui.add_space(t::S4);
        ui.label(t::tech(format!("versión {}", env!("CARGO_PKG_VERSION"))));
        ui.add_space(t::S32);
        ui.label(t::tech("Dispositivo"));
        ui.add_space(t::S8);
        self.device_selector(ui);
        ui.add_space(t::S32);
        for (page, glyph, label, _) in NAV {
            if nav_item(ui, glyph, label, self.page == page).clicked() && self.page != page {
                if self.page == Page::Macros {
                    self.macros.stop();
                }
                self.page = page;
                self.since = Instant::now();
            }
            ui.add_space(t::S4);
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            ui.label(t::tech(format!("Perfil  {}", self.sh.profile.name)));
        });
    }

    /// Selector del dispositivo con su estado; se despliega con todos los mouse detectados.
    fn device_selector(&mut self, ui: &mut Ui) {
        let s = &self.sh.status;
        let (link, state) = if self.sh.hw() {
            let link = link_of(s);
            (link, match link {
                t::Link::On if s.charging => "Conectado, cargando".to_string(),
                t::Link::On => s.battery.map_or("Conectado".into(), |b| format!("Conectado   {b} %")),
                t::Link::Asleep => "Dormido".into(),
                t::Link::Off => "Sin conexión".into(),
            })
        } else {
            (t::Link::On, "Capa de software".into())
        };
        let name = short(&self.sh.shown().name, 20);
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::click());
        let p = ui.painter();
        p.rect(rect, CornerRadius::same(4), if resp.hovered() { SURFACE } else { BG2 }, Stroke::new(1.0, if resp.has_focus() { TEXT } else { BORDER }), egui::StrokeKind::Inside);
        t::status_mark(p, pos2(rect.left() + 16.0, rect.top() + 18.0), link);
        p.text(pos2(rect.left() + 30.0, rect.top() + 18.0), Align2::LEFT_CENTER, name, FontId::proportional(13.5), TEXT);
        p.text(pos2(rect.left() + 30.0, rect.top() + 36.0), Align2::LEFT_CENTER, &state, FontId::new(11.0, t::mono()), MUTED);
        let chevron = if self.devices_open { '\u{E70E}' } else { '\u{E70D}' };
        p.text(pos2(rect.right() - 16.0, rect.center().y), Align2::CENTER_CENTER, chevron, FontId::new(10.0, t::icons()), MUTED);
        if resp.clicked() {
            self.devices_open = !self.devices_open;
        }
        let open = ui.ctx().animate_bool_with_time(ui.scope_id().with("devices"), self.devices_open, if self.sh.reduced() { 0.0 } else { 0.18 });
        if open > 0.0 {
            ui.add_space(t::S8 * open);
            let current = self.sh.device().map(|m| (m.vid, m.pid));
            let mut picked = None;
            ui.scope(|ui| {
                ui.set_opacity(open);
                ui.spacing_mut().item_spacing.y = 2.0;
                for m in &self.sh.mice {
                    let r = t::select_row(ui, current == Some((m.vid, m.pid)), &short(&m.name, 16), if m.hardware() { "memoria" } else { "software" });
                    if r.on_hover_text(format!("{}  {:04X}:{:04X}", m.vendor, m.vid, m.pid)).clicked() {
                        picked = Some((m.vid, m.pid));
                    }
                }
                if self.sh.mice.is_empty() {
                    ui.label(t::muted("Ningún mouse detectado.").size(12.0));
                }
            });
            if let Some(k) = picked {
                self.sh.pick = Some(k);
                self.devices_open = false;
            }
        }
    }

    fn toast(&mut self, ctx: &egui::Context) {
        let Some((text, error, since)) = &self.sh.toast else { return };
        if since.elapsed().as_secs_f32() > 4.5 {
            self.sh.toast = None;
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(250));
        let glyph = if *error { '\u{E783}' } else { '\u{E73E}' }; // error / hecho: icono, no color
        egui::Area::new(egui::Id::unique("toast")).anchor(Align2::CENTER_BOTTOM, vec2(0.0, -24.0)).show(ctx, |ui| {
            Frame::NONE.fill(BG2).stroke(Stroke::new(1.0, if *error { TEXT } else { BORDER })).corner_radius(CornerRadius::same(4))
                .inner_margin(Margin::symmetric(16, 10)).show(ui, |ui| {
                    ui.set_max_width(480.0);
                    ui.horizontal(|ui| {
                        ui.label(t::icon(glyph, 14.0));
                        ui.label(text.as_str());
                    });
                });
        });
    }

    fn title(&self) -> (&'static str, &'static str) {
        match self.page {
            Page::Overview => ("Resumen", "Estado del dispositivo y configuración activa"),
            Page::Buttons => ("Botones", "Elige un botón sobre la foto y después su acción"),
            Page::Perf => ("Rendimiento", "Sensibilidad, frecuencia de envío y sensor"),
            Page::Macros => ("Macros", "Secuencias de teclas y clics con sus retardos"),
            Page::Profiles => ("Perfiles", "Configuraciones guardadas en este PC"),
            Page::Settings => ("Ajustes", "Preferencias de la aplicación"),
            Page::Tests => ("Diagnóstico", "Datos crudos de Windows (Raw Input)"),
        }
    }

    /// Panel contextual: título, controles de la sección y acciones fijas al pie.
    fn panel(&mut self, ui: &mut Ui) {
        let full = ui.max_rect();
        // Rendimiento solo tiene acciones con un protocolo conocido
        let has_actions = matches!(self.page, Page::Buttons | Page::Profiles) || (self.page == Page::Perf && self.sh.hw());
        let foot_h = if has_actions { 68.0 } else { 0.0 };
        let body = Rect::from_min_max(full.min, pos2(full.right(), full.bottom() - foot_h));
        ui.scope_builder(UiBuilder::new().max_rect(body), |ui| {
            // Transición entre módulos: el contenido aparece en 200 ms
            let k = self.since.elapsed().as_secs_f32() / 0.2;
            if k < 1.0 && !self.sh.reduced() {
                ui.set_opacity(1.0 - (1.0 - k).powi(3));
                ui.ctx().request_repaint();
            }
            let (title, sub) = self.title();
            ui.spacing_mut().item_spacing.y = t::S4;
            ui.heading(title);
            ui.label(t::muted(sub));
            ui.spacing_mut().item_spacing.y = t::S8;
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                ui.add_space(t::S16);
                ui.set_width(ui.available_width() - t::S8);
                let sh = &mut self.sh;
                match self.page {
                    Page::Overview => overview::panel(ui, sh),
                    Page::Buttons => self.buttons.panel(ui, sh),
                    Page::Perf => self.perf.panel(ui, sh),
                    Page::Macros => self.macros.panel(ui, sh),
                    Page::Profiles => self.profiles.panel(ui, sh),
                    Page::Settings => self.settings.panel(ui, sh),
                    Page::Tests => self.tests.panel(ui),
                }
            });
        });
        if has_actions {
            let foot = Rect::from_min_max(pos2(full.left(), full.bottom() - foot_h), full.max - vec2(t::S8, 0.0)); // alineado con el contenido
            ui.painter().hline(foot.x_range(), foot.top(), Stroke::new(1.0, BORDER));
            ui.scope_builder(UiBuilder::new().max_rect(foot.shrink2(vec2(0.0, 16.0))).layout(egui::Layout::right_to_left(egui::Align::Center)), |ui| {
                let sh = &mut self.sh;
                match self.page {
                    Page::Buttons => self.buttons.actions(ui, sh),
                    Page::Perf => self.perf.actions(ui, sh),
                    Page::Profiles => self.profiles.actions(ui, sh),
                    _ => {}
                }
            });
        }
    }

    fn center(&mut self, ui: &mut Ui) {
        let rect = ui.max_rect();
        let sh = &mut self.sh;
        match self.page {
            Page::Macros => self.macros.center(ui, rect, sh),
            Page::Tests => self.tests.center(ui, rect, sh),
            page => {
                let (spots, selected): (Vec<Hotspot>, Option<usize>) = if page == Page::Buttons {
                    (self.buttons.hotspots(sh), Some(self.buttons.selected()))
                } else {
                    (vec![], None)
                };
                if let Some(slot) = self.viewer.show(ui, rect, &sh.shown(), &spots, selected, sh.reduced()) {
                    self.buttons.select(slot);
                }
            }
        }
    }
}

/// Recorta un nombre largo con «…».
fn short(text: &str, max: usize) -> String {
    if text.chars().count() > max { text.chars().take(max - 1).collect::<String>() + "…" } else { text.into() }
}

/// Entrada de navegación: activa = línea blanca vertical, superficie sutil y texto de alto contraste.
fn nav_item(ui: &mut Ui, glyph: char, label: &str, on: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::click());
    let p = ui.painter();
    if on {
        p.rect_filled(rect, CornerRadius::same(4), SURFACE);
        p.rect_filled(Rect::from_min_size(rect.left_top(), vec2(2.0, rect.height())), CornerRadius::ZERO, TEXT);
    } else if resp.hovered() {
        p.rect_filled(rect, CornerRadius::same(4), BG2);
    }
    let color = if on || resp.hovered() { TEXT } else { MUTED };
    p.text(rect.left_center() + vec2(16.0, 0.0), Align2::LEFT_CENTER, glyph, FontId::new(16.0, t::icons()), color);
    let font = FontId::new(13.5, if on { t::semibold() } else { egui::FontFamily::Proportional });
    p.text(rect.left_center() + vec2(44.0, 0.0), Align2::LEFT_CENTER, label, font, color);
    if resp.has_focus() {
        p.rect_stroke(rect, CornerRadius::same(4), Stroke::new(1.0, MUTED), egui::StrokeKind::Inside);
    }
    resp
}

impl eframe::App for X6App {
    /// Corre también con la ventana oculta (ui() no).
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Cerrar con la bandeja activa oculta la ventana; «Salir» en la bandeja cierra de verdad
        let close = ctx.input(|i| i.viewport().close_requested()) && self.sh.settings.tray && !crate::tray::QUIT.load(Ordering::Relaxed);
        if close {
            self.sh.save();
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        // eframe muestra la ventana en el primer cuadro aunque se pida oculta: con --tray se oculta enseguida
        if close || std::mem::take(&mut self.start_hidden) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }
        if crate::tray::SHOWN.swap(false, Ordering::Relaxed) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true)); // winit no vio el ShowWindow de la bandeja
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll_threads(&ctx);

        let main_w = ui.available_width() - 232.0;
        let panel_w = (main_w * 0.42).clamp(360.0, 680.0); // el visor queda entre el 45 y el 60 % del área principal
        egui::Panel::left("nav")
            .exact_size(232.0)
            .resizable(false)
            .frame(Frame::NONE.fill(BG).inner_margin(Margin::symmetric(16, 24)))
            .show(ui, |ui| self.sidebar(ui));
        egui::Panel::right("context")
            .exact_size(panel_w)
            .resizable(false)
            .frame(Frame::NONE.fill(BG).inner_margin(Margin::symmetric(24, 24)))
            .show(ui, |ui| self.panel(ui));
        egui::CentralPanel::no_frame().frame(Frame::NONE.fill(BG)).show(ui, |ui| self.center(ui));
        self.toast(&ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.sh.save();
        crate::tray::remove();
    }
}
