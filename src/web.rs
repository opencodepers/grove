//! Browser entry point: mount the Grove window on the page canvas, open files
//! with the browser file picker and save files as browser downloads.

use std::cell::RefCell;

use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

thread_local! {
    static RUNNER: RefCell<Option<eframe::WebRunner>> = const { RefCell::new(None) };
    static PICKED: RefCell<Vec<Picked>> = const { RefCell::new(Vec::new()) };
    static REPAINT: RefCell<Option<eframe::egui::Context>> = const { RefCell::new(None) };
    static LOADED_INDIVIDUALS: RefCell<Option<String>> = const { RefCell::new(None) };
    static LAST_REVIEW_STATUS: RefCell<String> = const { RefCell::new(String::new()) };
}

/// One file the browser picker returned.
pub enum Picked {
    Scene { name: String, text: String },
    Texture { name: String, bytes: Vec<u8> },
    IndividualLibrary { name: String, text: String },
}

/// Mount the Grove window on the page. Called by the wasm entry point in
/// `main.rs`, so the start symbol is exported from the binary target.
pub fn run() -> Result<(), JsValue> {
    // Report a Rust panic in the browser console and on the loading card so a
    // failed web build names its cause instead of only "unreachable".
    std::panic::set_hook(Box::new(|info| {
        fail(&format!("Grove stopped: {info}"));
    }));
    let window = web_sys::window().ok_or("no window")?;
    let document = window.document().ok_or("no document")?;
    document.set_title("Grove");
    let canvas = document
        .get_element_by_id("grove-canvas")
        .ok_or("the page has no #grove-canvas element")?
        .dyn_into::<web_sys::HtmlCanvasElement>()?;

    let runner = eframe::WebRunner::new();
    RUNNER.with(|slot| *slot.borrow_mut() = Some(runner.clone()));

    wasm_bindgen_futures::spawn_local(async move {
        let mut options = eframe::WebOptions::default();
        // No dithering: the 1-LSB noise smeared small UI text.
        options.dithering = false;
        // Use wgpu's WebGL2 backend in the browser. Leave WebGPU out so the
        // build runs on every WebGL2 browser.
        if let eframe::egui_wgpu::WgpuSetup::CreateNew(setup) = &mut options.wgpu_options.wgpu_setup
        {
            setup.instance_descriptor.backends = eframe::egui_wgpu::wgpu::Backends::GL;
        }
        let result = runner
            .start(
                canvas,
                options,
                Box::new(|cc| {
                    REPAINT.with(|slot| *slot.borrow_mut() = Some(cc.egui_ctx.clone()));
                    crate::app::GroveApp::new(cc)
                        .map(|mut app| {
                            // ?screen=settings and ?screen=workbench open the
                            // Settings screen or the specimen gallery at once.
                            let raw_query = web_sys::window()
                                .and_then(|window| window.location().search().ok())
                                .unwrap_or_default();
                            let mut review = crate::review_url::ReviewReader::new(&raw_query);
                            let screen = review.raw("screen").map(|value| value.trim().to_ascii_lowercase());
                            if screen.as_deref() == Some("settings") {
                                app.state.settings_open = true;
                                app.state.workbench_open = false;
                            } else if screen.as_deref() == Some("workbench") {
                                app.state.workbench_open = true;
                                app.state.settings_open = false;
                            } else if let Some(value) = screen.as_deref() {
                                review.notice(format!(
                                    "Ignored \"screen\": unknown screen \"{value}\"."
                                ));
                            }
                            // Review query options, so a browser screenshot and
                            // smoke test can open a window in a known state.
                            // Every value is guarded: numbers clamp, unknown
                            // words fall back to the default and leave a note.
                            // Scene selectors (ecosystem preset, species, built-in
                            // preset, forest species, file paths) are validated
                            // first. An unknown or missing selector leaves the
                            // default scene untouched and leaves a status note.
                            let scene_check =
                                crate::review_url::check_scene(review.query(), &app.state.ecosystem_presets);
                            let scene_fallback = scene_check.fallback;
                            for notice in &scene_check.notices {
                                review.notice(notice.clone());
                            }
                            let scene_applied = if scene_fallback {
                                crate::review_url::SceneApplied {
                                    fallback: true,
                                    notices: Vec::new(),
                                    ecosystem_loaded: false,
                                }
                            } else {
                                crate::review_url::apply_scene_selection(review.query(), &mut app.state)
                            };
                            for notice in &scene_applied.notices {
                                review.notice(notice.clone());
                            }
                            let mode_value = review.raw("mode").map(|value| value.trim().to_ascii_lowercase());
                            let mode_forest = match mode_value.as_deref() {
                                Some("forest") => true,
                                Some("single") | Some("tree") | Some("single-tree") => false,
                                Some(other) => {
                                    review.notice(format!(
                                        "Ignored \"mode\": unknown mode \"{other}\"."
                                    ));
                                    false
                                }
                                None => false,
                            };
                            let forest_switch = review.switch("forest");
                            let competition_switch = review.switch("competition");
                            let soil_switch = review.switch("soil");
                            let streaming_switch = review.switch("streaming");
                            let timeline_switch = review.switch("timeline");
                            let paint_target_value = review.raw("paint-target").map(str::to_owned);
                            let ground_paint_demo = review.switch("ground-paint-demo");
                            let lod_fade_value = review.number("lod-fade", 0.0..=0.5);
                            let mut forest_mode = !scene_fallback
                                && (mode_forest
                                    || forest_switch == Some(true)
                                    || competition_switch.is_some()
                                    || soil_switch.is_some()
                                    || streaming_switch.is_some()
                                    || timeline_switch.is_some()
                                    || paint_target_value.is_some()
                                    || ground_paint_demo == Some(true)
                                    || lod_fade_value.is_some());
                            if let Some(value) = review.number("forest-count", 1.0..=10.0) {
                                app.state.forest.count = value.round().max(1.0) as u32;
                            }
                            if let Some(value) = review.number("forest-width", 2.0..=200.0) {
                                app.state.forest.width = value;
                            }
                            if let Some(value) = review.number("forest-depth", 2.0..=200.0) {
                                app.state.forest.depth = value;
                            }
                            if let Some(value) = lod_fade_value {
                                app.state.forest.lod_fade = value;
                            }
                            // Forest panel scroll offset and the preset library
                            // list for review shots, e.g.
                            // ?mode=forest&lod-fade=0.12&library=0&forest-scroll=930.
                            if let Some(value) = review.number("forest-scroll", 0.0..=20000.0) {
                                app.state.forest_controls_scroll = Some(value);
                            }
                            if let Some(value) = review.switch("library") {
                                app.state.library_open = value;
                            }
                            if let Some(value) = review.number("forest-seed", 0.0..=4000000000.0) {
                                app.state.forest.seed = value.max(0.0).round() as u64;
                            }
                            if let Some(value) = review.number("forest-age", 0.0..=1000.0) {
                                app.state.forest.age = Some(value);
                                app.state.age = Some(value);
                            }
                            if let Some(value) = review.number("forest-spacing", 0.0..=20.0) {
                                app.state.forest.spacing = value;
                            }
                            if let Some(value) = review.number("forest-jitter", 0.0..=1.0) {
                                app.state.forest.jitter = value;
                            }
                            // Streaming review state: ?streaming=1&streaming-tile=32&streaming-view=250.
                            if let Some(value) = streaming_switch {
                                app.state.forest.streaming.on = value;
                            }
                            if let Some(value) = review.number("streaming-tile", 1.0..=1024.0) {
                                app.state.forest.streaming.tile_size = value;
                            }
                            if let Some(value) = review.number("streaming-view", 1.0..=20000.0) {
                                app.state.forest.streaming.view_distance = value;
                            }
                            // Ecosystem timeline review state:
                            // ?timeline=1&timeline-year=25&timeline-years=50&timeline-seed-fall=0.5&timeline-spread=12&timeline-die-off=0.35.
                            if let Some(value) = timeline_switch {
                                app.state.forest.timeline.on = value;
                            }
                            if let Some(value) = review.number("timeline-year", 0.0..=1000.0) {
                                app.state.forest.timeline.year = value;
                            }
                            if let Some(value) = review.number("timeline-years", 1.0..=1000.0) {
                                app.state.forest.timeline.years = value;
                            }
                            if let Some(value) = review.number("timeline-seed-fall", 0.0..=1.0) {
                                app.state.forest.timeline.seed_fall = value;
                            }
                            if let Some(value) = review.number("timeline-spread", 0.0..=100.0) {
                                app.state.forest.timeline.spread = value;
                            }
                            if let Some(value) = review.number("timeline-die-off", 0.0..=1.0) {
                                app.state.forest.timeline.die_off = value;
                            }
                            // Ground paint review state:
                            // ?paint-target=ground&ground-species=flowers&ground-paint-demo=1.
                            if let Some(value) = paint_target_value {
                                app.state.forest.paint_target = match value
                                    .trim()
                                    .to_ascii_lowercase()
                                    .as_str()
                                {
                                    "ground" | "g" | "1" => {
                                        crate::tree::paint::PaintTarget::Ground
                                    }
                                    "trees" | "tree" | "t" | "0" => {
                                        crate::tree::paint::PaintTarget::Trees
                                    }
                                    other => {
                                        review.notice(format!(
                                            "Ignored \"paint-target\": unknown target \"{other}\"."
                                        ));
                                        app.state.forest.paint_target
                                    }
                                };
                            }
                            if let Some(value) = review.text("ground-species") {
                                match value.trim().to_ascii_lowercase().as_str() {
                                    "grass" => app.state.forest.ground_paint_species =
                                        crate::tree::ground::GroundPlant::Grass,
                                    "flowers" => app.state.forest.ground_paint_species =
                                        crate::tree::ground::GroundPlant::Flowers,
                                    "moss" => app.state.forest.ground_paint_species =
                                        crate::tree::ground::GroundPlant::Moss,
                                    "ferns" => app.state.forest.ground_paint_species =
                                        crate::tree::ground::GroundPlant::Ferns,
                                    "bushes" => app.state.forest.ground_paint_species =
                                        crate::tree::ground::GroundPlant::Bushes,
                                    other => review.notice(format!(
                                        "Ignored \"ground-species\": unknown plant \"{other}\"."
                                    )),
                                }
                            }
                            if ground_paint_demo == Some(true) {
                                let width = app.state.forest.width.max(8.0);
                                let depth = app.state.forest.depth.max(8.0);
                                let mut points = Vec::new();
                                for step in 0..=24 {
                                    let t = step as f32 / 24.0;
                                    let x = -width * 0.3 + width * 0.6 * t;
                                    let z = (t * std::f32::consts::TAU).sin() * depth * 0.08;
                                    points.push([x, z]);
                                }
                                let brush = crate::tree::paint::PaintBrush {
                                    mode: crate::tree::paint::PaintMode::Add,
                                    radius: (width.min(depth) * 0.12).clamp(3.0, 9.0),
                                    density: 0.85,
                                    scale: 1.0,
                                    rotation: 0.0,
                                    species: 0,
                                };
                                let seed = crate::tree::paint::next_ground_stroke_seed(
                                    app.state.forest.seed,
                                    app.state.forest.ground_paint_strokes.len(),
                                );
                                let stroke = crate::tree::paint::GroundPaintStroke::new(
                                    &brush,
                                    app.state.forest.ground_paint_species,
                                    seed,
                                    points,
                                );
                                app.state.forest.ground_paint_strokes.push(stroke);
                            }
                            if let Some(value) = competition_switch {
                                app.state.forest.competition.on = value;
                            }
                            if let Some(value) = review.number("competition-strength", 0.0..=1.0) {
                                app.state.forest.competition.strength = value;
                            }
                            if let Some(value) = review.number("competition-shading", 0.0..=1.0) {
                                app.state.forest.competition.shading = value;
                            }
                            if let Some(value) = review.number("competition-die-out", 0.0..=1.0) {
                                app.state.forest.competition.die_out = value;
                            }
                            if let Some(value) = review.number("competition-tolerance", 0.0..=1.0) {
                                app.state.forest.competition.tolerance = value;
                            }
                            // Soil and water review state: ?soil=1 opens Forest with
                            // soil on, with the field set from the query.
                            if let Some(value) = soil_switch {
                                app.state.forest.soil.on = value;
                            }
                            if let Some(value) = review.number("soil-seed", 0.0..=4000000000.0) {
                                app.state.forest.soil.seed = value.max(0.0).round() as u64;
                            }
                            if let Some(value) = review.number("soil-scale", 0.1..=1000.0) {
                                app.state.forest.soil.scale = value;
                            }
                            if let Some(value) = review.number("soil-depth-min", 0.0..=1000.0) {
                                app.state.forest.soil.depth_min = value;
                            }
                            if let Some(value) = review.number("soil-depth-max", 0.0..=1000.0) {
                                app.state.forest.soil.depth_max = value;
                            }
                            if let Some(value) = review.number("soil-quality-min", 0.0..=1.0) {
                                app.state.forest.soil.quality_min = value;
                            }
                            if let Some(value) = review.number("soil-quality-max", 0.0..=1.0) {
                                app.state.forest.soil.quality_max = value;
                            }
                            if let Some(value) = review.number("soil-water-min", 0.0..=1000.0) {
                                app.state.forest.soil.water_min = value;
                            }
                            if let Some(value) = review.number("soil-water-max", 0.0..=1000.0) {
                                app.state.forest.soil.water_max = value;
                            }
                            if let Some(value) = review.text("soil-depth-map") {
                                app.state.forest.soil.depth_map = value;
                            }
                            if let Some(value) = review.text("soil-quality-map") {
                                app.state.forest.soil.quality_map = value;
                            }
                            if let Some(value) = review.text("soil-water-map") {
                                app.state.forest.soil.water_map = value;
                            }
                            // Single tree snow load: ?snow=1[&snow-load=F][&season=winter].
                            if let Some(value) = review.text("season") {
                                match crate::tree::season::Season::parse(value.trim()) {
                                    Some(season) => app.state.set_season(season),
                                    None => review.notice(format!(
                                        "Ignored \"season\": unknown season \"{value}\"."
                                    )),
                                }
                            }
                            if let Some(value) = review.number("season-amount", 0.0..=1.0) {
                                app.state.set_season_amount(value.clamp(0.0, 1.0));
                            }
                            if let Some(value) = review.number("season-blend-seconds", 0.0..=60.0) {
                                app.state.set_season_blend_seconds(value);
                            }
                            if let Some(value) = review.number("season-blend", 0.0..=1.0) {
                                app.state.set_season_blend(value);
                            }
                            // Lighting and look: ?time-of-day=15.5&sky-preset=jungle.
                            if let Some(value) = review.number("time-of-day", 0.0..=24.0) {
                                app.state.look.time_of_day = value as f32;
                                app.state.look.apply_time_of_day();
                            }
                            if let Some(value) = review.text("sky-preset") {
                                match crate::tree::look::SkyPreset::parse(value.trim()) {
                                    Some(preset) => app.state.look.apply_sky_preset(preset),
                                    None => review.notice(format!(
                                        "Ignored \"sky-preset\": unknown preset \"{value}\"."
                                    )),
                                }
                            }
                            if let Some(value) = review.text("backdrop") {
                                match crate::tree::look::LookBackdrop::parse(value.trim()) {
                                    Some(backdrop) => app.state.look.backdrop = backdrop,
                                    None => review.notice(format!(
                                        "Ignored \"backdrop\": unknown backdrop \"{value}\"."
                                    )),
                                }
                            }
                            if let Some(value) = review.number("exposure", -3.0..=3.0) {
                                app.state.look.exposure = value as f32;
                            }
                            if let Some(value) = review.number("sun-intensity", 0.0..=4.0) {
                                app.state.look.sun_intensity = value as f32;
                            }
                            if let Some(value) = review.number("sun-elevation", -10.0..=90.0) {
                                app.state.look.sun_elevation = value as f32;
                            }
                            if let Some(value) = review.number("sun-azimuth", 0.0..=360.0) {
                                app.state.look.sun_azimuth = value as f32;
                            }
                            if let Some(value) = review.number("ambient-intensity", 0.0..=2.0) {
                                app.state.look.ambient_intensity = value as f32;
                            }
                            if let Some(value) = review.number("fog-density", 0.0..=0.15) {
                                app.state.look.fog_density = value as f32;
                            }
                            // Height fog: ?fog-height=0&fog-falloff=12&fog-distance=120.
                            if let Some(value) = review.number("fog-height", -50.0..=200.0) {
                                app.state.look.fog_height = value as f32;
                            }
                            if let Some(value) = review.number("fog-falloff", 0.5..=200.0) {
                                app.state.look.fog_falloff = value as f32;
                            }
                            if let Some(value) = review.number("fog-distance", 5.0..=500.0) {
                                app.state.look.fog_distance = value as f32;
                            }
                            if let Some(value) = review.number("shadow-strength", 0.0..=1.0) {
                                app.state.look.shadow_strength = value as f32;
                            }
                            if let Some(value) = review.number("saturation", 0.0..=2.0) {
                                app.state.look.saturation = value as f32;
                            }
                            if let Some(value) = review.number("contrast", 0.5..=1.8) {
                                app.state.look.contrast = value as f32;
                            }
                            // Every remaining look value: sun softness and
                            // colour, sky colours and brightness, ambient
                            // colour, ground bounce, gamma, shadow softness and
                            // fog colour, so a review URL can set the whole look.
                            if let Some(value) = review.number("sun-softness", 0.0..=1.0) {
                                app.state.look.sun_softness = value as f32;
                            }
                            if let Some(value) = review.colour("sun-colour") {
                                app.state.look.sun_colour = value;
                            }
                            if let Some(value) = review.colour("sky-colour") {
                                app.state.look.sky_colour = value;
                            }
                            if let Some(value) = review.colour("horizon-colour") {
                                app.state.look.horizon_colour = value;
                            }
                            if let Some(value) = review.number("sky-brightness", 0.2..=2.0) {
                                app.state.look.sky_brightness = value as f32;
                            }
                            if let Some(value) = review.number("light-shafts", 0.0..=1.0) {
                                app.state.look.light_shafts = value as f32;
                            }
                            if let Some(value) = review.number("light-shaft-length", 2.0..=80.0) {
                                app.state.look.light_shaft_length = value as f32;
                            }
                            if let Some(value) = review.number("light-shaft-width", 0.2..=6.0) {
                                app.state.look.light_shaft_width = value as f32;
                            }
                            if let Some(value) = review.colour("light-shaft-colour") {
                                app.state.look.light_shaft_colour = value;
                            }
                            if let Some(value) = review.colour("ambient-colour") {
                                app.state.look.ambient_colour = value;
                            }
                            if let Some(value) = review.colour("ground-bounce") {
                                app.state.look.ground_bounce = value;
                            }
                            if let Some(value) = review.number("gamma", 0.6..=1.6) {
                                app.state.look.gamma = value as f32;
                            }
                            if let Some(value) = review.number("shadow-softness", 0.0..=1.0) {
                                app.state.look.shadow_softness = value as f32;
                            }
                            if let Some(value) = review.colour("fog-colour") {
                                app.state.look.fog_colour = value;
                            }
                            app.state.look = app.state.look.clamped();
                            // Output panel review state: the glTF wind and growth
                            // bakes and the scroll offset, e.g.
                            // ?wind-bake=1&wind-seconds=2&growth-bake=1&growth-seconds=3.
                            if let Some(value) = review.switch("wind-bake") {
                                app.state.export_wind_bake = value;
                            }
                            if let Some(value) = review.number("wind-seconds", 0.0..=60.0) {
                                app.state.export_wind_seconds = value;
                            }
                            if let Some(value) = review.number("wind-fps", 1.0..=120.0) {
                                app.state.export_wind_fps = value.max(0.0).round() as u32;
                            }
                            if let Some(value) = review.switch("growth-bake") {
                                app.state.export_growth_bake = value;
                            }
                            if let Some(value) = review.number("growth-seconds", 0.0..=60.0) {
                                app.state.export_growth_seconds = value;
                            }
                            if let Some(value) = review.number("growth-years-per-second", 0.01..=100.0) {
                                app.state.export_growth_years_per_second = value;
                            }
                            if let Some(value) = review.number("output-scroll", 0.0..=20000.0) {
                                app.state.output_scroll = Some(value);
                            }
                            let snow_switch = review.switch("snow");
                            let snow_load = review.number("snow-load", 0.0..=1.0);
                            if let Some(on) = snow_switch {
                                let load = snow_load.unwrap_or(app.state.snow().load);
                                app.state.set_snow_load(on, load.clamp(0.0, 1.0));
                            } else if let Some(load) = snow_load {
                                app.state.set_snow_load(true, load.clamp(0.0, 1.0));
                            }
                            if let Some(value) = review.text("soil-preview") {
                                match value.trim().to_ascii_lowercase().as_str() {
                                    "quality" => app.state.forest.soil.preview =
                                        crate::tree::soil::SoilPreview::Quality,
                                    "water" => app.state.forest.soil.preview =
                                        crate::tree::soil::SoilPreview::Water,
                                    "depth" => app.state.forest.soil.preview =
                                        crate::tree::soil::SoilPreview::Depth,
                                    other => review.notice(format!(
                                        "Ignored \"soil-preview\": unknown preview \"{other}\"."
                                    )),
                                }
                            }
                            app.state.forest = app.state.forest.clamped();
                            // Switch after the stand values are in place: switching
                            // rebuilds the forest with the installed species and a
                            // capped tree count, never the full desktop default.
                            if forest_mode
                                && !scene_fallback
                                && !scene_applied.ecosystem_loaded
                                && !app.state.scene_mode().is_forest()
                            {
                                if app.state.forest.count > crate::review_url::REVIEW_MAX_TREES {
                                    app.state.forest.count = crate::review_url::REVIEW_MAX_TREES;
                                    review.notice(format!(
                                        "Review build caps the forest at {} trees.",
                                        crate::review_url::REVIEW_MAX_TREES
                                    ));
                                }
                                app.state
                                    .set_scene_mode(crate::tree::forest::SceneMode::Forest);
                            } else if app.state.scene_mode().is_forest() {
                                // Rebuild once with every forest value from the
                                // query applied (preset, size, density, count).
                                app.state.set_forest_params(app.state.forest.clone());
                            }
                            if let Some(value) = review.raw("window").map(str::to_owned) {
                                match value.trim().to_ascii_lowercase().as_str() {
                                    "species-browser" => app.state.species_browser_window = true,
                                    "leaf-editor" => {
                                        app.state.leaf_editor_open = false;
                                        app.state.open_leaf_editor();
                                    }
                                    "plant-arch" | "plant-architecture" => {
                                        app.state.open_plant_arch(0);
                                    }
                                    "authoring" | "authoring-workspace" => {
                                        app.state.open_authoring(0);
                                    }
                                    other => review.notice(format!(
                                        "Ignored \"window\": unknown window \"{other}\"."
                                    )),
                                }
                            }
                            // Plant architecture review state: ?window=plant-arch,
                            // ?plant-arch-tab=graph|organs|species|engines, ?organ-demo=1,
                            // ?custom-species-demo=1, ?custom-species-name=...,
                            // ?mixed-forest=1.
                            if let Some(tab) = review.text("plant-arch-tab") {
                                let index = match tab.trim().to_ascii_lowercase().as_str() {
                                    "graph" | "0" | "plant-graph" => 0,
                                    "organs" | "organ" | "organ-library" | "1" => 1,
                                    "species" | "descriptor" | "species-descriptor" | "2" => 2,
                                    "engines" | "morphology" | "morphology-engines" | "3" => 3,
                                    other => {
                                        review.notice(format!(
                                            "Ignored \"plant-arch-tab\": unknown tab \"{other}\"."
                                        ));
                                        0
                                    }
                                };
                                app.state.open_plant_arch(index);
                            }
                            if review.switch("organ-demo") == Some(true) {
                                if !app.state.plant_arch_open {
                                    app.state.open_plant_arch(0);
                                }
                                app.state.add_demo_organs();
                            }
                            // Authoring workspace review state: ?window=authoring,
                            // ?authoring-tab=studio|designer|graph|organs|ecosystem,
                            // ?authoring-demo=1.
                            if let Some(tab) = review.text("authoring-tab") {
                                let index = match tab.trim().to_ascii_lowercase().as_str() {
                                    "studio" | "species-studio" | "species" | "0" => 0,
                                    "designer" | "plant-designer" | "1" => 1,
                                    "graph" | "procedural-graph" | "2" => 2,
                                    "organs" | "organ-builder" | "custom-organ-builder" | "3" => 3,
                                    "ecosystem" | "ecosystem-designer" | "4" => 4,
                                    other => {
                                        review.notice(format!(
                                            "Ignored \"authoring-tab\": unknown tab \"{other}\"."
                                        ));
                                        0
                                    }
                                };
                                app.state.open_authoring(index);
                            }
                            if review.switch("authoring-demo") == Some(true) {
                                let tab = app.state.authoring_tab;
                                app.state.open_authoring(tab);
                                if let Err(error) = app.state.authoring_run_demo() {
                                    review.notice(format!("Authoring demo failed: {error}"));
                                }
                            }
                            if review.switch("custom-species-demo") == Some(true) {
                                app.state.plant_arch_open = true;
                                app.state.plant_arch_tab = 2;
                                app.state.plant_arch_species_name = review
                                    .text("custom-species-name")
                                    .filter(|value| !value.trim().is_empty())
                                    .unwrap_or_else(|| "Garden birch".to_owned());
                                app.state.refresh_plant_arch_library();
                                if let Err(error) = app.state.create_plant_arch_custom_species() {
                                    review.notice(format!("Custom species demo failed: {error}"));
                                }
                                if review.switch("mixed-forest") == Some(true) {
                                    if let Err(error) = app.state.use_custom_species_in_mixed_forest() {
                                        review.notice(format!("Mixed forest demo failed: {error}"));
                                    }
                                }
                            }
                            if let Some(group) = review.text("species-group") {
                                let found = crate::tree::library::SpeciesGroup::ALL
                                    .into_iter()
                                    .find(|entry| {
                                        entry.id().eq_ignore_ascii_case(&group)
                                            || entry.label().eq_ignore_ascii_case(&group)
                                    });
                                match found {
                                    Some(found) => app.state.species_group = Some(found),
                                    None => review.notice(format!(
                                        "Ignored \"species-group\": unknown group \"{group}\"."
                                    )),
                                }
                            }
                            if let Some(family) = review.text("species-family") {
                                app.state.species_family = Some(family);
                            }
                            if let Some(label) = review.text("page") {
                                match crate::tree::studio::StudioPage::from_label(&label) {
                                    Some(page) => app.state.studio.page = page,
                                    None => review.notice(format!(
                                        "Ignored \"page\": unknown page \"{label}\"."
                                    )),
                                }
                            }
                            if let Some(search) = review.raw("species-search").map(str::to_owned) {
                                app.state.species_search = search;
                            }
                            // Branch editor review state: ?branch-tool=1,
                            // ?branch-pick=branch:2 or leaf:12, ?branch-hide=1,
                            // ?branch-offset=0.6,0.4,0, ?branch-scale=1.25,
                            // ?branch-leaf=maple. Unknown values are ignored
                            // with a note instead of breaking the pick.
                            if let Some(spec) = review.raw("branch-pick").map(str::to_owned) {
                                let parsed = spec
                                    .split_once(':')
                                    .and_then(|(target, id)| {
                                        let branch = id.trim().parse::<u32>().ok()?;
                                        let target = if target
                                            .to_ascii_lowercase()
                                            .starts_with("leaf")
                                        {
                                            crate::tree::overrides::OverrideTarget::LeafCluster
                                        } else {
                                            crate::tree::overrides::OverrideTarget::Branch
                                        };
                                        Some(crate::tree::overrides::BranchPick::new(
                                            target, branch,
                                        ))
                                    });
                                match parsed {
                                    Some(pick) => {
                                        app.state.branch_pick = Some(pick);
                                        let hidden = review.switch("branch-hide");
                                        let offset_text = review.text("branch-offset");
                                        let offset = match offset_text.as_deref() {
                                            Some(text) => {
                                                let values: Vec<f32> = text
                                                    .split(',')
                                                    .map(|part| part.trim().parse::<f32>())
                                                    .collect::<Result<Vec<f32>, _>>()
                                                    .unwrap_or_default();
                                                match <[f32; 3]>::try_from(values) {
                                                    Ok(offset) => Some(offset),
                                                    Err(_) => {
                                                        review.notice(format!(
                                                            "Ignored \"branch-offset\": \"{text}\" is not x,y,z."
                                                        ));
                                                        None
                                                    }
                                                }
                                            }
                                            None => None,
                                        };
                                        let scale =
                                            review.number("branch-scale", 0.05..=20.0);
                                        let shape = match review.text("branch-leaf") {
                                            Some(name) => match crate::model::LeafShapeKind::parse(
                                                &name,
                                            ) {
                                                Some(kind) => Some(kind),
                                                None => {
                                                    review.notice(format!(
                                                        "Ignored \"branch-leaf\": unknown leaf shape \"{name}\"."
                                                    ));
                                                    None
                                                }
                                            },
                                            None => None,
                                        };
                                        if hidden == Some(true)
                                            || offset.is_some()
                                            || scale.is_some()
                                            || shape.is_some()
                                        {
                                            let _ = app.state.edit_selected_branch(|entry| {
                                                if hidden == Some(true) {
                                                    entry.hidden = true;
                                                }
                                                if let Some(offset) = offset {
                                                    entry.offset = offset;
                                                }
                                                if let Some(scale) = scale {
                                                    entry.scale = scale;
                                                }
                                                if let Some(shape) = shape {
                                                    entry.leaf_shape = Some(shape);
                                                }
                                            });
                                        }
                                    }
                                    None => review.notice(format!(
                                        "Ignored \"branch-pick\": \"{spec}\" is not branch:N or leaf:N."
                                    )),
                                }
                            }
                            if review.switch("branch-tool") == Some(true) {
                                app.state.set_tool(crate::app::Tool::Branch);
                            }
                            // Leaf mesh editor review state: ?window=leaf-editor,
                            // ?leaf-preset=maple, ?leaf-drawn=star,
                            // ?leaf-texture=gold, ?leaf-apply=1,
                            // ?leaf-demo-library=1.
                            if review.has("leaf-preset") {
                                if let Some(name) = review.text("leaf-preset") {
                                    match crate::model::LeafShapeKind::parse(&name) {
                                        Some(kind) => {
                                            app.state.leaf_editor_open = false;
                                            app.state.open_leaf_editor();
                                            app.state.load_leaf_builtin(kind);
                                        }
                                        None => review.notice(format!(
                                            "Ignored \"leaf-preset\": unknown leaf shape \"{name}\"."
                                        )),
                                    }
                                }
                            }
                            if let Some(value) = review.text("leaf-drawn") {
                                if value.eq_ignore_ascii_case("star") {
                                    if !app.state.leaf_editor_open {
                                        app.state.refresh_leaf_library();
                                    }
                                    app.state.leaf_draft =
                                        crate::tree::leaf_shape::review_drawn_shape();
                                    app.state.leaf_draw_mode =
                                        crate::tree::leaf_shape::LeafDrawMode::Edit;
                                    app.state.leaf_selected_point = Some(4);
                                    app.state.leaf_editor_status.clear();
                                } else {
                                    review.notice(format!(
                                        "Ignored \"leaf-drawn\": unknown drawing \"{value}\"."
                                    ));
                                }
                            }
                            if let Some(texture) = review.text("leaf-texture") {
                                if crate::tree::leaf_shape::texture_preset_by_id(&texture).is_some()
                                {
                                    app.state.set_leaf_texture(&texture, true);
                                } else {
                                    review.notice(format!(
                                        "Ignored \"leaf-texture\": unknown texture \"{texture}\"."
                                    ));
                                }
                            }
                            if review.switch("leaf-demo-library") == Some(true) {
                                let mut star = crate::tree::leaf_shape::review_drawn_shape();
                                star.name = "Star leaf".to_owned();
                                star.texture = "gold".to_owned();
                                let _ = crate::tree::leaf_shape::save_library(&star);
                                let mut lance =
                                    crate::tree::leaf_shape::CustomLeafShape::from_builtin(
                                        crate::model::LeafShapeKind::Lance,
                                    );
                                lance.name = "Lance leaf".to_owned();
                                lance.smooth = true;
                                lance.texture = "frost".to_owned();
                                let _ = crate::tree::leaf_shape::save_library(&lance);
                                app.state.refresh_leaf_library();
                            }
                            if review.switch("leaf-apply") == Some(true) {
                                app.state.apply_leaf_draft();
                            }
                            // Habit review state: ?habit-droop=0.85,
                            // ?habit-wind=0.8, ?habit-wind-dir=30,
                            // ?habit-clip=ball, ?habit-height=1.2,
                            // ?habit-radius=1.4.
                            if !scene_fallback {
                                let before_habit = app.state.params.habit.clone();
                                let droop = review.number("habit-droop", 0.0..=1.0);
                                let sweep = review.number("habit-wind", 0.0..=1.0);
                                let direction = review.number("habit-wind-dir", 0.0..=360.0);
                                let clip = match review.text("habit-clip") {
                                    Some(value) => match crate::tree::habit::ClipForm::parse(&value) {
                                        Some(form) => Some(form),
                                        None => {
                                            review.notice(format!(
                                                "Ignored \"habit-clip\": unknown clip form \"{value}\"."
                                            ));
                                            None
                                        }
                                    },
                                    None => None,
                                };
                                let height = review.number("habit-height", 0.6..=12.0);
                                let radius = review.number("habit-radius", 0.3..=6.0);
                                {
                                    let habit = &mut app.state.params.habit;
                                    if let Some(value) = droop {
                                        habit.gravity_droop = value;
                                    }
                                    if let Some(value) = sweep {
                                        habit.wind_sweep = value;
                                    }
                                    if let Some(value) = direction {
                                        habit.wind_direction = value;
                                    }
                                    if let Some(form) = clip {
                                        habit.clip = form;
                                    }
                                    if let Some(value) = height {
                                        habit.clip_height = value;
                                    }
                                    if let Some(value) = radius {
                                        habit.clip_radius = value;
                                    }
                                }
                                if app.state.params.habit != before_habit {
                                    app.state.params.habit = app.state.params.habit.clamped();
                                    app.state.params_changed();
                                }
                            }
                            // Real geometry relief review state:
                            // ?leaf-vein-relief=0.004&bark-relief-height=0.03&bark-relief-subdiv=3.
                            if !scene_fallback {
                                let before = (
                                    app.state.params.leaf_vein_relief,
                                    app.state.params.bark_relief_height,
                                    app.state.params.bark_relief_subdiv,
                                );
                                if let Some(value) = review.number("leaf-vein-relief", 0.0..=0.01) {
                                    app.state.params.leaf_vein_relief = value;
                                }
                                if let Some(value) =
                                    review.number("bark-relief-height", 0.0..=0.08)
                                {
                                    app.state.params.bark_relief_height = value;
                                }
                                if let Some(value) =
                                    review.number("bark-relief-subdiv", 1.0..=4.0)
                                {
                                    app.state.params.bark_relief_subdiv = value.round() as u32;
                                }
                                let after = (
                                    app.state.params.leaf_vein_relief,
                                    app.state.params.bark_relief_height,
                                    app.state.params.bark_relief_subdiv,
                                );
                                if after != before {
                                    app.state.params = app.state.params.clamped();
                                    app.state.params_changed();
                                }
                            }
                            // Batch 13: lighting panel, ground material, tropical
                            // ecosystem and close-up camera.
                            if let Some(value) = review.number("generation-scroll", 0.0..=20000.0) {
                                app.state.generation_scroll = Some(value);
                            }
                            if let Some(value) = review.switch("lighting-open") {
                                app.state.lighting_open = value;
                            }
                            if let Some(value) = review.number("camera-distance", 0.5..=500.0) {
                                app.state.camera.distance = value;
                            }
                            if let Some(value) = review.number("camera-yaw", -3600.0..=3600.0) {
                                app.state.camera.yaw = value;
                            }
                            if let Some(value) = review.number("camera-pitch", -89.0..=89.0) {
                                app.state.camera.pitch = value;
                            }
                            if let Some(value) = review.number("grass-density", 0.0..=1.0) {
                                let mut props = app.state.ground_props.clone();
                                props.grass_density = value;
                                app.state.set_ground_props(props);
                            }
                            if let Some(value) = review.number("rock-scatter", 0.0..=1.0) {
                                let mut props = app.state.ground_props.clone();
                                props.rock_scatter = value;
                                app.state.set_ground_props(props);
                            }
                            // Stand area and density without an ecosystem
                            // preset: ecosystem-width, ecosystem-depth and
                            // ecosystem-density resize the current forest.
                            let mut eco_size = None;
                            if let Some(value) = review.number("ecosystem-width", 10.0..=400.0) {
                                let mut size = eco_size
                                    .unwrap_or([app.state.forest.width, app.state.forest.depth]);
                                size[0] = value;
                                eco_size = Some(size);
                            }
                            if let Some(value) = review.number("ecosystem-depth", 10.0..=400.0) {
                                let mut size = eco_size
                                    .unwrap_or([app.state.forest.width, app.state.forest.depth]);
                                size[1] = value;
                                eco_size = Some(size);
                            }
                            let eco_density = review.number("ecosystem-density", 0.02..=6.0);
                            let ecosystem_choice = matches!(
                                scene_check.choice,
                                crate::review_url::SceneChoice::Ecosystem { .. }
                            );
                            if !ecosystem_choice {
                                if let Some(density) = eco_density {
                                    app.state.forest.placement =
                                        crate::tree::forest::ScatterMode::Density;
                                    app.state.forest.density = density;
                                }
                                if let Some(size) = eco_size {
                                    app.state.forest.width = size[0];
                                    app.state.forest.depth = size[1];
                                }
                                if eco_density.is_some() || eco_size.is_some() {
                                    app.state.forest = app.state.forest.clamped();
                                    if app.state.scene_mode().is_forest() {
                                        app.state.set_forest_params(app.state.forest.clone());
                                    }
                                }
                            }
                            if let Some(value) = review.text("camera-target") {
                                let values: Result<Vec<f32>, _> = value
                                    .split(',')
                                    .map(|part| part.trim().parse::<f32>())
                                    .collect();
                                match values {
                                    Ok(parts) if parts.len() == 3 => {
                                        let clamp = |v: f32| v.clamp(-1000.0, 1000.0);
                                        app.state.camera.target = glam::Vec3::new(
                                            clamp(parts[0]),
                                            clamp(parts[1]),
                                            clamp(parts[2]),
                                        );
                                    }
                                    _ => review.notice(format!(
                                        "Ignored \"camera-target\": \"{value}\" is not x,y,z numbers."
                                    )),
                                }
                            }
                            if let Some(value) = review.switch("grid") {
                                app.state.show.grid = value;
                            }
                            if let Some(value) = review.raw("export-path").map(str::to_owned) {
                                app.state.export_path = value;
                            }
                            if let Some(only) = review.switch("output-only") {
                                app.state
                                    .layout
                                    .set_visible(crate::app::Panel::Materials, !only);
                                app.state
                                    .layout
                                    .set_visible(crate::app::Panel::Output, true);
                            }
                            if let Some(value) = review.number("right-width", 260.0..=900.0) {
                                app.state.layout.right_width = value;
                            }
                            if let Some(value) = review.text("theme") {
                                match value.trim().to_ascii_lowercase().as_str() {
                                    "light" => app.state.set_theme_mode(
                                        &cc.egui_ctx,
                                        crate::theme::ThemeMode::Light,
                                    ),
                                    "dark" => app.state.set_theme_mode(
                                        &cc.egui_ctx,
                                        crate::theme::ThemeMode::Dark,
                                    ),
                                    other => review.notice(format!(
                                        "Ignored \"theme\": unknown theme \"{other}\"."
                                    )),
                                }
                            }
                            let notices = review.take_notices();
                            if !notices.is_empty() {
                                app.state
                                    .status
                                    .error(format!("Review URL: {}", notices.join(" ")));
                            }
                            LAST_REVIEW_STATUS.with(|slot| {
                                *slot.borrow_mut() = app.state.status_message().to_owned();
                            });
                            Box::new(app) as Box<dyn eframe::App>
                        })
                        .map_err(|error| -> Box<dyn std::error::Error + Send + Sync> {
                            error.into()
                        })
                }),
            )
            .await;
        if let Err(error) = result {
            fail(&format!("Grove failed to start: {error:?}"));
        }
    });
    Ok(())
}

