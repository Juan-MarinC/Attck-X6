// Sin consola en release
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod buttons;
mod data;
mod device;
mod macros;
mod mice;
mod overview;
mod perf;
mod profiles;
mod protocol;
mod rawinput;
mod settings;
mod soft;
mod tests;
mod theme;
mod tray;
mod viewer;

fn main() -> eframe::Result {
    // --tray: arranque con Windows, oculto en la bandeja
    let hidden = std::env::args().any(|a| a == "--tray");
    if !tray::single_instance(!hidden) {
        return Ok(()); // ya abierto: se mostró esa ventana
    }
    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title("X6 Control")
        .with_inner_size([1280.0, 820.0])
        .with_min_inner_size([980.0, 640.0]);
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../assets/x6.png")) {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions { viewport, centered: true, ..Default::default() };
    eframe::run_native("X6 Control", options, Box::new(|cc| Ok(Box::new(app::X6App::new(cc)))))
}
