#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(target_arch = "wasm32"))]
use grove::app::GroveApp;

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    // The command line and the MCP server run with no window.
    if let Some(code) = grove::agent::run_if_requested() {
        std::process::exit(code);
    }
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        // No dithering: the 1-LSB noise smeared small UI text.
        dithering: false,
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1440.0, 880.0])
            .with_min_inner_size([1000.0, 620.0])
            .with_title(concat!("Grove ", env!("CARGO_PKG_VERSION"))),
        ..Default::default()
    };

    eframe::run_native(
        concat!("Grove ", env!("CARGO_PKG_VERSION")),
        options,
        Box::new(|cc| {
            GroveApp::new(cc)
                .map(|app| Box::new(app) as Box<dyn eframe::App>)
                .map_err(|error| -> Box<dyn std::error::Error + Send + Sync> { error.into() })
        }),
    )
}

// Required by Rust, but the browser entry point is `grove_start` below.
#[cfg(target_arch = "wasm32")]
fn main() {}

// wasm-bindgen calls this when the page loads `grove.js`. It mounts the Grove
// app on the `#grove-canvas` element.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(start, js_name = "grove_start")]
pub fn grove_start() -> Result<(), wasm_bindgen::JsValue> {
    grove::web::run()
}