/// Browser smoke check for the review URL guards: unknown or missing scene
/// selectors fall back to the default scene with a message, numbers clamp,
/// and bad text is ignored with a note. `tests/browser_review_smoke.mjs`
/// calls `grove_review_url_smoke_test()` on the wasm module.
#[wasm_bindgen::prelude::wasm_bindgen(js_name = "grove_review_url_smoke_test")]
pub fn review_url_smoke_test() -> String {
    crate::review_url::smoke_report()
}

/// The status bar line the last review URL left after it was applied.
/// `tests/browser_review_smoke.mjs` calls `grove_last_review_status()` to
/// prove an unknown ecosystem preset leaves a fallback message.
#[wasm_bindgen::prelude::wasm_bindgen(js_name = "grove_last_review_status")]
pub fn last_review_status() -> String {
    LAST_REVIEW_STATUS.with(|slot| slot.borrow().clone())
}

fn fail(message: &str) {
    web_sys::console::error_1(&JsValue::from_str(message));
    if let Some(document) = web_sys::window().and_then(|window| window.document())
        && let Some(loading) = document.get_element_by_id("grove-loading")
    {
        loading.set_text_content(Some(message));
    }
}

fn pick_file(accept: &str, kind: PickKind) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(document) = window.document() else {
        return;
    };
    let Ok(element) = document.create_element("input") else {
        return;
    };
    let Ok(input) = element.dyn_into::<web_sys::HtmlInputElement>() else {
        return;
    };
    input.set_type("file");
    input.set_accept(accept);
    input.set_id("grove-file-input");
    input.style().set_property("display", "none").ok();
    if let Some(body) = document.body() {
        let _ = body.append_child(&input);
    }

    let picker = input.clone();
    let on_change = Closure::<dyn FnMut()>::new(move || {
        let input = picker.clone();
        let Some(files) = input.files() else {
            return;
        };
        let Some(file) = files.get(0) else {
            return;
        };
        let name = file.name();
        match kind {
            PickKind::Texture => {
                let promise = file.array_buffer();
                wasm_bindgen_futures::spawn_local(async move {
                    if let Ok(value) = wasm_bindgen_futures::JsFuture::from(promise).await {
                        let bytes = js_sys::Uint8Array::new(&value).to_vec();
                        PICKED.with(|slot| {
                            slot.borrow_mut().push(Picked::Texture { name, bytes });
                        });
                        repaint();
                    }
                });
            }
            PickKind::Scene | PickKind::Library => {
                let library = matches!(kind, PickKind::Library);
                let promise = file.text();
                wasm_bindgen_futures::spawn_local(async move {
                    if let Ok(value) = wasm_bindgen_futures::JsFuture::from(promise).await
                        && let Some(text) = value.as_string()
                    {
                        PICKED.with(|slot| {
                            slot.borrow_mut().push(if library {
                                Picked::IndividualLibrary { name, text }
                            } else {
                                Picked::Scene { name, text }
                            });
                        });
                        repaint();
                    }
                });
            }
        }
        // Remove the input after the picker closes so the page stays clean.
        let cleanup = input.clone();
        let _ = cleanup;
    });
    input.set_onchange(Some(on_change.as_ref().unchecked_ref()));
    on_change.forget();
    input.click();
}

