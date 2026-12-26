//! The interface must run without a window, and the offscreen renderer must
//! produce a real image for each theme.

use eframe::egui;
use grove::app::{AppState, UiOptions};
use grove::gpu;
use grove::model::PlantForm;
use grove::renderer::DisplayMode;
use grove::theme::{self, Theme, ThemeMode};
use grove::tree::forest::SceneMode;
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

#[test]
fn a_species_saves_loads_and_rebuilds_the_tree_and_the_forest() {
    let _gpu = gpu_guard();
    let Ok(render_state) = gpu::headless_render_state() else {
        return;
    };
    let mut state = AppState::new(
        render_state.clone(),
        UiOptions {
            preset: Some("oak".to_owned()),
            ..UiOptions::showcase()
        },
    )
    .expect("state");
    state.params_mut().trunk_height = 5.5;
    state.params_mut().seed = 31;
    state.materials_mut().bark_color = [0.21, 0.32, 0.43];
    state.materials_mut().leaf_color = [0.44, 0.55, 0.22];
    let directory = tempfile::tempdir().expect("temp dir");
    let path = directory.path().join("my_oak.species.json");
    state.save_species_to(&path).expect("save species");
    let saved = grove::species::load_species_file(&path).expect("load saved species");
    assert_eq!(saved.name, "my_oak");
    assert_eq!(saved.params().trunk_height, 5.5);
    assert_eq!(saved.materials.bark_color, [0.21, 0.32, 0.43]);
    // Rebuild the first plant from its own species, so both sides are current.
    state.open_species_from(&path).expect("reload own species");

    // A different plant loads the species and rebuilds the mesh and panels.
    let mut other = AppState::new(
        render_state.clone(),
        UiOptions {
            preset: Some("pine".to_owned()),
            ..UiOptions::showcase()
        },
    )
    .expect("pine state");
    assert_ne!(other.params(), state.params());
    other.open_species_from(&path).expect("open species");
    assert_eq!(other.params(), state.params());
    assert_eq!(other.materials().bark_color, state.materials().bark_color);
    assert_eq!(other.materials().leaf_color, state.materials().leaf_color);
    assert_eq!(other.tree().bark.positions, state.tree().bark.positions);
    assert_eq!(other.tree().leaves.positions, state.tree().leaves.positions);
    assert_eq!(other.selected_species_name().as_deref(), Some("my_oak"));
    assert!(!other.graph_doc().nodes.is_empty());
    assert!(
        other
            .saved_species_names()
            .iter()
            .any(|name| name == "my_oak"),
        "the saved species is in the list"
    );

    // Forest mode builds its trees from a loaded species file.
    other.set_scene_mode(SceneMode::Forest);
    assert!(other.forest_counts().is_some());
    let palm_path = std::path::Path::new("examples/species/island_palm.species.json");
    other
        .open_species_from(palm_path)
        .expect("load palm species in forest mode");
    assert_eq!(other.params().form, PlantForm::Palm);
    assert_eq!(
        other.current_species_label(),
        "Island palm (saved)",
        "the forest names the species it uses"
    );
    let counts = other
        .forest_counts()
        .expect("forest built from the palm species");
    assert!(
        counts.level(0) > 0 || counts.level(1) > 0,
        "the forest has trees"
    );
    assert!(other.forest_triangles() > 0);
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

#[test]
fn a_loaded_library_preset_resets_to_its_saved_values() {
    let _gpu = gpu_guard();
    let Ok(render_state) = gpu::headless_render_state() else {
        return;
    };
    let mut state = AppState::new(render_state, UiOptions::showcase()).expect("state");
    let builtins = grove::reuse::builtin_setups();
    let preset = builtins
        .iter()
        .find(|preset| preset.kind == grove::reuse::PresetKind::Forest)
        .expect("built-in forest preset")
        .clone();
    state.load_setup(&preset).expect("load preset");
    assert_eq!(state.scene_mode(), SceneMode::Forest);
    assert_eq!(
        state.selected_preset_name().as_deref(),
        Some(preset.name.as_str())
    );
    let params = state.params().clone();
    let materials = state.materials().clone();
    let forest = state.forest_params().clone();
    let camera = state.camera().clone();
    assert_eq!(forest.species.len(), 2);
    // Both species carry their own material colours after the load.
    let oak = forest.species[0]
        .definition
        .as_ref()
        .expect("embedded oak")
        .materials
        .clone();
    let birch = forest.species[1]
        .definition
        .as_ref()
        .expect("embedded birch")
        .materials
        .clone();
    assert_ne!(oak.bark_color, birch.bark_color);
    assert_ne!(oak.leaf_color, birch.leaf_color);

    state.params_mut().trunk_height += 3.0;
    state.materials_mut().bark_color = [1.0, 0.0, 1.0];
    state.forest_mut().count = 2;
    state.camera_mut().distance = 999.0;
    state.params_changed();
    state.reset_to_preset();

    assert_eq!(state.params(), &params, "reset did not restore the plant");
    assert_eq!(
        state.materials(),
        &materials,
        "reset did not restore materials"
    );
    assert_eq!(
        state.forest_params(),
        &forest,
        "reset did not restore the forest"
    );
    assert_eq!(state.camera(), &camera, "reset did not restore the camera");
}
