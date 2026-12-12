#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use grove::app::GroveApp;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1440.0, 880.0])
            .with_min_inner_size([1000.0, 620.0])
            .with_title("Grove"),
        ..Default::default()
    };

    eframe::run_native(
        "Grove",
        options,
        Box::new(|cc| {
            GroveApp::new(cc)
                .map(|app| Box::new(app) as Box<dyn eframe::App>)
                .map_err(|error| -> Box<dyn std::error::Error + Send + Sync> { error.into() })
        }),
    )
}