fn repaint() {
    REPAINT.with(|slot| {
        if let Some(ctx) = slot.borrow().as_ref() {
            ctx.request_repaint();
        }
    });
}

#[derive(Clone, Copy)]
enum PickKind {
    Scene,
    Texture,
    Library,
}

// IndexedDB store for captured individuals, with a localStorage fallback. The
// same functions mirror every write into localStorage so a reload restores the
// library even when IndexedDB is blocked (private windows, old browsers).
#[wasm_bindgen::prelude::wasm_bindgen(inline_js = r#"
const GROVE_IDB_DB = 'grove_individuals_db';
const GROVE_IDB_STORE = 'individuals';
const GROVE_LS_KEY = 'grove_individuals_library_v1';
function groveLsRead() {
  try { return JSON.parse(window.localStorage.getItem(GROVE_LS_KEY) || '{}') || {}; }
  catch (e) { return {}; }
}
function groveLsWrite(map) {
  try { window.localStorage.setItem(GROVE_LS_KEY, JSON.stringify(map)); return true; }
  catch (e) { return false; }
}
function groveOpenDb() {
  return new Promise((resolve, reject) => {
    let request;
    try { request = window.indexedDB.open(GROVE_IDB_DB, 1); }
    catch (e) { reject(e); return; }
    request.onupgradeneeded = () => {
      const db = request.result;
      if (!db.objectStoreNames.contains(GROVE_IDB_STORE)) {
        db.createObjectStore(GROVE_IDB_STORE, { keyPath: 'name' });
      }
    };
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error || new Error('IndexedDB open failed'));
    request.onblocked = () => reject(new Error('IndexedDB blocked'));
  });
}
async function groveIdbRows() {
  const db = await groveOpenDb();
  try {
    return await new Promise((resolve, reject) => {
      const tx = db.transaction(GROVE_IDB_STORE, 'readonly');
      const request = tx.objectStore(GROVE_IDB_STORE).getAll();
      request.onsuccess = () => resolve(request.result || []);
      request.onerror = () => reject(request.error || new Error('IndexedDB read failed'));
    });
  } finally {
    try { db.close(); } catch (e) {}
  }
}
export function grove_idb_load() {
  return (async () => {
    let rows = [];
    try { rows = await groveIdbRows(); } catch (e) { rows = []; }
    const map = groveLsRead();
    if (rows.length === 0) {
      const keys = Object.keys(map);
      return JSON.stringify(keys.map((key) => [key, map[key]]));
    }
    if (Object.keys(map).length === 0) {
      const mirror = {};
      for (const row of rows) { mirror[row.name] = row.json; }
      groveLsWrite(mirror);
    }
    return JSON.stringify(rows.map((row) => [row.name, row.json]));
  })();
}
export function grove_idb_put(name, json) {
  return (async () => {
    const map = groveLsRead();
    map[name] = json;
    groveLsWrite(map);
    try {
      const db = await groveOpenDb();
      try {
        await new Promise((resolve, reject) => {
          const tx = db.transaction(GROVE_IDB_STORE, 'readwrite');
          tx.objectStore(GROVE_IDB_STORE).put({ name, json });
          tx.oncomplete = () => resolve();
          tx.onerror = () => reject(tx.error || new Error('IndexedDB write failed'));
          tx.onabort = () => reject(tx.error || new Error('IndexedDB write aborted'));
        });
      } finally {
        try { db.close(); } catch (e) {}
      }
    } catch (e) {}
    return true;
  })();
}
export function grove_idb_remove(name) {
  return (async () => {
    const map = groveLsRead();
    delete map[name];
    groveLsWrite(map);
    try {
      const db = await groveOpenDb();
      try {
        await new Promise((resolve, reject) => {
          const tx = db.transaction(GROVE_IDB_STORE, 'readwrite');
          tx.objectStore(GROVE_IDB_STORE).delete(name);
          tx.oncomplete = () => resolve();
          tx.onerror = () => reject(tx.error || new Error('IndexedDB delete failed'));
        });
      } finally {
        try { db.close(); } catch (e) {}
      }
    } catch (e) {}
    return true;
  })();
}
"#)]
extern "C" {
    #[wasm_bindgen(js_name = grove_idb_load)]
    fn grove_idb_load() -> js_sys::Promise;
    #[wasm_bindgen(js_name = grove_idb_put)]
    fn grove_idb_put(name: &str, json: &str) -> js_sys::Promise;
    #[wasm_bindgen(js_name = grove_idb_remove)]
    fn grove_idb_remove(name: &str) -> js_sys::Promise;
}

