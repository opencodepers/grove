//! The interface must run without a window, and the offscreen renderer must
//! produce a real image for each theme.

use eframe::egui;
use grove::app::{AppState, UiOptions};
use grove::gpu;
use grove::renderer::DisplayMode;
use grove::theme::{self, Theme, ThemeMode};
use grove::tree::model::Materials;
use grove::ui;
use grove::ui_render::{self, RenderOptions};

// One device at a time. Several headless wgpu devices in parallel threads crash
// the D3D12 and Vulkan drivers on Windows, so these tests take turns.
static GPU: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn gpu_guard() -> std::sync::MutexGuard<'static, ()> {
    GPU.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[test]
fn ui_build_runs_headless() {
    let _gpu = gpu_guard();
    let Ok(render_state) = gpu::headless_render_state() else {
        return;
    };
    let ctx = egui::Context::default();
    let theme = Theme::for_mode(ThemeMode::Light);
    theme::install_fonts(&ctx);
    theme::apply(&ctx, &theme);
    let mut state = AppState::new(render_state, UiOptions::showcase()).expect("app state");
    let raw_input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(640.0, 480.0),
        )),
        ..Default::default()
    };
    let mut output = ctx.run_pass(raw_input, |ctx| ctx.root_ui(|ui| ui::build(ui, &mut state)));
    assert!(!output.shapes.is_empty(), "the UI drew no shapes");
    output.textures_delta.clear();
}

#[test]
fn renderer_produces_a_non_blank_image() {
    let _gpu = gpu_guard();
    let options = RenderOptions {
        width: 640,
        height: 480,
        ..Default::default()
    };
    let rendered = match ui_render::render(&options) {
        Ok(rendered) => rendered,
        Err(error) if gpu::is_no_adapter(&error) => return,
        Err(error) => panic!("{error}"),
    };
    assert_eq!(rendered.image.dimensions(), (640, 480));
    let first = rendered.image.get_pixel(0, 0);
    assert!(
        rendered.image.pixels().any(|pixel| pixel != first),
        "the UI image is one flat colour"
    );
}

#[test]
fn light_and_dark_images_differ() {
    let _gpu = gpu_guard();
    let light = match ui_render::render(&RenderOptions {
        theme: ThemeMode::Light,
        width: 640,
        height: 480,
        ..Default::default()
    }) {
        Ok(rendered) => rendered,
        Err(error) if gpu::is_no_adapter(&error) => return,
        Err(error) => panic!("{error}"),
    };
    let dark = match ui_render::render(&RenderOptions {
        theme: ThemeMode::Dark,
        width: 640,
        height: 480,
        ..Default::default()
    }) {
        Ok(rendered) => rendered,
        Err(error) if gpu::is_no_adapter(&error) => return,
        Err(error) => panic!("{error}"),
    };
    assert_ne!(light.image.as_raw(), dark.image.as_raw());
}

#[test]
fn scene_save_and_load_round_trip_gives_the_same_tree() {
    let _gpu = gpu_guard();
    let Ok(render_state) = gpu::headless_render_state() else {
        return;
    };
    let mut oak = AppState::new(render_state.clone(), UiOptions::showcase()).expect("oak state");
    let directory = tempfile::tempdir().expect("temporary folder");
    let path = directory.path().join("oak.json");
    oak.save_scene_to(&path).expect("save the oak scene");

    let mut other = AppState::new(
        render_state,
        UiOptions {
            preset: Some("pine".to_owned()),
            ..UiOptions::showcase()
        },
    )
    .expect("pine state");
    assert_ne!(
        other.params(),
        oak.params(),
        "the second state must start as a different tree"
    );

    other.open_scene_from(&path).expect("load the oak scene");

    assert_eq!(other.params(), oak.params());
    assert_eq!(other.tree().vertex_count(), oak.tree().vertex_count());
    assert_eq!(other.tree().bounds.min, oak.tree().bounds.min);
    assert_eq!(other.tree().bounds.max, oak.tree().bounds.max);
    assert_eq!(other.tree().bark.positions, oak.tree().bark.positions);
    assert_eq!(other.tree().leaves.positions, oak.tree().leaves.positions);
}

fn render_with(mode: DisplayMode, materials: Option<Materials>) -> Option<image::RgbaImage> {
    let options = RenderOptions {
        width: 1200,
        height: 800,
        mode,
        materials,
        file_path: String::new(),
        ..Default::default()
    };
    match ui_render::render(&options) {
        Ok(rendered) => Some(rendered.image),
        Err(error) if gpu::is_no_adapter(&error) => None,
        Err(error) => panic!("{error}"),
    }
}

