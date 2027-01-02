//! The Grove window: presets, parameters, viewport and file actions.

use crate::billboard::{self, Billboard};
use crate::camera::OrbitCamera;
#[cfg(not(target_arch = "wasm32"))]
use crate::export;
use crate::generator::{self, GraphKind, MeshStats, NodeGraph};
use crate::graph::GraphDoc;
use crate::lod::LOD_COUNT;
use crate::mesh::TreeMesh;
use crate::model::{DisplacementBake, Materials, TreeParams, Wind};
use crate::presets::{self, Preset};
use crate::renderer::{DisplayMode, MaterialSlot, Viewport};
use crate::reuse::{self, PresetKind, SavedSetup, SetupPreset};
use crate::scene::{self, SceneFile};
use crate::species::{self, SeedMode, SpeciesFile, Variation};
use crate::theme::{self, Theme, ThemeMode};
use crate::time::Instant;
use crate::tree::forest::{
    ForestCamera, ForestParams, ForestScene, ForestVariation, LodCounts, SceneMode, TreeInstance,
    compose,
};
use crate::tree::library::{self, LibrarySpecies, SpeciesGroup, SpeciesParam};
use crate::tree::overrides::{BranchOverride, BranchPick, OverrideTarget};
use crate::tree::paint::{PaintBrush, PaintStroke};
use crate::tree::sculpt::{MirrorAxis, SculptDab, SculptFalloff, SculptMode};
use crate::tree::studio::RuleChange;
use crate::tree::variation_preset::{self, SavedVariation, VariationPreset};
use eframe::egui;
use eframe::egui_wgpu::RenderState;
use std::path::{Path, PathBuf};

/// Folder scanned for older user preset files.
#[cfg(not(target_arch = "wasm32"))]
const PRESETS_DIR: &str = "grove_presets";

/// What the window and the offscreen renderer start with.
#[derive(Clone, Debug)]
pub struct UiOptions {
    pub preset: Option<String>,
    pub lod_count: u32,
    pub theme: ThemeMode,
    pub leaf_texture: Option<String>,
    pub file_path: String,
    pub wind_strength: f32,
}

impl UiOptions {
    /// The normal window: the English oak preset, all LODs, no texture. A
    /// mature oak is the default scene in the desktop app and the browser.
    pub fn app() -> Self {
        Self {
            preset: Some("oak".to_owned()),
            lod_count: LOD_COUNT,
            theme: ThemeMode::Dark,
            leaf_texture: None,
            file_path: "grove_tree.json".to_owned(),
            wind_strength: Wind::default().strength,
        }
    }

    /// A used app for the offscreen images: oak, 3 LODs, wind and a texture.
    pub fn showcase() -> Self {
        Self {
            preset: Some("oak".to_owned()),
            lod_count: 3,
            theme: ThemeMode::Dark,
            leaf_texture: Some("assets/textures/leaf.png".to_owned()),
            file_path: "examples/oak_scene.json".to_owned(),
            wind_strength: 0.55,
        }
    }
}

/// The five panels of the shell. Each one can be hidden and shown again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Panel {
    Generation,
    Properties,
    Materials,
    Output,
    Timeline,
}

impl Panel {
    pub const ALL: [Panel; 5] = [
        Panel::Generation,
        Panel::Properties,
        Panel::Materials,
        Panel::Output,
        Panel::Timeline,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Generation => "Generation",
            Self::Properties => "Properties",
            Self::Materials => "Materials",
            Self::Output => "Output",
            Self::Timeline => "Timeline",
        }
    }

    fn index(self) -> usize {
        match self {
            Self::Generation => 0,
            Self::Properties => 1,
            Self::Materials => 2,
            Self::Output => 3,
            Self::Timeline => 4,
        }
    }
}

/// Panel sizes and which panels are open. The sizes are kept for the session.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub left_width: f32,
    pub right_width: f32,
    pub generation_height: f32,
    pub materials_height: f32,
    pub timeline_height: f32,
    visible: [bool; 5],
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            left_width: 300.0,
            right_width: 420.0,
            generation_height: 575.0,
            materials_height: 590.0,
            timeline_height: 210.0,
            visible: [true; 5],
        }
    }
}

impl Layout {
    pub fn visible(&self, panel: Panel) -> bool {
        self.visible[panel.index()]
    }

    pub fn set_visible(&mut self, panel: Panel, open: bool) {
        self.visible[panel.index()] = open;
    }

    pub fn toggle(&mut self, panel: Panel) {
        let index = panel.index();
        self.visible[index] = !self.visible[index];
    }
}

/// The timeline: a wind clock, a growth preview and the transport that runs
/// them.
#[derive(Clone, Debug, PartialEq)]
pub struct Timeline {
    /// The wind clock, in seconds. The pose is a function of it.
    pub time: f32,
    /// Where the clock stops, in seconds.
    pub end: f32,
    /// Timeline frames per second. The step buttons move one frame.
    pub fps: f32,
    pub playing: bool,
    /// How fast the growth preview runs, 0 to 2.
    pub growth_speed: f32,
    pub looping: bool,
}

impl Timeline {
    /// The playhead as a frame number at the playback rate.
    pub fn frame(&self) -> u32 {
        (self.time.max(0.0) * self.fps.max(1.0)).round() as u32
    }
}

impl Default for Timeline {
    fn default() -> Self {
        Self {
            time: 0.0,
            end: 10.0,
            fps: 30.0,
            playing: true,
            growth_speed: 1.0,
            looping: true,
        }
    }
}

impl Timeline {
    /// One timeline frame, in seconds.
    pub fn step(&self) -> f32 {
        1.0 / self.fps.clamp(1.0, 120.0)
    }
}

/// The viewport and scene switches that are real today.
#[derive(Clone, Debug, PartialEq)]
pub struct Toggles {
    pub wind_on: bool,
    pub light_on: bool,
    pub gizmo_on: bool,
    /// Show the last LOD instead of LOD0.
    pub lod_preview: bool,
    pub two_sided: bool,
}

impl Default for Toggles {
    fn default() -> Self {
        Self {
            wind_on: true,
            light_on: true,
            gizmo_on: true,
            lod_preview: false,
            two_sided: true,
        }
    }
}

/// One line of the output log.
#[derive(Clone, Debug, PartialEq)]
pub struct LogLine {
    pub text: String,
    pub level: LogLevel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogLevel {
    Info,
    Warning,
    Error,
}

/// Pan and zoom of the read-only node canvas.
#[derive(Clone, Debug, PartialEq)]
pub struct NodeView {
    pub pan: egui::Vec2,
    pub zoom: f32,
    /// Fit the tiles to the canvas until the user pans or zooms.
    pub auto_fit: bool,
}

impl Default for NodeView {
    fn default() -> Self {
        Self {
            pan: egui::vec2(24.0, 24.0),
            zoom: 1.0,
            auto_fit: true,
        }
    }
}

/// The node graph editor: which tile is selected, where the user dragged it,
/// and which tile is being dragged. The tiles themselves come from the tree, so
/// the graph always shows the tree that is in the viewport.
#[derive(Clone, Debug)]
pub struct GraphEdit {
    pub selected: Option<usize>,
    /// How far each tile was dragged from its place in the graph.
    pub offsets: Vec<egui::Vec2>,
    pub dragging: Option<usize>,
    /// Where the pointer was on the last frame of a drag.
    pub last_pos: Option<egui::Pos2>,
    /// Where the canvas was drawn last frame, for the fit and the tests.
    pub canvas: egui::Rect,
    /// The tile an output port drag started from.
    pub link_from: Option<usize>,
    /// Where the pending link ends.
    pub link_pos: Option<egui::Pos2>,
    /// Where each tile was drawn last frame, for the hit test and the tests.
    pub rects: Vec<egui::Rect>,
}

impl Default for GraphEdit {
    fn default() -> Self {
        Self {
            selected: None,
            offsets: Vec::new(),
            dragging: None,
            last_pos: None,
            canvas: egui::Rect::NOTHING,
            link_from: None,
            link_pos: None,
            rects: Vec::new(),
        }
    }
}

impl GraphEdit {
    /// The offset of one tile, or zero when it was never dragged.
    pub fn offset(&self, index: usize) -> egui::Vec2 {
        self.offsets.get(index).copied().unwrap_or(egui::Vec2::ZERO)
    }
}

/// One paint stroke on the undo stack: the brush stroke and the tiles it
/// replaced before it ran.
#[derive(Clone)]
pub(crate) struct PaintUndo {
    before: Vec<((i32, i32), Vec<TreeInstance>)>,
    stroke: PaintStroke,
    /// Set when the undo step is a ground-cover stroke instead of a tree
    /// stroke: the tree tiles and stroke are then empty.
    ground: Option<crate::tree::paint::GroundPaintStroke>,
}

/// The sculpt brush settings: what the stroke does and how wide it reaches.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SculptBrush {
    pub mode: SculptMode,
    pub radius: f32,
    pub strength: f32,
    pub falloff: SculptFalloff,
    pub symmetry: bool,
    pub mirror_axis: MirrorAxis,
}

impl Default for SculptBrush {
    fn default() -> Self {
        Self {
            mode: SculptMode::PushPull,
            radius: 0.35,
            strength: 0.5,
            falloff: SculptFalloff::Smooth,
            symmetry: false,
            mirror_axis: MirrorAxis::X,
        }
    }
}

impl SculptBrush {
    pub fn clamped(&self) -> Self {
        Self {
            radius: if self.radius.is_finite() {
                self.radius.clamp(
                    crate::tree::sculpt::MIN_RADIUS,
                    crate::tree::sculpt::MAX_RADIUS,
                )
            } else {
                0.35
            },
            strength: if self.strength.is_finite() {
                self.strength.clamp(0.0, 1.0)
            } else {
                0.5
            },
            ..*self
        }
    }
}

/// Where the sculpt ray hit the bark mesh, in world space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SculptHit {
    pub point: glam::Vec3,
    pub normal: glam::Vec3,
    pub distance: f32,
}

/// What a click in the viewport does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tool {
    /// Orbit, pan and zoom only.
    #[default]
    Select,
    /// A click opens a small menu and adds a tile there.
    Node,
    /// A drag bends the tree along the drawn path.
    Freehand,
    /// A drag on the ground paints forest species with the brush.
    Paint,
    /// A drag on the trunk or a branch sculpts the bark mesh.
    Sculpt,
    /// A click picks a branch or a leaf cluster for the Branch editor.
    Branch,
}

/// The season. It sets the leaf tint and how many leaves stay.
pub use crate::tree::season::Season;

/// The growth stage. It changes the whole plant from Seedling to Old.
pub use crate::tree::growth::GrowthStage;

/// The object the Properties panel edits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SceneObject {
    #[default]
    Tree,
    Ground,
    Sun,
    Camera,
}

impl SceneObject {
    pub const ALL: [SceneObject; 4] = [
        SceneObject::Tree,
        SceneObject::Ground,
        SceneObject::Sun,
        SceneObject::Camera,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SceneObject::Tree => "Tree",
            SceneObject::Ground => "Ground",
            SceneObject::Sun => "Sun",
            SceneObject::Camera => "Camera",
        }
    }
}

/// The viewport aids the Show menu turns on and off.
#[derive(Clone, Copy, Debug)]
pub struct ShowAids {
    pub grid: bool,
    pub axes: bool,
    pub bounds: bool,
    pub stats: bool,
    /// The depth-based ambient occlusion pass. Off keeps the still look.
    pub ao: bool,
}

impl Default for ShowAids {
    fn default() -> Self {
        Self {
            grid: true,
            axes: true,
            bounds: false,
            stats: true,
            ao: false,
        }
    }
}

/// A control the Live growth window can drag with a live preview.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LiveControl {
    Age,
    MaxAge,
    GrowthRate,
    Light,
    Moisture,
    Nutrients,
    Temperature,
    SlopeLimit,
}

impl LiveControl {
    pub const ALL: [LiveControl; 8] = [
        LiveControl::Age,
        LiveControl::MaxAge,
        LiveControl::GrowthRate,
        LiveControl::Light,
        LiveControl::Moisture,
        LiveControl::Nutrients,
        LiveControl::Temperature,
        LiveControl::SlopeLimit,
    ];

    pub fn label(self) -> &'static str {
        match self {
            LiveControl::Age => "Age",
            LiveControl::MaxAge => "Max age",
            LiveControl::GrowthRate => "Growth rate",
            LiveControl::Light => "Light",
            LiveControl::Moisture => "Moisture",
            LiveControl::Nutrients => "Nutrients",
            LiveControl::Temperature => "Temperature",
            LiveControl::SlopeLimit => "Slope limit",
        }
    }
}

pub struct AppState {
    pub(crate) render_state: RenderState,
    /// Whether the wind wizard window is open.
    pub wind_wizard: bool,
    /// Where the node settings panel starts scrolled. The render tool sets it
    /// so the images can show the lower part of a tall panel.
    pub settings_scroll: f32,
    /// Where the studio pages start scrolled. The render tool sets it, so the
    /// images can show the map grid and the lower groups.
    pub studio_scroll: f32,
    /// The density tier the shell uses.
    pub(crate) density: crate::ui::tokens::Density,
    /// The density the current theme was built with.
    pub(crate) applied_density: crate::ui::tokens::Density,
    /// The toast stack drawn over the shell.
    pub(crate) toasts: crate::ui::kit::ToastHost,
    /// Whether the panel drawer is open.
    pub panel_drawer_open: bool,
    /// Whether the specimen gallery (Workbench) is open.
    pub workbench_open: bool,
    /// Whether the Settings screen is open.
    pub settings_open: bool,
    /// Selected category in the Settings sidebar.
    pub settings_category: crate::ui::settings_screen::SettingsCategory,
    /// Text typed into the Settings search field.
    pub settings_search: String,
    /// Which Settings category sections are collapsed, indexed by category.
    pub settings_collapsed: [bool; 5],
    /// Whether the Settings live preview section is collapsed.
    pub settings_preview_collapsed: bool,
    /// The user settings: theme, density, colours, spacing and variants.
    pub settings: crate::settings::Settings,
    /// The settings the current theme was built with.
    pub(crate) applied_settings: crate::settings::Settings,
    /// The UI clock in seconds, for timed overlays.
    pub(crate) now: f64,
    /// Where the exports go. The Output panel shows and edits this.
    pub export_folder: String,
    /// The export run in flight, if any.
    pub export_run: Option<crate::export::job::ExportJob>,
    /// The game export panel: file path, format, LOD picks and drop amount.
    pub export_path: String,
    pub export_format: crate::game_export::GameExportFormat,
    pub export_lod0: bool,
    pub export_lod1: bool,
    pub export_lod2: bool,
    pub export_billboard: bool,
    pub export_drop: f32,
    /// glTF wind bake: on or off, clip length in seconds and frames per second.
    pub export_wind_bake: bool,
    pub export_wind_seconds: f32,
    pub export_wind_fps: u32,
    pub export_growth_bake: bool,
    pub export_growth_seconds: f32,
    /// Years of life each second of the growth clip covers; 0 spreads the
    /// whole life over the clip length.
    pub export_growth_years_per_second: f32,
    /// Billboard export settings: 1, 4 or 8 views and the total atlas height.
    pub export_billboard_views: u32,
    pub export_billboard_atlas: u32,
    /// The current progress line and the last result line of the game export.
    pub export_progress: String,
    pub export_result: String,
    /// The game export running on its worker thread, if any.
    pub game_export_run: Option<crate::game_export::GameExportJob>,
    /// The material slot that asked the browser file picker for a texture.
    #[cfg(target_arch = "wasm32")]
    pub(crate) pending_texture_slot: Option<MaterialSlot>,
    pub(crate) viewport: Viewport,
    pub(crate) params: TreeParams,
    /// The variation ranges of the species: one whole-plant seed and a range
    /// per shape setting. Missing ranges mean no variation.
    pub variation: Variation,
    /// Fixed keeps one seed; Random gives each individual its own seed.
    pub seed_mode: SeedMode,
    /// The individual plant index the single plant shows, or the forest offset.
    pub variation_index: u64,
    /// Show a row of four individuals in the viewport instead of one plant.
    pub variation_row: bool,
    pub(crate) built_variation: Option<(Variation, SeedMode, u64, bool)>,
    pub(crate) materials: Materials,
    pub(crate) wind: Wind,
    /// 0 is a sapling, 1 is the full tree.
    pub(crate) growth: f32,
    pub(crate) built_params: Option<TreeParams>,
    pub(crate) built_growth: Option<f32>,
    /// The still tree. Exports use this pose.
    pub(crate) still_tree: TreeMesh,
    /// LOD0 to LODn, built from one structure.
    pub(crate) lods: Vec<TreeMesh>,
    pub(crate) lod_count: u32,
    pub(crate) built_lod_count: Option<u32>,
    /// The baked billboard for the last level, when the toggle is on.
    pub(crate) billboard_enabled: bool,
    pub(crate) billboard: Option<Billboard>,
    /// What the current billboard was baked from.
    pub(crate) built_billboard: Option<BillboardKey>,
    /// What the viewport shows. With wind on, this is the current pose.
    pub(crate) tree: TreeMesh,
    pub(crate) tree_posed: bool,
    pub(crate) camera: OrbitCamera,
    pub(crate) mode: DisplayMode,
    pub(crate) generation_ms: f64,
    pub(crate) file_path: String,
    pub(crate) user_species: Vec<UserSpecies>,
    pub(crate) status: Status,
    pub(crate) theme: Theme,
    pub(crate) theme_mode: ThemeMode,
    pub(crate) applied_theme: ThemeMode,
    /// Save theme changes to the user's settings file. The window sets this;
    /// offscreen renders and tests leave it off.
    pub(crate) persist_theme: bool,
    /// The built-in preset that was last applied, for its selected state.
    pub(crate) selected_preset: Option<String>,
    /// The path of the saved species that was last loaded, for its selected
    /// state in the species list.
    pub(crate) selected_species: Option<String>,
    /// The library species last applied, for the browser's selected state and
    /// the species parameter panel.
    pub selected_library: Option<String>,
    /// The Species browser window, its search text, group filter and family
    /// filter.
    pub species_browser_window: bool,
    pub species_search: String,
    pub species_group: Option<SpeciesGroup>,
    pub species_family: Option<String>,
    /// Rendered thumbnails of the library species and the live preview of the
    /// selected one, keyed by what they were rendered from.
    pub(crate) species_thumbnails: Vec<(String, egui::TextureHandle)>,
    pub(crate) species_thumb_key: Option<String>,
    pub(crate) species_preview: Option<(String, egui::TextureHandle)>,
    pub(crate) species_preview_key: Option<String>,
    /// Named variation presets, the name field and the selected preset.
    pub variation_presets: Vec<SavedVariation>,
    pub variation_preset_name: String,
    pub variation_preset: Option<String>,
    pub variation_status: String,
    /// The branch or leaf cluster the Branch editor picked in the viewport.
    pub(crate) branch_pick: Option<BranchPick>,
    /// True while a Branch editor slider drag is in progress, so one drag is
    /// one undo step.
    pub(crate) branch_ui_dragging: bool,
    /// The sculpt brush settings and the brush ring under the cursor.
    pub sculpt_brush: SculptBrush,
    pub(crate) sculpt_cursor: Option<SculptHit>,
    pub(crate) sculpt_last_point: Option<glam::Vec3>,
    /// The unsculpted LODs of the current plant, so a dragged dab only
    /// re-applies the sculpt list instead of rebuilding the plant.
    pub(crate) sculpt_base_lods: Option<(TreeParams, f32, u32, Vec<TreeMesh>)>,
    /// Panel sizes and which panels are open.
    pub(crate) layout: Layout,
    pub(crate) timeline: Timeline,
    pub(crate) toggles: Toggles,
    pub(crate) log: Vec<LogLine>,
    pub(crate) node_view: NodeView,
    /// The node graph editor: selection, drag offsets and the drawn tiles.
    pub(crate) graph_edit: GraphEdit,
    /// The graph document: tiles, links, places and per-node settings.
    pub(crate) graph_doc: GraphDoc,
    /// The zone the Properties panel edits.
    pub(crate) selected_zone: usize,
    /// Scene snapshots for undo and redo.
    pub(crate) undo: Vec<(TreeParams, GraphDoc, Materials)>,
    pub(crate) redo: Vec<(TreeParams, GraphDoc, Materials)>,
    /// The link that is selected, if any.
    pub(crate) selected_link: Option<usize>,
    /// Whether the per-node settings panel is open.
    pub(crate) node_settings: bool,
    /// The real structure of the current tree, for the node canvas.
    pub(crate) graph: NodeGraph,
    /// Exact triangle counts of the current LOD0.
    pub(crate) stats: MeshStats,
    /// The material the Materials panel edits.
    /// The last viewport draw time, in milliseconds.
    pub(crate) draw_ms: f64,
    /// How far the Properties panel starts scrolled. The render tool sets it;
    /// the window leaves it at 0 and the wheel scrolls as usual.
    pub(crate) properties_scroll: f32,
    /// The cost of the last wind pose, in milliseconds. Measured in `animate`,
    /// so the Wind panel prints a real number.
    pub(crate) wind_pose_ms: f64,
    /// The baked phase terms of the wind pose, built once for each tree.
    pub(crate) pose_cache: crate::wind::PoseCache,
    /// The number of worker threads this machine reports.
    pub(crate) threads: usize,
    /// The wind settings window and the scene settings window.
    pub(crate) wind_window: bool,
    pub(crate) scene_window: bool,
    /// The root generator the Roots section shows: 0 tap, 1 lateral, 2 fine.
    pub(crate) roots_group: u8,
    /// A small window that shows only the variation controls.
    pub variation_window: bool,
    /// The About panel with the version and license.
    pub about_window: bool,
    /// The forest atlas bake on its worker thread, if any.
    pub atlas_run: Option<crate::export::atlas::AtlasJob>,
    /// The last baked atlas, shown in the Forest atlas window.
    pub atlas_view: Option<crate::export::atlas::AtlasView>,
    /// The Forest atlas window with the atlas previews and stats.
    pub atlas_window: bool,
    /// Padding pixels kept around every atlas tile.
    pub atlas_padding: u32,
    /// Largest atlas side in pixels.
    pub atlas_size: u32,
    /// The last progress or result line of the atlas bake.
    pub atlas_progress: String,
    /// Preview textures of the atlas window, built when the window opens.
    pub(crate) atlas_bark_texture: Option<egui::TextureHandle>,
    pub(crate) atlas_leaf_texture: Option<egui::TextureHandle>,
    pub(crate) tool: Tool,
    pub(crate) tree_visible: bool,
    pub(crate) season: Season,
    /// The right column's pages: material sets, leaf meshes, masks,
    /// displacements and rules. All of it is saved in the scene.
    pub(crate) studio: crate::tree::studio::Studio,
    /// Whether the File menu is open. The menu stays open until a click lands
    /// outside it, so the render tool can draw it.
    pub(crate) file_menu_open: bool,
    pub(crate) season_density: f32,
    pub(crate) season_factor: f32,
    /// Blend amount between the previous season (0) and `season` (1).
    pub(crate) season_amount: f32,
    /// The authored leaf and bark colours, before the season layer. The
    /// effective colours live in `materials`.
    pub(crate) season_base_leaf: [f32; 3],
    pub(crate) season_base_bark: [f32; 3],
    /// The colours the season layer last wrote into `materials`. When the
    /// live materials differ, the user or a panel changed the base colour.
    pub(crate) season_applied_leaf: [f32; 3],
    pub(crate) season_applied_bark: [f32; 3],
    /// The effective leaf density the season layer last wrote into `params`.
    pub(crate) season_applied_density: f32,
    /// GPU season blend amount: 0 is the from season, 1 the settled season.
    pub(crate) season_blend: f32,
    /// Seconds a season change takes to animate in the viewport (0 = instant).
    pub(crate) season_blend_seconds: f32,
    /// The season the GPU blend starts from: the season shown before the
    /// change, or the previous season of the selected one when scrubbing.
    pub(crate) season_blend_from: Season,
    /// True while a season change is animating.
    pub(crate) season_animating: bool,
    /// Base-density single-tree LODs shown while the GPU season blend runs.
    pub(crate) season_blend_lods: Option<Vec<TreeMesh>>,
    /// The Season window with the same tree in all four seasons.
    pub season_window: bool,
    /// The four season previews rendered with the real GPU pipeline.
    pub(crate) season_thumbs: Vec<(Season, image::RgbaImage)>,
    /// What the previews were rendered from, so a change renders them again.
    pub(crate) season_thumb_key: Option<String>,
    /// Bumped every time the previews are rendered again.
    pub(crate) season_thumb_revision: u64,
    /// The revision the egui textures currently show.
    pub(crate) season_thumb_texture_revision: u64,
    pub(crate) season_thumb_textures: Vec<Option<egui::TextureHandle>>,
    pub(crate) season_window_error: Option<String>,
    /// The growth stage of the single tree and the forest base stage.
    pub stage: GrowthStage,
    /// Blend from the chosen stage (0) to the next older stage (1).
    pub stage_blend: f32,
    /// Forest stage spread, 0 for trees of one age and 1 for the full range.
    pub stage_spread: f32,
    /// The age of the single tree and the forest base age in years. None
    /// keeps the stage and blend; Some drives them along the age curve.
    pub age: Option<f32>,
    /// The plant lifespan in years: the age at which it reaches Old.
    pub lifespan: f32,
    /// How fast the plant moves through its life: 1 is the standard curve.
    pub growth_rate: f32,
    /// The Growth window with the same species at all five stages.
    pub growth_window: bool,
    /// Whether the floating Live growth window is open.
    pub live_growth_window: bool,
    /// Built-in and saved ecosystem presets for the Forest panel.
    pub ecosystem_presets: Vec<crate::tree::ecosystem_preset::NamedPreset>,
    /// Index of the chosen ecosystem preset in `ecosystem_presets`.
    pub ecosystem_selected: usize,
    /// Name used when saving the current forest as an ecosystem preset.
    pub ecosystem_preset_name: String,
    /// Last ecosystem load or save message.
    pub ecosystem_status: String,
    /// True while a growth or site slider is being dragged: each move gives a
    /// live viewport preview, then release does a settled rebuild.
    pub live_edit: bool,
    /// Number of live preview updates since start, for proof tests.
    pub live_preview_frames: u32,
    /// Number of settled rebuilds after a slider drag, for proof tests.
    pub settled_rebuilds: u32,
    /// True while the growth scrub row plays seed to old age.
    pub growth_playing: bool,
    /// The Ground cover window with the ecosystem density map and the canopy
    /// layers of the forest.
    pub ground_cover_window: bool,
    /// One-shot scroll offset for the Roots and Environment area of the
    /// Generation panel, used by the screenshot tool.
    pub generation_scroll: Option<f32>,
    /// One-shot scroll offset for the Forest panel controls, used by the
    /// screenshot tool.
    pub forest_controls_scroll: Option<f32>,
    /// One-shot scroll offset for the Output panel, used by the screenshot
    /// tool.
    pub output_scroll: Option<f32>,
    /// The five stage previews rendered with the real GPU pipeline.
    pub(crate) growth_thumbs: Vec<(GrowthStage, image::RgbaImage)>,
    /// What the previews were rendered from, so a change renders them again.
    pub(crate) growth_thumb_key: Option<String>,
    /// Bumped every time the previews are rendered again.
    pub(crate) growth_thumb_revision: u64,
    /// The revision the egui textures currently show.
    pub(crate) growth_thumb_texture_revision: u64,
    pub(crate) growth_thumb_textures: Vec<Option<egui::TextureHandle>>,
    pub(crate) growth_window_error: Option<String>,
    /// The age preview strip: one real-renderer preview per sampled year.
    pub(crate) age_thumbs: Vec<(f32, image::RgbaImage)>,
    /// What the age previews were rendered from, so a change renders again.
    pub(crate) age_thumb_key: Option<String>,
    /// Bumped every time the age previews are rendered again.
    pub(crate) age_thumb_revision: u64,
    /// The revision the egui textures of the age strip currently show.
    pub(crate) age_thumb_texture_revision: u64,
    pub(crate) age_thumb_textures: Vec<Option<egui::TextureHandle>>,
    pub(crate) scene_object: SceneObject,
    pub(crate) show: ShowAids,
    pub(crate) freehand: Vec<[f32; 2]>,
    pub(crate) node_menu: Option<[f32; 2]>,
    pub(crate) ground_color: [f32; 3],
    pub(crate) ground_size: f32,
    pub(crate) sun_angle: f32,
    pub(crate) sun_color: [f32; 3],
    pub(crate) collision: bool,
    /// The close-scene confirmation.
    pub(crate) close_confirm: bool,
    /// The last status line that went into the log.
    pub(crate) logged_status: String,
    /// The node shader editor window.
    pub shader_window: bool,
    /// The material the Shader tab and editor work on.
    pub shader_target: crate::tree::shader::ShaderTarget,
    /// The selected node of the shader canvas.
    pub shader_selected: Option<u32>,
    /// The selected wire of the shader canvas.
    pub shader_selected_link: Option<usize>,
    /// Canvas pan in pixels and zoom factor.
    pub shader_pan: egui::Vec2,
    pub shader_zoom: f32,
    /// The output socket a wire is dragged from, as (node id, socket).
    pub(crate) shader_wire_from: Option<(u32, usize)>,
    /// The last shader status line.
    pub shader_status: String,
    /// Progress lines of the last Bake button press, shown in the Bakes group.
    pub bake_status: Vec<String>,
    /// The LOD level edited by the LOD materials row of the Materials panel.
    pub lod_material_level: usize,
    /// The forest split into paint tiles, kept so a stroke updates only the
    /// tiles under the brush.
    pub(crate) forest_tiles: Option<std::collections::BTreeMap<(i32, i32), Vec<TreeInstance>>>,
    /// Paint strokes that can be undone, newest last. Each holds the tiles it
    /// replaced and the stroke itself for redo.
    pub(crate) paint_undo: Vec<PaintUndo>,
    pub(crate) paint_redo: Vec<PaintUndo>,
    /// The ground point under the brush this frame, for the ring.
    pub(crate) paint_cursor: Option<[f32; 2]>,
    /// Ground points of the stroke being dragged.
    pub(crate) paint_points: Vec<[f32; 2]>,
    /// The streaming tile index and resident tiles while streaming is on.
    pub(crate) streamer: Option<crate::tree::streaming::StreamingForest>,
    /// The visible stream tiles the built forest scene holds.
    pub(crate) built_stream_tiles: Option<std::collections::BTreeSet<(i32, i32)>>,
    /// Last streaming counts: resident tiles, total tiles, resident trees and
    /// total trees.
    pub(crate) stream_stats: Option<(usize, usize, usize, usize)>,
    /// The viewport width divided by its height, for stream visibility.
    pub(crate) viewport_aspect: f32,
    /// True while the ecosystem timeline scrub plays.
    pub(crate) ecosystem_playing: bool,
    /// Tiles the last stroke touched and trees it built, for the status line
    /// and the proof tests.
    pub(crate) last_paint_tiles: usize,
    pub(crate) last_paint_built: usize,
    /// Trees built by the last forest edit: the first build, a paint stroke,
    /// a tile rebuild or a level change. Shown in the status bar.
    pub(crate) last_rebuilt_trees: usize,
    /// Whether the viewport holds the LOD preview mesh.
    pub(crate) built_lod_preview: bool,
    /// The single-tree LOD draws loaded in the viewport: `(level, signed
    /// crossfade weight)` per instanced group. One entry outside a fade band,
    /// two inside one.
    pub(crate) built_single_lods: Vec<(usize, f32)>,
    /// Ground props of the single-tree scene: grass tufts around the base,
    /// plus rocks and stones. Saved in the scene file.
    pub ground_props: crate::tree::props::GroundProps,
    /// Lighting and look: sun, sky, ambient fill, image grade, shadow and fog.
    /// Saved in the scene file and written to the viewport uniform every frame.
    pub look: crate::tree::look::Look,
    /// Whether the Lighting controls are open in the Generation panel.
    pub lighting_open: bool,
    /// Whether the Ground props settings rows are open in the panel.
    pub props_open: bool,
    /// The built ground prop meshes the viewport draws.
    pub(crate) ground_props_mesh: crate::tree::props::GroundPropsMesh,
    /// What the prop mesh was built from: the props, the tree settings, the
    /// crown bounds and whether the props are shown at all.
    pub(crate) built_ground_props: Option<(
        crate::tree::props::GroundProps,
        TreeParams,
        crate::mesh::Bounds,
        bool,
    )>,
    /// Single tree or Forest. The single tree path does not change when this
    /// is Forest; each mode keeps its own viewport mesh.
    pub(crate) scene_mode: SceneMode,
    /// The camera eye the forest levels were picked at, so a move re-levels.
    pub(crate) built_forest_eye: [f32; 3],
    /// The field of view the forest levels were picked at.
    pub(crate) built_forest_fov: f32,
    /// The Forest mode values. They are saved with the scene.
    pub(crate) forest: ForestParams,
    /// The built forest, when Forest mode is on.
    pub(crate) forest_scene: Option<ForestScene>,
    /// The forest values the scene was built from.
    pub(crate) built_forest: Option<ForestParams>,
    /// The billboard views and atlas size the forest cards were baked with.
    pub(crate) built_forest_billboard: Option<(u32, u32)>,
    /// The camera distance the levels were picked at, so a zoom re-levels the
    /// forest without rebuilding it.
    pub(crate) built_forest_distance: f32,
    /// The billboard cards of the forest, in world space. They sample the baked
    /// image, so they are drawn apart from the bark and the leaves.
    pub(crate) forest_cards: TreeMesh,
    /// The level every tree of a forest export is written at, 0 to 2.
    pub(crate) forest_export_lod: u32,
    /// Write one tree mesh and instance it in the file, instead of one mesh
    /// per tree.
    pub(crate) forest_export_shared: bool,
    /// The mixed-forest species row whose settings are open in the panel.
    pub forest_species_edit: Option<usize>,
    /// Saved presets shown below the built-ins in the library list.
    pub(crate) library_saved: Vec<SavedSetup>,
    /// The library preset that was last loaded, for Reset and the selected row.
    pub(crate) loaded_setup: Option<SetupPreset>,
    /// Name of the loaded library preset, if one is active.
    pub(crate) selected_setup: Option<String>,
    /// The name typed in the Save row of the library.
    pub(crate) library_name: String,
    /// A saved row being renamed: its index and the text in the field.
    pub(crate) library_rename: Option<(usize, String)>,
    /// Whether the preset library list is open under its header.
    pub(crate) library_open: bool,
    /// Undo and redo stacks for selective forest actions. Each entry is the
    /// forest values before (or after) one action, including the selection.
    pub(crate) forest_action_undo: Vec<ForestParams>,
    pub(crate) forest_action_redo: Vec<ForestParams>,
    /// Order of the last paint edit and the last tree edit, so Undo takes
    /// the most recent one.
    pub(crate) paint_edit_seq: u64,
    pub(crate) tree_edit_seq: u64,
    pub(crate) edit_counter: u64,
    /// One line in the status bar: what the last forest update rebuilt and
    /// why, for example `Environment: rebuilt 12 of 500 trees`.
    pub last_rebuild_note: String,
    /// A drag rectangle in viewport pixels while trees are being picked.
    pub selection_rect: Option<([f32; 2], [f32; 2])>,
    /// Captured individuals: on disk in `grove_individuals/` on the desktop,
    /// in tab memory in the browser.
    pub individuals: Vec<crate::tree::individual::SavedIndividual>,
    pub(crate) individual_thumbnails: Vec<(String, egui::TextureHandle)>,
    pub individual_name: String,
    pub individuals_window: bool,
    /// Leaf-mesh editor: open state, current drawing and saved library.
    pub leaf_editor_open: bool,
    pub leaf_draft: crate::tree::leaf_shape::CustomLeafShape,
    pub leaf_draw_mode: crate::tree::leaf_shape::LeafDrawMode,
    pub leaf_selected_point: Option<usize>,
    pub(crate) leaf_dragging_point: Option<usize>,
    pub(crate) leaf_lasso: Vec<[f32; 2]>,
    pub leaf_library: Vec<crate::tree::leaf_shape::CustomLeafShape>,
    pub leaf_editor_status: String,
    pub leaf_editor_status_ok: bool,
    /// Universal plant architecture window: plant graph, organ library and
    /// species descriptor tabs.
    pub plant_arch_open: bool,
    pub plant_arch_tab: usize,
    pub plant_arch_status: String,
    pub plant_arch_status_ok: bool,
    pub plant_arch_species_name: String,
    pub plant_arch_custom_species: Option<crate::species::SpeciesFile>,
    pub plant_arch_custom_library: Vec<crate::species::SpeciesFile>,
    pub plant_arch_graph: Option<crate::tree::plant_graph::PlantGraph>,
    pub plant_arch_graph_fingerprint: u64,
    pub plant_arch_export_status: String,
    /// Unified authoring workspace window: five connected workspaces on one
    /// project, plant graph, species and ecosystem.
    pub authoring_open: bool,
    pub authoring_tab: usize,
    pub authoring_status: String,
    pub authoring_status_ok: bool,
    pub authoring_project: Option<crate::tree::authoring::AuthoringProject>,
    pub authoring_selected_instance: u32,
    pub(crate) authoring_preview: Option<(u64, egui::TextureHandle)>,
    pub authoring_preview_triangles: usize,
    pub(crate) leaf_texture_thumbs: std::collections::HashMap<&'static str, egui::TextureHandle>,
    pub individuals_status: String,
    /// True once the browser asked IndexedDB for stored individuals.
    pub browser_individuals_loaded: bool,
    /// Species target chosen in the selection panel: `None` means a species
    /// entry of the forest list, `Some(id)` a library species.
    pub swap_species: String,
    /// Age typed in the selection panel, in years.
    pub selected_age: f32,
    /// The individual row being renamed: its index and the text in the field.
    pub individual_rename: Option<(usize, String)>,
    /// Set by the Full rebuild button so the next rebuild ignores the
    /// incremental path once.
    pub(crate) force_full_rebuild: bool,
}

/// What the billboard was baked from. A change here bakes it again.
#[derive(Clone, PartialEq)]
pub(crate) struct BillboardKey {
    enabled: bool,
    bark_color: [f32; 3],
    leaf_color: [f32; 3],
    leaf_texture: String,
    shaders: String,
    growth: f32,
    views: u32,
    atlas_size: u32,
}

impl BillboardKey {
    fn off() -> Self {
        Self {
            enabled: false,
            bark_color: [0.0; 3],
            leaf_color: [0.0; 3],
            leaf_texture: String::new(),
            shaders: String::new(),
            growth: 0.0,
            views: 0,
            atlas_size: 0,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct UserSpecies {
    pub(crate) path: PathBuf,
    pub(crate) name: String,
    pub(crate) summary: String,
}

pub(crate) struct Status {
    message: String,
    error: bool,
}

impl Status {
    fn idle() -> Self {
        Self {
            message: "Ready.".to_owned(),
            error: false,
        }
    }

    pub(crate) fn ok(&mut self, message: impl Into<String>) {
        self.message = message.into();
        self.error = false;
    }

    pub(crate) fn error(&mut self, message: impl Into<String>) {
        self.message = message.into();
        self.error = true;
    }
}

/// Mix a small integer into a variation seed so Reseed always moves it.
fn mix_variation_seed(seed: u64, step: u64) -> u64 {
    seed.wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407)
        .wrapping_add(step.wrapping_mul(0x9E37_79B9_7F4A_7C15))
        & 0xFFFF_FFFF
}

fn default_game_export_path(folder: &str, scene_path: &str) -> String {
    let stem = Path::new(scene_path.trim())
        .file_stem()
        .and_then(|stem| stem.to_str())
        .filter(|stem| !stem.is_empty())
        .unwrap_or("tree");
    format!(
        "{}.glb",
        Path::new(folder).join(format!("{stem}_game")).display()
    )
}

impl AppState {
    pub fn new(render_state: RenderState, options: UiOptions) -> Result<Self, String> {
        let theme_mode = options.theme;
        let theme = Theme::for_mode(theme_mode);
        let mut params = TreeParams::default();
        let mut materials = Materials::default();
        let mut preset_lifespan = crate::tree::growth::default_lifespan();
        let mut preset_growth_rate = crate::tree::growth::default_growth_rate();
        // In the browser the built-in leaf image is embedded in the wasm, so
        // the leaf atlas is always available.
        #[cfg(target_arch = "wasm32")]
        {
            materials.leaf_texture = "assets/textures/leaf.png".to_owned();
        }
        let mut selected_preset = None;
        let selected_species = None;
        let mut status = Status::idle();

        if let Some(id) = &options.preset {
            let preset = presets::find_builtin(id).ok_or_else(|| {
                format!(
                    "No preset named {id}. Use oak, pine, birch, palm, bush, grass, fern or dead."
                )
            })?;
            preset.apply(&mut params, &mut materials);
            preset_lifespan = preset.lifespan;
            preset_growth_rate = preset.growth_rate;
            selected_preset = Some(preset.id.to_owned());
            status.ok(format!("Loaded preset “{}”.", preset.name));
        }
        // The zones start at the values the parameters have, so the tree does
        // not change until a zone is edited.
        params.seed_zones();
        if let Some(path) = &options.leaf_texture {
            materials.leaf_texture = path.clone();
        }
        // The graph follows the tree that was chosen above.
        let graph_doc = GraphDoc::from_params(&params);

        let wind = Wind {
            strength: options.wind_strength.clamp(0.0, 1.0),
            ..Wind::default()
        };
        let lod_count = options.lod_count.clamp(1, LOD_COUNT);
        let growth = 1.0;
        let mut variation = Variation::small();
        variation.seed = params.seed;
        let seed_mode = SeedMode::Fixed;
        let variation_index = 0u64;
        let variation_row = false;
        let effective = variation.apply_individual(&params, seed_mode, variation_index);
        let started = Instant::now();
        let lods =
            generator::generate_lods_with_materials(&effective, lod_count, growth, &materials);
        let generation_ms = started.elapsed().as_secs_f64() * 1000.0;
        let still_tree = lods[0].clone();
        let tree = still_tree.clone();
        let mut viewport = Viewport::new(&render_state);
        viewport.upload_single_tree(
            &render_state,
            &still_tree,
            &TreeMesh::default(),
            &materials.for_lod(0),
            params.seed,
        );
        if let Some(path) = &options.leaf_texture {
            viewport.load_texture(&render_state, MaterialSlot::Leaves, path)?;
        }

        let mut camera = OrbitCamera::default();
        camera.frame(still_tree.bounds.size().y);
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = std::fs::create_dir_all(species::SPECIES_DIR);
            let _ = std::fs::create_dir_all(presets_dir());
        }
        let user_species = scan_user_species();
        let graph = generator::node_graph(&effective, growth);
        let stats = generator::mesh_stats(&effective, growth, 0);
        let logged_status = status.message.clone();
        // The active material set holds the materials the tree starts with, so
        // the Material Sets row and the tree agree.
        let mut studio = crate::tree::studio::Studio::default();

        studio.store_active(&materials);
        let base_leaf = materials.leaf_color;
        let base_bark = materials.bark_color;
        let export_folder = "examples/export/".to_owned();
        let export_path = default_game_export_path(&export_folder, &options.file_path);

        Ok(Self {
            render_state,
            wind_wizard: false,
            settings_scroll: 0.0,
            studio_scroll: 0.0,
            export_folder,
            export_run: None,
            export_path,
            export_format: crate::game_export::GameExportFormat::Glb,
            export_lod0: true,
            export_lod1: true,
            export_lod2: true,
            export_billboard: true,
            export_drop: crate::game_export::DEFAULT_DROP,
            export_wind_bake: false,
            export_wind_seconds: crate::export::wind_bake::WindBake::default().seconds,
            export_wind_fps: crate::export::wind_bake::WindBake::default().fps,
            export_growth_bake: false,
            export_growth_seconds: crate::export::growth_bake::GrowthBake::default().seconds,
            export_growth_years_per_second: 0.0,
            export_billboard_views: crate::billboard::DEFAULT_VIEWS,
            export_billboard_atlas: crate::billboard::DEFAULT_ATLAS_SIZE,
            export_progress: String::new(),
            export_result: String::new(),
            game_export_run: None,
            #[cfg(target_arch = "wasm32")]
            pending_texture_slot: None,
            viewport,
            built_params: Some(effective.clone()),
            built_growth: Some(growth),
            built_variation: Some((variation, seed_mode, variation_index, variation_row)),
            params,
            variation,
            seed_mode,
            variation_index,
            variation_row,
            materials,
            wind,
            growth,
            still_tree,
            lods,
            lod_count,
            built_lod_count: Some(lod_count),
            billboard_enabled: false,
            billboard: None,
            built_billboard: Some(BillboardKey::off()),
            tree,
            tree_posed: false,
            camera,
            mode: DisplayMode::Lit,
            generation_ms,
            file_path: options.file_path,
            user_species,
            status,
            theme,
            theme_mode,
            applied_theme: theme_mode,
            density: crate::ui::tokens::Density::Dense,
            applied_density: crate::ui::tokens::Density::Dense,
            toasts: crate::ui::kit::ToastHost::new(),
            panel_drawer_open: false,
            workbench_open: false,
            settings_open: false,
            settings_category: crate::ui::settings_screen::SettingsCategory::Appearance,
            settings_search: String::new(),
            settings_collapsed: [false; 5],
            settings_preview_collapsed: false,
            settings: crate::settings::Settings::default(),
            applied_settings: crate::settings::Settings::default(),
            now: 0.0,
            persist_theme: false,
            selected_preset,
            selected_species,
            selected_library: None,
            species_browser_window: false,
            species_search: String::new(),
            species_group: None,
            species_family: None,
            branch_pick: None,
            branch_ui_dragging: false,
            species_thumbnails: Vec::new(),
            species_thumb_key: None,
            species_preview: None,
            species_preview_key: None,
            variation_presets: variation_preset::saved_presets(Path::new(
                variation_preset::VARIATION_DIR,
            )),
            variation_preset_name: String::new(),
            variation_preset: None,
            variation_status: String::new(),
            sculpt_brush: SculptBrush::default(),
            sculpt_cursor: None,
            sculpt_last_point: None,
            sculpt_base_lods: None,
            layout: Layout::default(),
            timeline: Timeline::default(),
            toggles: Toggles::default(),
            log: vec![LogLine {
                text: "Grove ready.".to_owned(),
                level: LogLevel::Info,
            }],
            node_view: NodeView::default(),
            graph_edit: GraphEdit::default(),
            graph_doc,
            undo: Vec::new(),
            redo: Vec::new(),
            selected_link: None,
            node_settings: false,
            graph,
            stats,
            draw_ms: 0.0,
            wind_pose_ms: 0.0,
            pose_cache: crate::wind::PoseCache::default(),
            threads: {
                #[cfg(not(target_arch = "wasm32"))]
                {
                    std::thread::available_parallelism()
                        .map(|count| count.get())
                        .unwrap_or(1)
                }
                #[cfg(target_arch = "wasm32")]
                {
                    1
                }
            },
            wind_window: false,
            scene_window: false,
            roots_group: 0,
            variation_window: false,
            about_window: false,
            atlas_run: None,
            atlas_view: None,
            atlas_window: false,
            atlas_padding: crate::export::atlas::DEFAULT_PADDING,
            atlas_size: crate::export::atlas::DEFAULT_MAX_SIZE,
            atlas_progress: String::new(),
            atlas_bark_texture: None,
            atlas_leaf_texture: None,
            tool: Tool::Select,
            tree_visible: true,
            season: Season::Summer,
            studio,
            file_menu_open: false,
            season_density: 1.0,
            season_factor: 1.0,
            season_amount: 1.0,
            season_base_leaf: base_leaf,
            season_base_bark: base_bark,
            season_applied_leaf: base_leaf,
            season_applied_bark: base_bark,
            season_applied_density: 1.0,
            season_blend: 1.0,
            season_blend_seconds: crate::tree::season::default_blend_seconds(),
            season_blend_from: Season::Summer,
            season_animating: false,
            season_blend_lods: None,
            season_window: false,
            season_thumbs: Vec::new(),
            season_thumb_key: None,
            season_thumb_revision: 0,
            season_thumb_texture_revision: 0,
            season_thumb_textures: Vec::new(),
            season_window_error: None,
            stage: GrowthStage::Mature,
            stage_blend: 0.0,
            stage_spread: 0.0,
            age: None,
            lifespan: preset_lifespan,
            growth_rate: preset_growth_rate,
            growth_window: false,
            live_growth_window: false,
            ecosystem_presets: crate::tree::ecosystem_preset::all_presets(Path::new(
                crate::tree::ecosystem_preset::ECOSYSTEM_DIR,
            )),
            ecosystem_selected: 0,
            ecosystem_preset_name: "Oak woodland".to_owned(),
            ecosystem_status: String::new(),
            live_edit: false,
            live_preview_frames: 0,
            settled_rebuilds: 0,
            growth_playing: false,
            ground_cover_window: false,
            generation_scroll: None,
            forest_controls_scroll: None,
            output_scroll: None,
            growth_thumbs: Vec::new(),
            growth_thumb_key: None,
            growth_thumb_revision: 0,
            growth_thumb_texture_revision: 0,
            growth_thumb_textures: Vec::new(),
            growth_window_error: None,
            age_thumbs: Vec::new(),
            age_thumb_key: None,
            age_thumb_revision: 0,
            age_thumb_texture_revision: 0,
            age_thumb_textures: Vec::new(),
            scene_object: SceneObject::Tree,
            show: ShowAids::default(),
            freehand: Vec::new(),
            node_menu: None,
            ground_color: [0.22, 0.24, 0.20],
            ground_size: 24.0,
            selected_zone: 0,
            properties_scroll: 0.0,
            sun_angle: 42.0,
            sun_color: [1.0, 0.96, 0.88],
            collision: false,
            close_confirm: false,
            logged_status,
            shader_window: false,
            shader_target: crate::tree::shader::ShaderTarget::Bark,
            shader_selected: None,
            shader_selected_link: None,
            shader_pan: egui::Vec2::ZERO,
            shader_zoom: 1.0,
            shader_wire_from: None,
            shader_status: String::new(),
            bake_status: Vec::new(),
            lod_material_level: 0,
            forest_tiles: None,
            paint_undo: Vec::new(),
            paint_redo: Vec::new(),
            paint_cursor: None,
            paint_points: Vec::new(),
            streamer: None,
            built_stream_tiles: None,
            stream_stats: None,
            viewport_aspect: 1.6,
            ecosystem_playing: false,
            last_paint_tiles: 0,
            last_paint_built: 0,
            last_rebuilt_trees: 0,
            built_lod_preview: false,
            built_single_lods: vec![(0, 1.0)],
            ground_props: crate::tree::props::GroundProps::default(),
            look: crate::tree::look::Look::default(),
            lighting_open: false,
            props_open: false,
            ground_props_mesh: crate::tree::props::GroundPropsMesh::default(),
            built_ground_props: None,
            scene_mode: SceneMode::SingleTree,
            built_forest_eye: [0.0; 3],
            built_forest_fov: 0.0,
            forest: ForestParams::default(),
            forest_scene: None,
            built_forest: None,
            built_forest_billboard: None,
            built_forest_distance: 0.0,
            forest_cards: TreeMesh::default(),
            forest_export_lod: 0,
            forest_export_shared: true,
            forest_species_edit: None,
            library_saved: scan_library(),
            loaded_setup: None,
            selected_setup: None,
            library_name: String::new(),
            library_rename: None,
            library_open: false,
            forest_action_undo: Vec::new(),
            forest_action_redo: Vec::new(),
            paint_edit_seq: 0,
            tree_edit_seq: 0,
            edit_counter: 1,
            last_rebuild_note: String::new(),
            selection_rect: None,
            individuals: Vec::new(),
            individual_thumbnails: Vec::new(),
            individual_name: String::new(),
            individuals_window: false,
            leaf_editor_open: false,
            leaf_draft: crate::tree::leaf_shape::CustomLeafShape::from_builtin(
                crate::model::LeafShapeKind::Maple,
            ),
            leaf_draw_mode: crate::tree::leaf_shape::LeafDrawMode::Point,
            leaf_selected_point: None,
            leaf_dragging_point: None,
            leaf_lasso: Vec::new(),
            leaf_library: Vec::new(),
            leaf_editor_status: String::new(),
            leaf_editor_status_ok: true,
            plant_arch_open: false,
            plant_arch_tab: 0,
            plant_arch_status: String::new(),
            plant_arch_status_ok: true,
            plant_arch_species_name: "Garden birch".to_owned(),
            plant_arch_custom_species: None,
            plant_arch_custom_library: Vec::new(),
            plant_arch_graph: None,
            plant_arch_graph_fingerprint: 0,
            plant_arch_export_status: String::new(),
            authoring_open: false,
            authoring_tab: 0,
            authoring_status: String::new(),
            authoring_status_ok: true,
            authoring_project: None,
            authoring_selected_instance: 0,
            authoring_preview: None,
            authoring_preview_triangles: 0,
            leaf_texture_thumbs: std::collections::HashMap::new(),
            individuals_status: String::new(),
            browser_individuals_loaded: false,
            swap_species: String::new(),
            selected_age: 0.0,
            individual_rename: None,
            force_full_rebuild: false,
        })
    }

    /// The generator settings for the individual the single plant shows.
    pub fn effective_params(&self) -> TreeParams {
        self.variation
            .apply_individual(&self.params, self.seed_mode, self.variation_index)
    }

    fn variation_key(&self) -> (Variation, SeedMode, u64, bool) {
        (
            self.variation.clamped(),
            self.seed_mode,
            self.variation_index,
            self.variation_row,
        )
    }

    /// Four individuals of the same species in one row, for the row view.
    fn build_variation_row(&self) -> TreeMesh {
        let base = self
            .variation
            .apply_individual(&self.params, self.seed_mode, 0);
        let meshes: Vec<TreeMesh> = (0..4)
            .map(|index| {
                let params = if index == 0 {
                    base.clone()
                } else {
                    self.variation.apply_individual(
                        &self.params,
                        self.seed_mode,
                        self.variation_index + index,
                    )
                };
                let staged = self.look_params(&params);
                let mut mesh = generator::generate_level(&staged, 0, self.growth);
                generator::bake_tree(&mut mesh, &self.materials);
                mesh
            })
            .collect();
        let width = meshes
            .iter()
            .filter(|mesh| mesh.bounds.is_valid())
            .map(|mesh| (mesh.bounds.max.x - mesh.bounds.min.x).max(0.5))
            .fold(1.0f32, f32::max);
        let spacing = width * 0.88;
        let trees: Vec<crate::tree::forest::ForestTree> = (0..4)
            .map(|index| crate::tree::forest::ForestTree {
                instance: TreeInstance {
                    index: index as u32,
                    position: [(index as f32 - 1.5) * spacing, 0.0],
                    ground_height: 0.0,
                    rotation_degrees: 0.0,
                    scale: 1.0,
                    seed_offset: self.variation_index + index,
                    species: 0,
                    tint: [1.0, 1.0, 1.0],
                    tilt_degrees: [0.0, 0.0],
                    shade: 0.0,
                    survival: 1.0,
                    competition_speed: 1.0,
                    soil_height: 1.0,
                    soil_leaf: 1.0,
                    age: None,
                },
                level: 0,
                mesh: meshes[index as usize].clone(),
                species_name: String::new(),
                materials: self.materials.clone(),
                season: self.season,
                season_amount: self.season_amount,
                stage: self.stage,
                stage_blend: self.stage_blend,
                stage_spread: 0.0,
                age: None,
                growth_speed: 1.0,
                overrides: Default::default(),
                shade: 0.0,
            })
            .collect();
        let mut out = TreeMesh::default();
        compose(&trees, &meshes, &mut out);
        out
    }

    fn rebuild_if_changed(&mut self) {
        if self.scene_mode.is_forest() {
            // The forest settles its season with its own rebuild, so the
            // single-tree GPU blend stops here.
            self.season_animating = false;
            self.season_blend = 1.0;
            self.season_blend_from = self.season.previous();
            self.season_blend_lods = None;
            self.rebuild_forest();
            return;
        }
        let key_variation = self.variation_key();
        let individual =
            self.variation
                .apply_individual(&self.params, self.seed_mode, self.variation_index);
        let effective = self.look_params(&individual);
        let tree_stale = self.built_params.as_ref() != Some(&effective)
            || self.built_variation != Some(key_variation)
            || self.built_lod_count != Some(self.lod_count)
            || self.built_growth != Some(self.growth);
        if tree_stale && (self.season_animating || self.season_blend_lods.is_some()) {
            // A tree edit during a season blend settles the season at once;
            // the rebuild below uploads the settled seasonal mesh. A running
            // blend with no edit is left alone: the blend only moves uniform
            // values and keeps its base-density mesh.
            self.season_animating = false;
            self.season_blend = 1.0;
            self.season_blend_from = self.season.previous();
            self.season_blend_lods = None;
            self.push_forest_wind();
        }
        let preview_stale = self.built_lod_preview != self.toggles.lod_preview;
        let key = self.billboard_key();
        if !tree_stale && !preview_stale && self.built_billboard.as_ref() == Some(&key) {
            self.sync_single_lod_fade();
            return;
        }
        if tree_stale {
            let started = Instant::now();
            if self.variation_row {
                self.sculpt_base_lods = None;
                self.lods = vec![self.build_variation_row()];
            } else if !effective.sculpt.is_empty() {
                // Apply the sculpt on top of cached unsculpted LODs. During a
                // dragged stroke only the dabs are applied again; the plant
                // is not rebuilt.
                let mut bare = effective.clone();
                bare.sculpt = crate::tree::sculpt::Sculpt::default();
                let base = match &self.sculpt_base_lods {
                    Some((key, growth, count, lods))
                        if *key == bare && *growth == self.growth && *count == self.lod_count =>
                    {
                        lods.clone()
                    }
                    _ => {
                        let lods =
                            generator::generate_lods_grown(&bare, self.lod_count, self.growth);
                        self.sculpt_base_lods =
                            Some((bare.clone(), self.growth, self.lod_count, lods.clone()));
                        lods
                    }
                };
                self.lods = base
                    .into_iter()
                    .map(|mut mesh| {
                        crate::tree::sculpt::apply(&mut mesh, &effective.sculpt);
                        mesh
                    })
                    .collect();
            } else {
                self.sculpt_base_lods = None;
                self.lods = generator::generate_lods_with_materials(
                    &effective,
                    self.lod_count,
                    self.growth,
                    &self.materials,
                );
            }
            generator::apply_bakes(&mut self.lods, &self.materials);
            self.still_tree = self.lods.first().cloned().unwrap_or_default();
            self.tree = self.still_tree.clone();
            self.tree_posed = false;
            // The baked wind terms belong to the old tree.
            self.pose_cache = crate::wind::PoseCache::default();
            self.generation_ms = started.elapsed().as_secs_f64() * 1000.0;
            self.built_params = Some(effective.clone());
            self.built_variation = Some(key_variation);
            self.built_lod_count = Some(self.lod_count);
            self.built_growth = Some(self.growth);
            self.graph = generator::node_graph(&effective, self.growth);
            self.stats = generator::mesh_stats(&effective, self.growth, 0);
            self.upload_single_lods();
            // The billboard is baked from the still tree, so a new tree makes
            // the old bake stale even when its own settings did not change.
            self.built_billboard = None;
        }
        if preview_stale {
            self.built_lod_preview = self.toggles.lod_preview;
            self.upload_single_lods();
            self.tree_posed = false;
        }
        if self.built_billboard.as_ref() != Some(&key) {
            self.refresh_billboard();
            self.built_billboard = Some(key);
        }
    }

    /// The mesh the viewport shows: LOD0, or the last level when the LOD
    /// preview is on.
    pub(crate) fn shown_tree(&self) -> &TreeMesh {
        if self.toggles.lod_preview {
            let level = self.lod_for_projected_height();
            self.lods.get(level).unwrap_or(&self.still_tree)
        } else {
            &self.still_tree
        }
    }

    /// The single-tree LOD draws for the current camera: level 0 alone with
    /// LOD preview off, the hard-switch level alone outside a fade band, or
    /// the outgoing and incoming levels with complementary signed weights
    /// inside one. Mirrors the forest's band, centred on each switch size
    /// because the preview keeps no hysteresis state.
    pub fn single_lod_draws(&self) -> Vec<(usize, f32)> {
        let count = self.lods.len().min(crate::lod::LOD_COUNT as usize);
        if !self.toggles.lod_preview || count <= 1 {
            return vec![(0, 1.0)];
        }
        let height = self.params.trunk_height.max(0.1);
        let distance = self.camera.distance.max(0.1);
        let half_fov = 22.5_f32.to_radians();
        let fraction = (height / (2.0 * distance * half_fov.tan())).clamp(0.0, 1.0);
        let level = self.lod_for_projected_height();
        let (targets, used) = crate::tree::forest::single_lod_fade_targets(
            level,
            fraction,
            self.params.lod_switch,
            count,
            self.forest.lod_fade,
        );
        targets[..used].to_vec()
    }

    /// Upload the single tree's LOD draws through the instanced path: one
    /// group outside a fade band, two inside one.
    fn upload_single_lods(&mut self) {
        let draws = self.single_lod_draws();
        let view_lods: &[TreeMesh] = match (&self.season_blend_lods, self.scene_mode.is_forest()) {
            (Some(lods), false) => lods.as_slice(),
            _ => &self.lods,
        };
        let entries: Vec<(&TreeMesh, f32)> = draws
            .iter()
            .map(|(level, fade)| (view_lods.get(*level).unwrap_or(&self.still_tree), *fade))
            .collect();
        let materials = self
            .effective_materials()
            .for_lod(draws.first().map_or(0, |(level, _)| *level));
        self.viewport.upload_single_tree_lods(
            &self.render_state,
            &entries,
            &self.forest_cards,
            &materials,
            self.params.seed,
        );
        self.built_single_lods = draws;
        self.tree_posed = false;
    }

    /// Refresh the single tree's crossfade weights after a camera move. A
    /// weight change only rewrites the instance buffer; a change of level
    /// uploads the LOD draws again. Does nothing while the forest is shown.
    fn sync_single_lod_fade(&mut self) {
        if self.scene_mode.is_forest() {
            return;
        }
        let draws = self.single_lod_draws();
        if draws == self.built_single_lods {
            return;
        }
        let same_levels = draws.len() == self.built_single_lods.len()
            && draws
                .iter()
                .zip(&self.built_single_lods)
                .all(|(left, right)| left.0 == right.0);
        if same_levels
            && !draws.is_empty()
            && self.viewport.set_single_fade(
                &self.render_state,
                draws[0].1,
                draws.get(1).map(|(_, fade)| *fade),
            )
        {
            self.built_single_lods = draws;
            return;
        }
        self.upload_single_lods();
    }

    fn billboard_key(&self) -> BillboardKey {
        if !self.billboard_enabled {
            return BillboardKey::off();
        }
        let settings = self.billboard_settings();
        BillboardKey {
            enabled: true,
            bark_color: self.materials.bark_color,
            leaf_color: self.materials.leaf_color,
            leaf_texture: self.materials.leaf_texture.clone(),
            // Any change to a node shader graph bakes the billboard again.
            shaders: serde_json::to_string(&self.materials.shaders).unwrap_or_default(),
            growth: self.growth,
            views: settings.views,
            atlas_size: settings.atlas_size,
        }
    }

    pub(crate) fn billboard_settings(&self) -> billboard::BillboardSettings {
        billboard::BillboardSettings {
            views: self.export_billboard_views,
            atlas_size: self.export_billboard_atlas,
        }
        .clamped()
    }

    fn refresh_billboard(&mut self) {
        self.billboard = if self.billboard_enabled {
            match billboard::bake_with_settings(
                &self.still_tree,
                &self.materials,
                self.params.billboard_planes,
                self.billboard_settings(),
            ) {
                Ok(billboard) => Some(billboard),
                Err(error) => {
                    self.status.error(error);
                    None
                }
            }
        } else {
            None
        };
    }

    /// Pose the tree for this frame and show it. The pose is a pure function of
    /// the still tree, the wind settings and the app time.
    ///
    /// The posed mesh keeps its buffers. A frame writes positions only, so the
    /// cost is one read of the baked weights and one write per vertex.
    fn animate(&mut self, ui: &egui::Ui) {
        if self.scene_mode.is_forest() {
            self.animate_forest(ui);
            return;
        }
        let wind_on = self.toggles.wind_on && self.wind.is_moving() && self.wind.speed > 0.0;
        // The single tree bends on the GPU through the same instanced shader
        // and wind uniform as the forest, so a frame writes the clock and the
        // wind settings, not the vertices. The CPU pose stays in `wind.rs`
        // as the reference the GPU shader is tested against.
        self.push_forest_wind();
        self.wind_pose_ms = 0.0;
        self.tree_posed = wind_on;
        if wind_on && self.timeline.playing {
            ui.ctx().request_repaint();
        }
    }

    /// Refresh the forest tree by tree and report how many trees were built
    /// again. Returns `None` when there is no built forest.
    fn refresh_forest_incremental(
        &mut self,
        camera: &ForestCamera,
        effective: &crate::model::TreeParams,
        built: &ForestParams,
    ) -> Option<crate::tree::forest::TileRebuild> {
        let base_params = self.season_base_params();
        let base_materials = self.season_base_materials();
        let variation = ForestVariation {
            variation: self.variation.clamped(),
            seed_mode: self.seed_mode,
            individual_offset: self.variation_index,
        };
        let forest = self.forest.clone();
        let reason = if self.live_edit {
            "Live preview"
        } else if built.tree_actions != forest.tree_actions {
            let added = forest
                .tree_actions
                .get(built.tree_actions.len()..)
                .unwrap_or(&[]);
            if !added.is_empty()
                && added.iter().all(|action| {
                    matches!(action.kind, crate::tree::forest::TreeActionKind::Age { .. })
                })
            {
                "Growth edit"
            } else {
                "Tree edit"
            }
        } else if built.timeline != forest.timeline {
            "Ecosystem timeline"
        } else if built.environment != forest.environment
            || built.ecosystem != forest.ecosystem
            || base_params.roots.obstacles
                != self
                    .built_params
                    .as_ref()
                    .map(|p| p.roots.obstacles.clone())
                    .unwrap_or_else(|| base_params.roots.obstacles.clone())
        {
            "Environment edit"
        } else if built.stage != forest.stage
            || built.stage_blend != forest.stage_blend
            || built.stage_spread != forest.stage_spread
            || built.age != forest.age
            || built.age_spread != forest.age_spread
            || built.lifespan != forest.lifespan
            || built.growth_rate != forest.growth_rate
        {
            "Growth edit"
        } else {
            "Forest update"
        };
        let report = self.forest_scene.as_mut()?.refresh(
            &base_params,
            &base_materials,
            &forest,
            Some(&variation),
            self.growth,
            camera,
        );
        self.forest = forest;
        self.built_forest = Some(self.forest.clone());
        self.built_params = Some(effective.clone());
        self.built_variation = Some(self.variation_key());
        self.built_growth = Some(self.growth);
        self.built_lod_count = Some(self.lod_count);
        let (rebuilt, total, tiles) = (
            report.trees_rebuilt,
            self.forest_scene.as_ref().map_or(0, ForestScene::len),
            report.tiles,
        );
        self.generation_ms = report.ms;
        self.last_rebuilt_trees = rebuilt;
        self.last_rebuild_note = if reason == "Live preview" {
            format!("Live preview: rebuilt {rebuilt} of {total} trees in {tiles} tiles")
        } else if report.full_pass {
            format!(
                "Full pass (wholesale change): rebuilt all {} trees in {} tiles in {:.1} ms",
                total, tiles, report.ms
            )
        } else {
            format!(
                "{reason}: rebuilt {} of {} trees in {} tiles",
                rebuilt, total, tiles
            )
        };
        let billboard_settings = self.billboard_settings();
        self.built_forest_billboard =
            Some((billboard_settings.views, billboard_settings.atlas_size));
        self.forest_tiles = if self.forest.streaming.on {
            Some(crate::tree::paint::tiles(&self.forest))
        } else {
            self.forest_scene.as_ref().map(|scene| {
                crate::tree::paint::tiles_from_instances(
                    scene.trees.iter().map(|tree| tree.instance),
                )
            })
        };
        self.built_forest_eye = self.camera.eye().to_array();
        self.built_forest_fov = self.camera.fov_degrees;
        self.built_forest_distance = self.camera.distance;
        self.tree_posed = false;
        if let Some(scene) = &self.forest_scene {
            scene.compose_posed(&mut self.tree);
            scene.compose_cards(&mut self.forest_cards);
        }
        self.viewport.upload_tree(&self.render_state, &self.tree);
        self.viewport
            .upload_cards(&self.render_state, &self.forest_cards);
        self.upload_forest_groups();
        Some(report)
    }

    /// Build the forest again when the tree, the forest values or the LOD count
    /// changed, and re-level it when a zoom changed a tree's level.
    fn rebuild_forest(&mut self) {
        let billboard_settings = self.billboard_settings();
        self.forest.stage = self.stage;
        self.forest.stage_blend = self.stage_blend;
        self.forest.stage_spread = self.stage_spread;
        self.forest.age = self.age;
        self.forest.lifespan = self.lifespan;
        self.forest.growth_rate = self.growth_rate;
        let individual = self.effective_params();
        let effective = self.look_params(&individual);
        let key_variation = self.variation_key();
        let layout_stale = match &self.built_forest {
            Some(built) => !built.same_layout(&self.forest),
            None => true,
        };
        let stale = self.built_params.as_ref() != Some(&effective)
            || self.built_variation != Some(key_variation)
            || self.built_growth != Some(self.growth)
            || self.built_lod_count != Some(self.lod_count)
            || layout_stale
            || self.built_forest_billboard
                != Some((billboard_settings.views, billboard_settings.atlas_size));
        let camera = ForestCamera::new(
            self.camera.eye(),
            self.camera.fov_degrees,
            &self.params,
            self.lod_count,
        );
        // Streaming: only the visible stream tiles hold meshes. A camera move
        // or a forest edit refreshes the visible tiles through the same reuse
        // path; full rebuilds build only the visible tiles too.
        if self.forest.streaming.on
            && self.forest_scene.is_some()
            && self.built_forest.is_some()
            && !stale
            && !self.force_full_rebuild
        {
            let forest = self.forest.clamped();
            let built = self.built_forest.clone().unwrap_or_else(|| forest.clone());
            let aspect = self.viewport_aspect.max(0.1);
            let forest_changed = built != forest || self.streamer.is_none();
            if forest_changed {
                self.streamer = Some(crate::tree::streaming::StreamingForest::new(&forest));
            }
            let streamer = self.streamer.as_mut().expect("streamer set above");
            let before = streamer.resident().clone();
            let step = streamer.update_for_camera(&camera, &forest.streaming, aspect);
            let stats = (
                step.resident_tiles,
                step.total_tiles,
                step.resident_trees,
                step.total_trees,
            );
            let resident = streamer.resident().clone();
            let visible_changed =
                before != resident || self.built_stream_tiles.as_ref() != Some(&before);
            if forest_changed || visible_changed {
                self.refresh_streaming_scene(&camera, &forest, &resident, stats);
                return;
            }
        }
        // A change to one species entry (its definition, tint, LOD cap and so
        // on) rebuilds only that species' trees, tile by tile, instead of the
        // whole forest.
        let one_species = if !layout_stale
            && !self.forest.streaming.on
            && self.built_params.as_ref() == Some(&effective)
            && self.built_variation == Some(key_variation)
            && self.built_growth == Some(self.growth)
            && self.built_lod_count == Some(self.lod_count)
            && self.built_forest_billboard
                == Some((billboard_settings.views, billboard_settings.atlas_size))
        {
            self.built_forest.as_ref().and_then(|built| {
                if built.season != self.season
                    || built.season_amount != self.season_amount
                    || built.stage != self.stage
                    || built.stage_blend != self.stage_blend
                    || built.stage_spread != self.stage_spread
                    || built.age != self.age
                    || built.lifespan != self.lifespan
                    || built.growth_rate != self.growth_rate
                {
                    return None;
                }
                let old = &built.species;
                let new = &self.forest.species;
                if old.len() != new.len() || old.is_empty() {
                    return None;
                }
                if old
                    .iter()
                    .zip(new)
                    .any(|(a, b)| (a.share - b.share).abs() > 1e-6)
                {
                    return None;
                }
                let changed: Vec<usize> = old
                    .iter()
                    .zip(new)
                    .enumerate()
                    .filter(|(_, (a, b))| a != b)
                    .map(|(index, _)| index)
                    .collect();
                if changed.len() == 1 {
                    Some(changed[0])
                } else {
                    None
                }
            })
        } else {
            None
        };
        if let Some(index) = one_species {
            let base_params = self.season_base_params();
            let base_materials = self.season_base_materials();
            let variation = ForestVariation {
                variation: self.variation.clamped(),
                seed_mode: self.seed_mode,
                individual_offset: self.variation_index,
            };
            let mut forest = self.forest.clone();
            forest.season = self.season;
            forest.season_amount = self.season_amount;
            forest.stage = self.stage;
            forest.stage_blend = self.stage_blend;
            forest.stage_spread = self.stage_spread;
            forest.age = self.age;
            forest.lifespan = self.lifespan;
            forest.growth_rate = self.growth_rate;
            let growth = self.growth;
            let outcome = self.forest_scene.as_mut().map(|scene| {
                let tiles: std::collections::BTreeSet<(i32, i32)> = scene
                    .trees
                    .iter()
                    .filter(|tree| tree.instance.species as usize == index)
                    .map(|tree| crate::tree::paint::tile_key(tree.instance.position))
                    .collect();
                let report = scene.rebuild_tiles(
                    &base_params,
                    &base_materials,
                    &forest,
                    Some(&variation),
                    growth,
                    &camera,
                    &tiles,
                    Some(index),
                );
                let trees: Vec<TreeInstance> =
                    scene.trees.iter().map(|tree| tree.instance).collect();
                (report, trees)
            });
            if let Some((report, trees)) = outcome {
                self.last_rebuilt_trees = report.trees_rebuilt;
                self.forest = forest;
                self.built_forest = Some(self.forest.clone());
                self.forest_tiles = if self.forest.streaming.on {
                    Some(crate::tree::paint::tiles(&self.forest))
                } else {
                    Some(crate::tree::paint::tiles_from_instances(trees))
                };
                self.built_forest_eye = self.camera.eye().to_array();
                self.built_forest_fov = self.camera.fov_degrees;
                self.built_forest_distance = self.camera.distance;
                self.tree_posed = false;
                self.upload_forest_groups();
                return;
            }
        }
        // An environment, ecosystem, growth, obstacle or selective tree edit
        // refreshes the scene tree by tree: far trees and unchanged trees keep
        // their built meshes. A layout change, variation change, growth
        // factor, LOD count or billboard setting still does a full rebuild.
        let force_full = std::mem::take(&mut self.force_full_rebuild);
        let forest_billboard_key = (billboard_settings.views, billboard_settings.atlas_size);
        let billboards_stale = self.built_forest_billboard != Some(forest_billboard_key);
        let hard_reset = force_full;
        let fresh_billboards = if !hard_reset && billboards_stale {
            let base_params = self.season_base_params();
            let base_materials = self.season_base_materials();
            let sources = crate::tree::forest::species_billboard_sources(
                &base_params,
                &base_materials,
                &self.forest,
                self.growth,
            );
            Some(
                sources
                    .iter()
                    .map(|(_, mesh, materials)| {
                        crate::billboard::bake_with_settings(
                            mesh,
                            materials,
                            self.params.billboard_planes,
                            billboard_settings,
                        )
                        .ok()
                    })
                    .collect::<Vec<Option<crate::billboard::Billboard>>>(),
            )
        } else {
            None
        };
        if let (Some(scene), Some(billboards)) = (self.forest_scene.as_mut(), fresh_billboards) {
            scene.set_billboards(billboards);
        }
        if !hard_reset
            && self.forest_scene.is_some()
            && let Some(built) = self.built_forest.clone()
        {
            let selection_only = built.tree_actions == self.forest.tree_actions
                && built.environment == self.forest.environment
                && built.ecosystem == self.forest.ecosystem
                && built.stage == self.forest.stage
                && built.stage_blend == self.forest.stage_blend
                && built.stage_spread == self.forest.stage_spread
                && built.age == self.forest.age
                && built.age_spread == self.forest.age_spread
                && built.lifespan == self.forest.lifespan
                && built.growth_rate == self.forest.growth_rate
                && built.season == self.forest.season
                && (built.season_amount - self.forest.season_amount).abs() < 1e-6
                && built.ground_layer == self.forest.ground_layer
                && built.ground_paint_strokes == self.forest.ground_paint_strokes
                && built.timeline == self.forest.timeline
                && built.streaming == self.forest.streaming
                && self.built_params.as_ref() == Some(&effective)
                && built.selected_trees != self.forest.selected_trees;
            if selection_only {
                if let Some(forest) = self.built_forest.as_mut() {
                    forest.selected_trees = self.forest.selected_trees.clone();
                }
                return;
            }
            let changed = self.built_params.as_ref() != Some(&effective)
                || built.tree_actions != self.forest.tree_actions
                || built.environment != self.forest.environment
                || built.ecosystem != self.forest.ecosystem
                || built.stage != self.forest.stage
                || built.stage_blend != self.forest.stage_blend
                || built.stage_spread != self.forest.stage_spread
                || built.age != self.forest.age
                || built.age_spread != self.forest.age_spread
                || built.lifespan != self.forest.lifespan
                || built.growth_rate != self.forest.growth_rate
                || built.season != self.forest.season
                || (built.season_amount - self.forest.season_amount).abs() > 1e-6
                || built.ground_layer != self.forest.ground_layer
                || built.selected_trees != self.forest.selected_trees
                || layout_stale
                || self.built_variation != Some(key_variation)
                || self.built_growth != Some(self.growth)
                || self.built_lod_count != Some(self.lod_count)
                || billboards_stale
                || built != self.forest;
            if changed
                && !self.forest.streaming.on
                && self
                    .refresh_forest_incremental(&camera, &effective, &built)
                    .is_some()
            {
                return;
            }
        }
        if !stale {
            if let Some(built) = self.built_forest.as_mut() {
                built.paint = self.forest.paint.clamped();
            }
            let eye = self.camera.eye();
            let moved = (eye.x - self.built_forest_eye[0]).abs() > 0.05
                || (eye.y - self.built_forest_eye[1]).abs() > 0.05
                || (eye.z - self.built_forest_eye[2]).abs() > 0.05
                || (self.camera.fov_degrees - self.built_forest_fov).abs() > 0.1
                || (self.camera.distance - self.built_forest_distance).abs() > 0.05;
            if moved {
                let changed = self
                    .forest_scene
                    .as_mut()
                    .map(|scene| scene.relevel(&camera))
                    .unwrap_or(false);
                if changed {
                    if let Some(scene) = &self.forest_scene {
                        scene.compose_posed(&mut self.tree);
                        scene.compose_cards(&mut self.forest_cards);
                    }
                    self.tree_posed = false;
                    self.last_rebuilt_trees = 0;
                    self.viewport.upload_tree(&self.render_state, &self.tree);
                    self.viewport
                        .upload_cards(&self.render_state, &self.forest_cards);
                    self.upload_forest_groups();
                } else if let Some(scene) = &self.forest_scene {
                    // Same groups, moved camera: only the crossfade weights in
                    // the instance buffers change, no tree is rebuilt.
                    let plan = scene.group_plan(eye);
                    if !self.viewport.update_forest_fades(&self.render_state, &plan) {
                        self.upload_forest_groups();
                    }
                }
                self.built_forest_eye = eye.to_array();
                self.built_forest_fov = self.camera.fov_degrees;
                self.built_forest_distance = self.camera.distance;
            }
            return;
        }

        let started = Instant::now();
        // The forest season is the active season. Its species get the season
        // applied in `resolve_species`, so the builders take the base plant.
        self.forest.season = self.season;
        self.forest.season_amount = self.season_amount;
        self.forest.stage = self.stage;
        self.forest.stage_blend = self.stage_blend;
        self.forest.stage_spread = self.stage_spread;
        self.forest.age = self.age;
        self.forest.lifespan = self.lifespan;
        self.forest.growth_rate = self.growth_rate;
        let base_params = self.season_base_params();
        let base_materials = self.season_base_materials();
        // The single tree is the source of the forest, so keep it current.
        self.lods = generator::generate_lods_with_materials(
            &effective,
            self.lod_count,
            self.growth,
            &self.materials,
        );
        self.still_tree = self.lods.first().cloned().unwrap_or_default();
        self.stats = generator::mesh_stats(&effective, self.growth, 0);
        self.graph = generator::node_graph(&effective, self.growth);
        self.pose_cache = crate::wind::PoseCache::default();
        self.built_params = Some(effective.clone());
        self.built_variation = Some(key_variation);
        self.built_growth = Some(self.growth);
        self.built_lod_count = Some(self.lod_count);
        // One billboard for every species. Each far tree draws the image of
        // its own species, so bark and leaf colours stay different in the far
        // stand too.
        let sources = crate::tree::forest::species_billboard_sources(
            &base_params,
            &base_materials,
            &self.forest,
            self.growth,
        );
        let billboards: Vec<Option<crate::billboard::Billboard>> = sources
            .iter()
            .map(|(_, mesh, materials)| {
                crate::billboard::bake_with_settings(
                    mesh,
                    materials,
                    self.params.billboard_planes,
                    billboard_settings,
                )
                .ok()
            })
            .collect();
        self.built_billboard = None;
        self.built_forest_billboard =
            Some((billboard_settings.views, billboard_settings.atlas_size));
        let variation = ForestVariation {
            variation: self.variation.clamped(),
            seed_mode: self.seed_mode,
            individual_offset: self.variation_index,
        };
        if self.forest.streaming.on {
            let forest = self.forest.clamped();
            self.streamer = Some(crate::tree::streaming::StreamingForest::new(&forest));
            let aspect = self.viewport_aspect.max(0.1);
            let streamer = self.streamer.as_mut().expect("streamer set above");
            let step = streamer.update_for_camera(&camera, &forest.streaming, aspect);
            let resident = streamer.resident().clone();
            self.stream_stats = Some((
                step.resident_tiles,
                step.total_tiles,
                step.resident_trees,
                step.total_trees,
            ));
            self.built_stream_tiles = Some(resident.clone());
            self.forest_scene = Some(ForestScene::build_streaming_with_variation_and_materials(
                &base_params,
                &base_materials,
                &forest,
                &variation,
                self.growth,
                &camera,
                &billboards,
                &resident,
            ));
            self.forest_tiles = Some(crate::tree::paint::tiles(&forest));
        } else {
            self.streamer = None;
            self.built_stream_tiles = None;
            self.stream_stats = None;
            self.forest_scene = Some(ForestScene::build_with_variation_and_materials(
                &base_params,
                &base_materials,
                &self.forest,
                &variation,
                self.growth,
                &camera,
                &billboards,
            ));
            self.forest_tiles = self.forest_scene.as_ref().map(|scene| {
                crate::tree::paint::tiles_from_instances(
                    scene.trees.iter().map(|tree| tree.instance),
                )
            });
        }
        self.generation_ms = started.elapsed().as_secs_f64() * 1000.0;
        self.built_forest = Some(self.forest.clone());
        self.last_rebuilt_trees = self.forest_scene.as_ref().map_or(0, |scene| scene.len());
        if let Some((resident_tiles, total_tiles, resident_trees, total_trees)) = self.stream_stats
        {
            self.last_rebuild_note = format!(
                "Streaming: {resident_tiles} of {total_tiles} tiles visible, {resident_trees} of {total_trees} trees built"
            );
        }
        self.paint_undo.clear();
        self.paint_redo.clear();
        self.paint_points.clear();
        self.built_forest_eye = self.camera.eye().to_array();
        self.built_forest_fov = self.camera.fov_degrees;
        self.built_forest_distance = self.camera.distance;
        self.tree_posed = false;
        if let Some(scene) = &self.forest_scene {
            scene.compose_posed(&mut self.tree);
            scene.compose_cards(&mut self.forest_cards);
        }
        self.viewport.upload_tree(&self.render_state, &self.tree);
        self.viewport
            .upload_cards(&self.render_state, &self.forest_cards);
        self.upload_forest_groups();
        let terrain = self.forest.terrain_wire_lines();
        self.viewport.upload_terrain(&self.render_state, &terrain);
    }

    /// Send one instanced draw group per forest species and LOD to the
    /// viewport, each with its own shared mesh, materials and instance buffer.
    /// An empty scene returns to the single-tree draw path.
    pub(crate) fn upload_forest_groups(&mut self) {
        let eye = self.camera.eye();
        let groups: Vec<crate::renderer::ForestGroup> = match &self.forest_scene {
            Some(scene) if self.scene_mode.is_forest() => scene
                .instance_groups(eye)
                .into_iter()
                .map(|group| crate::renderer::ForestGroup {
                    name: group.name,
                    bark: group.bark,
                    leaves: group.leaves,
                    cards: group.cards,
                    materials: group.materials,
                    card_texture: group.card_texture,
                    instances: group.instances,
                    fades: group.fades,
                })
                .collect(),
            _ => Vec::new(),
        };
        self.viewport.upload_forest(&self.render_state, &groups);
        self.push_forest_wind();
    }

    /// Give the instanced forest shader the current wind settings and clock.
    fn push_forest_wind(&mut self) {
        let wind_on = self.toggles.wind_on && self.wind.is_moving() && self.wind.speed > 0.0;
        let mut wind = self.wind.clone();
        if !wind_on {
            wind.strength = 0.0;
        }
        self.viewport
            .set_forest_wind(&self.render_state, &wind, self.timeline.time);
        let season = self.season_blend_state();
        self.viewport.set_season_blend(&self.render_state, &season);
    }

    /// Pose the forest for this frame. The instanced trees bend on the GPU from
    /// one wind uniform, so a frame writes the settings and the clock, not the
    /// per-tree meshes.
    fn animate_forest(&mut self, ui: &egui::Ui) {
        let wind_on = self.toggles.wind_on && self.wind.is_moving() && self.wind.speed > 0.0;
        if self.forest_scene.is_none() {
            return;
        }
        self.push_forest_wind();
        self.wind_pose_ms = 0.0;
        self.tree_posed = wind_on;
        if wind_on && self.timeline.playing {
            ui.ctx().request_repaint();
        }
    }

    /// The mode switch at the top of the Generation column.
    pub fn scene_mode(&self) -> SceneMode {
        self.scene_mode
    }

    /// The Forest mode values.
    pub fn forest_params(&self) -> &ForestParams {
        &self.forest
    }

    /// Edit the Forest mode values, for the offscreen render options.
    pub fn forest_mut(&mut self) -> &mut ForestParams {
        &mut self.forest
    }

    /// The paint brush settings, clamped to their ranges.
    pub fn paint_brush(&self) -> PaintBrush {
        self.forest.clamped().paint
    }

    /// Change the paint brush settings. The species index is kept inside the
    /// species list, and the brush alone never rebuilds the forest.
    pub fn set_paint_brush(&mut self, brush: PaintBrush) {
        let mut brush = brush.clamped();
        brush.species = brush
            .species
            .min(self.forest.species.len().saturating_sub(1));
        self.forest.paint = brush;
    }

    /// What the paint brush edits: trees or ground cover.
    pub fn paint_target(&self) -> crate::tree::paint::PaintTarget {
        self.forest.paint_target
    }

    /// Switch the paint brush between trees and ground cover. The brush
    /// settings stay as they are.
    pub fn set_paint_target(&mut self, target: crate::tree::paint::PaintTarget) {
        self.forest.paint_target = target;
    }

    /// The ground plant species the ground brush places.
    pub fn ground_paint_species(&self) -> crate::tree::ground::GroundPlant {
        self.forest.ground_paint_species
    }

    /// Choose the ground plant species the ground brush places.
    pub fn set_ground_paint_species(&mut self, species: crate::tree::ground::GroundPlant) {
        self.forest.ground_paint_species = species;
    }

    /// Replace the Forest mode values and rebuild what changed.
    pub fn set_forest_params(&mut self, forest: ForestParams) {
        self.forest = forest.clamped();
        self.rebuild_if_changed();
    }

    /// Change the streaming settings and rebuild what changed.
    pub fn set_streaming(&mut self, streaming: crate::tree::streaming::Streaming) {
        self.forest.streaming = streaming.clamped();
        self.rebuild_if_changed();
    }

    /// The streaming readout: resident tiles, total tiles, resident trees and
    /// total trees. None while streaming is off.
    pub fn stream_stats(&self) -> Option<(usize, usize, usize, usize)> {
        self.stream_stats
    }

    /// True while the Paint tool is on in Forest mode.
    pub fn paint_active(&self) -> bool {
        self.tool == Tool::Paint && self.scene_mode.is_forest()
    }

    /// Turn the Paint tool on or off. Paint exists only in Forest mode.
    pub fn set_paint_active(&mut self, active: bool) {
        if active && self.scene_mode.is_forest() {
            self.tool = Tool::Paint;
        } else if !active && self.tool == Tool::Paint {
            self.tool = Tool::Select;
        }
    }

    /// The built forest, for the paint tests and inspectors.
    pub fn forest_scene(&self) -> Option<&ForestScene> {
        self.forest_scene.as_ref()
    }

    /// How many paint tiles the forest holds.
    pub fn forest_tile_count(&self) -> usize {
        self.forest_tiles.as_ref().map_or(0, |tiles| tiles.len())
    }

    /// The ground point under the brush this frame, when the ring is shown.
    pub fn paint_cursor(&self) -> Option<[f32; 2]> {
        self.paint_cursor
    }

    /// Tiles the last paint stroke touched and trees that stroke built.
    pub fn last_paint_tiles(&self) -> usize {
        self.last_paint_tiles
    }

    pub fn last_paint_built(&self) -> usize {
        self.last_paint_built
    }

    pub fn can_undo_paint(&self) -> bool {
        !self.paint_undo.is_empty()
    }

    pub fn can_redo_paint(&self) -> bool {
        !self.paint_redo.is_empty()
    }

    /// How many trees are at each level, when Forest mode is on.
    /// Stable keys of the trees selected in the viewport.
    pub fn selected_trees(&self) -> Vec<u32> {
        self.forest.selected_trees.clone()
    }

    /// The last forest rebuild note shown in the status bar.
    pub fn last_rebuild_note(&self) -> &str {
        &self.last_rebuild_note
    }

    /// Drop every selected tree.
    pub fn clear_tree_selection(&mut self) {
        self.forest.selected_trees.clear();
        if let Some(built) = self.built_forest.as_mut() {
            built.selected_trees.clear();
        }
    }

    fn write_tree_selection(&mut self, keys: Vec<u32>) {
        let mut sorted = keys;
        sorted.sort_unstable();
        sorted.dedup();
        self.forest.selected_trees = sorted;
        if let Some(built) = self.built_forest.as_mut() {
            built.selected_trees = self.forest.selected_trees.clone();
        }
    }

    /// Select one tree by its stable key; `additive` toggles it beside the
    /// current selection (Shift+click), otherwise it replaces the selection.
    pub fn select_tree_key(&mut self, key: u32, additive: bool) -> bool {
        let exists = self
            .forest_scene
            .as_ref()
            .is_some_and(|scene| scene.trees.iter().any(|tree| tree.instance.index == key));
        if !exists {
            if !additive {
                self.clear_tree_selection();
            }
            return false;
        }
        let mut keys = self.forest.selected_trees.clone();
        if additive {
            if let Some(position) = keys.iter().position(|value| *value == key) {
                keys.remove(position);
            } else {
                keys.push(key);
            }
        } else {
            keys = vec![key];
        }
        self.write_tree_selection(keys);
        true
    }

    fn screen_ray(&self, point: [f32; 2], viewport: [f32; 2]) -> Option<(glam::Vec3, glam::Vec3)> {
        if viewport[0] < 8.0 || viewport[1] < 8.0 {
            return None;
        }
        let ndc_x = point[0] / viewport[0] * 2.0 - 1.0;
        let ndc_y = 1.0 - point[1] / viewport[1] * 2.0;
        let inverse = self
            .camera
            .view_projection(viewport[0] / viewport[1])
            .inverse();
        let near = inverse * glam::Vec4::new(ndc_x, ndc_y, -1.0, 1.0);
        let far = inverse * glam::Vec4::new(ndc_x, ndc_y, 1.0, 1.0);
        if near.w.abs() < 1e-6 || far.w.abs() < 1e-6 {
            return None;
        }
        let near = near.truncate() / near.w;
        let far = far.truncate() / far.w;
        let dir = (far - near).normalize_or_zero();
        (dir.length_squared() > 0.5).then_some((near, dir))
    }

    /// Pick the forest tree under a viewport point. Returns its stable key.
    pub fn pick_tree_at_screen(&self, point: [f32; 2], viewport: [f32; 2]) -> Option<u32> {
        let scene = self.forest_scene.as_ref()?;
        let (origin, dir) = self.screen_ray(point, viewport)?;
        let mut best: Option<(f32, u32)> = None;
        for tree in &scene.trees {
            let instance = tree.instance;
            let height = (tree.mesh.bounds.size().y * instance.scale).max(0.3);
            let base = glam::Vec3::new(
                instance.position[0],
                instance.ground_height,
                instance.position[1],
            );
            let center = base + glam::Vec3::Y * (height * 0.45);
            let radius = (height * 0.32).max(0.45);
            let mut hit: Option<f32> = None;
            // Ray against the crown sphere.
            let oc = origin - center;
            let b = oc.dot(dir);
            let c = oc.dot(oc) - radius * radius;
            let disc = b * b - c;
            if disc >= 0.0 {
                let t = -b - disc.sqrt();
                if t > 0.0 {
                    hit = Some(t);
                }
            }
            // Ray against the lower trunk cylinder, so clicking a trunk below
            // a tall crown still picks the tree.
            let ox = origin.x - instance.position[0];
            let oz = origin.z - instance.position[1];
            let dx = dir.x;
            let dz = dir.z;
            let a = dx * dx + dz * dz;
            if a > 1e-8 {
                let trunk_radius = (height * 0.055).max(0.2);
                let half_b = ox * dx + oz * dz;
                let half_c = ox * ox + oz * oz - trunk_radius * trunk_radius;
                let half_disc = half_b * half_b - a * half_c;
                if half_disc >= 0.0 {
                    let t = (-half_b - half_disc.sqrt()) / a;
                    if t > 0.0 {
                        let y = origin.y + dir.y * t;
                        if y >= base.y - 0.2 && y <= base.y + height * 0.7 {
                            hit = Some(hit.map_or(t, |old| old.min(t)));
                        }
                    }
                }
            }
            if let Some(t) = hit
                && best.is_none_or(|(old, _)| t < old)
            {
                best = Some((t, instance.index));
            }
        }
        best.map(|(_, key)| key)
    }

    /// Click-pick a tree: Shift+click toggles it in the selection, a plain
    /// click selects only that tree, and a click on empty ground clears it.
    pub fn select_tree_at_screen(
        &mut self,
        point: [f32; 2],
        viewport: [f32; 2],
        additive: bool,
    ) -> Option<u32> {
        match self.pick_tree_at_screen(point, viewport) {
            Some(key) => {
                self.select_tree_key(key, additive);
                Some(key)
            }
            None => {
                if !additive {
                    self.clear_tree_selection();
                }
                None
            }
        }
    }

    /// Project a world point to viewport pixels.
    fn project_point(&self, world: glam::Vec3, viewport: [f32; 2]) -> Option<[f32; 2]> {
        let clip = self.camera.view_projection(viewport[0] / viewport[1])
            * glam::Vec4::new(world.x, world.y, world.z, 1.0);
        if clip.w <= 1e-4 {
            return None;
        }
        let ndc = clip.truncate() / clip.w;
        Some([
            (ndc.x + 1.0) * 0.5 * viewport[0],
            (1.0 - ndc.y) * 0.5 * viewport[1],
        ])
    }

    /// Pick every tree that touches a drag rectangle in viewport pixels.
    /// `additive` adds to the current selection instead of replacing it.
    pub fn select_trees_in_rect(
        &mut self,
        a: [f32; 2],
        b: [f32; 2],
        viewport: [f32; 2],
        additive: bool,
    ) -> usize {
        let Some(scene) = self.forest_scene.as_ref() else {
            return 0;
        };
        let min = [a[0].min(b[0]) - 6.0, a[1].min(b[1]) - 6.0];
        let max = [a[0].max(b[0]) + 6.0, a[1].max(b[1]) + 6.0];
        let inside =
            |p: [f32; 2]| p[0] >= min[0] && p[0] <= max[0] && p[1] >= min[1] && p[1] <= max[1];
        let mut picked = Vec::new();
        for tree in &scene.trees {
            let instance = tree.instance;
            let height = (tree.mesh.bounds.size().y * instance.scale).max(0.3);
            let base = glam::Vec3::new(
                instance.position[0],
                instance.ground_height,
                instance.position[1],
            );
            let samples = [
                base,
                base + glam::Vec3::Y * (height * 0.5),
                base + glam::Vec3::Y * height,
            ];
            if samples
                .iter()
                .filter_map(|point| self.project_point(*point, viewport))
                .any(inside)
            {
                picked.push(instance.index);
            }
        }
        let count = picked.len();
        let mut keys = if additive {
            self.forest.selected_trees.clone()
        } else {
            Vec::new()
        };
        keys.extend(picked);
        self.write_tree_selection(keys);
        count
    }

    fn after_tree_edit(&mut self, before: ForestParams) {
        self.forest_action_undo.push(before);
        if self.forest_action_undo.len() > 64 {
            self.forest_action_undo.remove(0);
        }
        self.forest_action_redo.clear();
        self.edit_counter = self.edit_counter.wrapping_add(1);
        self.tree_edit_seq = self.edit_counter;
        self.rebuild_forest();
    }

    fn selected_tree_keys_present(&self) -> Vec<u32> {
        let Some(scene) = &self.forest_scene else {
            return Vec::new();
        };
        scene
            .trees
            .iter()
            .filter(|tree| self.forest.selected_trees.contains(&tree.instance.index))
            .map(|tree| tree.instance.index)
            .collect()
    }

    /// Regrow the selected trees with fresh seeds, without touching any
    /// other tree. Returns how many trees were edited.
    pub fn regrow_selected_trees(&mut self) -> usize {
        let keys = self.selected_tree_keys_present();
        if keys.is_empty() {
            self.status.error("Select one or more trees first.");
            return 0;
        }
        let before = self.forest.clone();
        for key in &keys {
            let seed = crate::tree::forest::next_regrow_seed(&self.forest, *key);
            self.forest
                .tree_actions
                .push(crate::tree::forest::TreeAction {
                    tree: *key,
                    kind: crate::tree::forest::TreeActionKind::Regrow { seed_offset: seed },
                });
        }
        self.after_tree_edit(before);
        self.status
            .ok(format!("Regrew {} selected trees.", keys.len()));
        self.last_paint_built = keys.len();
        keys.len()
    }

    /// Swap the selected trees to another species entry of the forest list.
    pub fn swap_selected_trees(&mut self, species_index: usize) -> usize {
        let keys = self.selected_tree_keys_present();
        let Some(entry) = self.forest.species.get(species_index).cloned() else {
            self.status.error("No forest species to swap to.");
            return 0;
        };
        if keys.is_empty() {
            self.status.error("Select one or more trees first.");
            return 0;
        }
        let before = self.forest.clone();
        let name = entry.label("Current tree");
        for key in &keys {
            self.forest
                .tree_actions
                .push(crate::tree::forest::TreeAction {
                    tree: *key,
                    kind: crate::tree::forest::TreeActionKind::Swap {
                        species: species_index,
                        name: name.clone(),
                        definition: None,
                    },
                });
        }
        self.after_tree_edit(before);
        self.status.ok(format!(
            "Swapped {} selected trees to {}.",
            keys.len(),
            name
        ));
        keys.len()
    }

    /// Swap the selected trees to a built-in library species. The species
    /// definition is embedded in the swap action, so the scatter and every
    /// other tree stay as they are.
    pub fn swap_selected_trees_library(&mut self, id: &str) -> usize {
        let keys = self.selected_tree_keys_present();
        let Some(entry) = crate::tree::library::find(id) else {
            self.status.error(format!("No library species named {id}."));
            return 0;
        };
        if keys.is_empty() {
            self.status.error("Select one or more trees first.");
            return 0;
        }
        let definition = entry.species();
        let name = definition.name.clone();
        let before = self.forest.clone();
        let extra = self
            .forest
            .tree_actions
            .iter()
            .filter(|action| {
                matches!(
                    &action.kind,
                    crate::tree::forest::TreeActionKind::Swap {
                        definition: Some(_),
                        ..
                    }
                )
            })
            .count();
        let first_species = self.forest.species.len().max(1) + extra;
        let start = self.forest.tree_actions.len();
        for key in &keys {
            self.forest
                .tree_actions
                .push(crate::tree::forest::TreeAction {
                    tree: *key,
                    kind: crate::tree::forest::TreeActionKind::Swap {
                        species: first_species,
                        name: name.clone(),
                        definition: Some(definition.clone()),
                    },
                });
        }
        // Resolve_species appends one setup per swap action that carries a
        // definition, in action order. Give each new action its own slot.
        for (offset, action) in self.forest.tree_actions[start..].iter_mut().enumerate() {
            if let crate::tree::forest::TreeActionKind::Swap { species: slot, .. } =
                &mut action.kind
            {
                *slot = first_species + offset;
            }
        }
        self.after_tree_edit(before);
        self.status.ok(format!(
            "Swapped {} selected trees to {}.",
            keys.len(),
            name
        ));
        keys.len()
    }

    /// Delete the selected trees. Other trees keep their keys and meshes.
    pub fn delete_selected_trees(&mut self) -> usize {
        let keys = self.selected_tree_keys_present();
        if keys.is_empty() {
            self.status.error("Select one or more trees first.");
            return 0;
        }
        let before = self.forest.clone();
        for key in &keys {
            self.forest
                .tree_actions
                .push(crate::tree::forest::TreeAction {
                    tree: *key,
                    kind: crate::tree::forest::TreeActionKind::Delete,
                });
        }
        self.forest.selected_trees.retain(|key| !keys.contains(key));
        self.after_tree_edit(before);
        self.status
            .ok(format!("Deleted {} selected trees.", keys.len()));
        keys.len()
    }

    /// Override the age of the selected trees, or clear the override with
    /// `None`. Only those trees whose resolved stage changes are rebuilt.
    pub fn age_selected_trees(&mut self, age: Option<f32>) -> usize {
        let keys = self.selected_tree_keys_present();
        if keys.is_empty() {
            self.status.error("Select one or more trees first.");
            return 0;
        }
        let age = age.map(|value| crate::tree::growth::clamp_age(value, self.forest.lifespan));
        let before = self.forest.clone();
        for key in &keys {
            self.forest
                .tree_actions
                .push(crate::tree::forest::TreeAction {
                    tree: *key,
                    kind: crate::tree::forest::TreeActionKind::Age { age },
                });
        }
        self.after_tree_edit(before);
        match age {
            Some(years) => self.status.ok(format!(
                "Set {} selected trees to {:.1} years.",
                keys.len(),
                years
            )),
            None => self
                .status
                .ok(format!("Cleared the age override on {} trees.", keys.len())),
        }
        keys.len()
    }

    /// Full rebuild button: ignore the incremental path once and rebuild the
    /// whole forest from the generator.
    pub fn full_rebuild(&mut self) {
        self.force_full_rebuild = true;
        self.built_params = None;
        self.rebuild_if_changed();
        self.last_rebuild_note = format!("Full rebuild: rebuilt {} trees", self.last_rebuilt_trees);
        self.status.ok(self.last_rebuild_note.clone());
    }

    /// Reload the Individuals library from `grove_individuals/`. In the
    /// browser the list lives in this tab and stays as it is.
    pub fn refresh_individuals(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.individuals = crate::tree::individual::saved_individuals(Path::new(
                crate::tree::individual::INDIVIDUAL_DIR,
            ));
            self.individual_thumbnails.clear();
        }
    }

    /// Capture the single plant on screen as a named individual.
    pub fn capture_current_individual(&mut self, name: &str) -> Result<String, String> {
        let clean = if name.trim().is_empty() {
            "My plant"
        } else {
            name.trim()
        };
        let base =
            self.variation
                .apply_individual(&self.params, self.seed_mode, self.variation_index);
        let (stage, stage_blend) = self.effective_stage();
        let species_name = self.current_species_label();
        let species_id = self
            .selected_library
            .clone()
            .or_else(|| crate::tree::individual::species_id_for_name(&species_name));
        let individual = crate::tree::individual::IndividualFile::capture(
            clean,
            species_id,
            species_name,
            self.variation.seed,
            self.age,
            self.lifespan,
            self.growth_rate,
            stage,
            stage_blend,
            self.growth,
            base,
            self.effective_materials(),
        );
        self.store_individual(individual)
    }

    /// Capture one tree of the forest as a named individual.
    pub fn capture_forest_individual(&mut self, key: u32, name: &str) -> Result<String, String> {
        let clean = if name.trim().is_empty() {
            "My tree"
        } else {
            name.trim()
        };
        let Some(scene) = self.forest_scene.as_ref() else {
            return Err("Forest mode is not built yet.".to_owned());
        };
        let Some(index) = scene
            .trees
            .iter()
            .position(|tree| tree.instance.index == key)
        else {
            return Err("That tree is no longer in the forest.".to_owned());
        };
        let individual = scene
            .capture_tree(index, clean)
            .ok_or_else(|| "Cannot capture that tree.".to_owned())?;
        self.store_individual(individual)
    }

    /// Capture the first selected tree, for the Individuals and Forest panels.
    pub fn capture_selected_tree_individual(&mut self, name: &str) -> Result<String, String> {
        let Some(key) = self.forest.selected_trees.first().copied() else {
            return Err("Select a tree in the viewport first.".to_owned());
        };
        self.capture_forest_individual(key, name)
    }

    fn store_individual(
        &mut self,
        individual: crate::tree::individual::IndividualFile,
    ) -> Result<String, String> {
        let name = individual.name.clone();
        #[cfg(not(target_arch = "wasm32"))]
        {
            // Thumbnail from the real generator and the software renderer.
            let scene = individual.to_scene();
            let params = scene.effective_params();
            let mut mesh = generator::generate_level(&params, 0, scene.growth);
            generator::bake_tree(&mut mesh, &scene.materials);
            let thumbnail = crate::preview::render_tree_materials(
                &mesh,
                &scene.seasonal_materials(),
                176,
                124,
                mesh.bounds,
            );
            let dir = Path::new(crate::tree::individual::INDIVIDUAL_DIR);
            let path =
                crate::tree::individual::save_individual(dir, &individual, Some(&thumbnail))?;
            self.refresh_individuals();
            self.individuals_status = format!("Captured “{name}” in {}.", path.display());
        }
        #[cfg(target_arch = "wasm32")]
        {
            let path = PathBuf::from(crate::tree::individual::path_in(
                Path::new(crate::tree::individual::INDIVIDUAL_DIR),
                &name,
            ));
            self.individuals
                .retain(|saved| saved.individual.name != name);
            self.individuals
                .push(crate::tree::individual::SavedIndividual { path, individual });
            self.individuals.sort_by(|a, b| {
                a.individual
                    .name
                    .to_ascii_lowercase()
                    .cmp(&b.individual.name.to_ascii_lowercase())
            });
            self.individual_thumbnails.clear();
            let json = self.individuals[self
                .individuals
                .iter()
                .position(|saved| saved.individual.name == name)
                .unwrap_or(0)]
            .individual
            .to_json()?;
            crate::web::store_individual(&name, &json);
            self.individuals_status = format!(
                "Captured “{name}” in the browser library (IndexedDB, localStorage fallback)."
            );
        }
        self.log(LogLevel::Info, self.individuals_status.clone());
        Ok(name)
    }

    /// The whole Individuals library as a portable JSON bundle.
    pub fn individuals_library_json(&self) -> Result<String, String> {
        let library = crate::tree::individual::IndividualLibrary::from_individuals(
            &self
                .individuals
                .iter()
                .map(|saved| saved.individual.clone())
                .collect::<Vec<_>>(),
        );
        library.to_json()
    }

    /// Import individuals from a library JSON bundle, merging by name.
    /// Returns how many individuals the file held.
    pub fn import_individuals_json(&mut self, text: &str) -> Result<usize, String> {
        let library = crate::tree::individual::IndividualLibrary::from_json(text)?;
        let count = library.individuals.len();
        #[cfg(not(target_arch = "wasm32"))]
        {
            let dir = Path::new(crate::tree::individual::INDIVIDUAL_DIR);
            for individual in &library.individuals {
                crate::tree::individual::save_individual(dir, individual, None)?;
            }
            self.refresh_individuals();
            self.individuals_status =
                format!("Imported {count} individuals into {}.", dir.display());
        }
        #[cfg(target_arch = "wasm32")]
        {
            for individual in &library.individuals {
                let name = individual.name.clone();
                let path = PathBuf::from(crate::tree::individual::path_in(
                    Path::new(crate::tree::individual::INDIVIDUAL_DIR),
                    &name,
                ));
                self.individuals
                    .retain(|saved| saved.individual.name != name);
                self.individuals
                    .push(crate::tree::individual::SavedIndividual {
                        path,
                        individual: individual.clone(),
                    });
                if let Ok(json) = individual.to_json() {
                    crate::web::store_individual(&name, &json);
                }
            }
            self.individuals.sort_by(|a, b| {
                a.individual
                    .name
                    .to_ascii_lowercase()
                    .cmp(&b.individual.name.to_ascii_lowercase())
            });
            self.individual_thumbnails.clear();
            self.individuals_status = format!(
                "Imported {count} individuals into the browser library (IndexedDB, localStorage fallback)."
            );
        }
        self.log(LogLevel::Info, self.individuals_status.clone());
        Ok(count)
    }

    /// Write the whole Individuals library to a file. Returns how many
    /// individuals it holds.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn export_individuals_library_file(&mut self, path: &Path) -> Result<usize, String> {
        let count = self.individuals.len();
        let json = self.individuals_library_json()?;
        if let Some(parent) = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("Cannot make {}: {error}", parent.display()))?;
        }
        std::fs::write(path, json)
            .map_err(|error| format!("Cannot write {}: {error}", path.display()))?;
        self.individuals_status = format!("Exported {count} individuals to {}.", path.display());
        Ok(count)
    }

    /// Import a whole Individuals library file. Returns how many individuals
    /// the file held.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn import_individuals_library_file(&mut self, path: &Path) -> Result<usize, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|error| format!("Cannot read {}: {error}", path.display()))?;
        self.import_individuals_json(&text)
    }

    /// Export the whole library as a file: a save dialog on the desktop, a
    /// browser download in the browser.
    pub fn export_individuals_library_ui(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let Some(path) = rfd::FileDialog::new()
                .set_file_name("grove_individuals.library.json")
                .add_filter("Grove individuals library", &["json"])
                .save_file()
            else {
                return;
            };
            match self.export_individuals_library_file(&path) {
                Ok(count) => {
                    let line = format!("Exported {count} individuals to {}.", path.display());
                    self.status.ok(line.clone());
                    self.log(LogLevel::Info, line);
                }
                Err(error) => {
                    self.status.error(error.clone());
                    self.individuals_status = error;
                }
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let outcome = self.individuals_library_json().and_then(|json| {
                crate::web::download(
                    "grove_individuals.library.json",
                    "application/json",
                    json.as_bytes(),
                )
            });
            match outcome {
                Ok(()) => {
                    let line = format!(
                        "Exported {} individuals: downloaded grove_individuals.library.json.",
                        self.individuals.len()
                    );
                    self.individuals_status = line.clone();
                    self.status.ok(line);
                }
                Err(error) => {
                    self.status.error(error.clone());
                    self.individuals_status = error;
                }
            }
        }
    }

    /// Import a library file: a file dialog on the desktop, the file picker
    /// in the browser.
    pub fn import_individuals_library_ui(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let Some(path) = rfd::FileDialog::new()
                .add_filter("Grove individuals library", &["json"])
                .pick_file()
            else {
                return;
            };
            match self.import_individuals_library_file(&path) {
                Ok(count) => {
                    let line = format!("Imported {count} individuals from {}.", path.display());
                    self.status.ok(line.clone());
                    self.individuals_status = line.clone();
                    self.log(LogLevel::Info, line);
                }
                Err(error) => {
                    self.status.error(error.clone());
                    self.individuals_status = error;
                }
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            crate::web::pick_individual_library_file();
            self.individuals_status =
                "Choose a Grove individuals library file to import.".to_owned();
        }
    }

    /// Apply the JSON that IndexedDB (or its localStorage fallback) returned
    /// for the stored library on page start.
    #[cfg(target_arch = "wasm32")]
    pub fn apply_loaded_individuals(&mut self, text: &str) {
        let Ok(rows) = serde_json::from_str::<Vec<(String, String)>>(text) else {
            return;
        };
        let mut loaded = Vec::new();
        for (name, json) in rows {
            if let Ok(individual) = crate::tree::individual::IndividualFile::from_json(&json) {
                let path = PathBuf::from(crate::tree::individual::path_in(
                    Path::new(crate::tree::individual::INDIVIDUAL_DIR),
                    &name,
                ));
                loaded.push(crate::tree::individual::SavedIndividual { path, individual });
            }
        }
        for saved in &self.individuals {
            if !loaded
                .iter()
                .any(|item| item.individual.name == saved.individual.name)
            {
                loaded.push(saved.clone());
            }
        }
        loaded.sort_by(|a, b| {
            a.individual
                .name
                .to_ascii_lowercase()
                .cmp(&b.individual.name.to_ascii_lowercase())
        });
        let count = loaded.len();
        self.individuals = loaded;
        self.individual_thumbnails.clear();
        if count > 0 {
            self.individuals_status = format!(
                "Restored {count} individuals from browser storage (IndexedDB, localStorage fallback)."
            );
        }
    }

    /// Open a saved individual as a new plant.
    pub fn open_individual(&mut self, index: usize) -> Result<(), String> {
        let Some(saved) = self.individuals.get(index).cloned() else {
            return Err("No such individual.".to_owned());
        };
        let scene = saved.individual.to_scene();
        let text = scene.to_json()?;
        self.open_scene_text(&saved.individual.name, &text)?;
        self.selected_library = saved.individual.species_id.clone();
        self.individuals_status = format!("Opened “{}”.", saved.individual.name);
        Ok(())
    }

    /// Rename a saved individual.
    pub fn rename_individual(&mut self, index: usize, new_name: &str) -> Result<(), String> {
        let Some(saved) = self.individuals.get(index).cloned() else {
            return Err("No such individual.".to_owned());
        };
        #[cfg(not(target_arch = "wasm32"))]
        {
            let (_path, individual) =
                crate::tree::individual::rename_individual(&saved.path, new_name)?;
            self.refresh_individuals();
            self.individuals_status = format!("Renamed to “{}”.", individual.name);
        }
        #[cfg(target_arch = "wasm32")]
        {
            let old_name = saved.individual.name.clone();
            let mut individual = saved.individual.clone();
            individual.set_name(new_name);
            self.individuals[index].individual = individual.clone();
            self.individuals[index].path = PathBuf::from(crate::tree::individual::path_in(
                Path::new(crate::tree::individual::INDIVIDUAL_DIR),
                &individual.name,
            ));
            self.individuals.sort_by(|a, b| {
                a.individual
                    .name
                    .to_ascii_lowercase()
                    .cmp(&b.individual.name.to_ascii_lowercase())
            });
            self.individual_thumbnails.clear();
            crate::web::remove_individual(&old_name);
            if let Ok(json) = individual.to_json() {
                crate::web::store_individual(&individual.name, &json);
            }
            self.individuals_status = format!("Renamed to “{}”.", individual.name);
        }
        Ok(())
    }

    /// Delete a saved individual.
    pub fn delete_individual(&mut self, index: usize) -> Result<(), String> {
        let Some(saved) = self.individuals.get(index).cloned() else {
            return Err("No such individual.".to_owned());
        };
        let name = saved.individual.name.clone();
        #[cfg(not(target_arch = "wasm32"))]
        {
            crate::tree::individual::delete_individual(&saved.path)?;
            self.refresh_individuals();
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.individuals.remove(index);
            self.individual_thumbnails.clear();
            crate::web::remove_individual(&name);
        }
        self.individuals_status = format!("Deleted “{name}”.");
        Ok(())
    }

    /// Place a saved individual back into a forest: its species definition is
    /// added to the forest species list with share 1 and Forest mode opens.
    pub fn place_individual_in_forest(&mut self, index: usize) -> Result<(), String> {
        let Some(saved) = self.individuals.get(index).cloned() else {
            return Err("No such individual.".to_owned());
        };
        let individual = &saved.individual;
        let mut definition = crate::species::SpeciesFile::from_plant(
            individual.name.clone(),
            &individual.params,
            &individual.materials,
        );
        definition.variation = crate::species::Variation::default();
        definition.seed.mode = self.seed_mode;
        definition.stage = individual.stage;
        definition.stage_blend = individual.stage_blend;
        definition.lifespan = individual.lifespan;
        definition.growth_rate = individual.growth_rate;
        let entry = crate::tree::forest::ForestSpecies::from_definition(definition, 1.0);
        self.forest.species.push(entry);
        if !self.scene_mode.is_forest() {
            self.set_scene_mode(SceneMode::Forest);
        } else {
            self.built_params = None;
            self.forest_scene = None;
            self.rebuild_if_changed();
        }
        self.individuals_status = format!("Placed “{}” into the forest.", individual.name);
        Ok(())
    }

    pub fn forest_counts(&self) -> Option<LodCounts> {
        self.forest_scene.as_ref().map(|scene| scene.counts)
    }

    /// The triangles of the whole forest at the levels on screen.
    pub fn forest_triangles(&self) -> usize {
        self.forest_scene
            .as_ref()
            .map(|scene| scene.triangles)
            .unwrap_or(0)
    }

    /// Switch between one tree and a forest. Each mode keeps its own picture,
    /// so a scene that was a single tree is the same tree when it comes back.
    pub fn set_scene_mode(&mut self, mode: SceneMode) {
        if self.scene_mode == mode {
            return;
        }
        self.scene_mode = mode;
        if !mode.is_forest() && self.tool == Tool::Paint {
            self.tool = Tool::Select;
        }
        self.forest_scene = None;
        self.built_forest = None;
        self.built_forest_billboard = None;
        self.built_forest_eye = [0.0; 3];
        self.built_forest_fov = 0.0;
        self.built_forest_distance = 0.0;
        self.tree_posed = false;
        if mode.is_forest() {
            // The forest settles its season with its own rebuild, so the
            // single-tree GPU blend stops here.
            self.season_animating = false;
            self.season_blend = 1.0;
            self.season_blend_from = self.season.previous();
            self.season_blend_lods = None;
            self.library_open = true;
            let area = self.forest.width.max(self.forest.depth).max(2.0);
            self.camera.target = glam::Vec3::new(0.0, self.params.trunk_height * 0.4, 0.0);
            // Close enough that the near trees keep their bark; a zoom out
            // still drops the far ones to billboards, one level at a time.
            self.camera.distance = (area * 0.8).max(8.0);
            self.layout.generation_height = self.layout.generation_height.max(620.0);
            self.rebuild_if_changed();
            self.status.ok(format!(
                "{} mode: {} trees.",
                mode.label(),
                self.forest.resolved_count()
            ));
        } else {
            self.tree = self.shown_tree().clone();
            // The single tree has no cards, so the forest cards go away.
            self.forest_cards = TreeMesh::default();
            self.viewport
                .upload_cards(&self.render_state, &self.forest_cards);
            if self.season_blend < 1.0 - 1e-4 {
                self.refresh_single_blend_lods();
            } else {
                self.upload_single_lods();
            }
            self.viewport.clear_forest();
            self.viewport.upload_terrain(&self.render_state, &[]);
            self.camera.frame(self.params.trunk_height);
            self.status.ok(format!("{} mode.", mode.label()));
        }
    }

    /// Run the timeline clock and the growth preview for one frame.
    pub(crate) fn advance_timeline(&mut self, ui: &egui::Ui) {
        #[cfg(target_arch = "wasm32")]
        {
            if !self.browser_individuals_loaded {
                self.browser_individuals_loaded = true;
                crate::web::load_individual_library();
            }
            if let Some(text) = crate::web::take_loaded_individuals() {
                self.apply_loaded_individuals(&text);
            }
        }
        if self.growth_playing {
            let dt = ui.input(|input| input.stable_dt).clamp(0.0, 0.1);
            self.tick_growth_playback(dt);
            ui.ctx().request_repaint();
        }
        if self.ecosystem_playing {
            let dt = ui.input(|input| input.stable_dt).clamp(0.0, 0.1);
            self.tick_ecosystem_playback(dt);
            ui.ctx().request_repaint();
        }
        if self.season_animating {
            let dt = ui.input(|input| input.stable_dt).clamp(0.0, 0.1);
            self.advance_season_blend(dt);
            ui.ctx().request_repaint();
        }
        if !self.timeline.playing {
            return;
        }
        let dt = ui.input(|input| input.stable_dt).clamp(0.0, 0.1);
        self.timeline.time += dt;
        if self.timeline.time >= self.timeline.end {
            if self.timeline.looping {
                self.timeline.time = 0.0;
            } else {
                self.timeline.time = self.timeline.end;
                self.timeline.playing = false;
            }
        }
        // The growth preview runs once, from the current value up to 1.
        if self.growth < 1.0 {
            let step = dt * self.timeline.growth_speed.clamp(0.0, 2.0) * 0.25;
            let next = (self.growth + step).min(1.0);
            if (next - self.growth).abs() >= 0.01 || next >= 1.0 {
                self.growth = next;
            }
        }
        // Only ask for another frame when something on screen will change.
        // A still tree at strength 0 must settle, or the tests never finish.
        if (self.toggles.wind_on && self.wind.is_moving()) || self.growth < 1.0 {
            ui.ctx().request_repaint();
        }
    }

    /// The bark and leaf materials the viewport and exports use for the shown
    /// plant: the live materials with this individual's leaf colour shift.
    /// The LOD level the single-tree viewport shows: the preview level when
    /// LOD preview is on, otherwise LOD 0.
    pub fn shown_level(&self) -> usize {
        if self.toggles.lod_preview {
            self.lod_for_projected_height()
        } else {
            0
        }
    }

    /// The materials the single-tree viewport draws with: the effective
    /// materials resolved for the shown LOD level.
    pub fn shown_materials(&self) -> Materials {
        self.effective_materials().for_lod(self.shown_level())
    }

    pub fn effective_materials(&self) -> Materials {
        let mut materials = self.materials.clone();
        materials.leaf_color = self
            .variation
            .apply_leaf_colour(materials.leaf_color, self.variation_index);
        materials
    }

    /// Apply a library species to the live plant: its form, generator,
    /// materials, season response, variation, lifespan and growth rate.
    pub fn apply_library_species(&mut self, id: &str) -> bool {
        let Some(entry) = library::find(id) else {
            self.status.error(format!("No library species named {id}."));
            return false;
        };
        let file = entry.species();
        self.params = file.params();
        self.branch_pick = None;
        self.branch_ui_dragging = false;
        self.season_density = self.params.leaf_density;
        self.season_blend = 1.0;
        self.season_blend_seconds = crate::tree::season::default_blend_seconds();
        self.season_blend_from = self.season.previous();
        self.season_animating = false;
        self.season_blend_lods = None;
        self.season = file.season;
        self.season_amount = file.season_amount;
        self.forest.season = file.season;
        self.forest.season_amount = file.season_amount;
        self.stage = file.stage;
        self.stage_blend = file.stage_blend;
        self.stage_spread = 0.0;
        self.age = file.age;
        self.lifespan = file.lifespan;
        self.growth_rate = file.growth_rate;
        self.forest.stage = file.stage;
        self.forest.stage_blend = file.stage_blend;
        self.forest.stage_spread = 0.0;
        self.forest.age = file.age;
        self.forest.lifespan = file.lifespan;
        self.forest.growth_rate = file.growth_rate;
        self.variation = file.variation.clamped();
        self.seed_mode = file.seed.mode;
        self.variation_index = 0;
        self.variation_row = false;
        self.materials = file.materials.clone();
        self.season_base_leaf = self.materials.leaf_color;
        self.season_base_bark = self.materials.bark_color;
        self.materials.snow = 0.0;
        self.apply_season_layer();
        if self.params.zones.is_empty() {
            self.params.seed_zones();
        }
        self.selected_zone = 0;
        self.adopt_leaf_colour();
        let base_materials = self.season_base_materials();
        self.studio.store_active(&base_materials);
        self.graph_doc = GraphDoc::from_params(&self.params);
        self.graph_edit = GraphEdit::default();
        self.undo.clear();
        self.redo.clear();
        self.selected_link = None;
        self.selected_preset = None;
        self.selected_species = None;
        self.loaded_setup = None;
        self.selected_setup = None;
        self.selected_library = Some(entry.id.to_owned());
        self.variation_preset = None;
        self.sculpt_cursor = None;
        self.sculpt_last_point = None;
        self.growth = 1.0;
        self.built_params = None;
        self.built_variation = None;
        self.built_lod_count = None;
        self.built_growth = None;
        self.built_billboard = None;
        self.sculpt_base_lods = None;
        self.forest_scene = None;
        self.built_forest = None;
        self.rebuild_if_changed();
        self.camera.frame(self.params.trunk_height.max(0.4));
        self.reload_textures();
        self.status
            .ok(format!("Loaded species “{}” from the library.", entry.name));
        true
    }

    /// Read the variation presets from disk again, plus the shipped examples.
    pub fn refresh_variation_presets(&mut self) {
        let mut list = variation_preset::saved_presets(Path::new(variation_preset::VARIATION_DIR));
        // Shipped presets from examples/variations/. Desktop reads the files
        // when the folder is there and falls back to the embedded copies;
        // the browser has no folder and always uses the embedded copies.
        #[cfg(not(target_arch = "wasm32"))]
        let shipped = {
            let mut shipped =
                variation_preset::saved_presets(Path::new(variation_preset::EXAMPLE_DIR));
            if shipped.is_empty() {
                shipped = variation_preset::shipped_preset_entries();
            }
            shipped
        };
        #[cfg(target_arch = "wasm32")]
        let shipped = variation_preset::shipped_preset_entries();
        for entry in shipped {
            if !list
                .iter()
                .any(|saved| saved.preset.name == entry.preset.name)
            {
                list.push(entry);
            }
        }
        // The built-in Woodland mix is always listed next to the shipped ones.
        let mut variation = Variation::small();
        variation.seed = 4_242;
        variation.amount = 1.0;
        variation.trunk_height = 0.18;
        variation.crown_spread = 0.18;
        variation.leaf_color = 0.2;
        variation.mutation = 0.08;
        if !list
            .iter()
            .any(|saved| saved.preset.name == "Woodland mix (built-in)")
        {
            list.push(SavedVariation {
                path: PathBuf::from("builtin/woodland_mix.variation.json"),
                preset: VariationPreset::new("Woodland mix (built-in)", variation),
            });
        }
        let mut seen = std::collections::BTreeSet::new();
        list.retain(|saved| seen.insert(saved.preset.name.clone()));
        list.sort_by(|a, b| {
            a.preset
                .name
                .to_ascii_lowercase()
                .cmp(&b.preset.name.to_ascii_lowercase())
        });
        self.variation_presets = list;
    }

    /// Reload built-in and saved ecosystem presets.
    pub fn refresh_ecosystem_presets(&mut self) {
        self.ecosystem_presets = crate::tree::ecosystem_preset::all_presets(Path::new(
            crate::tree::ecosystem_preset::ECOSYSTEM_DIR,
        ));
        if self.ecosystem_selected >= self.ecosystem_presets.len() {
            self.ecosystem_selected = 0;
        }
    }

    /// Build a complete multi-species forest from an ecosystem preset and
    /// switch to Forest mode. The same preset and seed give the same forest.
    pub fn load_ecosystem_preset(&mut self, name: &str) -> Result<(), String> {
        self.load_ecosystem_preset_with(name, None, None)
    }

    /// Load an ecosystem preset with an optional area size in metres and
    /// density in plants per 100 square metres applied before the first
    /// build, so a browser review URL does not build the full preset first.
    pub fn load_ecosystem_preset_with(
        &mut self,
        name: &str,
        size: Option<[f32; 2]>,
        density: Option<f32>,
    ) -> Result<(), String> {
        use crate::tree::ecosystem_preset;
        let mut preset = self
            .ecosystem_presets
            .iter()
            .find(|item| item.preset.name.eq_ignore_ascii_case(name.trim()))
            .map(|item| item.preset.clone())
            .map(Ok)
            .unwrap_or_else(|| {
                ecosystem_preset::find_preset(name, Path::new(ecosystem_preset::ECOSYSTEM_DIR))
            })?;
        if let Some([width, depth]) = size {
            preset.width = width;
            preset.depth = depth;
        }
        if let Some(density) = density {
            preset.density = density;
        }
        let forest = preset.build(None)?;
        self.snapshot();
        self.season = forest.season;
        self.season_amount = forest.season_amount;
        self.stage = forest.stage;
        self.stage_blend = forest.stage_blend;
        self.stage_spread = forest.stage_spread;
        self.age = forest.age;
        self.lifespan = forest.lifespan;
        self.growth_rate = forest.growth_rate;
        self.params.environment = forest.environment.clone();
        self.params.seed = forest.seed;
        // Install the preset forest before the mode switch: the switch
        // rebuilds the stand, and rebuilding the old default forest first
        // builds dozens of full trees and runs the browser build out of
        // memory.
        self.forest = forest;
        self.built_forest = None;
        self.built_forest_billboard = None;
        self.built_params = None;
        self.force_full_rebuild = true;
        if !self.scene_mode.is_forest() {
            self.set_scene_mode(crate::tree::forest::SceneMode::Forest);
        } else {
            self.rebuild_if_changed();
        }
        self.ecosystem_preset_name = preset.name.clone();
        if let Some(index) = self
            .ecosystem_presets
            .iter()
            .position(|item| item.preset.name == preset.name)
        {
            self.ecosystem_selected = index;
        }
        let trees = self.forest_scene.as_ref().map_or(0, |scene| scene.len());
        self.ecosystem_status = format!(
            "Loaded ecosystem “{}”: {} trees, {} species.",
            preset.name,
            trees,
            self.forest.species.len()
        );
        self.status.ok(self.ecosystem_status.clone());
        self.log(LogLevel::Info, self.ecosystem_status.clone());
        Ok(())
    }

    /// Change the forest size (width and depth in metres, when given) and
    /// density (plants per 100 square metres) after an ecosystem preset loads,
    /// and rebuild the stand.
    pub(crate) fn set_forest_area(&mut self, size: Option<[f32; 2]>, density: f32) {
        let forest = self.forest_mut();
        forest.placement = crate::tree::forest::ScatterMode::Density;
        forest.density = density;
        if let Some([width, depth]) = size {
            forest.width = width;
            forest.depth = depth;
        }
        *forest = forest.clamped();
        self.force_full_rebuild = true;
        self.rebuild_if_changed();
    }

    /// Save the current forest as an editable ecosystem preset. On the desktop
    /// this writes `grove_ecosystems/<slug>.ecosystem.json`; in the browser it
    /// adds the preset to the tab list and downloads the file.
    pub fn save_ecosystem_preset(&mut self, name: Option<&str>) -> Result<(), String> {
        use crate::tree::ecosystem_preset::{self, EcosystemPreset};
        let name = name
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .unwrap_or(self.ecosystem_preset_name.trim());
        if name.is_empty() {
            return Err("Type a name for the ecosystem preset first.".to_owned());
        }
        self.forest.season = self.season;
        self.forest.season_amount = self.season_amount;
        self.forest.stage = self.stage;
        self.forest.stage_blend = self.stage_blend;
        self.forest.stage_spread = self.stage_spread;
        self.forest.age = self.age;
        self.forest.lifespan = self.lifespan;
        self.forest.growth_rate = self.growth_rate;
        let mut preset = EcosystemPreset::from_forest(name, &self.forest);
        preset.name = name.to_owned();
        preset.seed = self.forest.seed;
        #[cfg(not(target_arch = "wasm32"))]
        {
            let path =
                ecosystem_preset::save_preset(Path::new(ecosystem_preset::ECOSYSTEM_DIR), &preset)?;
            self.refresh_ecosystem_presets();
            self.ecosystem_status = format!(
                "Saved ecosystem preset “{}” to {}.",
                preset.name,
                path.display()
            );
        }
        #[cfg(target_arch = "wasm32")]
        {
            let file = ecosystem_preset::file_name(&preset.name);
            let json = preset.to_json()?;
            self.ecosystem_presets
                .retain(|item| item.preset.name != preset.name);
            self.ecosystem_presets.push(ecosystem_preset::NamedPreset {
                preset: preset.clone(),
                builtin: false,
                path: Some(PathBuf::from(format!(
                    "{}/{}",
                    ecosystem_preset::ECOSYSTEM_DIR,
                    file
                ))),
            });
            let _ = crate::web::download(&file, "application/json", json.as_bytes());
            self.ecosystem_status = format!(
                "Saved ecosystem preset “{}” in this tab and downloaded {}.",
                preset.name, file
            );
        }
        self.ecosystem_preset_name = preset.name.clone();
        if let Some(index) = self
            .ecosystem_presets
            .iter()
            .position(|item| item.preset.name == preset.name)
        {
            self.ecosystem_selected = index;
        }
        self.status.ok(self.ecosystem_status.clone());
        Ok(())
    }

    /// Save the current variation under a name. On the desktop this writes
    /// `grove_variations/<slug>.variation.json`; in the browser it adds the
    /// preset to the tab list and downloads the file.
    pub fn save_variation_preset(&mut self, name: &str) -> Result<(), String> {
        let preset = VariationPreset::new(name, self.variation);
        #[cfg(not(target_arch = "wasm32"))]
        {
            let path =
                variation_preset::path_in(Path::new(variation_preset::VARIATION_DIR), &preset.name);
            variation_preset::save_preset(&path, &preset)?;
            self.refresh_variation_presets();
            self.variation_status = format!("Saved variation preset “{}”.", preset.name);
        }
        #[cfg(target_arch = "wasm32")]
        {
            let path = PathBuf::from(variation_preset::path_in(
                Path::new(variation_preset::VARIATION_DIR),
                &preset.name,
            ));
            let json = preset.to_json()?;
            self.variation_presets
                .retain(|saved| saved.preset.name != preset.name);
            self.variation_presets.push(SavedVariation {
                path,
                preset: preset.clone(),
            });
            let file_name = format!("{}.variation.json", variation_preset::slug(&preset.name));
            let _ = crate::web::download(&file_name, "application/json", json.as_bytes());
            self.variation_status = format!(
                "Saved variation preset “{}” in this tab and downloaded the file.",
                preset.name
            );
        }
        self.variation_preset = Some(preset.name.clone());
        self.variation_preset_name = preset.name;
        Ok(())
    }

    /// Apply a named variation preset to the live plant.
    pub fn load_variation_preset(&mut self, name: &str) -> bool {
        let Some(entry) = self
            .variation_presets
            .iter()
            .find(|saved| saved.preset.name == name)
            .cloned()
        else {
            self.variation_status = format!("No variation preset named “{name}”.");
            return false;
        };
        self.begin_edit();
        self.variation = entry.preset.variation.clamped();
        self.variation_preset = Some(entry.preset.name.clone());
        self.variation_preset_name = entry.preset.name.clone();
        self.built_params = None;
        self.built_variation = None;
        self.rebuild_if_changed();
        self.variation_status = format!("Loaded variation preset “{}”.", entry.preset.name);
        true
    }

    /// Delete a saved variation preset.
    pub fn delete_variation_preset(&mut self, name: &str) -> Result<(), String> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Some(entry) = self
                .variation_presets
                .iter()
                .find(|saved| saved.preset.name == name)
                .cloned()
            {
                let path = entry.path.clone();
                if path.exists() && path.starts_with(Path::new(variation_preset::VARIATION_DIR)) {
                    variation_preset::delete_preset(&path)?;
                }
            }
            self.refresh_variation_presets();
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.variation_presets
                .retain(|saved| saved.preset.name != name);
        }
        if self.variation_preset.as_deref() == Some(name) {
            self.variation_preset = None;
        }
        self.variation_status = format!("Deleted variation preset “{name}”.");
        Ok(())
    }

    /// The bark point under a viewport pixel, for the sculpt brush. Returns
    /// None when the ray misses the trunk and branches.
    pub fn sculpt_hit_at_screen(&self, point: [f32; 2], viewport: [f32; 2]) -> Option<SculptHit> {
        if viewport[0] < 8.0 || viewport[1] < 8.0 || !self.tree_visible {
            return None;
        }
        let ndc_x = point[0] / viewport[0] * 2.0 - 1.0;
        let ndc_y = 1.0 - point[1] / viewport[1] * 2.0;
        let inverse = self
            .camera
            .view_projection(viewport[0] / viewport[1])
            .inverse();
        let near = inverse * glam::Vec4::new(ndc_x, ndc_y, -1.0, 1.0);
        let far = inverse * glam::Vec4::new(ndc_x, ndc_y, 1.0, 1.0);
        if near.w.abs() < 1e-6 || far.w.abs() < 1e-6 {
            return None;
        }
        let origin = near.truncate() / near.w;
        let far = far.truncate() / far.w;
        let dir = (far - origin).normalize_or_zero();
        if dir.length_squared() < 0.5 {
            return None;
        }
        let mesh = &self.still_tree.bark;
        let mut best: Option<(f32, glam::Vec3)> = None;
        for triangle in mesh.indices.chunks_exact(3) {
            let [ia, ib, ic] = [
                triangle[0] as usize,
                triangle[1] as usize,
                triangle[2] as usize,
            ];
            if ia >= mesh.positions.len()
                || ib >= mesh.positions.len()
                || ic >= mesh.positions.len()
            {
                continue;
            }
            let a = glam::Vec3::from_array(mesh.positions[ia]);
            let b = glam::Vec3::from_array(mesh.positions[ib]);
            let c = glam::Vec3::from_array(mesh.positions[ic]);
            let edge1 = b - a;
            let edge2 = c - a;
            let pvec = dir.cross(edge2);
            let det = edge1.dot(pvec);
            if det.abs() < 1e-8 {
                continue;
            }
            let inv_det = 1.0 / det;
            let tvec = origin - a;
            let u = tvec.dot(pvec) * inv_det;
            if !(0.0..=1.0).contains(&u) {
                continue;
            }
            let qvec = tvec.cross(edge1);
            let v = dir.dot(qvec) * inv_det;
            if v < 0.0 || u + v > 1.0 {
                continue;
            }
            let t = edge2.dot(qvec) * inv_det;
            if t <= 1e-4 {
                continue;
            }
            if best.as_ref().is_none_or(|(closest, _)| t < *closest) {
                let mut normal = edge1.cross(edge2).normalize_or_zero();
                if normal.length_squared() < 0.5 {
                    normal = glam::Vec3::Y;
                }
                // Smooth the normal with the vertex normals when they exist.
                if ia < mesh.normals.len() && ib < mesh.normals.len() && ic < mesh.normals.len() {
                    let w = 1.0 - u - v;
                    let smooth = glam::Vec3::from_array(mesh.normals[ia]) * w
                        + glam::Vec3::from_array(mesh.normals[ib]) * u
                        + glam::Vec3::from_array(mesh.normals[ic]) * v;
                    if smooth.length_squared() > 1e-6 {
                        normal = smooth.normalize();
                    }
                }
                if normal.dot(dir) > 0.0 {
                    normal = -normal;
                }
                best = Some((t, normal));
            }
        }
        best.map(|(distance, normal)| SculptHit {
            point: origin + dir * distance,
            normal,
            distance,
        })
    }

    /// The sculpt brush ring position, when the cursor is over the bark.
    pub fn sculpt_cursor(&self) -> Option<SculptHit> {
        self.sculpt_cursor
    }

    /// Add one sculpt dab, and its mirror when symmetry is on. Returns false
    /// when the plant is a forest or the dab was not added.
    pub fn add_sculpt_dab(&mut self, hit: &SculptHit) -> bool {
        if self.scene_mode.is_forest() {
            self.status
                .error("Sculpting works in Single mode. Switch to Single first.");
            return false;
        }
        let brush = self.sculpt_brush.clamped();
        let dab = SculptDab {
            center: hit.point.to_array(),
            normal: hit.normal.to_array(),
            radius: brush.radius,
            strength: brush.strength,
            mode: brush.mode,
            falloff: brush.falloff,
        };
        if !self.params.sculpt.push(dab) {
            return false;
        }
        if brush.symmetry {
            let across = match brush.mirror_axis {
                MirrorAxis::X => hit.point.x.abs(),
                MirrorAxis::Z => hit.point.z.abs(),
            };
            if across > 0.01 {
                self.params.sculpt.push(dab.mirrored(brush.mirror_axis));
            }
        }
        self.selected_preset = None;
        self.selected_species = None;
        self.params_changed();
        self.rebuild_if_changed();
        true
    }

    /// Start a sculpt stroke. The whole drag is one undo step.
    pub fn begin_sculpt_stroke(&mut self) {
        self.begin_edit();
        self.sculpt_last_point = None;
    }

    /// Add a dab at a viewport pixel during a stroke. Points closer than a
    /// quarter of the brush radius to the last dab are skipped, so a slow drag
    /// does not pile dabs on one spot.
    pub fn sculpt_stroke_point(&mut self, point: [f32; 2], viewport: [f32; 2]) -> bool {
        let Some(hit) = self.sculpt_hit_at_screen(point, viewport) else {
            return false;
        };
        self.sculpt_cursor = Some(hit);
        let spacing = self.sculpt_brush.clamped().radius * 0.25;
        if let Some(last) = self.sculpt_last_point
            && last.distance(hit.point) < spacing
        {
            return false;
        }
        self.sculpt_last_point = Some(hit.point);
        self.add_sculpt_dab(&hit)
    }

    /// Remove every sculpt stroke from the plant, as one undo step.
    pub fn clear_sculpt(&mut self) -> bool {
        if self.params.sculpt.is_empty() {
            return false;
        }
        self.begin_edit();
        self.params.sculpt = crate::tree::sculpt::Sculpt::default();
        self.params_changed();
        self.rebuild_if_changed();
        self.status.ok("Cleared the sculpt strokes.");
        true
    }

    /// Draw the sculpt panel: brush, radius, strength, falloff, symmetry,
    /// mirror axis, undo and clear.
    pub(crate) fn sculpt_panel(&mut self, ui: &mut egui::Ui, _changed: &mut bool) {
        let theme = self.theme;
        theme::section_header(ui, "Sculpt");
        ui.label(
            egui::RichText::new(
                "Pick Sculpt in the toolbar, then drag on the trunk or a branch. The brush ring shows where the stroke lands. Each drag is one undo step.",
            )
            .font(theme::caption())
            .color(theme.palette.text_secondary),
        );
        ui.add_space(3.0);
        let mut brush = self.sculpt_brush.clamped();
        ui.horizontal_wrapped(|ui| {
            ui.add_space(10.0);
            for mode in SculptMode::ALL {
                let selected = brush.mode == mode;
                if theme::preset_button(ui, mode.label(), selected, 78.0).clicked() {
                    brush.mode = mode;
                    self.tool = Tool::Sculpt;
                }
            }
        });
        theme::slider_f32(ui, &mut brush.radius, 0.05..=2.0, "Radius", " m", 2);
        theme::slider_f32(ui, &mut brush.strength, 0.05..=1.0, "Strength", "", 2);
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            ui.label(
                egui::RichText::new("Falloff")
                    .font(theme::caption())
                    .color(theme.palette.text_secondary),
            );
            for falloff in SculptFalloff::ALL {
                if crate::ui::kit::selectable_label(ui, brush.falloff == falloff, falloff.label())
                    .clicked()
                {
                    brush.falloff = falloff;
                }
            }
        });
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            let _ = crate::ui::kit::checkbox(ui, &mut brush.symmetry, "Symmetry").changed();
            if brush.symmetry {
                for axis in MirrorAxis::ALL {
                    if crate::ui::kit::selectable_label(
                        ui,
                        brush.mirror_axis == axis,
                        format!("{} axis", axis.label()),
                    )
                    .clicked()
                    {
                        brush.mirror_axis = axis;
                    }
                }
            }
        });
        if brush != self.sculpt_brush {
            self.sculpt_brush = brush;
        }
        ui.horizontal_wrapped(|ui| {
            ui.add_space(10.0);
            let count = self.params.sculpt.len();
            ui.label(
                egui::RichText::new(format!(
                    "{count} sculpt dab{}",
                    if count == 1 { "" } else { "s" }
                ))
                .font(theme::caption())
                .color(theme.palette.text_secondary),
            );
            if theme::button(ui, "Undo", 60.0)
                .on_hover_text("Undo the last sculpt stroke or edit.")
                .clicked()
            {
                self.undo();
            }
            if theme::button(ui, "Clear", 60.0)
                .on_hover_text("Remove every sculpt stroke.")
                .clicked()
            {
                self.clear_sculpt();
            }
            if theme::preset_button(ui, "Sculpt tool", self.tool == Tool::Sculpt, 96.0).clicked() {
                self.tool = if self.tool == Tool::Sculpt {
                    Tool::Select
                } else {
                    Tool::Sculpt
                };
            }
        });
        ui.add_space(4.0);
        ui.separator();
    }

    /// Pick the branch or leaf cluster under a viewport pixel. The ray tests
    /// the displayed tree's bark and leaves and the nearest hit wins: bark
    /// gives the branch subtree, leaves give the cluster on their parent
    /// branch. Trunks, main stems, empty ground and meshes without tube
    /// records (such as a billboard) give None.
    pub fn branch_hit_at_screen(&self, point: [f32; 2], viewport: [f32; 2]) -> Option<BranchPick> {
        if viewport[0] < 8.0 || viewport[1] < 8.0 || !self.tree_visible {
            return None;
        }
        let (origin, dir) = self.screen_ray(point, viewport)?;
        let mut best: Option<(f32, BranchPick)> = None;
        let test = |mesh: &crate::mesh::MeshData,
                    tubes: &[u32],
                    target: OverrideTarget,
                    best: &mut Option<(f32, BranchPick)>| {
            for triangle in mesh.indices.chunks_exact(3) {
                let [ia, ib, ic] = [
                    triangle[0] as usize,
                    triangle[1] as usize,
                    triangle[2] as usize,
                ];
                if ia >= mesh.positions.len()
                    || ib >= mesh.positions.len()
                    || ic >= mesh.positions.len()
                {
                    continue;
                }
                let tube = tubes.get(ia).copied().unwrap_or(u32::MAX);
                if tube == u32::MAX {
                    continue;
                }
                let a = glam::Vec3::from_array(mesh.positions[ia]);
                let b = glam::Vec3::from_array(mesh.positions[ib]);
                let c = glam::Vec3::from_array(mesh.positions[ic]);
                let edge1 = b - a;
                let edge2 = c - a;
                let pvec = dir.cross(edge2);
                let det = edge1.dot(pvec);
                if det.abs() < 1e-8 {
                    continue;
                }
                let inv_det = 1.0 / det;
                let tvec = origin - a;
                let u = tvec.dot(pvec) * inv_det;
                if !(0.0..=1.0).contains(&u) {
                    continue;
                }
                let qvec = tvec.cross(edge1);
                let v = dir.dot(qvec) * inv_det;
                if v < 0.0 || u + v > 1.0 {
                    continue;
                }
                let t = edge2.dot(qvec) * inv_det;
                if t <= 1e-4 {
                    continue;
                }
                if best.as_ref().is_none_or(|(closest, _)| t < *closest) {
                    *best = Some((t, BranchPick::new(target, tube)));
                }
            }
        };
        test(
            &self.tree.bark,
            &self.tree.bark_tube,
            OverrideTarget::Branch,
            &mut best,
        );
        test(
            &self.tree.leaves,
            &self.tree.leaf_tube,
            OverrideTarget::LeafCluster,
            &mut best,
        );
        best.map(|(_, pick)| pick)
    }

    /// Pick a branch or leaf cluster at a viewport pixel for the Branch
    /// editor. A click on empty ground clears the pick.
    pub fn pick_branch_at_screen(
        &mut self,
        point: [f32; 2],
        viewport: [f32; 2],
    ) -> Option<BranchPick> {
        let pick = self.branch_hit_at_screen(point, viewport);
        self.branch_pick = pick;
        if let Some(pick) = pick {
            let text = format!("Branch editor: picked {}.", pick.label());
            self.status.ok(&text);
            self.log(LogLevel::Info, text);
        }
        pick
    }

    /// The stored override of a picked branch or leaf cluster, or a fresh
    /// inactive one when it has none yet.
    pub fn branch_override(&self, pick: BranchPick) -> BranchOverride {
        self.params
            .overrides
            .get(pick.target, pick.branch)
            .cloned()
            .unwrap_or_else(|| BranchOverride::new(pick.target, pick.branch))
            .sanitized()
    }

    /// Put one override in place for a branch or leaf cluster. Returns true
    /// when the plant changed. A snapshot makes it one undo step.
    fn apply_branch_override(
        &mut self,
        pick: BranchPick,
        entry: BranchOverride,
        snapshot: bool,
    ) -> bool {
        let before = self.branch_override(pick);
        let mut entry = entry;
        entry.target = pick.target;
        entry.branch = pick.branch;
        let entry = entry.sanitized();
        if before == entry {
            return false;
        }
        if snapshot {
            self.snapshot();
        }
        self.params.overrides.set(entry);
        self.params_changed();
        self.rebuild_if_changed();
        true
    }

    /// Edit the picked branch or leaf cluster as one undo step. Returns true
    /// when the plant changed.
    pub fn edit_selected_branch<F: FnOnce(&mut BranchOverride)>(&mut self, edit: F) -> bool {
        let Some(pick) = self.branch_pick else {
            return false;
        };
        let mut entry = self.branch_override(pick);
        edit(&mut entry);
        self.apply_branch_override(pick, entry, true)
    }

    /// Hide or show the picked branch or leaf cluster, as one undo step.
    pub fn hide_selected_branch(&mut self, hidden: bool) -> bool {
        self.edit_selected_branch(|entry| entry.hidden = hidden)
    }

    /// Move the picked branch or leaf cluster by an offset in metres.
    pub fn move_selected_branch(&mut self, offset: [f32; 3]) -> bool {
        self.edit_selected_branch(|entry| entry.offset = offset)
    }

    /// Scale the picked branch or leaf cluster about its base or centre.
    pub fn scale_selected_branch(&mut self, scale: f32) -> bool {
        self.edit_selected_branch(|entry| entry.scale = scale)
    }

    /// Swap the leaf mesh of the picked leaf cluster. None keeps the species
    /// leaf.
    pub fn swap_selected_leaf_shape(&mut self, shape: Option<crate::model::LeafShapeKind>) -> bool {
        self.edit_selected_branch(|entry| entry.leaf_shape = shape)
    }

    /// Open the universal plant architecture window on one of its tabs:
    /// 0 plant graph, 1 organ library, 2 species descriptor, 3 morphology
    /// engines.
    pub fn open_plant_arch(&mut self, tab: usize) {
        self.plant_arch_open = true;
        self.plant_arch_tab = tab.min(3);
        self.plant_arch_status.clear();
        self.plant_arch_status_ok = true;
        self.refresh_plant_arch_library();
        self.refresh_plant_arch_graph();
    }

    fn plant_arch_params_fingerprint(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        match serde_json::to_vec(&self.params) {
            Ok(bytes) => bytes.hash(&mut hasher),
            Err(_) => 0u8.hash(&mut hasher),
        }
        self.tree_edit_seq.hash(&mut hasher);
        hasher.finish()
    }

    /// Rebuild the plant graph for the live plant and cache it for the window.
    pub fn refresh_plant_arch_graph(&mut self) {
        let params = self.params.clamped();
        let growth = crate::tree::plant_graph::growth_state_for(&params, 1.0);
        let graph = crate::tree::plant_graph::build_plant_graph_with_growth(&params, growth);
        self.plant_arch_graph = Some(graph);
        self.plant_arch_graph_fingerprint = self.plant_arch_params_fingerprint();
    }

    /// The current plant graph, rebuilt when the plant parameters changed.
    pub fn ensure_plant_arch_graph(&mut self) -> &crate::tree::plant_graph::PlantGraph {
        let fingerprint = self.plant_arch_params_fingerprint();
        if self.plant_arch_graph.is_none() || self.plant_arch_graph_fingerprint != fingerprint {
            self.refresh_plant_arch_graph();
        }
        self.plant_arch_graph
            .as_ref()
            .expect("plant graph was just refreshed")
    }

    /// Validate the current graph and return its summary line.
    pub fn validate_plant_arch_graph(&mut self) -> Result<String, String> {
        self.refresh_plant_arch_graph();
        let graph = self
            .plant_arch_graph
            .as_ref()
            .ok_or_else(|| "No plant graph yet.".to_owned())?;
        graph.validate()?;
        Ok(format!("Valid plant graph · {}", graph.summary()))
    }

    /// Export the graph JSON. Desktop writes `grove_plant_graph.json`; the
    /// browser build stores it in localStorage under `grove_last_plant_graph`.
    pub fn export_plant_arch_graph(&mut self) -> Result<String, String> {
        self.refresh_plant_arch_graph();
        let graph = self
            .plant_arch_graph
            .as_ref()
            .ok_or_else(|| "No plant graph yet.".to_owned())?;
        graph.validate()?;
        let json = graph.to_json()?;
        let bytes = json.len();
        #[cfg(not(target_arch = "wasm32"))]
        {
            let path = std::path::Path::new("grove_plant_graph.json");
            std::fs::write(path, &json)
                .map_err(|error| format!("Cannot write {}: {error}", path.display()))?;
            Ok(format!("Exported grove_plant_graph.json ({bytes} bytes)."))
        }
        #[cfg(target_arch = "wasm32")]
        {
            crate::tree::species_def::store_browser_text("grove_last_plant_graph", &json)?;
            Ok(format!(
                "Exported plant graph JSON to browser storage ({bytes} bytes)."
            ))
        }
    }

    /// Attach one library organ definition to the live plant. The module gets
    /// a stable id, its own parameters, seed and material slot, and the plant
    /// rebuilds with the organ's real geometry.
    pub fn add_organ_to_plant(&mut self, organ_id: &str) -> Result<(), String> {
        let def = crate::tree::organs::find_organ(organ_id)
            .ok_or_else(|| format!("Unknown organ definition \"{organ_id}\"."))?;
        let mut index = 1usize;
        let id = loop {
            let candidate = format!("organ-{index}");
            if !self
                .params
                .organs
                .iter()
                .any(|module| module.id == candidate)
            {
                break candidate;
            }
            index += 1;
        };
        let mut module = crate::tree::organs::OrganModule::from_def(&def, id);
        module.params.seed = self.params.seed ^ (self.params.organs.len() as u64 + 1) ^ 0x0A11;
        self.snapshot();
        self.params.organs.push(module);
        self.params = self.params.clamped();
        self.params_changed();
        self.rebuild_if_changed();
        self.refresh_plant_arch_graph();
        self.plant_arch_status = format!("Attached {} to the plant.", def.name);
        self.plant_arch_status_ok = true;
        Ok(())
    }

    /// Attach a small demonstration set of organs: a flower, a fruit and a
    /// surface detail. Used by the review URL and desktop render flags.
    pub fn add_demo_organs(&mut self) {
        for id in ["flower.radial", "fruit.berry", "surface.lenticel"] {
            if !self.params.organs.iter().any(|module| module.organ == id) {
                let _ = self.add_organ_to_plant(id);
            }
        }
    }

    /// Remove one attached organ module by its stable id.
    pub fn remove_organ_from_plant(&mut self, module_id: &str) -> bool {
        let before = self.params.organs.len();
        self.params.organs.retain(|module| module.id != module_id);
        if self.params.organs.len() == before {
            return false;
        }
        self.snapshot();
        self.params_changed();
        self.rebuild_if_changed();
        self.refresh_plant_arch_graph();
        self.plant_arch_status = format!("Removed organ module {module_id}.");
        self.plant_arch_status_ok = true;
        true
    }

    /// Apply organ-module edits already made on `self.params.organs`.
    pub fn plant_arch_organs_changed(&mut self) {
        self.params = self.params.clamped();
        self.params_changed();
        self.rebuild_if_changed();
        self.refresh_plant_arch_graph();
    }

    /// Reload the custom species library (desktop folder or browser storage).
    pub fn refresh_plant_arch_library(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.plant_arch_custom_library = crate::tree::species_def::list_custom_species(
                std::path::Path::new(crate::tree::species_def::CUSTOM_SPECIES_DIR),
            )
            .into_iter()
            .filter_map(Result::ok)
            .collect();
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.plant_arch_custom_library =
                crate::tree::species_def::list_browser_custom_species();
        }
    }

    /// Create a custom species descriptor from the live plant and save it in
    /// the user library. It uses the same validated format as the built-ins.
    pub fn create_plant_arch_custom_species(
        &mut self,
    ) -> Result<crate::species::SpeciesFile, String> {
        let name = self.plant_arch_species_name.trim().to_owned();
        if name.is_empty() {
            return Err("Type a custom species name first.".to_owned());
        }
        let mut species = self.current_species_file(&name);
        let base_builder = crate::tree::species_def::MorphologyDescriptor::for_form(species.form);
        species.morphology = base_builder;
        species.morphology.builder = format!("{}_custom", species.morphology.builder);
        species.morphology.notes =
            "Custom species created in the Plant architecture window.".to_owned();
        species.organs = self.params.organs.clone();
        species.generator.organs = species.organs.clone();
        species.parameter_ranges = crate::tree::species_def::ParameterRanges::from_variation(
            &species.variation,
            &species.generator,
        )
        .for_form(species.form);
        species.phenology =
            crate::tree::species_def::Phenology::for_plant(self.params.evergreen, self.params.form);
        let base = crate::tree::species_def::slugify(&name);
        let mut id = base.clone();
        let mut suffix = 2u32;
        let clash = |candidate: &str, list: &[crate::species::SpeciesFile]| {
            list.iter()
                .any(|entry| entry.id == candidate && entry.name != name)
        };
        while clash(&id, &self.plant_arch_custom_library) {
            id = format!("{base}-{suffix}");
            suffix += 1;
        }
        // Saving the same name again replaces that entry with the same id.
        if let Some(existing) = self
            .plant_arch_custom_library
            .iter()
            .find(|entry| entry.name == name)
        {
            id = existing.id.clone();
        }
        species.id = id.clone();
        species.ensure_plant_graph()?;
        species.validate()?;
        #[cfg(not(target_arch = "wasm32"))]
        let location = {
            let dir = std::path::Path::new(crate::tree::species_def::CUSTOM_SPECIES_DIR);
            std::fs::create_dir_all(dir)
                .map_err(|error| format!("Cannot create {}: {error}", dir.display()))?;
            let path = dir.join(format!("{id}.species.json"));
            crate::species::save_species_file(&path, &species)?;
            path.display().to_string()
        };
        #[cfg(target_arch = "wasm32")]
        let location = {
            let count = crate::tree::species_def::save_browser_custom_species(&species)?;
            format!("browser species library ({count} saved)")
        };
        self.plant_arch_custom_species = Some(species.clone());
        self.refresh_plant_arch_library();
        self.plant_arch_status = format!(
            "Saved custom species “{}” to {location}. It uses the shared descriptor format (v{}, {} bytes of plant graph JSON).",
            species.name,
            crate::species::SPECIES_VERSION,
            species
                .plant_graph
                .as_ref()
                .and_then(|g| g.to_json().ok())
                .map(|j| j.len())
                .unwrap_or(0)
        );
        self.plant_arch_status_ok = true;
        Ok(species)
    }

    /// Save edits to a custom species descriptor, refreshing its plant graph
    /// and the user library. The same validation runs for built-in and custom
    /// species.
    pub fn save_plant_arch_species_descriptor(
        &mut self,
        mut species: crate::species::SpeciesFile,
    ) -> Result<String, String> {
        species.sync_descriptor();
        if species.id.trim().is_empty() {
            species.id = crate::tree::species_def::slugify(&species.name);
        }
        species.plant_graph = None;
        species.ensure_plant_graph()?;
        species.validate()?;
        #[cfg(not(target_arch = "wasm32"))]
        let location = {
            let dir = std::path::Path::new(crate::tree::species_def::CUSTOM_SPECIES_DIR);
            std::fs::create_dir_all(dir)
                .map_err(|error| format!("Cannot create {}: {error}", dir.display()))?;
            let path = dir.join(format!("{}.species.json", species.id));
            crate::species::save_species_file(&path, &species)?;
            path.display().to_string()
        };
        #[cfg(target_arch = "wasm32")]
        let location = {
            let count = crate::tree::species_def::save_browser_custom_species(&species)?;
            format!("browser species library ({count} saved)")
        };
        self.plant_arch_species_name = species.name.clone();
        self.plant_arch_custom_species = Some(species.clone());
        self.refresh_plant_arch_library();
        let message = format!(
            "Saved descriptor changes for “{}” to {location}.",
            species.name
        );
        self.plant_arch_status = message.clone();
        self.plant_arch_status_ok = true;
        Ok(message)
    }

    /// Apply a custom species descriptor to the live plant, materials, season
    /// and growth fields, then rebuild.
    pub fn apply_plant_arch_species(&mut self, species: crate::species::SpeciesFile) {
        self.snapshot();
        self.params = species.params();
        self.materials = species.materials.clone();
        self.season = species.season;
        self.season_amount = species.season_amount;
        self.stage = species.stage;
        self.stage_blend = species.stage_blend;
        self.age = species.age;
        self.lifespan = species.lifespan;
        self.growth_rate = species.growth_rate;
        self.variation = species.variation.clamped();
        self.seed_mode = species.seed.mode;
        self.variation_index = 0;
        self.branch_pick = None;
        self.branch_ui_dragging = false;
        self.season_density = self.params.leaf_density;
        self.age = species.age;
        self.plant_arch_species_name = species.name.clone();
        self.plant_arch_custom_species = Some(species.clone());
        self.params_changed();
        self.rebuild_if_changed();
        self.refresh_plant_arch_graph();
        self.plant_arch_status = format!(
            "Reopened “{}” (descriptor v{}, {} organ modules).",
            species.name,
            species.version,
            species.organs.len()
        );
        self.plant_arch_status_ok = true;
    }

    /// Add the current custom species beside Oak in the forest species list
    /// and switch to Forest mode, so the custom species grows in a mixed stand.
    pub fn use_custom_species_in_mixed_forest(&mut self) -> Result<(), String> {
        let species = match &self.plant_arch_custom_species {
            Some(species) => species.clone(),
            None => self.create_plant_arch_custom_species()?,
        };
        crate::tree::species_def::validate_species(&species)?;
        if self.forest.species.is_empty()
            && let Some(oak) = crate::tree::library::build_species("oak")
        {
            self.forest
                .species
                .push(crate::tree::forest::ForestSpecies::from_definition(
                    oak, 0.6,
                ));
        }
        self.forest.species.retain(|entry| {
            entry.name != species.name
                || entry.definition.as_ref().map(|d| d.id.as_str()) != Some(species.id.as_str())
        });
        self.forest
            .species
            .push(crate::tree::forest::ForestSpecies::from_definition(
                species.clone(),
                0.4,
            ));
        let names: Vec<String> = self
            .forest
            .species
            .iter()
            .map(|entry| {
                if entry.name.is_empty() {
                    "current tree".to_owned()
                } else {
                    entry.name.clone()
                }
            })
            .collect();
        if !self.scene_mode.is_forest() {
            self.set_scene_mode(SceneMode::Forest);
        } else {
            self.built_params = None;
            self.forest_scene = None;
            self.rebuild_if_changed();
        }
        self.plant_arch_status = format!(
            "“{}” is in the mixed forest with {}.",
            species.name,
            names.join(", ")
        );
        self.plant_arch_status_ok = true;
        Ok(())
    }

    /// Open the unified authoring workspace on one of its five workspaces:
    /// 0 Species Studio, 1 Plant Designer, 2 Procedural Graph, 3 Custom Organ
    /// Builder, 4 Ecosystem Designer.
    pub fn open_authoring(&mut self, tab: usize) {
        self.authoring_open = true;
        self.authoring_tab = tab.min(4);
        self.authoring_status.clear();
        self.authoring_status_ok = true;
        self.ensure_authoring_project();
    }

    /// Make sure an authoring project exists for the live plant.
    pub fn ensure_authoring_project(&mut self) {
        if self.authoring_project.is_some() {
            return;
        }
        let name = if self.plant_arch_species_name.trim().is_empty() {
            "Authored plant".to_owned()
        } else {
            self.plant_arch_species_name.trim().to_owned()
        };
        let mut species = self.current_species_file(&name);
        let _ = species.ensure_plant_graph();
        let mut project = crate::tree::authoring::AuthoringProject::new(name, species);
        let _ = project.rebuild_graph();
        self.authoring_selected_instance = 0;
        self.authoring_project = Some(project);
    }

    /// The live plant changed: rebuild the plant graph, the authoring project
    /// species and the software preview from the same parameters.
    pub fn authoring_live_changed(&mut self) {
        self.params = self.params.clamped();
        self.params_changed();
        self.rebuild_if_changed();
        self.refresh_plant_arch_graph();
        self.authoring_preview = None;
        self.authoring_sync_from_live_plant();
    }

    /// Copy the live plant into the authoring project species, keeping its id
    /// so the ecosystem instances stay linked.
    pub fn authoring_sync_from_live_plant(&mut self) {
        self.ensure_authoring_project();
        let Some(project) = self.authoring_project.as_ref() else {
            return;
        };
        let name = project.species.name.clone();
        let id = project.species.id.clone();
        let form = project.species.form;
        let engine = project.species.morphology.engine.clone();
        let mut species = self.current_species_file(&name);
        species.id = id;
        if species.form != form || species.morphology.engine != engine {
            species.morphology =
                crate::tree::species_def::MorphologyDescriptor::for_form(species.form);
        }
        species.plant_graph = None;
        if species.ensure_plant_graph().is_ok()
            && let Some(project) = self.authoring_project.as_mut()
        {
            project.species = species;
        }
    }

    /// Save the live plant as the project species in the custom species
    /// library. Returns the saved species.
    pub fn authoring_save_species(&mut self) -> Result<crate::species::SpeciesFile, String> {
        self.ensure_authoring_project();
        self.authoring_sync_from_live_plant();
        let (name, old_id) = {
            let project = self.authoring_project.as_ref().expect("project exists");
            (project.species.name.clone(), project.species.id.clone())
        };
        self.plant_arch_species_name = name.clone();
        let saved = self.create_plant_arch_custom_species()?;
        let project = self.authoring_project.as_mut().expect("project exists");
        project.species = saved.clone();
        project.name = name;
        if old_id != saved.id {
            for instance in &mut project.instances {
                if instance.species_id == old_id {
                    instance.species_id = saved.id.clone();
                }
            }
        }
        project.record(format!("Saved species {} ({})", saved.name, saved.id));
        self.authoring_status = self.plant_arch_status.clone();
        self.authoring_status_ok = true;
        Ok(saved)
    }

    /// Load a library species into the same project, relinking its ecosystem
    /// instances to the new species id.
    pub fn authoring_load_species(&mut self, id: &str) -> Result<(), String> {
        let species = crate::tree::library::build_species(id)
            .ok_or_else(|| format!("Species \"{id}\" is not in the library."))?;
        self.ensure_authoring_project();
        let old_id = self
            .authoring_project
            .as_ref()
            .map(|project| project.species.id.clone())
            .unwrap_or_default();
        self.apply_plant_arch_species(species.clone());
        if let Some(project) = self.authoring_project.as_mut() {
            project.species = species.clone();
            project.name = species.name.clone();
            if old_id != species.id {
                for instance in &mut project.instances {
                    if instance.species_id == old_id {
                        instance.species_id = species.id.clone();
                    }
                }
            }
            project.record(format!("Loaded species {} from the library", species.name));
        }
        self.authoring_preview = None;
        Ok(())
    }

    /// Apply one reusable trait preset to the project species and refresh the
    /// live plant and shared preview.
    pub fn authoring_apply_trait_preset(&mut self, id: &str) -> Result<(), String> {
        self.ensure_authoring_project();
        {
            let project = self.authoring_project.as_mut().expect("project exists");
            project.apply_trait_preset(id)?;
        }
        if let Some(species) = self
            .authoring_project
            .as_ref()
            .map(|project| project.species.clone())
        {
            self.apply_plant_arch_species(species);
        }
        self.authoring_preview = None;
        Ok(())
    }

    /// Turn the advanced trait and organ compatibility override on or off on
    /// the project species.
    pub fn authoring_set_advanced_override(&mut self, allow: bool) -> Result<(), String> {
        self.ensure_authoring_project();
        {
            let project = self.authoring_project.as_mut().expect("project exists");
            project.set_advanced_override(allow)?;
        }
        self.authoring_preview = None;
        Ok(())
    }

    /// Write the project species into the forest species list and rebuild the
    /// forest so every placed tree follows it.
    fn authoring_write_forest_species(&mut self, before: crate::tree::forest::ForestParams) {
        self.ensure_authoring_project();
        let Some(project) = self.authoring_project.as_ref() else {
            return;
        };
        let species = project.species.clone();
        if let Some(entry) = self.forest.species.iter_mut().find(|entry| {
            entry
                .definition
                .as_ref()
                .map(|definition| definition.id.as_str())
                == Some(species.id.as_str())
        }) {
            entry.name = species.name.clone();
            entry.definition = Some(species);
        } else {
            self.forest
                .species
                .push(crate::tree::forest::ForestSpecies::from_definition(
                    species, 0.4,
                ));
        }
        if self.scene_mode.is_forest() {
            self.after_tree_edit(before);
        } else {
            self.forest_scene = None;
        }
    }

    /// Save the project species and place three linked instances in the
    /// ecosystem. The forest species list keeps a matching entry so Forest
    /// mode shows the same plant.
    pub fn authoring_place_in_ecosystem(&mut self) -> Result<usize, String> {
        self.ensure_authoring_project();
        let saved = self
            .authoring_project
            .as_ref()
            .map(|project| {
                project.species.plant_graph.is_some()
                    && project
                        .history
                        .iter()
                        .any(|step| step.starts_with("Saved species"))
            })
            .unwrap_or(false);
        if !saved {
            self.authoring_save_species()?;
        }
        let before = self.forest.clone();
        self.use_custom_species_in_mixed_forest()?;
        let project = self.authoring_project.as_mut().expect("project exists");
        let already = project.instances.len();
        let spots = [(0.0f32, 0.0f32, 4.0f32), (1.6, -0.4, 5.5), (-1.1, 1.0, 3.0)];
        for (index, (x, z, age)) in spots.iter().enumerate() {
            if index >= already {
                project.place(*x, *z, *age);
            }
        }
        let placed = project.linked_instances();
        let name = project.species.name.clone();
        let id = project.species.id.clone();
        if let Some(first) = project.instances.first() {
            self.authoring_selected_instance = first.id;
        }
        self.authoring_write_forest_species(before);
        self.authoring_status = format!(
            "Placed {placed} instances of “{name}” in the ecosystem. Each one links to species “{id}”."
        );
        self.authoring_status_ok = true;
        Ok(placed)
    }

    /// Edit the placed species through one of its ecosystem instances: the
    /// species height changes for every linked instance, the instance scale
    /// only for that one. The live plant and the forest follow.
    pub fn authoring_edit_instance(
        &mut self,
        instance_id: u32,
        height: Option<f32>,
        scale: Option<f32>,
    ) -> Result<String, String> {
        self.ensure_authoring_project();
        let before = self.forest.clone();
        let species = {
            let project = self.authoring_project.as_mut().expect("project exists");
            project.edit_instance(instance_id, height, scale)?;
            project.species.clone()
        };
        let name = species.name.clone();
        self.apply_plant_arch_species(species);
        self.authoring_write_forest_species(before);
        self.authoring_preview = None;
        let new_height = self
            .authoring_project
            .as_ref()
            .map(|project| project.species.generator.trunk_height)
            .unwrap_or(0.0);
        self.authoring_status = format!(
            "Edited “{name}” through instance {instance_id}: species height {new_height:.2} m, all linked instances and the live plant updated."
        );
        self.authoring_status_ok = true;
        Ok(self.authoring_status.clone())
    }

    /// Export the project plant and ecosystem: GLB, OBJ, ecosystem JSON and
    /// project file. Desktop writes into the export folder; the browser build
    /// downloads the files and keeps the ecosystem JSON in browser storage.
    pub fn authoring_export_all(&mut self) -> Result<String, String> {
        self.ensure_authoring_project();
        let project = self.authoring_project.as_ref().expect("project exists");
        project.validate()?;
        let glb = project.export_glb()?;
        let obj = project.export_obj()?;
        let ecosystem = project.export_ecosystem_json()?;
        let projection = project.to_json()?;
        let id = project.species.id.clone();
        let triangles = project.build_mesh().triangle_count();
        #[cfg(not(target_arch = "wasm32"))]
        let message = {
            let dir = std::path::PathBuf::from(self.export_folder.trim());
            std::fs::create_dir_all(&dir)
                .map_err(|error| format!("Cannot create {}: {error}", dir.display()))?;
            let glb_path = dir.join(format!("{id}.glb"));
            let obj_path = dir.join(format!("{id}.obj"));
            let eco_path = dir.join(format!("{id}_ecosystem.json"));
            let project_path = dir.join(format!("{id}_authoring.json"));
            std::fs::write(&glb_path, &glb)
                .map_err(|error| format!("Cannot write {}: {error}", glb_path.display()))?;
            std::fs::write(&obj_path, &obj)
                .map_err(|error| format!("Cannot write {}: {error}", obj_path.display()))?;
            std::fs::write(&eco_path, &ecosystem)
                .map_err(|error| format!("Cannot write {}: {error}", eco_path.display()))?;
            std::fs::write(&project_path, &projection)
                .map_err(|error| format!("Cannot write {}: {error}", project_path.display()))?;
            format!(
                "Exported {id}.glb ({} bytes, {triangles} triangles), {id}.obj, {id}_ecosystem.json and {id}_authoring.json to {}.",
                glb.len(),
                dir.display()
            )
        };
        #[cfg(target_arch = "wasm32")]
        let message = {
            let _ = crate::web::download(&format!("{id}.glb"), "model/gltf-binary", &glb);
            let _ = crate::web::download(&format!("{id}.obj"), "text/plain", obj.as_bytes());
            let _ = crate::web::download(
                &format!("{id}_ecosystem.json"),
                "application/json",
                ecosystem.as_bytes(),
            );
            let _ = crate::web::download(
                &format!("{id}_authoring.json"),
                "application/json",
                projection.as_bytes(),
            );
            crate::tree::species_def::store_browser_text("grove_authoring_ecosystem", &ecosystem)?;
            format!(
                "Exported {id}.glb ({} bytes, {triangles} triangles), {id}.obj, {id}_ecosystem.json and {id}_authoring.json to browser downloads and storage.",
                glb.len()
            )
        };
        if let Some(project) = self.authoring_project.as_mut() {
            project.record("Exported GLB, OBJ and ecosystem JSON");
        }
        self.authoring_status = message.clone();
        self.authoring_status_ok = true;
        Ok(message)
    }

    /// Run the full authoring workflow for the review URL and the desktop
    /// screenshots: load Lavender, rename it, save the species, place three
    /// instances and edit the species through instance 2.
    pub fn authoring_run_demo(&mut self) -> Result<(), String> {
        self.ensure_authoring_project();
        let fresh = self
            .authoring_project
            .as_ref()
            .map(|project| project.instances.is_empty())
            .unwrap_or(true);
        if fresh {
            self.authoring_load_species("lavender")?;
            if let Some(project) = self.authoring_project.as_mut() {
                project.species.name = "Studio lavender".to_owned();
                project.species.id = "studio-lavender".to_owned();
                project.name = "Studio lavender".to_owned();
                project.history.clear();
            }
            self.plant_arch_species_name = "Studio lavender".to_owned();
            let _ = self.authoring_save_species();
            if let Some(project) = self.authoring_project.as_mut() {
                project
                    .record("Authored lavender with the Plant Designer and Custom Organ Builder");
            }
            self.authoring_place_in_ecosystem()?;
            let second = self
                .authoring_project
                .as_ref()
                .and_then(|project| project.instances.get(1).map(|instance| instance.id));
            if let Some(id) = second {
                self.authoring_edit_instance(id, Some(1.45), Some(1.1))?;
            }
        }
        Ok(())
    }

    /// Refresh the custom species library after a save, so the Authoring
    /// window lists newly saved species while a second window is open.
    pub fn refresh_authoring_library(&mut self) {
        self.refresh_plant_arch_library();
    }

    /// Open the leaf-mesh editor on the current plant: its saved custom leaf
    /// when it has one, otherwise the species leaf outline as a start. Loads
    /// the saved leaf shape library.
    pub fn open_leaf_editor(&mut self) {
        self.leaf_editor_open = true;
        if let Some(custom) = self.params.custom_leaf.clone() {
            self.leaf_draft = custom.clamped();
        } else {
            let texture = self.leaf_draft.texture.clone();
            self.leaf_draft =
                crate::tree::leaf_shape::CustomLeafShape::from_builtin(self.params.leaf_shape_kind);
            self.leaf_draft.texture = texture;
        }
        if self.leaf_draft.texture.is_empty() {
            self.leaf_draft.texture = "species".to_owned();
        }
        self.leaf_selected_point = None;
        self.leaf_dragging_point = None;
        self.leaf_lasso.clear();
        self.leaf_editor_status.clear();
        self.refresh_leaf_library();
    }

    /// Reload the saved custom leaf library (desktop `grove_leaves/`, browser
    /// storage).
    pub fn refresh_leaf_library(&mut self) {
        self.leaf_library = crate::tree::leaf_shape::list_library();
    }

    /// Start the drawing again from one of the built-in leaf shapes. Keeps the
    /// name and the picked texture.
    pub fn load_leaf_builtin(&mut self, kind: crate::model::LeafShapeKind) {
        let texture = self.leaf_draft.texture.clone();
        let name = self.leaf_draft.name.trim().to_owned();
        // Keep a name the user typed; an automatic "<Shape> leaf" name follows
        // the shape that was picked.
        let automatic = name.is_empty()
            || crate::model::LeafShapeKind::ALL
                .iter()
                .any(|shape| name.eq_ignore_ascii_case(&format!("{} leaf", shape.label())));
        self.leaf_draft = crate::tree::leaf_shape::CustomLeafShape::from_builtin(kind);
        self.leaf_draft.texture = texture;
        if !automatic {
            self.leaf_draft.name = name;
        }
        self.leaf_selected_point = None;
        self.leaf_editor_status.clear();
    }

    /// Pick the leaf texture for the drawing. A built-in preset switches the
    /// species leaf material at once, so the viewport, the Leaf atlas and the
    /// exports show it; `species` keeps the material texture as it is.
    pub fn set_leaf_texture(&mut self, preset: &str, snapshot: bool) {
        let id = crate::tree::leaf_shape::texture_preset_by_id(preset)
            .map(|preset| preset.id)
            .unwrap_or("species");
        let path = crate::tree::leaf_shape::texture_asset_path(id);
        let same_draft = self.leaf_draft.texture == id;
        let same_material = match path {
            Some(path) => self.materials.leaf_texture == path,
            None => true,
        };
        if same_draft && same_material {
            return;
        }
        if snapshot {
            self.snapshot();
        }
        self.leaf_draft.texture = id.to_owned();
        if let Some(path) = path {
            self.materials.leaf_texture = path.to_owned();
            self.params_changed();
            self.rebuild_if_changed();
        }
        self.leaf_editor_status = format!(
            "Leaf texture: {}.",
            crate::tree::leaf_shape::texture_label(id)
        );
        self.leaf_editor_status_ok = true;
    }

    /// Delete the selected point of the editor drawing. A leaf keeps at least
    /// three points. Returns true when a point was removed.
    pub fn delete_selected_leaf_point(&mut self) -> bool {
        let Some(index) = self.leaf_selected_point else {
            return false;
        };
        if self.leaf_draft.points.len() <= crate::tree::leaf_shape::MIN_POINTS {
            self.leaf_editor_status =
                "A leaf needs at least 3 points. Add another point before deleting this one."
                    .to_owned();
            self.leaf_editor_status_ok = false;
            return false;
        }
        if index < self.leaf_draft.points.len() {
            self.leaf_draft.points.remove(index);
            self.leaf_editor_status = format!("Deleted point {}.", index + 1);
            self.leaf_editor_status_ok = true;
        }
        self.leaf_selected_point = None;
        self.leaf_dragging_point = None;
        true
    }

    /// Apply the drawing in the editor to this species, as one undo step. The
    /// outline, name and texture save in `TreeParams.custom_leaf`.
    pub fn apply_leaf_draft(&mut self) -> bool {
        let shape = self.leaf_draft.clone().clamped();
        if !shape.is_usable() {
            self.leaf_editor_status =
                "Add at least 3 points around a real leaf area before applying.".to_owned();
            self.leaf_editor_status_ok = false;
            return false;
        }
        if self.params.custom_leaf.as_ref() == Some(&shape) {
            self.leaf_editor_status =
                format!("“{}” is already applied to this species.", shape.name);
            self.leaf_editor_status_ok = true;
            return false;
        }
        self.snapshot();
        if let Some(path) = crate::tree::leaf_shape::texture_asset_path(&shape.texture) {
            self.materials.leaf_texture = path.to_owned();
        }
        let triangles = {
            let mut spec = self.params.leaf_spec();
            spec.custom = Some(std::sync::Arc::new(shape.clone()));
            spec.triangles()
        };
        let summary = format!(
            "Applied “{}” to this species: {} points, {triangles} triangles per leaf.",
            shape.name,
            shape.outline_points()
        );
        self.params.custom_leaf = Some(shape.clone());
        self.leaf_draft = shape;
        self.params_changed();
        self.rebuild_if_changed();
        self.leaf_editor_status = summary.clone();
        self.leaf_editor_status_ok = true;
        self.log(LogLevel::Info, summary);
        true
    }

    /// Pick a built-in leaf shape for the species. When a custom leaf is on,
    /// taking it off and switching to the built-in shape is one undo step.
    pub fn set_builtin_leaf_shape(&mut self, kind: crate::model::LeafShapeKind) -> bool {
        let had_custom = self.params.custom_leaf.is_some();
        if self.params.leaf_shape_kind == kind && !had_custom {
            return false;
        }
        if had_custom {
            self.snapshot();
            self.params.custom_leaf = None;
            self.leaf_editor_status =
                "Removed the custom leaf; this species uses its built-in shape again.".to_owned();
            self.leaf_editor_status_ok = true;
        }
        self.params.leaf_shape_kind = kind;
        self.params_changed();
        if had_custom {
            self.rebuild_if_changed();
        }
        true
    }

    /// Remove the custom leaf from this species and go back to its built-in
    /// leaf shape, as one undo step.
    pub fn remove_custom_leaf(&mut self) -> bool {
        if self.params.custom_leaf.is_none() {
            return false;
        }
        self.snapshot();
        self.params.custom_leaf = None;
        self.params_changed();
        self.rebuild_if_changed();
        self.leaf_editor_status =
            "Removed the custom leaf; this species uses its built-in shape again.".to_owned();
        self.leaf_editor_status_ok = true;
        true
    }

    /// Save the drawing in the custom leaf library (desktop `grove_leaves/`,
    /// browser storage).
    pub fn save_leaf_to_library(&mut self) -> bool {
        let shape = self.leaf_draft.clone().clamped();
        if !shape.is_usable() {
            self.leaf_editor_status =
                "Add at least 3 points around a real leaf area before saving.".to_owned();
            self.leaf_editor_status_ok = false;
            return false;
        }
        match crate::tree::leaf_shape::save_library(&shape) {
            Ok(where_saved) => {
                self.leaf_draft = shape;
                self.refresh_leaf_library();
                self.leaf_editor_status = format!(
                    "Saved “{}” · {where_saved} ({} shapes in the library).",
                    self.leaf_draft.name,
                    self.leaf_library.len()
                );
                self.leaf_editor_status_ok = true;
                true
            }
            Err(error) => {
                self.leaf_editor_status = error;
                self.leaf_editor_status_ok = false;
                false
            }
        }
    }

    /// Load one saved shape from the library into the editor drawing.
    pub fn load_leaf_from_library(&mut self, name: &str) -> bool {
        let Some(shape) = self
            .leaf_library
            .iter()
            .find(|shape| shape.name.eq_ignore_ascii_case(name))
            .cloned()
        else {
            return false;
        };
        self.leaf_draft = shape;
        self.leaf_selected_point = None;
        self.leaf_editor_status = format!(
            "Loaded “{}” from the library. Apply it to put it on this species.",
            self.leaf_draft.name
        );
        self.leaf_editor_status_ok = true;
        true
    }

    /// Delete one saved shape from the library.
    pub fn delete_leaf_from_library(&mut self, name: &str) -> bool {
        match crate::tree::leaf_shape::delete_library(name) {
            Ok(()) => {
                self.refresh_leaf_library();
                self.leaf_editor_status = format!("Deleted “{name}” from the library.");
                self.leaf_editor_status_ok = true;
                true
            }
            Err(error) => {
                self.leaf_editor_status = error;
                self.leaf_editor_status_ok = false;
                false
            }
        }
    }

    /// Remove the override on the picked branch or leaf cluster.
    pub fn reset_selected_override(&mut self) -> bool {
        let Some(pick) = self.branch_pick else {
            return false;
        };
        let fresh = BranchOverride::new(pick.target, pick.branch);
        self.apply_branch_override(pick, fresh, true)
    }

    /// Remove every branch and leaf override as one undo step.
    pub fn clear_branch_overrides(&mut self) -> bool {
        if self.params.overrides.is_empty() {
            return false;
        }
        self.snapshot();
        self.params.overrides.entries.clear();
        self.params_changed();
        self.rebuild_if_changed();
        self.status.ok("Cleared every branch override.");
        true
    }

    /// Where the picked branch or leaf cluster sits on screen, for the
    /// viewport marker. The average of its vertices is projected.
    pub fn branch_pick_screen(&self, viewport: [f32; 2]) -> Option<[f32; 2]> {
        let pick = self.branch_pick?;
        let (mesh, tubes) = match pick.target {
            OverrideTarget::Branch => (&self.tree.bark, &self.tree.bark_tube),
            OverrideTarget::LeafCluster => (&self.tree.leaves, &self.tree.leaf_tube),
        };
        let mut sum = glam::Vec3::ZERO;
        let mut count = 0u32;
        for (index, tube) in tubes.iter().enumerate() {
            if *tube != pick.branch {
                continue;
            }
            if let Some(position) = mesh.positions.get(index) {
                sum += glam::Vec3::from_array(*position);
                count += 1;
            }
        }
        if count == 0 {
            return None;
        }
        self.project_point(sum / count as f32, viewport)
    }

    /// Draw the Branch editor: pick in the viewport, then hide, move, scale
    /// or swap the leaf mesh of the picked branch or leaf cluster. Every
    /// action is one undo step.
    pub(crate) fn branch_editor_panel(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme;
        theme::section_header(ui, "Branch editor");
        ui.label(
            egui::RichText::new(
                "Pick Branch, then click a branch or a cluster of leaves in the viewport. Each edit is one undo step.",
            )
            .font(theme::caption())
            .color(theme.palette.text_secondary),
        );
        ui.add_space(3.0);
        let active = self.tool == Tool::Branch;
        ui.horizontal_wrapped(|ui| {
            ui.add_space(10.0);
            if theme::preset_button(ui, "Branch tool", active, 96.0)
                .on_hover_text(
                    "Click a branch or a leaf cluster in the viewport to edit it. Drag to orbit.",
                )
                .clicked()
            {
                self.tool = if active { Tool::Select } else { Tool::Branch };
            }
            if self.branch_pick.is_some() && theme::button(ui, "Clear pick", 78.0).clicked() {
                self.branch_pick = None;
            }
            let count = self.params.overrides.len();
            if count > 0 {
                ui.label(
                    egui::RichText::new(format!(
                        "{count} override{}",
                        if count == 1 { "" } else { "s" }
                    ))
                    .font(theme::caption())
                    .color(theme.palette.text_secondary),
                );
                if theme::button(ui, "Clear all", 70.0)
                    .on_hover_text("Remove every branch and leaf override, as one undo step.")
                    .clicked()
                {
                    self.clear_branch_overrides();
                }
            }
        });
        let Some(pick) = self.branch_pick else {
            ui.horizontal(|ui| {
                ui.add_space(10.0);
                ui.label(
                    egui::RichText::new("No branch or leaf cluster picked yet.")
                        .font(theme::caption())
                        .color(theme.palette.text_disabled),
                );
            });
            ui.add_space(4.0);
            ui.separator();
            return;
        };
        let before = self.branch_override(pick);
        let mut entry = before.clone();
        let mut changed = false;
        let mut snapshot_now = false;
        let mut dragging_now = false;
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            ui.label(
                egui::RichText::new(pick.label())
                    .font(theme::caption())
                    .color(theme.palette.text_primary),
            );
            ui.label(
                egui::RichText::new(entry.summary())
                    .font(theme::caption())
                    .color(theme.palette.text_secondary),
            );
        });
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            let label = match pick.target {
                OverrideTarget::Branch => "Hide branch",
                OverrideTarget::LeafCluster => "Hide leaves",
            };
            let mut hidden = entry.hidden;
            if crate::ui::kit::checkbox(ui, &mut hidden, label).changed() {
                entry.hidden = hidden;
            }
        });
        for (axis, label) in [(0usize, "Move X"), (1, "Move Y"), (2, "Move Z")] {
            let response =
                theme::slider_f32(ui, &mut entry.offset[axis], -3.0..=3.0, label, " m", 2);
            if response.drag_started() {
                snapshot_now = true;
                dragging_now = true;
            }
            if response.dragged() {
                dragging_now = true;
            }
            if response.changed() {
                changed = true;
                if !response.dragged() && !response.drag_started() {
                    snapshot_now = true;
                }
            }
        }
        let response = theme::slider_f32(ui, &mut entry.scale, 0.25..=3.0, "Scale", "×", 2);
        if response.drag_started() {
            snapshot_now = true;
            dragging_now = true;
        }
        if response.dragged() {
            dragging_now = true;
        }
        if response.changed() {
            changed = true;
            if !response.dragged() && !response.drag_started() {
                snapshot_now = true;
            }
        }
        if pick.target == OverrideTarget::LeafCluster {
            use crate::model::LeafShapeKind;
            let mut options: Vec<(usize, &str)> = vec![(0, "Species leaf")];
            for (index, kind) in LeafShapeKind::ALL.into_iter().enumerate() {
                options.push((index + 1, kind.label()));
            }
            let mut chosen = entry
                .leaf_shape
                .and_then(|kind| LeafShapeKind::ALL.iter().position(|k| *k == kind))
                .map_or(0, |index| index + 1);
            ui.horizontal(|ui| {
                ui.add_space(10.0);
                if crate::ui::kit::select(ui, &mut chosen, &options, 140.0, true, "Leaf mesh")
                    .changed()
                {
                    entry.leaf_shape = if chosen == 0 {
                        None
                    } else {
                        LeafShapeKind::ALL.get(chosen - 1).copied()
                    };
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            ui.add_space(10.0);
            if theme::button(ui, "Reset override", 104.0)
                .on_hover_text("Remove this branch or leaf override.")
                .clicked()
            {
                let _ = self.reset_selected_override();
            }
            if theme::button(ui, "Undo", 60.0).clicked() {
                self.undo();
            }
            if theme::button(ui, "Redo", 60.0).clicked() {
                self.redo();
            }
        });
        if changed && entry != before {
            // A slider drag is one undo step: the snapshot is taken when the
            // drag starts (or before a click or typed value).
            let take_snapshot = snapshot_now || (!self.branch_ui_dragging && !dragging_now);
            self.apply_branch_override(pick, entry, take_snapshot);
        } else if snapshot_now && !self.branch_ui_dragging {
            self.snapshot();
        }
        self.branch_ui_dragging = dragging_now;
        ui.add_space(4.0);
        ui.separator();
    }

    /// Draw the Species browser window: a searchable thumbnail grid grouped by
    /// family, plus a live preview of the selected species. A click applies
    /// that species to the plant and the panel.
    pub(crate) fn species_browser_window(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let theme = self.theme;
        theme::section_header(ui, "Species library");
        let total = library::all().len();
        ui.label(
            egui::RichText::new(format!(
                "{} plants across {} groups, each with its own habit, bark, leaf mesh, season response and parameters. Pick one to build it in the viewport.",
                total,
                SpeciesGroup::ALL.len()
            ))
            .font(theme::caption())
            .color(theme.palette.text_secondary),
        );
        ui.add_space(4.0);
        // Every family in the library, in library order, for the family filter.
        let families: Vec<String> = {
            let mut seen: Vec<String> = Vec::new();
            for entry in library::all() {
                let name = entry
                    .family
                    .split(" · ")
                    .next()
                    .unwrap_or(entry.family)
                    .to_owned();
                if !seen.contains(&name) {
                    seen.push(name);
                }
            }
            seen
        };
        let mut family_pick = self
            .species_family
            .as_deref()
            .and_then(|current| families.iter().position(|name| name == current))
            .map_or(0, |index| index + 1);
        ui.horizontal_wrapped(|ui| {
            theme::text_field(ui, &mut self.species_search, 190.0, "Search species");
            let mut options: Vec<(usize, &str)> = vec![(0, "All families")];
            for (index, family) in families.iter().enumerate() {
                options.push((index + 1, family.as_str()));
            }
            if crate::ui::kit::select(ui, &mut family_pick, &options, 160.0, true, "Family filter")
                .changed()
            {
                self.species_family = if family_pick == 0 {
                    None
                } else {
                    families.get(family_pick - 1).cloned()
                };
            }
            for group in std::iter::once(None).chain(SpeciesGroup::ALL.into_iter().map(Some)) {
                let label = group.map_or("All", |group| group.label());
                let selected = self.species_group == group;
                if theme::preset_button(ui, label, selected, 64.0).clicked() {
                    self.species_group = group;
                }
            }
        });
        ui.add_space(4.0);
        let query = self.species_search.trim().to_ascii_lowercase();
        let group_filter = self.species_group;
        let family_filter = self.species_family.clone();
        let shown: Vec<LibrarySpecies> = library::all()
            .into_iter()
            .filter(|entry| group_filter.is_none() || group_filter == Some(entry.group))
            .filter(|entry| {
                family_filter.as_deref().is_none_or(|family| {
                    entry.family == family || entry.family.starts_with(&format!("{family} · "))
                })
            })
            .filter(|entry| {
                query.is_empty()
                    || entry.name.to_ascii_lowercase().contains(&query)
                    || entry.family.to_ascii_lowercase().contains(&query)
                    || entry.summary.to_ascii_lowercase().contains(&query)
            })
            .collect();

        // Build the thumbnails once per session from the real generator and
        // software renderer, so every species shows its true shape and colour.
        if self.species_thumb_key.as_deref() != Some("library-v2")
            || self.species_thumbnails.len() < library::all().len()
        {
            let size = [176usize, 124usize];
            self.species_thumbnails.clear();
            for entry in library::all() {
                let species = entry.species();
                let params = species.individual_params(0);
                let mesh = generator::generate_level(&params, 0, 1.0);
                let image = crate::preview::render_tree_materials(
                    &mesh,
                    &species.materials,
                    size[0],
                    size[1],
                    mesh.bounds,
                );
                let color = egui::ColorImage::from_rgb(size, image.as_raw());
                let texture = ctx.load_texture(
                    format!("species_thumb_{}", entry.id),
                    color,
                    egui::TextureOptions::LINEAR,
                );
                self.species_thumbnails.push((entry.id.to_owned(), texture));
            }
            self.species_thumb_key = Some("library-v2".to_owned());
        }

        let mut clicked: Option<&'static str> = None;
        let mut hovered: Option<&'static str> = None;
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(500.0);
                ui.set_max_width(500.0);
                egui::ScrollArea::vertical()
                    .id_salt("species_browser_grid")
                    .max_height(500.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let card_w = 164.0;
                        let columns = 3usize;
                        for row in shown.chunks(columns) {
                            ui.horizontal(|ui| {
                                for entry in row {
                                    let selected =
                                        self.selected_library.as_deref() == Some(entry.id);
                                    ui.vertical(|ui| {
                                        ui.set_width(card_w);
                                        let (rect, _) = ui.allocate_exact_size(
                                            egui::vec2(card_w - 4.0, 104.0),
                                            egui::Sense::hover(),
                                        );
                                        ui.painter().rect_filled(
                                            rect,
                                            4.0,
                                            if selected {
                                                theme.palette.bg_raised
                                            } else {
                                                theme.palette.bg_sunken
                                            },
                                        );
                                        if let Some((_, texture)) = self
                                            .species_thumbnails
                                            .iter()
                                            .find(|(id, _)| id == entry.id)
                                        {
                                            ui.painter().image(
                                                texture.id(),
                                                rect.shrink(1.0),
                                                egui::Rect::from_min_max(
                                                    egui::pos2(0.0, 0.0),
                                                    egui::pos2(1.0, 1.0),
                                                ),
                                                theme::IMAGE_TINT,
                                            );
                                        }
                                        ui.painter().rect_stroke(
                                            rect,
                                            4.0,
                                            egui::Stroke::new(
                                                if selected { 2.0 } else { 1.0 },
                                                if selected {
                                                    theme.palette.accent_default
                                                } else {
                                                    theme.palette.border_strong
                                                },
                                            ),
                                            egui::StrokeKind::Inside,
                                        );
                                        let response = ui.interact(
                                            rect,
                                            ui.make_persistent_id(("species_card", entry.id)),
                                            egui::Sense::click(),
                                        );
                                        if response.clicked() {
                                            clicked = Some(entry.id);
                                        }
                                        if response.hovered() {
                                            hovered = Some(entry.id);
                                        }
                                        ui.label(
                                            egui::RichText::new(entry.name)
                                                .font(theme::body())
                                                .strong()
                                                .color(theme.palette.text_primary),
                                        );
                                        ui.label(
                                            egui::RichText::new(entry.group.label())
                                                .font(theme::caption())
                                                .color(theme.palette.text_secondary),
                                        );
                                    });
                                }
                            });
                            ui.add_space(4.0);
                        }
                        if shown.is_empty() {
                            ui.label(
                                egui::RichText::new("No species match this search.")
                                    .font(theme::caption())
                                    .color(theme.palette.text_secondary),
                            );
                        }
                    });
            });
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.set_width(330.0);
                ui.set_max_width(330.0);
                let preview_id = clicked
                    .or(hovered)
                    .map(str::to_owned)
                    .or_else(|| self.selected_library.clone())
                    .or_else(|| shown.first().map(|entry| entry.id.to_owned()));
                if let Some(id) = preview_id {
                    let key = format!("preview:{id}");
                    if self.species_preview_key.as_deref() != Some(key.as_str()) {
                        if let Some(entry) = library::find(&id) {
                            let species = entry.species();
                            let params = species.individual_params(0);
                            let mesh = generator::generate_level(&params, 0, 1.0);
                            let image = crate::preview::render_tree_materials(
                                &mesh,
                                &species.materials,
                                330,
                                250,
                                mesh.bounds,
                            );
                            let color = egui::ColorImage::from_rgb([330, 250], image.as_raw());
                            let texture = ctx.load_texture(
                                format!("species_preview_{}", entry.id),
                                color,
                                egui::TextureOptions::LINEAR,
                            );
                            self.species_preview = Some((id.clone(), texture));
                            self.species_preview_key = Some(key);
                        }
                    }
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(330.0, 250.0), egui::Sense::hover());
                    ui.painter().rect_filled(rect, 4.0, theme.palette.bg_sunken);
                    if let Some((current, texture)) = &self.species_preview
                        && current == &id
                    {
                        ui.painter().image(
                            texture.id(),
                            rect.shrink(1.0),
                            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                            theme::IMAGE_TINT,
                        );
                    }
                    ui.painter().rect_stroke(
                        rect,
                        4.0,
                        egui::Stroke::new(1.0, theme.palette.border_strong),
                        egui::StrokeKind::Inside,
                    );
                    if let Some(entry) = library::find(&id) {
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new(entry.name)
                                .font(theme::body())
                                .strong()
                                .color(theme.palette.text_primary),
                        );
                        ui.label(
                            egui::RichText::new(entry.family)
                                .font(theme::caption())
                                .color(theme.palette.text_secondary),
                        );
                        ui.add_space(2.0);
                        ui.label(
                            egui::RichText::new(entry.summary)
                                .font(theme::caption())
                                .color(theme.palette.text_primary),
                        );
                        ui.add_space(6.0);
                        let params_text = entry
                            .params
                            .iter()
                            .map(|param| param.label())
                            .collect::<Vec<_>>()
                            .join(", ");
                        ui.label(
                            egui::RichText::new(format!("Own panel: {params_text}"))
                                .font(theme::caption())
                                .color(theme.palette.text_secondary),
                        );
                        ui.add_space(6.0);
                        let applied = self.selected_library.as_deref() == Some(entry.id);
                        if theme::button(
                            ui,
                            if applied {
                                "Applied"
                            } else {
                                "Use this species"
                            },
                            180.0,
                        )
                        .clicked()
                        {
                            clicked = Some(entry.id);
                        }
                    }
                }
            });
        });
        if let Some(id) = clicked {
            self.apply_library_species(id);
        }
    }

    /// Draw the selected library species' own parameter panel. Every control
    /// edits the live generator and rebuilds the plant.
    pub(crate) fn species_panel(&mut self, ui: &mut egui::Ui) {
        let Some(id) = self.selected_library.clone() else {
            return;
        };
        let Some(entry) = library::find(&id) else {
            return;
        };
        let theme = self.theme;
        theme::section_header(ui, &format!("{} parameters", entry.name));
        ui.label(
            egui::RichText::new(entry.family)
                .font(theme::caption())
                .color(theme.palette.text_secondary),
        );
        ui.add_space(2.0);
        let form = self.params.form;
        let mut changed = false;
        for param in entry.params {
            let (min, max) = param.range(form);
            let mut value = param.get(&self.params);
            let before = value;
            if matches!(param, SpeciesParam::StemCount | SpeciesParam::BranchCount) {
                ui.horizontal(|ui| {
                    ui.add_space(10.0);
                    ui.label(
                        egui::RichText::new(param.label())
                            .font(theme::caption())
                            .color(theme.palette.text_secondary),
                    );
                    let mut number = value.round();
                    if ui
                        .add(crate::ui::kit::Number::new(&mut number).speed(1.0))
                        .changed()
                    {
                        value = number.clamp(min, max);
                    }
                });
            } else {
                theme::slider_f32(
                    ui,
                    &mut value,
                    min..=max,
                    param.label(),
                    param.unit(),
                    param.decimals(),
                );
            }
            if (value - before).abs() > 1e-6 {
                param.set(&mut self.params, value);
                changed = true;
            }
        }
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            if theme::button(ui, "Open Species browser…", 170.0).clicked() {
                self.species_browser_window = true;
            }
            let applied = self.selected_library.as_deref() == Some(entry.id);
            if applied && theme::button(ui, "Reset species", 110.0).clicked() {
                self.apply_library_species(entry.id);
            }
        });
        if changed {
            self.selected_preset = None;
            self.selected_species = None;
            self.params_changed();
            self.rebuild_if_changed();
        }
        ui.add_space(4.0);
        ui.separator();
    }

    fn apply_preset(&mut self, preset: &Preset) {
        preset.apply(&mut self.params, &mut self.materials);
        self.branch_pick = None;
        self.branch_ui_dragging = false;
        self.stage = GrowthStage::Mature;
        self.stage_blend = 0.0;
        self.stage_spread = 0.0;
        self.age = None;
        self.lifespan = crate::tree::growth::clamp_lifespan(preset.lifespan);
        self.growth_rate = crate::tree::growth::clamp_growth_rate(preset.growth_rate);
        self.forest.stage = self.stage;
        self.forest.stage_blend = self.stage_blend;
        self.forest.stage_spread = self.stage_spread;
        self.forest.age = None;
        self.forest.age_spread = None;
        self.forest.lifespan = self.lifespan;
        self.forest.growth_rate = self.growth_rate;
        self.season_density = self.params.leaf_density;
        self.season_blend = 1.0;
        self.season_blend_seconds = crate::tree::season::default_blend_seconds();
        self.season_blend_from = self.season.previous();
        self.season_animating = false;
        self.season_blend_lods = None;
        self.season_base_leaf = self.materials.leaf_color;
        self.season_base_bark = self.materials.bark_color;
        self.materials.snow = 0.0;
        self.apply_season_layer();
        self.adopt_leaf_colour();
        // The graph follows the preset, so its tiles carry the preset values.
        self.graph_doc = GraphDoc::from_params(&self.params);
        self.graph_edit = GraphEdit::default();
        self.undo.clear();
        self.redo.clear();
        self.selected_preset = Some(preset.id.to_owned());
        self.selected_species = None;
        self.loaded_setup = None;
        self.selected_setup = None;
        // Every preset carries the zones a tree needs: the trunk, a zone per
        // branch level and the leaves. A zone keeps the preset's numbers.
        self.params.seed_zones();
        self.selected_zone = 0;
        self.growth = 1.0;
        let mut variation = Variation::small();
        variation.seed = self.params.seed;
        self.variation = variation;
        self.seed_mode = SeedMode::Fixed;
        self.variation_index = 0;
        self.variation_row = false;
        self.selected_library = None;
        self.variation_preset = None;
        self.sculpt_cursor = None;
        self.sculpt_last_point = None;
        self.sculpt_base_lods = None;
        self.built_params = None;
        self.built_variation = None;
        self.built_growth = None;
        self.rebuild_if_changed();
        self.camera.frame(self.params.trunk_height);
        self.status.ok(format!("Loaded preset “{}”.", preset.name));
    }

    /// A species file for the plant on screen, used when a preset saves the
    /// current plant or an entry with no file path.
    pub fn current_species_file(&self, name: &str) -> SpeciesFile {
        let base_params = self.season_base_params();
        let base_materials = self.season_base_materials();
        SpeciesFile::from_plant_with_variation(
            name,
            &base_params,
            &base_materials,
            self.seed_mode,
            self.variation,
        )
        .with_season(self.season, self.season_amount)
        .with_stage(self.stage, self.stage_blend)
        .with_lifespan(self.lifespan)
        .with_growth_rate(self.growth_rate)
        .with_age_state(self.age)
    }

    /// Save the current plant, forest or whole project under a name. On the
    /// desktop this writes a file in `grove_presets`; in the browser it adds
    /// the preset to the list and downloads the file.
    pub fn save_setup(&mut self, kind: PresetKind, name: &str) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("Type a name for the preset first.".to_owned());
        }
        let preset = match kind {
            PresetKind::Plant => {
                let species = self.current_species_file(name);
                SetupPreset::from_species(name, species)
            }
            PresetKind::Forest => {
                let current = self.current_species_file("Current tree");
                let mut forest = self.forest.clone();
                forest.season = self.season;
                forest.season_amount = self.season_amount;
                forest.stage = self.stage;
                forest.stage_blend = self.stage_blend;
                forest.stage_spread = self.stage_spread;
                forest.age = self.age;
                forest.lifespan = self.lifespan;
                forest.growth_rate = self.growth_rate;
                SetupPreset::from_forest(name, &forest, &current)
            }
            PresetKind::Project => {
                let scene = self.scene_document();
                SetupPreset::from_project(name, &scene, &self.camera)
            }
        };
        self.store_setup(preset)?;
        self.status.ok(format!(
            "Saved {} preset “{name}”.",
            kind.label().to_lowercase()
        ));
        Ok(())
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn store_setup(&mut self, preset: SetupPreset) -> Result<(), String> {
        reuse::save_setup_file(Path::new(reuse::PRESET_DIR), &preset)?;
        self.refresh_library();
        Ok(())
    }

    #[cfg(target_arch = "wasm32")]
    fn store_setup(&mut self, preset: SetupPreset) -> Result<(), String> {
        let file = format!("{}.preset.json", reuse::slug(&preset.name));
        let json = preset.to_json()?;
        crate::web::download(&file, "application/json", json.as_bytes())?;
        if let Some(existing) = self
            .library_saved
            .iter_mut()
            .find(|entry| entry.preset.name.eq_ignore_ascii_case(&preset.name))
        {
            existing.preset = preset;
            existing.path = PathBuf::from(file);
        } else {
            self.library_saved.push(SavedSetup {
                path: PathBuf::from(file),
                preset,
            });
        }
        self.library_saved
            .sort_by_cached_key(|entry| entry.preset.name.to_lowercase());
        Ok(())
    }

    /// Read the saved presets folder again.
    pub fn refresh_library(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.library_saved = reuse::saved_setups(Path::new(reuse::PRESET_DIR));
        }
    }

    /// Load a reusable preset into the app. Plant, forest and project presets
    /// all go through a scene, so materials, leaf settings, seeds, species and
    /// camera come back exactly.
    pub fn load_setup(&mut self, preset: &SetupPreset) -> Result<(), String> {
        let scene = preset.to_scene()?;
        let text = scene.to_json()?;
        let label = preset.name.clone();
        self.open_scene_text(&label, &text)?;
        self.library_open = true;
        if scene.mode.is_forest() {
            let area = scene.forest.width.max(scene.forest.depth).max(2.0);
            self.camera.target = glam::Vec3::new(
                0.0,
                scene.params.trunk_height * 0.4,
                scene.forest.hill_height * 0.25,
            );
            self.camera.distance = (area * 0.8).max(8.0);
            self.layout.generation_height = self.layout.generation_height.max(620.0);
        }
        if let Some(camera) = preset.camera() {
            self.camera = camera;
        }
        self.built_forest_eye = [0.0; 3];
        self.branch_pick = None;
        self.branch_ui_dragging = false;
        self.loaded_setup = Some(preset.clone());
        self.selected_setup = Some(preset.name.clone());
        self.selected_preset = None;
        self.rebuild_if_changed();
        self.status.ok(format!(
            "Loaded {} preset “{label}”.",
            preset.kind.label().to_lowercase()
        ));
        Ok(())
    }

    /// Read a preset file from disk and load it. Old species files and old
    /// plant presets load too.
    pub fn open_setup_from(&mut self, path: &Path) -> Result<(), String> {
        let preset = reuse::load_setup_file(path)?;
        self.load_setup(&preset)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn load_setup_dialog(&mut self) {
        let mut dialog = rfd::FileDialog::new()
            .add_filter("Grove preset", &["json"])
            .set_file_name("my_preset.preset.json");
        let directory = PathBuf::from(reuse::PRESET_DIR);
        if directory.is_dir() {
            dialog = dialog.set_directory(directory);
        }
        let Some(path) = dialog.pick_file() else {
            return;
        };
        if let Err(error) = self.open_setup_from(&path) {
            self.status.error(error);
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub(crate) fn load_setup_dialog(&mut self) {
        crate::web::pick_scene_file();
        self.status
            .ok("Choose a preset or scene file in the browser picker.");
    }

    /// Rename one saved preset and update its file.
    pub fn rename_saved_setup(&mut self, index: usize, new_name: &str) -> Result<(), String> {
        let new_name = new_name.trim();
        if new_name.is_empty() {
            return Err("Type a new name first.".to_owned());
        }
        let Some(entry) = self.library_saved.get(index).cloned() else {
            return Err("That saved preset is no longer in the list.".to_owned());
        };
        #[cfg(not(target_arch = "wasm32"))]
        let path = reuse::rename_setup_file(&entry.path, &entry.preset, new_name)?;
        #[cfg(target_arch = "wasm32")]
        let path = PathBuf::from(format!("{}.preset.json", reuse::slug(new_name)));
        let mut preset = entry.preset.clone();
        preset.name = new_name.to_owned();
        if self.loaded_setup.as_ref().map(|p| p.name.as_str()) == Some(entry.preset.name.as_str()) {
            self.loaded_setup = Some(preset.clone());
            self.selected_setup = Some(preset.name.clone());
        }
        if let Some(slot) = self.library_saved.get_mut(index) {
            slot.path = path;
            slot.preset = preset;
        }
        self.library_saved
            .sort_by_cached_key(|item| item.preset.name.to_lowercase());
        self.refresh_library();
        self.status.ok(format!("Renamed preset to “{new_name}”."));
        Ok(())
    }

    /// Delete one saved preset.
    pub fn delete_saved_setup(&mut self, index: usize) -> Result<(), String> {
        let Some(entry) = self.library_saved.get(index).cloned() else {
            return Ok(());
        };
        #[cfg(not(target_arch = "wasm32"))]
        reuse::delete_setup_file(&entry.path)?;
        self.library_saved.remove(index);
        if matches!(&self.library_rename, Some((row, _)) if *row == index) {
            self.library_rename = None;
        }
        if self.loaded_setup.as_ref().map(|p| p.name.as_str()) == Some(entry.preset.name.as_str()) {
            self.loaded_setup = None;
            self.selected_setup = None;
        }
        self.refresh_library();
        self.status
            .ok(format!("Deleted preset “{}”.", entry.preset.name));
        Ok(())
    }

    /// The compact preset library shown in the Generation panel: built-in
    /// examples first, saved presets below. Save, load, rename and delete all
    /// work here; nothing opens over the Materials panel.
    pub(crate) fn preset_library_section(&mut self, ui: &mut egui::Ui) {
        if !self.library_open {
            return;
        }
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Preset library")
                    .font(theme::title())
                    .strong()
                    .color(self.theme.palette.text_primary),
            );
            if ui
                .small_button("Hide")
                .on_hover_text("Show or hide the preset library list.")
                .clicked()
            {
                self.library_open = false;
            }
        });
        ui.label(
            egui::RichText::new("Built-in")
                .font(theme::micro())
                .color(self.theme.palette.text_secondary),
        );
        let mut load: Option<SetupPreset> = None;
        for preset in reuse::builtin_setups() {
            let selected = self.selected_setup.as_deref() == Some(preset.name.as_str());
            let kind = preset.kind.label();
            let summary = preset.summary();
            ui.horizontal(|ui| {
                let width = (ui.available_width() - 46.0).max(80.0);
                if theme::preset_button(ui, &preset.name, selected, width)
                    .on_hover_text(format!("{kind} · {summary}"))
                    .clicked()
                {
                    load = Some(preset.clone());
                }
                ui.label(
                    egui::RichText::new(kind)
                        .font(theme::micro())
                        .color(self.theme.palette.text_secondary),
                );
            });
        }
        ui.add_space(2.0);
        ui.label(
            egui::RichText::new("Saved")
                .font(theme::micro())
                .color(self.theme.palette.text_secondary),
        );
        if self.library_saved.is_empty() {
            ui.label(
                egui::RichText::new("No saved presets yet.")
                    .font(theme::micro())
                    .color(self.theme.palette.text_secondary),
            );
        }
        let mut rename_action: Option<(usize, String)> = None;
        let mut delete_action: Option<usize> = None;
        let mut cancel_rename = false;
        let count = self.library_saved.len();
        for index in 0..count {
            let preset = self.library_saved[index].preset.clone();
            if let Some((row, text)) = &mut self.library_rename
                && *row == index
            {
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(text)
                            .desired_width((ui.available_width() - 86.0).max(60.0)),
                    );
                    if ui.small_button("Save").clicked() {
                        rename_action = Some((index, text.clone()));
                    }
                    if ui.small_button("Cancel").clicked() {
                        cancel_rename = true;
                    }
                });
                continue;
            }
            let selected = self.selected_setup.as_deref() == Some(preset.name.as_str());
            let summary = preset.summary();
            ui.horizontal(|ui| {
                let width = (ui.available_width() - 72.0).max(70.0);
                if theme::preset_button(ui, &preset.name, selected, width)
                    .on_hover_text(format!("{} · {summary}", preset.kind.label()))
                    .clicked()
                {
                    load = Some(preset.clone());
                }
                if ui
                    .small_button("Ren")
                    .on_hover_text("Rename this saved preset.")
                    .clicked()
                {
                    self.library_rename = Some((index, preset.name.clone()));
                }
                if ui
                    .small_button("×")
                    .on_hover_text("Delete this saved preset.")
                    .clicked()
                {
                    delete_action = Some(index);
                }
            });
        }
        if cancel_rename {
            self.library_rename = None;
        }
        if let Some((index, text)) = rename_action {
            self.library_rename = None;
            if let Err(error) = self.rename_saved_setup(index, &text) {
                self.status.error(error);
            }
        }
        if let Some(index) = delete_action
            && let Err(error) = self.delete_saved_setup(index)
        {
            self.status.error(error);
        }
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.library_name)
                    .hint_text("Preset name")
                    .desired_width((ui.available_width() - 8.0).max(80.0)),
            );
        });
        let mut save_kind: Option<PresetKind> = None;
        ui.horizontal(|ui| {
            let spacing = ui.spacing().item_spacing.x;
            let width = ((ui.available_width() - spacing * 2.0) / 3.0).max(52.0);
            for kind in [PresetKind::Plant, PresetKind::Forest, PresetKind::Project] {
                let label = match kind {
                    PresetKind::Plant => "Save plant",
                    PresetKind::Forest => "Save forest",
                    PresetKind::Project => "Save project",
                };
                if theme::button(ui, label, width)
                    .on_hover_text(format!(
                        "Save the current setup as a {} preset.",
                        kind.label().to_lowercase()
                    ))
                    .clicked()
                {
                    save_kind = Some(kind);
                }
            }
        });
        if let Some(kind) = save_kind {
            let name = self.library_name.clone();
            if let Err(error) = self.save_setup(kind, &name) {
                self.status.error(error);
            }
        }
        if ui
            .button("Load preset file…")
            .on_hover_text("Open a .preset.json file. Old species files also load.")
            .clicked()
        {
            self.load_setup_dialog();
        }
        if let Some(preset) = load {
            if let Err(error) = self.load_setup(&preset) {
                self.status.error(error);
            }
        }
    }

    /// Show two saved presets in the library. The offscreen screenshots use
    /// this so the Saved group is full without touching a real preset folder.
    pub fn set_demo_library(&mut self) {
        let builtins = reuse::builtin_setups();
        let mut saved = Vec::new();
        if let Some(preset) = builtins.first() {
            let mut plant = preset.clone();
            plant.name = "My meadow oak".to_owned();
            saved.push(SavedSetup {
                path: PathBuf::from("grove_presets/my_meadow_oak.preset.json"),
                preset: plant,
            });
        }
        if let Some(preset) = builtins.get(1) {
            let mut forest = preset.clone();
            forest.name = "North grove".to_owned();
            saved.push(SavedSetup {
                path: PathBuf::from("grove_presets/north_grove.preset.json"),
                preset: forest,
            });
        }
        if let Some(preset) = builtins.get(2) {
            let mut project = preset.clone();
            project.name = "Three-species woodland".to_owned();
            saved.push(SavedSetup {
                path: PathBuf::from("grove_presets/three_species_woodland.preset.json"),
                preset: project,
            });
        }
        self.library_saved = saved;
    }

    /// The species list: the eight built-in presets and the saved species in
    /// one compact grid. A click rebuilds the whole plant, in single tree or
    /// Forest mode.
    pub(crate) fn species_section(&mut self, ui: &mut egui::Ui) {
        struct Choice {
            label: String,
            hover: String,
            builtin: Option<String>,
            species_path: Option<PathBuf>,
            selected: bool,
        }
        theme::section_header(ui, "Species");
        ui.label(
            egui::RichText::new("Built-in presets and saved species build the whole plant.")
                .font(theme::caption())
                .color(self.theme.palette.text_secondary),
        );
        ui.add_space(4.0);
        let mut choices: Vec<Choice> = presets::builtin_presets()
            .into_iter()
            .map(|preset| Choice {
                label: preset.name.to_owned(),
                hover: format!("Built-in preset: {}", preset.summary),
                selected: self.selected_preset.as_deref() == Some(preset.id),
                builtin: Some(preset.id.to_owned()),
                species_path: None,
            })
            .collect();
        for entry in &self.user_species {
            choices.push(Choice {
                label: entry.name.clone(),
                hover: format!("Saved species: {}\n{}", entry.path.display(), entry.summary),
                selected: self.selected_species.as_deref()
                    == Some(entry.path.display().to_string().as_str()),
                builtin: None,
                species_path: Some(entry.path.clone()),
            });
        }
        let mut clicked_builtin: Option<String> = None;
        let mut clicked_species: Option<PathBuf> = None;
        for row in choices.chunks(2) {
            ui.horizontal(|ui| {
                let spacing = ui.spacing().item_spacing.x;
                let width = ((ui.available_width() - spacing) * 0.5).max(70.0);
                for choice in row {
                    if theme::preset_button(ui, &choice.label, choice.selected, width)
                        .on_hover_text(&choice.hover)
                        .clicked()
                    {
                        clicked_builtin = choice.builtin.clone();
                        clicked_species = choice.species_path.clone();
                    }
                }
            });
        }
        if let Some(id) = clicked_builtin
            && let Some(preset) = presets::find_builtin(&id)
        {
            self.apply_preset(&preset);
        } else if let Some(path) = clicked_species {
            if let Err(error) = self.open_species_from(&path) {
                self.status.error(error);
            }
        }
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            let spacing = ui.spacing().item_spacing.x;
            let width = ((ui.available_width() - spacing * 2.0) / 3.0).max(60.0);
            if theme::button(ui, "Save species…", width).clicked() {
                self.save_species_dialog();
            }
            if theme::button(ui, "Load species…", width).clicked() {
                self.open_species_dialog();
            }
            if theme::button(ui, "Refresh", width).clicked() {
                self.refresh_user_species();
            }
        });
        ui.label(
            egui::RichText::new(format!(
                "{} saved · {}/ and {}/",
                self.user_species.len(),
                species::SPECIES_DIR,
                species::EXAMPLES_DIR
            ))
            .font(theme::caption())
            .color(self.theme.palette.text_secondary),
        );
        ui.separator();
    }

    /// Variation controls: the seed mode, the whole-plant seed, the individual
    /// stepper and one range slider per shape setting. A change rebuilds the
    /// plant in the same frame.
    pub(crate) fn variation_section(&mut self, ui: &mut egui::Ui, heading: bool) {
        let theme = self.theme;
        let mut changed = false;
        if heading {
            theme::section_header(ui, "Variation");
        }
        ui.label(
            egui::RichText::new(
                "One species makes many plants. Ranges are how far each plant may differ; missing ranges mean no variation.",
            )
            .font(theme::caption())
            .color(theme.palette.text_secondary),
        );
        ui.add_space(3.0);
        ui.horizontal(|ui| {
            let spacing = ui.spacing().item_spacing.x;
            let width = ((ui.available_width() - spacing) * 0.5).max(70.0);
            for mode in SeedMode::ALL {
                if theme::preset_button(ui, mode.label(), self.seed_mode == mode, width)
                    .on_hover_text(match mode {
                        SeedMode::Fixed => "Every plant uses the same stored seed.",
                        SeedMode::Random => {
                            "Each plant gets its own seed from the base seed, the variation seed and the individual index."
                        }
                    })
                    .clicked()
                    && self.seed_mode != mode
                {
                    self.seed_mode = mode;
                    changed = true;
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Variation seed")
                    .font(theme::body())
                    .color(theme.palette.text_primary),
            );
            let mut seed = self.variation.seed;
            if ui
                .add(crate::ui::kit::Number::new(&mut seed).speed(1.0))
                .changed()
            {
                self.variation.seed = seed;
                changed = true;
            }
            if theme::button(ui, "Reseed", 58.0)
                .on_hover_text("Pick a new whole-plant variation seed")
                .clicked()
            {
                self.variation.seed = mix_variation_seed(self.variation.seed, self.variation_index);
                changed = true;
            }
        });
        ui.horizontal(|ui| {
            let spacing = ui.spacing().item_spacing.x;
            let width = ((ui.available_width() - spacing) / 3.0).max(64.0);
            if theme::button(ui, "Previous", width).clicked() {
                self.variation_index = self.variation_index.saturating_sub(1);
                changed = true;
            }
            if theme::button(ui, "Next", width).clicked() {
                self.variation_index = self.variation_index.saturating_add(1);
                changed = true;
            }
            if theme::preset_button(ui, "Row of 4", self.variation_row, width)
                .on_hover_text("Show four individuals side by side")
                .clicked()
            {
                self.variation_row = !self.variation_row;
                changed = true;
            }
        });
        let individual = self.variation_index;
        let effective_seed = self
            .variation
            .apply_individual(&self.params, self.seed_mode, individual)
            .seed;
        let readout = if self.variation_row {
            format!(
                "Row of 4 individuals · starts at {individual} · {}
Variation seed {} · base seed {} · shape seed {}",
                self.seed_mode.label(),
                self.variation.seed,
                self.params.seed,
                effective_seed
            )
        } else {
            format!(
                "Individual {individual} · {}
Variation seed {} · base seed {} · shape seed {}",
                self.seed_mode.label(),
                self.variation.seed,
                self.params.seed,
                effective_seed
            )
        };
        ui.label(
            egui::RichText::new(readout)
                .font(theme::caption())
                .strong()
                .color(theme.palette.text_primary),
        );
        ui.add_space(2.0);
        let mut v = self.variation.clamped();
        theme::slider_f32(ui, &mut v.amount, 0.0..=2.0, "Variation amount", "×", 2);
        ui.label(
            egui::RichText::new("Amount scales every range at once: 0 is one shape, 1 is the full range, 2 doubles it.")
                .font(theme::caption())
                .color(theme.palette.text_secondary),
        );
        theme::slider_f32(ui, &mut v.trunk_height, 0.0..=0.5, "Height range", "", 2);
        theme::slider_f32(ui, &mut v.trunk_radius, 0.0..=0.5, "Radius range", "", 2);
        theme::slider_f32(ui, &mut v.crown_spread, 0.0..=0.5, "Crown spread", "", 2);
        if matches!(
            self.params.form,
            crate::model::PlantForm::Tree | crate::model::PlantForm::Shrub
        ) {
            theme::slider_f32(ui, &mut v.branch_angle, 0.0..=0.5, "Branch angle", "", 2);
            theme::slider_f32(ui, &mut v.branch_count, 0.0..=0.5, "Branch count", "", 2);
        }
        theme::slider_f32(ui, &mut v.foliage_size, 0.0..=0.5, "Foliage size", "", 2);
        theme::slider_f32(ui, &mut v.leaf_color, 0.0..=0.5, "Leaf colour", "", 2);
        theme::slider_f32(ui, &mut v.lean, 0.0..=0.5, "Lean range", "", 2);
        theme::slider_f32(ui, &mut v.twist, 0.0..=0.5, "Twist range", "", 2);
        theme::slider_f32(ui, &mut v.mutation, 0.0..=0.5, "Mutation", "", 2);
        ui.label(
            egui::RichText::new("Mutation adds a rare extra jump on top of the ranges, seeded from the variation seed, so it repeats exactly.")
                .font(theme::caption())
                .color(theme.palette.text_secondary),
        );
        if v != self.variation {
            self.variation = v;
            changed = true;
        }
        if changed {
            self.built_params = None;
            self.built_variation = None;
            self.rebuild_if_changed();
        }

        // Named variation presets: save, load, edit (Update) and delete.
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new("Named variation presets")
                .font(theme::caption())
                .strong()
                .color(theme.palette.text_primary),
        );
        let mut save_clicked = false;
        let mut refresh_clicked = false;
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            theme::text_field(ui, &mut self.variation_preset_name, 150.0, "Preset name");
            if theme::button(ui, "Save preset", 82.0)
                .on_hover_text("Save the variation controls above as a named preset.")
                .clicked()
            {
                save_clicked = true;
            }
            if theme::button(ui, "Refresh", 56.0)
                .on_hover_text("Read the preset folder and the shipped examples again.")
                .clicked()
            {
                refresh_clicked = true;
            }
        });
        let mut load_name: Option<String> = None;
        let mut update_name: Option<String> = None;
        let mut delete_name: Option<String> = None;
        if self.variation_presets.is_empty() {
            ui.label(
                egui::RichText::new("No presets yet. Set the ranges, type a name and save one.")
                    .font(theme::caption())
                    .color(theme.palette.text_secondary),
            );
        }
        let presets = self.variation_presets.clone();
        for saved in &presets {
            let name = saved.preset.name.clone();
            let selected = self.variation_preset.as_deref() == Some(name.as_str());
            ui.horizontal(|ui| {
                ui.add_space(10.0);
                let hover = format!(
                    "Seed {} · amount {:.2} · height {:.2} · crown {:.2} · leaf colour {:.2} · mutation {:.2}",
                    saved.preset.variation.seed,
                    saved.preset.variation.amount,
                    saved.preset.variation.trunk_height,
                    saved.preset.variation.crown_spread,
                    saved.preset.variation.leaf_color,
                    saved.preset.variation.mutation
                );
                if theme::preset_button(ui, &name, selected, 138.0)
                    .on_hover_text(hover)
                    .clicked()
                {
                    load_name = Some(name.clone());
                }
                if selected && theme::button(ui, "Update", 56.0)
                    .on_hover_text("Overwrite this preset with the variation controls above.")
                    .clicked()
                {
                    update_name = Some(name.clone());
                }
                if selected && theme::button(ui, "Delete", 54.0).clicked() {
                    delete_name = Some(name.clone());
                }
            });
        }
        if refresh_clicked {
            self.refresh_variation_presets();
            self.variation_status = "Read the variation presets again.".to_owned();
        }
        if save_clicked {
            let name = self.variation_preset_name.trim().to_owned();
            if name.is_empty() {
                self.variation_status = "Type a preset name first.".to_owned();
            } else if let Err(error) = self.save_variation_preset(&name) {
                self.variation_status = format!("Cannot save the preset: {error}");
            }
        }
        if let Some(name) = update_name {
            if let Err(error) = self.save_variation_preset(&name) {
                self.variation_status = format!("Cannot update the preset: {error}");
            } else {
                self.variation_status = format!("Updated variation preset “{name}”.");
            }
        }
        if let Some(name) = load_name {
            self.load_variation_preset(&name);
        }
        if let Some(name) = delete_name {
            if let Err(error) = self.delete_variation_preset(&name) {
                self.variation_status = format!("Cannot delete the preset: {error}");
            }
        }
        if !self.variation_status.is_empty() {
            ui.label(
                egui::RichText::new(&self.variation_status)
                    .font(theme::caption())
                    .color(theme.palette.text_secondary),
            );
        }
        ui.separator();
    }

    pub(crate) fn texture_row(&mut self, ui: &mut egui::Ui, label: &str, slot: MaterialSlot) {
        let mut path = self.texture_path(slot).to_owned();
        let mut load = false;
        let mut clear = false;
        let theme = self.theme;
        ui.label(
            egui::RichText::new(label)
                .font(theme::caption())
                .color(theme.palette.text_secondary),
        );
        ui.horizontal(|ui| {
            theme::text_field(ui, &mut path, 112.0, "none");
            #[cfg(not(target_arch = "wasm32"))]
            if theme::button(ui, "…", 32.0)
                .on_hover_text("Choose an image")
                .clicked()
                && let Some(chosen) = dialog_open(&path, "Image", &["png", "jpg", "jpeg"])
            {
                path = chosen.display().to_string();
                load = true;
            }
            #[cfg(target_arch = "wasm32")]
            if theme::button(ui, "…", 32.0)
                .on_hover_text("Choose an image from your computer")
                .clicked()
            {
                self.pending_texture_slot = Some(slot);
                crate::web::pick_texture_file();
            }
            if theme::button(ui, "Load", 56.0).clicked() {
                load = true;
            }
            if theme::button(ui, "Clear", 56.0).clicked() {
                clear = true;
            }
        });
        if clear {
            path.clear();
            load = true;
        }
        *self.texture_path_mut(slot) = path;
        if load {
            self.load_texture(slot);
            if self.billboard_enabled {
                self.built_billboard = None;
            }
        }
        ui.add_space(2.0);
    }

    fn texture_path(&self, slot: MaterialSlot) -> &str {
        match slot {
            MaterialSlot::Bark => &self.materials.bark_texture,
            MaterialSlot::Leaves => &self.materials.leaf_texture,
        }
    }

    fn texture_path_mut(&mut self, slot: MaterialSlot) -> &mut String {
        match slot {
            MaterialSlot::Bark => &mut self.materials.bark_texture,
            MaterialSlot::Leaves => &mut self.materials.leaf_texture,
        }
    }

    fn load_texture(&mut self, slot: MaterialSlot) {
        let path = self.texture_path(slot).to_owned();
        match self.viewport.load_texture(&self.render_state, slot, &path) {
            Ok(()) => {
                let name = match slot {
                    MaterialSlot::Bark => "bark",
                    MaterialSlot::Leaves => "leaf",
                };
                if path.is_empty() {
                    self.status.ok(format!("{name} texture cleared."));
                } else {
                    self.status.ok(format!("{name} texture loaded."));
                }
            }
            Err(error) => self.status.error(error),
        }
    }

    fn save_scene(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let path = self.export_path("json");
            match self.save_scene_to(&path) {
                Ok(()) => self.status.ok(format!("Saved {}", path.display())),
                Err(error) => self.status.error(error),
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let scene = self.scene_document();
            match scene.to_json().and_then(|json| {
                crate::web::download("grove_tree.json", "application/json", json.as_bytes())
                    .map(|()| json.len())
            }) {
                Ok(_) => {
                    let line = "Saved scene: downloaded grove_tree.json.".to_owned();
                    self.status.ok(line.clone());
                    self.log(LogLevel::Info, line);
                }
                Err(error) => self.status.error(error),
            }
        }
    }

    fn open_scene(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let path = self.export_path("json");
            match self.open_scene_from(&path) {
                Ok(()) => self.status.ok(format!("Opened {}", path.display())),
                Err(error) => self.status.error(error),
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            crate::web::pick_scene_file();
            self.status.ok("Choose a scene file in the browser picker.");
        }
    }

    /// Write the scene to `path`. The file dialog is the caller's problem, so
    /// this works with no window.
    pub fn save_scene_to(&mut self, path: &Path) -> Result<(), String> {
        let scene = self.scene_document();
        scene::save_scene(path, &scene)
    }

    /// Build the scene file that Save scene writes.
    fn scene_document(&mut self) -> SceneFile {
        self.sync_season_base();
        let base_materials = self.season_base_materials();
        let base_params = self.season_base_params();
        let mut scene = SceneFile::new(
            base_params,
            base_materials.clone(),
            self.wind.clone(),
            self.lod_count,
            self.growth,
        );
        scene.graph = Some(self.graph_doc.clone());
        scene.season = self.season;
        scene.season_amount = self.season_amount;
        scene.season_blend = if self.scene_mode.is_forest() {
            1.0
        } else {
            self.season_blend
        };
        scene.season_blend_seconds = self.season_blend_seconds;
        scene.stage = self.stage;
        scene.stage_blend = self.stage_blend;
        scene.stage_spread = self.stage_spread;
        scene.age = self.age;
        scene.lifespan = self.lifespan;
        scene.growth_rate = self.growth_rate;
        scene.ao = self.show.ao;
        scene.mode = self.scene_mode;
        scene.species_id = self.selected_library.clone();
        scene.species_name = self.current_species_label();
        if scene.species_name == "Custom" {
            scene.species_name.clear();
        }
        let mut forest = self.forest.clone();
        forest.season = self.season;
        forest.season_amount = self.season_amount;
        forest.stage = self.stage;
        forest.stage_blend = self.stage_blend;
        forest.stage_spread = self.stage_spread;
        forest.age = self.age;
        forest.lifespan = self.lifespan;
        forest.growth_rate = self.growth_rate;
        scene.forest = forest;
        scene.variation = self.variation.clamped();
        scene.variation_preset = self.variation_preset.clone();
        scene.seed_mode = self.seed_mode;
        scene.variation_index = self.variation_index;
        scene.ground_props = self.ground_props.clamped();
        scene.look = self.look.clamped();
        self.studio.store_active(&base_materials);
        scene.studio = self.studio.clone();
        scene
    }

    /// The built ground prop meshes the viewport draws: grass tufts and rocks.
    pub fn ground_props_mesh(&self) -> &crate::tree::props::GroundPropsMesh {
        &self.ground_props_mesh
    }

    /// Replace the ground props of the single-tree scene. The viewport, the
    /// scene file and the exports follow on the next frame or call.
    pub fn set_ground_props(&mut self, props: crate::tree::props::GroundProps) {
        let props = props.clamped();
        if self.ground_props == props {
            return;
        }
        self.ground_props = props;
        self.built_ground_props = None;
    }

    /// Rebuild and upload the ground props when the tree, its crown bounds,
    /// the mode or the prop settings changed. The build is cheap: a few
    /// thousand triangles, so this can run on every frame without a stall.
    pub(crate) fn refresh_ground_props(&mut self) {
        let props = self.ground_props.clamped();
        let visible = !self.scene_mode.is_forest() && props.on;
        let key = Some((
            props.clone(),
            self.params.clone(),
            self.still_tree.bounds,
            visible,
        ));
        if self.built_ground_props == key {
            return;
        }
        self.ground_props_mesh = if visible {
            crate::tree::props::build(&props, &self.params, self.still_tree.bounds)
        } else {
            crate::tree::props::GroundPropsMesh::default()
        };
        self.viewport
            .upload_props(&self.render_state, &self.ground_props_mesh);
        self.built_ground_props = key;
    }

    /// Read the scene at `path` and show it. The file dialog is the caller's
    /// problem, so this works with no window.
    pub fn open_scene_from(&mut self, path: &Path) -> Result<(), String> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
        self.open_scene_text(&path.display().to_string(), &text)
            .map_err(|e| format!("{}: {e}", path.display()))
    }

    /// Read a scene from JSON text and show it. The browser file picker uses
    /// this, and the desktop path reader goes through it too.
    pub fn open_scene_text(&mut self, _label: &str, text: &str) -> Result<(), String> {
        let mut scene = SceneFile::from_json(text)?;
        // An exported `forest.json` carries the forest and its paint strokes
        // but no tree parameters. Keep the current plant, materials and
        // studio so the painted forest opens on the species already loaded.
        let forest_export = serde_json::from_str::<serde_json::Value>(text)
            .ok()
            .is_some_and(|value| {
                value.get("trees").is_some()
                    && value.get("params").is_none()
                    && value.get("forest").is_some()
            });
        if forest_export {
            scene.params = self.params.clone();
            scene.materials = self.materials.clone();
            scene.wind = self.wind.clone();
            scene.lod_count = self.lod_count;
            scene.growth = self.growth;
            scene.studio = self.studio.clone();
            scene.variation = self.variation;
            scene.seed_mode = self.seed_mode;
            scene.variation_index = self.variation_index;
            scene.look = self.look.clone();
        }
        self.params = scene.params;
        self.look = scene.look.clamped();
        self.branch_pick = None;
        self.branch_ui_dragging = false;
        self.wind = scene.wind;
        self.lod_count = scene.lod_count;
        self.growth = scene.growth;
        self.show.ao = scene.ao;
        self.studio = scene.studio;
        self.ground_props = scene.ground_props;
        self.scene_mode = scene.mode;
        let (scene_season, scene_amount) = if scene.mode.is_forest() {
            (scene.forest.season, scene.forest.season_amount)
        } else {
            (scene.season, scene.season_amount)
        };
        let (scene_stage, scene_blend, scene_spread, scene_age, scene_lifespan, scene_rate) =
            if scene.mode.is_forest() {
                (
                    scene.forest.stage,
                    scene.forest.stage_blend,
                    scene.forest.stage_spread,
                    scene.forest.age,
                    scene.forest.lifespan,
                    scene.forest.growth_rate,
                )
            } else {
                (
                    scene.stage,
                    scene.stage_blend,
                    scene.stage_spread,
                    scene.age,
                    scene.lifespan,
                    scene.growth_rate,
                )
            };
        self.forest = scene.forest;
        self.season_density = self.params.leaf_density;
        self.season_blend = 1.0;
        self.season_blend_seconds = crate::tree::season::default_blend_seconds();
        self.season_blend_from = self.season.previous();
        self.season_animating = false;
        self.season_blend_lods = None;
        self.season = scene_season;
        self.season_amount = scene_amount;
        self.season_blend = if scene.mode.is_forest() || !scene.season_blend.is_finite() {
            1.0
        } else {
            scene.season_blend.clamp(0.0, 1.0)
        };
        self.season_blend_seconds = if scene.season_blend_seconds.is_finite() {
            scene.season_blend_seconds.clamp(0.0, 10.0)
        } else {
            crate::tree::season::default_blend_seconds()
        };
        self.season_blend_from = self.season.previous();
        self.season_animating = false;
        self.season_blend_lods = None;
        self.forest.season = self.season;
        self.forest.season_amount = self.season_amount;
        self.stage = scene_stage;
        self.stage_blend = scene_blend;
        self.stage_spread = scene_spread;
        self.age = scene_age;
        self.lifespan = scene_lifespan;
        self.growth_rate = scene_rate;
        self.forest.stage = self.stage;
        self.forest.stage_blend = self.stage_blend;
        self.forest.stage_spread = self.stage_spread;
        self.forest.age = self.age;
        self.forest.lifespan = self.lifespan;
        self.forest.growth_rate = self.growth_rate;
        self.materials = scene.materials;
        self.shader_selected = None;
        self.shader_selected_link = None;
        self.shader_status.clear();
        self.season_base_leaf = self.materials.leaf_color;
        self.season_base_bark = self.materials.bark_color;
        self.materials.snow = 0.0;
        self.apply_season_layer();
        self.variation = scene.variation;
        self.variation_preset = scene.variation_preset.clone();
        self.variation_preset_name = scene.variation_preset.clone().unwrap_or_default();
        self.seed_mode = scene.seed_mode;
        self.variation_index = scene.variation_index;
        self.variation_row = false;
        self.selected_library = None;
        self.sculpt_cursor = None;
        self.sculpt_last_point = None;
        self.sculpt_base_lods = None;
        self.forest_scene = None;
        self.built_forest = None;
        self.built_forest_billboard = None;
        self.built_forest_distance = 0.0;
        self.forest_cards = TreeMesh::default();
        self.viewport
            .upload_cards(&self.render_state, &self.forest_cards);
        self.viewport.clear_forest();
        self.viewport.upload_terrain(&self.render_state, &[]);
        self.sync_materials_from_studio();
        // A scene carries its own graph. An older scene gets the graph that
        // matches its parameters.
        self.graph_doc = scene
            .graph
            .unwrap_or_else(|| GraphDoc::from_params(&self.params));
        self.undo.clear();
        self.redo.clear();
        self.graph_edit = GraphEdit::default();
        self.selected_link = None;
        self.selected_preset = None;
        self.selected_species = None;
        self.selected_setup = None;
        self.loaded_setup = None;
        self.built_params = None;
        self.built_variation = None;
        self.built_lod_count = None;
        self.built_growth = None;
        self.rebuild_if_changed();
        self.camera.frame(self.params.trunk_height);
        self.reload_textures();
        if self.params.zones.is_empty() {
            self.params.seed_zones();
        }
        if self.season_blend < 1.0 - 1e-4 && !self.scene_mode.is_forest() {
            self.refresh_single_blend_lods();
        }
        self.selected_zone = 0;
        Ok(())
    }

    /// The zones of the current tree.
    pub fn zone_count(&self) -> usize {
        self.params.zones.len()
    }

    pub fn zone(&self, index: usize) -> Option<&crate::tree::zones::Zone> {
        self.params.zones.get(index)
    }

    /// The zone the Properties panel shows.
    pub fn selected_zone(&self) -> Option<&crate::tree::zones::Zone> {
        self.params.zones.get(self.selected_zone)
    }

    /// The index of the selected zone.
    pub fn selected_zone_index(&self) -> usize {
        self.selected_zone
    }

    /// Pick the zone the Properties panel edits.
    pub fn select_zone(&mut self, index: usize) {
        if index < self.params.zones.len() {
            self.selected_zone = index;
        }
    }

    /// Add a zone and make it the selected one. The tree rebuilds with it.
    pub fn add_zone(&mut self, kind: crate::tree::zones::ZoneKind) {
        use crate::tree::zones::{Zone, ZoneKind::Branches};
        let level = if kind == Branches {
            self.params
                .zones
                .iter()
                .filter(|zone| zone.kind == Branches)
                .map(|zone| zone.level)
                .max()
                .unwrap_or(0)
                + 1
        } else {
            0
        };
        if kind == Branches && level > 4 {
            self.status
                .error("The tree holds four branch levels, so no new zone fits.");
            return;
        }
        self.snapshot();
        let mut zone = Zone {
            kind,
            level,
            ..Zone::default()
        };
        zone.name = match kind {
            Branches => format!("Branches {level}"),
            other => other.label().to_owned(),
        };
        // A new zone starts from the values the tree already has.
        if let Some(source) = self.params.zone(kind, level.max(1)) {
            zone.properties = source.properties.clone();
        }
        self.params.zones.push(zone);
        self.selected_zone = self.params.zones.len() - 1;
        let index = self.selected_zone;
        self.params.apply_zone(index);
        self.built_params = None;
        self.rebuild_if_changed();
        self.log(
            LogLevel::Info,
            format!("Added the {} zone.", kind.label().to_lowercase()),
        );
    }

    /// Copy the selected zone. Only a branches zone can be copied: the tree has
    /// one trunk and one leaves zone, so a copy of those would do nothing.
    pub fn duplicate_zone(&mut self) -> Result<(), String> {
        use crate::tree::zones::ZoneKind::Branches;
        let Some(zone) = self.params.zones.get(self.selected_zone).cloned() else {
            return Err("There is no zone to copy.".to_owned());
        };
        if zone.kind != Branches {
            return Err(
                "Only a branches zone can be copied: the tree has one trunk and one leaves zone."
                    .to_owned(),
            );
        }
        let level = self
            .params
            .zones
            .iter()
            .filter(|zone| zone.kind == Branches)
            .map(|zone| zone.level)
            .max()
            .unwrap_or(0)
            + 1;
        if level > 4 {
            return Err("The tree holds four branch levels, so a copy does not fit.".to_owned());
        }
        self.snapshot();
        let mut copy = zone;
        copy.level = level;
        copy.name = format!("Branches {level}");
        self.params.zones.push(copy);
        self.selected_zone = self.params.zones.len() - 1;
        let index = self.selected_zone;
        self.params.apply_zone(index);
        self.built_params = None;
        self.rebuild_if_changed();
        self.status
            .ok(format!("Copied the zone as Branches {level}."));
        Ok(())
    }

    /// Remove the selected zone. The branch levels close the gap.
    pub fn delete_zone(&mut self) -> Result<(), String> {
        if self.params.zones.len() <= 1 {
            return Err("The tree keeps one zone, so the last one stays.".to_owned());
        }
        self.snapshot();
        let removed = self.params.zones.remove(self.selected_zone);
        self.selected_zone = self.selected_zone.min(self.params.zones.len() - 1);
        // The branch zones are numbered again from 1, so the levels stay in a
        // row and the generator finds every one.
        let branches: Vec<usize> = self
            .params
            .zones
            .iter()
            .enumerate()
            .filter(|(_, zone)| zone.kind == crate::tree::zones::ZoneKind::Branches)
            .map(|(index, _)| index)
            .collect();
        for (order, index) in branches.iter().enumerate() {
            self.params.zones[*index].level = (order + 1) as u32;
            self.params.zones[*index].name = format!("Branches {}", order + 1);
        }
        for index in 0..self.params.zones.len() {
            self.params.apply_zone(index);
        }
        self.built_params = None;
        self.rebuild_if_changed();
        self.status
            .ok(format!("Deleted the {} zone.", removed.name));
        Ok(())
    }

    /// Write an edited zone back and rebuild the tree with it.
    pub fn zone_edited(&mut self, index: usize, zone: crate::tree::zones::Zone) {
        if index >= self.params.zones.len() {
            return;
        }
        self.params.zones[index] = zone;
        self.params.apply_zone(index);
        self.built_params = None;
    }

    /// The exact triangle count of the tree the panel prints.
    pub fn built_triangles(&self) -> usize {
        self.stats.total()
    }

    /// The time the last build took, in milliseconds.
    pub fn build_ms(&self) -> f64 {
        self.generation_ms
    }

    /// Push the studio values into the materials the renderer reads. The
    /// Opacity and Subsurface slots and the leaf mask feed the leaf shader;
    /// the Gloss and Height slots feed the bark shader. The leaf colour is not
    /// touched here, so a scene keeps the colour it was saved with.
    pub fn sync_materials_from_studio(&mut self) {
        self.materials.cutout = self.studio.leaf_cutout();
        self.materials.gloss = self.studio.bark_gloss();
        self.materials.subsurface = self.studio.subsurface();
        self.materials.height = self.studio.height_strength();
        self.materials.two_sided = self.studio.two_sided;
        // Back: an own colour is a second material on the back face, and the
        // spacing is the gap the generator writes between the two faces.
        self.materials.back_own = self.studio.back_material == "Own colour";
        self.materials.back_color = self.studio.back_color;
        let spacing = self.studio.back_spacing.clamp(0.0, 0.2);
        self.materials.back_spacing = spacing;
        if (self.params.leaf_back_spacing - spacing).abs() > 1e-6 {
            self.params.leaf_back_spacing = spacing;
            self.built_params = None;
        }
    }

    /// Bake every displacement slot with a strength into the mesh, as one undo
    /// step. The bake is a second pass, so it keeps the tree as it is now.
    pub fn bake_displacements(&mut self) {
        let bakes: Vec<DisplacementBake> = self
            .studio
            .displacements
            .iter()
            .filter(|slot| slot.strength.abs() > 1e-4)
            .filter(|slot| slot.direction.iter().any(|value| value.abs() > 1e-4))
            .map(|slot| DisplacementBake {
                target: slot.target,
                direction: slot.direction,
                strength: slot.strength,
            })
            .collect();
        if bakes.is_empty() {
            self.status
                .error("No displacement has a strength, so there is nothing to bake.");
            return;
        }
        self.snapshot();
        let count = bakes.len();
        self.params.displacement_bakes.extend(bakes);
        self.built_params = None;
        self.rebuild_if_changed();
        self.status
            .ok(format!("Baked {count} displacement(s) into the mesh."));
        self.log(
            LogLevel::Info,
            "Baked the displacements into the mesh. Undo puts the mesh back.",
        );
    }

    /// Run the rule list over the tree, in order. Each rule that passes its
    /// condition changes the leaf colour, the leaf density or the leaf size.
    /// An empty list leaves the tree as it is.
    pub fn apply_rules(&mut self) {
        if self.studio.rules.is_empty() {
            self.status
                .error("The rule list is empty, so the tree is unchanged.");
            return;
        }
        self.snapshot();
        let rules = self.studio.rules.clone();
        let mut applied = 0;
        for rule in &rules {
            if !rule.holds(&self.params) {
                continue;
            }
            let amount = rule.amount.clamp(0.0, 1.0);
            match rule.change {
                RuleChange::LeafColour => {
                    let from = self.season_base_leaf;
                    self.season_base_leaf = crate::tree::season::clean_colour([
                        from[0] + (rule.colour[0] - from[0]) * amount,
                        from[1] + (rule.colour[1] - from[1]) * amount,
                        from[2] + (rule.colour[2] - from[2]) * amount,
                    ]);
                    self.apply_season_layer();
                    // The Variations bar starts again at the new colour.
                    self.studio.variation_from = self.season_base_leaf;
                    self.studio.variation_to = rule.colour;
                    self.studio.variations_amount = 0.0;
                }
                RuleChange::LeafDensity => {
                    self.season_density = amount;
                    self.apply_season_layer();
                    self.built_params = None;
                }
                RuleChange::BranchSize => {
                    self.params.leaf_size = (0.06 + amount * 0.34).clamp(0.05, 2.0);
                    self.built_params = None;
                }
            }
            applied += 1;
        }
        self.rebuild_if_changed();
        if applied == 0 {
            self.status
                .ok("No rule passed its condition, so the tree is unchanged.");
        } else {
            self.status
                .ok(format!("Applied {applied} of {} rules.", rules.len()));
            self.log(
                LogLevel::Info,
                format!("Applied {applied} of {} rules.", rules.len()),
            );
        }
    }

    /// Sample a free rectangle of the leaf atlas on the cards. The atlas cell
    /// is cleared, so the two paths never fight.
    pub fn apply_uv_area(&mut self, rect: [f32; 4], name: &str) {
        self.materials.uv_rect = Some(rect);
        self.materials.atlas_cell = None;
        self.status
            .ok(format!("The cards sample the {} area.", name));
        self.log(
            LogLevel::Info,
            format!("The leaf cards sample the {name} area."),
        );
    }

    /// Put the Variations gradient into the leaf colour. Amount 0 keeps the
    /// colour the tree has; amount 1 takes the end of the gradient.
    pub fn apply_variations(&mut self) {
        let amount = self.studio.variations_amount.clamp(0.0, 1.0);
        let from = self.studio.variation_from;
        let to = self.studio.variation_to;
        self.season_base_leaf = crate::tree::season::clean_colour([
            from[0] + (to[0] - from[0]) * amount,
            from[1] + (to[1] - from[1]) * amount,
            from[2] + (to[2] - from[2]) * amount,
        ]);
        self.apply_season_layer();
    }

    /// Start the Variations gradient at the tree's leaf colour, so its amount
    /// blends from the colour a preset or a scene gave the tree.
    pub fn adopt_leaf_colour(&mut self) {
        self.studio.variation_from = self.season_base_leaf;
    }

    pub(crate) fn reload_textures(&mut self) {
        for slot in [MaterialSlot::Bark, MaterialSlot::Leaves] {
            let path = self.texture_path(slot).to_owned();
            if let Err(error) = self.viewport.load_texture(&self.render_state, slot, &path) {
                self.status.error(error);
                return;
            }
        }
    }

    pub(crate) fn export_obj(&mut self) {
        let props =
            crate::tree::props::scene_props(&self.ground_props, &self.params, &self.still_tree);
        #[cfg(not(target_arch = "wasm32"))]
        {
            let path = self.export_path("obj");
            match export::export_obj_scene(&path, &self.still_tree, props.as_ref(), &self.materials)
            {
                Ok(()) => self.status.ok(format!("Exported {}", path.display())),
                Err(error) => self.status.error(error),
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let path = self.export_path("obj");
            let name = path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or("grove_tree")
                .to_owned();
            match crate::web_export::export_obj_scene(
                &name,
                &self.still_tree,
                props.as_ref(),
                &self.materials,
            ) {
                Ok(files) => {
                    let line = format!("OBJ: downloaded {files}.");
                    self.status.ok(line.clone());
                    self.log(LogLevel::Info, line);
                }
                Err(error) => self.status.error(error),
            }
        }
    }

    pub(crate) fn export_gltf(&mut self) {
        let extension = PathBuf::from(self.file_path.trim())
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase());
        let extension = match extension.as_deref() {
            Some("gltf") => "gltf",
            _ => "glb",
        };
        let bake = crate::export::wind_bake::WindBake {
            enabled: self.export_wind_bake,
            seconds: self.export_wind_seconds,
            fps: self.export_wind_fps,
        }
        .clamped();
        let growth_bake = crate::export::growth_bake::GrowthBake {
            enabled: self.export_growth_bake,
            seconds: self.export_growth_seconds,
            years_per_second: (self.export_growth_years_per_second > 0.0)
                .then_some(self.export_growth_years_per_second),
        }
        .clamped();
        let growth_age = crate::export::growth_bake::GrowthAge {
            lifespan: self.lifespan,
            growth_rate: self.growth_rate,
            end_age: self.age,
            years_per_second: growth_bake.years_per_second,
        };
        let props =
            crate::tree::props::scene_props(&self.ground_props, &self.params, &self.still_tree);
        #[cfg(not(target_arch = "wasm32"))]
        {
            let path = self.export_path(extension);
            match export::export_gltf_scene_with_animations_and_age(
                &path,
                &self.still_tree,
                props.as_ref(),
                &self.materials,
                &self.wind,
                &bake,
                self.params.seed,
                &growth_bake,
                &growth_age,
            ) {
                Ok(()) => self.status.ok(format!("Exported {}", path.display())),
                Err(error) => self.status.error(error),
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let path = self.export_path(extension);
            let name = path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or("grove_tree")
                .to_owned();
            match crate::web_export::export_gltf_scene_with(
                &name,
                extension,
                &self.still_tree,
                props.as_ref(),
                &self.materials,
                &self.wind,
                &bake,
                self.params.seed,
                &growth_bake,
                &growth_age,
            ) {
                Ok(file) => {
                    let line = format!("glTF: downloaded {file}.");
                    self.status.ok(line.clone());
                    self.log(LogLevel::Info, line);
                }
                Err(error) => self.status.error(error),
            }
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn save_species_dialog(&mut self) {
        self.status.ok(
            "Species files are saved from the desktop app. Use Save scene to download this plant.",
        );
    }

    #[cfg(target_arch = "wasm32")]
    pub(crate) fn open_species_dialog(&mut self) {
        self.status.ok(
            "Species files are opened from the desktop app. Use Open scene to pick a scene file.",
        );
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn save_species_dialog(&mut self) {
        let mut dialog = rfd::FileDialog::new()
            .add_filter("Grove species", &["json"])
            .set_file_name("my_plant.species.json");
        let directory = PathBuf::from(species::SPECIES_DIR);
        if directory.is_dir() {
            dialog = dialog.set_directory(directory);
        }
        let Some(path) = dialog.save_file() else {
            return;
        };
        if let Err(error) = self.save_species_to(&path) {
            self.status.error(error);
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn open_species_dialog(&mut self) {
        let Some(path) = dialog_open(&self.file_path, "Grove species", &["json"]) else {
            return;
        };
        if let Err(error) = self.open_species_from(&path) {
            self.status.error(error);
        }
    }

    /// Write the current plant as a species file, creating its folder when
    /// needed. The file dialog is the caller's problem, so this works with no
    /// window.
    pub fn save_species_to(&mut self, path: &Path) -> Result<(), String> {
        let name = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("Untitled species")
            .trim_end_matches(".species")
            .trim()
            .to_owned();
        let name = if name.is_empty() {
            "Untitled species".to_owned()
        } else {
            name
        };
        self.sync_season_base();
        let base_params = self.season_base_params();
        let base_materials = self.season_base_materials();
        let file = SpeciesFile::from_plant_with_variation(
            name.clone(),
            &base_params,
            &base_materials,
            self.seed_mode,
            self.variation,
        )
        .with_season(self.season, self.season_amount)
        .with_stage(self.stage, self.stage_blend)
        .with_lifespan(self.lifespan)
        .with_growth_rate(self.growth_rate)
        .with_age_state(self.age);
        match species::save_species_file(path, &file) {
            Ok(()) => {
                self.refresh_user_species();
                self.remember_species(path.to_path_buf(), name.clone(), true);
                self.selected_species = Some(path.display().to_string());
                self.selected_preset = None;
                self.status
                    .ok(format!("Saved species “{name}” to {}", path.display()));
                Ok(())
            }
            Err(error) => {
                self.status.error(error.clone());
                Err(error)
            }
        }
    }

    /// Load a species file, rebuild the plant and the panels, and keep the
    /// species selected in the list. An old `.preset.json` file also loads.
    pub fn open_species_from(&mut self, path: &Path) -> Result<(), String> {
        let file = match species::load_any_species_file(path) {
            Ok(file) => file,
            Err(error) => {
                self.status.error(error.clone());
                return Err(error);
            }
        };
        self.params = file.params();
        self.branch_pick = None;
        self.branch_ui_dragging = false;
        self.season_density = self.params.leaf_density;
        self.season_blend = 1.0;
        self.season_blend_seconds = crate::tree::season::default_blend_seconds();
        self.season_blend_from = self.season.previous();
        self.season_animating = false;
        self.season_blend_lods = None;
        self.season = file.season;
        self.season_amount = file.season_amount;
        self.forest.season = file.season;
        self.forest.season_amount = file.season_amount;
        self.stage = file.stage;
        self.stage_blend = file.stage_blend;
        self.stage_spread = 0.0;
        self.age = file.age;
        self.lifespan = file.lifespan;
        self.growth_rate = file.growth_rate;
        self.forest.stage = file.stage;
        self.forest.stage_blend = file.stage_blend;
        self.forest.stage_spread = 0.0;
        self.forest.age = file.age;
        self.forest.lifespan = file.lifespan;
        self.forest.growth_rate = file.growth_rate;
        self.variation = file.variation.clamped();
        self.seed_mode = file.seed.mode;
        self.variation_index = 0;
        self.variation_row = false;
        self.materials = file.materials.clone();
        self.season_base_leaf = self.materials.leaf_color;
        self.season_base_bark = self.materials.bark_color;
        self.materials.snow = 0.0;
        self.apply_season_layer();
        // A tree species carries its zones. One without zones gets the zones
        // its parameters describe, as an older scene does.
        if self.params.zones.is_empty() {
            self.params.seed_zones();
        }
        self.selected_zone = 0;
        self.adopt_leaf_colour();
        let base_materials = self.season_base_materials();
        self.studio.store_active(&base_materials);
        self.graph_doc = GraphDoc::from_params(&self.params);
        self.graph_edit = GraphEdit::default();
        self.undo.clear();
        self.redo.clear();
        self.selected_link = None;
        self.selected_preset = None;
        self.selected_species = Some(path.display().to_string());
        self.selected_library = None;
        self.sculpt_cursor = None;
        self.sculpt_last_point = None;
        self.growth = 1.0;
        self.built_params = None;
        self.built_variation = None;
        self.built_lod_count = None;
        self.built_growth = None;
        self.built_billboard = None;
        self.forest_scene = None;
        self.built_forest = None;
        self.rebuild_if_changed();
        self.camera.frame(self.params.trunk_height);
        self.reload_textures();
        self.remember_species(path.to_path_buf(), file.name.clone(), false);
        self.status.ok(format!("Loaded species “{}”.", file.name));
        Ok(())
    }

    fn refresh_user_species(&mut self) {
        self.user_species = scan_user_species();
    }

    fn remember_species(&mut self, path: PathBuf, name: String, rescan: bool) {
        if rescan {
            self.refresh_user_species();
        }
        if !self.user_species.iter().any(|entry| entry.path == path) {
            let summary = species::load_any_species_file(&path)
                .map(|file| format!("{} · fixed · seed {}", file.form.label(), file.seed.value))
                .unwrap_or_default();
            self.user_species.push(UserSpecies {
                path,
                name,
                summary,
            });
            self.user_species
                .sort_by_cached_key(|entry| entry.name.to_lowercase());
        }
    }

    /// The names of the saved species in the list, in list order.
    pub fn saved_species_names(&self) -> Vec<String> {
        self.user_species
            .iter()
            .map(|entry| entry.name.clone())
            .collect()
    }

    /// A short name for the species the plant or the forest now uses.
    pub fn current_species_label(&self) -> String {
        if let Some(id) = self.selected_library.as_deref()
            && let Some(entry) = crate::tree::library::find(id)
        {
            return entry.name.to_owned();
        }
        if let Some(id) = self.selected_preset.as_deref()
            && let Some(preset) = presets::find_builtin(id)
        {
            return format!("{} (built-in)", preset.name);
        }
        if let Some(path) = self.selected_species.as_deref() {
            if let Some(entry) = self
                .user_species
                .iter()
                .find(|entry| entry.path.display().to_string() == path)
            {
                return format!("{} (saved)", entry.name);
            }
            if let Ok(file) = species::load_any_species_file(Path::new(path)) {
                return format!("{} (saved)", file.name);
            }
        }
        "Custom".to_owned()
    }

    /// The display name of the saved species that was loaded, if any.
    pub fn selected_species_name(&self) -> Option<String> {
        let path = self.selected_species.as_deref()?;
        if let Some(entry) = self
            .user_species
            .iter()
            .find(|entry| entry.path.display().to_string() == path)
        {
            return Some(entry.name.clone());
        }
        species::load_any_species_file(Path::new(path))
            .ok()
            .map(|file| file.name)
    }

    fn export_path(&self, extension: &str) -> PathBuf {
        let typed = self.file_path.trim();
        let base = if typed.is_empty() {
            "grove_tree"
        } else {
            typed
        };
        PathBuf::from(base).with_extension(extension)
    }
}

impl AppState {
    /// Set the interface density through the settings store. The theme
    /// rebuilds on the next frame.
    pub fn set_density(&mut self, density: crate::ui::tokens::Density) {
        self.density = density;
        self.settings.set_density(density);
    }

    /// The live theme after the last settings commit.
    pub fn current_theme(&self) -> &Theme {
        &self.theme
    }

    /// The active density scale.
    pub fn density(&self) -> crate::ui::tokens::Density {
        self.density
    }

    /// Let this state own the settings store (the window and the browser do;
    /// tests and the offscreen renderer keep it off).
    pub fn set_persist_settings(&mut self, persist: bool) {
        self.persist_theme = persist;
    }

    /// Apply the settings to the live theme at once and save them when this
    /// process owns the settings store.
    pub fn commit_settings(&mut self, ctx: &egui::Context) {
        self.settings.sanitize();
        self.theme_mode = self.settings.mode();
        self.density = self.settings.density();
        let token_theme = crate::ui::tokens::Theme::with_overrides(
            self.theme_mode.to_tokens(),
            self.density,
            false,
            &self.settings.overrides(),
        );
        self.theme = Theme::from_tokens(token_theme, self.theme_mode);
        theme::apply(ctx, &self.theme);
        theme::set_current(ctx, self.theme);
        self.applied_theme = self.theme_mode;
        self.applied_density = self.density;
        self.applied_settings = self.settings.clone();
        if self.persist_theme {
            let _ = crate::settings::save(&self.settings);
        }
        ctx.request_repaint();
    }

    /// Change the theme mode through the settings store.
    pub fn set_theme_mode(&mut self, ctx: &egui::Context, mode: crate::theme::ThemeMode) {
        self.settings.set_mode(mode);
        self.commit_settings(ctx);
    }

    /// Replace the settings with the stored document (desktop file or
    /// browser localStorage) and rebuild the theme.
    pub fn load_settings(&mut self, ctx: &egui::Context) {
        self.settings = crate::settings::load();
        self.commit_settings(ctx);
    }

    /// Draw the whole interface into `ui`. This is the same code the window,
    /// the offscreen renderer and the tests use.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.now = ui.input(|input| input.time);
        let mut settings_dirty = self.applied_settings != self.settings;
        if self.settings.mode() != self.theme_mode {
            self.settings.set_mode(self.theme_mode);
            settings_dirty = true;
        }
        if self.settings.density() != self.density {
            self.settings.set_density(self.density);
            settings_dirty = true;
        }
        if self.applied_theme != self.theme_mode
            || self.applied_density != self.density
            || settings_dirty
        {
            let token_theme = crate::ui::tokens::Theme::with_overrides(
                self.theme_mode.to_tokens(),
                self.density,
                false,
                &self.settings.overrides(),
            );
            self.theme = Theme::from_tokens(token_theme, self.theme_mode);
            theme::apply(&ctx, &self.theme);
            self.applied_theme = self.theme_mode;
            self.applied_density = self.density;
            self.applied_settings = self.settings.clone();
            if self.persist_theme && settings_dirty {
                let _ = crate::settings::save(&self.settings);
            }
        }
        theme::set_current(&ctx, self.theme);
        self.poll_exports();
        self.poll_game_export();
        self.poll_atlas();
        #[cfg(target_arch = "wasm32")]
        self.poll_web_picks();
        self.advance_timeline(ui);
        self.sync_season_base();
        self.refresh_season_window();
        self.refresh_growth_window();
        self.rebuild_if_changed();
        self.animate(ui);
        self.sync_log();
        crate::ui::shell::draw(self, ui);
    }

    /// Copy a new status line into the output log.
    fn sync_log(&mut self) {
        if self.status.message == self.logged_status {
            return;
        }
        self.logged_status = self.status.message.clone();
        let level = if self.status.error {
            LogLevel::Warning
        } else {
            LogLevel::Info
        };
        self.log(level, self.status.message.clone());
    }

    /// Add one line to the output log.
    pub(crate) fn log(&mut self, level: LogLevel, text: impl Into<String>) {
        self.log.push(LogLine {
            text: text.into(),
            level,
        });
        if self.log.len() > 200 {
            self.log.drain(0..self.log.len() - 200);
        }
    }

    /// The name shown on the scene tab.
    pub(crate) fn scene_name(&self) -> String {
        Path::new(self.file_path.trim())
            .file_name()
            .and_then(|name| name.to_str())
            .filter(|name| !name.is_empty())
            .unwrap_or("Untitled")
            .to_owned()
    }

    /// Close the scene and start a new, empty one.
    pub(crate) fn close_scene(&mut self) {
        self.params = TreeParams::default();
        self.materials = Materials::default();
        self.season = Season::Summer;
        self.season_amount = 1.0;
        self.stage = GrowthStage::Mature;
        self.stage_blend = 0.0;
        self.stage_spread = 0.0;
        self.age = None;
        self.lifespan = crate::tree::growth::default_lifespan();
        self.growth_rate = crate::tree::growth::default_growth_rate();
        self.season_density = self.params.leaf_density;
        self.season_blend = 1.0;
        self.season_blend_seconds = crate::tree::season::default_blend_seconds();
        self.season_blend_from = self.season.previous();
        self.season_animating = false;
        self.season_blend_lods = None;
        self.season_base_leaf = self.materials.leaf_color;
        self.season_base_bark = self.materials.bark_color;
        self.apply_season_layer();
        self.forest.season = self.season;
        self.forest.season_amount = self.season_amount;
        self.forest.stage = self.stage;
        self.forest.stage_blend = self.stage_blend;
        self.forest.stage_spread = self.stage_spread;
        self.forest.age = None;
        self.forest.lifespan = self.lifespan;
        self.forest.growth_rate = self.growth_rate;
        self.forest.paint = PaintBrush::default();
        self.forest.paint_strokes.clear();
        self.forest_tiles = None;
        self.paint_undo.clear();
        self.paint_redo.clear();
        self.paint_points.clear();
        self.paint_cursor = None;
        if self.tool == Tool::Paint || self.tool == Tool::Sculpt || self.tool == Tool::Branch {
            self.tool = Tool::Select;
        }
        self.branch_pick = None;
        self.branch_ui_dragging = false;
        self.sculpt_cursor = None;
        self.sculpt_last_point = None;
        self.sculpt_base_lods = None;
        self.selected_library = None;
        self.variation_preset = None;
        self.wind = Wind::default();
        self.growth = 1.0;
        self.lod_count = LOD_COUNT;
        self.billboard_enabled = false;
        self.selected_preset = None;
        self.selected_species = None;
        self.file_path = String::new();
        self.timeline = Timeline::default();
        let mut variation = Variation::small();
        variation.seed = self.params.seed;
        self.variation = variation;
        self.seed_mode = SeedMode::Fixed;
        self.variation_index = 0;
        self.variation_row = false;
        self.built_params = None;
        self.built_variation = None;
        self.built_lod_count = None;
        self.built_growth = None;
        self.built_billboard = None;
        self.rebuild_if_changed();
        self.camera.frame(self.params.trunk_height);
        self.reload_textures();
        self.status.ok("New scene.");
    }

    /// Reset the tree to the default values.
    pub(crate) fn new_scene(&mut self) {
        self.close_scene();
    }

    /// Reseed the tree and keep every other value.
    /// The graph document the canvas edits.
    /// Clamp a value to its limit and say so in the Output log.
    pub fn clamp_logged(&mut self, name: &str, value: f32, min: f32, max: f32, unit: &str) -> f32 {
        let clamped = value.clamp(min, max);
        if (clamped - value).abs() > 1e-6 {
            let text = format!(
                "{name} clamped to {clamped:.2}{unit}. The limit is {min:.2} to {max:.2}{unit}."
            );
            self.status.ok(text.clone());
            self.log(LogLevel::Info, text);
        }
        clamped
    }

    /// Mark the tree as needing a rebuild after a parameter change.
    pub fn params_changed(&mut self) {
        self.built_params = None;
    }

    /// Put the current preset's values back. A loaded library preset is
    /// restored exactly, including per-species materials and the camera.
    pub fn reset_to_preset(&mut self) {
        if let Some(preset) = self.loaded_setup.clone() {
            match self.load_setup(&preset) {
                Ok(()) => {
                    self.status
                        .ok(format!("Reset to the {} preset.", preset.name));
                }
                Err(error) => self.status.error(error),
            }
            return;
        }
        let Some(id) = self.selected_preset.clone() else {
            self.status
                .error("No preset is selected, so there is nothing to reset to.");
            return;
        };
        let Some(preset) = presets::find_builtin(&id) else {
            self.status.error(format!("No preset named {id}."));
            return;
        };
        self.begin_edit();
        preset.apply(&mut self.params, &mut self.materials);
        self.season_density = self.params.leaf_density;
        self.season_blend = 1.0;
        self.season_blend_seconds = crate::tree::season::default_blend_seconds();
        self.season_blend_from = self.season.previous();
        self.season_animating = false;
        self.season_blend_lods = None;
        self.season_base_leaf = self.materials.leaf_color;
        self.season_base_bark = self.materials.bark_color;
        self.materials.snow = 0.0;
        self.apply_season_layer();
        self.params.seed_zones();
        self.selected_zone = 0;
        self.adopt_leaf_colour();
        self.graph_doc = GraphDoc::from_params(&self.params);
        self.params_changed();
        self.rebuild_if_changed();
        self.status
            .ok(format!("Reset to the {} preset.", preset.name));
    }

    pub fn params_mut(&mut self) -> &mut TreeParams {
        &mut self.params
    }

    /// The name of the preset the tree came from, if any.
    pub fn selected_preset_name(&self) -> Option<String> {
        if let Some(name) = &self.selected_setup {
            return Some(name.clone());
        }
        let id = self.selected_preset.as_deref()?;
        crate::presets::find_builtin(id).map(|preset| preset.name.to_owned())
    }

    /// The LOD level for the current camera, from the switch heights.
    pub fn lod_for_screen(&self) -> usize {
        let height = self.params.trunk_height.max(0.1);
        let fraction = (height / self.camera.distance.max(0.1)).clamp(0.0, 1.0);
        let mut level = 0;
        for (index, threshold) in self.params.lod_switch.iter().enumerate() {
            if fraction < *threshold {
                level = index + 1;
            }
        }
        level.min(self.lods.len().saturating_sub(1))
    }

    pub fn wind(&self) -> &Wind {
        &self.wind
    }

    pub fn wind_mut(&mut self) -> &mut Wind {
        &mut self.wind
    }

    pub fn timeline(&self) -> &Timeline {
        &self.timeline
    }

    pub fn timeline_mut(&mut self) -> &mut Timeline {
        &mut self.timeline
    }

    pub fn set_wind_on(&mut self, on: bool) {
        self.toggles.wind_on = on;
    }

    /// Move the playhead. Scrubbing and the track both use this.
    pub fn scrub_to(&mut self, time: f32) {
        self.timeline.time = time.clamp(0.0, self.timeline.end);
        self.timeline.playing = false;
    }

    /// Open the wind wizard and turn the wind on, so every step previews.
    pub fn open_wind_wizard(&mut self) {
        self.wind_wizard = true;
        self.toggles.wind_on = true;
    }

    /// Open the Wind panel: every wind control in one place.
    pub fn open_wind_panel(&mut self) {
        self.wind_window = true;
        self.toggles.wind_on = true;
    }

    /// Whether the Wind panel is open.
    pub fn wind_panel_open(&self) -> bool {
        self.wind_window
    }

    /// Start or hold the wind clock. The pose stays where it is.
    pub fn set_wind_playing(&mut self, playing: bool) {
        self.timeline.playing = playing;
    }

    /// Whether the wind clock is running.
    pub fn wind_playing(&self) -> bool {
        self.timeline.playing
    }

    /// The cost of the last wind pose, in milliseconds.
    pub fn wind_pose_ms(&self) -> f64 {
        self.wind_pose_ms
    }

    /// Rewrite the engine sample file from the current wind settings.
    pub fn copy_wind_samples_to(&mut self, path: &std::path::Path) -> Result<(), String> {
        let set = crate::wind_samples::build_with(&self.wind);
        crate::wind_samples::save(path, &set)?;
        self.status.ok(format!(
            "Wrote {} wind samples to {}.",
            set.samples.len(),
            path.display()
        ));
        Ok(())
    }

    /// The same, for the file the engine shaders read.
    pub fn copy_wind_samples(&mut self) {
        let path = std::path::Path::new("engine/wind_samples.json");
        if let Err(error) = self.copy_wind_samples_to(path) {
            self.status.error(error);
        }
    }

    pub fn select_tile(&mut self, index: usize) {
        self.graph_edit.selected = Some(index);
    }

    pub fn can_add_tile(&self, kind: GraphKind) -> bool {
        self.graph_doc.can_add(kind).is_ok()
    }

    pub fn graph_doc_mut(&mut self) -> &mut GraphDoc {
        &mut self.graph_doc
    }

    pub fn selected_tile(&self) -> Option<usize> {
        self.graph_edit.selected
    }

    /// Pick the leaf mesh kind and rebuild.
    pub fn set_leaf_kind(&mut self, kind: crate::model::LeafKind) {
        if self.params.leaf_kind == kind {
            return;
        }
        self.snapshot();
        self.params.leaf_kind = kind;
        self.built_params = None;
        self.rebuild_if_changed();
        self.log(LogLevel::Info, format!("Leaf mesh: {}.", kind.label()));
    }

    pub fn season_factor(&self) -> f32 {
        self.season_factor
    }

    pub fn season_density(&self) -> f32 {
        self.season_density
    }

    /// Add a tile and put it at a free spot on the graph canvas.
    pub fn add_node_free(&mut self, kind: GraphKind) {
        self.add_node(kind);
        let Some(index) = self.graph_edit.selected else {
            return;
        };
        if index >= self.graph_doc.nodes.len() {
            return;
        }
        let base = self.graph_doc.default_pos(index);
        let mut taken: Vec<[f32; 2]> = Vec::new();
        for (other, node) in self.graph_doc.nodes.iter().enumerate() {
            if other == index {
                continue;
            }
            let place = self.graph_doc.default_pos(other);
            let saved = node.pos.unwrap_or([0.0, 0.0]);
            taken.push([place[0] + saved[0], place[1] + saved[1]]);
        }
        let mut chosen = [0.0, 0.0];
        'search: for row in 0..8 {
            for col in 0..3 {
                let candidate = [col as f32 * 168.0, row as f32 * 62.0];
                let x = base[0] + candidate[0];
                let y = base[1] + candidate[1];
                let free = taken
                    .iter()
                    .all(|place| (place[0] - x).abs() > 60.0 || (place[1] - y).abs() > 40.0);
                if free {
                    chosen = candidate;
                    break 'search;
                }
            }
        }
        self.graph_doc.nodes[index].pos = Some(chosen);
    }

    /// Put the graph canvas back to its default pan and zoom.
    pub fn fit_graph(&mut self) {
        self.node_view.auto_fit = true;
        self.node_view.zoom = 1.0;
        self.log(LogLevel::Info, "Graph fitted to the canvas.");
    }

    /// Where the graph canvas was drawn last frame.
    pub fn graph_canvas(&self) -> egui::Rect {
        self.graph_edit.canvas
    }

    /// Where each tile was drawn last frame.
    pub fn graph_tiles(&self) -> &[egui::Rect] {
        &self.graph_edit.rects
    }

    pub fn tool(&self) -> Tool {
        self.tool
    }

    pub fn set_tool(&mut self, tool: Tool) {
        self.tool = tool;
    }

    pub fn tree_visible(&self) -> bool {
        self.tree_visible
    }

    pub fn set_tree_visible(&mut self, on: bool) {
        self.tree_visible = on;
    }

    pub fn scene_object(&self) -> SceneObject {
        self.scene_object
    }

    pub fn set_scene_object(&mut self, object: SceneObject) {
        self.scene_object = object;
    }

    pub fn show_aids(&self) -> ShowAids {
        self.show
    }

    pub fn set_show_aids(&mut self, show: ShowAids) {
        self.show = show;
    }

    pub fn node_count(&self) -> usize {
        self.graph_doc.nodes.len()
    }

    pub fn camera_mut(&mut self) -> &mut OrbitCamera {
        &mut self.camera
    }

    pub fn materials(&self) -> &Materials {
        &self.materials
    }

    pub fn materials_mut(&mut self) -> &mut Materials {
        &mut self.materials
    }

    /// The live viewport stats line: the mode, the triangles, the nodes and
    /// the frame time of the last viewport render.
    pub fn viewport_stats(&self) -> String {
        if self.scene_mode.is_forest() {
            return format!(
                "{} · {} trees · {} tris · {} draw calls · {} rebuilt · {:.2} ms",
                self.mode.label(),
                self.forest_scene.as_ref().map_or(0, |scene| scene.len()),
                self.forest_triangles(),
                self.viewport.draw_calls(),
                self.last_rebuilt_trees,
                self.draw_ms
            );
        }
        format!(
            "{} · {} tris · {} nodes · LOD {} · {:.2} ms",
            self.mode.label(),
            self.tree().triangle_count(),
            self.graph_doc.nodes.len(),
            self.lod_for_projected_height(),
            self.draw_ms
        )
    }

    /// Draw calls the viewport issued for the last forest frame.
    pub fn forest_draw_calls(&self) -> u32 {
        self.viewport.draw_calls()
    }

    /// Trees built by the last forest edit.
    pub fn last_rebuilt_trees(&self) -> usize {
        self.last_rebuilt_trees
    }

    pub fn graph_doc(&self) -> &GraphDoc {
        &self.graph_doc
    }

    /// Take a snapshot before a graph edit, so undo can go back.
    fn snapshot(&mut self) {
        self.undo.push((
            self.params.clone(),
            self.graph_doc.clone(),
            self.materials.clone(),
        ));
        if self.undo.len() > 64 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// Take a snapshot before a settings change, so undo can go back.
    pub fn begin_edit(&mut self) {
        self.snapshot();
    }

    /// Write the graph into the parameters and rebuild the tree.
    pub fn apply_graph(&mut self) {
        self.graph_doc.apply(&mut self.params);
        // The fronds slider sets the base density. The season multiplies it.
        if let Some(node) = self
            .graph_doc
            .nodes
            .iter()
            .find(|node| node.kind == GraphKind::Fronds)
        {
            self.season_density = node.density.clamp(0.0, 1.0);
            self.params.leaf_density = (self.season_density * self.season_factor).clamp(0.0, 1.0);
        }
        self.selected_preset = None;
        self.selected_species = None;
        self.built_params = None;
        self.rebuild_if_changed();
    }

    /// Set the season. The leaf tint, bark tint, snow and leaf density follow,
    /// and the exports read the same materials, so they follow too.
    pub fn set_season(&mut self, season: Season) {
        if self.season == season {
            return;
        }
        self.snapshot();
        self.sync_season_base();
        self.season_animating = false;
        self.season_blend = 1.0;
        self.season_blend_from = season.previous();
        self.season_blend_lods = None;
        self.season = season;
        self.forest.season = season;
        self.apply_season_layer();
        self.sync_materials_from_studio();
        self.rebuild_if_changed();
        self.log(LogLevel::Info, format!("Season: {}.", season.label()));
    }

    /// Snow load setting of the current plant.
    pub fn snow(&self) -> crate::tree::snow::SnowLoad {
        self.params.snow.clamped()
    }

    /// Set the snow load switch and amount. The season's snow amount and this
    /// load give the weight; summer or amount 0 keeps the old geometry.
    pub fn set_snow_load(&mut self, on: bool, load: f32) {
        let snow = crate::tree::snow::SnowLoad { on, load }.clamped();
        let auto_winter = snow.on && self.season_amount > 0.0 && self.season().look().snow <= 0.0;
        if self.params.snow == snow && !auto_winter {
            return;
        }
        self.params.snow = snow;
        if auto_winter {
            // Turning the load on in summer shows winter: snow only exists in
            // the seasons that carry it.
            self.sync_season_base();
            self.season = Season::Winter;
            self.forest.season = Season::Winter;
            self.log(LogLevel::Info, "Snow load: season set to Winter.");
        }
        self.apply_season_layer();
        self.rebuild_if_changed();
        self.log(
            LogLevel::Info,
            format!(
                "Snow load: {} at {:.2}.",
                if self.params.snow.on { "on" } else { "off" },
                self.params.snow.load
            ),
        );
    }

    /// Blend between the previous season (0) and the selected season (1).
    pub fn set_season_amount(&mut self, amount: f32) {
        let amount = if amount.is_finite() {
            amount.clamp(0.0, 1.0)
        } else {
            1.0
        };
        if (self.season_amount - amount).abs() < 1e-6 {
            return;
        }
        self.sync_season_base();
        self.season_amount = amount;
        self.forest.season_amount = amount;
        self.apply_season_layer();
        self.rebuild_if_changed();
    }

    /// The selected season.
    pub fn season(&self) -> Season {
        self.season
    }

    /// The blend amount, 0 to 1.
    pub fn season_amount(&self) -> f32 {
        self.season_amount
    }

    /// The GPU season blend amount: 0 is the from season, 1 the settled one.
    pub fn season_blend(&self) -> f32 {
        self.season_blend
    }

    /// Seconds a season change takes to animate in the viewport.
    pub fn season_blend_seconds(&self) -> f32 {
        self.season_blend_seconds
    }

    /// True while a season change is animating.
    pub fn season_animating(&self) -> bool {
        self.season_animating
    }

    /// The season blend the viewport shader last received in the wind uniform.
    pub fn gpu_season_blend(&self) -> crate::tree::season::SeasonBlend {
        self.viewport.season_blend()
    }

    /// The base-density mesh the viewport shows while a GPU season blend runs,
    /// or None when the settled seasonal mesh is shown.
    pub fn season_blend_mesh(&self) -> Option<&TreeMesh> {
        self.season_blend_lods
            .as_ref()
            .and_then(|lods| lods.first())
    }

    /// Set how many seconds a season change takes to animate (0 to 10; 0
    /// makes the change instant).
    pub fn set_season_blend_seconds(&mut self, seconds: f32) {
        self.season_blend_seconds = if seconds.is_finite() {
            seconds.clamp(0.0, 10.0)
        } else {
            crate::tree::season::default_blend_seconds()
        };
    }

    /// The season blend the viewport shader receives in the wind uniform.
    /// In forest mode the blend is off: the forest settles its season through
    /// its own per-tile rebuild.
    pub fn season_blend_state(&self) -> crate::tree::season::SeasonBlend {
        if self.scene_mode.is_forest()
            || !self.season_blend.is_finite()
            || self.season_blend >= 1.0 - 1e-4
        {
            return crate::tree::season::SeasonBlend::off();
        }
        crate::tree::season::SeasonBlend::new(
            self.season_base_leaf,
            self.season_base_bark,
            &self.materials.season_colors,
            self.season_blend_from,
            self.season,
            self.season_amount,
            self.season_blend,
        )
    }

    /// True when the single-tree viewport shows the GPU season blend.
    fn single_season_blend_active(&self) -> bool {
        !self.scene_mode.is_forest()
            && self.season_blend.is_finite()
            && self.season_blend < 1.0 - 1e-4
    }

    /// Begin a season change from the Season buttons. The settled season
    /// updates at once, so files, exports and the settled tree are always the
    /// chosen season; the viewport then animates from the old season to the
    /// new one over the Season blend seconds with the GPU blend, so no mesh
    /// is rebuilt per frame.
    pub fn begin_season_change(&mut self, season: Season) {
        if self.season == season {
            return;
        }
        let from = self.season;
        self.set_season(season);
        if self.season_blend_seconds > 0.0 && !self.scene_mode.is_forest() {
            self.season_blend_from = from;
            self.season_blend = 0.0;
            self.season_animating = true;
            self.refresh_single_blend_lods();
            self.push_forest_wind();
        }
    }

    /// Scrub the GPU season blend by hand (the Season blend slider): 0 shows
    /// the previous season, 1 the settled season. Stops any running season
    /// animation. The blend runs from the previous season into the selected
    /// one, like the Amount slider.
    pub fn set_season_blend(&mut self, amount: f32) {
        let amount = if amount.is_finite() {
            amount.clamp(0.0, 1.0)
        } else {
            1.0
        };
        let was = self.single_season_blend_active();
        self.season_animating = false;
        self.season_blend = amount;
        self.season_blend_from = self.season.previous();
        if amount < 1.0 - 1e-4 {
            if self.scene_mode.is_forest() {
                self.season_blend = 1.0;
                self.push_forest_wind();
                return;
            }
            let needs_mesh = !was || self.season_blend_lods.is_none();
            if needs_mesh {
                self.refresh_single_blend_lods();
            }
        } else if self.season_blend_lods.take().is_some() && !self.scene_mode.is_forest() {
            self.upload_single_lods();
        }
        self.push_forest_wind();
    }

    /// Advance a running season animation by `dt` seconds. The app calls this
    /// every frame while the blend runs; until it reaches 1 the blend only
    /// writes the GPU uniform, then the settled seasonal mesh is shown.
    pub fn advance_season_blend(&mut self, dt: f32) {
        if !self.season_animating {
            return;
        }
        let dt = if dt.is_finite() {
            dt.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let seconds = self.season_blend_seconds.max(0.0);
        self.season_blend = if seconds <= 0.0 {
            1.0
        } else {
            self.season_blend + dt / seconds
        };
        if self.season_blend >= 1.0 {
            self.finish_season_blend();
        } else {
            self.push_forest_wind();
        }
    }

    /// Settle the viewport on the seasonal mesh when an animation finishes.
    fn finish_season_blend(&mut self) {
        self.season_animating = false;
        self.season_blend = 1.0;
        self.season_blend_from = self.season.previous();
        if self.season_blend_lods.take().is_some() && !self.scene_mode.is_forest() {
            self.upload_single_lods();
        }
        self.push_forest_wind();
    }

    /// Build the base-density tree the viewport shows while the GPU season
    /// blend runs: full base leaves and base materials, so the shader can
    /// tint, drop leaves and add snow between the two seasons at any amount.
    fn refresh_single_blend_lods(&mut self) {
        if self.scene_mode.is_forest() {
            self.season_blend_lods = None;
            return;
        }
        let base_params = self.season_base_params();
        let individual =
            self.variation
                .apply_individual(&base_params, self.seed_mode, self.variation_index);
        let effective = self.look_params(&individual);
        let materials = self.season_base_materials();
        let mut lods = generator::generate_lods_with_materials(
            &effective,
            self.lod_count,
            self.growth,
            &materials,
        );
        generator::apply_bakes(&mut lods, &materials);
        self.season_blend_lods = Some(lods);
        self.upload_single_lods();
        self.push_forest_wind();
    }

    /// The base materials, before the season: the authored leaf and bark
    /// colours with no snow. Textures, maps and the season palette stay.
    pub fn season_base_materials(&self) -> Materials {
        let mut materials = self.materials.clone();
        materials.leaf_color = self.season_base_leaf;
        materials.bark_color = self.season_base_bark;
        materials.snow = 0.0;
        materials
    }

    /// The base generator settings, before the season leaf density.
    pub fn season_base_params(&self) -> TreeParams {
        let mut params = self.params.clone();
        params.leaf_density = self.season_density;
        params
    }

    /// Adopt a colour edited straight in `materials` as the new base colour,
    /// then apply the season over it. A panel that sets `materials.leaf_color`
    /// or `materials.bark_color` directly lands here before the next rebuild
    /// or save.
    pub fn sync_season_base(&mut self) {
        let mut changed = false;
        if self.materials.leaf_color != self.season_applied_leaf {
            self.season_base_leaf = crate::tree::season::clean_colour(self.materials.leaf_color);
            changed = true;
        }
        if self.materials.bark_color != self.season_applied_bark {
            self.season_base_bark = crate::tree::season::clean_colour(self.materials.bark_color);
            changed = true;
        }
        if (self.params.leaf_density - self.season_applied_density).abs() > 1e-5 {
            self.season_density = if self.season_factor > 0.001 {
                (self.params.leaf_density / self.season_factor).clamp(0.0, 1.0)
            } else {
                self.params.leaf_density.clamp(0.0, 1.0)
            };
            changed = true;
        }
        if changed {
            self.apply_season_layer();
        }
    }

    /// Write the season layer into the live materials and leaf density.
    /// Evergreen plants keep their dark needles through winter.
    pub fn apply_season_layer(&mut self) {
        let (leaf, bark) = crate::tree::season::season_colours_for(
            self.season_base_leaf,
            self.season_base_bark,
            &self.materials.season_colors,
            self.season,
            self.season_amount,
            self.params.evergreen,
        );
        self.materials.leaf_color = leaf;
        self.materials.bark_color = bark;
        self.materials.snow = crate::tree::season::seasonal_snow(self.season, self.season_amount);
        let snow_weight = self.params.snow.weight(self.season, self.season_amount);
        if (self.params.snow_weight - snow_weight).abs() > 1e-6 {
            self.params.snow_weight = snow_weight;
            self.built_params = None;
        }
        self.materials.snow_weight = snow_weight;
        self.season_applied_leaf = leaf;
        self.season_applied_bark = bark;
        let look = if self.params.evergreen {
            self.season.look_evergreen_at(self.season_amount)
        } else {
            self.season.look_at(self.season_amount)
        };
        self.season_factor = look.leaf_density;
        let density = (self.season_density * self.season_factor).clamp(0.0, 1.0);
        if (self.params.leaf_density - density).abs() > 1e-6 {
            self.params.leaf_density = density;
            self.built_params = None;
        }
        self.season_applied_density = self.params.leaf_density;
    }

    /// Set the authored leaf colour, before the season, and refresh the live
    /// materials through the season layer.
    pub fn set_leaf_colour(&mut self, colour: [f32; 3]) {
        self.season_base_leaf = crate::tree::season::clean_colour(colour);
        self.apply_season_layer();
        self.studio.variation_from = self.season_base_leaf;
    }

    /// Set the authored bark colour, before the season.
    pub fn set_bark_colour(&mut self, colour: [f32; 3]) {
        self.season_base_bark = crate::tree::season::clean_colour(colour);
        self.apply_season_layer();
    }

    /// Replace the materials and season palette with a material set or preset,
    /// treating its colours as the base, then apply the current season.
    pub fn adopt_materials(&mut self, materials: Materials) {
        self.materials = materials;
        self.season_base_leaf = self.materials.leaf_color;
        self.season_base_bark = self.materials.bark_color;
        self.materials.snow = 0.0;
        self.apply_season_layer();
        self.studio.variation_from = self.season_base_leaf;
    }

    /// Render the four season previews again when the base tree, base
    /// materials or growth changed. Each image comes from the real viewport
    /// pipeline, not a flat swatch.
    pub fn refresh_season_window(&mut self) {
        if !self.season_window {
            return;
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.season_window_error =
                Some("The four season previews render on the desktop build; the viewport shows the selected season.".to_owned());
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let (stage, blend) = self.effective_stage();
            let params =
                crate::tree::growth::stage_params(&self.season_base_params(), stage, blend);
            let materials = self.season_base_materials();
            let key = format!(
                "{}|{}|{}",
                serde_json::to_string(&params).unwrap_or_default(),
                serde_json::to_string(&materials).unwrap_or_default(),
                self.growth
            );
            if self.season_thumb_key.as_deref() == Some(key.as_str())
                && self.season_thumbs.len() == Season::ALL.len()
            {
                return;
            }
            let size = [216u32, 252u32];
            match crate::gpu::render_seasons(&params, &materials, self.growth, size) {
                Ok(frames) => {
                    self.season_thumbs = frames;
                    self.season_thumb_key = Some(key);
                    self.season_thumb_revision = self.season_thumb_revision.wrapping_add(1);
                    self.season_window_error = None;
                }
                Err(error) => {
                    self.season_thumbs.clear();
                    self.season_thumb_key = Some(key);
                    self.season_window_error = Some(error);
                }
            }
        }
    }

    /// Render the five growth stage previews again when the tree, the
    /// materials or the animation growth changed. Each image comes from the
    /// real viewport pipeline, not a flat swatch.
    pub fn refresh_growth_window(&mut self) {
        if !self.growth_window {
            return;
        }
        #[cfg(target_arch = "wasm32")]
        {
            // The browser build has no offscreen GPU path, so the five stage
            // previews and the age strip are drawn with the software preview.
            let params = self.params.clone();
            let materials = self.materials.clone();
            let key = format!(
                "{}|{}|{}|{}|{}",
                serde_json::to_string(&params).unwrap_or_default(),
                serde_json::to_string(&materials).unwrap_or_default(),
                self.growth,
                self.lifespan,
                self.growth_rate
            );
            if self.growth_thumb_key.as_deref() == Some(key.as_str())
                && self.growth_thumbs.len() == GrowthStage::ALL.len()
                && self.age_thumbs.len() == crate::preview::AGE_PREVIEW_SAMPLES
            {
                return;
            }
            let stages = crate::preview::render_stages_software(
                &params,
                &materials,
                self.growth,
                [176, 212],
            );
            let ages = crate::preview::render_ages_software(
                &params,
                &materials,
                self.lifespan,
                self.growth_rate,
                self.growth,
                [140, 156],
            );
            match (stages, ages) {
                (Ok(frames), Ok(ages)) => {
                    self.growth_thumbs = frames;
                    self.growth_thumb_revision = self.growth_thumb_revision.wrapping_add(1);
                    self.age_thumbs = ages;
                    self.age_thumb_key = Some(key.clone());
                    self.age_thumb_revision = self.age_thumb_revision.wrapping_add(1);
                    self.growth_thumb_key = Some(key);
                    self.growth_window_error = None;
                }
                (Err(error), _) | (_, Err(error)) => {
                    self.growth_thumbs.clear();
                    self.age_thumbs.clear();
                    self.growth_thumb_key = Some(key);
                    self.growth_window_error = Some(error);
                }
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let params = self.params.clone();
            let materials = self.materials.clone();
            let key = format!(
                "{}|{}|{}|{}|{}",
                serde_json::to_string(&params).unwrap_or_default(),
                serde_json::to_string(&materials).unwrap_or_default(),
                self.growth,
                self.lifespan,
                self.growth_rate
            );
            if self.growth_thumb_key.as_deref() == Some(key.as_str())
                && self.growth_thumbs.len() == GrowthStage::ALL.len()
                && self.age_thumbs.len() == crate::gpu::AGE_PREVIEW_SAMPLES
            {
                return;
            }
            let size = [176u32, 212u32];
            match crate::gpu::render_stages(&params, &materials, self.growth, size) {
                Ok(frames) => {
                    self.growth_thumbs = frames;
                    self.growth_thumb_revision = self.growth_thumb_revision.wrapping_add(1);
                    self.growth_window_error = None;
                }
                Err(error) => {
                    self.growth_thumbs.clear();
                    self.growth_thumb_key = Some(key);
                    self.growth_window_error = Some(error);
                    return;
                }
            }
            let ages = match crate::gpu::render_ages(
                &params,
                &materials,
                self.lifespan,
                self.growth_rate,
                self.growth,
                [140u32, 156u32],
            ) {
                Ok(frames) => frames,
                Err(error) => {
                    self.age_thumbs.clear();
                    self.growth_thumb_key = Some(key);
                    self.growth_window_error = Some(error);
                    return;
                }
            };
            self.age_thumbs = ages;
            self.age_thumb_key = Some(key.clone());
            self.age_thumb_revision = self.age_thumb_revision.wrapping_add(1);
            self.growth_thumb_key = Some(key);
        }
    }

    /// The stage and blend the tree actually builds with: from the age when
    /// there is one, else the selected stage and blend.
    pub fn effective_stage(&self) -> (GrowthStage, f32) {
        match self.age {
            Some(age) => {
                // Environment scales how fast the tree grows for its age.
                let speed = crate::tree::growth::single_site_growth_speed(
                    &self.params.environment,
                    self.params.seed,
                    self.params.place,
                );
                crate::tree::growth::adaptive_age_to_stage(
                    age,
                    self.lifespan,
                    self.growth_rate,
                    speed,
                )
            }
            None => (self.stage, self.stage_blend),
        }
    }

    /// The base plant parameters with the growth stage or age applied.
    pub(crate) fn look_params(&self, params: &TreeParams) -> TreeParams {
        let (stage, blend) = self.effective_stage();
        crate::tree::growth::stage_params(params, stage, blend)
    }

    /// Set the growth stage. The generator changes levels, angles, taper,
    /// branch count, leaf size and count and root flare through the stage.
    /// The age moves to the start of that stage's band.
    pub fn set_stage(&mut self, stage: GrowthStage) {
        if self.stage == stage {
            return;
        }
        self.snapshot();
        self.stage = stage;
        self.forest.stage = stage;
        let age = crate::tree::growth::stage_to_age(
            stage,
            self.stage_blend,
            self.lifespan,
            self.growth_rate,
        );
        self.age = Some(age);
        self.forest.age = Some(age);
        self.built_params = None;
        self.rebuild_if_changed();
        self.log(LogLevel::Info, format!("Growth stage: {}.", stage.label()));
    }

    /// Blend from the chosen stage (0) to the next older stage (1).
    pub fn set_stage_blend(&mut self, amount: f32) {
        let amount = if amount.is_finite() {
            amount.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if (self.stage_blend - amount).abs() < 1e-6 {
            return;
        }
        self.stage_blend = amount;
        self.forest.stage_blend = amount;
        if self.age.is_some() {
            let age = crate::tree::growth::stage_to_age(
                self.stage,
                amount,
                self.lifespan,
                self.growth_rate,
            );
            self.age = Some(age);
            self.forest.age = Some(age);
        }
        self.built_params = None;
        self.rebuild_if_changed();
    }

    /// Set the age of the single tree and the forest base age in years. The
    /// age moves the stage and blend along the age curve and regrows the tree.
    pub fn set_age(&mut self, years: f32) {
        let years = crate::tree::growth::clamp_age(years, self.lifespan);
        let had_spread = self.forest.age_spread.is_some();
        if !had_spread
            && let Some(current) = self.age
            && (current - years).abs() < 1e-3
        {
            return;
        }
        if self.age.is_none() || had_spread {
            self.snapshot();
        }
        let (stage, blend) =
            crate::tree::growth::age_to_stage(years, self.lifespan, self.growth_rate);
        self.age = Some(years);
        self.stage = stage;
        self.stage_blend = blend;
        self.forest.age = Some(years);
        self.forest.age_spread = None;
        self.forest.stage = stage;
        self.forest.stage_blend = blend;
        self.built_params = None;
        self.rebuild_if_changed();
        self.log(
            LogLevel::Info,
            format!("Age: {:.0} yr ({}).", years, stage.label()),
        );
    }

    /// Set the lifespan in years (the age at which the tree reaches Old). A
    /// live age stays inside the new lifespan.
    pub fn set_lifespan(&mut self, years: f32) {
        let years = crate::tree::growth::clamp_lifespan(years);
        if (self.lifespan - years).abs() < 1e-3 {
            return;
        }
        self.lifespan = years;
        self.forest.lifespan = years;
        if let Some(range) = self.forest.age_spread {
            let low = crate::tree::growth::clamp_age(range[0], years);
            let high = crate::tree::growth::clamp_age(range[1], years);
            self.forest.age_spread = Some([low.min(high), low.max(high)]);
        }
        if let Some(age) = self.age {
            let age = crate::tree::growth::clamp_age(age, years);
            let (stage, blend) =
                crate::tree::growth::age_to_stage(age, self.lifespan, self.growth_rate);
            self.age = Some(age);
            self.stage = stage;
            self.stage_blend = blend;
            self.forest.age = Some(age);
            self.forest.stage = stage;
            self.forest.stage_blend = blend;
        }
        self.built_params = None;
        self.rebuild_if_changed();
    }

    /// Set the growth rate: 1 is the standard age curve, more reaches every
    /// stage earlier and less later.
    pub fn set_growth_rate(&mut self, rate: f32) {
        let rate = crate::tree::growth::clamp_growth_rate(rate);
        if (self.growth_rate - rate).abs() < 1e-3 {
            return;
        }
        self.growth_rate = rate;
        self.forest.growth_rate = rate;
        if let Some(age) = self.age {
            let (stage, blend) =
                crate::tree::growth::age_to_stage(age, self.lifespan, self.growth_rate);
            self.stage = stage;
            self.stage_blend = blend;
            self.forest.stage = stage;
            self.forest.stage_blend = blend;
        }
        self.built_params = None;
        self.rebuild_if_changed();
    }

    /// Forest stage spread from 0 to 1. 0 keeps one age; 1 spreads trees from
    /// Seedling to Old from the forest seed.
    pub fn set_stage_spread(&mut self, amount: f32) {
        let amount = if amount.is_finite() {
            amount.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if (self.stage_spread - amount).abs() < 1e-6 {
            return;
        }
        self.stage_spread = amount;
        self.forest.stage_spread = amount;
        self.rebuild_if_changed();
    }

    /// The forest age spread range in years, when Age spread is on.
    pub fn age_spread(&self) -> Option<[f32; 2]> {
        self.forest.age_spread
    }

    /// Set the forest age spread: `Some([min, max])` gives each tree an age in
    /// years from the forest seed inside the range, so a stand mixes saplings
    /// next to old trees. None turns Age spread off.
    pub fn set_age_spread(&mut self, spread: Option<[f32; 2]>) {
        let lifespan = self.lifespan;
        let spread = spread.map(|range| {
            let low = crate::tree::growth::clamp_age(range[0].min(range[1]), lifespan);
            let high = crate::tree::growth::clamp_age(range[0].max(range[1]), lifespan);
            [low.min(high), low.max(high)]
        });
        if self.forest.age_spread == spread {
            return;
        }
        self.snapshot();
        self.forest.age_spread = spread;
        self.rebuild_if_changed();
        self.log(
            LogLevel::Info,
            match spread {
                Some([low, high]) => format!("Age spread: {low:.0} to {high:.0} yr."),
                None => "Age spread off.".to_owned(),
            },
        );
    }

    /// The environment of the current mode: the forest site environment in
    /// Forest mode, else the single-tree environment.
    pub fn live_environment(&self) -> crate::tree::environment::Environment {
        if self.scene_mode.is_forest() {
            self.forest.environment.clamped()
        } else {
            self.params.environment.clamped()
        }
    }

    /// The current value of a Live growth control.
    pub fn live_control_value(&self, control: LiveControl) -> f32 {
        let env = self.live_environment();
        match control {
            LiveControl::Age => self.age(),
            LiveControl::MaxAge => self.age_max(),
            LiveControl::GrowthRate => self.growth_rate,
            LiveControl::Light => env.light,
            LiveControl::Moisture => env.moisture,
            LiveControl::Nutrients => env.nutrients,
            LiveControl::Temperature => env.temperature,
            LiveControl::SlopeLimit => env.slope_limit,
        }
    }

    /// Start a live slider drag. The viewport previews on every change until
    /// [`AppState::settle_live_edit`] runs on release.
    pub fn begin_live_edit(&mut self) {
        self.live_edit = true;
    }

    /// Apply one live slider value and update the viewport immediately. The
    /// tree and forest go through the incremental refresh path, which reuses
    /// stored generator output for unchanged trees. Release calls
    /// [`AppState::settle_live_edit`] for the settled rebuild.
    pub fn preview_control(&mut self, control: LiveControl, value: f32) {
        let value = if value.is_finite() { value } else { 0.0 };
        self.live_edit = true;
        match control {
            LiveControl::Age => {
                let years = crate::tree::growth::clamp_age(value, self.lifespan);
                let (stage, blend) =
                    crate::tree::growth::age_to_stage(years, self.lifespan, self.growth_rate);
                self.age = Some(years);
                self.stage = stage;
                self.stage_blend = blend;
                self.forest.age = Some(years);
                self.forest.age_spread = None;
                self.forest.stage = stage;
                self.forest.stage_blend = blend;
                self.built_params = None;
                self.rebuild_if_changed();
            }
            LiveControl::MaxAge => {
                let years = crate::tree::growth::clamp_lifespan(value);
                self.lifespan = years;
                self.forest.lifespan = years;
                if let Some(age) = self.age {
                    let age = crate::tree::growth::clamp_age(age, years);
                    let (stage, blend) =
                        crate::tree::growth::age_to_stage(age, years, self.growth_rate);
                    self.age = Some(age);
                    self.stage = stage;
                    self.stage_blend = blend;
                    self.forest.age = Some(age);
                    self.forest.stage = stage;
                    self.forest.stage_blend = blend;
                }
                self.built_params = None;
                self.rebuild_if_changed();
            }
            LiveControl::GrowthRate => {
                let rate = crate::tree::growth::clamp_growth_rate(value);
                self.growth_rate = rate;
                self.forest.growth_rate = rate;
                if let Some(age) = self.age {
                    let (stage, blend) =
                        crate::tree::growth::age_to_stage(age, self.lifespan, rate);
                    self.stage = stage;
                    self.stage_blend = blend;
                    self.forest.stage = stage;
                    self.forest.stage_blend = blend;
                }
                self.built_params = None;
                self.rebuild_if_changed();
            }
            LiveControl::Light
            | LiveControl::Moisture
            | LiveControl::Nutrients
            | LiveControl::Temperature
            | LiveControl::SlopeLimit => {
                let mut env = self.live_environment();
                match control {
                    LiveControl::Light => env.light = value,
                    LiveControl::Moisture => env.moisture = value,
                    LiveControl::Nutrients => env.nutrients = value,
                    LiveControl::Temperature => env.temperature = value,
                    LiveControl::SlopeLimit => env.slope_limit = value,
                    _ => {}
                }
                let env = env.clamped();
                self.params.environment = env.clone();
                self.forest.environment = env;
                self.selected_preset = None;
                self.selected_species = None;
                self.built_params = None;
                self.rebuild_if_changed();
            }
        }
        self.live_preview_frames = self.live_preview_frames.saturating_add(1);
    }

    /// Finish a slider drag with one settled rebuild. Does nothing when no
    /// live edit is running.
    pub fn settle_live_edit(&mut self) {
        if !self.live_edit {
            return;
        }
        self.live_edit = false;
        self.snapshot();
        if self.scene_mode.is_forest() {
            self.force_full_rebuild = true;
        }
        self.built_params = None;
        self.rebuild_if_changed();
        self.settled_rebuilds = self.settled_rebuilds.saturating_add(1);
        let trees = self.forest_scene.as_ref().map_or(0, |scene| scene.len());
        self.last_rebuild_note = if self.scene_mode.is_forest() {
            format!(
                "Settled rebuild: {trees} trees in {:.1} ms",
                self.generation_ms
            )
        } else {
            format!("Settled rebuild: {:.1} ms", self.generation_ms)
        };
    }

    /// The ecosystem timeline settings, clamped.
    pub fn timeline_settings(&self) -> crate::tree::timeline::EcosystemTimeline {
        self.forest.timeline.clamped()
    }

    /// Change the ecosystem timeline settings. The forest stands at the scrub
    /// year; the incremental refresh rebuilds only the trees that change.
    pub fn set_timeline(&mut self, timeline: crate::tree::timeline::EcosystemTimeline) {
        let timeline = timeline.clamped();
        if timeline == self.forest.timeline.clamped() {
            return;
        }
        self.forest.timeline = timeline;
        if !self.forest.timeline.on {
            self.ecosystem_playing = false;
        }
        self.rebuild_if_changed();
    }

    /// Turn the ecosystem timeline on or off.
    pub fn set_timeline_on(&mut self, on: bool) {
        let mut timeline = self.timeline_settings();
        timeline.on = on;
        if !on {
            self.ecosystem_playing = false;
        }
        self.set_timeline(timeline);
    }

    /// Scrub the ecosystem timeline to a year. Whole years drive the stand.
    pub fn scrub_timeline(&mut self, year: f32) {
        let mut timeline = self.timeline_settings();
        timeline.on = true;
        timeline.year = if year.is_finite() { year } else { 0.0 };
        let timeline = timeline.clamped();
        self.forest.timeline = timeline;
        self.rebuild_if_changed();
    }

    /// True while the ecosystem timeline scrub plays.
    pub fn ecosystem_playing(&self) -> bool {
        self.ecosystem_playing
    }

    /// Start or stop timeline playback. Playing walks the scrub year from 0 to
    /// the chosen years over twelve seconds.
    pub fn set_ecosystem_playing(&mut self, playing: bool) {
        if playing {
            let mut timeline = self.timeline_settings();
            timeline.on = true;
            if timeline.year >= timeline.years - 1e-3 {
                timeline.year = 0.0;
            }
            let changed = self.forest.timeline != timeline;
            self.forest.timeline = timeline;
            self.ecosystem_playing = true;
            if changed {
                self.rebuild_if_changed();
            }
        } else {
            self.ecosystem_playing = false;
        }
    }

    /// Step the ecosystem timeline one year forward, wrapping to year 0 after
    /// the last year.
    pub fn step_ecosystem_year(&mut self) {
        self.ecosystem_playing = false;
        let mut timeline = self.timeline_settings();
        timeline.on = true;
        let next = timeline.year.round() + 1.0;
        timeline.year = if next > timeline.years + 1e-3 {
            0.0
        } else {
            next.min(timeline.years)
        };
        self.forest.timeline = timeline.clamped();
        self.rebuild_if_changed();
    }

    /// Advance the ecosystem timeline playback by `dt` seconds.
    pub fn tick_ecosystem_playback(&mut self, dt: f32) {
        if !self.ecosystem_playing {
            return;
        }
        let mut timeline = self.timeline_settings();
        if !timeline.on {
            self.ecosystem_playing = false;
            return;
        }
        let dt = dt.clamp(0.0, 0.1);
        let years = timeline.years.max(1.0);
        timeline.year = (timeline.year + dt * (years / 12.0)).min(years);
        let done = timeline.year >= years - 1e-3;
        self.forest.timeline = timeline;
        if done {
            self.ecosystem_playing = false;
        }
        self.rebuild_if_changed();
    }

    /// True while the growth scrub row plays.
    pub fn growth_playing(&self) -> bool {
        self.growth_playing
    }

    /// Start or stop the growth timeline. Playing walks the age from seed (0)
    /// to old age (max age) and previews each step in the viewport.
    pub fn set_growth_playing(&mut self, playing: bool) {
        if playing && self.age() >= self.age_max() - 1e-3 {
            // Play from the start again when the timeline is already at the end.
            self.preview_control(LiveControl::Age, 0.0);
        }
        self.growth_playing = playing;
        if !playing {
            self.settle_live_edit();
        } else {
            self.live_edit = true;
        }
    }

    /// Step the growth timeline forward to the next stage (or the next tenth
    /// of the lifespan when already at Old). Wraps to seed after old age.
    pub fn step_growth_age(&mut self) {
        self.growth_playing = false;
        let max_age = self.age_max().max(1.0);
        let age = self.age();
        let mut next = max_age;
        let mut found = false;
        for stage in [
            crate::tree::growth::GrowthStage::Sapling,
            crate::tree::growth::GrowthStage::Young,
            crate::tree::growth::GrowthStage::Mature,
            crate::tree::growth::GrowthStage::Old,
        ] {
            let (start, _) = crate::tree::growth::stage_age_range(stage, max_age, self.growth_rate);
            if start > age + 1e-2 {
                next = start;
                found = true;
                break;
            }
        }
        if !found {
            next = if age >= max_age - max_age * 0.05 {
                0.0
            } else {
                (age + max_age * 0.1).min(max_age)
            };
        }
        self.live_edit = true;
        self.preview_control(LiveControl::Age, next);
        self.settle_live_edit();
    }

    /// Advance the growth timeline by `dt` seconds while it plays: seed to old
    /// age over twelve seconds.
    pub fn tick_growth_playback(&mut self, dt: f32) {
        if !self.growth_playing {
            return;
        }
        let dt = dt.clamp(0.0, 0.1);
        let max_age = self.age_max().max(1.0);
        let delta = dt * (max_age / 12.0);
        let next = (self.age() + delta).min(max_age);
        self.preview_control(LiveControl::Age, next);
        if next >= max_age - 1e-3 {
            self.growth_playing = false;
            self.settle_live_edit();
        }
    }

    /// The procedural root settings of the current tree.
    pub fn roots_settings(&self) -> crate::model::Roots {
        self.params.roots.clamped()
    }

    /// The environment-aware growth settings of the current tree.
    pub fn environment_settings(&self) -> crate::tree::environment::Environment {
        self.params.environment.clamped()
    }

    /// Change the environment-aware growth settings and regrow the tree. With
    /// the environment off the tree is the classic tree.
    pub fn set_environment(&mut self, env: crate::tree::environment::Environment) {
        let env = env.clamped();
        if env == self.params.environment.clamped() {
            return;
        }
        self.params.environment = env;
        self.selected_preset = None;
        self.selected_species = None;
        self.built_params = None;
        self.rebuild_if_changed();
    }

    /// The ecosystem field of the current forest: terrain, moisture, mask,
    /// exclusions and the settings. The Ground cover window builds it once per
    /// frame.
    pub fn ground_cover_field(&self) -> crate::tree::ecosystem::EcosystemField {
        crate::tree::ecosystem::EcosystemField::from_forest(&self.forest)
    }

    /// The combined ecosystem density (0 to 1) at a ground point. 1 everywhere
    /// when the ecosystem is off.
    pub fn ground_cover_density(&self, x: f32, z: f32) -> f32 {
        self.ground_cover_field().density_at(x, z)
    }

    /// The placed forest trees as `(x, z, canopy layer)`, for the Ground
    /// cover window and the layer report.
    pub fn ground_cover_trees(&self) -> Vec<([f32; 2], crate::tree::ecosystem::CanopyLayer)> {
        let Some(scene) = &self.forest_scene else {
            return Vec::new();
        };
        scene
            .trees
            .iter()
            .zip(scene.layers())
            .map(|(tree, layer)| (tree.instance.position, layer))
            .collect()
    }

    /// Change the root settings and regrow the tree. An edit while roots are
    /// off leaves the classic tree unchanged.
    pub fn set_roots(&mut self, roots: crate::model::Roots) {
        let roots = roots.clamped();
        if roots == self.params.roots.clamped() {
            return;
        }
        self.params.roots = roots;
        self.selected_preset = None;
        self.selected_species = None;
        self.built_params = None;
        self.rebuild_if_changed();
    }

    /// The ground layer settings under the forest.
    pub fn ground_params(&self) -> crate::tree::ground::GroundParams {
        self.forest.ground_layer.clamped()
    }

    /// Change the ground layer. The trees are not resampled: only the ground
    /// layer is grown again and sent to the viewport.
    pub fn set_ground(&mut self, ground: crate::tree::ground::GroundParams) {
        let ground = ground.clamped();
        if ground == self.forest.ground_layer.clamped() {
            return;
        }
        self.forest.ground_layer = ground.clone();
        if let Some(scene) = &mut self.forest_scene {
            scene.forest.ground_layer = ground.clone();
        }
        if let Some(built) = &mut self.built_forest {
            built.ground_layer = ground;
        }
        self.upload_forest_groups();
    }

    /// Turn the ground layer on or off.
    pub fn set_ground_on(&mut self, on: bool) {
        let mut ground = self.ground_params();
        ground.on = on;
        self.set_ground(ground);
    }

    /// The selected growth stage.
    pub fn stage(&self) -> GrowthStage {
        self.stage
    }

    /// The stage blend amount, 0 to 1.
    pub fn stage_blend(&self) -> f32 {
        self.stage_blend
    }

    /// The forest stage spread amount, 0 to 1.
    pub fn stage_spread(&self) -> f32 {
        self.stage_spread
    }

    /// The age shown in the Age field: the saved age in years, or the age of
    /// the selected stage and blend.
    pub fn age(&self) -> f32 {
        match self.age {
            Some(age) => crate::tree::growth::clamp_age(age, self.lifespan),
            None => crate::tree::growth::stage_to_age(
                self.stage,
                self.stage_blend,
                self.lifespan,
                self.growth_rate,
            ),
        }
    }

    /// The lifespan in years: the age at which the tree reaches Old.
    pub fn age_max(&self) -> f32 {
        self.lifespan
    }

    /// The age band of the current stage in years.
    pub fn age_stage_range(&self) -> (f32, f32) {
        let (stage, _) = self.effective_stage();
        crate::tree::growth::stage_age_range(stage, self.lifespan, self.growth_rate)
    }

    /// The five Growth window previews, when they have been rendered.
    pub fn growth_previews(&self) -> &[(GrowthStage, image::RgbaImage)] {
        &self.growth_thumbs
    }

    /// The age preview strip: one real-renderer preview per sampled year from
    /// 0 to the lifespan.
    pub fn age_previews(&self) -> &[(f32, image::RgbaImage)] {
        &self.age_thumbs
    }

    /// The Growth window message, such as the desktop-only note in the
    /// browser build.
    pub fn growth_window_error(&self) -> Option<&str> {
        self.growth_window_error.as_deref()
    }

    /// Fit the whole tree in the viewport.
    pub fn fit_view(&mut self) {
        self.camera.frame(self.params.trunk_height.max(1.0));
        self.log(LogLevel::Info, "View fitted to the tree.");
    }

    /// Back to the default camera distance.
    pub fn reset_view(&mut self) {
        self.camera = OrbitCamera::default();
        self.camera.frame(self.params.trunk_height.max(1.0));
        self.log(LogLevel::Info, "View reset to 1:1.");
    }

    /// Turn a drawn stroke into Bend and Shape. The stroke is in viewport
    /// pixels, so the numbers do not depend on the window size.
    pub fn apply_freehand(&mut self, stroke: &[[f32; 2]], size: [f32; 2]) {
        if stroke.len() < 2 {
            return;
        }
        let first = stroke[0];
        let last = stroke[stroke.len() - 1];
        let dx = (last[0] - first[0]) / size[0].max(1.0);
        let dy = (last[1] - first[1]) / size[1].max(1.0);
        self.snapshot();
        self.params.curve = (dx * 2.0).clamp(-1.0, 1.0);
        self.params.lean_degrees = (-dy * 60.0).clamp(-45.0, 45.0);
        self.built_params = None;
        self.rebuild_if_changed();
        self.log(
            LogLevel::Info,
            format!(
                "Bend {:.1}°, shape {:.2}.",
                self.params.lean_degrees, self.params.curve
            ),
        );
    }

    /// Add a branch level from the toolbar. One undo step, like the graph.
    pub fn add_branch_level(&mut self) {
        self.add_node(GraphKind::Branch);
    }

    /// Add a tile of `kind`, linked after the last tile in the chain.
    pub fn add_node(&mut self, kind: GraphKind) {
        self.snapshot();
        match self.graph_doc.add(kind) {
            Ok(index) => {
                self.graph_edit.selected = Some(index);
                self.node_view.auto_fit = true;
                self.apply_graph();
                self.log(LogLevel::Info, format!("Added {}.", node_label(kind)));
            }
            Err(reason) => {
                self.undo.pop();
                self.log(LogLevel::Warning, reason);
            }
        }
    }

    /// Why the selected tile cannot be removed, or `Ok` when it can.
    pub fn can_delete_selected(&self) -> Result<(), &'static str> {
        let Some(index) = self.graph_edit.selected else {
            return Err("Select a node in the graph first.");
        };
        self.graph_doc.can_remove(index)
    }

    /// Remove the selected tile. The graph and the viewport follow.
    pub fn delete_selected_node(&mut self) {
        let Some(index) = self.graph_edit.selected else {
            self.log(LogLevel::Warning, "Select a node in the graph first.");
            return;
        };
        if let Err(reason) = self.graph_doc.can_remove(index) {
            self.log(LogLevel::Warning, reason);
            return;
        }
        let kind = self.graph_doc.nodes[index].kind;
        self.snapshot();
        if let Err(reason) = self.graph_doc.remove(index) {
            self.undo.pop();
            self.log(LogLevel::Warning, reason);
            return;
        }
        self.graph_edit.selected = None;
        self.apply_graph();
        self.log(LogLevel::Info, format!("Removed {}.", node_label(kind)));
    }

    /// Link two tiles, or say why the link is refused.
    pub fn link_nodes(&mut self, from: usize, to: usize) {
        if let Err(reason) = self.graph_doc.can_link(from, to) {
            self.log(LogLevel::Warning, reason);
            return;
        }
        self.snapshot();
        let _ = self.graph_doc.link(from, to);
        self.apply_graph();
        self.log(LogLevel::Info, "Linked two nodes.");
    }

    /// Cut the link at `index`.
    pub fn cut_link(&mut self, index: usize) {
        if index >= self.graph_doc.links.len() {
            self.log(LogLevel::Warning, "There is no link there.");
            return;
        }
        self.snapshot();
        let _ = self.graph_doc.cut(index);
        self.selected_link = None;
        self.apply_graph();
        self.log(LogLevel::Info, "Cut a link.");
    }

    /// Put every tile back in its place.
    pub fn tidy_graph(&mut self) {
        self.snapshot();
        self.graph_doc.tidy();
        self.graph_edit.offsets.clear();
        self.log(LogLevel::Info, "Tidied the graph.");
    }

    /// Save where a tile was dragged to.
    pub fn set_node_pos(&mut self, index: usize, offset: egui::Vec2) {
        if let Some(node) = self.graph_doc.nodes.get_mut(index) {
            node.pos = Some([offset.x, offset.y]);
        }
    }

    /// The ground point under a viewport pixel, as `[x, z]` in meters.
    /// `point` is measured from the top-left of the viewport. Returns None
    /// when the ray misses the ground.
    pub fn ground_at_screen(&self, point: [f32; 2], viewport: [f32; 2]) -> Option<[f32; 2]> {
        if viewport[0] < 8.0 || viewport[1] < 8.0 {
            return None;
        }
        let ndc_x = point[0] / viewport[0] * 2.0 - 1.0;
        let ndc_y = 1.0 - point[1] / viewport[1] * 2.0;
        let inverse = self
            .camera
            .view_projection(viewport[0] / viewport[1])
            .inverse();
        let near = inverse * glam::Vec4::new(ndc_x, ndc_y, -1.0, 1.0);
        let far = inverse * glam::Vec4::new(ndc_x, ndc_y, 1.0, 1.0);
        if near.w.abs() < 1e-6 || far.w.abs() < 1e-6 {
            return None;
        }
        let near = near.truncate() / near.w;
        let far = far.truncate() / far.w;
        let dir = (far - near).normalize_or_zero();
        if dir.y.abs() < 1e-5 {
            return None;
        }
        let field = self.forest.heightfield();
        let mut t = -near.y / dir.y;
        if t <= 0.0 {
            return None;
        }
        for _ in 0..8 {
            let point = near + dir * t;
            let height = field.height(point.x, point.z);
            let next = t - (point.y - height) / dir.y;
            if (next - t).abs() < 1e-3 {
                t = next;
                break;
            }
            t = next;
        }
        if t <= 0.0 {
            return None;
        }
        let hit = near + dir * t;
        (hit.x.is_finite() && hit.z.is_finite()).then_some([hit.x, hit.z])
    }

    /// Start a paint stroke. The pointer points come next.
    pub fn begin_paint_stroke(&mut self) {
        self.paint_points.clear();
    }

    /// Add one ground point to the stroke being dragged. Points closer than
    /// a third of the brush radius are skipped, so a slow drag stays light.
    pub fn add_paint_point(&mut self, point: [f32; 2]) -> bool {
        if !self.scene_mode.is_forest() {
            return false;
        }
        let half_width = self.forest.width * 0.5;
        let half_depth = self.forest.depth * 0.5;
        let point = [
            point[0].clamp(-half_width, half_width),
            point[1].clamp(-half_depth, half_depth),
        ];
        let brush = self.forest.paint.clamped();
        let spacing = (brush.radius * 0.35).max(0.25);
        if let Some(last) = self.paint_points.last() {
            let dx = point[0] - last[0];
            let dz = point[1] - last[1];
            if dx * dx + dz * dz < spacing * spacing {
                return false;
            }
        }
        self.paint_points.push(point);
        true
    }

    /// Commit the stroke being dragged as one undo step.
    pub fn finish_paint_stroke(&mut self) -> bool {
        let points = std::mem::take(&mut self.paint_points);
        if points.is_empty() {
            return false;
        }
        self.commit_paint_stroke(points)
    }

    /// Paint one dab at a ground point. This is a click in the viewport and
    /// the entry point for tests.
    pub fn paint_at(&mut self, point: [f32; 2]) -> bool {
        self.begin_paint_stroke();
        self.add_paint_point(point);
        self.finish_paint_stroke()
    }

    /// Apply a prepared stroke with the tile cache. Only the tiles under the
    /// brush are changed and rebuilt. Returns false when nothing changed.
    pub fn commit_paint_stroke(&mut self, points: Vec<[f32; 2]>) -> bool {
        self.edit_counter = self.edit_counter.wrapping_add(1);
        self.paint_edit_seq = self.edit_counter;
        if !self.scene_mode.is_forest() {
            self.status
                .error("Painting works in Forest mode. Switch to Forest first.");
            return false;
        }
        if self.forest.paint_target == crate::tree::paint::PaintTarget::Ground {
            return self.commit_ground_paint_stroke(points);
        }
        let seed =
            crate::tree::paint::next_stroke_seed(self.forest.seed, self.forest.paint_strokes.len());
        let stroke = PaintStroke::new(&self.forest.paint, seed, points);
        if stroke.points.is_empty() {
            return false;
        }
        let keys = crate::tree::paint::stroke_tiles(&stroke, &self.forest);
        if keys.is_empty() {
            return false;
        }
        if self.forest_tiles.is_none() {
            self.forest_tiles = Some(crate::tree::paint::tiles(&self.forest));
        }
        let Some(tiles) = self.forest_tiles.as_mut() else {
            return false;
        };
        let before: Vec<((i32, i32), Vec<TreeInstance>)> = keys
            .iter()
            .map(|key| (*key, tiles.get(key).cloned().unwrap_or_default()))
            .collect();
        let changed = crate::tree::paint::apply_stroke_to_tiles(tiles, &self.forest, &stroke);
        if changed.is_empty() {
            self.status.ok(format!(
                "Paint: the {} brush changed no trees.",
                stroke.mode.label().to_lowercase()
            ));
            return false;
        }
        self.forest.paint_strokes.push(stroke.clone());
        self.paint_undo.push(PaintUndo {
            before,
            stroke: stroke.clone(),
            ground: None,
        });
        self.paint_redo.clear();
        self.refresh_forest_after_paint(&keys);
        self.status.ok(format!(
            "Paint {}: {} tiles touched, {} trees built.",
            stroke.mode.label().to_lowercase(),
            self.last_paint_tiles,
            self.last_paint_built
        ));
        true
    }

    /// Commit one ground-cover stroke. The same brush settings place or erase
    /// ground species; the stroke saves in the forest and replays on load.
    pub fn commit_ground_paint_stroke(&mut self, points: Vec<[f32; 2]>) -> bool {
        let seed = crate::tree::paint::next_ground_stroke_seed(
            self.forest.seed,
            self.forest.ground_paint_strokes.len(),
        );
        let stroke = crate::tree::paint::GroundPaintStroke::new(
            &self.forest.paint,
            self.forest.ground_paint_species,
            seed,
            points,
        );
        if stroke.points.is_empty() {
            return false;
        }
        let before = crate::tree::ground::instances(&self.forest).len();
        self.forest.ground_paint_strokes.push(stroke.clone());
        let after = crate::tree::ground::instances(&self.forest).len();
        if after == before && stroke.mode == crate::tree::paint::PaintMode::Erase {
            self.forest.ground_paint_strokes.pop();
            self.status
                .ok("Paint ground: the erase brush changed no ground plants.".to_owned());
            return false;
        }
        self.paint_undo.push(PaintUndo {
            before: Vec::new(),
            stroke: PaintStroke::default(),
            ground: Some(stroke),
        });
        self.paint_redo.clear();
        self.refresh_ground_after_paint();
        let delta = after as i64 - before as i64;
        self.status.ok(format!(
            "Paint ground {}: {after} ground plants ({delta:+}).",
            self.forest.ground_paint_species.label().to_lowercase()
        ));
        true
    }

    /// Rebuild the ground layer after a ground-cover stroke and send the new
    /// ground groups to the viewport. Trees are not touched.
    fn refresh_ground_after_paint(&mut self) {
        let strokes = self.forest.ground_paint_strokes.clone();
        if let Some(scene) = &mut self.forest_scene {
            scene.forest.ground_paint_strokes = strokes.clone();
        }
        if let Some(built) = &mut self.built_forest {
            built.ground_paint_strokes = strokes;
        }
        self.last_paint_tiles = 0;
        self.last_paint_built = 0;
        self.upload_forest_groups();
    }

    /// After a paint stroke changed some 8 m tiles, rebuild only the stream
    /// tiles that cover them from the full paint tile map.
    fn resync_stream_tiles(&mut self, keys: &[(i32, i32)]) -> Vec<(i32, i32)> {
        let Some(size) = self.streamer.as_ref().map(|streamer| streamer.tile_size()) else {
            return Vec::new();
        };
        let mut stream_keys: std::collections::BTreeSet<(i32, i32)> =
            std::collections::BTreeSet::new();
        for (tx, tz) in keys {
            let min = [
                *tx as f32 * crate::tree::paint::TILE_SIZE,
                *tz as f32 * crate::tree::paint::TILE_SIZE,
            ];
            let max = [
                (*tx + 1) as f32 * crate::tree::paint::TILE_SIZE,
                (*tz + 1) as f32 * crate::tree::paint::TILE_SIZE,
            ];
            stream_keys.insert(crate::tree::streaming::tile_key(
                [min[0] + 1e-3, min[1] + 1e-3],
                size,
            ));
            stream_keys.insert(crate::tree::streaming::tile_key(
                [max[0] - 1e-3, max[1] - 1e-3],
                size,
            ));
        }
        let Some(tiles) = self.forest_tiles.as_ref() else {
            return Vec::new();
        };
        let mut changed = std::collections::BTreeMap::new();
        for key in &stream_keys {
            let (smin, smax) = crate::tree::streaming::tile_bounds(*key, size);
            let (min_tx, min_tz) = crate::tree::paint::tile_key([smin[0] + 1e-3, smin[1] + 1e-3]);
            let (max_tx, max_tz) = crate::tree::paint::tile_key([smax[0] - 1e-3, smax[1] - 1e-3]);
            let mut list = Vec::new();
            for tx in min_tx..=max_tx {
                for tz in min_tz..=max_tz {
                    if let Some(trees) = tiles.get(&(tx, tz)) {
                        for tree in trees {
                            if crate::tree::streaming::tile_key(tree.position, size) == *key {
                                list.push(*tree);
                            }
                        }
                    }
                }
            }
            changed.insert(*key, list);
        }
        match self.streamer.as_mut() {
            Some(streamer) => streamer.apply_tiles(changed),
            None => Vec::new(),
        }
    }

    /// Refresh the built forest scene for the current visible stream tiles.
    fn refresh_streaming_scene(
        &mut self,
        camera: &ForestCamera,
        forest: &ForestParams,
        resident: &std::collections::BTreeSet<(i32, i32)>,
        stats: (usize, usize, usize, usize),
    ) {
        let base_params = self.season_base_params();
        let base_materials = self.season_base_materials();
        let variation = ForestVariation {
            variation: self.variation.clamped(),
            seed_mode: self.seed_mode,
            individual_offset: self.variation_index,
        };
        let Some(scene) = self.forest_scene.as_mut() else {
            return;
        };
        let report = scene.refresh_visible(
            &base_params,
            &base_materials,
            forest,
            Some(&variation),
            self.growth,
            camera,
            Some(resident),
        );
        self.last_rebuilt_trees = report.trees_rebuilt;
        self.generation_ms = report.ms;
        self.forest = forest.clone();
        self.built_forest = Some(forest.clone());
        self.forest_tiles = Some(crate::tree::paint::tiles(forest));
        self.built_stream_tiles = Some(resident.clone());
        self.stream_stats = Some(stats);
        self.built_forest_eye = camera.eye.to_array();
        self.built_forest_fov = camera.fov_degrees;
        self.built_forest_distance = self.camera.distance;
        let billboard_settings = self.billboard_settings();
        self.built_forest_billboard =
            Some((billboard_settings.views, billboard_settings.atlas_size));
        self.last_rebuild_note = format!(
            "Streaming: {} of {} tiles visible, {} of {} trees built",
            stats.0, stats.1, stats.2, stats.3
        );
        self.tree_posed = false;
        self.upload_forest_groups();
    }

    /// Undo one paint stroke, restoring only the tiles it replaced.
    pub fn undo_paint_stroke(&mut self) -> bool {
        self.edit_counter = self.edit_counter.wrapping_add(1);
        self.paint_edit_seq = self.edit_counter;
        let Some(entry) = self.paint_undo.pop() else {
            self.log(LogLevel::Warning, "Nothing to undo.");
            return false;
        };
        if let Some(stroke) = entry.ground.clone() {
            if self.forest.ground_paint_strokes.last() == Some(&stroke) {
                self.forest.ground_paint_strokes.pop();
            } else {
                self.forest.ground_paint_strokes.retain(|s| s != &stroke);
            }
            self.paint_redo.push(entry);
            self.refresh_ground_after_paint();
            self.log(LogLevel::Info, "Undo paint ground stroke.");
            return true;
        }
        let Some(tiles) = self.forest_tiles.as_mut() else {
            return false;
        };
        let mut keys = Vec::with_capacity(entry.before.len());
        for (key, list) in &entry.before {
            keys.push(*key);
            if list.is_empty() {
                tiles.remove(key);
            } else {
                tiles.insert(*key, list.clone());
            }
        }
        self.forest.paint_strokes.pop();
        self.paint_redo.push(entry);
        self.refresh_forest_after_paint(&keys);
        self.log(LogLevel::Info, "Undo paint stroke.");
        true
    }

    /// Redo one paint stroke on the tiles it touched.
    pub fn redo_paint_stroke(&mut self) -> bool {
        self.edit_counter = self.edit_counter.wrapping_add(1);
        self.paint_edit_seq = self.edit_counter;
        let Some(entry) = self.paint_redo.pop() else {
            self.log(LogLevel::Warning, "Nothing to redo.");
            return false;
        };
        if let Some(stroke) = entry.ground.clone() {
            self.forest.ground_paint_strokes.push(stroke);
            self.paint_undo.push(entry);
            self.refresh_ground_after_paint();
            self.log(LogLevel::Info, "Redo paint ground stroke.");
            return true;
        }
        let Some(tiles) = self.forest_tiles.as_mut() else {
            return false;
        };
        let changed = crate::tree::paint::apply_stroke_to_tiles(tiles, &self.forest, &entry.stroke);
        if changed.is_empty() {
            return false;
        }
        self.forest.paint_strokes.push(entry.stroke.clone());
        let keys: Vec<(i32, i32)> = entry.before.iter().map(|(key, _)| *key).collect();
        self.paint_undo.push(entry);
        self.refresh_forest_after_paint(&keys);
        self.log(LogLevel::Info, "Redo paint stroke.");
        true
    }

    /// Rebuild only the trees the last stroke added or removed, then show
    /// the forest again. Tiles outside the brush keep their built meshes.
    fn refresh_forest_after_paint(&mut self, keys: &[(i32, i32)]) {
        let streaming_on = self.forest.streaming.on;
        let instances = if streaming_on {
            self.resync_stream_tiles(keys);
            match &self.streamer {
                Some(streamer) => {
                    let stats = (
                        streamer.resident_tiles(),
                        streamer.total_tiles(),
                        streamer.resident_trees(),
                        streamer.total_trees(),
                    );
                    let resident = streamer.resident().clone();
                    let mut list = streamer.visible_instances();
                    list.retain(|tree| tree.survival > 0.5);
                    self.stream_stats = Some(stats);
                    self.built_stream_tiles = Some(resident);
                    list
                }
                None => {
                    let Some(instances) = self
                        .forest_tiles
                        .as_ref()
                        .map(crate::tree::paint::flatten_tiles)
                    else {
                        return;
                    };
                    instances
                }
            }
        } else {
            let Some(instances) = self
                .forest_tiles
                .as_ref()
                .map(crate::tree::paint::flatten_tiles)
            else {
                return;
            };
            instances
        };
        let base_params = self.season_base_params();
        let base_materials = self.season_base_materials();
        let camera = ForestCamera::new(
            self.camera.eye(),
            self.camera.fov_degrees,
            &self.params,
            self.lod_count,
        );
        let variation = ForestVariation {
            variation: self.variation.clamped(),
            seed_mode: self.seed_mode,
            individual_offset: self.variation_index,
        };
        let forest = self.forest.clone();
        let growth = self.growth;
        let built = match self.forest_scene.as_mut() {
            Some(scene) => scene.update_instances(
                &base_params,
                &base_materials,
                &forest,
                Some(&variation),
                growth,
                &camera,
                instances,
            ),
            None => 0,
        };
        self.built_forest = Some(forest);
        self.built_forest_eye = self.camera.eye().to_array();
        self.built_forest_fov = self.camera.fov_degrees;
        self.built_forest_distance = self.camera.distance;
        self.last_paint_tiles = keys.len();
        self.last_paint_built = built;
        self.last_rebuilt_trees = built;
        if streaming_on
            && let Some((resident_tiles, total_tiles, resident_trees, total_trees)) =
                self.stream_stats
        {
            self.last_rebuild_note = format!(
                "Streaming: {resident_tiles} of {total_tiles} tiles visible, {resident_trees} of {total_trees} trees built"
            );
        }
        self.tree_posed = false;
        if let Some(scene) = &self.forest_scene {
            scene.compose_posed(&mut self.tree);
            scene.compose_cards(&mut self.forest_cards);
        }
        self.viewport.upload_tree(&self.render_state, &self.tree);
        self.viewport
            .upload_cards(&self.render_state, &self.forest_cards);
        self.upload_forest_groups();
    }

    /// Go back one graph edit.
    pub fn undo(&mut self) {
        let tree_first = self.scene_mode.is_forest()
            && !self.forest_action_undo.is_empty()
            && (self.paint_undo.is_empty() || self.tree_edit_seq >= self.paint_edit_seq);
        if tree_first {
            if let Some(before) = self.forest_action_undo.pop() {
                let current = self.forest.clone();
                self.forest_action_redo.push(current);
                self.forest = before;
                self.rebuild_forest();
                self.log(LogLevel::Info, "Undo tree edit.");
            }
            return;
        }
        if self.scene_mode.is_forest() && !self.paint_undo.is_empty() {
            self.undo_paint_stroke();
            return;
        }
        if self.scene_mode.is_forest() && !self.forest_action_undo.is_empty() {
            if let Some(before) = self.forest_action_undo.pop() {
                let current = self.forest.clone();
                self.forest_action_redo.push(current);
                self.forest = before;
                self.rebuild_forest();
                self.log(LogLevel::Info, "Undo tree edit.");
            }
            return;
        }
        let Some((params, doc, materials)) = self.undo.pop() else {
            self.log(LogLevel::Warning, "Nothing to undo.");
            return;
        };
        self.redo.push((
            self.params.clone(),
            self.graph_doc.clone(),
            self.materials.clone(),
        ));
        self.params = params;
        self.graph_doc = doc;
        self.materials = materials;
        self.graph_edit.selected = None;
        self.selected_link = None;
        self.built_params = None;
        self.rebuild_if_changed();
        self.log(LogLevel::Info, "Undo.");
    }

    /// Go forward one graph edit.
    pub fn redo(&mut self) {
        let tree_first = self.scene_mode.is_forest()
            && !self.forest_action_redo.is_empty()
            && (self.paint_redo.is_empty() || self.tree_edit_seq >= self.paint_edit_seq);
        if tree_first {
            if let Some(after) = self.forest_action_redo.pop() {
                let current = self.forest.clone();
                self.forest_action_undo.push(current);
                self.forest = after;
                self.rebuild_forest();
                self.log(LogLevel::Info, "Redo tree edit.");
            }
            return;
        }
        if self.scene_mode.is_forest() && !self.paint_redo.is_empty() {
            self.redo_paint_stroke();
            return;
        }
        if self.scene_mode.is_forest() && !self.forest_action_redo.is_empty() {
            if let Some(after) = self.forest_action_redo.pop() {
                let current = self.forest.clone();
                self.forest_action_undo.push(current);
                self.forest = after;
                self.rebuild_forest();
                self.log(LogLevel::Info, "Redo tree edit.");
            }
            return;
        }
        let Some((params, doc, materials)) = self.redo.pop() else {
            self.log(LogLevel::Warning, "Nothing to redo.");
            return;
        };
        self.undo.push((
            self.params.clone(),
            self.graph_doc.clone(),
            self.materials.clone(),
        ));
        self.params = params;
        self.graph_doc = doc;
        self.materials = materials;
        self.graph_edit.selected = None;
        self.selected_link = None;
        self.built_params = None;
        self.rebuild_if_changed();
        self.log(LogLevel::Info, "Redo.");
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
            || (self.scene_mode.is_forest()
                && (!self.paint_undo.is_empty() || !self.forest_action_undo.is_empty()))
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
            || (self.scene_mode.is_forest()
                && (!self.paint_redo.is_empty() || !self.forest_action_redo.is_empty()))
    }

    /// Whether the per-node settings panel is open.
    pub fn node_settings_open(&self) -> bool {
        self.node_settings
    }

    /// Open or close the per-node settings panel.
    pub fn toggle_node_settings(&mut self) {
        self.node_settings = !self.node_settings;
    }

    /// The index of the selected graph tile.
    pub fn selected_node(&self) -> Option<usize> {
        self.graph_edit.selected
    }

    /// Select a tile, or clear the selection.
    pub fn select_node(&mut self, index: Option<usize>) {
        self.graph_edit.selected = index;
    }

    /// The link that is selected, if any.
    pub fn selected_link(&self) -> Option<usize> {
        self.selected_link
    }

    /// Select a link, or clear the selection.
    pub fn select_link(&mut self, index: Option<usize>) {
        self.selected_link = index;
    }

    /// Where a graph tile was drawn last frame.
    pub fn node_tile_rect(&self, index: usize) -> Option<egui::Rect> {
        self.graph_edit.rects.get(index).copied()
    }

    /// How far the node canvas is panned.
    pub fn node_pan(&self) -> egui::Vec2 {
        self.node_view.pan
    }

    /// How far a graph tile was dragged from its place.
    pub fn node_offset(&self, index: usize) -> egui::Vec2 {
        self.graph_edit.offset(index)
    }

    pub(crate) fn randomize(&mut self) {
        self.params.randomize_seed(fresh_entropy());
        self.selected_preset = None;
        self.selected_species = None;
        self.built_params = None;
        self.rebuild_if_changed();
        self.status.ok(format!(
            "New seed {}. Randomize keeps every other value.",
            self.params.seed
        ));
    }

    /// Open a scene file with the system dialog.
    pub(crate) fn open_scene_dialog(&mut self) {
        self.open_scene();
    }

    /// Save the scene with the system dialog.
    pub(crate) fn save_scene_dialog(&mut self) {
        self.save_scene();
    }

    /// The panel sizes and which panels are open.
    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    /// Whether a panel is open.
    pub fn panel_visible(&self, panel: Panel) -> bool {
        self.layout.visible(panel)
    }

    /// The wind switch in the toolbar.
    pub fn wind_on(&self) -> bool {
        self.toggles.wind_on
    }

    /// The wind strength, 0 to 1.
    pub fn wind_strength(&self) -> f32 {
        self.wind.strength
    }

    /// The growth value, 0 to 1.
    pub fn growth(&self) -> f32 {
        self.growth
    }

    /// The wind clock, in seconds.
    pub fn timeline_time(&self) -> f32 {
        self.timeline.time
    }

    /// Whether the timeline is running.
    pub fn timeline_playing(&self) -> bool {
        self.timeline.playing
    }

    /// The growth preview speed, 0 to 2.
    pub fn growth_speed(&self) -> f32 {
        self.timeline.growth_speed
    }

    /// The exact triangle counts of the current tree.
    pub fn polygon_stats(&self) -> MeshStats {
        self.stats
    }

    /// The output log.
    pub fn log_lines(&self) -> &[LogLine] {
        &self.log
    }

    /// The read-only node graph of the current tree.
    pub fn node_graph(&self) -> &NodeGraph {
        &self.graph
    }

    /// The theme mode in use.
    pub fn theme_mode(&self) -> ThemeMode {
        self.theme_mode
    }

    /// The built-in preset that is shown as selected, if any.
    pub fn selected_preset(&self) -> Option<&str> {
        self.selected_preset.as_deref()
    }

    /// The tree parameters that are being edited.
    /// Start the given export rows on a worker thread.
    pub fn start_export(&mut self, kinds: Vec<crate::export::job::ExportKind>) {
        if kinds.is_empty() {
            return;
        }
        let name = PathBuf::from(self.file_path.trim())
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("tree")
            .to_owned();
        let billboard_settings = self.billboard_settings();
        let cached_billboard = if self.billboard_enabled
            && self.built_billboard.as_ref() == Some(&self.billboard_key())
        {
            self.billboard.clone()
        } else {
            None
        };
        // With a non-default billboard format, a LOD set includes the billboard
        // even when the preview toggle is off. The default set is unchanged.
        let fallback_billboard = if cached_billboard.is_none()
            && kinds.contains(&crate::export::job::ExportKind::Lods)
            && billboard_settings != billboard::BillboardSettings::default()
        {
            billboard::bake_with_settings(
                &self.still_tree,
                &self.materials,
                self.params.billboard_planes,
                billboard_settings,
            )
            .ok()
        } else {
            None
        };
        let forest_mode = self.scene_mode.is_forest();
        let (export_materials, export_params) = if forest_mode {
            (self.season_base_materials(), self.season_base_params())
        } else {
            (
                self.effective_materials(),
                crate::tree::growth::stage_params(&self.params, self.stage, self.stage_blend),
            )
        };
        let mut forest = self.forest.clone();
        forest.season = self.season;
        forest.season_amount = self.season_amount;
        forest.stage = self.stage;
        forest.stage_blend = self.stage_blend;
        forest.stage_spread = self.stage_spread;
        let input = crate::export::job::ExportInput {
            folder: PathBuf::from(self.export_folder.trim()),
            name,
            tree: self.still_tree.clone(),
            lods: self.lods.clone(),
            billboard: cached_billboard.or(fallback_billboard),
            materials: export_materials,
            wind: self.wind.clone(),
            wind_bake: crate::export::wind_bake::WindBake {
                enabled: self.export_wind_bake,
                seconds: self.export_wind_seconds,
                fps: self.export_wind_fps,
            }
            .clamped(),
            growth_bake: crate::export::growth_bake::GrowthBake {
                enabled: self.export_growth_bake,
                seconds: self.export_growth_seconds,
                years_per_second: (self.export_growth_years_per_second > 0.0)
                    .then_some(self.export_growth_years_per_second),
            }
            .clamped(),
            growth_age: crate::export::growth_bake::GrowthAge {
                lifespan: self.lifespan,
                growth_rate: self.growth_rate,
                end_age: self.age,
                years_per_second: (self.export_growth_years_per_second > 0.0)
                    .then_some(self.export_growth_years_per_second),
            },
            cast_shadow: self.params.cast_shadow,
            billboard_planes: self.params.billboard_planes,
            billboard_views: billboard_settings.views,
            billboard_atlas_size: billboard_settings.atlas_size,
            growth: self.growth,
            forest: if forest_mode {
                Some(forest.clamped())
            } else {
                None
            },
            forest_lod: self.forest_export_lod.min(2),
            forest_shared: self.forest_export_shared,
            forest_variation: ForestVariation {
                variation: self.variation.clamped(),
                seed_mode: self.seed_mode,
                individual_offset: self.variation_index,
            },
            params: export_params,
            ground_props: if forest_mode {
                crate::tree::props::GroundProps::default()
            } else {
                self.ground_props.clamped()
            },
        };
        #[cfg(target_arch = "wasm32")]
        {
            let _ = &input.folder;
            let lines = crate::web_export::run_export(&input, kinds);
            for (error, text) in lines {
                let level = if error {
                    LogLevel::Warning
                } else {
                    LogLevel::Info
                };
                self.log(level, text);
            }
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.log(
                LogLevel::Info,
                format!(
                    "Export started: {} rows to {}.",
                    kinds.len(),
                    self.export_folder.trim()
                ),
            );
            self.export_run = Some(crate::export::job::start(input, kinds));
        }
    }

    /// Read files the browser picker returned: load scenes and textures.
    #[cfg(target_arch = "wasm32")]
    fn poll_web_picks(&mut self) {
        for picked in crate::web::take_picked() {
            match picked {
                crate::web::Picked::Scene { name, text } => {
                    let result = if text.contains("\"kind\"") {
                        reuse::load_setup_text(&text).and_then(|preset| self.load_setup(&preset))
                    } else {
                        self.open_scene_text(&name, &text)
                    };
                    match result {
                        Ok(()) => {
                            let line = format!("Opened {name} from the browser picker.");
                            self.status.ok(line.clone());
                            self.log(LogLevel::Info, line);
                        }
                        Err(error) => {
                            let line = format!("Cannot open {name}: {error}");
                            self.status.error(line.clone());
                            self.log(LogLevel::Warning, line);
                        }
                    }
                }
                crate::web::Picked::IndividualLibrary { name, text } => {
                    match self.import_individuals_json(&text) {
                        Ok(count) => {
                            let line = format!("Imported {count} individuals from {name}.");
                            self.individuals_status = line.clone();
                            self.status.ok(line);
                        }
                        Err(error) => {
                            let line = format!("Cannot import {name}: {error}");
                            self.individuals_status = line.clone();
                            self.status.error(line);
                        }
                    }
                }
                crate::web::Picked::Texture { name, bytes } => {
                    let Some(slot) = self.pending_texture_slot.take() else {
                        continue;
                    };
                    let path = crate::assets::register_picked(&name, bytes);
                    match slot {
                        MaterialSlot::Bark => self.materials.bark_texture = path,
                        MaterialSlot::Leaves => self.materials.leaf_texture = path,
                    }
                    self.load_texture(slot);
                    if self.billboard_enabled {
                        self.built_billboard = None;
                    }
                }
            }
        }
    }

    /// Move the worker's lines into the log. Called once per frame.
    pub fn poll_exports(&mut self) {
        let Some(job) = &self.export_run else {
            return;
        };
        let mut lines = Vec::new();
        while let Ok((error, text)) = job.rx.try_recv() {
            lines.push((error, text));
        }
        let finished = !job.running.load(std::sync::atomic::Ordering::SeqCst);
        for (error, text) in lines {
            let level = if error {
                LogLevel::Warning
            } else {
                LogLevel::Info
            };
            self.log(level, text);
        }
        if finished {
            self.export_run = None;
        }
    }

    /// The ground shadow footprint: centre x, centre z and radius, when the
    /// tree casts a shadow. It is a dark blob on the ground, not a shadow map.
    pub fn shadow_footprint(&self) -> Option<[f32; 3]> {
        if !self.params.cast_shadow {
            return None;
        }
        let bounds = self.still_tree.bounds;
        if !bounds.is_valid() {
            return None;
        }
        let center = bounds.center();
        let radius =
            ((bounds.max.x - bounds.min.x).max(bounds.max.z - bounds.min.z) * 0.5).max(0.2);
        Some([center.x, center.z, radius])
    }

    /// Empty the Output log.
    pub fn clear_log(&mut self) {
        self.log.clear();
    }

    pub fn export_running(&self) -> bool {
        self.export_run.is_some()
    }

    /// True while the atlas worker is running.
    pub fn atlas_running(&self) -> bool {
        self.atlas_run.is_some()
    }

    /// Why an atlas bake cannot start now, in plain words. Ok when it can.
    pub fn atlas_blocker(&self) -> Result<(), String> {
        if !self.scene_mode.is_forest() {
            return Err(
                "Atlas bake needs a forest. Switch to Forest mode, then bake again.".to_owned(),
            );
        }
        let forest = self.forest.clamped();
        if !crate::export::atlas::forest_has_textures(&self.params, &self.materials, &forest) {
            return Err(
                "The forest has no bark or leaf textures to bake. Set a bark or leaf texture on the tree or on a species, then bake again."
                    .to_owned(),
            );
        }
        Ok(())
    }

    /// The worker input of one atlas bake of the current forest.
    fn atlas_input(&self) -> crate::export::atlas::AtlasInput {
        let mut forest = self.forest.clone();
        forest.season = self.season;
        forest.season_amount = self.season_amount;
        forest.stage = self.stage;
        forest.stage_blend = self.stage_blend;
        forest.stage_spread = self.stage_spread;
        crate::export::atlas::AtlasInput {
            folder: PathBuf::from(self.export_folder.trim()),
            stem: "forest".to_owned(),
            params: self.season_base_params(),
            materials: self.season_base_materials(),
            forest: forest.clamped(),
            variation: ForestVariation {
                variation: self.variation.clamped(),
                seed_mode: self.seed_mode,
                individual_offset: self.variation_index,
            },
            growth: self.growth,
            level: self.forest_export_lod.min(2) as usize,
            options: crate::export::atlas::AtlasOptions {
                padding: self.atlas_padding,
                max_size: self.atlas_size,
            }
            .clamped(),
            format: crate::export::atlas::AtlasFormat::Glb,
        }
    }

    /// Bake the current forest textures into one bark and one leaf atlas on a
    /// worker thread, and write the baked forest to the export folder.
    pub fn start_atlas_bake(&mut self) {
        if self.atlas_running() {
            return;
        }
        if let Err(error) = self.atlas_blocker() {
            self.atlas_progress = error.clone();
            self.status.error(error.clone());
            self.log(LogLevel::Error, error.clone());
            self.logged_status = error;
            return;
        }
        #[cfg(target_arch = "wasm32")]
        {
            let line = "Atlas bake is desktop only. Use the desktop app to bake forest atlases.";
            self.atlas_progress = line.to_owned();
            self.status.error(line);
            self.log(LogLevel::Error, line);
            self.logged_status = line.to_owned();
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let input = self.atlas_input();
            self.atlas_view = None;
            self.atlas_bark_texture = None;
            self.atlas_leaf_texture = None;
            self.atlas_progress = "Texture atlas: starting…".to_owned();
            self.log(
                LogLevel::Info,
                format!(
                    "Atlas bake started: forest.glb and atlas images to {}.",
                    input.folder.display()
                ),
            );
            self.atlas_run = Some(crate::export::atlas::start_atlas_job(input));
        }
    }

    /// Move the atlas worker's messages into progress, the atlas window and
    /// the Output log. Called once per frame.
    pub fn poll_atlas(&mut self) {
        let (events, finished) = match &self.atlas_run {
            Some(job) => {
                let mut events = Vec::new();
                while let Ok(event) = job.rx.try_recv() {
                    events.push(event);
                }
                let finished = !job.running.load(std::sync::atomic::Ordering::SeqCst);
                (events, finished)
            }
            None => return,
        };
        for event in events {
            match event {
                crate::export::atlas::AtlasEvent::Progress(text) => {
                    self.atlas_progress = text.clone();
                    self.log(LogLevel::Info, text);
                }
                crate::export::atlas::AtlasEvent::Done(view) => {
                    let summary = view.summary.clone();
                    self.atlas_progress = summary.clone();
                    self.atlas_view = Some(*view);
                    self.atlas_bark_texture = None;
                    self.atlas_leaf_texture = None;
                    self.atlas_window = true;
                    self.status.ok(summary.clone());
                    self.log(LogLevel::Info, summary.clone());
                    self.logged_status = summary;
                }
                crate::export::atlas::AtlasEvent::Failed(error) => {
                    let text = format!("Atlas bake failed: {error}");
                    self.atlas_progress = text.clone();
                    self.status.error(text.clone());
                    self.log(LogLevel::Error, text.clone());
                    self.logged_status = text;
                }
            }
        }
        if finished {
            self.atlas_run = None;
        }
    }

    /// Bake the current forest atlas now, on the caller's thread. The render
    /// tool and tests use it; the window uses the worker instead.
    /// Run the Bakes group from the Materials panel: bake per-vertex AO into
    /// the current LODs and prepare the bark and leaf normal maps. The normal
    /// map files are written next to each export. Fills `bake_status` with
    /// one progress line per step, or an explanation when nothing can bake.
    pub fn bake_materials_now(&mut self) -> usize {
        self.materials.bakes = self.materials.bakes.clamped();
        let settings = self.materials.bakes;
        let mut lines: Vec<String> = Vec::new();
        lines.push(format!("Bakes: {}", settings.summary()));
        if !settings.any_enabled() {
            self.bake_status = lines;
            return 0;
        }
        let mut total = 0;
        if self.lods.is_empty() {
            lines.push("Nothing to bake: no tree mesh is loaded.".to_owned());
        } else {
            let started = std::time::Instant::now();
            total = generator::apply_bakes(&mut self.lods, &self.materials);
            if settings.ao {
                lines.push(format!(
                    "Ambient occlusion: {} vertices updated at strength {:.2} ({} ms).",
                    total,
                    settings.strength,
                    started.elapsed().as_millis()
                ));
            } else {
                lines.push("Ambient occlusion: off, vertex colours unchanged.".to_owned());
            }
            self.still_tree = self.lods.first().cloned().unwrap_or_default();
            self.tree = self.still_tree.clone();
            self.built_params = None;
        }
        if settings.normal_map {
            let bark = crate::tree::bake::bark_normal_map(&self.materials, settings.resolution);
            let leaf = crate::tree::bake::leaf_normal_map(&self.materials, settings.resolution);
            let (bark_name, leaf_name) = crate::tree::bake::normal_file_names("<export>");
            lines.push(format!(
                "Normal maps: {} ({} px) and {} ({} px) ready; written next to every export.",
                bark_name,
                bark.dimensions().0,
                leaf_name,
                leaf.dimensions().0
            ));
        } else {
            lines.push("Normal maps: off, no normal map files are written.".to_owned());
        }
        lines.push("Bake finished.".to_owned());
        self.bake_status = lines;
        total
    }

    pub fn bake_atlas_now(&mut self) -> Result<(), String> {
        if let Err(error) = self.atlas_blocker() {
            self.atlas_progress = error.clone();
            self.status.error(error.clone());
            self.log(LogLevel::Error, error.clone());
            self.logged_status = error.clone();
            return Err(error);
        }
        #[cfg(target_arch = "wasm32")]
        {
            let line = "Atlas bake is desktop only. Use the desktop app to bake forest atlases.";
            self.atlas_progress = line.to_owned();
            self.status.error(line);
            self.log(LogLevel::Error, line);
            self.logged_status = line.to_owned();
            return Err(line.to_owned());
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let input = self.atlas_input();
            let mut lines: Vec<String> = Vec::new();
            let result = crate::export::atlas::run_atlas_bake(&input, &mut |line| {
                lines.push(line.to_owned());
            });
            for line in &lines {
                self.log(LogLevel::Info, line.clone());
            }
            match result {
                Ok((atlas, files)) => {
                    let view = crate::export::atlas::view_from(&atlas, &files);
                    let summary = view.summary.clone();
                    self.atlas_progress = summary.clone();
                    self.atlas_view = Some(view);
                    self.atlas_bark_texture = None;
                    self.atlas_leaf_texture = None;
                    self.atlas_window = true;
                    self.status.ok(summary.clone());
                    self.log(LogLevel::Info, summary.clone());
                    self.logged_status = summary;
                    Ok(())
                }
                Err(error) => {
                    let text = format!("Atlas bake failed: {error}");
                    self.atlas_progress = text.clone();
                    self.status.error(text.clone());
                    self.log(LogLevel::Error, text.clone());
                    self.logged_status = text.clone();
                    Err(text)
                }
            }
        }
    }

    /// Start the game export panel run on a worker thread.
    pub fn start_game_export(&mut self) {
        if self.game_export_running() {
            return;
        }
        #[cfg(target_arch = "wasm32")]
        {
            let line = "Game export is desktop only. Use the Output rows to download OBJ, glTF, LOD set or Billboard.";
            self.export_result = line.to_owned();
            self.log(LogLevel::Info, line);
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let options = crate::game_export::GameExportOptions {
                path: PathBuf::from(self.export_path.trim()),
                format: self.export_format,
                lod0: self.export_lod0,
                lod1: self.export_lod1,
                lod2: self.export_lod2,
                billboard: self.export_billboard,
                drop: self.export_drop,
            };
            self.export_progress = "Starting export…".to_owned();
            self.export_result.clear();
            self.log(
                LogLevel::Info,
                format!("Game export started: {}.", self.export_path.trim()),
            );
            self.game_export_run = Some(crate::game_export::start_job(
                options,
                self.params.clone(),
                self.materials.clone(),
                self.growth,
            ));
        }
    }

    /// Move the game export worker's messages into progress, result and log.
    pub fn poll_game_export(&mut self) {
        let (events, finished) = match &self.game_export_run {
            Some(job) => {
                let mut events = Vec::new();
                while let Ok(event) = job.rx.try_recv() {
                    events.push(event);
                }
                let finished = !job.running.load(std::sync::atomic::Ordering::SeqCst);
                (events, finished)
            }
            None => return,
        };
        for event in events {
            match event {
                crate::game_export::GameExportEvent::Progress(text) => {
                    self.export_progress = text.clone();
                    self.log(LogLevel::Info, text);
                }
                crate::game_export::GameExportEvent::Done(Ok(report)) => {
                    let summary = report.summary();
                    self.export_progress.clear();
                    self.export_result = summary.clone();
                    self.log(LogLevel::Info, summary);
                }
                crate::game_export::GameExportEvent::Done(Err(error)) => {
                    self.export_progress.clear();
                    let text = format!("Export failed: {error}");
                    self.export_result = text.clone();
                    self.log(LogLevel::Warning, text);
                }
            }
        }
        if finished {
            self.game_export_run = None;
        }
    }

    pub fn game_export_running(&self) -> bool {
        self.game_export_run.is_some()
    }

    /// The LOD level for the tree's projected height on screen.
    ///
    /// The height fraction is `height / (2 * distance * tan(fov / 2))`, so the
    /// same tree and camera give the same level at any window size.
    pub fn lod_for_projected_height(&self) -> usize {
        let height = self.params.trunk_height.max(0.1);
        let distance = self.camera.distance.max(0.1);
        let half_fov = 22.5_f32.to_radians();
        let fraction = (height / (2.0 * distance * half_fov.tan())).clamp(0.0, 1.0);
        let mut level = 0;
        for (index, threshold) in self.params.lod_switch.iter().enumerate() {
            if fraction < *threshold {
                level = index + 1;
            }
        }
        level.min(self.lods.len().saturating_sub(1))
    }

    pub fn params(&self) -> &TreeParams {
        &self.params
    }

    /// The camera that shows the viewport.
    pub fn camera(&self) -> &OrbitCamera {
        &self.camera
    }

    /// The still tree, which exports use.
    #[allow(clippy::misnamed_getters)]
    pub fn tree(&self) -> &TreeMesh {
        &self.still_tree
    }

    /// The tree as the viewport shows it: posed in the wind at the playhead.
    pub fn posed_tree(&self) -> &TreeMesh {
        &self.tree
    }

    /// The wind clock the instanced GPU shader last received, in seconds.
    /// The single tree is bent on the GPU from this clock, not posed on the
    /// CPU, so the mesh in `posed_tree` stays the still tree.
    pub fn gpu_wind_time(&self) -> f32 {
        self.viewport.wind_time()
    }

    /// The last status line shown in the panel.
    pub fn status_message(&self) -> &str {
        &self.status.message
    }
}

/// The window wrapper. The interface itself lives in [`AppState::show`].
pub struct GroveApp {
    pub state: AppState,
}

impl GroveApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Result<Self, String> {
        let settings = crate::settings::load();
        let mode = settings.mode();
        let token_theme = crate::ui::tokens::Theme::with_overrides(
            mode.to_tokens(),
            settings.density(),
            false,
            &settings.overrides(),
        );
        let theme = Theme::from_tokens(token_theme, mode);
        theme::install_fonts(&cc.egui_ctx);
        theme::apply(&cc.egui_ctx, &theme);
        let render_state = cc.wgpu_render_state.clone().ok_or_else(|| {
            "Grove needs the wgpu renderer, but eframe did not create one.".to_owned()
        })?;
        let mut options = UiOptions::app();
        options.theme = mode;
        #[cfg(target_arch = "wasm32")]
        {
            options.leaf_texture = Some("assets/textures/leaf.png".to_owned());
            options.file_path = "grove_tree.json".to_owned();
        }
        let mut state = AppState::new(render_state, options)?;
        state.density = settings.density();
        state.theme_mode = mode;
        state.settings = settings;
        // Both the desktop window and the browser page own a settings store.
        state.persist_theme = true;
        Ok(Self { state })
    }
}

impl eframe::App for GroveApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        crate::ui::build(ui, &mut self.state);
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn dialog_open(current: &str, filter: &str, extensions: &[&str]) -> Option<PathBuf> {
    let mut dialog = rfd::FileDialog::new().add_filter(filter, extensions);
    if let Some(directory) = Path::new(current).parent().filter(|p| p.is_dir()) {
        dialog = dialog.set_directory(directory);
    }
    dialog.pick_file()
}

#[cfg(not(target_arch = "wasm32"))]
fn presets_dir() -> PathBuf {
    PathBuf::from(PRESETS_DIR)
}

#[cfg(target_arch = "wasm32")]
fn scan_library() -> Vec<SavedSetup> {
    // Example presets bundled into the browser build, so the saved list is
    // never empty before the first save in this tab.
    const BUNDLED: &[(&str, &str)] = &[
        (
            "grove_presets/meadow_oak.preset.json",
            include_str!("../examples/presets/meadow_oak.preset.json"),
        ),
        (
            "grove_presets/north_grove.preset.json",
            include_str!("../examples/presets/north_grove.preset.json"),
        ),
        (
            "grove_presets/north_grove_project.preset.json",
            include_str!("../examples/presets/north_grove_project.preset.json"),
        ),
    ];
    BUNDLED
        .iter()
        .filter_map(|(path, text)| {
            reuse::load_setup_text(text).ok().map(|preset| SavedSetup {
                path: PathBuf::from(path),
                preset,
            })
        })
        .collect()
}

#[cfg(not(target_arch = "wasm32"))]
fn scan_library() -> Vec<SavedSetup> {
    reuse::saved_setups(Path::new(reuse::PRESET_DIR))
}

#[cfg(target_arch = "wasm32")]
fn scan_user_species() -> Vec<UserSpecies> {
    Vec::new()
}

#[cfg(not(target_arch = "wasm32"))]
fn scan_user_species() -> Vec<UserSpecies> {
    species::saved_species(None)
        .into_iter()
        .map(|entry| UserSpecies {
            path: entry.path,
            name: entry.name,
            summary: entry.summary,
        })
        .collect()
}

#[cfg(target_arch = "wasm32")]
fn fresh_entropy() -> u64 {
    // Date.now is milliseconds, so mix in sub-second bits from Math.random.
    let millis = js_sys::Date::now() as u64;
    let random = (js_sys::Math::random() * (u32::MAX as f64)) as u64;
    millis.rotate_left(21) ^ random.wrapping_mul(0x9E37_79B9_7F4A_7C15)
}

#[cfg(not(target_arch = "wasm32"))]
fn fresh_entropy() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(1);
    (nanos as u64) ^ (nanos >> 64) as u64
}

/// Open a file or a folder in the system viewer. The File menu uses this, so
/// a menu item is real only when its target is in the build.
#[cfg(target_arch = "wasm32")]
pub fn open_local(path: &Path) -> Result<(), String> {
    let _ = path;
    Err("Opening local folders is not available in the browser build.".to_owned())
}

#[cfg(not(target_arch = "wasm32"))]
pub fn open_local(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Err(format!("{} is not in this build.", path.display()));
    }
    #[cfg(target_os = "windows")]
    let mut command = {
        let mut command = std::process::Command::new("explorer");
        // Explorer needs the path with backslashes on some builds.
        command.arg(path);
        command
    };
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut command = std::process::Command::new("open");
        command.arg(path);
        command
    };
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    let mut command = {
        let mut command = std::process::Command::new("xdg-open");
        command.arg(path);
        command
    };
    command
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("Cannot open {}: {error}", path.display()))
}

/// The name of a tile kind, for the log.
fn node_label(kind: GraphKind) -> &'static str {
    match kind {
        GraphKind::Trunk => "the trunk",
        GraphKind::Branch => "a branch level",
        GraphKind::Fronds => "the fronds",
        GraphKind::LeafMesh => "the leaf mesh",
    }
}