/// Start loading the captured individuals from IndexedDB (localStorage
/// fallback). The JSON arrives through [`take_loaded_individuals`] on a later
/// frame.
pub fn load_individual_library() {
    wasm_bindgen_futures::spawn_local(async move {
        if let Ok(value) = wasm_bindgen_futures::JsFuture::from(grove_idb_load()).await
            && let Some(text) = value.as_string()
        {
            LOADED_INDIVIDUALS.with(|slot| *slot.borrow_mut() = Some(text));
            repaint();
        }
    });
}

/// Take the loaded individuals JSON, when the store answered since the last
/// call. Each item is `[name, json]`.
pub fn take_loaded_individuals() -> Option<String> {
    LOADED_INDIVIDUALS.with(|slot| slot.borrow_mut().take())
}

/// Save one captured individual to IndexedDB and the localStorage fallback.
pub fn store_individual(name: &str, json: &str) {
    let name = name.to_owned();
    let json = json.to_owned();
    wasm_bindgen_futures::spawn_local(async move {
        let _ = wasm_bindgen_futures::JsFuture::from(grove_idb_put(&name, &json)).await;
    });
}

/// Remove one captured individual from IndexedDB and the localStorage fallback.
pub fn remove_individual(name: &str) {
    let name = name.to_owned();
    wasm_bindgen_futures::spawn_local(async move {
        let _ = wasm_bindgen_futures::JsFuture::from(grove_idb_remove(&name)).await;
    });
}

/// Open the browser file picker for a scene JSON file.
pub fn pick_scene_file() {
    pick_file(".json,application/json", PickKind::Scene);
}

/// Open the browser file picker for a texture image.
pub fn pick_texture_file() {
    pick_file("image/png,image/jpeg", PickKind::Texture);
}

/// Open the browser file picker for an exported individuals library file.
pub fn pick_individual_library_file() {
    pick_file(".json,application/json", PickKind::Library);
}

/// Take every file the browser picker returned since the last call.
pub fn take_picked() -> Vec<Picked> {
    PICKED.with(|slot| std::mem::take(&mut *slot.borrow_mut()))
}

/// Save bytes through the browser download flow. Returns the file name.
pub fn download(name: &str, mime: &str, bytes: &[u8]) -> Result<(), String> {
    let window = web_sys::window().ok_or("The browser window is not available.")?;
    let document = window
        .document()
        .ok_or("The browser document is not available.")?;
    let array = js_sys::Uint8Array::from(bytes);
    let parts = js_sys::Array::new();
    parts.push(&array.buffer());
    let options = web_sys::BlobPropertyBag::new();
    options.set_type(mime);
    let blob = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &options)
        .map_err(|e| format!("Cannot make the download blob: {e:?}"))?;
    let url = web_sys::Url::create_object_url_with_blob(&blob)
        .map_err(|e| format!("Cannot make the download link: {e:?}"))?;
    let element = document
        .create_element("a")
        .map_err(|e| format!("Cannot make the download link: {e:?}"))?;
    let anchor = element
        .dyn_into::<web_sys::HtmlAnchorElement>()
        .map_err(|_| "Cannot make the download link.".to_owned())?;
    anchor.set_href(&url);
    anchor.set_download(name);
    anchor.click();
    let _ = web_sys::Url::revoke_object_url(&url);
    Ok(())
}

