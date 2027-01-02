//! Draw the real Grove interface with no window and no surface.
//!
//! The same [`crate::ui::build`] function the window uses runs in an
//! `egui::Context`, is tessellated, and is drawn by `egui_wgpu::Renderer` into
//! an offscreen texture. The texture is copied back to an image.

use crate::app::{AppState, Panel, UiOptions};
use crate::gpu;
use crate::renderer::DisplayMode;
use crate::theme::{self, Theme, ThemeMode};
use crate::ui;
use eframe::egui;
use eframe::egui_wgpu;
use eframe::wgpu;
use image::RgbaImage;

/// What the offscreen image shows.
#[derive(Clone, Debug)]
pub struct RenderOptions {
    pub theme: ThemeMode,
    pub width: u32,
    pub height: u32,
    pub preset: String,
    pub lod: u32,
    pub texture: Option<String>,
    pub file_path: String,
    pub mode: DisplayMode,
    /// Overrides the scene materials, so a test can prove a colour reaches the
    /// renderer.
    pub materials: Option<crate::tree::model::Materials>,
    /// The right column's page to show, by name. `None` keeps Materials.
    pub page: Option<String>,
    /// The sub-tab of the Materials page to show, by name.
    pub material_tab: Option<String>,
    /// Run the Bakes group's Bake action before the image is drawn, so the
    /// progress lines are in the image.
    pub bake_now: bool,
    /// LOD level selected in the LOD materials group of the Materials panel.
    pub lod_material_level: Option<usize>,
    /// Whether the File menu is open in the image.
    pub file_menu: bool,
    /// How far the right column's page starts scrolled.
    pub scroll: f32,
    /// Whether the depth-based ambient occlusion pass is on in the image.
    pub ao: bool,
    /// Show the Back group with its own colour, so the review image proves it.
    pub back_own: bool,
    /// The back spacing the image starts with, in metres.
    pub back_spacing: Option<f32>,
    /// Fill the Rules page with two rules, so the review image shows them.
    pub demo_rules: bool,
    /// The zone the Properties panel shows.
    pub zone: usize,
    /// How far the Properties panel starts scrolled.
    pub properties_scroll: f32,
    /// Turn gravity on, so the review image shows the droop.
    pub gravity: bool,
    /// Turn the pruning on at this height, in metres. 0 keeps it off.
    pub prune_height: f32,
    /// Gravity droop for the image, 0 keeps it off.
    pub habit_droop: f32,
    /// Wind-swept lean for the image, 0 keeps it off.
    pub habit_wind: f32,
    /// Wind sweep direction in degrees.
    pub habit_wind_direction: f32,
    /// Clipped habit form: none, pollard, hedge, ball, cone or cube.
    pub habit_clip: Option<String>,
    /// Clip height in metres.
    pub habit_height: Option<f32>,
    /// Clip radius in metres.
    pub habit_radius: Option<f32>,
    /// Open the node settings under the node graph.
    pub settings: bool,
    /// Open the Wind panel, so the image shows every wind control.
    pub wind_panel: bool,
    /// The wind clock time the image shows, in seconds.
    pub wind_time: f32,
    /// A gusty setting, so the pose image shows the tree in a strong wind.
    pub gust: bool,
    /// Start the image in Forest mode, so the switch and the forest stats show.
    pub forest: bool,
    /// Use heightfield ground and density scatter, so the Forest panel shows
    /// every group of settings in one image.
    pub forest_demo: bool,
    /// A species file to load into the plant before the image is drawn.
    pub species: Option<String>,
    /// Open the Global properties window, so the species list is in the image.
    pub species_window: bool,
    /// Open the Species browser window with thumbnails, search and preview.
    pub species_browser: bool,
    /// Pre-fill the Species browser search text before the image is drawn.
    pub species_search: Option<String>,
    /// Pick the Species browser group filter by id or label.
    pub species_group: Option<String>,
    /// Pick the Species browser family filter by family name.
    pub species_family: Option<String>,
    /// Apply a built-in species library id before the image is drawn.
    pub species_library: Option<String>,
    /// Start with the Branch tool active.
    pub branch_tool: bool,
    /// Pick this branch or leaf cluster for the Branch editor.
    pub branch_pick: Option<(crate::tree::overrides::OverrideTarget, u32)>,
    /// Hide the picked branch or leaf cluster.
    pub branch_hide: bool,
    /// Move the picked branch or leaf cluster, in metres.
    pub branch_offset: Option<[f32; 3]>,
    /// Scale the picked branch or leaf cluster.
    pub branch_scale: Option<f32>,
    /// Leaf shape id or label swapped onto the picked leaf cluster.
    pub branch_leaf_shape: Option<String>,
    /// Open the Leaf mesh editor window.
    pub leaf_editor: bool,
    /// Start the editor drawing from a built-in leaf shape, by name.
    pub leaf_preset: Option<String>,
    /// Start the editor drawing from the review star outline.
    pub leaf_drawn: bool,
    /// Pick a leaf texture preset: species, classic, veined, gold or frost.
    pub leaf_texture: Option<String>,
    /// Apply the editor drawing to the current species before the image.
    pub leaf_apply: bool,
    /// Show two saved shapes in the editor library list before the image.
    pub leaf_demo_library: bool,
    /// Open the Plant architecture window before the image.
    pub plant_arch: bool,
    /// Open the Plant architecture window on this tab: graph, organs or species.
    pub plant_arch_tab: Option<String>,
    /// Attach the flower, fruit and surface detail demo modules in the image.
    pub organ_demo: bool,
    /// Create and save a custom species descriptor before the image.
    pub custom_species_demo: bool,
    /// Place the demo custom species in a mixed forest with Oak.
    pub mixed_forest_demo: bool,
    /// Open the unified authoring workspace before the image.
    pub authoring: bool,
    /// Open the authoring workspace on this tab: studio, designer, graph,
    /// organs or ecosystem.
    pub authoring_tab: Option<String>,
    /// Run the authoring workflow demo before the image: save the species,
    /// place three instances and edit the species through one of them.
    pub authoring_demo: bool,
    /// Turn on the sculpt tool, add a few dabs and show the brush ring.
    pub sculpt: bool,
    /// Sculpt brush mode for the image: push_pull, smooth, pinch or inflate.
    pub sculpt_mode: Option<String>,
    /// Load a named variation preset before the image is drawn.
    pub variation_preset: Option<String>,
    /// Show the variation ranges and controls from this species.
    pub variation: Option<crate::species::Variation>,
    /// Override the seed mode: fixed or random per plant.
    pub seed_mode: Option<crate::species::SeedMode>,
    /// The individual index the image shows.
    pub variation_index: u64,
    /// Show a row of four individuals of one species in the viewport.
    pub variation_row: bool,
    /// Open the small Variation window with every control in the image.
    pub variation_window: bool,
    /// Mixed-forest species entries shown in the Forest panel and viewport.
    pub forest_species: Vec<crate::tree::forest::ForestSpecies>,
    /// Cluster strength override for a forest image.
    pub forest_cluster: Option<f32>,
    /// Cluster patch size override for a forest image.
    pub forest_cluster_size: Option<f32>,
    /// Tilt override for a forest image.
    pub forest_tilt: Option<f32>,
    /// LOD crossfade band override for a forest image, 0 to 0.12.
    pub forest_lod_fade: Option<f32>,
    /// Density override for a forest image.
    pub forest_density: Option<f32>,
    /// Spacing override for a forest image.
    pub forest_spacing: Option<f32>,
    /// Forest area width override.
    pub forest_width: Option<f32>,
    /// Forest area depth override.
    pub forest_depth: Option<f32>,
    /// Forest tree count override.
    pub forest_count: Option<u32>,
    /// Forest scatter seed override.
    pub forest_seed: Option<u64>,
    /// Forest base age in years override.
    pub forest_age: Option<f32>,
    /// Competition over time applied to the forest before the image is drawn.
    pub competition: Option<crate::tree::competition::Competition>,
    /// Soil and water field applied to the forest before the image is drawn.
    pub soil: Option<crate::tree::soil::SoilWater>,
    /// Snow load applied to the plant before the image is drawn.
    pub snow: Option<crate::tree::snow::SnowLoad>,
    /// Show saved demo presets in the library list.
    pub preset_library: bool,
    /// Load a reusable library preset by name before the image is drawn.
    pub library_preset: Option<String>,
    /// The export folder the atlas bake writes to.
    pub export_folder: Option<String>,
    /// Bake the forest atlas before the image is drawn and open its window.
    pub atlas_preview: bool,
    /// Season shown in the image, by name: spring, summer, autumn or winter.
    pub season: Option<crate::tree::season::Season>,
    /// Season blend amount, 0 to 1.
    pub season_amount: Option<f32>,
    /// GPU season blend for the viewport, 0 (previous season) to 1 (settled).
    pub season_blend: Option<f32>,
    /// Seconds a season change takes to animate in the viewport.
    pub season_blend_seconds: Option<f32>,
    /// Open the Season window with the four real-renderer previews.
    pub season_window: bool,
    /// Growth stage shown in the image, by name.
    pub stage: Option<crate::tree::growth::GrowthStage>,
    /// Growth stage blend amount, 0 to 1.
    pub stage_blend: Option<f32>,
    /// Forest stage spread, 0 to 1.
    pub stage_spread: Option<f32>,
    /// Age in years, 0 to the lifespan. Applied after the stage, so it wins
    /// when both are given.
    pub age: Option<f32>,
    /// Forest Age spread: youngest and oldest tree age in years.
    pub age_spread: Option<[f32; 2]>,
    /// Lifespan in years: the age at which the plant reaches Old.
    pub max_age: Option<f32>,
    /// Growth rate: 1 is the standard age curve.
    pub growth_rate: Option<f32>,
    /// Open the Growth window with the five real-renderer previews.
    pub growth_window: bool,
    /// Open the individuals library window. Combine with the demo individuals
    /// so the library list shows real entries with software thumbnails.
    pub individuals_window: bool,
    /// Load an ecosystem preset by name before the image is drawn.
    pub ecosystem_preset: Option<String>,
    /// Density override (plants per 100 square metres) applied after an
    /// ecosystem preset loads.
    pub ecosystem_density: Option<f32>,
    /// Width and depth in metres applied after an ecosystem preset loads.
    pub ecosystem_size: Option<[f32; 2]>,
    /// Open the Live growth window.
    pub live_growth_window: bool,
    /// Apply a live age preview after the first layout pass, so the image
    /// shows the Live preview note and the viewport at that age.
    pub live_edit_age: Option<f32>,
    /// Select these stable forest tree keys before the first pass.
    pub forest_select: Vec<u32>,
    /// Run one selective forest action after the first pass: regrow, swap,
    /// delete or age.
    pub forest_action: Option<String>,
    /// Change the forest sun elevation after the first pass so the second pass
    /// shows the incremental rebuild note and the rebuilt trees.
    pub forest_env_edit: bool,
    /// Change the forest age in years after the first pass, showing the
    /// incremental growth note.
    pub growth_edit_age: Option<f32>,
    /// Ground layer settings applied before the image is drawn.
    pub ground: Option<crate::tree::ground::GroundParams>,
    /// Ground props of the single-tree scene (grass tufts, rocks) applied
    /// before the image is drawn.
    pub ground_props: Option<crate::tree::props::GroundProps>,
    /// Open the Ground props settings rows in the Generation panel.
    pub props_open: bool,
    /// Turn the Paint tool on in a forest image.
    pub paint_active: bool,
    /// Brush settings shown in the Paint section of the Forest panel.
    pub paint_brush: Option<crate::tree::paint::PaintBrush>,
    /// Saved paint strokes applied before the image is drawn.
    pub paint_strokes: Vec<crate::tree::paint::PaintStroke>,
    /// Ground point where the brush ring is drawn, for an image.
    pub paint_cursor: Option<[f32; 2]>,
    /// Real brush stroke made through the app before the image is drawn.
    pub paint_stroke: Vec<[f32; 2]>,
    /// Ground paint review: when the target is Ground, a stroke in
    /// `paint_stroke` paints ground cover and the side panel shows the ground
    /// species picker.
    pub paint_target: Option<crate::tree::paint::PaintTarget>,
    pub ground_paint_species: Option<crate::tree::ground::GroundPlant>,
    /// Streaming and ecosystem timeline settings, applied before the forest
    /// is built for the picture.
    pub streaming: Option<crate::tree::streaming::Streaming>,
    pub timeline: Option<crate::tree::timeline::EcosystemTimeline>,
    /// Override whether the forest preset library is open.
    pub library_open: Option<bool>,
    /// Show the workbench specimen view instead of the editor.
    pub workbench: bool,
    /// Show the Settings screen instead of the editor.
    pub settings_screen: bool,
    /// Apply this settings document before the first frame. Tests and the
    /// settings proof shots use it; the normal window loads its own store.
    pub settings_doc: Option<crate::settings::Settings>,
    /// Settings category the Settings screen opens on.
    pub settings_category: Option<crate::ui::settings_screen::SettingsCategory>,
    /// Search text typed into the Settings search field.
    pub settings_search: String,
    /// Start with the selected Settings category section collapsed.
    pub settings_collapse: bool,
    /// UI scale for the image: 1.0 is 100 %, 1.25 is 125 % type (the same
    /// effect as browser zoom or OS display scaling at 125 %).
    pub type_scale: Option<f32>,
    /// Override the density the image is laid out at.
    pub density: Option<crate::ui::tokens::Density>,
    /// Load a built-in shader preset for this target before drawing.
    pub shader_preset: Option<String>,
    /// Tweak the preset graph values so the review image shows a live shader.
    pub shader_demo: bool,
    /// Open the node Shader window on this target: bark, leaf or snow.
    pub shader_window: Option<String>,
    /// Selected node id in the Shader window.
    pub shader_selected: Option<u32>,
    /// Canvas zoom and pan for the Shader window image.
    pub shader_zoom: Option<f32>,
    pub shader_pan: Option<[f32; 2]>,
    /// Procedural root settings applied before the image is drawn.
    pub roots: Option<crate::model::Roots>,
    /// Environment-aware growth applied to the single tree before drawing.
    pub environment: Option<crate::tree::environment::Environment>,
    /// Environment-aware growth applied to the forest before drawing.
    pub forest_environment: Option<crate::tree::environment::Environment>,
    /// Ecosystem settings applied to the forest before drawing.
    pub ecosystem: Option<crate::tree::ecosystem::Ecosystem>,
    /// Open the Ground cover window in the image.
    pub ground_cover_window: bool,
    /// Camera target override, in world metres.
    pub camera_target: Option<[f32; 3]>,
    /// Camera yaw, in radians.
    pub camera_yaw: Option<f32>,
    /// Camera pitch, in radians.
    pub camera_pitch: Option<f32>,
    /// Camera distance, in metres.
    pub camera_distance: Option<f32>,
    /// Start the first layout pass at this camera distance and then move to
    /// `camera_distance` for the draw pass. The first pass levels the forest
    /// from the farther view, so trees whose screen fraction crossed a LOD
    /// switch on the move are caught inside the crossfade band.
    pub camera_zooms_from: Option<f32>,
    /// Lighting and look applied before the image is drawn.
    pub look: Option<crate::tree::look::Look>,
    /// Leaf vein geometry height override, in metres.
    pub leaf_vein_relief: Option<f32>,
    /// Bark relief height override, in metres.
    pub bark_relief_height: Option<f32>,
    /// Bark subdivision override, 1 to 4.
    pub bark_relief_subdiv: Option<u32>,
    /// Open the Lighting section of the Generation panel.
    pub lighting_open: bool,
    /// Extra display scale factor (the Windows 100% / 125% / 150% setting):
    /// the physical image stays width x height and the interface scales up.
    pub pixels_per_point: Option<f32>,
    /// Start the Roots and Environment area of the Generation panel scrolled
    /// by this many pixels.
    pub generation_scroll: Option<f32>,
    /// Height of the Generation panel, in pixels.
    pub generation_height: Option<f32>,
    /// Start the Forest panel controls scrolled by this many pixels.
    pub forest_controls_scroll: Option<f32>,
    /// Start the Output panel scrolled by this many pixels.
    pub output_scroll: Option<f32>,
    /// Show only the Output panel in the right column (no Materials panel).
    pub output_only: bool,
    /// Width of the right column, in pixels.
    pub right_width: Option<f32>,
    /// Close the Timeline panel, so the viewport is taller.
    pub hide_timeline: bool,
    /// Show or hide the viewport ground grid.
    pub grid: Option<bool>,
    /// Turn the glTF wind bake row on in the Output panel.
    pub export_wind_bake: bool,
    /// Wind clip seconds shown in the Output panel.
    pub export_wind_seconds: Option<f32>,
    /// Wind clip frames per second shown in the Output panel.
    pub export_wind_fps: Option<u32>,
    /// Turn the glTF growth bake row on in the Output panel.
    pub export_growth_bake: bool,
    /// Growth clip seconds shown in the Output panel.
    pub export_growth_seconds: Option<f32>,
    /// Years of life per second of growth clip shown in the Output panel;
    /// 0 spreads the whole life over the clip length.
    pub export_growth_years_per_second: Option<f32>,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            theme: ThemeMode::Dark,
            width: 1440,
            height: 880,
            preset: "oak".to_owned(),
            lod: 3,
            texture: Some("assets/textures/leaf.png".to_owned()),
            file_path: "examples/oak_scene.json".to_owned(),
            mode: DisplayMode::Lit,
            materials: None,
            page: None,
            material_tab: None,
            bake_now: false,
            lod_material_level: None,
            file_menu: false,
            scroll: 0.0,
            ao: false,
            back_own: false,
            back_spacing: None,
            demo_rules: false,
            zone: 0,
            properties_scroll: 0.0,
            gravity: false,
            prune_height: 0.0,
            habit_droop: 0.0,
            habit_wind: 0.0,
            habit_wind_direction: 0.0,
            habit_clip: None,
            habit_height: None,
            habit_radius: None,
            settings: false,
            wind_panel: false,
            wind_time: 0.0,
            gust: false,
            forest: false,
            forest_demo: false,
            forest_count: None,
            forest_seed: None,
            forest_age: None,
            competition: None,
            soil: None,
            snow: None,
            species: None,
            species_window: false,
            species_browser: false,
            species_search: None,
            species_group: None,
            species_family: None,
            species_library: None,
            branch_tool: false,
            branch_pick: None,
            branch_hide: false,
            branch_offset: None,
            branch_scale: None,
            branch_leaf_shape: None,
            leaf_editor: false,
            leaf_preset: None,
            leaf_drawn: false,
            leaf_texture: None,
            leaf_apply: false,
            leaf_demo_library: false,
            plant_arch: false,
            plant_arch_tab: None,
            organ_demo: false,
            custom_species_demo: false,
            mixed_forest_demo: false,
            authoring: false,
            authoring_tab: None,
            authoring_demo: false,
            sculpt: false,
            sculpt_mode: None,
            variation_preset: None,
            variation: None,
            seed_mode: None,
            variation_index: 0,
            variation_row: false,
            variation_window: false,
            forest_species: Vec::new(),
            forest_cluster: None,
            forest_cluster_size: None,
            forest_tilt: None,
            forest_lod_fade: None,
            forest_density: None,
            forest_spacing: None,
            forest_width: None,
            forest_depth: None,
            preset_library: false,
            library_preset: None,
            export_folder: None,
            atlas_preview: false,
            season: None,
            season_amount: None,
            season_blend: None,
            season_blend_seconds: None,
            season_window: false,
            stage: None,
            stage_blend: None,
            stage_spread: None,
            age: None,
            age_spread: None,
            max_age: None,
            growth_rate: None,
            growth_window: false,
            individuals_window: false,
            ecosystem_preset: None,
            ecosystem_density: None,
            ecosystem_size: None,
            live_growth_window: false,
            live_edit_age: None,
            forest_select: Vec::new(),
            forest_action: None,
            forest_env_edit: false,
            growth_edit_age: None,
            ground: None,
            ground_props: None,
            props_open: false,
            paint_active: false,
            paint_brush: None,
            paint_strokes: Vec::new(),
            paint_cursor: None,
            paint_stroke: Vec::new(),
            paint_target: None,
            ground_paint_species: None,
            streaming: None,
            timeline: None,
            library_open: None,
            workbench: false,
            settings_screen: false,
            settings_doc: None,
            settings_category: None,
            settings_search: String::new(),
            settings_collapse: false,
            type_scale: None,
            density: None,
            shader_preset: None,
            shader_demo: false,
            shader_window: None,
            shader_selected: None,
            shader_zoom: None,
            shader_pan: None,
            roots: None,
            environment: None,
            forest_environment: None,
            ecosystem: None,
            ground_cover_window: false,
            camera_target: None,
            camera_yaw: None,
            camera_pitch: None,
            camera_distance: None,
            camera_zooms_from: None,
            look: None,
            leaf_vein_relief: None,
            bark_relief_height: None,
            bark_relief_subdiv: None,
            lighting_open: false,
            pixels_per_point: None,
            generation_scroll: None,
            generation_height: None,
            forest_controls_scroll: None,
            output_scroll: None,
            output_only: false,
            right_width: None,
            hide_timeline: false,
            grid: None,
            export_wind_bake: false,
            export_wind_seconds: None,
            export_wind_fps: None,
            export_growth_bake: false,
            export_growth_seconds: None,
            export_growth_years_per_second: None,
        }
    }
}