#[test]
fn a_colour_change_reaches_the_renderer() {
    let _gpu = gpu_guard();
    let red = Materials {
        bark_color: [0.95, 0.10, 0.05],
        ..Default::default()
    };
    let blue = Materials {
        bark_color: [0.05, 0.10, 0.95],
        ..Default::default()
    };
    let Some(first) = render_with(DisplayMode::Lit, Some(red)) else {
        return;
    };
    let second = render_with(DisplayMode::Lit, Some(blue)).expect("second render");
    assert_ne!(
        first.as_raw(),
        second.as_raw(),
        "the bark colour did not reach the renderer"
    );
}

#[test]
fn a_colour_and_tiling_change_survive_a_save() {
    let _gpu = gpu_guard();
    let Ok(render_state) = gpu::headless_render_state() else {
        return;
    };
    let mut state = AppState::new(render_state.clone(), UiOptions::showcase()).expect("state");
    state.materials_mut().bark_color = [0.9, 0.2, 0.1];
    state.materials_mut().leaf_color = [0.1, 0.3, 0.9];
    state.materials_mut().bark_tiling = 3.5;
    state.materials_mut().leaf_tiling = 2.25;
    state.materials_mut().atlas_cell = Some(5);
    let directory = tempfile::tempdir().expect("temporary folder");
    let path = directory.path().join("materials.json");
    state.save_scene_to(&path).expect("save the scene");

    let mut other = AppState::new(render_state, UiOptions::showcase()).expect("state");
    other.open_scene_from(&path).expect("load the scene");
    assert_eq!(other.materials().bark_color, [0.9, 0.2, 0.1]);
    assert_eq!(other.materials().leaf_color, [0.1, 0.3, 0.9]);
    assert!((other.materials().bark_tiling - 3.5).abs() < 1e-6);
    assert!((other.materials().leaf_tiling - 2.25).abs() < 1e-6);
    assert_eq!(other.materials().atlas_cell, Some(5));
}

#[test]
fn the_obj_export_carries_the_material_colour() {
    let _gpu = gpu_guard();
    let materials = Materials {
        bark_color: [0.9, 0.2, 0.1],
        leaf_color: [0.1, 0.3, 0.9],
        bark_tiling: 3.0,
        ..Default::default()
    };
    let mtl = grove::export::obj::mtl_text(&materials, Some("bark.png"), Some("leaf.png"));
    assert!(mtl.contains("Kd 0.90000 0.20000 0.10000"), "{mtl}");
    assert!(mtl.contains("Kd 0.10000 0.30000 0.90000"), "{mtl}");
    assert!(mtl.contains("-s 3.000 3.000 1 bark.png"), "{mtl}");
}

#[test]
fn the_gltf_export_carries_the_material_colour() {
    let _gpu = gpu_guard();
    let Ok(render_state) = gpu::headless_render_state() else {
        return;
    };
    let mut state = AppState::new(render_state, UiOptions::showcase()).expect("state");
    let directory = tempfile::tempdir().expect("temporary folder");
    let plain = directory.path().join("plain.gltf");
    grove::export::gltf::export_gltf(&plain, state.tree(), state.materials()).expect("export");
    let before = std::fs::read_to_string(&plain).expect("read");

    state.materials_mut().bark_color = [0.9, 0.2, 0.1];
    let changed = directory.path().join("changed.gltf");
    grove::export::gltf::export_gltf(&changed, state.tree(), state.materials()).expect("export");
    let after = std::fs::read_to_string(&changed).expect("read");
    assert_ne!(before, after, "the glTF export ignored the colour");
    assert!(after.contains("baseColorFactor"), "{after}");
}

#[test]
fn each_display_mode_draws_and_differs_from_lit() {
    let _gpu = gpu_guard();
    let Some(lit) = render_with(DisplayMode::Lit, None) else {
        return;
    };
    for mode in DisplayMode::ALL {
        if mode == DisplayMode::Lit {
            continue;
        }
        let other = render_with(mode, None).expect("render");
        assert_ne!(
            lit.as_raw(),
            other.as_raw(),
            "{} drew the same pixels as Lit",
            mode.label()
        );
    }
}

#[test]
fn the_stats_line_reports_the_mesh_triangle_count() {
    let _gpu = gpu_guard();
    let Ok(render_state) = gpu::headless_render_state() else {
        return;
    };
    let state = AppState::new(render_state, UiOptions::showcase()).expect("state");
    let stats = state.viewport_stats();
    let triangles = state.tree().triangle_count();
    assert!(stats.contains(&format!("{triangles} tris")), "{stats}");
    assert!(
        stats.contains(&format!("{} nodes", state.graph_doc().nodes.len())),
        "{stats}"
    );
    assert!(stats.contains("ms"), "{stats}");
}