/// The browser-side node shader check. It runs the shared Rust shader code in
/// the wasm build: preset round trip, evaluation, the live preview pixels and
/// the export report. Returns a JSON line with `ok` true or an `error`.
pub fn shader_smoke_check() -> String {
    use crate::tree::shader::{ShadeContext, ShaderGraph, ShaderTarget};
    let run = || -> Result<String, String> {
        let ctx = ShadeContext::default();
        let mut preset_nodes = 0usize;
        for target in ShaderTarget::ALL {
            let graph = ShaderGraph::preset(target);
            graph.validate()?;
            let text = graph.to_json()?;
            let back = ShaderGraph::from_json(&text)?;
            if graph != back {
                return Err(format!("{target:?} graph did not round trip"));
            }
            let result = graph.evaluate(&ctx);
            if result.base_color.iter().any(|c| !c.is_finite()) {
                return Err(format!("{target:?} graph gave a non-finite colour"));
            }
            preset_nodes += graph.nodes.len();
        }
        let leaf = ShaderGraph::preset(ShaderTarget::Leaf).evaluate(&ctx);
        if leaf.translucency <= 0.1 {
            return Err("leaf preset has no translucency".to_owned());
        }
        let snow = ShaderGraph::preset(ShaderTarget::Snow).evaluate(&ctx);
        if snow.snow <= 0.1 {
            return Err("snow preset has no cover".to_owned());
        }
        // The software preview path is shared by the browser billboard bake
        // and the fallback preview. Change a node and the pixels must change.
        let mut dark = crate::model::Materials::default();
        dark.shaders.set(
            ShaderTarget::Bark,
            ShaderGraph::from_values(
                ShaderTarget::Bark,
                Some([0.05, 0.05, 0.05]),
                Some(0.9),
                None,
            ),
        );
        let mut bright = crate::model::Materials::default();
        bright.shaders.set(
            ShaderTarget::Bark,
            ShaderGraph::from_values(
                ShaderTarget::Bark,
                Some([0.95, 0.25, 0.12]),
                Some(0.25),
                None,
            ),
        );
        let entry = crate::presets::find_builtin("oak")
            .ok_or_else(|| "the oak preset is missing".to_owned())?;
        let tree = crate::generator::generate(&entry.params);
        let a = crate::preview::render_tree_materials(&tree, &dark, 64, 64, tree.bounds);
        let b = crate::preview::render_tree_materials(&tree, &bright, 64, 64, tree.bounds);
        let preview_pixels_changed = a
            .pixels()
            .zip(b.pixels())
            .filter(|(left, right)| left.0 != right.0)
            .count();
        if preview_pixels_changed < 20 {
            return Err(format!(
                "the shader preview changed only {preview_pixels_changed} pixels"
            ));
        }
        let exact =
            ShaderGraph::from_values(ShaderTarget::Bark, Some([0.3, 0.5, 0.2]), Some(0.35), None)
                .export_report([0.5; 3], 0.0);
        if !exact.exportable || !exact.dropped.is_empty() {
            return Err("an exact graph must export without drops".to_owned());
        }
        let baked = ShaderGraph::preset(ShaderTarget::Bark).export_report([0.4, 0.3, 0.2], 0.0);
        if baked.exportable || baked.dropped.is_empty() {
            return Err("a baked graph must list its drops".to_owned());
        }
        Ok(serde_json::json!({
            "ok": true,
            "preset_nodes": preset_nodes,
            "preview_pixels_changed": preview_pixels_changed,
            "baked_drops": baked.dropped.len(),
            "bark_sample": dark.bark_shader_look().map(|look| look.base_color),
        })
        .to_string())
    };
    match run() {
        Ok(text) => text,
        Err(error) => serde_json::json!({ "ok": false, "error": error }).to_string(),
    }
}

/// Browser smoke check for the versioned plant graph: two engines, stable
/// element ids, organ attachments, mesh output and legacy graph migration.
#[wasm_bindgen::prelude::wasm_bindgen(js_name = "grove_plant_graph_smoke_test")]
pub fn plant_graph_smoke_test() -> String {
    crate::tree::plant_graph::plant_graph_smoke_report()
}

/// Browser smoke check for the composable organ library: all organ kinds have
/// definitions, parameters, material slots and real geometry.
#[wasm_bindgen::prelude::wasm_bindgen(js_name = "grove_organ_library_smoke_test")]
pub fn organ_library_smoke_test() -> String {
    crate::tree::organs::organ_library_smoke_report()
}

/// Browser smoke check for data-driven species descriptors: create a custom
/// species, save it to JSON, reopen, share, migrate v1 and prepare a mixed
/// ecosystem entry.
#[wasm_bindgen::prelude::wasm_bindgen(js_name = "grove_species_descriptor_smoke_test")]
pub fn species_descriptor_smoke_test() -> String {
    crate::tree::species_def::species_descriptor_smoke_report()
}

/// Browser smoke check for the specialised morphology engines: every engine
/// builds a valid graph and distinct mesh, is stable for its seed, changes
/// with the seed and variation, and round-trips its graph through JSON.
#[wasm_bindgen::prelude::wasm_bindgen(js_name = "grove_morphology_engines_smoke_test")]
pub fn morphology_engines_smoke_test() -> String {
    crate::tree::morphology::morphology_smoke_report()
}

/// Browser smoke check for the unified authoring workspaces: author a plant,
/// save the species, place it in an ecosystem, edit it there and export it,
/// all through the same code the Authoring workspace window runs.
#[wasm_bindgen::prelude::wasm_bindgen(js_name = "grove_authoring_smoke_test")]
pub fn authoring_smoke_test() -> String {
    crate::tree::authoring::authoring_smoke_report()
}

/// Browser export of the reusable species trait check. The browser species
/// smoke test calls `grove_traits_smoke_test()` and reads the JSON back.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(js_name = "grove_traits_smoke_test")]
pub fn traits_smoke_test() -> String {
    crate::tree::traits::traits_smoke_report()
}

/// Browser export of the node shader check. The browser test calls
/// `grove_shader_smoke_test()` on the wasm module and reads the JSON back.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(js_name = "grove_shader_smoke_test")]
pub fn shader_smoke_test() -> String {
    shader_smoke_check()
}

/// Browser smoke check for the whole species library. The browser test calls
/// `grove_species_library_smoke_test()` on the wasm module and reads the JSON
/// back: every species builds a mesh, builds a real leaf mesh and draws a
/// non-blank software thumbnail in the browser build.
#[wasm_bindgen::prelude::wasm_bindgen(js_name = "grove_species_library_smoke_test")]
pub fn species_library_smoke_test() -> String {
    crate::tree::library::smoke_report()
}

/// Browser smoke check for the Branch editor overrides. The browser test
/// calls `grove_branch_overrides_smoke_test()` on the wasm module and reads
/// the JSON summary back.
#[wasm_bindgen::prelude::wasm_bindgen(js_name = "grove_branch_overrides_smoke_test")]
pub fn branch_overrides_smoke_test() -> String {
    crate::tree::overrides::smoke_report()
}

/// Browser smoke check for the Leaf mesh editor. The browser test calls
/// `grove_leaf_mesh_smoke_test()` on the wasm module and reads the JSON
/// summary back.
#[wasm_bindgen::prelude::wasm_bindgen(js_name = "grove_leaf_mesh_smoke_test")]
pub fn leaf_mesh_smoke_test() -> String {
    crate::tree::leaf_shape::smoke_report()
}

/// Browser smoke check for the procedural habit controls: gravity droop,
/// wind-swept lean and the five clipped forms. The browser test calls
/// `grove_habit_smoke_test()` on the wasm module and reads the JSON back.
#[wasm_bindgen::prelude::wasm_bindgen(js_name = "grove_habit_smoke_test")]
pub fn habit_smoke_test() -> String {
    crate::tree::habit::smoke_report()
}

/// Browser smoke check for competition over time: deterministic thinning,
/// survivor space, forest.json survival and shade, GLB and software preview
/// differences, and 8 m tile reuse when one tree age changes. The browser
/// test calls `grove_competition_smoke_test()` on the wasm module.
#[wasm_bindgen::prelude::wasm_bindgen(js_name = "grove_competition_smoke_test")]
pub fn competition_smoke_test() -> String {
    crate::tree::competition::smoke_report()
}

/// Browser smoke check for the soil and water fields: deterministic field,
/// shallow and dry ground smaller with thinned leaves, forest.json per-tree
/// soil, GLB and software preview differences. The browser test calls
/// `grove_soil_smoke_test()` on the wasm module.
#[wasm_bindgen::prelude::wasm_bindgen(js_name = "grove_soil_smoke_test")]
pub fn soil_smoke_test() -> String {
    crate::tree::soil::smoke_report()
}

/// Browser smoke check for snow load: zero in summer and at season amount 0,
/// real droop and leaf thinning in winter, software preview difference, GLB
/// extras and OBJ comment carrying the weight. The browser test calls
/// `grove_snow_smoke_test()` on the wasm module.
#[wasm_bindgen::prelude::wasm_bindgen(js_name = "grove_snow_smoke_test")]
pub fn snow_smoke_test() -> String {
    crate::tree::snow::smoke_report()
}

/// Browser smoke check for the lighting and look controls: the browser test
/// calls `grove_look_smoke_test()`.
#[wasm_bindgen::prelude::wasm_bindgen(js_name = "grove_look_smoke_test")]
pub fn look_smoke_test() -> String {
    crate::tree::look::smoke_report()
}

/// Browser smoke check for ground-cover painting: the same brush adds and
/// erases ground species with falloff, and the strokes round-trip through
/// `forest.json`. The browser test calls `grove_ground_paint_smoke_test()`.
#[wasm_bindgen::prelude::wasm_bindgen(js_name = "grove_ground_paint_smoke_test")]
pub fn ground_paint_smoke_test() -> String {
    crate::tree::paint::ground_paint_smoke_report()
}

/// Browser smoke check for streaming large forests: only visible tiles are
/// resident, camera moves enter and leave tiles, and a small edit touches one
/// tile. The browser test calls `grove_streaming_smoke_test()`.
#[wasm_bindgen::prelude::wasm_bindgen(js_name = "grove_streaming_smoke_test")]
pub fn streaming_smoke_test() -> String {
    crate::tree::streaming::smoke_report()
}

/// Browser smoke check for the ecosystem timeline: a 50-year scrub of a mixed
/// preset is deterministic with growth, seed fall and die-off. The browser
/// test calls `grove_timeline_smoke_test()`.
#[wasm_bindgen::prelude::wasm_bindgen(js_name = "grove_timeline_smoke_test")]
pub fn timeline_smoke_test() -> String {
    crate::tree::timeline::smoke_report()
}

// ---------------------------------------------------------------------------
// Browser smoke-test exports for the Individuals library. `tests/
// browser_individuals_smoke.mjs` calls these on the built wasm module, reloads
// the page, and calls the verify step. They use the same IndexedDB bridge,
// individual JSON and library functions as the app.
// ---------------------------------------------------------------------------

/// Build two real captured individuals and store them in IndexedDB (and its
/// localStorage mirror). Returns JSON: `{ ok, saved: [names] }`.
#[wasm_bindgen::prelude::wasm_bindgen(js_name = "grove_individuals_smoke_save")]
pub async fn individuals_smoke_save() -> String {
    use crate::tree::individual::IndividualFile;
    let mut names = Vec::new();
    for (id, label, name, seed) in [
        ("oak", "English Oak", "Smoke oak", 17u64),
        ("birch", "Silver Birch", "Smoke birch", 23u64),
    ] {
        let Some(preset) = crate::presets::find_builtin(id) else {
            return serde_json::json!({ "ok": false, "error": format!("missing preset {id}") })
                .to_string();
        };
        let mut params = preset.params.clone();
        params.seed = seed;
        let individual = IndividualFile::capture(
            name,
            Some(id.to_owned()),
            label,
            seed,
            Some(36.0),
            crate::tree::growth::default_lifespan(),
            1.0,
            crate::tree::growth::GrowthStage::Young,
            0.25,
            1.0,
            params,
            crate::model::Materials::default(),
        );
        match individual.to_json() {
            Ok(json) => {
                let _ =
                    wasm_bindgen_futures::JsFuture::from(grove_idb_put(&individual.name, &json))
                        .await;
                names.push(individual.name);
            }
            Err(error) => {
                return serde_json::json!({ "ok": false, "error": error }).to_string();
            }
        }
    }
    serde_json::json!({ "ok": true, "saved": names }).to_string()
}

async fn smoke_rows() -> Result<Vec<(String, String)>, String> {
    let value = wasm_bindgen_futures::JsFuture::from(grove_idb_load())
        .await
        .map_err(|error| format!("IndexedDB load failed: {error:?}"))?;
    let text = value
        .as_string()
        .ok_or_else(|| "IndexedDB load returned no text".to_owned())?;
    serde_json::from_str::<Vec<(String, String)>>(&text)
        .map_err(|error| format!("IndexedDB rows are not valid JSON: {error}"))
}