/// One rendered interface image and the adapter that drew it.
#[derive(Debug)]
pub struct RenderedUi {
    pub image: RgbaImage,
    pub adapter: String,
    /// The forest atlas baked for the image, when `atlas_preview` was on.
    pub atlas: Option<crate::export::atlas::AtlasView>,
    /// The four season previews drawn for the Season window, when it was open.
    pub season_previews: Vec<(crate::tree::season::Season, RgbaImage)>,
    /// The five stage previews drawn for the Growth window, when it was open.
    pub growth_previews: Vec<(crate::tree::growth::GrowthStage, RgbaImage)>,
    /// The age previews drawn for the Growth window, when it was open.
    pub age_previews: Vec<(f32, RgbaImage)>,
}

/// Draw the interface offscreen at the asked size.
pub fn render(options: &RenderOptions) -> Result<RenderedUi, String> {
    let width = options.width.clamp(1, 8192);
    let height = options.height.clamp(1, 8192);
    let render_state = gpu::headless_render_state()?;
    let info = render_state.adapter.get_info();
    let adapter = format!("{} ({:?}, {:?})", info.name, info.backend, info.device_type);

    let ctx = egui::Context::default();
    let theme = Theme::for_mode(options.theme);
    theme::install_fonts(&ctx);
    theme::apply(&ctx, &theme);
    // A still image has no clock, so a fade-in would be caught half done.
    ctx.all_styles_mut(|style| style.animation_time = 0.0);

    let mut state = AppState::new(
        render_state.clone(),
        UiOptions {
            preset: Some(options.preset.clone()),
            lod_count: options.lod,
            theme: options.theme,
            leaf_texture: options.texture.clone(),
            file_path: options.file_path.clone(),
            wind_strength: 0.55,
        },
    )?;
    // The images show the graph editor at work: a branch tile selected and its
    // settings open.
    state.mode = options.mode;
    if let Some(settings) = &options.settings_doc {
        state.settings = settings.clone();
        state.commit_settings(&ctx);
    }
    state.workbench_open = options.workbench;
    state.settings_open = options.settings_screen;
    if let Some(category) = options.settings_category {
        state.settings_category = category;
    }
    state.settings_search = options.settings_search.clone();
    if options.settings_collapse {
        state.settings_collapsed[state.settings_category.index()] = true;
    }
    if let Some(density) = options.density {
        state.density = density;
        // Force the first frame to rebuild the theme at this density.
        state.applied_density = match density {
            crate::ui::tokens::Density::Dense => crate::ui::tokens::Density::Comfortable,
            crate::ui::tokens::Density::Comfortable => crate::ui::tokens::Density::Dense,
        };
    }
    if let Some(path) = &options.species {
        state.open_species_from(std::path::Path::new(path))?;
    }
    if options.species_window {
        state.scene_window = true;
    }
    if let Some(id) = &options.species_library {
        state.apply_library_species(id);
    }
    state.species_browser_window = options.species_browser;
    if let Some(search) = &options.species_search {
        state.species_search = search.clone();
    }
    if let Some(group) = &options.species_group {
        state.species_group = crate::tree::library::SpeciesGroup::ALL
            .into_iter()
            .find(|entry| {
                entry.id().eq_ignore_ascii_case(group) || entry.label().eq_ignore_ascii_case(group)
            });
    }
    if let Some(family) = &options.species_family {
        state.species_family = Some(family.clone());
    }
    if let Some((target, branch)) = options.branch_pick {
        let pick = crate::tree::overrides::BranchPick::new(target, branch);
        state.branch_pick = Some(pick);
        let hidden = options.branch_hide;
        let offset = options.branch_offset;
        let scale = options.branch_scale;
        let shape = options
            .branch_leaf_shape
            .as_deref()
            .and_then(crate::model::LeafShapeKind::parse);
        if hidden || offset.is_some() || scale.is_some() || shape.is_some() {
            let _ = state.edit_selected_branch(|entry| {
                if hidden {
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
    if options.branch_tool {
        state.set_tool(crate::app::Tool::Branch);
    }
    let open_leaf_editor =
        options.leaf_editor || options.leaf_preset.is_some() || options.leaf_demo_library;
    if open_leaf_editor {
        state.open_leaf_editor();
    }
    if options.leaf_drawn {
        if !state.leaf_editor_open {
            state.refresh_leaf_library();
        }
        state.leaf_editor_open = open_leaf_editor;
        state.leaf_draft = crate::tree::leaf_shape::review_drawn_shape();
        state.leaf_draw_mode = crate::tree::leaf_shape::LeafDrawMode::Edit;
        state.leaf_selected_point = Some(4);
        state.leaf_editor_status.clear();
    }
    if let Some(kind) = options
        .leaf_preset
        .as_deref()
        .and_then(crate::model::LeafShapeKind::parse)
    {
        state.load_leaf_builtin(kind);
    }
    if let Some(texture) = &options.leaf_texture {
        state.set_leaf_texture(texture, true);
    }
    if options.plant_arch
        || options.plant_arch_tab.is_some()
        || options.organ_demo
        || options.custom_species_demo
    {
        let tab = match options.plant_arch_tab.as_deref() {
            Some("organs") | Some("organ") | Some("organ-library") | Some("1") => 1,
            Some("species") | Some("descriptor") | Some("species-descriptor") | Some("2") => 2,
            Some("engines") | Some("morphology") | Some("morphology-engines") | Some("3") => 3,
            Some("graph") | Some("plant-graph") | Some("0") => 0,
            Some(other) => {
                return Err(format!(
                    "--plant-arch-tab needs graph, organs, species or engines, not \"{other}\""
                ));
            }
            None => {
                if options.organ_demo {
                    1
                } else if options.custom_species_demo {
                    2
                } else {
                    0
                }
            }
        };
        state.open_plant_arch(tab);
    }
    if options.organ_demo {
        state.add_demo_organs();
    }
    if options.custom_species_demo {
        state.plant_arch_tab = 2;
        state.plant_arch_species_name = "Garden bluebell".to_owned();
        state.refresh_plant_arch_library();
        state.create_plant_arch_custom_species()?;
        if options.mixed_forest_demo {
            state.use_custom_species_in_mixed_forest()?;
        }
    }
    if options.authoring || options.authoring_tab.is_some() || options.authoring_demo {
        let tab = match options.authoring_tab.as_deref() {
            Some("studio") | Some("species-studio") | Some("species") | Some("0") => 0,
            Some("designer") | Some("plant-designer") | Some("1") => 1,
            Some("graph") | Some("procedural-graph") | Some("2") => 2,
            Some("organs") | Some("organ-builder") | Some("custom-organ-builder") | Some("3") => 3,
            Some("ecosystem") | Some("ecosystem-designer") | Some("4") => 4,
            Some(other) => {
                return Err(format!(
                    "--authoring-tab needs studio, designer, graph, organs or ecosystem, not \"{other}\""
                ));
            }
            None => 0,
        };
        state.open_authoring(tab);
        if options.authoring_demo {
            state.authoring_run_demo()?;
            state.open_authoring(tab);
        }
    }
    if options.leaf_demo_library {
        let mut star = crate::tree::leaf_shape::review_drawn_shape();
        star.name = "Star leaf".to_owned();
        star.texture = "gold".to_owned();
        let mut lance = crate::tree::leaf_shape::CustomLeafShape::from_builtin(
            crate::model::LeafShapeKind::Lance,
        );
        lance.name = "Lance leaf".to_owned();
        lance.smooth = true;
        lance.texture = "frost".to_owned();
        state.leaf_library = vec![star, lance];
    }
    if options.leaf_apply {
        state.apply_leaf_draft();
    }
    if let Some(name) = &options.variation_preset {
        state.refresh_variation_presets();
        state.load_variation_preset(name);
    }
    if options.forest {
        if options.forest_demo {
            let forest = state.forest_mut();
            forest.placement = crate::tree::forest::ScatterMode::Density;
            forest.density = 1.4;
            forest.width = 110.0;
            forest.depth = 90.0;
            forest.spacing = 2.6;
            forest.ground = crate::tree::terrain::GroundKind::Heightfield;
            forest.hill_height = 8.0;
            forest.hill_scale = 46.0;
            forest.slope_max = 34.0;
        }
        let mut requested_age = None;
        {
            let forest = state.forest_mut();
            if !options.forest_species.is_empty() {
                forest.species = options.forest_species.clone();
                for entry in &mut forest.species {
                    if entry.name.trim().is_empty()
                        && let Ok(file) = crate::species::load_any_species_file(
                            std::path::Path::new(entry.species.trim()),
                        )
                    {
                        entry.name = file.name;
                    }
                }
            }
            if let Some(value) = options.forest_cluster {
                forest.cluster_strength = value;
            }
            if let Some(value) = options.forest_cluster_size {
                forest.cluster_size = value;
            }
            if let Some(value) = options.forest_tilt {
                forest.tilt_degrees = value;
            }
            if let Some(value) = options.forest_lod_fade {
                forest.lod_fade = value;
            }
            if let Some(value) = options.forest_density {
                forest.placement = crate::tree::forest::ScatterMode::Density;
                forest.density = value;
            }
            if let Some(value) = options.forest_spacing {
                forest.spacing = value;
            }
            if let Some(value) = options.forest_width {
                forest.width = value;
            }
            if let Some(value) = options.forest_depth {
                forest.depth = value;
            }
            if let Some(env) = options.forest_environment.clone() {
                forest.environment = env;
            }
            if let Some(eco) = options.ecosystem.clone() {
                forest.ecosystem = eco;
            }
            if let Some(count) = options.forest_count {
                forest.count = count.max(1);
            }
            if let Some(seed) = options.forest_seed {
                forest.seed = seed;
            }
            if let Some(age) = options.forest_age {
                forest.age = Some(age);
                // The Forest panel Age slider and rebuild use state.age, so the
                // image matches the age the options ask for.
                requested_age = Some(age);
            }
            if let Some(competition) = options.competition.clone() {
                forest.competition = competition;
            }
            if let Some(soil) = options.soil.clone() {
                forest.soil = soil;
            }
            if let Some(streaming) = options.streaming {
                forest.streaming = streaming;
            }
            if let Some(timeline) = options.timeline {
                forest.timeline = timeline;
            }
            *forest = forest.clamped();
        }
        if let Some(age) = requested_age {
            state.age = Some(age);
        }
        state.set_scene_mode(crate::tree::forest::SceneMode::Forest);
    }
    if let Some(name) = &options.ecosystem_preset {
        state.refresh_ecosystem_presets();
        state.load_ecosystem_preset(name)?;
        if let Some(density) = options.ecosystem_density {
            state.set_forest_area(options.ecosystem_size, density);
        }
    }
    state.live_growth_window = options.live_growth_window;
    if let Some(env) = options.environment.clone() {
        state.set_environment(env);
    }
    if let Some(target) = options.camera_target {
        state.camera.target = glam::Vec3::from_array(target);
    }
    if let Some(yaw) = options.camera_yaw {
        state.camera.yaw = yaw;
    }
    if let Some(pitch) = options.camera_pitch {
        state.camera.pitch = pitch;
    }
    if let Some(distance) = options.camera_zooms_from.or(options.camera_distance) {
        state.camera.distance = distance;
    }
    state.generation_scroll = options.generation_scroll;
    state.forest_controls_scroll = options.forest_controls_scroll;
    if let Some(height) = options.generation_height {
        state.layout.generation_height = height;
    }
    if options.preset_library {
        state.set_demo_library();
        let saved = state
            .library_saved
            .iter()
            .find(|entry| entry.preset.kind == crate::reuse::PresetKind::Forest)
            .map(|entry| entry.preset.clone());
        if let Some(preset) = saved {
            state.load_setup(&preset)?;
        }
    }
    if let Some(name) = &options.library_preset {
        let builtin = crate::reuse::builtin_setups()
            .into_iter()
            .find(|preset| preset.name.eq_ignore_ascii_case(name));
        let saved = state
            .library_saved
            .iter()
            .find(|entry| entry.preset.name.eq_ignore_ascii_case(name))
            .map(|entry| entry.preset.clone());
        if let Some(preset) = builtin.or(saved) {
            state.load_setup(&preset)?;
        } else if let Some(preset) = crate::reuse::builtin_setups()
            .into_iter()
            .find(|preset| preset.name.to_lowercase().contains(&name.to_lowercase()))
        {
            state.load_setup(&preset)?;
        } else {
            return Err(format!("No reusable preset named {name}."));
        }
    }
    if let Some(materials) = &options.materials {
        state.adopt_materials(materials.clone());
    }
    if let Some(target_name) = &options.shader_preset {
        let target = crate::tree::shader::ShaderTarget::parse(target_name).ok_or_else(|| {
            format!("No shader target named {target_name}. Use bark, leaf or snow.")
        })?;
        let mut graph = crate::tree::shader::ShaderGraph::preset(target);
        if options.shader_demo {
            match target {
                crate::tree::shader::ShaderTarget::Bark => {
                    graph.set_values(Some([0.42, 0.31, 0.22]), Some(0.62), Some(0.55))
                }
                crate::tree::shader::ShaderTarget::Leaf => {
                    graph.set_values(Some([0.36, 0.60, 0.22]), Some(0.52), Some(0.45))
                }
                crate::tree::shader::ShaderTarget::Snow => {
                    graph.set_values(Some([0.90, 0.93, 0.98]), Some(0.42), Some(0.0))
                }
            }
        }
        state.materials.shaders.set(target, graph);
        state.shader_target = target;
    }
    if let Some(target_name) = &options.shader_window {
        let target = crate::tree::shader::ShaderTarget::parse(target_name).ok_or_else(|| {
            format!("No shader target named {target_name}. Use bark, leaf or snow.")
        })?;
        state.shader_target = target;
        state.shader_window = true;
    }
    state.shader_selected = options.shader_selected;
    if let Some(zoom) = options.shader_zoom {
        state.shader_zoom = zoom;
    }
    if let Some(pan) = options.shader_pan {
        state.shader_pan = egui::vec2(pan[0], pan[1]);
    }
    if let Some(page) = &options.page {
        match crate::tree::studio::StudioPage::from_label(page) {
            Some(page) => state.studio.page = page,
            None => return Err(format!("No studio page named {page}.")),
        }
    }
    if let Some(tab) = &options.material_tab {
        match crate::tree::studio::MaterialTab::from_label(tab) {
            Some(tab) => state.studio.tab = tab,
            None => return Err(format!("No material tab named {tab}.")),
        }
    }
    state.file_menu_open = options.file_menu;
    state.studio_scroll = options.scroll;
    state.show.ao = options.ao;
    if options.back_own {
        state.studio.back_material = "Own colour".to_owned();
    }
    if let Some(spacing) = options.back_spacing {
        state.studio.back_spacing = spacing;
        state.sync_materials_from_studio();
    }
    state.select_zone(options.zone);
    state.properties_scroll = options.properties_scroll;
    if options.gravity {
        state.params_mut().forces.gravity.on = true;
        state.params_mut().forces.gravity.strength = 0.7;
        state.params_mut().forces.bend.on = true;
        state.params_mut().forces.bend.strength = 0.3;
        state.params_mut().forces.bend.direction = 20.0;
    }
    if options.prune_height > 0.0 {
        state.params_mut().prune.on = true;
        state.params_mut().prune.height = options.prune_height;
        state.params_mut().prune.radius = 0.0;
    }
    if options.habit_droop > 0.0 {
        state.params_mut().habit.gravity_droop = options.habit_droop;
    }
    if options.habit_wind > 0.0 {
        state.params_mut().habit.wind_sweep = options.habit_wind;
    }
    state.params_mut().habit.wind_direction = options.habit_wind_direction;
    if let Some(name) = &options.habit_clip {
        state.params_mut().habit.clip = crate::tree::habit::ClipForm::parse(name)
            .ok_or_else(|| format!("No clipped habit form named {name}."))?;
    }
    if let Some(height) = options.habit_height {
        state.params_mut().habit.clip_height = height;
    }
    if let Some(radius) = options.habit_radius {
        state.params_mut().habit.clip_radius = radius;
    }
    state.timeline.time = options.wind_time.max(0.0);
    state.output_scroll = options.output_scroll;
    if options.output_only {
        state.layout.set_visible(Panel::Materials, false);
        state.layout.set_visible(Panel::Output, true);
    }
    if let Some(width) = options.right_width {
        state.layout.right_width = width.clamp(260.0, 900.0);
    }
    if options.hide_timeline {
        state.layout.set_visible(Panel::Timeline, false);
    }
    if let Some(grid) = options.grid {
        state.show.grid = grid;
    }
    state.export_wind_bake = options.export_wind_bake;
    if let Some(seconds) = options.export_wind_seconds {
        state.export_wind_seconds = seconds;
    }
    if let Some(fps) = options.export_wind_fps {
        state.export_wind_fps = fps;
    }
    state.export_growth_bake = options.export_growth_bake;
    if let Some(seconds) = options.export_growth_seconds {
        state.export_growth_seconds = seconds;
    }
    if let Some(rate) = options.export_growth_years_per_second {
        state.export_growth_years_per_second = rate;
    }
    state.wind_window = options.wind_panel;
    if options.gust {
        state.wind_mut().strength = 0.9;
        state.wind_mut().speed = 1.4;
        state.wind_mut().direction_degrees = 20.0;
        state.wind_mut().gust_amount = 0.7;
        state.wind_mut().gust_scale = 1.3;
        state.wind_mut().trunk = 1.5;
        state.wind_mut().flutter = 1.2;
    }
    if options.demo_rules {
        let colour = crate::tree::studio::Rule {
            name: "Dry tips".to_owned(),
            change: crate::tree::studio::RuleChange::LeafColour,
            condition: crate::tree::studio::RuleCondition::HeightAbove,
            threshold: 4.0,
            amount: 0.7,
            colour: [0.72, 0.62, 0.20],
        };
        let thin = crate::tree::studio::Rule {
            name: "Thin the crown".to_owned(),
            change: crate::tree::studio::RuleChange::LeafDensity,
            condition: crate::tree::studio::RuleCondition::Always,
            amount: 0.6,
            ..Default::default()
        };
        state.studio.rules = vec![colour, thin];
    }
    if let Some(variation) = options.variation {
        state.variation = variation.clamped();
        state.params_changed();
    }
    if let Some(mode) = options.seed_mode {
        state.seed_mode = mode;
        state.params_changed();
    }
    state.variation_index = options.variation_index;
    if options.variation_row {
        state.variation_row = true;
        state.params_changed();
        let height = state.params.trunk_height.max(0.5);
        state.camera.frame(height);
        state.camera.distance = height * 4.0;
        state.camera.target.y = height * 0.42;
        state.camera.yaw = 0.18;
        state.camera.pitch = 0.14;
    }
    state.variation_window = options.variation_window;
    if options.sculpt {
        state.tool = crate::app::Tool::Sculpt;
        if let Some(mode) = options
            .sculpt_mode
            .as_deref()
            .and_then(crate::tree::sculpt::SculptMode::from_id)
        {
            state.sculpt_brush.mode = mode;
        }
        state.sculpt_brush.radius = 0.6;
        state.sculpt_brush.strength = 0.65;
        state.begin_sculpt_stroke();
        let height = state.params.trunk_height;
        let radius = state.params.base_radius;
        let y = height * 0.3;
        for (angle, lift, radius_scale) in [
            (0.15f32, 0.0f32, 1.0f32),
            (0.35, 0.22, 0.85),
            (0.62, 0.42, 0.7),
        ] {
            let reach = radius * 1.15 * radius_scale;
            let hit = crate::app::SculptHit {
                point: glam::Vec3::new(
                    angle.cos() * reach,
                    y + lift * height * 0.12,
                    angle.sin() * reach,
                ),
                normal: glam::Vec3::new(angle.cos(), 0.0, angle.sin()),
                distance: 1.0,
            };
            state.add_sculpt_dab(&hit);
        }
        state.sculpt_cursor = state
            .still_tree
            .bark
            .positions
            .iter()
            .map(|p| glam::Vec3::from_array(*p))
            .filter(|p| {
                (p.y - height * 0.34).abs() < height * 0.08 && p.z > 0.0 && p.x.abs() < radius * 1.2
            })
            .max_by(|a, b| a.z.total_cmp(&b.z))
            .map(|point| crate::app::SculptHit {
                normal: glam::Vec3::new(point.x, 0.0, point.z).normalize_or_zero(),
                point,
                distance: 1.0,
            });
    }
    state.select_node(Some(1));
    if options.settings {
        state.toggle_node_settings();
    }
    // The branch panel is taller than its place, so the images show it
    // scrolled to the level curves.
    state.settings_scroll = options.scroll;
    if options.settings {
        // The settings images show a four-point bend curve, so the added
        // points are visible.
        state.params_mut().bend_curve =
            Some(vec![[0.0, 0.0], [0.32, 0.62], [0.68, 0.78], [1.0, 0.34]]);
    }
    if let Some(folder) = &options.export_folder {
        state.export_folder = folder.clone();
    }
    if options.atlas_preview {
        state.bake_atlas_now()?;
    }
    if let Some(level) = options.lod_material_level {
        state.lod_material_level = level;
    }
    if options.bake_now {
        state.bake_materials_now();
        state.studio_scroll = options.scroll;
    }
    if let Some(season) = options.season {
        state.set_season(season);
    }
    if let Some(amount) = options.season_amount {
        state.set_season_amount(amount);
    }
    if let Some(seconds) = options.season_blend_seconds {
        state.set_season_blend_seconds(seconds);
    }
    if let Some(blend) = options.season_blend {
        state.set_season_blend(blend);
    }
    if let Some(snow) = options.snow {
        state.set_snow_load(snow.on, snow.load);
    }
    if let Some(look) = &options.look {
        state.look = look.clamped();
    }
    let relief_changed = options.leaf_vein_relief.is_some()
        || options.bark_relief_height.is_some()
        || options.bark_relief_subdiv.is_some();
    if let Some(value) = options.leaf_vein_relief {
        state.params.leaf_vein_relief = value;
    }
    if let Some(value) = options.bark_relief_height {
        state.params.bark_relief_height = value;
    }
    if let Some(value) = options.bark_relief_subdiv {
        state.params.bark_relief_subdiv = value;
    }
    if relief_changed {
        state.params = state.params.clamped();
        state.params_changed();
    }
    state.lighting_open = options.lighting_open;
    state.season_window = options.season_window;
    if let Some(stage) = options.stage {
        state.set_stage(stage);
    }
    if let Some(blend) = options.stage_blend {
        state.set_stage_blend(blend);
    }
    if let Some(spread) = options.stage_spread {
        state.set_stage_spread(spread);
    }
    if let Some(max_age) = options.max_age {
        state.set_lifespan(max_age);
    }
    if let Some(rate) = options.growth_rate {
        state.set_growth_rate(rate);
    }
    if let Some(age) = options.age {
        state.set_age(age);
    }
    if let Some(spread) = options.age_spread {
        state.set_age_spread(Some(spread));
    }
    state.growth_window = options.growth_window;
    state.ground_cover_window = options.ground_cover_window;
    if let Some(brush) = options.paint_brush.clone() {
        state.set_paint_brush(brush);
    }
    if !options.paint_strokes.is_empty() {
        state
            .forest_mut()
            .paint_strokes
            .extend(options.paint_strokes.iter().cloned());
    }
    if let Some(target) = options.paint_target {
        state.set_paint_target(target);
    }
    if let Some(species) = options.ground_paint_species {
        state.set_ground_paint_species(species);
    }
    state.set_paint_active(options.paint_active);
    if !options.paint_stroke.is_empty() {
        state.commit_paint_stroke(options.paint_stroke.clone());
    }
    if let Some(open) = options.library_open {
        state.library_open = open;
    }
    if let Some(cursor) = options.paint_cursor {
        state.paint_cursor = Some(cursor);
    }
    if let Some(ground) = &options.ground {
        state.set_ground(ground.clone());
    }
    if let Some(props) = &options.ground_props {
        state.set_ground_props(props.clone());
    }
    state.props_open = options.props_open;
    if let Some(roots) = &options.roots {
        state.set_roots(roots.clone());
        // Keep the whole root system in view: frame the bounds, which include
        // the roots when they are on.
        let bounds = state.tree().bounds;
        if bounds.is_valid() {
            let height = bounds.size().y.max(1.0);
            state.camera.target = glam::Vec3::new(
                (bounds.min.x + bounds.max.x) * 0.5,
                (bounds.min.y + bounds.max.y) * 0.5,
                (bounds.min.z + bounds.max.z) * 0.5,
            );
            state.camera.distance = height * 1.75;
            state.camera.pitch = 0.16;
        }
    }

    if options.individuals_window {
        state.refresh_individuals();
        state.individuals_window = true;
        if let Some(saved) = state.individuals.first() {
            state.individuals_status = format!(
                "Captured “{}” in grove_individuals/ ({} in the library).",
                saved.individual.name,
                state.individuals.len()
            );
        }
    }
    if !options.forest_select.is_empty() {
        state.forest_mut().selected_trees = options.forest_select.clone();
    }
    if options.forest_env_edit {
        // The first pass builds with the environment on and no obstacle.
        state.forest_mut().environment.on = true;
    }

    // Scale the whole interface by the type scale: the physical image stays
    // width x height, the logical screen shrinks to width/zoom x height/zoom.
    let zoom = (options.type_scale.unwrap_or(1.0) * options.pixels_per_point.unwrap_or(1.0))
        .clamp(0.5, 4.5);
    if (zoom - 1.0).abs() > f32::EPSILON {
        ctx.set_zoom_factor(zoom);
    }
    let raw_input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(width as f32 / zoom, height as f32 / zoom),
        )),
        ..Default::default()
    };
    // Two passes: the first pass lays the whole interface out, so a menu that
    // hangs off a control has its place before the pass that is drawn.
    let first_input = raw_input.clone();
    let first = ctx.run_pass(first_input, |ctx| {
        ctx.root_ui(|ui| ui::build(ui, &mut state))
    });
    // A zoom between the passes: the first pass levelled the forest from the
    // farther camera, so the move puts the trees that crossed a switch into
    // the crossfade band for the draw pass.
    if let Some(from) = options.camera_zooms_from {
        state.camera.distance = options.camera_distance.unwrap_or(from);
    }
    // Apply one live edit between the passes, so the draw pass shows the
    // incremental rebuild note, the new tree meshes and the new selection.
    if let Some(age) = options.live_edit_age {
        state.begin_live_edit();
        state.preview_control(crate::app::LiveControl::Age, age);
    }
    if let Some(action) = options.forest_action.as_deref() {
        match action {
            "regrow" => {
                state.regrow_selected_trees();
            }
            "swap" => {
                state.swap_selected_trees_library("birch");
            }
            "delete" => {
                state.delete_selected_trees();
            }
            "age" => {
                state.age_selected_trees(Some(64.0));
            }
            _ => {}
        }
    }
    if options.forest_env_edit {
        // Add one branch obstacle at a tree. Only the trees in its reach
        // rebuild; the rest keep their exact mesh bytes.
        let anchor = state
            .forest_scene
            .as_ref()
            .and_then(|scene| scene.trees.get(2))
            .map(|tree| tree.instance.position);
        if let Some(center) = anchor {
            state
                .params
                .roots
                .obstacles
                .push(crate::tree::model::RootObstacle {
                    center,
                    radius: 1.6,
                    height: 6.0,
                });
        }
    }
    if let Some(age) = options.growth_edit_age {
        // Change the forest age values directly so the refresh takes the
        // incremental growth path instead of a hard reset.
        let years = crate::tree::growth::clamp_age(age, state.forest.lifespan);
        let (stage, blend) = crate::tree::growth::age_to_stage(
            years,
            state.forest.lifespan,
            state.forest.growth_rate,
        );
        let forest = state.forest_mut();
        forest.age = Some(years);
        forest.age_spread = None;
        forest.stage = stage;
        forest.stage_blend = blend;
    }

    // Advance the clock for the draw pass so floating windows that appear on
    // the first pass finish their fade-in before the image is taken.
    let mut raw_input = raw_input;
    raw_input.time = Some(1.0);
    let output = ctx.run_pass(raw_input, |ctx| ctx.root_ui(|ui| ui::build(ui, &mut state)));
    let pixels_per_point = output.pixels_per_point;
    let paint_jobs = ctx.tessellate(output.shapes, pixels_per_point);
    // Both passes made textures, so both sets of changes go to the renderer.
    let mut textures_delta = first.textures_delta;
    let mut second = output.textures_delta;
    for (id, deltas) in second.set.drain() {
        textures_delta.set.entry(id).or_default().extend(deltas);
    }
    for id in second.free.drain() {
        textures_delta.free.insert(id);
    }

    let target = render_state
        .device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("grove ui target"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: render_state.target_format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
    let view = target.create_view(&wgpu::TextureViewDescriptor::default());
    let screen = egui_wgpu::ScreenDescriptor {
        size_in_pixels: [width, height],
        pixels_per_point,
    };

    let mut encoder = render_state
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("grove ui"),
        });
    let user_commands = {
        let mut renderer = render_state.renderer.write();
        for (id, deltas) in &textures_delta.set {
            for delta in deltas {
                renderer.update_texture(&render_state.device, &render_state.queue, *id, delta);
            }
        }
        for id in &textures_delta.free {
            renderer.free_texture(id);
        }
        let commands = renderer.update_buffers(
            &render_state.device,
            &render_state.queue,
            &mut encoder,
            &paint_jobs,
            &screen,
        );
        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("grove ui pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            renderer.render(&mut pass.forget_lifetime(), &paint_jobs, &screen);
        }
        commands
    };
    textures_delta.clear();
    render_state.queue.submit(
        user_commands
            .into_iter()
            .chain(std::iter::once(encoder.finish())),
    );

    let image = gpu::read_texture(
        &render_state.device,
        &render_state.queue,
        &target,
        [width, height],
    )?;
    let atlas = state.atlas_view.clone();
    let season_previews = state.season_thumbs.clone();
    let growth_previews = state.growth_thumbs.clone();
    let age_previews = state.age_thumbs.clone();
    Ok(RenderedUi {
        image,
        adapter,
        atlas,
        season_previews,
        growth_previews,
        age_previews,
    })
}

/// Put three sample individuals with real software thumbnails into
/// `grove_individuals/` when the folder is empty. Used only by the UI
/// screenshot tool.
pub fn seed_demo_individuals() -> Result<(), String> {
    let dir = std::path::Path::new(crate::tree::individual::INDIVIDUAL_DIR);
    if !crate::tree::individual::saved_individuals(dir).is_empty() {
        return Ok(());
    }
    let entries = [
        ("oak", "Old oak", None, 12u64, 2u64),
        ("birch", "Birch twin", Some(18.0f32), 7, 1),
        ("foxglove", "Foxglove hero", None, 3, 0),
    ];
    for (id, name, age, variation_seed, individual_index) in entries {
        let options = crate::agent::SceneOptions {
            variation_seed: Some(variation_seed),
            individual: Some(individual_index),
            age,
            ..Default::default()
        };
        let scene = crate::agent::library_scene(id, &options)?;
        let individual = crate::agent::individual_from_scene(&scene, name);
        let base = scene.individual_params();
        let mesh = crate::tree::generator::generate_level(&base, 0, scene.growth);
        let thumbnail = crate::preview::render_tree_materials(
            &mesh,
            &scene.seasonal_materials(),
            176,
            124,
            mesh.bounds,
        );
        crate::tree::individual::save_individual(dir, &individual, Some(&thumbnail))?;
    }
    Ok(())
}