/// After the page reload: list, open, rename, place, export/import and delete
/// the stored individuals through the same functions the app uses, then read
/// the store again. Returns JSON with each step's result.
#[wasm_bindgen::prelude::wasm_bindgen(js_name = "grove_individuals_smoke_verify")]
pub async fn individuals_smoke_verify() -> String {
    use crate::tree::individual::{IndividualFile, IndividualLibrary};
    let run = async {
        let rows = smoke_rows().await?;
        let mut individuals: Vec<IndividualFile> = rows
            .iter()
            .filter_map(|(_, json)| IndividualFile::from_json(json).ok())
            .collect();
        individuals.sort_by(|a, b| {
            a.name
                .to_ascii_lowercase()
                .cmp(&b.name.to_ascii_lowercase())
        });
        let listed: Vec<String> = individuals.iter().map(|item| item.name.clone()).collect();
        if !listed.iter().any(|name| name == "Smoke oak")
            || !listed.iter().any(|name| name == "Smoke birch")
        {
            return Err(format!("reload list is missing entries: {listed:?}"));
        }

        // Open: build the same scene the Open button loads.
        let opened = individuals
            .iter()
            .find(|item| item.name == "Smoke oak")
            .cloned()
            .ok_or("Smoke oak is not listed")?;
        let scene = opened.to_scene();
        let opened_seed = scene.params.seed;
        let opened_age = opened.age;
        let opened_stage = opened.stage;

        // Rename: remove the old row and store the new row, like the app.
        let mut renamed = opened.clone();
        renamed.set_name("Smoke oak renamed");
        let _ = wasm_bindgen_futures::JsFuture::from(grove_idb_remove(&opened.name)).await;
        let json = renamed.to_json()?;
        let _ = wasm_bindgen_futures::JsFuture::from(grove_idb_put(&renamed.name, &json)).await;
        let renamed_rows = smoke_rows().await?;
        let renamed_list: Vec<String> = renamed_rows
            .iter()
            .filter_map(|(_, json)| IndividualFile::from_json(json).ok())
            .map(|item| item.name)
            .collect();

        // Place back: the same species entry the Place button adds.
        let placed = individuals
            .iter()
            .find(|item| item.name == "Smoke birch")
            .cloned()
            .ok_or("Smoke birch is not listed")?;
        let mut definition = crate::species::SpeciesFile::from_plant(
            placed.name.clone(),
            &placed.params,
            &placed.materials,
        );
        definition.variation = crate::species::Variation::default();
        definition.stage = placed.stage;
        definition.stage_blend = placed.stage_blend;
        definition.lifespan = placed.lifespan;
        definition.growth_rate = placed.growth_rate;
        let entry = crate::tree::forest::ForestSpecies::from_definition(definition, 1.0);
        let placed_name = entry.label("Current tree");
        let placed_share = entry.share;

        // Whole-library file export and import.
        let library = IndividualLibrary::from_individuals(&individuals);
        let library_file = library.to_json()?;
        let reimported = IndividualLibrary::from_json(&library_file)?;
        let library_count = reimported.individuals.len();

        // Delete the renamed row and read the store one last time.
        let _ = wasm_bindgen_futures::JsFuture::from(grove_idb_remove(&renamed.name)).await;
        let final_rows = smoke_rows().await?;
        let final_list: Vec<String> = final_rows
            .iter()
            .filter_map(|(_, json)| IndividualFile::from_json(json).ok())
            .map(|item| item.name)
            .collect();

        Ok::<serde_json::Value, String>(serde_json::json!({
            "ok": true,
            "listed": listed,
            "opened": {
                "name": opened.name,
                "seed": opened_seed,
                "age": opened_age,
                "stage": format!("{opened_stage:?}"),
                "params_form": format!("{:?}", scene.params.form),
            },
            "renamed_list": renamed_list,
            "placed": { "name": placed_name, "share": placed_share },
            "library_file": { "bytes": library_file.len(), "count": library_count },
            "final_list": final_list,
        }))
    };
    match run.await {
        Ok(value) => value.to_string(),
        Err(error) => serde_json::json!({ "ok": false, "error": error }).to_string(),
    }
}

// ---------------------------------------------------------------------------
// Browser smoke-test exports for Batch 11: AO and normal bakes, the extended
// shader palette and per-LOD materials. `tests/browser_batch11_smoke.mjs`
// calls these on the built wasm module.
// ---------------------------------------------------------------------------

/// Browser checks for AO and normal bakes in the browser build.
#[wasm_bindgen::prelude::wasm_bindgen(js_name = "grove_bakes_smoke_test")]
pub fn bakes_smoke_test() -> String {
    use crate::model::Wind;
    use crate::tree::bake::{self, BakeSettings};
    use crate::tree::scene::SceneFile;
    let mut failed: Vec<String> = Vec::new();
    let mut materials = crate::model::Materials::default();
    materials.bark_bump = 0.85;
    materials.leaf_normal = 0.8;
    materials.bakes = BakeSettings {
        ao: true,
        normal_map: true,
        resolution: 64,
        strength: 0.8,
    };
    let mut scene = SceneFile::new(Default::default(), materials, Wind::default(), 2, 1.0);
    scene.mode = crate::tree::forest::SceneMode::SingleTree;
    let mut tree = crate::tree::generator::generate_level_with_materials(
        &scene.params,
        0,
        scene.growth,
        &scene.materials,
    );
    crate::tree::generator::bake_tree(&mut tree, &scene.materials);
    let ao_min = tree
        .bark
        .ao
        .iter()
        .chain(tree.leaves.ao.iter())
        .copied()
        .fold(1.0f32, f32::min);
    if tree.bark.ao.is_empty() {
        failed.push("bark AO is empty".to_owned());
    }
    if tree.leaves.ao.is_empty() || ao_min >= 0.999 {
        failed.push(format!("vertex AO missing: min {ao_min}"));
    }
    if tree.bark.colors.iter().any(|c| {
        (c[0] - 1.0).abs() > 1e-4 || (c[1] - 1.0).abs() > 1e-4 || (c[2] - 1.0).abs() > 1e-4
    }) {
        failed.push("bark AO colours were multiplied in place".to_owned());
    }
    let bark_png = bake::bark_normal_map(&scene.materials, 64);
    let leaf_png = bake::leaf_normal_map(&scene.materials, 64);
    if bark_png.len() < 100 || leaf_png.len() < 100 {
        failed.push("normal map PNG is empty".to_owned());
    }
    let (doc, _bin) = match crate::export::gltf::build_gltf(&tree, &scene.materials, None, "tree") {
        Ok(pair) => pair,
        Err(error) => {
            failed.push(format!("glTF build failed: {error}"));
            (serde_json::json!({}), Vec::new())
        }
    };
    if doc["materials"][0].get("normalTexture").is_none()
        || doc["materials"][1].get("normalTexture").is_none()
    {
        failed.push("glTF materials have no normalTexture".to_owned());
    }
    if doc["meshes"][0]["primitives"][0]["attributes"]
        .get("COLOR_0")
        .is_none()
    {
        failed.push("glTF bark has no baked COLOR_0".to_owned());
    }
    serde_json::json!({
        "ok": failed.is_empty(),
        "failed": failed,
        "ao_min": ao_min,
        "bark_ao": tree.bark.ao.len(),
        "leaf_ao": tree.leaves.ao.len(),
        "bark_png_bytes": bark_png.len(),
        "leaf_png_bytes": leaf_png.len(),
    })
    .to_string()
}

/// Browser checks for the extended shader palette and export report.
#[wasm_bindgen::prelude::wasm_bindgen(js_name = "grove_shader_depth_smoke_test")]
pub fn shader_depth_smoke_test() -> String {
    use crate::tree::shader::{RampStop, ShadeContext, ShaderGraph, ShaderNodeKind, ShaderTarget};
    let mut failed: Vec<String> = Vec::new();
    let kinds = ShaderNodeKind::ALL.len();
    if kinds != 24 {
        failed.push(format!("expected 24 node kinds, got {kinds}"));
    }
    let mut graph = ShaderGraph::new(ShaderTarget::Bark);
    graph.nodes.clear();
    graph.links.clear();
    graph.next_id = 1;
    let ao = graph.add_node(
        ShaderNodeKind::AmbientOcclusion { strength: 1.0 },
        [0.0, 0.0],
    );
    let random = graph.add_node(ShaderNodeKind::ObjectRandom { offset: 0.0 }, [0.0, 140.0]);
    let height = graph.add_node(
        ShaderNodeKind::HeightGradient {
            min_m: 0.0,
            max_m: 8.0,
        },
        [0.0, 280.0],
    );
    let ramp = graph.add_node(
        ShaderNodeKind::ColorRamp {
            stops: vec![
                RampStop {
                    position: 0.0,
                    color: [0.08, 0.06, 0.04],
                },
                RampStop {
                    position: 0.6,
                    color: [0.32, 0.22, 0.14],
                },
                RampStop {
                    position: 1.0,
                    color: [0.52, 0.42, 0.30],
                },
            ],
        },
        [220.0, 200.0],
    );
    let bump = graph.add_node(
        ShaderNodeKind::Bump {
            strength: 0.8,
            distance: 4.0,
        },
        [220.0, 40.0],
    );
    let output = graph.add_node(ShaderNodeKind::Output, [700.0, 0.0]);
    let _ = graph.link(ao, 0, ramp, 0);
    let _ = graph.link(random, 0, ramp, 1);
    let _ = graph.link(height, 0, ramp, 2);
    let _ = graph.link(ao, 0, bump, 0);
    let _ = graph.link(height, 0, bump, 1);
    let _ = graph.link(ramp, 0, bump, 2);
    let _ = graph.link(ramp, 0, output, 0);
    let _ = graph.link(bump, 0, output, 2);
    graph.tidy_layout();
    if let Err(error) = graph.validate() {
        failed.push(format!("graph invalid: {error}"));
    }
    let ctx = ShadeContext {
        uv: [0.3, 0.6],
        height: 0.4,
        height_m: 4.0,
        ao: 0.5,
        random: 0.25,
        normal: [0.2, 0.95, 0.1],
        snow: 1.0,
        fallback: [0.5, 0.4, 0.3],
        ..ShadeContext::default()
    };
    let dark = graph.evaluate(&ShadeContext { ao: 0.1, ..ctx });
    let light = graph.evaluate(&ShadeContext { ao: 1.0, ..ctx });
    if (dark.base_color[0] - light.base_color[0]).abs() < 0.01 {
        failed.push("AO input did not change the colour".to_owned());
    }
    let report = graph.export_report([0.4, 0.3, 0.2], 0.0);
    if report.summary.trim().is_empty() {
        failed.push("export report summary is empty".to_owned());
    }
    let text = graph.to_json().expect("graph json");
    let back = ShaderGraph::from_json(&text).expect("graph back");
    if back.nodes.len() != graph.nodes.len() || back.links != graph.links {
        failed.push("graph did not round-trip".to_owned());
    }
    serde_json::json!({
        "ok": failed.is_empty(),
        "failed": failed,
        "kinds": kinds,
        "exact_nodes": report.exact_nodes.len(),
        "baked_nodes": report.dropped.len(),
        "ao_dark": dark.base_color,
        "ao_light": light.base_color,
        "summary": report.summary,
    })
    .to_string()
}

/// Browser checks for per-LOD materials in the browser build.
#[wasm_bindgen::prelude::wasm_bindgen(js_name = "grove_lod_materials_smoke_test")]
pub fn lod_materials_smoke_test() -> String {
    use crate::model::Wind;
    use crate::tree::lod_materials::LodBakeSource;
    use crate::tree::scene::SceneFile;
    let mut failed: Vec<String> = Vec::new();
    let mut materials = crate::model::Materials::default();
    materials.bakes.ao = true;
    materials.bakes.normal_map = true;
    materials.bakes.resolution = 64;
    let level1 = materials.lod_material_mut(1);
    level1.bark_color = Some([0.16, 0.10, 0.06]);
    level1.leaf_color = Some([0.10, 0.26, 0.08]);
    level1.roughness = Some(0.82);
    level1.leaf_cards = Some(1);
    level1.bake_source = LodBakeSource::Lod0;
    materials.lod_material_mut(0).billboard_tint = Some([0.55, 0.55, 0.55]);
    let mut scene = SceneFile::new(Default::default(), materials, Wind::default(), 2, 1.0);
    scene.mode = crate::tree::forest::SceneMode::SingleTree;
    scene.params.leaf_cards = 3;
    let lods = crate::tree::generator::generate_lods_with_materials(
        &scene.params,
        3,
        scene.growth,
        &scene.materials,
    );
    let plain = crate::tree::generator::generate_lods(&scene.params, 3);
    let leaf_verts = |mesh: &crate::mesh::TreeMesh| mesh.leaves.positions.len();
    if leaf_verts(&lods[1]) >= leaf_verts(&plain[1]) {
        failed.push("LOD 1 leaf cards did not thin".to_owned());
    }
    let resolved = scene.materials.for_lod(1);
    if (resolved.bark_color[0] - 0.16).abs() > 1e-4 {
        failed.push("LOD 1 bark colour did not resolve".to_owned());
    }
    if resolved.lod_materials.len() != 0 {
        failed.push("resolved LOD copy kept the override table".to_owned());
    }
    let record = scene.materials.lod_record(1);
    let json = serde_json::to_value(&record).expect("lod record json");
    if (json["roughness"].as_f64().unwrap_or(0.0) - 0.82).abs() > 1e-4 {
        failed.push("lod record lost roughness".to_owned());
    }
    if lods[1].leaves.ao.is_empty() {
        failed.push("LOD 1 has no AO bake".to_owned());
    }
    let (doc, _bin) = match crate::export::gltf::build_gltf(&lods[1], &resolved, None, "lod1") {
        Ok(pair) => pair,
        Err(error) => {
            failed.push(format!("LOD 1 glTF failed: {error}"));
            (serde_json::json!({}), Vec::new())
        }
    };
    let rough = doc["materials"][0]["pbrMetallicRoughness"]["roughnessFactor"]
        .as_f64()
        .unwrap_or(0.0);
    if (rough - 0.82).abs() > 1e-4 {
        failed.push(format!("LOD 1 glTF roughness is {rough}"));
    }
    if doc["materials"][0].get("normalTexture").is_none() {
        failed.push("LOD 1 glTF has no normal texture".to_owned());
    }
    let billboard = scene.materials.billboard_materials();
    if (billboard.leaf_color[0] - scene.materials.leaf_color[0]).abs() < 1e-4 {
        failed.push("billboard tint did not apply".to_owned());
    }
    serde_json::json!({
        "ok": failed.is_empty(),
        "failed": failed,
        "lod1_leaves": leaf_verts(&lods[1]),
        "plain_lod1_leaves": leaf_verts(&plain[1]),
        "lod1_roughness": rough,
        "bark_color": resolved.bark_color,
    })
    .to_string()
}

// ---------------------------------------------------------------------------
// Browser smoke-test exports for Batch 12, item 1: the wind and growth bakes
// in the browser export. `tests/browser_wind_bake_smoke.mjs` calls this on the
// built wasm module, captures the downloaded files and reads the clips back.
// ---------------------------------------------------------------------------

/// Run the browser wind and growth bakes through the real download path and
/// read the clip names, channel counts and `extras.grove` blocks back from the
/// same glTF builder the export uses.
#[wasm_bindgen::prelude::wasm_bindgen(js_name = "grove_wind_growth_bake_smoke_test")]
pub fn wind_growth_bake_smoke_test() -> String {
    use crate::export::growth_bake::{GrowthAge, GrowthBake};
    use crate::export::job::{ExportInput, ExportKind};
    use crate::export::wind_bake::WindBake;
    use crate::model::Wind;
    use crate::tree::forest::ForestParams;
    let mut failed: Vec<String> = Vec::new();
    let mut materials = crate::model::Materials::default();
    materials.bark_texture.clear();
    materials.leaf_texture.clear();
    let params = crate::model::TreeParams::default();
    let tree = crate::tree::generator::generate_level_with_materials(&params, 0, 1.0, &materials);
    let bones = tree.skeleton.bones.len();
    let wind = Wind::default();
    let wind_bake = WindBake {
        enabled: true,
        seconds: 2.0,
        fps: 30,
    };
    let growth_bake = GrowthBake {
        enabled: true,
        seconds: 2.0,
        years_per_second: None,
    };
    let growth_age = GrowthAge {
        lifespan: 400.0,
        growth_rate: 1.0,
        end_age: None,
        years_per_second: None,
    };
    let make_input = |name: &str, forest: Option<ForestParams>| ExportInput {
        folder: Default::default(),
        name: name.to_owned(),
        tree: tree.clone(),
        lods: vec![tree.clone()],
        billboard: None,
        materials: materials.clone(),
        wind: wind.clone(),
        wind_bake,
        growth_bake,
        growth_age,
        cast_shadow: false,
        billboard_planes: params.billboard_planes,
        billboard_views: 1,
        billboard_atlas_size: 1024,
        growth: 1.0,
        forest,
        forest_lod: 0,
        forest_shared: false,
        forest_variation: Default::default(),
        params: params.clone(),
        ground_props: Default::default(),
    };

    // The same builder the browser export calls: read clip names and channels.
    let (doc, _bin) = match crate::export::gltf::build_gltf_scene_with_animations_and_age(
        &tree,
        None,
        &materials,
        None,
        "LOD0",
        &wind,
        &wind_bake,
        params.seed,
        &growth_bake,
        &growth_age,
    ) {
        Ok(pair) => pair,
        Err(error) => {
            failed.push(format!("glTF build failed: {error}"));
            (serde_json::json!({}), Vec::new())
        }
    };
    let animations = doc["animations"].as_array().cloned().unwrap_or_default();
    let names: Vec<String> = animations
        .iter()
        .filter_map(|clip| clip["name"].as_str().map(str::to_owned))
        .collect();
    let channels = |name: &str| -> usize {
        animations
            .iter()
            .find(|clip| clip["name"].as_str() == Some(name))
            .and_then(|clip| clip["channels"].as_array())
            .map_or(0, |channels| channels.len())
    };
    let wind_channels = channels("wind");
    let growth_channels = channels("growth");
    if !names.iter().any(|name| name == "wind") || !names.iter().any(|name| name == "growth") {
        failed.push(format!("expected wind and growth clips, got {names:?}"));
    }
    if wind_channels != bones {
        failed.push(format!(
            "wind has {wind_channels} channels for {bones} bones"
        ));
    }
    if growth_channels != bones {
        failed.push(format!(
            "growth has {growth_channels} channels for {bones} bones"
        ));
    }
    let wind_extra = doc["extras"]["grove"]["wind"].clone();
    let growth_extra = doc["extras"]["grove"]["growth"].clone();
    if (wind_extra["seconds"].as_f64().unwrap_or(0.0) - 2.0).abs() > 1e-4
        || wind_extra["fps"].as_u64() != Some(30)
    {
        failed.push(format!("extras.grove.wind is {wind_extra}"));
    }
    if growth_extra["end_year"].as_f64().unwrap_or(0.0) <= 0.0 {
        failed.push(format!("extras.grove.growth is {growth_extra}"));
    }
    let wind_clip_extra = animations
        .iter()
        .find(|clip| clip["name"].as_str() == Some("wind"))
        .map(|clip| clip["extras"]["grove"]["wind"].clone())
        .unwrap_or(serde_json::Value::Null);
    if wind_clip_extra["keys"].as_u64() != Some(wind_bake.key_count() as u64) {
        failed.push(format!("wind clip extras are {wind_clip_extra}"));
    }

    // Real browser downloads through the Output row path.
    let single = make_input("grove_wind_growth", None);
    let log_single = crate::web_export::run_export(&single, vec![ExportKind::Gltf]);
    if log_single.iter().any(|(_, line)| line.contains("Bake:")) {
        failed.push(format!("single tree log dropped a bake: {log_single:?}"));
    }
    let forest_params = ForestParams {
        count: 20,
        width: 20.0,
        depth: 20.0,
        spacing: 0.0,
        cluster_strength: 0.0,
        seed: 7,
        ..ForestParams::default()
    }
    .clamped();
    let forest = make_input("grove_wind_growth_forest", Some(forest_params));
    let log_forest = crate::web_export::run_export(&forest, vec![ExportKind::Gltf]);
    let forest_wind_drop = log_forest
        .iter()
        .any(|(warn, line)| *warn && line.starts_with("Bake:") && line.contains("drop wind bake"));
    if !forest_wind_drop {
        failed.push(format!(
            "forest glTF did not drop the wind bake with a reason: {log_forest:?}"
        ));
    }
    let obj = make_input("grove_wind_growth_obj", None);
    let log_obj = crate::web_export::run_export(&obj, vec![ExportKind::Obj]);
    let obj_wind_drop = log_obj
        .iter()
        .any(|(_, line)| line.contains("drop wind bake"));
    let obj_growth_drop = log_obj
        .iter()
        .any(|(_, line)| line.contains("drop growth bake"));
    if !obj_wind_drop || !obj_growth_drop {
        failed.push(format!(
            "OBJ row did not drop both bakes with reasons: {log_obj:?}"
        ));
    }
    let collect = |log: &[(bool, String)]| -> Vec<String> {
        log.iter().map(|(_, line)| line.clone()).collect()
    };
    serde_json::json!({
        "ok": failed.is_empty(),
        "failed": failed,
        "bones": bones,
        "names": names,
        "wind_channels": wind_channels,
        "growth_channels": growth_channels,
        "wind_keys": wind_bake.key_count(),
        "growth_keys": growth_bake.key_count(),
        "extras_wind": wind_extra,
        "extras_growth": growth_extra,
        "clip_wind_extra": wind_clip_extra,
        "single_name": "grove_wind_growth.glb",
        "forest_name": "forest.glb",
        "log_single": collect(&log_single),
        "log_forest": collect(&log_forest),
        "log_obj": collect(&log_obj),
    })
    .to_string()
}

// ---------------------------------------------------------------------------
// Browser smoke-test export for Batch 12, item 2: the instanced LOD
// crossfade. `tests/browser_lod_fade_smoke.mjs` calls this on the built wasm
// module: the same Rust plan code the browser viewport draws with must put a
// tree inside the band in two LOD groups with complementary weights, keep it
// in one group outside, keep the draw-call count at one call per material
// part, and give the hard-switch plan when LOD fade is 0.
// ---------------------------------------------------------------------------

/// Check the forest LOD crossfade plan in the browser build: the fade band
/// sits inside the 12 percent hysteresis edges, a tree inside the band is
/// drawn at both LOD levels with weights that add up to one, a tree outside
/// it at one level, the draw calls stay flat, and fade 0 is the hard switch.
#[wasm_bindgen::prelude::wasm_bindgen(js_name = "grove_lod_fade_smoke_test")]
pub fn lod_fade_smoke_test() -> String {
    use crate::tree::forest::{
        ForestCamera, ForestParams, ForestScene, ForestSpecies, GroupPlan, INSTANCE_BYTES,
        LOD_FADE_MAX, LOD_HYSTERESIS, lod_fade_targets, single_lod_fade_targets,
    };
    use glam::Vec3;

    let mut failed: Vec<String> = Vec::new();
    let params = crate::model::TreeParams::default();
    let switch = params.lod_switch;
    let billboard = crate::lod::billboard_screen_size(4);
    let cap = 1usize;

    // The band on the fine side of level 1 toward level 0: both levels,
    // complementary weights, and the hard switch at fade 0.
    let threshold = switch[0];
    let edge = threshold * (1.0 + LOD_HYSTERESIS);
    let width = threshold * LOD_FADE_MAX;
    let middle = edge - width * 0.5;
    let (targets, count) = lod_fade_targets(1, middle, switch, billboard, cap, false, LOD_FADE_MAX);
    let both_levels = count == 2 && targets[0].0 == 1 && targets[1].0 == 0;
    if !both_levels {
        failed.push(format!("inside band gave {count} targets"));
    }
    let weights_sum = targets[0].1 + (-targets[1].1);
    let weights_ok = targets[0].1 > 0.0
        && targets[0].1 < 1.0
        && targets[1].1 < 0.0
        && targets[1].1 > -1.0
        && (weights_sum - 1.0).abs() < 1e-5;
    if !weights_ok {
        failed.push(format!(
            "band weights are {} and {}",
            targets[0].1, targets[1].1
        ));
    }
    let (zero, zero_count) = lod_fade_targets(1, middle, switch, billboard, cap, false, 0.0);
    let fade_zero_hard = zero_count == 1 && zero[0] == (1, 1.0);
    if !fade_zero_hard {
        failed.push(format!("fade 0 gave {zero_count} targets"));
    }
    let (_, nan_count) = lod_fade_targets(1, middle, switch, billboard, cap, false, f32::NAN);
    if nan_count != 1 {
        failed.push("a NaN fade did not fall back to the hard switch".to_owned());
    }
    let (clamped, huge_count) = lod_fade_targets(1, middle, switch, billboard, cap, false, 10.0);
    if huge_count != 2 || clamped[..2] != targets[..2] {
        failed.push("a huge fade did not clamp to the hysteresis width".to_owned());
    }
    let (_, outside_count) = lod_fade_targets(
        1,
        edge - width - 1e-4,
        switch,
        billboard,
        cap,
        false,
        LOD_FADE_MAX,
    );
    if outside_count != 1 {
        failed.push("outside the band a tree drew two groups".to_owned());
    }
    // The single-tree preview uses the same dissolve band, centred on the
    // switch size.
    let (single, single_targets) =
        single_lod_fade_targets(1, threshold * 0.95, switch, 4, LOD_FADE_MAX);
    if single_targets != 2 || single[0].0 != 1 || single[1].0 != 0 {
        failed.push(format!(
            "the single-tree preview gave {single_targets} targets"
        ));
    }

    // A small 4-tree stand of one species capped at LOD 1, no billboards.
    let forest = |fade: f32| ForestParams {
        count: 4,
        width: 4.0,
        depth: 1.0,
        jitter: 0.0,
        spacing: 0.0,
        cluster_strength: 0.0,
        seed: 5,
        lod_fade: fade,
        species: vec![ForestSpecies {
            name: "test".to_owned(),
            share: 100.0,
            scale_min: 1.0,
            scale_max: 1.0,
            lod: 1,
            billboards: false,
            ..ForestSpecies::default()
        }],
        ..ForestParams::default()
    };
    let eye_at = |z: f32| Vec3::new(0.0, 4.0, z);
    let start = ForestCamera::new(eye_at(34.0), 45.0, &params, 4);
    let mut fade_scene = ForestScene::build(&params, &forest(LOD_FADE_MAX), 1.0, &start, None);
    let far = ForestCamera::new(eye_at(40.0), 45.0, &params, 4);
    fade_scene.relevel(&far);

    let inside_trees = |plan: &[GroupPlan]| -> usize {
        plan.iter()
            .filter(|group| group.species != usize::MAX)
            .map(|group| group.fades.iter().filter(|fade| **fade < 0.0).count())
            .sum()
    };
    let mut band_inside = 0usize;
    let mut band_eye = None;
    let mut outside_eye = None;
    let mut z = 40.0f32;
    while z > 4.0 {
        let eye = eye_at(z);
        let camera = ForestCamera::new(eye, 45.0, &params, 4);
        fade_scene.relevel(&camera);
        let plan = fade_scene.group_plan(eye);
        let inside = inside_trees(&plan);
        if inside > band_inside {
            band_inside = inside;
            band_eye = Some(eye);
        }
        if inside == 0
            && outside_eye.is_none()
            && plan
                .iter()
                .filter(|group| group.species != usize::MAX)
                .all(|group| group.level <= 1 && group.instances.len() == 4)
        {
            outside_eye = Some(eye);
        }
        z -= 0.05;
    }
    if band_inside < 2 {
        failed.push(format!(
            "the sweep crossed no fade band with trees in it: best {band_inside}"
        ));
    }

    // Inside the band: each tree in it has one entry at its own level and one
    // at the neighbour level, the weights add up to one, and the whole stand
    // stays in two groups and four draw calls however many trees blend.
    let mut band_entries = 0usize;
    let mut band_groups = 0usize;
    let mut draw_calls_inside = 0usize;
    let mut instance_bytes_inside = 0usize;
    let mut flat_draw_calls = false;
    let mut weights_per_tree = false;
    if let Some(eye) = band_eye {
        // Run the stored levels from the far camera to the band camera again,
        // so the hysteresis history is the same as on the way in.
        fade_scene.relevel(&far);
        let camera = ForestCamera::new(eye, 45.0, &params, 4);
        fade_scene.relevel(&camera);
        let plan = fade_scene.group_plan(eye);
        let inside = inside_trees(&plan);
        band_inside = inside;
        let groups: Vec<&GroupPlan> = plan
            .iter()
            .filter(|group| group.species != usize::MAX)
            .collect();
        band_groups = groups.len();
        band_entries = groups.iter().map(|group| group.instances.len()).sum();
        let mut per_tree: Vec<Vec<(usize, f32)>> = vec![Vec::new(); 4];
        for group in &groups {
            for (index, entry) in group.instances.iter().enumerate() {
                if let Some(list) = per_tree.get_mut(entry.index as usize) {
                    list.push((group.level, group.fades[index]));
                }
            }
        }
        weights_per_tree = per_tree.iter().all(|list| match list.len() {
            1 => list[0].1 == 1.0,
            2 => {
                let (a, b) = (list[0], list[1]);
                a.0.abs_diff(b.0) == 1
                    && ((a.1 > 0.0 && b.1 < 0.0) || (b.1 > 0.0 && a.1 < 0.0))
                    && (a.1.abs() + b.1.abs() - 1.0).abs() < 1e-5
            }
            _ => false,
        });
        if !weights_per_tree {
            failed.push("a tree in the band did not get two complementary LOD weights".to_owned());
        }
        let report = fade_scene.perf_report(eye);
        draw_calls_inside = report.draw_calls;
        instance_bytes_inside = report.instance_bytes;
        flat_draw_calls = band_groups == 2
            && report.draw_calls == band_groups * 2
            && report.draw_calls * 2 <= report.draw_calls_one_per_tree;
        if !flat_draw_calls {
            failed.push(format!(
                "{} draw calls for {} trees in {} groups (one call per tree would be {})",
                report.draw_calls, report.trees, band_groups, report.draw_calls_one_per_tree
            ));
        }
        if report.instance_bytes != (4 + inside) * INSTANCE_BYTES {
            failed.push(format!(
                "{} instance bytes for {} trees inside the band",
                report.instance_bytes, inside
            ));
        }
    } else {
        failed.push("no camera inside a fade band".to_owned());
    }

    // Outside every band: one group per tree, weight 1, and the fade scene
    // builds exactly the hard-switch plan.
    let mut draw_calls_outside = 0usize;
    let mut groups_outside = 0usize;
    let mut hard_plan_outside = false;
    if let Some(eye) = outside_eye {
        let camera = ForestCamera::new(eye, 45.0, &params, 4);
        let fade_out = ForestScene::build(&params, &forest(LOD_FADE_MAX), 1.0, &camera, None);
        let hard_out = ForestScene::build(&params, &forest(0.0), 1.0, &camera, None);
        let fade_plan = fade_out.group_plan(eye);
        let hard_plan = hard_out.group_plan(eye);
        let fade_report = fade_out.perf_report(eye);
        let hard_report = hard_out.perf_report(eye);
        draw_calls_outside = fade_report.draw_calls;
        groups_outside = fade_report.groups;
        hard_plan_outside = inside_trees(&fade_plan) == 0
            && fade_plan == hard_plan
            && fade_report.draw_calls == hard_report.draw_calls
            && fade_report.groups == hard_report.groups
            && fade_report.instance_bytes == 4 * INSTANCE_BYTES;
        if !hard_plan_outside {
            failed.push("outside the band the fade plan is not the hard-switch plan".to_owned());
        }
    } else {
        failed.push("no camera outside the fade bands".to_owned());
    }

    serde_json::json!({
        "ok": failed.is_empty(),
        "failed": failed,
        "both_levels": both_levels,
        "weights_ok": weights_ok,
        "weights_sum": weights_sum,
        "fade_zero_hard": fade_zero_hard,
        "single_tree_targets": single_targets,
        "band_inside": band_inside,
        "band_entries": band_entries,
        "band_groups": band_groups,
        "weights_per_tree": weights_per_tree,
        "flat_draw_calls": flat_draw_calls,
        "draw_calls_inside": draw_calls_inside,
        "instance_bytes_inside": instance_bytes_inside,
        "draw_calls_outside": draw_calls_outside,
        "groups_outside": groups_outside,
        "hard_plan_outside": hard_plan_outside,
        "lod_fade_max": LOD_FADE_MAX,
        "hysteresis": LOD_HYSTERESIS,
        "instance_bytes": INSTANCE_BYTES,
    })
    .to_string()
}

// ---------------------------------------------------------------------------
// Browser smoke-test export for Batch 12, item 3: the GPU season blend.
// `tests/browser_season_blend_smoke.mjs` calls this on the built wasm module.
// ---------------------------------------------------------------------------

/// Check the season blend data the browser viewport shader receives in the
/// wind uniform: the mid-blend colours, leaf density and snow equal the CPU
/// season Amount reference at 0.5, the blend is active below 1 and off at 1,
/// and a scene at blend 0.5 previews the mix while its settled season stays
/// the chosen one (what glTF export writes).
#[wasm_bindgen::prelude::wasm_bindgen(js_name = "grove_season_blend_smoke_test")]
pub fn season_blend_smoke_test() -> String {
    use crate::tree::season::{
        Season, SeasonBlend, season_colours, seasonal_leaf_density, seasonal_snow,
    };
    let mut failed: Vec<String> = Vec::new();
    let materials = crate::model::Materials::default();
    let mut scene = crate::tree::scene::SceneFile::new(
        crate::model::TreeParams::default(),
        materials.clone(),
        crate::model::Wind::default(),
        1,
        1.0,
    );
    scene.season = Season::Winter;
    scene.season_amount = 1.0;
    scene.season_blend = 0.5;
    scene.season_blend_seconds = 1.5;
    let base_leaf = materials.leaf_color;
    let base_bark = materials.bark_color;
    let palette = materials.season_colors.clone();
    let blend = SeasonBlend::new(
        base_leaf,
        base_bark,
        &palette,
        Season::Autumn,
        Season::Winter,
        1.0,
        0.5,
    );
    let look = blend.look();
    let (leaf, bark) = season_colours(base_leaf, base_bark, &palette, Season::Winter, 0.5);
    let density = seasonal_leaf_density(1.0, Season::Winter, 0.5);
    let snow = seasonal_snow(Season::Winter, 0.5);
    let colour_error = look
        .leaf
        .iter()
        .zip(leaf.iter())
        .chain(look.bark.iter().zip(bark.iter()))
        .map(|(a, b)| (a - b).abs())
        .fold(0.0f32, f32::max);
    let density_error = (look.leaf_density - density).abs();
    let snow_error = (look.snow - snow).abs();
    if colour_error > 1e-5 {
        failed.push(format!(
            "mid-blend leaf and bark colours differ from the CPU mix by {colour_error}"
        ));
    }
    if density_error > 1e-5 {
        failed.push(format!(
            "mid-blend leaf density differs from the CPU mix by {density_error}"
        ));
    }
    if snow_error > 1e-5 {
        failed.push(format!(
            "mid-blend snow differs from the CPU mix by {snow_error}"
        ));
    }
    if !blend.is_active() {
        failed.push("the blend at 0.5 is not active".to_owned());
    }
    let settled_blend = SeasonBlend::new(
        base_leaf,
        base_bark,
        &palette,
        Season::Autumn,
        Season::Winter,
        1.0,
        1.0,
    );
    if settled_blend.is_active() {
        failed.push("the blend at 1.0 is still active".to_owned());
    }
    let settled = scene.seasonal_materials();
    let preview = scene.preview_scene();
    let preview_materials = preview.seasonal_materials();
    let expected_preview = season_colours(base_leaf, base_bark, &palette, Season::Winter, 0.5).0;
    if settled.leaf_color == preview_materials.leaf_color {
        failed.push("the preview blend did not change the preview leaf colour".to_owned());
    }
    if (preview_materials.leaf_color[0] - expected_preview[0]).abs() > 1e-5
        || (preview_materials.leaf_color[1] - expected_preview[1]).abs() > 1e-5
        || (preview_materials.leaf_color[2] - expected_preview[2]).abs() > 1e-5
    {
        failed.push("the preview blend leaf colour is not the 0.5 mix".to_owned());
    }
    if preview.season_blend_seconds != 1.5 || preview.season_blend < 1.0 - 1e-4 {
        failed.push("the preview scene did not carry the blend fields".to_owned());
    }
    if (preview.season_amount - 0.5).abs() > 1e-5 {
        failed.push("the preview scene amount is not the 0.5 mix".to_owned());
    }
    let saved = scene.to_json().unwrap_or_default();
    let back = crate::tree::scene::SceneFile::from_json(&saved).ok();
    let round_trip = back.is_some_and(|back| {
        back.season == Season::Winter
            && (back.season_blend - 0.5).abs() < 1e-6
            && (back.season_blend_seconds - 1.5).abs() < 1e-6
    });
    if !round_trip {
        failed.push("scene JSON did not round-trip the blend fields".to_owned());
    }
    serde_json::json!({
        "ok": failed.is_empty(),
        "failed": failed,
        "colour_error": colour_error,
        "density_error": density_error,
        "snow_error": snow_error,
        "settled_leaf": settled.leaf_color,
        "preview_leaf": preview_materials.leaf_color,
        "expected_preview_leaf": expected_preview,
        "mid_leaf_density": look.leaf_density,
        "mid_snow": look.snow,
        "active_at_half": blend.is_active(),
        "active_at_one": settled_blend.is_active(),
        "round_trip": round_trip,
    })
    .to_string()
}

/// Height fog smoke report for the browser build: the shared `Look` fog
/// formula (optical depth, height falloff, distance cap, sun warming and the
/// preview copy). `tests/browser_fog_smoke.mjs` calls this and compares the
/// numbers with the desktop test in `tests/fog.rs`.
#[wasm_bindgen::prelude::wasm_bindgen(js_name = "grove_fog_smoke_test")]
pub fn fog_smoke_test() -> String {
    crate::tree::look::fog_smoke_report()
}

/// Real geometry relief smoke report for the browser build: leaf vein
/// strips, the LOD switch, bark displacement bounds and the scene, species
/// and preset round trips. `tests/browser_relief_smoke.mjs` calls this and
/// compares the numbers with the desktop test in `tests/geometry_relief.rs`.
#[wasm_bindgen::prelude::wasm_bindgen(js_name = "grove_relief_smoke_test")]
pub fn relief_smoke_test() -> String {
    crate::tree::relief::relief_smoke_report()
}
